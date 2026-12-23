use crate::{Agent, State, Values};
use anyhow::{Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

pub struct Store(Mutex<Connection>);

#[derive(Clone)]
pub struct Access {
    pub name: String,
    pub read_only: bool,
    pub expires: i64,
    pub last_seen: Option<i64>,
    pub(crate) identity: String,
}

/// A capability tied to one credential and one arming interval. It stays
/// local, including when a proposal is sent to browsers for review.
#[derive(Clone)]
pub struct Permit {
    db: Arc<Store>,
    pub(crate) agent: Agent,
}

impl Permit {
    pub fn check(&self) -> Result<()> {
        let valid: bool = self.db.db().query_row(
            "SELECT EXISTS(SELECT 1 FROM credentials WHERE hash=?1 AND name=?2
             AND kind='agent' AND expires>unixepoch()
             AND (SELECT value FROM settings WHERE key='arm')>unixepoch()
             AND (SELECT value FROM settings WHERE key='session')=?3)",
            params![self.agent.identity, self.agent.name, self.agent.session],
            |row| row.get(0),
        )?;
        ensure!(valid, "Agent control disarmed, expired or revoked");
        Ok(())
    }
}

fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s))
}

pub fn secret() -> String {
    use rand::Rng;
    rand::rng()
        .sample_iter(rand::distr::Alphanumeric)
        .take(48)
        .map(char::from)
        .collect()
}

pub fn name_ok(name: &str) -> Result<()> {
    ensure!(
        !name.trim().is_empty() && name.len() <= 96 && !name.chars().any(char::is_control),
        "Invalid name"
    );
    Ok(())
}

impl Store {
    pub fn new(db: Connection) -> Result<Self> {
        db.busy_timeout(std::time::Duration::from_secs(2))?;
        db.execute_batch("
            CREATE TABLE IF NOT EXISTS scenes(name TEXT PRIMARY KEY, body TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS credentials(hash TEXT PRIMARY KEY, kind TEXT, name TEXT, expires INTEGER, UNIQUE(kind,name));
            CREATE TABLE IF NOT EXISTS audit(id INTEGER PRIMARY KEY, message TEXT, mcp INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value INTEGER);
        ")?;
        // Preserve the combined activity feed on installations predating the supervisor.
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('audit') WHERE name='mcp')",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            db.execute(
                "ALTER TABLE audit ADD COLUMN mcp INTEGER NOT NULL DEFAULT 0",
                [],
            )?;
        }
        Ok(Self(Mutex::new(db)))
    }
    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.0.lock().unwrap()
    }
    pub fn save(&self, name: &str, values: &Values, overwrite: bool) -> Result<()> {
        name_ok(name)?;
        ensure!(!values.is_empty(), "No supported parameters selected");
        let body = serde_json::to_string(values)?;
        let sql = if overwrite {
            "INSERT OR REPLACE INTO scenes VALUES (?1,?2)"
        } else {
            "INSERT OR IGNORE INTO scenes VALUES (?1,?2)"
        };
        ensure!(
            self.db().execute(sql, params![name, body])? == 1,
            "Scene already exists. Confirm overwrite."
        );
        Ok(())
    }
    pub fn scene(&self, name: &str) -> Result<Values> {
        let body: String =
            self.db()
                .query_row("SELECT body FROM scenes WHERE name=?1", [name], |r| {
                    r.get(0)
                })?;
        Ok(serde_json::from_str(&body)?)
    }
    pub fn delete(&self, name: &str) -> Result<()> {
        self.db()
            .execute("DELETE FROM scenes WHERE name=?1", [name])?;
        Ok(())
    }
    pub fn issue(&self, kind: &str, name: &str, token: &str, ttl: i64) -> Result<()> {
        name_ok(name)?;
        let agent = matches!(kind, "agent" | "viewer");
        {
            let mut db = self.db();
            let tx = db.transaction()?;
            if agent {
                tx.execute(
                    "DELETE FROM credentials WHERE kind IN ('agent','viewer') AND name=?1",
                    [name],
                )?;
                tx.execute("DELETE FROM settings WHERE key='seen:'||?1", [name])?;
            }
            tx.execute(
                "INSERT OR REPLACE INTO credentials VALUES (?1,?2,?3,unixepoch()+?4)",
                params![digest(token), kind, name, ttl],
            )?;
            tx.commit()?;
        }
        if agent {
            self.mcp_audit(&format!("Issued {kind} access to {name}"))?;
        }
        Ok(())
    }
    pub fn identify(&self, token: &str) -> Option<Agent> {
        let hash = digest(token);
        self.db()
            .query_row(
                "SELECT name,coalesce((SELECT value FROM settings WHERE key='session'),0)
             FROM credentials WHERE hash=?1 AND kind IN ('agent','viewer') AND expires>unixepoch()",
                [&hash],
                |r| {
                    Ok(Agent {
                        name: r.get(0)?,
                        identity: hash.clone(),
                        session: r.get(1)?,
                    })
                },
            )
            .ok()
    }
    pub fn permit(self: &Arc<Self>, name: &str) -> Result<Permit> {
        let agent = self
            .db()
            .query_row(
                "SELECT hash,(SELECT value FROM settings WHERE key='session') FROM credentials
             WHERE name=?1 AND kind='agent' AND expires>unixepoch()
             AND (SELECT value FROM settings WHERE key='arm')>unixepoch()",
                [name],
                |r| {
                    Ok(Agent {
                        name: name.to_owned(),
                        identity: r.get(0)?,
                        session: r.get(1)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| anyhow::anyhow!("Agent control is disarmed or read-only"))?;
        Ok(Permit {
            db: self.clone(),
            agent,
        })
    }
    pub fn pair(&self) -> Result<String> {
        let code = rand::random_range(10_000_000u32..100_000_000).to_string();
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO credentials VALUES (?1,'code','pair',unixepoch()+300)",
            [digest(&code)],
        )?;
        tx.execute("INSERT OR REPLACE INTO settings VALUES ('attempts',0)", [])?;
        tx.commit()?;
        Ok(code)
    }
    // Query the live row so the dashboard also notices use, lockout, revocation
    // and replacement by a second local process. We never persist a cleartext code.
    pub fn pair_seconds(&self, code: &str) -> Result<Option<u64>> {
        Ok(self
            .db()
            .query_row(
                "SELECT expires-unixepoch() FROM credentials
             WHERE kind='code' AND hash=?1 AND expires>unixepoch()
             AND (SELECT value FROM settings WHERE key='attempts')<8",
                [digest(code)],
                |row| row.get::<_, u32>(0).map(u64::from),
            )
            .optional()?)
    }
    pub fn last_mixer(&self) -> Result<Option<IpAddr>> {
        Self::read_last_mixer(&self.db())
    }
    pub fn read_last_mixer(db: &Connection) -> Result<Option<IpAddr>> {
        let ip: Option<String> = db
            .query_row(
                "SELECT value FROM settings WHERE key='last_mixer'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(ip.map(|ip| ip.parse()).transpose()?)
    }
    pub fn remember_mixer(&self, ip: IpAddr) -> Result<()> {
        self.db().execute(
            "INSERT OR REPLACE INTO settings VALUES ('last_mixer',?1)",
            [ip.to_string()],
        )?;
        Ok(())
    }
    pub fn exchange(&self, code: &str) -> Result<String> {
        {
            let db = self.db();
            if db.execute(
                "UPDATE settings SET value=value+1 WHERE key='attempts' AND value<8",
                [],
            )? == 0
                || db.execute(
                    "DELETE FROM credentials WHERE kind='code' AND hash=?1 AND expires>unixepoch()",
                    [digest(code)],
                )? == 0
            {
                bail!("Invalid or expired pairing code")
            }
        }
        let session = secret();
        self.issue("browser", &secret(), &session, 60 * 60 * 24 * 30)?;
        Ok(session)
    }
    pub fn authenticate(&self, kind: &str, token: &str) -> Option<String> {
        self.db()
            .query_row(
                "SELECT name FROM credentials WHERE kind=?1 AND hash=?2 AND expires>unixepoch()",
                params![kind, digest(token)],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()
    }
    pub fn revoke(&self, name: &str) -> Result<()> {
        self.revoke_if(name, None)
    }
    pub fn revoke_if(&self, name: &str, identity: Option<&str>) -> Result<()> {
        let removed = self.db().execute(
            "DELETE FROM credentials WHERE kind IN ('agent','viewer') AND name=?1
             AND (?2 IS NULL OR hash=?2)",
            params![name, identity],
        )?;
        ensure!(
            removed > 0 || identity.is_none(),
            "Agent access has changed"
        );
        if removed > 0 {
            self.mcp_audit(&format!("Revoked access for {name}"))?;
        }
        Ok(())
    }
    pub fn browsers_off(&self) -> Result<()> {
        self.db().execute(
            "DELETE FROM credentials WHERE kind IN ('browser','code')",
            [],
        )?;
        Ok(())
    }
    pub fn arm(&self, enabled: bool) -> Result<()> {
        // Replace the session even on a rapid disarm/rearm in the same second.
        let was_armed = self.armed();
        self.db().execute(
            "INSERT OR REPLACE INTO settings VALUES
             ('arm', CASE WHEN ?1 THEN unixepoch()+900 ELSE 0 END), ('session',random())",
            [enabled],
        )?;
        if enabled || was_armed {
            self.mcp_audit(if enabled {
                "Writes armed for 15 minutes"
            } else {
                "Writes disarmed"
            })?;
        }
        Ok(())
    }
    fn arm_until(&self) -> Result<i64> {
        Ok(self
            .db()
            .query_row(
                "SELECT value FROM settings WHERE key='arm' AND value>unixepoch()",
                [],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0))
    }
    pub fn armed(&self) -> bool {
        self.arm_until().is_ok_and(|deadline| deadline > 0)
    }
    pub fn tool_activity(&self, agent: &Agent, tool: &str, outcome: &str) -> Result<()> {
        // A call may finish after a credential was revoked and reissued.
        // Do not attribute that use to the new credential with the same name.
        self.db().execute(
            "INSERT OR REPLACE INTO settings
             SELECT 'seen:'||name, unixepoch() FROM credentials WHERE hash=?1",
            [&agent.identity],
        )?;
        self.mcp_audit(&format!("{} · {tool} · {outcome}", agent.name))
    }
    pub fn mcp_audit(&self, message: &str) -> Result<()> {
        self.log(message, true)
    }
    pub fn audit(&self, message: &str) -> Result<()> {
        self.log(message, false)
    }
    fn log(&self, message: &str, mcp: bool) -> Result<()> {
        let db = self.db();
        db.execute(
            "INSERT INTO audit(message,mcp) VALUES (time('now') || ' UTC  ' || ?1,?2)",
            params![message, mcp],
        )?;
        db.execute(
            "DELETE FROM audit WHERE id <= (SELECT max(id) FROM audit)-1000",
            [],
        )?;
        Ok(())
    }
    fn access(&self) -> Result<Vec<Access>> {
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT name,kind='viewer',expires,(SELECT value FROM settings WHERE key='seen:'||name),hash
             FROM credentials WHERE kind IN ('agent','viewer') AND expires>unixepoch()
             ORDER BY name COLLATE NOCASE, name"
        )?;
        Ok(stmt
            .query_map([], |r| {
                Ok(Access {
                    name: r.get(0)?,
                    read_only: r.get(1)?,
                    expires: r.get(2)?,
                    last_seen: r.get(3)?,
                    identity: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
    fn strings(&self, query: &str) -> Result<Vec<String>> {
        let db = self.db();
        let mut stmt = db.prepare(query)?;
        Ok(stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn refresh(&self, s: &mut State) -> Result<()> {
        s.scenes = self.strings("SELECT name FROM scenes ORDER BY name COLLATE NOCASE")?;
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let deadline = self.arm_until()?;
        if s.arm_until > 0 && s.arm_until <= now {
            self.mcp_audit("Agent write permission expired")?;
        }
        s.arm_until = deadline;
        s.armed = deadline > 0;
        for old in s.access.iter().filter(|a| a.expires <= now) {
            self.mcp_audit(&format!("Access expired for {}", old.name))?;
        }
        s.access = self.access()?;
        s.viewers = s
            .access
            .iter()
            .filter(|a| a.read_only)
            .map(|a| a.name.clone())
            .collect();
        s.agents = s.access.iter().map(|a| a.name.clone()).collect();
        s.pending.retain(|p| {
            let expired = p.seconds_left() == 0;
            let keep = !expired && s.connected && s.armed && p.permit.check().is_ok();
            if !keep {
                let reason = if expired { "expired" } else { "cancelled" };
                let _ = self.mcp_audit(&format!(
                    "{} · request {reason} ({} changes)",
                    p.agent,
                    p.changes.len()
                ));
            }
            keep
        });
        s.activity = self.strings("SELECT message FROM audit ORDER BY id DESC LIMIT 50")?;
        s.mcp_activity =
            self.strings("SELECT message FROM audit WHERE mcp=1 ORDER BY id DESC LIMIT 100")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_tracks_expiry_use_revocation_and_lockout() -> Result<()> {
        let db = Store::new(Connection::open_in_memory()?)?;
        let code = db.pair()?;
        assert!(matches!(db.pair_seconds(&code)?, Some(1..=300)));
        db.exchange(&code)?;
        assert_eq!(db.pair_seconds(&code)?, None);
        let code = db.pair()?;
        db.db().execute(
            "UPDATE credentials SET expires=unixepoch() WHERE kind='code'",
            [],
        )?;
        assert_eq!(db.pair_seconds(&code)?, None);
        let code = db.pair()?;
        for _ in 0..8 {
            assert!(db.exchange("wrong").is_err());
        }
        assert_eq!(db.pair_seconds(&code)?, None);
        let renewed = db.pair()?;
        assert!(db.pair_seconds(&renewed)?.is_some());
        db.browsers_off()?;
        assert_eq!(db.pair_seconds(&renewed)?, None);
        Ok(())
    }

    #[test]
    fn last_mixer_is_per_store() -> Result<()> {
        let db = Store::new(Connection::open_in_memory()?)?;
        assert_eq!(db.last_mixer()?, None);
        for address in ["192.0.2.1", "::1"] {
            let ip = address.parse()?;
            db.remember_mixer(ip)?;
            assert_eq!(db.last_mixer()?, Some(ip));
        }
        Ok(())
    }

    #[test]
    fn migrate_existing_audit_and_preserve_private_credentials() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "CREATE TABLE audit(id INTEGER PRIMARY KEY,message TEXT);
            INSERT INTO audit(message) VALUES ('old event');",
        )?;
        let db = Store::new(conn)?;
        db.issue("viewer", "monitor", "private", 120)?;
        db.tool_activity(&db.identify("private").unwrap(), "get_channel", "succeeded")?;
        let mut state = State::default();
        db.refresh(&mut state)?;
        assert_eq!(state.activity.last().unwrap(), "old event");
        assert!(!state.mcp_activity.iter().any(|e| e == "old event"));
        assert_eq!(state.viewers, ["monitor"]);
        assert!(state.access[0].last_seen.is_some());
        let serialized = serde_json::to_string(&state)?;
        assert!(!serialized.contains(&digest("private")) && !serialized.contains("private"));
        Ok(())
    }

    #[tokio::test]
    async fn expiry_clears_the_grant_and_pending_requests() -> Result<()> {
        let app = crate::test_app().await;
        app.db.issue("agent", "mix", "token", 3600)?;
        app.db.arm(true)?;
        let edit =
            serde_json::json!({"action":"set","changes":[{"path":"/headamp/01/gain","value":0.4}]});
        app.command(app.db.identify("token"), edit.clone()).await?;
        let permit = app.db.permit("mix")?;
        let mut state = app.state.write().await;
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        assert!((898..=900).contains(&(state.arm_until - now)));
        assert_eq!(state.pending.len(), 1);
        state.arm_until = now;
        app.db
            .db()
            .execute("UPDATE settings SET value=unixepoch() WHERE key='arm'", [])?;
        assert!(permit.check().is_err());
        app.db.refresh(&mut state)?;
        assert!(!state.armed && state.pending.is_empty());
        assert!(
            state
                .mcp_activity
                .iter()
                .any(|s| s.contains("permission expired"))
        );
        assert!(app.db.identify("token").is_some());
        drop(state);
        app.db.arm(true)?;
        app.command(app.db.identify("token"), edit).await?;
        let permit = app.db.permit("mix")?;
        let mut state = app.state.write().await;
        state.access[0].expires = now;
        app.db.db().execute(
            "UPDATE credentials SET expires=unixepoch() WHERE kind='agent'",
            [],
        )?;
        app.db.refresh(&mut state)?;
        assert!(state.armed && state.pending.is_empty() && state.access.is_empty());
        assert!(permit.check().is_err() && app.db.identify("token").is_none());
        assert!(
            state
                .mcp_activity
                .iter()
                .any(|s| s.contains("Access expired for mix"))
        );
        Ok(())
    }
}
