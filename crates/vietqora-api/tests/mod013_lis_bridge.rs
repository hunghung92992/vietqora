//! MOD-013 integration contract against the local Supabase PostgreSQL stack.
//!
//! Run with the local stack running and the repository `.env` configured:
//! `cargo test -p vietqora-api --test mod013_lis_bridge -- --test-threads=1`

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use vietqora_api::{AppState, Config, build_router};

const SEED_PASSWORD: &str = "VietqoraDemo#2026";
const LAB_A_EQUIPMENT: &str = "11111111-0000-4000-8000-000000000101";
const LAB_A_TEST: &str = "11111111-0000-4000-8000-000000000102";
const LAB_A_CHAIN: &str = "11111111-0000-4000-8000-000000000104";
const LAB_B_ADMIN: &str = "admin.b@vietqora.local";

fn test_env() -> Router {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_test_writer()
        .try_init();
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("local .env must provide DATABASE_URL");
    let state = AppState::from_config(&cfg).expect("AppState must initialize");
    build_router(state, &cfg.cors_allowed_origins)
}

async fn request(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    let value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| json!({"_raw": String::from_utf8_lossy(&bytes).to_string()}));
    (status, value)
}

async fn login(app: &Router, identifier: &str) -> String {
    let (status, body) = request(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"identifier": identifier, "password": SEED_PASSWORD})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login {identifier}: {body}");
    body["data"]["access_token"].as_str().unwrap().to_owned()
}

fn tag() -> String {
    Uuid::new_v4().simple().to_string()[..8].to_ascii_uppercase()
}

fn custom_hl7_profile() -> Value {
    json!({
        "dialect": "CUSTOM",
        "message_format": "HL7",
        "segment_terminator": "\r",
        "field_separator": "|",
        "component_separator": "^",
        "repetition_separator": "~",
        "escape_character": "\\",
        "subcomponent_separator": "&",
        "qc_sample_id_regex": "^QC-",
        "qc_level_regex": "^L[1-3]$",
        "test_code_field": "OBX-3.1",
        "value_field": "OBX-5",
        "unit_field": "OBX-6",
        "timestamp_field": "OBX-14",
        "qc_flag_field": "OBX-8"
    })
}

async fn create_agent(app: &Router, admin: &str, name: &str) -> (String, String) {
    let (status, body) = request(
        app,
        Method::POST,
        "/api/v1/lis-bridge/agents",
        Some(admin),
        Some(json!({"device_name": name})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create agent: {body}");
    (
        body["data"]["agent"]["id"].as_str().unwrap().to_owned(),
        body["data"]["raw_token"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn mod013_edge_auth_ingest_commands_rbac_and_tenant_isolation() {
    let app = test_env();
    let admin = login(&app, "admin.a@vietqora.local").await;
    let staff = login(&app, "staff.a@vietqora.local").await;
    let viewer = login(&app, "viewer.a@vietqora.local").await;
    let lab_b_admin = login(&app, LAB_B_ADMIN).await;
    let (agent_id, edge_token) = create_agent(&app, &admin, &format!("MOD013-A-{}", tag())).await;
    let (other_agent_id, other_edge_token) =
        create_agent(&app, &admin, &format!("MOD013-B-{}", tag())).await;

    // Edge Auth: malformed/wrong bearer is rejected before any handler work.
    let (status, _) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/edge/heartbeat",
        Some("not-a-valid-token"),
        Some(json!({"pending_offline_count": 0, "scanned_ports": []})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let channel_code = format!("QC-GLU-{}", tag());
    let (status, channel) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/channels",
        Some(&admin),
        Some(json!({
            "agent_id": agent_id,
            "equipment_id": LAB_A_EQUIPMENT,
            "source_type": "ANALYZER",
            "channel_type": "TCP_CLIENT",
            "enabled": true,
            "transport_config": {
                "type": "TCP_CLIENT", "host": "127.0.0.1", "port": 9100,
                "protocol": "MLLP", "reconnect_interval_secs": 5
            },
            "dialect_profile": custom_hl7_profile()
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create channel: {channel}");
    let channel_id = channel["data"]["id"].as_str().unwrap().to_owned();

    // LAB_STAFF is allowed to create mapping and run the operational dry-run;
    // configuration of the agent/channel remains administrative.
    let (status, mapping) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/mappings",
        Some(&staff),
        Some(json!({
            "source_type": "ANALYZER",
            "raw_test_code": channel_code,
            "qc_sample_pattern": "QC-",
            "raw_level_code": "L1",
            "equipment_id": LAB_A_EQUIPMENT,
            "test_id": LAB_A_TEST,
            "level_no": 1,
            "unit_multiplier": 1.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create mapping: {mapping}");
    let mapping_id = mapping["data"]["id"].as_str().unwrap().to_owned();

    let sample = format!("MSH|^~\\\\&\rOBX|1|NM|{}^QC||5.2|mmol/L|||F", channel_code);
    let (status, dry_run) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/channels/dry-run",
        Some(&staff),
        Some(json!({"channel_id": channel_id, "sample_frame": sample})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "dry-run: {dry_run}");
    assert_eq!(dry_run["data"]["persisted"], false);
    assert_eq!(
        dry_run["data"]["observations"][0]["test_code"],
        channel_code
    );

    let (status, _) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/channels/dry-run",
        Some(&staff),
        Some(json!({
            "channel_id": channel_id,
            "sample_frame": "MSH|^~\\\\&\rPID|1||PATIENT-PII\rOBX|1|NM|QC-X||5.2"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Heartbeat claims PENDING -> DISPATCHED and returns the current profile.
    let (status, heartbeat) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/edge/heartbeat",
        Some(&edge_token),
        Some(json!({"daemon_version": "itest", "pending_offline_count": 0, "scanned_ports": []})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "heartbeat: {heartbeat}");
    assert!(heartbeat["data"]["config_version"].as_i64().unwrap() >= 1);

    // Mapping hit stages a point and creates the scrubbed LIS message; a miss
    // is quarantined in the same idempotent batch.
    let idempotency_key = Uuid::new_v4();
    let source_message_id = Uuid::new_v4();
    let (status, ingest) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/edge/ingest",
        Some(&edge_token),
        Some(json!({
            "idempotency_key": idempotency_key,
            "points": [
                {"chain_id": LAB_A_CHAIN, "source": "ANALYZER", "source_message_id": source_message_id,
                 "measured_at": "2026-12-12T08:00:00Z", "value": 5.2, "equipment_id": LAB_A_EQUIPMENT,
                 "raw_test_code": channel_code, "qc_sample_pattern": "QC-", "raw_level_code": "L1"},
                {"chain_id": LAB_A_CHAIN, "source": "ANALYZER", "source_message_id": Uuid::new_v4(),
                 "measured_at": "2026-12-12T08:01:00Z", "value": 6.1, "equipment_id": LAB_A_EQUIPMENT,
                 "raw_test_code": format!("UNKNOWN-{channel_code}")}
            ]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ingest: {ingest}");
    assert_eq!(ingest["data"]["staged"], 1);
    assert_eq!(ingest["data"]["quarantined"], 1);
    assert_eq!(ingest["data"]["batch_id"], ingest["data"]["batch_id"]);

    let (status, duplicate) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/edge/ingest",
        Some(&edge_token),
        Some(json!({
            "idempotency_key": idempotency_key,
            "points": [{"chain_id": LAB_A_CHAIN, "source": "ANALYZER", "source_message_id": Uuid::new_v4(),
                "measured_at": "2026-12-12T08:02:00Z", "value": 9.9, "equipment_id": LAB_A_EQUIPMENT,
                "raw_test_code": "MUST-NOT-BE-PROCESSED"}]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "duplicate ingest: {duplicate}");
    assert_eq!(duplicate["data"]["batch_id"], ingest["data"]["batch_id"]);
    assert_eq!(duplicate["data"]["staged"], 1);
    assert_eq!(duplicate["data"]["quarantined"], 1);

    // Staff can create a replay command, but not TEST_PORT; VIEWER cannot write.
    let (status, command) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/commands",
        Some(&staff),
        Some(json!({
            "agent_id": agent_id,
            "channel_id": channel_id,
            "command_type": "REPLAY_ARCHIVE",
            "payload": {"limit": 10}
        })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "staff replay command: {command}"
    );
    let command_id = command["data"]["id"].as_str().unwrap();

    let (status, _) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/commands",
        Some(&staff),
        Some(json!({"agent_id": agent_id, "command_type": "TEST_PORT", "payload": {}})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/commands",
        Some(&viewer),
        Some(json!({"agent_id": agent_id, "command_type": "REPLAY_ARCHIVE", "payload": {}})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, heartbeat) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/edge/heartbeat",
        Some(&edge_token),
        Some(json!({"daemon_version": "itest", "pending_offline_count": 0, "scanned_ports": []})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(heartbeat["data"]["commands"][0]["status"], "DISPATCHED");

    // ACK must bind both command and agent; a second agent cannot acknowledge it.
    let (status, _) = request(
        &app,
        Method::POST,
        &format!("/api/v1/lis-bridge/edge/commands/{command_id}/ack"),
        Some(&other_edge_token),
        Some(json!({"status": "SUCCEEDED", "result_message": "wrong agent"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, ack) = request(
        &app,
        Method::POST,
        &format!("/api/v1/lis-bridge/edge/commands/{command_id}/ack"),
        Some(&edge_token),
        Some(json!({"status": "SUCCEEDED", "result_message": "replay complete"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ack: {ack}");
    let (status, _) = request(
        &app,
        Method::POST,
        &format!("/api/v1/lis-bridge/edge/commands/{command_id}/ack"),
        Some(&edge_token),
        Some(json!({"status": "SUCCEEDED"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Cross-tenant admin attempts cannot mutate Lab A resources.
    let (status, _) = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/lis-bridge/channels/{channel_id}"),
        Some(&lab_b_admin),
        Some(json!({"enabled": false})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = request(
        &app,
        Method::DELETE,
        &format!("/api/v1/lis-bridge/mappings/{mapping_id}"),
        Some(&lab_b_admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Stats endpoint must succeed for admin, staff, and viewer and reflect ingested records.
    for token in [&admin, &staff, &viewer] {
        let (status, stats_body) = request(
            &app,
            Method::GET,
            "/api/v1/lis-bridge/stats",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "stats: {stats_body}");
        assert!(
            stats_body["data"]["agents_online"].as_i64().unwrap_or(0) >= 1,
            "agents_online: {stats_body}"
        );
        assert!(
            stats_body["data"]["agents_total"].as_i64().unwrap_or(0) >= 2,
            "agents_total: {stats_body}"
        );
        assert!(
            stats_body["data"]["points_staged_today"]
                .as_i64()
                .unwrap_or(0)
                >= 1,
            "points_staged_today: {stats_body}"
        );
        assert!(
            stats_body["data"]["quarantine_pending"]
                .as_i64()
                .unwrap_or(0)
                >= 1,
            "quarantine_pending: {stats_body}"
        );
    }

    // Revocation is checked on every Edge request, not only at registration.
    let (status, _) = request(
        &app,
        Method::DELETE,
        &format!("/api/v1/lis-bridge/agents/{agent_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &app,
        Method::POST,
        "/api/v1/lis-bridge/edge/heartbeat",
        Some(&edge_token),
        Some(json!({"pending_offline_count": 0, "scanned_ports": []})),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Keep the second agent used by the wrong-agent ACK from remaining active.
    let (status, _) = request(
        &app,
        Method::DELETE,
        &format!("/api/v1/lis-bridge/agents/{other_agent_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}
