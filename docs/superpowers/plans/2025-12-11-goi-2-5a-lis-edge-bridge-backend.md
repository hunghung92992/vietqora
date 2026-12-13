# Gói 2.5A — LIS Edge Bridge Backend Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement Database Migration M21, API routes for Edge Daemon & Admin, and create `vietqora-edge-bridge` + `vietqora-lis-sim` crates for MOD-013 LIS Bridge (Bước 2.5).

**Architecture:** Contract-first — define exact DB schema + JSON API contracts → implement API routes with integration tests → build Edge Bridge binary (HL7/ASTM parser, Zero-PII scrubber, SQLite WAL, Ed25519, retry/backoff) + Simulator CLI. All code follows vietqora v3.0-RS patterns (TenantTx RLS, SHA-256 Hash Chain, Zero-PII, 2-layer RBAC).

**Tech Stack:** Rust 1.85, Axum 0.8, Tokio, SQLx, nom/winnow (parser), rusqlite (SQLite WAL), ed25519-dalek, reqwest, tokio-serial, notify, SHA2.

**Spec:** `WEB_SPEC.md` (MOD-013 §3.5), `docs/IMPLEMENTATION_PLAN.md` (Bước 2.5), `CLAUDE.md` (§2.5, §3, §4), `HANDOFF.md` (API contract from 2.5A handoff).

---

## Global Constraints

- **No Python/FastAPI/NumPy** — pure Rust native
- **Brand: VIETQORA** — crate prefix `vietqora-*`, no `XN360`/`xn360-*`
- **Zero-PII absolute** — enforced at DB CHECK, Rust types, Edge Bridge parser
- **RLS on all tables** — `ENABLE` + `FORCE ROW LEVEL SECURITY`, `app.enable_tenant_rls()` helper
- **3-layer immutability** — `CREATE RULE` + `REVOKE` + `SHA-256 Hash Chain` on audit tables
- **RBAC 2-layer** — `require_write` (blocks VIEWER) + `require_flag(ManageLisBridgeSandbox)` for admin write
- **Supabase Auth Hybrid** — JWT via JWKS, Edge Daemon uses `Ed25519 Signed Device Token` (Bearer)
- **YAGNI** — only create crates/tables per plan; no empty crates
- **Test gates** — `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`, `supabase db reset + pgTAP 100%`

---

## Review Focus (5 failure modes to pin with tests)

1. **PII leakage at Edge** — HL7 `PID|` segment or ASTM `P|` record reaches SQLite/logs → test: send payload with PII, assert zero PII in SQLite + API ingest
2. **Cross-tenant IDOR on Edge endpoints** — Agent A's token reads Agent B's data → test: two tenants, swap tokens, assert 401/403
3. **Idempotency race** — Duplicate ingest with same key creates double `iqc_staged_points` → test: concurrent POST /edge/ingest same key, assert single row
4. **Token revocation not enforced** — Revoked edge agent still heartbeats/ingests → test: revoke token, call endpoints, assert 401
5. **Quarantine → staged points data loss** — Reprocess loses fields or creates wrong chain_id → test: reprocess quarantine item, verify all fields mapped correctly

---

## File Map

| File | Responsibility |
|------|----------------|
| `supabase/migrations/20261211000021_mod013_lis_bridge.sql` | M21: 4 new tables + RLS + pgTAP |
| `supabase/tests/06_lis_bridge_rls.test.sql` | pgTAP for M21 tables |
| `crates/vietqora-domain/src/lis_bridge.rs` | Domain types: `LisEdgeAgent`, `LisChannelMapping`, `LisIngestBatch`, `LisQuarantineItem`, DTOs |
| `crates/vietqora-db/src/repo/lis_bridge.rs` | Repository functions (CRUD, ingest, quarantine) |
| `crates/vietqora-api/src/routes/lis_bridge/mod.rs` | Router module |
| `crates/vietqora-api/src/routes/lis_bridge/edge.rs` | Edge Daemon endpoints (heartbeat, ingest) |
| `crates/vietqora-api/src/routes/lis_bridge/admin.rs` | Admin endpoints (agents, mappings, quarantine) |
| `crates/vietqora-api/src/auth/edge_auth.rs` | Edge Bearer token verification (constant-time SHA-256) |
| `crates/vietqora-edge-bridge/` | **New crate** — static binary |
| `crates/vietqora-edge-bridge/src/parser/hl7.rs` | HL7 v2.x MLLP parser |
| `crates/vietqora-edge-bridge/src/parser/astm.rs` | ASTM E1381/E1394 parser |
| `crates/vietqora-edge-bridge/src/scrubber.rs` | Zero-PII scrubber (removes PID/P segments) |
| `crates/vietqora-edge-bridge/src/queue.rs` | SQLite WAL queue (persist + retry) |
| `crates/vietqora-edge-bridge/src/daemon.rs` | Main daemon: TCP/Serial/File watcher, heartbeat, ingest worker |
| `crates/vietqora-edge-bridge/src/auth.rs` | Ed25519 token signing/verification |
| `crates/vietqora-lis-sim/` | **New crate** — CLI simulator |
| `crates/vietqora-lis-sim/src/hl7.rs` | HL7 message generator |
| `crates/vietqora-lis-sim/src/astm.rs` | ASTM message generator |
| `crates/vietqora-lis-sim/src/main.rs` | CLI entry |
| `crates/vietqora-api/tests/mod013_lis_bridge.rs` | Integration tests (E2E flow) |

---

## Tasks

### Task 1: M21 Database Migration + pgTAP

**Files:**
- Create: `supabase/migrations/20261211000021_mod013_lis_bridge.sql`
- Create: `supabase/tests/06_lis_bridge_rls.test.sql`

**Interfaces:**
- Produces: 4 tables (`lis_edge_agents`, `lis_channel_mappings`, `lis_ingest_batches`, `lis_quarantine_items`) with RLS policies, FKs, CHECK constraints

- [ ] **Step 1.1: Write M21 migration**

```sql
-- 4 tables for MOD-013 LIS Bridge management
-- All: tenant_id NOT NULL REFERENCES tenants(id) ON DELETE RESTRICT
-- All: ENABLE + FORCE ROW LEVEL SECURITY via app.enable_tenant_rls()
-- Zero-PII: CHECK constraints on text columns
-- Idempotency: UNIQUE (tenant_id, idempotency_key) on lis_ingest_batches
```

Key columns:
- `lis_edge_agents`: `device_name`, `token_hash` (SHA256), `token_prefix` (8 chars), `status`, `last_heartbeat_at`, `daemon_version`, `pending_offline_count`, `connection_info_json`
- `lis_channel_mappings`: `source_type` (LIS|ANALYZER), `raw_test_code`, `qc_sample_pattern`, `raw_level_code`, `equipment_id`, `test_id`, `level_no`, `unit_multiplier`
- `lis_ingest_batches`: `idempotency_key` UNIQUE per tenant, `agent_id`, `status` (COMMITTED|PARTIAL|FAILED), `points_received`, `points_staged`, `points_quarantined`
- `lis_quarantine_items`: `batch_id`, `chain_id`, `source`, `source_message_id`, `measured_at`, `value`, `qual_value`, `reason` (NO_MAPPING|INVALID_FORMAT|PII_DETECTED)

- [ ] **Step 1.2: Write pgTAP tests**

```sql
-- 06_lis_bridge_rls.test.sql
-- Verify: 4 new tables exist, all have FORCE RLS
-- Test: tenant isolation (Lab A cannot see Lab B agents/mappings)
-- Test: VIEWER blocked from INSERT/UPDATE/DELETE
-- Test: Zero-PII CHECK rejects PID| and P| segments
-- Test: Idempotency key uniqueness enforced
-- Test: FK to equipment/test_catalogs/iqc_chains works
```

- [ ] **Step 1.3: Run migration + pgTAP**

```bash
npx -y supabase db reset --local && npx -y supabase test db --local
```
Expected: 6 test files, all PASS; guard shows 59 tables (55 + 4 new)

- [ ] **Step 1.4: Commit**

```bash
git add supabase/migrations/20261211000021_mod013_lis_bridge.sql supabase/tests/06_lis_bridge_rls.test.sql
git commit -m "feat(db): M21 MOD-013 LIS Bridge tables + pgTAP"
```

---

### Task 2: Domain Types for LIS Bridge

**Files:**
- Create: `crates/vietqora-domain/src/lis_bridge.rs`
- Modify: `crates/vietqora-domain/src/lib.rs` (export new module)

**Interfaces:**
- Produces: `LisEdgeAgent`, `LisChannelMapping`, `LisIngestBatch`, `LisQuarantineItem`, DTOs for API, `SourceType` enum

- [ ] **Step 2.1: Define domain types**

```rust
// SourceType enum matching iqc_staged_points.source values
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "lis_source_type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SourceType { Lis, Analyzer }

impl SourceType {
    pub fn as_staged_source(&self) -> &'static str {
        match self { SourceType::Lis => "LIS_AUTO", SourceType::Analyzer => "ANALYZER_AUTO" }
    }
}

// Core entities with ZeroPiiString where needed
#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct LisEdgeAgent {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub device_name: ZeroPiiString,
    pub token_hash: String,      // SHA256 hex
    pub token_prefix: String,    // first 8 chars
    pub status: AgentStatus,
    pub last_heartbeat_at: Option<DateTime<Utc>>,
    pub daemon_version: Option<String>,
    pub pending_offline_count: i32,
    pub connection_info_json: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// DTOs for API (request/response)
#[derive(Debug, Serialize)]
pub struct LisEdgeAgentDto { ... }

#[derive(Debug, Deserialize)]
pub struct CreateEdgeAgentRequest { ... }

#[derive(Debug, Deserialize)]
pub struct RotateTokenRequest { ... }
```

- [ ] **Step 2.2: Export in lib.rs**

```rust
pub mod lis_bridge;
pub use lis_bridge::*;
```

- [ ] **Step 2.3: Verify compiles**

```bash
cargo check -p vietqora-domain
```

---

### Task 3: Repository Layer (vietqora-db)

**Files:**
- Create: `crates/vietqora-db/src/repo/lis_bridge.rs`
- Modify: `crates/vietqora-db/src/lib.rs` (export)

**Interfaces:**
- Consumes: `TenantTx`, domain types from Task 2
- Produces: CRUD + ingest + quarantine repo functions

- [ ] **Step 3.1: Implement repo functions**

```rust
// Agent CRUD
pub async fn create_edge_agent(tx: &mut TenantTx, agent: &LisEdgeAgent) -> Result<Uuid, DbError>;
pub async fn get_edge_agent(tx: &mut TenantTx, id: Uuid) -> Result<Option<LisEdgeAgent>, DbError>;
pub async fn list_edge_agents(tx: &mut TenantTx) -> Result<Vec<LisEdgeAgent>, DbError>;
pub async fn rotate_edge_agent_token(tx: &mut TenantTx, id: Uuid) -> Result<(String, String), DbError>; // returns (raw_token, token_prefix)
pub async fn revoke_edge_agent(tx: &mut TenantTx, id: Uuid) -> Result<(), DbError>;
pub async fn update_heartbeat(tx: &mut TenantTx, agent_id: Uuid, version: Option<String>, queue_depth: i32) -> Result<(), DbError>;

// Mapping CRUD
pub async fn create_mapping(tx: &mut TenantTx, m: &LisChannelMapping) -> Result<Uuid, DbError>;
pub async fn list_mappings(tx: &mut TenantTx, filter: MappingFilter) -> Result<Vec<LisChannelMapping>, DbError>;
pub async fn update_mapping(tx: &mut TenantTx, id: Uuid, patch: MappingPatch) -> Result<(), DbError>;
pub async fn delete_mapping(tx: &mut TenantTx, id: Uuid) -> Result<(), DbError>;

// Ingest (Edge Daemon)
pub async fn ingest_batch(
    tx: &mut TenantTx,
    agent_id: Uuid,
    idempotency_key: &str,
    points: Vec<IngestPoint>,
) -> Result<IngestResult, DbError>;

// IngestPoint: { chain_id, source, source_message_id, measured_at, value, qual_value }
// For each point:
//   - Find mapping by (source_type, equipment_id, raw_test_code, qc_sample_pattern, raw_level_code)
//   - If found: apply unit_multiplier, INSERT into iqc_staged_points
//   - If not found: INSERT into lis_quarantine_items with reason='NO_MAPPING'
//   - Track counts for IngestResult { staged, quarantined }

// Quarantine
pub async fn list_quarantine(tx: &mut TenantTx, filter: QuarantineFilter) -> Result<Vec<LisQuarantineItem>, DbError>;
pub async fn reprocess_quarantine(tx: &mut TenantTx, id: Uuid, chain_id: Uuid) -> Result<(), DbError>;
//   - Move from quarantine to iqc_staged_points using provided chain_id
pub async fn dismiss_quarantine(tx: &mut TenantTx, id: Uuid) -> Result<(), DbError>;
```

- [ ] **Step 3.2: Unit tests for repo**

```bash
cargo test -p vietqora-db lis_bridge -- --nocapture
```

---

### Task 4: Edge Authentication Middleware (vietqora-api)

**Files:**
- Create: `crates/vietqora-api/src/auth/edge_auth.rs`
- Modify: `crates/vietqora-api/src/auth/mod.rs` (export)

**Interfaces:**
- Consumes: `TenantContext`, `LisEdgeAgent` repo, `sha2` crate
- Produces: `extract_edge_agent` extractor, constant-time token verification

- [ ] **Step 4.1: Implement edge auth**

```rust
use subtle::ConstantTimeEq;

pub async fn verify_edge_token(
    state: &AppState,
    auth_header: &str,  // "Bearer <token>"
) -> Result<(TenantContext, LisEdgeAgent), ApiError> {
    // 1. Parse "Bearer <token>"
    // 2. Compute SHA256(token) -> token_hash
    // 3. Lookup agent by token_prefix (first 8 chars) + token_hash (constant-time compare)
    // 4. Check agent.status == Active, token_revoked_at IS NULL
    // 5. Build TenantContext with agent's tenant_id, role = "EDGE_DAEMON"
    // 6. Return (ctx, agent)
}

// Extractor for Axum handlers
pub struct EdgeAuth(pub TenantContext, pub LisEdgeAgent);
impl<S> FromRequestParts<S> for EdgeAuth { ... }
```

- [ ] **Step 4.2: Integration test for auth**

```rust
// Test: valid token -> 200, revoked token -> 401, wrong token -> 401, malformed header -> 401
// Test: constant-time comparison (timing attack resistance)
```

---

### Task 5: Edge Daemon API Routes

**Files:**
- Create: `crates/vietqora-api/src/routes/lis_bridge/edge.rs`
- Create: `crates/vietqora-api/src/routes/lis_bridge/mod.rs` (router)

**Interfaces:**
- Consumes: `EdgeAuth`, `TenantTx`, repo functions from Task 3
- Produces: `POST /api/v1/lis-bridge/edge/heartbeat`, `POST /api/v1/lis-bridge/edge/ingest`

- [ ] **Step 5.1: Heartbeat endpoint**

```rust
#[derive(Deserialize)]
pub struct HeartbeatRequest {
    pub daemon_version: Option<String>,
    pub pending_offline_count: i32,
}

pub async fn heartbeat(
    EdgeAuth(ctx, agent): EdgeAuth,
    State(state): State<AppState>,
    Json(req): Json<HeartbeatRequest>,
) -> Result<ApiResponse<()>, ApiError> {
    repo::update_heartbeat(&mut tx, agent.id, req.daemon_version, req.pending_offline_count).await?;
    Ok(ApiResponse::ok(()))
}
```

- [ ] **Step 5.2: Ingest endpoint**

```rust
#[derive(Deserialize)]
pub struct IngestRequest {
    pub idempotency_key: String,
    pub points: Vec<IngestPointRequest>,
}

#[derive(Deserialize)]
pub struct IngestPointRequest {
    pub chain_id: Uuid,
    pub source: SourceType,
    pub source_message_id: Uuid,
    pub measured_at: DateTime<Utc>,
    pub value: Option<f64>,
    pub qual_value: Option<String>,
}

pub async fn ingest(
    EdgeAuth(ctx, agent): EdgeAuth,
    State(state): State<AppState>,
    Json(req): Json<IngestRequest>,
) -> Result<ApiResponse<IngestResponse>, ApiError> {
    // idempotency check: lis_ingest_batches UNIQUE (tenant_id, idempotency_key)
    // If exists: return existing result (idempotent)
    // Else: repo::ingest_batch -> staged/quarantined counts
    // Return { batch_id, staged, quarantined }
}
```

- [ ] **Step 5.3: Router module**

```rust
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/edge/heartbeat", post(heartbeat))
        .route("/edge/ingest", post(ingest))
}
```

---

### Task 6: Admin API Routes

**Files:**
- Create: `crates/vietqora-api/src/routes/lis_bridge/admin.rs`
- Modify: `crates/vietqora-api/src/routes/lis_bridge/mod.rs` (include admin router)

**Interfaces:**
- Consumes: `TenantContext` (JWT auth), `require_write`, `require_flag(ManageLisBridgeSandbox)`, repo functions
- Produces: CRUD for agents, mappings, quarantine; stats endpoint

- [ ] **Step 6.1: Agent endpoints**

```rust
// POST   /agents              -> create (requires ManageLisBridgeSandbox)
// GET    /agents              -> list (VIEWER allowed)
// POST   /agents/{id}/rotate  -> rotate token, returns RAW TOKEN ONCE ONLY (requires ManageLisBridgeSandbox)
// DELETE /agents/{id}         -> revoke (requires ManageLisBridgeSandbox)
```

- [ ] **Step 6.2: Mapping endpoints**

```rust
// POST   /mappings            -> create (requires ManageLisBridgeSandbox)
// GET    /mappings            -> list with filters (VIEWER allowed)
// PATCH  /mappings/{id}       -> update (requires ManageLisBridgeSandbox)
// DELETE /mappings/{id}       -> delete (requires ManageLisBridgeSandbox)
```

- [ ] **Step 6.3: Quarantine endpoints**

```rust
// GET    /quarantine          -> list with filters (VIEWER allowed)
// POST   /quarantine/{id}/reprocess { chain_id } -> reprocess to staged (requires write + ManageLisBridgeSandbox)
// POST   /quarantine/{id}/dismiss                -> dismiss (requires write + ManageLisBridgeSandbox)
```

- [ ] **Step 6.4: Stats endpoint**

```rust
// GET /stats -> { agents_online, agents_total, points_staged_today, quarantine_pending }
```

- [ ] **Step 6.5: Mount in main api_v1.rs**

```rust
// In api_v1.rs:
mod lis_bridge;
...
.nest("/lis-bridge", lis_bridge::router())
```

---

### Task 7: vietqora-edge-bridge Crate (Static Binary)

**Files:**
- Create: `crates/vietqora-edge-bridge/Cargo.toml`
- Create: `crates/vietqora-edge-bridge/src/main.rs`
- Create: `crates/vietqora-edge-bridge/src/parser/hl7.rs`
- Create: `crates/vietqora-edge-bridge/src/parser/astm.rs`
- Create: `crates/vietqora-edge-bridge/src/scrubber.rs`
- Create: `crates/vietqora-edge-bridge/src/queue.rs`
- Create: `crates/vietqora-edge-bridge/src/daemon.rs`
- Create: `crates/vietqora-edge-bridge/src/auth.rs`
- Create: `crates/vietqora-edge-bridge/src/config.rs`

**Interfaces:**
- Consumes: `vietqora-domain` (types), `tokio`, `tokio-serial`, `nom`/`winnow`, `rusqlite`, `ed25519-dalek`, `reqwest`, `notify`
- Produces: Single static binary `vietqora-edge-bridge` (~10-15MB)

- [ ] **Step 7.1: Cargo.toml + workspace member**

```toml
# Cargo.toml
[package]
name = "vietqora-edge-bridge"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
vietqora-domain = { path = "../vietqora-domain" }
tokio = { version = "1.54", features = ["macros", "rt-multi-thread", "net", "signal", "time", "fs"] }
tokio-serial = "6.0"
nom = "7.1"
rusqlite = { version = "0.33", features = ["bundled"] }
ed25519-dalek = "2.0"
reqwest = { version = "0.13", features = ["rustls", "json"] }
notify = "6.1"
sha2 = "0.11"
hex = "0.4"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }
clap = { version = "4.5", features = ["derive"] }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
thiserror = "2.0"
anyhow = "1.0"
```

Add to workspace `Cargo.toml` members: `"crates/vietqora-edge-bridge"`

- [ ] **Step 7.2: HL7 v2.x MLLP Parser**

```rust
// parser/hl7.rs
// Parse MLLP framing: 0x0B ... 0x1C 0x0D
// Parse ORU^R01: MSH, PID (SKIP), PV1, ORC, OBR, OBX (results), NTE
// Return structured: { message_id, patient_id (for logging only, not stored), observations: [{test_code, value, unit, timestamp, qc_flag}] }
```

- [ ] **Step 7.3: ASTM E1381/E1394 Parser**

```rust
// parser/astm.rs
// Parse records: H (Header), P (Patient - SKIP), O (Order), R (Result), L (Terminator), Q (Query)
// Return structured: { message_id, observations: [{test_code, value, unit, timestamp, qc_flag, level}] }
```

- [ ] **Step 7.4: Zero-PII Scrubber**

```rust
// scrubber.rs
pub fn scrub_hl7(raw: &str) -> Result<String, ScrubError> {
    // Remove PID segment entirely
    // Remove any OBX with patient identifiers
    // Keep only QC observations (match qc_sample_pattern from config)
}

pub fn scrub_astm(raw: &str) -> Result<String, ScrubError> {
    // Remove P record entirely
    // Keep only O/R records where sample_id matches QC pattern
}
```

- [ ] **Step 7.5: SQLite WAL Queue**

```rust
// queue.rs
// Table: queued_messages (id, payload_json, source_type, created_at, attempts, last_error)
// WAL mode for durability
// Methods: enqueue, dequeue_batch(max), mark_sent, mark_failed, get_pending_count
```

- [ ] **Step 7.6: Edge Daemon Main Loop**

```rust
// daemon.rs
// 1. Load config (TCP/Serial/File, server URL, agent token)
// 2. Start listeners: TcpListener, SerialPort, File watcher (notify)
// 3. Parse incoming -> scrub -> enqueue to SQLite WAL
// 4. Heartbeat worker: every 30s POST /edge/heartbeat
// 5. Ingest worker: dequeue batch -> POST /edge/ingest with idempotency_key
//    - On success: mark_sent
//    - On retryable error: exponential backoff (1s, 2s, 4s, 8s, max 60s)
//    - On 401: alert token revoked
// 6. Graceful shutdown on SIGTERM
```

- [ ] **Step 7.7: Ed25519 Auth**

```rust
// auth.rs
// Sign device token: Ed25519 private key -> token string
// Verify: API does SHA256(token) lookup (constant-time)
```

- [ ] **Step 7.8: Build static binary**

```bash
cargo build --release -p vietqora-edge-bridge --target x86_64-unknown-linux-musl
# Verify: ldd shows static, size ~10-15MB
```

---

### Task 8: vietqora-lis-sim Crate (Simulator CLI)

**Files:**
- Create: `crates/vietqora-lis-sim/Cargo.toml`
- Create: `crates/vietqora-lis-sim/src/main.rs`
- Create: `crates/vietqora-lis-sim/src/hl7.rs`
- Create: `crates/vietqora-lis-sim/src/astm.rs`

**Interfaces:**
- Consumes: `tokio`, `clap`, `rand`, `vietqora-domain`
- Produces: CLI `vietqora-lis-sim` generating HL7/ASTM messages (valid + with PII for testing scrubber)

- [ ] **Step 8.1: Cargo.toml + workspace member**

```toml
[package]
name = "vietqora-lis-sim"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
vietqora-domain = { path = "../vietqora-domain" }
tokio = { version = "1.54", features = ["macros", "rt-multi-thread", "net"] }
clap = { version = "4.5", features = ["derive"] }
rand = "0.8"
serde = { version = "1.0", features = ["derive"] }
```

Add to workspace members.

- [ ] **Step 8.2: HL7 Generator**

```rust
// hl7.rs
// Generate ORU^R01 with:
//   - Valid QC observations (sample_id = "QC-L1-001")
//   - With PII (PID segment with fake patient) for scrubber test
//   - Malformed messages for error handling test
// Send via TCP (MLLP) or write to file
```

- [ ] **Step 8.3: ASTM Generator**

```rust
// astm.rs
// Generate ASTM E1394 with:
//   - H, P (with PII), O, R, L records
//   - QC sample patterns
```

- [ ] **Step 8.4: CLI**

```rust
// main.rs
// Subcommands: hl7, astm
// Options: --host, --port, --file, --rate, --count, --with-pii
```

---

### Task 9: Integration Tests (E2E)

**Files:**
- Modify: `crates/vietqora-api/tests/mod013_lis_bridge.rs`

**Interfaces:**
- Consumes: All above tasks
- Produces: Test suite verifying full flow

- [ ] **Step 9.1: Test: Sim → Bridge → API → staged points**

```rust
#[tokio::test]
async fn e2e_lis_sim_to_staged_points() {
    // 1. Start test DB (supabase local)
    // 2. Create tenant, equipment, test_catalog, qc_lot, iqc_chain, mapping
    // 3. Create edge agent, get token
    // 4. Run vietqora-lis-sim to send HL7 with QC data + PII
    // 5. Run vietqora-edge-bridge (or call ingest directly for speed)
    // 6. Verify iqc_staged_points has points, NO PII in lis_device_messages
    // 7. Verify lis_quarantine_items empty (mapping exists)
}
```

- [ ] **Step 9.2: Test: Quarantine flow (no mapping)**

```rust
#[tokio::test]
async fn quarantine_when_no_mapping() {
    // Send ingest with unknown test_code
    // Verify points go to lis_quarantine_items with reason='NO_MAPPING'
    // Call reprocess with valid chain_id
    // Verify points move to iqc_staged_points
}
```

- [ ] **Step 9.3: Test: Idempotency**

```rust
#[tokio::test]
async fn ingest_idempotent() {
    // POST /edge/ingest same idempotency_key twice
    // Verify only ONE batch in lis_ingest_batches, ONE set of staged points
}
```

- [ ] **Step 9.4: Test: Cross-tenant IDOR**

```rust
#[tokio::test]
async fn edge_agent_cannot_cross_tenant() {
    // Two tenants, two agents
    // Agent A token tries to ingest for Tenant B data
    // Verify 401/403
}
```

- [ ] **Step 9.5: Test: Token revocation**

```rust
#[tokio::test]
async fn revoked_token_rejected() {
    // Create agent, revoke via admin API
    // Call heartbeat/ingest with revoked token
    // Verify 401
}
```

- [ ] **Step 9.6: Test: RBAC 3-layer**

```rust
#[tokio::test]
async fn admin_endpoints_rbac() {
    // VIEWER: GET /agents OK, POST /agents 403
    // LAB_STAFF: GET /mappings OK, POST /mappings 403 (needs flag)
    // LAB_ADMIN: all OK
}
```

---

### Task 10: Verification Gates (All Must Pass)

- [ ] **Step 10.1: DB migration + pgTAP**

```bash
npx -y supabase db reset --local && npx -y supabase test db --local
# Expected: 59 tables, 6 pgTAP files, all PASS
```

- [ ] **Step 10.2: Rust workspace checks**

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
RUST_TEST_THREADS=1 cargo test --workspace -- --test-threads=1
# Expected: 0 fmt diff, 0 clippy warnings, all tests PASS (including new mod013 tests)
```

- [ ] **Step 10.3: Edge binary builds static**

```bash
cargo build --release -p vietqora-edge-bridge --target x86_64-unknown-linux-musl
file target/x86_64-unknown-linux-musl/release/vietqora-edge-bridge
# Expected: "statically linked", size 10-15MB
```

- [ ] **Step 10.4: Simulator works**

```bash
cargo run -p vietqora-lis-sim -- hl7 --help
# Expected: CLI help prints
```

- [ ] **Step 10.5: Update HANDOFF.md**

Add API contract section with exact JSON payloads for 2.5B consumption.

- [ ] **Step 10.6: Commit**

```bash
git add -A
git commit -m "feat(mod013): Gói 2.5A complete - M21, API routes, edge-bridge, lis-sim"
```

---

## Execution Handoff

Plan complete. Recommended execution: **Subagent-driven** — each task (1-10) has clear interfaces and independent test cycles; a reviewer should verify each task before the next starts, especially for security-critical code (edge auth, PII scrubber, idempotency).