use crate::config::{ChannelConfig, Transport};
use std::future::Future;
use std::pin::Pin;
use thiserror::Error;
use tokio_serial::{DataBits, FlowControl, Parity, StopBits};

pub const DEFAULT_MAX_FILE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum AdapterError {
    #[error("adapter is not available on this platform")]
    Unsupported,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("frame exceeds maximum size of {max} bytes")]
    FrameTooLarge { max: usize },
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

    pub fn from_path(path: impl Into<std::path::PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub async fn read_once(&self) -> Result<Vec<u8>, AdapterError> {
        self.read_bounded(DEFAULT_MAX_FILE_BYTES).await
    }

    pub async fn read_bounded(&self, max_bytes: usize) -> Result<Vec<u8>, AdapterError> {
        use tokio::io::{AsyncReadExt, BufReader};
        let file = tokio::fs::File::open(&self.path).await?;
        if file.metadata().await?.len() > max_bytes as u64 {
            return Err(AdapterError::FrameTooLarge { max: max_bytes });
        }
        let mut reader = BufReader::new(file.take((max_bytes + 1) as u64));
        let mut contents = Vec::with_capacity(max_bytes.min(64 * 1024));
        reader.read_to_end(&mut contents).await?;
        if contents.len() > max_bytes {
            return Err(AdapterError::FrameTooLarge { max: max_bytes });
        }
        Ok(contents)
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
