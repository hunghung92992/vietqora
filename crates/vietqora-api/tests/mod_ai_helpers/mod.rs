use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use vietqora_api::routes::assistant::dto::{LlmResponse, LlmUsage, ToolCall};
use vietqora_api::routes::assistant::provider::{LlmProvider, MockLlmProvider};
use vietqora_api::{AppState, Config, build_router};

pub const SEED_PASSWORD: &str = "VietqoraDemo#2026";
pub const LAB_A_ID: &str = "11111111-0000-4000-8000-000000000001";
pub const LAB_B_ID: &str = "22222222-0000-4000-8000-000000000001";

pub fn build_app(provider: Option<Arc<dyn LlmProvider>>, daily_quota: i32) -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("cấu hình .env cục bộ phải đầy đủ");
    let state = AppState::from_config(&cfg)
        .expect("khởi tạo AppState")
        .with_ai_provider(provider, daily_quota);
    let app = build_router(state.clone(), &cfg.cors_allowed_origins);
    (app, state)
}

pub async fn send_json(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };

    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    let parsed: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, parsed)
}

pub async fn send_sse(
    app: &Router,
    bearer: &str,
    body: Value,
) -> (StatusCode, String, Vec<(String, Value)>) {
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/assistant/chat")
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let cache_ctrl = res
        .headers()
        .get(header::CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let bytes = axum::body::to_bytes(res.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    let raw = String::from_utf8_lossy(&bytes);
    (status, cache_ctrl, parse_sse_events(&raw))
}

pub fn parse_sse_events(raw: &str) -> Vec<(String, Value)> {
    let mut events = Vec::new();
    let mut cur_event = String::new();
    let mut cur_data = String::new();
    for line in raw.lines() {
        if let Some(ev) = line.strip_prefix("event:") {
            cur_event = ev.trim().to_owned();
        } else if let Some(data) = line.strip_prefix("data:") {
            if !cur_data.is_empty() {
                cur_data.push('\n');
            }
            cur_data.push_str(data.trim());
        } else if line.trim().is_empty() && !cur_event.is_empty() {
            let parsed = serde_json::from_str(&cur_data).unwrap_or_else(|_| json!({}));
            events.push((std::mem::take(&mut cur_event), parsed));
            cur_data.clear();
        }
    }
    if !cur_event.is_empty() {
        let parsed = serde_json::from_str(&cur_data).unwrap_or_else(|_| json!({}));
        events.push((cur_event, parsed));
    }
    events
}

pub fn meta_conv_id(events: &[(String, Value)]) -> String {
    events.iter().find(|(ev, _)| ev == "meta").unwrap().1["conversation_id"]
        .as_str()
        .unwrap()
        .to_owned()
}

pub async fn login_token(app: &Router, identifier: &str) -> String {
    let (st, body) = send_json(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": identifier, "password": SEED_PASSWORD })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "login {identifier} lỗi: {body}");
    body["data"]["access_token"].as_str().unwrap().to_owned()
}

pub fn mock_text_resp(text: &str) -> Result<LlmResponse, vietqora_domain::ApiError> {
    Ok(LlmResponse {
        text: Some(text.to_owned()),
        tool_calls: vec![],
        usage: LlmUsage {
            input_tokens: Some(42),
            output_tokens: Some(18),
        },
    })
}

pub fn mock_tool_resp(calls: Vec<ToolCall>) -> Result<LlmResponse, vietqora_domain::ApiError> {
    Ok(LlmResponse {
        text: None,
        tool_calls: calls,
        usage: LlmUsage {
            input_tokens: Some(30),
            output_tokens: Some(12),
        },
    })
}

pub fn make_mock(
    responses: Vec<Result<LlmResponse, vietqora_domain::ApiError>>,
) -> Arc<MockLlmProvider> {
    Arc::new(MockLlmProvider::new(responses))
}

pub async fn count_messages_and_quota(db: &sqlx::PgPool, tenant_id: Uuid) -> (i64, i32) {
    let msgs: i64 =
        sqlx::query_scalar("SELECT count(*) FROM public.ai_messages WHERE tenant_id = $1")
            .bind(tenant_id)
            .fetch_one(db)
            .await
            .unwrap();
    let quota: i32 = sqlx::query_scalar(
        "SELECT COALESCE(request_count, 0) FROM public.ai_usage_daily WHERE tenant_id = $1 AND usage_date = (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date",
    )
    .bind(tenant_id)
    .fetch_optional(db)
    .await
    .unwrap()
    .unwrap_or(0);
    (msgs, quota)
}

pub struct ViewerSecurityFixture {
    pub sop_ids: [Uuid; 3],
    pub eqa_prog_id: Uuid,
    pub eqa_round_id: Uuid,
    pub inv_item_id: Uuid,
    pub inv_lot_id: Uuid,
    pub lot_number: String,
}

pub async fn seed_viewer_security_fixture(
    db: &sqlx::PgPool,
    tenant_id: Uuid,
    tag: &str,
) -> ViewerSecurityFixture {
    let sop_ids = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
    let sha = "a".repeat(64);
    for (id, suffix, status) in [
        (sop_ids[0], "ACT", "ACTIVE"),
        (sop_ids[1], "DRF", "DRAFT"),
        (sop_ids[2], "OBS", "OBSOLETE"),
    ] {
        sqlx::query(
            "INSERT INTO public.sop_documents (id, tenant_id, doc_code, title, category, version, status, s3_key, sha256) VALUES ($1,$2,$3,$4,'SOP','1.0',$5,'k',$6)",
        )
        .bind(id)
        .bind(tenant_id)
        .bind(format!("SOP-AISEC-{tag}-{suffix}"))
        .bind(format!("Quy trình AISEC-{tag} {status}"))
        .bind(status)
        .bind(&sha)
        .execute(db)
        .await
        .unwrap();
    }

    let eqa_prog_id = Uuid::new_v4();
    let eqa_round_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO public.eqa_programs (id, tenant_id, provider_name, program_name, department, stat_method, program_code, cycle_year) VALUES ($1,$2,'TestEQA',$3,'BIOCHEMISTRY','Z_SCORE',$4,2026)",
    )
    .bind(eqa_prog_id)
    .bind(tenant_id)
    .bind(format!("EQA-VOID-{tag}"))
    .bind(format!("PRG-{tag}"))
    .execute(db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO public.eqa_rounds (id, tenant_id, program_id, program_name, round_code, due_date, phase) VALUES ($1,$2,$3,$4,$5,(now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date + 3,'PHASE_A_SUBMIT')",
    )
    .bind(eqa_round_id)
    .bind(tenant_id)
    .bind(eqa_prog_id)
    .bind(format!("EQA-VOID-{tag}"))
    .bind(format!("R-VOID-{tag}"))
    .execute(db)
    .await
    .unwrap();
    sqlx::query("UPDATE public.eqa_rounds SET phase = 'VOID' WHERE id = $1 AND tenant_id = $2")
        .bind(eqa_round_id)
        .bind(tenant_id)
        .execute(db)
        .await
        .unwrap();

    let inv_item_id = Uuid::new_v4();
    let inv_lot_id = Uuid::new_v4();
    let lot_number = format!("LOT-FIN-{tag}");
    sqlx::query(
        "INSERT INTO public.inventory_items (id, tenant_id, sku_code, name, category, unit, min_stock_qty) VALUES ($1,$2,$3,$4,'REAGENT','Hop',5)",
    )
    .bind(inv_item_id)
    .bind(tenant_id)
    .bind(format!("SKU-FIN-{tag}"))
    .bind(format!("Hoa chat test {tag}"))
    .execute(db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO public.inventory_lots (id, tenant_id, item_id, item_name, lot_number, expiry_date, qty_on_hand, unit_price, qc_status) VALUES ($1,$2,$3,$4,$5,(now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date + 5,10,500000,'ACCEPTED')",
    )
    .bind(inv_lot_id)
    .bind(tenant_id)
    .bind(inv_item_id)
    .bind(format!("Hoa chat test {tag}"))
    .bind(&lot_number)
    .execute(db)
    .await
    .unwrap();

    ViewerSecurityFixture {
        sop_ids,
        eqa_prog_id,
        eqa_round_id,
        inv_item_id,
        inv_lot_id,
        lot_number,
    }
}

pub struct SavedTenantAiModes(Vec<(Uuid, String)>);

/// Tạm chuyển các tenant chỉ định về `SYSTEM_DEFAULT` để test mock LLM không bị ảnh hưởng bởi
/// khóa BYOK thật trên DB local, đồng thời bảo toàn nguyên vẹn `api_key_enc` và khôi phục lại sau test.
pub async fn isolate_tenant_ai_default(db: &sqlx::PgPool, tenants: &[Uuid]) -> SavedTenantAiModes {
    let mut saved = Vec::new();
    for &tenant_id in tenants {
        let prev: Option<String> =
            sqlx::query_scalar("SELECT mode FROM public.tenant_ai_settings WHERE tenant_id = $1")
                .bind(tenant_id)
                .fetch_optional(db)
                .await
                .unwrap_or(None);
        if let Some(mode) = prev
            && mode != "SYSTEM_DEFAULT"
        {
            let _ = sqlx::query(
                "UPDATE public.tenant_ai_settings SET mode = 'SYSTEM_DEFAULT' WHERE tenant_id = $1",
            )
            .bind(tenant_id)
            .execute(db)
            .await;
            saved.push((tenant_id, mode));
        }
    }
    SavedTenantAiModes(saved)
}

impl SavedTenantAiModes {
    pub async fn restore(self, db: &sqlx::PgPool) {
        for (tenant_id, mode) in self.0 {
            let _ =
                sqlx::query("UPDATE public.tenant_ai_settings SET mode = $2 WHERE tenant_id = $1")
                    .bind(tenant_id)
                    .bind(mode)
                    .execute(db)
                    .await;
        }
    }
}

pub async fn cleanup_viewer_security_fixture(db: &sqlx::PgPool, f: &ViewerSecurityFixture) {
    let _ = sqlx::query("DELETE FROM public.sop_documents WHERE id = ANY($1)")
        .bind(f.sop_ids.as_slice())
        .execute(db)
        .await;
    const Q: [&str; 4] = [
        "DELETE FROM public.eqa_rounds WHERE id = $1",
        "DELETE FROM public.eqa_programs WHERE id = $1",
        "DELETE FROM public.inventory_lots WHERE id = $1",
        "DELETE FROM public.inventory_items WHERE id = $1",
    ];
    let ids = [f.eqa_round_id, f.eqa_prog_id, f.inv_lot_id, f.inv_item_id];
    for (s, id) in Q.into_iter().zip(ids) {
        let _ = sqlx::query(s).bind(id).execute(db).await;
    }
}
