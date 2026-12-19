#![forbid(unsafe_code)]

//! Offline-first LIS Edge Bridge primitives.

pub mod adapters;
pub mod archive;
pub mod config;
pub mod daemon;
pub mod parser;
pub mod scrubber;

pub use archive::{ArchiveEntry, ArchiveStatus, EdgeArchive};
pub use config::{ChannelConfig, Dialect, EdgeConfig, TcpProtocol, Transport};
pub use daemon::{
    ArchiveReport, ChannelSupervisor, DaemonError, EdgeClient, RemoteChannel, RemoteConfig,
};
pub use parser::{Observation, ParsedFrame, parse_frame};
pub use scrubber::{ScrubError, assert_scrubbed_zero_pii, scrub_astm, scrub_hl7};
