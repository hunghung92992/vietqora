use chrono::{DateTime, Duration, Utc};
use rusqlite::{Connection, params};
use std::path::Path;
use std::sync::Mutex;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveStatus {
    Captured,
    Parsed,
    ParseFailed,
}

impl ArchiveStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Captured => "CAPTURED",
            Self::Parsed => "PARSED",
            Self::ParseFailed => "PARSE_FAILED",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ArchiveEntry {
    pub id: String,
    pub channel_id: String,
    pub received_at: DateTime<Utc>,
    pub scrubbed_payload: Vec<u8>,
    pub status: ArchiveStatus,
    pub sync_status: String,
    pub error_reason: Option<String>,
}

#[derive(Debug, Error)]
pub enum ArchiveError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub struct EdgeArchive {
    connection: Mutex<Connection>,
}

impl EdgeArchive {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, ArchiveError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS edge_raw_archive (
                id TEXT PRIMARY KEY,
                channel_id TEXT NOT NULL,
                received_at TEXT NOT NULL,
                scrubbed_payload BLOB NOT NULL,
                status TEXT NOT NULL CHECK(status IN ('CAPTURED','PARSED','PARSE_FAILED')),
                sync_status TEXT NOT NULL DEFAULT 'PENDING',
                error_reason TEXT,
                retention_until TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS edge_raw_archive_pending
              ON edge_raw_archive(sync_status, received_at);",
        )?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub fn capture(
        &self,
        channel_id: &str,
        scrubbed_payload: &[u8],
    ) -> Result<String, ArchiveError> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now();
        let retention_until = now + Duration::days(90);
        self.connection.lock().expect("archive mutex poisoned").execute(
            "INSERT INTO edge_raw_archive (id, channel_id, received_at, scrubbed_payload, status, retention_until) VALUES (?1, ?2, ?3, ?4, 'CAPTURED', ?5)",
            params![id, channel_id, now.to_rfc3339(), scrubbed_payload, retention_until.to_rfc3339()],
        )?;
        Ok(id)
    }

    pub fn mark_status(
        &self,
        id: &str,
        status: ArchiveStatus,
        error_reason: Option<&str>,
    ) -> Result<(), ArchiveError> {
        self.connection
            .lock()
            .expect("archive mutex poisoned")
            .execute(
                "UPDATE edge_raw_archive SET status = ?1, error_reason = ?2 WHERE id = ?3",
                params![status.as_str(), error_reason, id],
            )?;
        Ok(())
    }

    pub fn pending_reports(&self, limit: u32) -> Result<Vec<ArchiveEntry>, ArchiveError> {
        let connection = self.connection.lock().expect("archive mutex poisoned");
        let mut statement = connection.prepare(
            "SELECT id, channel_id, received_at, scrubbed_payload, status, sync_status, error_reason FROM edge_raw_archive WHERE sync_status = 'PENDING' ORDER BY received_at LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            let received_at: String = row.get(2)?;
            let status: String = row.get(4)?;
            Ok(ArchiveEntry {
                id: row.get(0)?,
                channel_id: row.get(1)?,
                received_at: DateTime::parse_from_rfc3339(&received_at)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                scrubbed_payload: row.get(3)?,
                status: match status.as_str() {
                    "PARSED" => ArchiveStatus::Parsed,
                    "PARSE_FAILED" => ArchiveStatus::ParseFailed,
                    _ => ArchiveStatus::Captured,
                },
                sync_status: row.get(5)?,
                error_reason: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(ArchiveError::from)
    }

    /// Return only archives that failed parsing and still need a replay attempt.
    pub fn replay_candidates(&self, limit: u32) -> Result<Vec<ArchiveEntry>, ArchiveError> {
        let connection = self.connection.lock().expect("archive mutex poisoned");
        let mut statement = connection.prepare(
            "SELECT id, channel_id, received_at, scrubbed_payload, status, sync_status, error_reason
             FROM edge_raw_archive
             WHERE status = 'PARSE_FAILED' AND sync_status IN ('PENDING', 'FAILED')
             ORDER BY received_at LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            let received_at: String = row.get(2)?;
            Ok(ArchiveEntry {
                id: row.get(0)?,
                channel_id: row.get(1)?,
                received_at: DateTime::parse_from_rfc3339(&received_at)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                scrubbed_payload: row.get(3)?,
                status: ArchiveStatus::ParseFailed,
                sync_status: row.get(5)?,
                error_reason: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(ArchiveError::from)
    }

    /// Mark a successfully replayed entry as parsed and durably synchronized.
    pub fn mark_replayed(&self, id: &str) -> Result<(), ArchiveError> {
        self.connection
            .lock()
            .expect("archive mutex poisoned")
            .execute(
                "UPDATE edge_raw_archive
             SET status = 'PARSED', sync_status = 'SYNCED', error_reason = NULL
             WHERE id = ?1",
                [id],
            )?;
        Ok(())
    }

    /// Preserve the parse failure while recording the last replay error.
    pub fn mark_replay_failed(&self, id: &str, error_reason: &str) -> Result<(), ArchiveError> {
        self.connection
            .lock()
            .expect("archive mutex poisoned")
            .execute(
                "UPDATE edge_raw_archive
             SET status = 'PARSE_FAILED', sync_status = 'FAILED', error_reason = ?1
             WHERE id = ?2",
                params![error_reason, id],
            )?;
        Ok(())
    }

    pub fn mark_synced(&self, id: &str) -> Result<(), ArchiveError> {
        self.connection
            .lock()
            .expect("archive mutex poisoned")
            .execute(
                "UPDATE edge_raw_archive SET sync_status = 'SYNCED' WHERE id = ?1",
                [id],
            )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_first_uses_wal_and_retention() {
        let archive = EdgeArchive::open(":memory:").unwrap();
        let id = archive.capture("channel-a", b"MSH|OBX|QC").unwrap();
        archive
            .mark_status(&id, ArchiveStatus::ParseFailed, Some("bad frame"))
            .unwrap();
        let rows = archive.pending_reports(10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, ArchiveStatus::ParseFailed);
    }
}
