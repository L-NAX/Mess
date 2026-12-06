use anyhow::Result;
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub from_peer: String,
    pub to_peer: String,
    pub body: String, // на следующем этапе тут будет ciphertext, не plaintext
    pub sent_at: DateTime<Utc>,
}

impl Message {
    pub fn new(from_peer: &str, to_peer: &str, body: &str) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            from_peer: from_peer.to_string(),
            to_peer: to_peer.to_string(),
            body: body.to_string(),
            sent_at: Utc::now(),
        }
    }
}

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open(path: &str) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                from_peer TEXT NOT NULL,
                to_peer TEXT NOT NULL,
                body TEXT NOT NULL,
                sent_at TEXT NOT NULL
            )",
            [],
        )?;
        Ok(Self { conn })
    }

    pub fn save(&self, msg: &Message) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO messages (id, from_peer, to_peer, body, sent_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                msg.id,
                msg.from_peer,
                msg.to_peer,
                msg.body,
                msg.sent_at.to_rfc3339()
            ],
        )?;
        Ok(())
    }

    pub fn history_between(&self, local_peer: &str, peer: &str) -> Result<Vec<Message>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, from_peer, to_peer, body, sent_at FROM messages
             WHERE (from_peer = ?1 AND to_peer = ?2)
                OR (from_peer = ?2 AND to_peer = ?1)
             ORDER BY sent_at ASC",
        )?;
        let rows = stmt.query_map(params![local_peer, peer], |row| {
            let sent_at_str: String = row.get(4)?;
            Ok(Message {
                id: row.get(0)?,
                from_peer: row.get(1)?,
                to_peer: row.get(2)?,
                body: row.get(3)?,
                sent_at: DateTime::parse_from_rfc3339(&sent_at_str)
                    .map_err(|error| rusqlite::Error::FromSqlConversionFailure(
                        4,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    ))?
                    .with_timezone(&Utc),
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }
}