use crate::archive::EdgeArchive;
use crate::config::EdgeConfig;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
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
    #[error("configuration: {0}")]
    Config(String),
    #[error("frame exceeds maximum size: {actual} > {max}")]
    FrameTooLarge { actual: usize, max: usize },
}

#[derive(Clone)]
pub struct EdgeClient {
    http: Client,
    base_url: String,
    token: String,
}

impl fmt::Debug for EdgeClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EdgeClient")
            .field("base_url", &self.base_url)
            .field("token", &"<redacted>")
            .finish()
    }
}

impl EdgeClient {
    pub fn try_new(config: &EdgeConfig) -> Result<Self, DaemonError> {
        let url = config.validate_server_url().map_err(DaemonError::Config)?;
        let http = Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .https_only(!config.allow_insecure_localhost)
            .build()?;
        Ok(Self {
            http,
            base_url: url.as_str().trim_end_matches('/').to_owned(),
            token: config.agent_token.clone(),
        })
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
        Ok(self.http.post(format!("{}/api/v1/lis-bridge/edge/heartbeat", self.base_url)).bearer_auth(&self.token).json(&serde_json::json!({"daemon_version":"0.1.0","scanned_ports":[],"pending_offline_count":pending_offline_count})).send().await?.error_for_status()?.json().await?)
    }

    pub async fn config(&self) -> Result<RemoteConfig, DaemonError> {
        let response = self.get("/api/v1/lis-bridge/edge/config").await?;
        let data = response
            .get("data")
            .ok_or_else(|| DaemonError::Command("config response thiếu data".to_owned()))?;
        let channels = serde_json::from_value(data.clone()).map_err(|error| {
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
            .json(&serde_json::json!({"status":status,"result_message":result_message}))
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
            .json(&serde_json::json!({"idempotency_key":idempotency_key,"points":points}))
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

#[allow(dead_code)]
fn _archive_type_is_used(_: &EdgeArchive) {}
