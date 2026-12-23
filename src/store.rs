use crate::{State, Values};
use anyhow::{Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::sync::Mutex;

pub struct Store(Mutex<Connection>);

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
            CREATE TABLE IF NOT EXISTS audit(id INTEGER PRIMARY KEY, message TEXT);
            CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value INTEGER);
        ")?;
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
        self.db().execute(
            "INSERT OR REPLACE INTO credentials VALUES (?1,?2,?3,unixepoch()+?4)",
            params![digest(token), kind, name, ttl],
        )?;
        Ok(())
    }
    pub fn pair(&self) -> Result<String> {
        let code = rand::random_range(10_000_000u32..100_000_000).to_string();
        self.issue("code", "pair", &code, 300)?;
        self.db()
            .execute("INSERT OR REPLACE INTO settings VALUES ('attempts',0)", [])?;
        Ok(code)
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
        self.db().execute(
            "DELETE FROM credentials WHERE kind IN ('agent','viewer') AND name=?1",
            [name],
        )?;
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
        self.db().execute(
            "INSERT OR REPLACE INTO settings VALUES ('arm',unixepoch()+?1)",
            [if enabled { 900 } else { 0 }],
        )?;
        Ok(())
    }
    pub fn armed(&self) -> bool {
        self.db()
            .query_row(
                "SELECT value>unixepoch() FROM settings WHERE key='arm'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(false)
    }
    pub fn audit(&self, message: &str) -> Result<()> {
        let db = self.db();
        db.execute(
            "INSERT INTO audit(message) VALUES (time('now') || ' UTC  ' || ?1)",
            [message],
        )?;
        db.execute(
            "DELETE FROM audit WHERE id <= (SELECT max(id) FROM audit)-1000",
            [],
        )?;
        Ok(())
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
        s.viewers = self.strings("SELECT name FROM credentials WHERE kind='viewer' AND expires>unixepoch() ORDER BY name")?;
        s.agents = self.strings(
            "SELECT name FROM credentials WHERE kind IN ('agent','viewer') AND expires>unixepoch() ORDER BY name",
        )?;
        s.activity = self.strings("SELECT message FROM audit ORDER BY id DESC LIMIT 50")?;
        s.armed = self.armed();
        s.pending.retain(|p| {
            s.armed
                && s.agents.contains(&p.agent)
                && !s.viewers.contains(&p.agent)
                && p.created.elapsed().as_secs() < 120
        });
        Ok(())
    }
}
