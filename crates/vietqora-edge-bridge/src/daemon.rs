use crate::archive::{ArchiveEntry, ArchiveStatus, EdgeArchive};
use crate::config::{ChannelConfig, EdgeConfig};
use crate::parser::{Observation, ParsedFrame, parse_frame};
use crate::scrubber::{scrub_astm, scrub_hl7};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum DaemonError {
    #[error("archive: {0}")]
    Archive(#[from] crate::archive::ArchiveError),
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("parse: {0}")]
    Parse(String),
    #[error("command: {0}")]
    Command(String),
}

#[derive(Clone)]
pub struct EdgeClient {
    http: Client,
    base_url: String,
    token: String,
}

impl EdgeClient {
    pub fn new(config: &EdgeConfig) -> Self {
        Self {
            http: Client::new(),
            base_url: config.server_url.trim_end_matches('/').to_owned(),
            token: config.agent_token.clone(),
        }
    }

    async fn get(&self, path: &str) -> Result<Value, DaemonError> {
        Ok(self
            .http
            .get(format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn heartbeat(&self, pending_offline_count: i32) -> Result<Value, DaemonError> {
        Ok(self
            .http
            .post(format!(
                "{}/api/v1/lis-bridge/edge/heartbeat",
                self.base_url
            ))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({
                "daemon_version": "0.1.0",
                "scanned_ports": [],
                "pending_offline_count": pending_offline_count
            }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn config(&self) -> Result<RemoteConfig, DaemonError> {
        let response = self.get("/api/v1/lis-bridge/edge/config").await?;
        let data = response
            .get("data")
            .ok_or_else(|| DaemonError::Command("config response thiếu data".to_owned()))?;
        let channels: Vec<RemoteChannel> =
            serde_json::from_value(data.clone()).map_err(|error| {
                DaemonError::Command(format!("config response không hợp lệ: {error}"))
            })?;
        let version = response
            .get("meta")
            .and_then(|meta| meta.get("config_version"))
            .and_then(Value::as_i64)
            .unwrap_or(0) as i32;
        Ok(RemoteConfig { version, channels })
    }

    pub async fn report_archive(&self, report: &ArchiveReport) -> Result<Value, DaemonError> {
        Ok(self
            .http
            .post(format!(
                "{}/api/v1/lis-bridge/edge/archive/report",
                self.base_url
            ))
            .bearer_auth(&self.token)
            .json(report)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn ack(
        &self,
        command_id: &str,
        status: &str,
        result_message: Option<&str>,
    ) -> Result<Value, DaemonError> {
        Ok(self
            .http
            .post(format!(
                "{}/api/v1/lis-bridge/edge/commands/{command_id}/ack",
                self.base_url
            ))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({
                "status": status,
                "result_message": result_message
            }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn ingest(
        &self,
        idempotency_key: &str,
        points: &[Value],
    ) -> Result<Value, DaemonError> {
        Ok(self
            .http
            .post(format!("{}/api/v1/lis-bridge/edge/ingest", self.base_url))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({
                "idempotency_key": idempotency_key,
                "points": points
            }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RemoteConfig {
    pub version: i32,
    pub channels: Vec<RemoteChannel>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RemoteChannel {
    pub id: Uuid,
    pub dialect_profile: Value,
}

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

#[derive(Debug, Serialize)]
pub struct ArchiveReport {
    pub local_archive_id: String,
    pub channel_id: Option<String>,
    pub received_at: String,
    pub transport_meta: Value,
    pub scrubbed_payload: Vec<u8>,
    pub parse_status: String,
    pub error_reason: Option<String>,
}

pub struct ChannelSupervisor {
    archive: Arc<EdgeArchive>,
    client: EdgeClient,
}

impl ChannelSupervisor {
    pub fn new(archive: Arc<EdgeArchive>, client: EdgeClient) -> Self {
        Self { archive, client }
    }

    /// Capture and scrub before parsing. A failure is durable and reportable.
    pub async fn process_frame(
        &self,
        channel: &ChannelConfig,
        raw: &[u8],
    ) -> Result<(), DaemonError> {
        let raw_text = String::from_utf8_lossy(raw);
        let (scrubbed, scrub_error) = match channel.dialect {
            crate::config::Dialect::MindrayHl7 => match scrub_hl7(&raw_text) {
                Ok(value) => (value, None),
                Err(error) => (fallback_scrub_hl7(&raw_text), Some(error.to_string())),
            },
            _ => match scrub_astm(&raw_text) {
                Ok(value) => (value, None),
                Err(error) => (fallback_scrub_astm(&raw_text), Some(error.to_string())),
            },
        };
        // Capture-first applies even when scrubbing/parsing fails. The fallback
        // removes patient records but retains malformed QC framing for replay.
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
        let _ = self.client.report_archive(&report).await?;
        Ok(())
    }

    /// Run one heartbeat and process all commands returned by that heartbeat.
    /// Keeping this as a single-shot operation makes the worker deterministic and
    /// lets service wrappers stop cleanly between iterations.
    pub async fn heartbeat_once(
        &self,
        config_version: &mut Option<i32>,
        profiles: &mut HashMap<Uuid, Value>,
    ) -> Result<(), DaemonError> {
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
            let result = self.replay_archive(&command.payload, profiles).await;
            match result {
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
        let channel_filter = payload.channel_id.map(|id| id.to_string());
        let profile_for = |entry: &ArchiveEntry| {
            channel_filter
                .as_deref()
                .or(Some(entry.channel_id.as_str()))
                .and_then(|id| Uuid::parse_str(id).ok())
                .and_then(|id| profiles.get(&id))
        };

        for entry in candidates {
            if channel_filter
                .as_deref()
                .is_some_and(|channel_id| channel_id != entry.channel_id)
            {
                continue;
            }
            let result = (|| async {
                let profile = profile_for(&entry).ok_or_else(|| {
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
                    .into_iter()
                    .map(|observation| {
                        observation_to_point(
                            &observation,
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
                Ok::<(), DaemonError>(())
            })()
            .await;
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

fn fallback_scrub_hl7(raw: &str) -> String {
    raw.split(['\r', '\n'])
        .filter(|segment| {
            let kind = segment.split('|').next().unwrap_or_default();
            kind != "PID" && kind != "P"
        })
        .collect::<Vec<_>>()
        .join("\r")
}

fn fallback_scrub_astm(raw: &str) -> String {
    raw.split(['\r', '\n'])
        .map(|record| record.trim_matches(['\u{02}', '\u{03}', '\u{17}']))
        .filter(|record| !record.starts_with('P'))
        .collect::<Vec<_>>()
        .join("\r")
}

fn observation_to_point(
    observation: &Observation,
    chain_id: Uuid,
    equipment_id: Uuid,
    source: &str,
    source_message_id: Uuid,
    measured_at: chrono::DateTime<chrono::Utc>,
) -> Value {
    serde_json::json!({
        "chain_id": chain_id,
        "source": source,
        "source_message_id": source_message_id,
        "measured_at": measured_at,
        "value": observation.value,
        "qual_value": Value::Null,
        "equipment_id": equipment_id,
        "raw_test_code": observation.test_code,
        "qc_sample_pattern": Value::Null,
        "raw_level_code": observation.level,
    })
}

fn parse_with_profile(profile: &Value, frame: &str) -> Result<ParsedFrame, DaemonError> {
    let dialect = profile
        .get("dialect")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_uppercase();
    if !matches!(dialect.as_str(), "CUSTOM" | "CUSTOM_REGEX") {
        if let Ok(parsed) = parse_frame(frame) {
            return Ok(parsed);
        }
    }
    let format = profile
        .get("message_format")
        .and_then(Value::as_str)
        .or_else(|| profile.get("dialect").and_then(Value::as_str))
        .unwrap_or("CUSTOM")
        .to_ascii_uppercase();
    let field_separator = profile
        .get("field_separator")
        .and_then(Value::as_str)
        .unwrap_or("|");
    let segment_terminator = profile
        .get("segment_terminator")
        .and_then(Value::as_str)
        .unwrap_or("\r");
    let mut observations = Vec::new();
    for record in frame
        .split(segment_terminator)
        .filter(|record| !record.is_empty())
    {
        let fields: Vec<&str> = record
            .trim_matches(['\u{0b}', '\u{1c}', '\r', '\n'])
            .split(field_separator)
            .collect();
        if format == "HL7" && fields.first() == Some(&"OBX") && fields.len() > 5 {
            observations.push(Observation {
                test_code: fields[3]
                    .split('^')
                    .next()
                    .unwrap_or(fields[3])
                    .trim()
                    .to_owned(),
                raw_value: fields[5].trim().to_owned(),
                value: fields[5].trim().parse().ok(),
                unit: fields.get(6).map(|value| (*value).to_owned()),
                level: None,
            });
        } else if format == "ASTM" && fields.first() == Some(&"R") && fields.len() > 3 {
            observations.push(Observation {
                test_code: fields[2]
                    .split('^')
                    .next()
                    .unwrap_or(fields[2])
                    .trim()
                    .to_owned(),
                raw_value: fields[3].trim().to_owned(),
                value: fields[3].trim().parse().ok(),
                unit: fields.get(4).map(|value| (*value).to_owned()),
                level: None,
            });
        }
    }
    if observations.is_empty() {
        return Err(DaemonError::Parse(format!(
            "dialect {format} không đọc được archive"
        )));
    }
    Ok(ParsedFrame {
        format: if format == "HL7" { "HL7" } else { "ASTM" },
        observations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::{ArchiveStatus, EdgeArchive};
    use crate::config::{ChannelConfig, Dialect, EdgeConfig, Transport};
    use std::path::PathBuf;

    #[allow(dead_code)]
    fn config(server_url: &str) -> EdgeConfig {
        EdgeConfig {
            server_url: server_url.to_owned(),
            agent_token: "token".to_owned(),
            archive_path: PathBuf::from(":memory:"),
            channels: Vec::new(),
        }
    }

    #[test]
    fn custom_profile_recovers_malformed_astm_separator() {
        let profile = serde_json::json!({
            "dialect": "CUSTOM",
            "message_format": "ASTM",
            "field_separator": ";",
            "segment_terminator": "\r"
        });
        let parsed = parse_with_profile(&profile, "R;1;QC-GLU^Glucose;5.2;mmol/L\r").unwrap();
        assert_eq!(parsed.observations[0].test_code, "QC-GLU");
        assert_eq!(parsed.observations[0].value, Some(5.2));
    }

    #[test]
    fn malformed_frame_is_captured_before_parse_failure() {
        let archive = EdgeArchive::open(":memory:").unwrap();
        let id = archive
            .capture("channel-a", b"R;1;QC-GLU^Glucose;5.2")
            .unwrap();
        archive
            .mark_status(&id, ArchiveStatus::ParseFailed, Some("invalid ASTM frame"))
            .unwrap();
        assert_eq!(archive.replay_candidates(10).unwrap().len(), 1);
    }

    #[allow(dead_code)]
    fn _channel() -> ChannelConfig {
        ChannelConfig {
            id: "channel-a".to_owned(),
            name: "test".to_owned(),
            transport: Transport::DropFolder {
                path: "/tmp".into(),
                pattern: "*".into(),
            },
            dialect: Dialect::CustomRegex,
            enabled: true,
        }
    }

    #[tokio::test]
    async fn malformed_archive_is_replayed_after_dialect_hot_reload_and_acked() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let channel_id = Uuid::new_v4();
        let command_id = Uuid::new_v4();
        let chain_id = Uuid::new_v4();
        let equipment_id = Uuid::new_v4();
        let ack_count = Arc::new(AtomicUsize::new(0));
        let ack_count_server = Arc::clone(&ack_count);
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut request = Vec::new();
                let mut buffer = [0_u8; 4096];
                let request_end = loop {
                    let read = stream.read(&mut buffer).await.unwrap();
                    if read == 0 {
                        break None;
                    }
                    request.extend_from_slice(&buffer[..read]);
                    if let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                        break Some(end + 4);
                    }
                    if request.len() > 64 * 1024 {
                        break None;
                    }
                };
                let Some(end) = request_end else { continue };
                let header_text = String::from_utf8_lossy(&request[..end]).into_owned();
                let path = header_text
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or_default()
                    .to_owned();
                let body_len = header_text
                    .lines()
                    .find_map(|line| {
                        line.strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                while request.len() < end + body_len {
                    let read = stream.read(&mut buffer).await.unwrap();
                    if read == 0 {
                        break;
                    }
                    request.extend_from_slice(&buffer[..read]);
                }
                let body = match path.as_str() {
                    "/api/v1/lis-bridge/edge/heartbeat" => serde_json::json!({
                        "success": true,
                        "data": {
                            "agent_id": Uuid::new_v4(),
                            "daemon_version": "0.1.0",
                            "config_version": 2,
                            "commands": [{
                                "id": command_id,
                                "command_type": "REPLAY_ARCHIVE",
                                "payload": {
                                    "channel_id": channel_id,
                                    "chain_id": chain_id,
                                    "equipment_id": equipment_id,
                                    "source": "ANALYZER",
                                    "limit": 10
                                }
                            }]
                        }
                    }),
                    "/api/v1/lis-bridge/edge/config" => serde_json::json!({
                        "success": true,
                        "data": [{
                            "id": channel_id,
                            "dialect_profile": {
                                "dialect": "CUSTOM",
                                "message_format": "ASTM",
                                "field_separator": ";",
                                "segment_terminator": "\r"
                            }
                        }],
                        "meta": {"config_version": 2}
                    }),
                    "/api/v1/lis-bridge/edge/archive/report" => {
                        serde_json::json!({"success": true, "data": {"archive_entry_id": Uuid::new_v4()}})
                    }
                    "/api/v1/lis-bridge/edge/ingest" => {
                        serde_json::json!({"success": true, "data": {"batch_id": Uuid::new_v4(), "staged": 1, "quarantined": 0}})
                    }
                    path if path.starts_with("/api/v1/lis-bridge/edge/commands/") => {
                        ack_count_server.fetch_add(1, Ordering::SeqCst);
                        serde_json::json!({"success": true, "data": {"acknowledged": true}})
                    }
                    _ => serde_json::json!({"success": false}),
                };
                let payload = body.to_string();
                let response = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                    payload.len(),
                    payload
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });

        let archive = Arc::new(EdgeArchive::open(":memory:").unwrap());
        let config = EdgeConfig {
            server_url: format!("http://{address}"),
            agent_token: "edge-test-token".to_owned(),
            archive_path: PathBuf::from(":memory:"),
            channels: Vec::new(),
        };
        let supervisor = ChannelSupervisor::new(Arc::clone(&archive), EdgeClient::new(&config));
        let channel = ChannelConfig {
            id: channel_id.to_string(),
            name: "malformed ASTM".to_owned(),
            transport: Transport::DropFolder {
                path: "/tmp".into(),
                pattern: "*".into(),
            },
            dialect: Dialect::CustomRegex,
            enabled: true,
        };
        supervisor
            .process_frame(&channel, b"R;1;QC-GLU^Glucose;5.2;mmol/L")
            .await
            .unwrap();
        assert_eq!(archive.replay_candidates(10).unwrap().len(), 1);

        let mut loaded_version = None;
        let mut profiles = HashMap::new();
        supervisor
            .heartbeat_once(&mut loaded_version, &mut profiles)
            .await
            .unwrap();
        assert_eq!(loaded_version, Some(2));
        assert_eq!(ack_count.load(Ordering::SeqCst), 1);
        assert!(archive.replay_candidates(10).unwrap().is_empty());
        assert!(archive.pending_reports(10).unwrap().is_empty());
        server.abort();
    }
}
