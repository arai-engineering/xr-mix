//! Browser credentials are separate from MCP grants. Only a host pairing code
//! can mint an administrator. A public session id is never an access token.
use crate::{
    Change, State, Store, Values,
    store::{digest, secret},
};
use anyhow::{Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct BrowserSession {
    pub id: String,
    pub name: String,
    pub role: String,
    pub bus: Option<u8>,
    pub expires: i64,
    pub pending: bool,
    pub online: bool,
}

impl BrowserSession {
    pub fn demo() -> Self {
        Self {
            id: "demo".into(),
            name: "Demo admin".into(),
            role: "admin".into(),
            bus: None,
            expires: 0,
            pending: false,
            online: true,
        }
    }

    // Keep the initial snapshot and subsequent WebSocket frames on the same
    // allowlist. Avoid cloning the full console for a monitor-only browser.
    pub fn monitor_view(&self, source: &State) -> Option<State> {
        if self.role != "monitor" {
            return None;
        }
        let mut view = State {
            demo: source.demo,
            connected: source.connected,
            epoch: source.epoch,
            model: source.model.clone(),
            firmware: source.firmware.clone(),
            ..State::default()
        };
        let Some(bus @ 1..=6) = self.bus else {
            return Some(view);
        };
        let mut copy = |key: String| {
            if let Some(value) = source.values.get(&key) {
                view.values.insert(key, value.clone());
            }
        };
        let odd = (bus - 1) / 2 * 2 + 1;
        copy(format!("/config/buslink/{odd}-{}", odd + 1));
        copy(format!("/bus/{bus}/config/name"));
        for ch in 1..=16 {
            copy(format!("/ch/{ch:02}/config/name"));
            copy(format!("/ch/{ch:02}/config/color"));
            copy(format!("/ch/{ch:02}/mix/{bus:02}/level"));
            copy(format!("/ch/{ch:02}/mix/{bus:02}/tap"));
        }
        if let Some(meters) = source.meters.get("1") {
            view.meters
                .insert("1".into(), meters.iter().take(16).copied().collect());
        }
        Some(view)
    }

    pub fn allows(&self, action: &str) -> bool {
        match self.role.as_str() {
            "admin" => true,
            "operator" => matches!(
                action,
                "scene" | "validate" | "set" | "save" | "import" | "delete" | "recall"
            ),
            "viewer" => action == "scene",
            "monitor" => action == "set",
            _ => false,
        }
    }

    pub fn allows_change(&self, change: &Change, values: &Values) -> bool {
        if self.role != "monitor" {
            return self.allows("set");
        }
        let Some(bus @ 1..=6) = self.bus else {
            return false;
        };
        let Some(channel) = change
            .path
            .strip_prefix("/ch/")
            .and_then(|path| path.split_once('/'))
            .and_then(|(id, _)| id.parse::<u8>().ok())
        else {
            return false;
        };
        (1..=16).contains(&channel)
            && change.path == format!("/ch/{channel:02}/mix/{bus:02}/level")
            && unlinked(bus, values)
            && matches!(
                values
                    .get(&format!("/ch/{channel:02}/mix/{bus:02}/tap"))
                    .and_then(|v| v.as_u64()),
                Some(0..=4)
            )
    }
}

pub fn unlinked(bus: u8, values: &Values) -> bool {
    if !(1..=6).contains(&bus) {
        return false;
    }
    let odd = (bus - 1) / 2 * 2 + 1;
    values
        .get(&format!("/config/buslink/{odd}-{}", odd + 1))
        .is_some_and(|v| v == 0)
}

pub fn init(db: &mut Connection) -> Result<()> {
    let tx = db.transaction()?;
    // Old cookies retain mixer access and their original expiry. They cannot
    // grant other users access or administer MCP. Retire old unclaimed codes.
    tx.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS browser_sessions(
            id TEXT PRIMARY KEY, name TEXT NOT NULL COLLATE NOCASE,
            role TEXT NOT NULL CHECK(role IN ('admin','operator','viewer','monitor')),
            bus INTEGER, expires INTEGER NOT NULL, hash TEXT UNIQUE NOT NULL,
            pending INTEGER NOT NULL, attempts INTEGER NOT NULL DEFAULT 0,
            CHECK ((role='monitor' AND bus IS NOT NULL AND bus BETWEEN 1 AND 6) OR
                   (role!='monitor' AND bus IS NULL))
        );
        INSERT OR IGNORE INTO browser_sessions(id,name,role,expires,hash,pending)
            SELECT lower(hex(randomblob(8))), 'Existing browser '||rowid,'operator',expires,hash,0
            FROM credentials WHERE kind='browser' AND expires>unixepoch();
        DELETE FROM credentials WHERE kind IN ('browser','code');
    ",
    )?;
    tx.commit()?;
    Ok(())
}

fn session(row: &Row<'_>) -> rusqlite::Result<BrowserSession> {
    Ok(BrowserSession {
        id: row.get(0)?,
        name: row.get(1)?,
        role: row.get(2)?,
        bus: row.get(3)?,
        expires: row.get(4)?,
        pending: row.get(5)?,
        online: false,
    })
}

pub struct Invitation {
    pub id: String,
    pub code: String,
    pub expires: i64,
}

impl Store {
    fn new_code(&self, name: &str, role: &str, bus: Option<u8>) -> Result<Invitation> {
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute(
            "DELETE FROM browser_sessions WHERE expires<=unixepoch()",
            [],
        )?;
        let id = secret()[..16].to_owned();
        if role == "admin" {
            tx.execute(
                "DELETE FROM browser_sessions WHERE pending AND role='admin'",
                [],
            )?;
        } else {
            ensure!(
                !tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM browser_sessions WHERE name=?1)",
                    [name],
                    |r| r.get::<_, bool>(0)
                )?,
                "That name is already in use"
            );
            ensure!(
                tx.query_row(
                    "SELECT count(*) FROM browser_sessions WHERE pending AND role!='admin'",
                    [],
                    |r| r.get::<_, i64>(0)
                )? < 16,
                "Cancel an outstanding invitation first"
            );
        }
        let code = loop {
            let code = rand::random_range(10_000_000u32..100_000_000).to_string();
            if !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM browser_sessions WHERE hash=?1)",
                [digest(&code)],
                |r| r.get::<_, bool>(0),
            )? {
                break code;
            }
        };
        let expires = tx.query_row(
            "INSERT INTO browser_sessions(id,name,role,bus,expires,hash,pending)
                 VALUES(?1,?2,?3,?4,unixepoch()+300,?5,1) RETURNING expires",
            params![id, name, role, bus, digest(&code)],
            |row| row.get(0),
        )?;
        tx.commit()?;
        Ok(Invitation { id, code, expires })
    }

    pub fn invite(&self, name: &str, role: &str, bus: Option<u8>) -> Result<Invitation> {
        let name = name.trim();
        ensure!((1..=32).contains(&name.chars().count()) &&
            !name.chars().any(|c|c.is_control() || matches!(c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')),
            "Choose a name of 1 to 32 characters");
        ensure!(
            matches!(
                (role, bus),
                ("viewer" | "operator", None) | ("monitor", Some(1..=6))
            ),
            "Choose an access level and a valid monitor bus"
        );
        self.new_code(name, role, bus)
    }

    pub fn pair(&self) -> Result<String> {
        Ok(self.new_code("Host admin", "admin", None)?.code)
    }
    pub fn pair_seconds(&self, code: &str) -> Result<Option<u64>> {
        Ok(self
            .db()
            .query_row(
                "SELECT expires-unixepoch() FROM browser_sessions
             WHERE pending AND role='admin' AND hash=?1 AND expires>unixepoch()",
                [digest(code)],
                |row| row.get::<_, u32>(0).map(u64::from),
            )
            .optional()?)
    }

    pub fn exchange(&self, code: &str, local: bool) -> Result<String> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let token = secret();
        // Keep the public id stable from invitation through revocation.
        let changed = tx.execute(
            "UPDATE browser_sessions SET pending=0,hash=?1,expires=unixepoch()+2592000
            WHERE pending AND hash=?2 AND expires>unixepoch() AND (role!='admin' OR ?3)",
            params![digest(&token), digest(code), local],
        )?;
        if changed != 1 {
            // A guess can match any outstanding code. LAN guesses never
            // consume an attempt on a host-only administrator code.
            tx.execute(
                "UPDATE browser_sessions SET attempts=attempts+1
                WHERE pending AND (role!='admin' OR ?1)",
                [local],
            )?;
            tx.execute(
                "DELETE FROM browser_sessions WHERE pending AND attempts>=8",
                [],
            )?;
            tx.commit()?;
            bail!("Invalid or expired code");
        }
        tx.commit()?;
        Ok(token)
    }

    pub fn browser(&self, token: &str, local: bool) -> Option<BrowserSession> {
        self.db()
            .query_row(
                "SELECT id,name,role,bus,expires,pending FROM browser_sessions
             WHERE NOT pending AND hash=?1 AND expires>unixepoch() AND (role!='admin' OR ?2)",
                params![digest(token), local],
                session,
            )
            .ok()
    }

    pub fn browser_active(&self, id: &str) -> bool {
        self.db()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM browser_sessions
            WHERE id=?1 AND NOT pending AND expires>unixepoch())",
                [id],
                |row| row.get(0),
            )
            .unwrap_or(false)
    }

    pub fn browser_sessions(&self) -> Result<Vec<BrowserSession>> {
        let db = self.db();
        let mut statement = db.prepare(
            "SELECT id,name,role,bus,expires,pending FROM browser_sessions
            WHERE expires>unixepoch() AND NOT (pending AND role='admin') ORDER BY rowid",
        )?;
        let mut list = statement
            .query_map([], session)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let online = self.online.lock().unwrap();
        for row in &mut list {
            row.online = online.contains_key(&row.id);
        }
        Ok(list)
    }

    pub fn revoke_browser(&self, id: &str) -> Result<()> {
        ensure!(
            self.db()
                .execute("DELETE FROM browser_sessions WHERE id=?1", [id])?
                == 1,
            "Session no longer available"
        );
        Ok(())
    }

    pub fn browsers_off(&self) -> Result<()> {
        self.db().execute("DELETE FROM browser_sessions", [])?;
        Ok(())
    }
}

pub struct Connected<'a>(&'a Store, &'a str);
impl<'a> Connected<'a> {
    pub fn new(db: &'a Store, id: &'a str) -> Self {
        *db.online.lock().unwrap().entry(id.into()).or_default() += 1;
        Self(db, id)
    }
}
impl Drop for Connected<'_> {
    fn drop(&mut self) {
        let mut online = self.0.online.lock().unwrap();
        if let Some(count) = online.get_mut(self.1) {
            *count -= 1;
            if *count == 0 {
                online.remove(self.1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_app;
    use serde_json::json;

    #[test]
    fn legacy_browsers_keep_mixer_access_without_admin_privileges() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch("CREATE TABLE credentials(hash TEXT PRIMARY KEY, kind TEXT, name TEXT, expires INTEGER, UNIQUE(kind,name));")?;
        db.execute(
            "INSERT INTO credentials VALUES (?1,'browser','old',unixepoch()+500)",
            [digest("cookie")],
        )?;
        let store = Store::new(db)?;
        let legacy = store.browser("cookie", false).unwrap();
        assert_eq!(legacy.role, "operator");
        assert!(!legacy.allows("arm"));
        assert!(legacy.allows("set"));
        store.revoke_browser(&legacy.id)?;
        assert!(store.browser("cookie", false).is_none());
        Ok(())
    }

    #[test]
    fn independent_invites_reject_reuse_expiry_and_stale_revocation() -> Result<()> {
        let store = Store::new(Connection::open_in_memory()?)?;
        let admin = store.pair()?;
        let lead = store.invite("Lead", "monitor", Some(1))?;
        let keys = store.invite("Keys", "viewer", None)?;
        assert!(store.invite("keys", "operator", None).is_err());
        assert!(store.invite("Unknown", "admin", None).is_err());
        assert!(store.invite("Test", "monitor", Some(7)).is_err());
        assert!(store.invite("Test", "operator", Some(1)).is_err());
        assert!(store.invite("", "viewer", None).is_err());
        assert_ne!(lead.code, keys.code);
        assert!(store.exchange(&admin, false).is_err());
        let host = store.exchange(&admin, true)?;
        assert!(store.browser(&host, false).is_none());
        assert_eq!(store.browser(&host, true).unwrap().role, "admin");
        let token = store.exchange(&lead.code, false)?;
        assert!(store.exchange(&lead.code, false).is_err());
        let user = store.browser(&token, false).unwrap();
        assert_eq!(user.id, lead.id);
        assert_eq!(user.bus, Some(1));
        assert!(store.browser(&lead.id, false).is_none());
        let first = Connected::new(&store, &user.id);
        let last = Connected::new(&store, &user.id);
        drop(first);
        let online = || {
            store
                .browser_sessions()
                .unwrap()
                .into_iter()
                .any(|s| s.id == user.id && s.online)
        };
        assert!(online());
        drop(last);
        assert!(!online());
        store.revoke_browser(&lead.id)?;
        assert!(!store.browser_active(&user.id));
        assert!(store.browser(&token, false).is_none());
        let next = store.invite("Lead", "operator", None)?;
        assert!(store.revoke_browser(&lead.id).is_err());
        store.db().execute(
            "UPDATE browser_sessions SET expires=unixepoch() WHERE id=?1",
            [next.id],
        )?;
        assert!(store.exchange(&next.code, false).is_err());
        let guest = store.exchange(&keys.code, false)?;
        assert_eq!(store.browser(&guest, false).unwrap().role, "viewer");
        assert!(store.browser(&host, true).is_some());
        Ok(())
    }

    #[tokio::test]
    async fn monitor_writes_are_limited_to_input_sends_on_one_unlinked_bus() -> Result<()> {
        let app = test_app().await;
        let invite = app.db.invite("Drummer", "monitor", Some(1))?;
        let user = app
            .db
            .browser(&app.db.exchange(&invite.code, false)?, false)
            .unwrap();
        let send = "/ch/01/mix/01/level";
        let view = user.monitor_view(&*app.state.read().await).unwrap();
        assert!(view.values.contains_key(send));
        assert!(!view.values.contains_key("/ch/01/mix/02/level"));
        assert!(!view.values.contains_key("/lr/mix/fader"));
        assert!(view.profile.is_none() && view.scenes.is_empty());
        let cmd = |path: &str| json!({"action":"set","confirm":true,"changes":[{"path":path,"value":0.2}]});
        app.browser_command(&user, cmd(send)).await?;
        assert_eq!(app.state.read().await.values[send], 0.2);
        for path in [
            "/ch/01/mix/02/level",
            "/rtn/1/mix/01/level",
            "/ch/01/mix/fader",
            "/lr/mix/fader",
            "/bus/1/mix/fader",
            "/ch/01/mix/01/tap",
        ] {
            let mut mixed = cmd(path);
            mixed["changes"]
                .as_array_mut()
                .unwrap()
                .insert(0, json!({"path":send,"value":0.9}));
            assert!(app.browser_command(&user, mixed).await.is_err(), "{path}");
        }
        assert_eq!(app.state.read().await.values[send], 0.2);
        for action in [
            "approve", "arm", "recall", "save", "scene", "disarm", "import",
        ] {
            assert!(
                app.browser_command(&user, json!({"action":action,"confirm":true}))
                    .await
                    .is_err()
            );
        }
        app.state
            .write()
            .await
            .values
            .insert("/config/buslink/1-2".into(), json!(1));
        assert!(app.browser_command(&user, cmd(send)).await.is_err());
        app.state
            .write()
            .await
            .values
            .insert("/config/buslink/1-2".into(), json!(0));
        app.state
            .write()
            .await
            .values
            .insert("/ch/01/mix/01/tap".into(), json!(5));
        assert!(app.browser_command(&user, cmd(send)).await.is_err());
        Ok(())
    }

    #[tokio::test]
    async fn revoked_operator_cannot_write_after_waiting_for_the_mixer() -> Result<()> {
        let app = test_app().await;
        let invite = app.db.invite("Engineer", "operator", None)?;
        let user = app
            .db
            .browser(&app.db.exchange(&invite.code, false)?, false)
            .unwrap();
        let guard = app.serial.lock().await;
        let command = app.browser_command(
            &user,
            json!({"action":"set","changes":[{"path":"/lr/mix/fader","value":0.123}]}),
        );
        tokio::pin!(command);
        tokio::select! {
            biased;
            _ = &mut command => panic!("write should be queued"),
            _ = tokio::task::yield_now()=>{},
        }
        app.db.revoke_browser(&user.id)?;
        drop(guard);
        assert!(command.await.unwrap_err().to_string().contains("revoked"));
        assert_ne!(app.state.read().await.values["/lr/mix/fader"], 0.123);
        Ok(())
    }
}
