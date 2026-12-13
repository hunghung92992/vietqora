use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeConfig {
    pub server_url: String,
    pub agent_token: String,
    pub archive_path: PathBuf,
    pub channels: Vec<ChannelConfig>,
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
