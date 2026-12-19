use chrono::{DateTime, Duration, Utc};
use rusqlite::{Connection, params};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use thiserror::Error;
use uuid::Uuid;

pub const DEFAULT_MAX_ARCHIVE_ROWS: usize = 50_000;
pub const DEFAULT_MAX_ARCHIVE_BYTES: usize = 100 * 1024 * 1024;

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
    #[error("archive mutex poisoned")]
    LockPoisoned,
    #[error("archive quota exceeded: {max_rows} rows or {max_bytes} bytes")]
    QuotaExceeded { max_rows: usize, max_bytes: usize },
}

pub struct EdgeArchive {
    connection: Mutex<Connection>,
    max_rows: usize,
    max_bytes: usize,
}

impl EdgeArchive {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, ArchiveError> {
        Self::open_with_quota(path, DEFAULT_MAX_ARCHIVE_ROWS, DEFAULT_MAX_ARCHIVE_BYTES)
    }

    pub fn open_with_quota(
        path: impl AsRef<Path>,
        max_rows: usize,
        max_bytes: usize,
    ) -> Result<Self, ArchiveError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "journal_size_limit", 16_777_216_i64)?;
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
            max_rows,
            max_bytes,
        })
    }

    fn lock_conn(&self) -> Result<MutexGuard<'_, Connection>, ArchiveError> {
        self.connection
            .lock()
            .map_err(|_| ArchiveError::LockPoisoned)
    }

    fn over_quota(
        &self,
        connection: &Connection,
        incoming_bytes: usize,
    ) -> Result<bool, ArchiveError> {
        let rows: i64 =
            connection.query_row("SELECT COUNT(*) FROM edge_raw_archive", [], |row| {
                row.get(0)
            })?;
        let bytes: i64 = connection.query_row(
            "SELECT COALESCE(SUM(length(scrubbed_payload)), 0) FROM edge_raw_archive",
            [],
            |row| row.get(0),
        )?;
        Ok(rows >= self.max_rows as i64
            || bytes.saturating_add(incoming_bytes as i64) > self.max_bytes as i64)
    }

    pub fn capture(
        &self,
        channel_id: &str,
        scrubbed_payload: &[u8],
    ) -> Result<String, ArchiveError> {
        if scrubbed_payload.len() > self.max_bytes {
            return Err(ArchiveError::QuotaExceeded {
                max_rows: self.max_rows,
                max_bytes: self.max_bytes,
            });
        }
        let over_quota = {
            let connection = self.lock_conn()?;
            self.over_quota(&connection, scrubbed_payload.len())?
        };
        if over_quota {
            self.prune_expired()?;
        }
        let connection = self.lock_conn()?;
        if self.over_quota(&connection, scrubbed_payload.len())? {
            return Err(ArchiveError::QuotaExceeded {
                max_rows: self.max_rows,
                max_bytes: self.max_bytes,
            });
        }
        let id = Uuid::new_v4().to_string();
        let now = Utc::now();
        let retention_until = now + Duration::days(90);
        connection.execute(
            "INSERT INTO edge_raw_archive (id, channel_id, received_at, scrubbed_payload, status, retention_until) VALUES (?1, ?2, ?3, ?4, 'CAPTURED', ?5)",
            params![id, channel_id, now.to_rfc3339(), scrubbed_payload, retention_until.to_rfc3339()],
        )?;
        Ok(id)
    }

    pub fn prune_expired(&self) -> Result<usize, ArchiveError> {
        let connection = self.lock_conn()?;
        let now = Utc::now().to_rfc3339();
        let count = connection.execute(
            "DELETE FROM edge_raw_archive WHERE retention_until <= ?1 AND sync_status = 'SYNCED'",
            [now],
        )?;
        connection.execute_batch("PRAGMA wal_checkpoint(PASSIVE);")?;
        Ok(count)
    }

    pub fn mark_status(
        &self,
        id: &str,
        status: ArchiveStatus,
        error_reason: Option<&str>,
    ) -> Result<(), ArchiveError> {
        self.lock_conn()?.execute(
            "UPDATE edge_raw_archive SET status = ?1, error_reason = ?2 WHERE id = ?3",
            params![status.as_str(), error_reason, id],
        )?;
        Ok(())
    }

    pub fn pending_reports(&self, limit: u32) -> Result<Vec<ArchiveEntry>, ArchiveError> {
        let connection = self.lock_conn()?;
        let mut statement = connection.prepare("SELECT id, channel_id, received_at, scrubbed_payload, status, sync_status, error_reason FROM edge_raw_archive WHERE sync_status = 'PENDING' ORDER BY received_at LIMIT ?1")?;
        let rows = statement.query_map([limit], entry_from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(ArchiveError::from)
    }

    pub fn replay_candidates(&self, limit: u32) -> Result<Vec<ArchiveEntry>, ArchiveError> {
        let connection = self.lock_conn()?;
        let mut statement = connection.prepare("SELECT id, channel_id, received_at, scrubbed_payload, status, sync_status, error_reason FROM edge_raw_archive WHERE status = 'PARSE_FAILED' AND sync_status IN ('PENDING', 'FAILED') ORDER BY received_at LIMIT ?1")?;
        let rows = statement.query_map([limit], entry_from_row)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(ArchiveError::from)
    }

    pub fn mark_replayed(&self, id: &str) -> Result<(), ArchiveError> {
        self.lock_conn()?.execute("UPDATE edge_raw_archive SET status = 'PARSED', sync_status = 'SYNCED', error_reason = NULL WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn mark_replay_failed(&self, id: &str, error_reason: &str) -> Result<(), ArchiveError> {
        self.lock_conn()?.execute("UPDATE edge_raw_archive SET status = 'PARSE_FAILED', sync_status = 'FAILED', error_reason = ?1 WHERE id = ?2", params![error_reason, id])?;
        Ok(())
    }

    pub fn mark_synced(&self, id: &str) -> Result<(), ArchiveError> {
        self.lock_conn()?.execute(
            "UPDATE edge_raw_archive SET sync_status = 'SYNCED' WHERE id = ?1",
            [id],
        )?;
        Ok(())
    }
}

fn entry_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ArchiveEntry> {
    let received_at: String = row.get(2)?;
    let status: String = row.get(4)?;
    Ok(ArchiveEntry {
        id: row.get(0)?,
        channel_id: row.get(1)?,
        received_at: DateTime::parse_from_rfc3339(&received_at)
            .map(|date| date.with_timezone(&Utc))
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
        assert_eq!(archive.pending_reports(10).unwrap().len(), 1);
    }
}
