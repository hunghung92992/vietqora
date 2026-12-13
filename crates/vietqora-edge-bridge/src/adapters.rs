use crate::config::{ChannelConfig, Transport};
use std::future::Future;
use std::pin::Pin;
use thiserror::Error;
use tokio_serial::{DataBits, FlowControl, Parity, StopBits};

#[derive(Debug, Error)]
pub enum AdapterError {
    #[error("adapter is not available on this platform")]
    Unsupported,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub trait ByteStream: Send {
    fn read_frame<'a>(
        &'a mut self,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, AdapterError>> + Send + 'a>>;
    fn write_frame<'a>(
        &'a mut self,
        frame: &'a [u8],
    ) -> Pin<Box<dyn Future<Output = Result<(), AdapterError>> + Send + 'a>>;
}

pub type SerialSettings = (u32, DataBits, Parity, StopBits, FlowControl, bool, u64);

pub fn serial_settings(config: &ChannelConfig) -> Result<SerialSettings, AdapterError> {
    let Transport::Serial {
        baud_rate,
        data_bits,
        parity,
        stop_bits,
        flow_control,
        dtr_on_open,
        astm_enq_ack_timeout_ms,
        ..
    } = &config.transport
    else {
        return Err(AdapterError::Unsupported);
    };
    let bits = match data_bits {
        7 => DataBits::Seven,
        8 => DataBits::Eight,
        _ => return Err(AdapterError::Unsupported),
    };
    let parity = match parity.to_ascii_uppercase().as_str() {
        "E" => Parity::Even,
        "O" => Parity::Odd,
        _ => Parity::None,
    };
    let stop = match stop_bits {
        2 => StopBits::Two,
        _ => StopBits::One,
    };
    let flow = match flow_control.to_ascii_uppercase().as_str() {
        "HARDWARE" => FlowControl::Hardware,
        "SOFTWARE" => FlowControl::Software,
        _ => FlowControl::None,
    };
    Ok((
        *baud_rate,
        bits,
        parity,
        stop,
        flow,
        *dtr_on_open,
        *astm_enq_ack_timeout_ms,
    ))
}

pub struct FileAdapter {
    path: std::path::PathBuf,
}

impl FileAdapter {
    pub fn from_config(config: &ChannelConfig) -> Result<Self, AdapterError> {
        match &config.transport {
            Transport::DropFolder { path, .. } => Ok(Self { path: path.clone() }),
            _ => Err(AdapterError::Unsupported),
        }
    }

    pub async fn read_once(&self) -> Result<Vec<u8>, AdapterError> {
        Ok(tokio::fs::read(&self.path).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ChannelConfig, Dialect, Transport};

    #[test]
    fn drop_folder_config_builds_adapter() {
        let config = ChannelConfig {
            id: "ch-1".into(),
            name: "folder".into(),
            transport: Transport::DropFolder {
                path: "/tmp/x".into(),
                pattern: "*.hl7".into(),
            },
            dialect: Dialect::MindrayHl7,
            enabled: true,
        };
        assert!(FileAdapter::from_config(&config).is_ok());
    }
}
