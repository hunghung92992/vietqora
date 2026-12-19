use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;

use vietqora_edge_bridge::adapters::{AdapterError, DEFAULT_MAX_FILE_BYTES, FileAdapter};
use vietqora_edge_bridge::archive::{ArchiveError, EdgeArchive};
use vietqora_edge_bridge::config::EdgeConfig;
use vietqora_edge_bridge::daemon::{ChannelSupervisor, DaemonError};
use vietqora_edge_bridge::scrubber::{assert_scrubbed_zero_pii, scrub_astm, scrub_hl7};
use vietqora_edge_bridge::{ChannelConfig, Dialect, Transport};

fn config(url: &str, allow_insecure_localhost: bool) -> EdgeConfig {
    EdgeConfig {
        server_url: url.to_owned(),
        agent_token: "agent_token-secret".to_owned(),
        archive_path: PathBuf::from(":memory:"),
        channels: Vec::new(),
        allow_insecure_localhost,
    }
}

#[test]
fn rejects_patient_variants_and_cccd_after_scrub() {
    for raw in [
        "pid|1||PATIENT-ID||NAME",
        "  p|1||BN001",
        "\u{02}1p|1||BN001",
        "PD1|1||BN001",
        "nk1|1||BN001",
        "GT1|1||BN001",
        "in1|1||BN001",
        "MSH|^~\\&\r\npid|1||BN",
        r#"MSH|^~\\&\\rpid|1||BN"#,
    ] {
        let scrubbed = scrub_hl7(raw).unwrap_or_default();
        assert_scrubbed_zero_pii(&scrubbed).expect("scrubber must remove patient data");
    }
    assert!(assert_scrubbed_zero_pii("OBX|1|NM|x||079095012345").is_err());
}

#[test]
fn preserves_qc_and_rejects_patient_segments() {
    let hl7 = scrub_hl7("MSH|^~\\&\rOBX|1|NM|QC-GLU^Glucose||5.2").unwrap();
    assert!(hl7.contains("QC-GLU"));
    assert!(scrub_astm("H|\\^&\rR|1|QC-GLU^Glucose|5.2\rL|1|N").is_ok());
}

#[test]
fn validates_https_and_localhost_only_http() {
    assert!(
        config("http://10.10.10.20:3000", true)
            .validate_server_url()
            .is_err()
    );
    assert!(
        config("http://127.0.0.1:3000", false)
            .validate_server_url()
            .is_err()
    );
    assert!(
        config("http://127.0.0.1:3000", true)
            .validate_server_url()
            .is_ok()
    );
    assert!(
        config("http://[::1]:3000", true)
            .validate_server_url()
            .is_ok()
    );
    assert!(
        config("http://[::1]:3000", false)
            .validate_server_url()
            .is_err()
    );
    assert!(
        config("https://user:pass@lab.vietqora.vn", false)
            .validate_server_url()
            .is_err()
    );
    assert!(
        config("https://lab.vietqora.vn", false)
            .validate_server_url()
            .is_ok()
    );
}

#[test]
fn debug_output_redacts_tokens() {
    let config = config("https://lab.vietqora.vn", false);
    assert!(!format!("{config:?}").contains("agent_token-secret"));
    let client = vietqora_edge_bridge::daemon::EdgeClient::try_new(&config).unwrap();
    assert!(!format!("{client:?}").contains("agent_token-secret"));
}

#[tokio::test]
async fn redirect_is_not_followed() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        if let Ok((mut stream, _)) = listener.accept().await {
            let response = "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/leak\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            let _ = stream.write_all(response.as_bytes()).await;
        }
    });
    let client = vietqora_edge_bridge::daemon::EdgeClient::try_new(&config(
        &format!("http://{address}"),
        true,
    ))
    .unwrap();
    let result = client.heartbeat(0).await;
    assert!(result.is_err());
    server.await.unwrap();
}

#[tokio::test]
async fn rejects_oversized_files_and_frames_before_archive() {
    let temp = std::env::temp_dir().join(format!("vietqora-edge-{}", uuid::Uuid::new_v4()));
    tokio::fs::write(&temp, vec![b'x'; DEFAULT_MAX_FILE_BYTES + 1])
        .await
        .unwrap();
    let adapter = FileAdapter::from_path(temp.clone());
    assert!(matches!(
        adapter.read_bounded(DEFAULT_MAX_FILE_BYTES).await,
        Err(AdapterError::FrameTooLarge { .. })
    ));

    let archive = Arc::new(EdgeArchive::open(":memory:").unwrap());
    let client = vietqora_edge_bridge::daemon::EdgeClient::try_new(&config(
        "https://lab.vietqora.vn",
        false,
    ))
    .unwrap();
    let supervisor = ChannelSupervisor::new(archive, client);
    let channel = ChannelConfig {
        id: "channel-a".to_owned(),
        name: "test".to_owned(),
        transport: Transport::DropFolder {
            path: temp.clone(),
            pattern: "*".to_owned(),
        },
        dialect: Dialect::AstmStandard,
        enabled: true,
    };
    assert!(matches!(
        supervisor
            .process_frame(
                &channel,
                &vec![b'x'; vietqora_edge_bridge::daemon::MAX_FRAME_BYTES + 1]
            )
            .await,
        Err(DaemonError::FrameTooLarge { .. })
    ));
    tokio::fs::remove_file(temp).await.unwrap();
}

#[test]
fn quota_is_fail_closed() {
    let archive = EdgeArchive::open_with_quota(":memory:", 1, 100).unwrap();
    archive.capture("channel-a", b"too large").unwrap();
    assert!(matches!(
        archive.capture("channel-a", b"x"),
        Err(ArchiveError::QuotaExceeded { .. })
    ));
    let byte_quota = EdgeArchive::open_with_quota(":memory:", 10, 10).unwrap();
    byte_quota.capture("channel-a", b"123456").unwrap();
    assert!(matches!(
        byte_quota.capture("channel-a", b"12345"),
        Err(ArchiveError::QuotaExceeded { .. })
    ));
}
