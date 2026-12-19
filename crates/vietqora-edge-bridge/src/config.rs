use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
pub struct EdgeConfig {
    pub server_url: String,
    pub agent_token: String,
    pub archive_path: PathBuf,
    pub channels: Vec<ChannelConfig>,
    #[serde(default)]
    pub allow_insecure_localhost: bool,
}

impl fmt::Debug for EdgeConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EdgeConfig")
            .field("server_url", &self.server_url)
            .field("agent_token", &"<redacted>")
            .field("archive_path", &self.archive_path)
            .field("channels", &self.channels)
            .field("allow_insecure_localhost", &self.allow_insecure_localhost)
            .finish()
    }
}

impl EdgeConfig {
    pub fn validate_server_url(&self) -> Result<reqwest::Url, String> {
        let url = reqwest::Url::parse(&self.server_url).map_err(|error| error.to_string())?;
        if !url.username().is_empty() || url.password().is_some() {
            return Err("server URL must not contain userinfo".to_owned());
        }
        let host = url
            .host_str()
            .ok_or_else(|| "server URL has no host".to_owned())?;
        match url.scheme() {
            "https" => Ok(url),
            "http" if self.allow_insecure_localhost && is_loopback_host(host) => Ok(url),
            "http" => {
                Err("plain HTTP is permitted only for loopback with explicit opt-in".to_owned())
            }
            _ => Err("server URL scheme must be https".to_owned()),
        }
    }
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelConfig {
    pub id: String,
    pub name: String,
    pub transport: Transport,
    pub dialect: Dialect,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Transport {
    Serial {
        port_name: String,
        baud_rate: u32,
        data_bits: u8,
        parity: String,
        stop_bits: u8,
        flow_control: String,
        dtr_on_open: bool,
        astm_enq_ack_timeout_ms: u64,
    },
    TcpServer {
        bind_address: String,
        protocol: TcpProtocol,
    },
    TcpClient {
        host: String,
        port: u16,
        protocol: TcpProtocol,
    },
    DropFolder {
        path: PathBuf,
        pattern: String,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TcpProtocol {
    Mllp,
    AstmE1381,
    StxEtx,
    LineCrlf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Dialect {
    AstmStandard,
    RocheCobasAstm,
    BeckmanAuAstm,
    SysmexXnAstm,
    MindrayHl7,
    CustomRegex,
}

fn default_enabled() -> bool {
    true
}
