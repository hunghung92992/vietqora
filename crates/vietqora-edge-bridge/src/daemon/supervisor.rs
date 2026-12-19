use super::profile::{observation_to_point, parse_with_profile};
use super::{ArchiveReport, DaemonError, EdgeClient};
use crate::archive::{ArchiveEntry, ArchiveStatus, EdgeArchive};
use crate::config::{ChannelConfig, Dialect};
use crate::parser::parse_frame;
use crate::scrubber::{
    assert_scrubbed_zero_pii, fallback_scrub_astm, fallback_scrub_hl7, scrub_astm, scrub_hl7,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

pub const MAX_FRAME_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
struct RemoteCommand {
    id: Uuid,
    command_type: String,
    #[serde(default)]
    payload: Value,
}
#[derive(Debug, Clone, Deserialize)]
struct ReplayPayload {
    #[serde(default)]
    channel_id: Option<Uuid>,
    chain_id: Option<Uuid>,
    equipment_id: Option<Uuid>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default = "default_replay_limit")]
    limit: u32,
}
fn default_replay_limit() -> u32 {
    100
}

pub struct ChannelSupervisor {
    archive: Arc<EdgeArchive>,
    client: EdgeClient,
}
impl ChannelSupervisor {
    pub fn new(archive: Arc<EdgeArchive>, client: EdgeClient) -> Self {
        Self { archive, client }
    }

    pub async fn process_frame(
        &self,
        channel: &ChannelConfig,
        raw: &[u8],
    ) -> Result<(), DaemonError> {
        if raw.len() > MAX_FRAME_BYTES {
            return Err(DaemonError::FrameTooLarge {
                actual: raw.len(),
                max: MAX_FRAME_BYTES,
            });
        }
        let raw_text = String::from_utf8_lossy(raw);
        let (scrubbed, scrub_error) = match channel.dialect {
            Dialect::MindrayHl7 => match scrub_hl7(&raw_text) {
                Ok(value) => (value, None),
                Err(error) => (fallback_scrub_hl7(&raw_text), Some(error.to_string())),
            },
            _ => match scrub_astm(&raw_text) {
                Ok(value) => (value, None),
                Err(error) => (fallback_scrub_astm(&raw_text), Some(error.to_string())),
            },
        };
        assert_scrubbed_zero_pii(&scrubbed)
            .map_err(|error| DaemonError::Command(error.to_string()))?;
        let archive_id = self.archive.capture(&channel.id, scrubbed.as_bytes())?;
        let (status, error_reason) = if let Some(error) = scrub_error {
            (ArchiveStatus::ParseFailed, Some(error))
        } else {
            match parse_frame(&scrubbed) {
                Ok(_) => (ArchiveStatus::Parsed, None),
                Err(error) => (ArchiveStatus::ParseFailed, Some(error.to_string())),
            }
        };
        self.archive
            .mark_status(&archive_id, status, error_reason.as_deref())?;
        let report = ArchiveReport {
            local_archive_id: archive_id,
            channel_id: Some(channel.id.clone()),
            received_at: chrono::Utc::now().to_rfc3339(),
            transport_meta: serde_json::json!({"dialect": format!("{:?}", channel.dialect)}),
            scrubbed_payload: scrubbed.into_bytes(),
            parse_status: status.as_str().to_owned(),
            error_reason,
        };
        assert_scrubbed_zero_pii(std::str::from_utf8(&report.scrubbed_payload).unwrap_or_default())
            .map_err(|error| DaemonError::Command(error.to_string()))?;
        let _ = self.client.report_archive(&report).await?;
        Ok(())
    }

    pub async fn heartbeat_once(
        &self,
        config_version: &mut Option<i32>,
        profiles: &mut HashMap<Uuid, Value>,
    ) -> Result<(), DaemonError> {
        let _ = self.archive.prune_expired();
        let response = self
            .client
            .heartbeat(self.archive.pending_reports(100)?.len() as i32)
            .await?;
        let data = response
            .get("data")
            .ok_or_else(|| DaemonError::Command("heartbeat response thiếu data".to_owned()))?;
        let commands: Vec<RemoteCommand> =
            serde_json::from_value(data.get("commands").cloned().ok_or_else(|| {
                DaemonError::Command("heartbeat response thiếu commands".to_owned())
            })?)
            .map_err(|error| {
                DaemonError::Command(format!("commands response không hợp lệ: {error}"))
            })?;
        let remote_version = data
            .get("config_version")
            .and_then(Value::as_i64)
            .unwrap_or(0) as i32;
        if config_version != &Some(remote_version) {
            let remote = self.client.config().await?;
            profiles.clear();
            for channel in remote.channels {
                profiles.insert(channel.id, channel.dialect_profile);
            }
            *config_version = Some(remote.version);
        }
        for command in commands {
            if command.command_type != "REPLAY_ARCHIVE" {
                continue;
            }
            match self.replay_archive(&command.payload, profiles).await {
                Ok(count) => {
                    self.client
                        .ack(
                            &command.id.to_string(),
                            "SUCCEEDED",
                            Some(&format!("Đã replay {count} archive.")),
                        )
                        .await?;
                }
                Err(error) => {
                    let message = error.to_string();
                    self.client
                        .ack(&command.id.to_string(), "FAILED", Some(&message))
                        .await?;
                }
            }
        }
        Ok(())
    }

    async fn replay_archive(
        &self,
        raw_payload: &Value,
        profiles: &HashMap<Uuid, Value>,
    ) -> Result<usize, DaemonError> {
        let payload: ReplayPayload =
            serde_json::from_value(raw_payload.clone()).map_err(|error| {
                DaemonError::Command(format!("payload REPLAY_ARCHIVE không hợp lệ: {error}"))
            })?;
        let candidates = self.archive.replay_candidates(payload.limit)?;
        let mut replayed = 0;
        let mut failures = Vec::new();
        for entry in candidates {
            if payload
                .channel_id
                .is_some_and(|id| id.to_string() != entry.channel_id)
            {
                continue;
            }
            let result = self.replay_one(&entry, &payload, profiles).await;
            match result {
                Ok(()) => replayed += 1,
                Err(error) => {
                    let message = error.to_string();
                    self.archive.mark_replay_failed(&entry.id, &message)?;
                    failures.push(message);
                }
            }
        }
        if failures.is_empty() {
            Ok(replayed)
        } else {
            Err(DaemonError::Command(format!(
                "{} archive replay thất bại: {}",
                failures.len(),
                failures.join("; ")
            )))
        }
    }

    async fn replay_one(
        &self,
        entry: &ArchiveEntry,
        payload: &ReplayPayload,
        profiles: &HashMap<Uuid, Value>,
    ) -> Result<(), DaemonError> {
        let profile = Uuid::parse_str(&entry.channel_id)
            .ok()
            .and_then(|id| profiles.get(&id))
            .ok_or_else(|| {
                DaemonError::Command(format!(
                    "không có dialect profile cho channel {}",
                    entry.channel_id
                ))
            })?;
        let text = String::from_utf8(entry.scrubbed_payload.clone())
            .map_err(|_| DaemonError::Parse("archive không phải UTF-8".to_owned()))?;
        let parsed = parse_with_profile(profile, &text)?;
        let chain_id = payload
            .chain_id
            .ok_or_else(|| DaemonError::Command("payload thiếu chain_id".to_owned()))?;
        let equipment_id = payload
            .equipment_id
            .ok_or_else(|| DaemonError::Command("payload thiếu equipment_id".to_owned()))?;
        let source = payload.source.as_deref().unwrap_or("ANALYZER");
        let source_message_id = Uuid::parse_str(&entry.id)
            .map_err(|_| DaemonError::Command("archive id không phải UUID".to_owned()))?;
        let points: Vec<Value> = parsed
            .observations
            .iter()
            .map(|observation| {
                observation_to_point(
                    observation,
                    chain_id,
                    equipment_id,
                    source,
                    source_message_id,
                    entry.received_at,
                )
            })
            .collect();
        if points.is_empty() {
            return Err(DaemonError::Parse("archive không có điểm QC".to_owned()));
        }
        self.client.ingest(&entry.id, &points).await?;
        self.archive.mark_replayed(&entry.id)?;
        Ok(())
    }

    pub async fn run_heartbeat_loop(&self) -> Result<(), DaemonError> {
        let mut config_version = None;
        let mut profiles = HashMap::new();
        loop {
            self.heartbeat_once(&mut config_version, &mut profiles)
                .await?;
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    }
}
