use std::{collections::HashSet, path::Path, time::Duration};

use anyhow::{Context, Result, ensure};
use chrono::{Local, NaiveDateTime, TimeZone};
use rusqlite::{Connection, OpenFlags, named_params};

use crate::filter::Kind;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct File {
    pub id: i64,
    pub size: u64,
    pub kind: Kind,
    pub name: String,
    pub cloud: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Message {
    pub id: i64,
    pub guid: String,
    pub sent: bool,
    pub when: NaiveDateTime,
    pub chat: i64,
    pub label: String,
    pub files: Vec<File>,
}

impl Message {
    pub fn direction(&self) -> &'static str {
        if self.sent { "Sent" } else { "Received" }
    }

    #[cfg(feature = "desktop")]
    pub fn title(&self) -> String {
        if self.label.is_empty() {
            format!("Chat #{}", self.chat)
        } else {
            self.label.clone()
        }
    }

    pub fn details_for(&self, filter: &crate::filter::Filter) -> String {
        let Some(file) = self.files.iter().find(|f| filter.file_match(f)) else {
            return "No attachment".into();
        };
        let mut title = if file.name.is_empty() {
            file.kind.label().to_string()
        } else {
            file.name.clone()
        };
        if self.files.len() > 1 {
            title.push_str(&format!("  +{} more", self.files.len() - 1));
        }
        title
    }
}

pub struct Store {
    conn: Connection,
    names: bool,
}

pub fn uuid(guid: &str) -> bool {
    guid.len() == 36
        && guid.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

fn clean(s: String) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(96)
        .collect()
}

fn apple_date(raw: i64) -> Option<NaiveDateTime> {
    let seconds = if raw > 10_000_000_000 {
        raw / 1_000_000_000
    } else {
        raw
    };
    Local
        .timestamp_opt(seconds.checked_add(978_307_200)?, 0)
        .single()
        .map(|d| d.naive_local())
}

impl Store {
    pub fn open(path: &Path, names: bool) -> Result<Self> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|sql| {
            // SQLite reports both a missing index and a privacy denial as CANTOPEN.
            let Err(error) = std::fs::File::open(path) else {
                return anyhow::Error::new(sql).context("Could not open the Messages index. Try again in a moment.");
            };
            let help = match error.kind() {
                std::io::ErrorKind::PermissionDenied => "Access to Messages is blocked. Open BubbleSift.app to set up folder access. Terminal access is separate.",
                std::io::ErrorKind::NotFound => "No local Messages index found. Open Messages, sign in and wait for your messages to load.",
                _ => "Could not read the local Messages index.",
            };
            anyhow::Error::new(error).context(help)
        })?;
        ensure!(
            conn.is_readonly(rusqlite::MAIN_DB)?,
            "Refusing writable database"
        );
        conn.busy_timeout(Duration::from_secs(2))?;
        conn.execute_batch(
            "PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;",
        )?;
        Ok(Self { conn, names })
    }

    pub fn read(&self, id: Option<i64>) -> Result<Vec<Message>> {
        let mut sql = include_str!("scan.sql").to_owned();
        if let Some(id) = id {
            sql.push_str(&format!(" AND m.ROWID={id}"));
        }
        sql.push_str(" ORDER BY m.ROWID, c.ROWID, a.ROWID");
        let mut stmt = self.conn.prepare_cached(&sql).context(
            "Unsupported Messages database layout or unavailable index. No changes were made.",
        )?;
        let mut rows = stmt.query(named_params! {":names":self.names})?;
        let mut messages: Vec<Message> = Vec::new();
        let mut ambiguous = HashSet::new();
        while let Some(row) = rows.next()? {
            let id = row.get(0)?;
            let chat = row.get(3)?;
            if messages.last().is_none_or(|m| m.id != id) {
                let guid: String = row.get(1)?;
                let Some(when) = apple_date(row.get(2)?) else {
                    continue;
                };
                if !uuid(&guid) {
                    continue;
                }
                messages.push(Message {
                    id,
                    guid,
                    sent: row.get(11)?,
                    when,
                    chat,
                    label: clean(row.get(4)?),
                    files: Vec::new(),
                });
            }
            let m = messages.last_mut().unwrap();
            if m.chat != chat {
                ambiguous.insert(id);
                continue;
            }
            if let Some(id) = row.get::<_, Option<i64>>(5)? {
                if m.files.last().is_some_and(|f| f.id == id) {
                    continue;
                }
                let mime: String = row.get(7)?;
                let uti: String = row.get(8)?;
                m.files.push(File {
                    id,
                    size: row.get::<_, i64>(6)?.max(0) as u64,
                    kind: Kind::classify(&mime, &uti),
                    name: clean(row.get(9)?),
                    cloud: row.get(10)?,
                });
            }
        }
        messages.retain(|m| !ambiguous.contains(&m.id));
        Ok(messages)
    }

    pub fn current(&self, m: &Message) -> Result<bool> {
        Ok(self.read(Some(m.id))?.as_slice() == std::slice::from_ref(m))
    }
}
