# Trợ lý Chatbot AI VIETQORA (`MOD-AI` — Pha AI-1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use `superpowers:subagent-driven-development` (recommended) or `superpowers:executing-plans` to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Lưu ý kỷ luật VIETQORA (`CLAUDE.md`): **không tự chạy `git commit`/`push`/`tag`** khi chưa được chủ dự án duyệt.

**Goal:** Tích hợp Trợ lý AI đọc-chỉ (`MOD-AI` Pha AI-1) vào `vietqora-api` (Rust Axum SSE) và `web/` (`AppShell` Right Drawer `480px`) để hướng dẫn dùng phần mềm, giải thích chuyên môn QLCL và tra cứu dữ liệu sống + SOP nội bộ theo từng Lab một cách an toàn tuyệt đối.

**Architecture:** Toàn bộ luồng chat đi qua `vietqora-api` dưới `auth_middleware`, qua 4 lớp chắn tuần tự: Zero-PII Input Guard → Atomic Daily Tenant Quota → Orchestrator gọi tối đa 3 lượt trong 8 Typed Read-Only Rust Tools (`TenantTx::begin_repeatable_read`, kiểm RBAC 2 lớp & 7 `permission_flags`) → `LlmProvider` trait (Gemini / OpenAI-compatible qua `reqwest`, có `MockLlmProvider` cho test offline). Lịch sử hội thoại và hạn mức lưu trên 3 bảng PostgreSQL mới với `ENABLE + FORCE RLS` (migration tăng tiến `Mxx`, không sửa `M00–M22`), đẩy kết quả về React Right Drawer qua SSE kèm nguồn trích dẫn.

**Architecture Diagram:**

```mermaid
graph TD
    subgraph Frontend["web/src/features/assistant/"]
        BTN["AssistantLauncher (AppShell)"] --> DRW["AssistantDrawer (480px)"]
        DRW --> API_C["api.ts (SSE Client)"]
    end

    subgraph Backend["crates/vietqora-api/src/routes/assistant/"]
        API_C -->|"POST /api/v1/assistant/chat"| MOD["mod.rs (Router + Auth)"]
        MOD --> PII["pii_guard.rs (Zero-PII)"]
        PII --> QTA["quota.rs (Atomic Daily Cap)"]
        QTA --> ORC["orchestrator.rs (Max 3 Rounds)"]
        ORC <--> PRV["provider.rs (Gemini / OpenAI / Mock)"]
        ORC --> TLS["tools.rs + tools_ops.rs (8 Read-Only Tools)"]
        ORC --> KNW["knowledge.rs (App Guide + SOP/Knowledge FTS)"]
    end

    subgraph Database["Supabase PostgreSQL (Migration Mxx + RLS)"]
        QTA --> T_QTA["ai_usage_daily"]
        MOD --> T_CNV["ai_conversations / ai_messages"]
        TLS --> T_OPS["iqc_* / inventory_* / equipment / eqa_* / capa_*"]
        KNW --> T_SOP["sop_documents / knowledge_items"]
    end
```

**Tech Stack:** Rust 2024 (`Axum 0.8`, `Tokio`, `SQLx 0.9`, `reqwest 0.13`, `serde_json`), PostgreSQL 16/17 (`RLS`, `pg_trgm`, `unaccent`, `pgTAP`), React 19 + TypeScript + Tailwind CSS + TanStack Query + Playwright.

**Spec:** [2026-12-14-ai-assistant-design.md](file:///e:/HUNG/Newapp/vietqora/docs/superpowers/specs/2026-12-14-ai-assistant-design.md)

## Global Constraints
- **Không sửa vùng khóa:** Cấm sửa migrations `M00–M22`, `MOD-003` (`/iqc`), `MOD-013` (`/lis-bridge`), `MOD-014`, `/catalogs`, `/capa`.
- **Rust Native & giới hạn kích thước:** Không dùng Python/Node service phụ; `#![forbid(unsafe_code)]`; không `.unwrap()`/`.expect()` trên đường dẫn runtime; giữ mọi file nguồn mới `< 300` dòng.
- **Môi trường chạy lệnh:** Backend & Supabase chạy qua WSL2 (`wsl -e bash -lc "cd /mnt/e/HUNG/Newapp/vietqora && ..."`), Frontend (`web/`) chạy trên Windows PowerShell.
- **Bí mật & Zero-PII:** Chỉ khai báo tên biến trong `.env.example`, che `<redacted>` cho `AI_API_KEY` trong `Debug`; cấm lưu hoặc gửi PII bệnh nhân ra LLM.
- **Giao diện `Clinical Compact`:** Nền `#F8FAFC`, bề mặt `#FFFFFF`, viền `#E2E8F0`, thương hiệu `#0F4C81`, `tabular-nums`, Right Drawer `480px`, không dùng `dangerouslySetInnerHTML`, tự ẩn khi `AutoLockOverlay` bật.

## Review Focus
1. **Lộ hội thoại giữa 2 nhân viên cùng Lab:** User A và User B trong cùng `tenant_id` (ví dụ `LAB_ADMIN` và `VIEWER`) không bao giờ đọc/xóa được `ai_conversations` hoặc `ai_messages` của nhau → ghim ở `pgTAP` (Task 1) và `mod_ai_assistant.rs` (Task 5).
2. **Lộ đơn giá/chi phí qua tool đọc dữ liệu:** Tài khoản thiếu cờ `VIEW_INVENTORY_FINANCIAL` hỏi "tổng giá trị kho" hoặc "lô sắp hết hạn giá bao nhiêu" → JSON tool tuyệt đối không chứa `unit_price`/`cost_amount` → ghim ở Task 3 & Task 5.
3. **Lộ SOP bản `DRAFT`/`OBSOLETE` hoặc đợt EQA `VOID`:** `VIEWER` / Cấp 2 tìm SOP chỉ nhận `status = 'ACTIVE'`; truy vấn EQA luôn lọc `r.phase <> 'VOID'` → ghim ở Task 3 & Task 5.
4. **Race condition vượt hạn mức ngày:** 2 request đồng thời chạm ngưỡng `daily_limit` không được cùng qua cổng → nguyên tử qua `INSERT ... ON CONFLICT DO UPDATE WHERE request_count < $limit` → ghim ở Task 4 & Task 5.
5. **Khởi động không cấu hình AI & Zero-PII bypass:** Thiếu `AI_API_KEY` vẫn boot bình thường (`enabled: false`), thiếu một phần `AI_*` báo `ConfigError::Missing`; câu hỏi chứa CCCD 12 số, SĐT VN, `PID|`, `P|`, `BN:` bị chặn `422 PII_REJECTED` trước khi chạm DB/LLM → ghim ở Task 2 & Task 5.

---

### Task 1: Migration Tăng Tiến `Mxx` (3 Bảng AI + RLS) & Bộ Test `pgTAP`

**Files:**
- Create: `supabase/migrations/<next_timestamp>_m<xx>_ai_assistant.sql` *(chọn số tăng tiến kế tiếp sau migration mới nhất lúc thi công, ví dụ `m23` hoặc `m24`)*
- Test: `supabase/tests/11_ai_assistant_rls.test.sql`

**Interfaces:**
- Consumes: `public.tenants(id)`, `public.users(tenant_id, id)`, `app.current_tenant_id()`, `app.current_user_id()`, `app.tenant_is_active()`, role `vietqora_api`.
- Produces: Tables `public.ai_conversations`, `public.ai_messages`, `public.ai_usage_daily` (cả 3 bật `ENABLE + FORCE ROW LEVEL SECURITY`, `REVOKE ALL` từ `anon`/`authenticated`, `REVOKE DELETE` trên `ai_usage_daily` từ `vietqora_api`).

- [ ] **Step 1: Viết bộ test `pgTAP` đỏ trước**

Tạo `supabase/tests/11_ai_assistant_rls.test.sql` với `select plan(16);` khẳng định:
- 3 bảng `ai_conversations`, `ai_messages`, `ai_usage_daily` tồn tại và 3/3 bật `relrowsecurity = true` + `relforcerowsecurity = true`.
- `anon` và `authenticated` có `0` quyền `SELECT/INSERT/UPDATE/DELETE`; `vietqora_api` không có quyền `DELETE` trên `ai_usage_daily`.
- Cross-tenant: Lab A không đọc/ghi được hội thoại của Lab B.
- Same-tenant user isolation: User A và User B trong cùng Lab A không đọc/sửa/xóa được hội thoại/tin nhắn của nhau.
- `VIEWER` ngoại lệ hợp lệ: `VIEWER` tạo, đọc, xóa được hội thoại của chính mình khi `app.is_viewer = 'true'`.
- `CHECK` Zero-PII trên `ai_messages.content` chặn chuỗi chứa `PID|` hoặc `\rP|`.
- Lab `SUSPENDED` bị chặn ghi vào `ai_conversations`.

- [ ] **Step 2: Chạy `pgTAP` xác nhận FAIL**

Run (WSL2): `npx -y supabase test db`
Expected: FAIL vì 3 bảng AI chưa tồn tại.

- [ ] **Step 3: Viết migration `Mxx` (`< 200` dòng)**

Tạo `supabase/migrations/<next_timestamp>_m<xx>_ai_assistant.sql` định nghĩa đúng 3 bảng theo [2026-12-14-ai-assistant-design.md §5.1](file:///e:/HUNG/Newapp/vietqora/docs/superpowers/specs/2026-12-14-ai-assistant-design.md#L76-L86):
- FK kép `(tenant_id, user_id) REFERENCES public.users(tenant_id, id) ON DELETE RESTRICT` và `(tenant_id, conversation_id) REFERENCES public.ai_conversations(tenant_id, id) ON DELETE CASCADE`.
- Policy chính chủ trên `ai_conversations` & `ai_messages`: `tenant_id = app.current_tenant_id() AND user_id = app.current_user_id() AND app.tenant_is_active()` (không chặn `app.is_viewer()`).
- Policy tenant trên `ai_usage_daily`: `SELECT/INSERT/UPDATE` theo `tenant_id = app.current_tenant_id() AND app.tenant_is_active()`, cấm `DELETE`.
- Cấp quyền tối thiểu cho `vietqora_api`, `REVOKE ALL` từ `anon`/`authenticated`.

- [ ] **Step 4: Chạy lại `db reset` + `pgTAP`**

Run (WSL2): `npx -y supabase db reset && npx -y supabase test db`
Expected: PASS 100% (bao gồm toàn bộ `01`..`11`).

---

### Task 2: Cấu Hình `AiConfig`, Zero-PII Guard & `LlmProvider` Trait

**Files:**
- Modify: `.env.example`, `crates/vietqora-api/src/config.rs`, `crates/vietqora-api/src/state.rs`
- Create: `crates/vietqora-api/src/routes/assistant/pii_guard.rs`
- Create: `crates/vietqora-api/src/routes/assistant/provider.rs`
- Create: `crates/vietqora-api/src/routes/assistant/dto.rs`

**Interfaces:**
- Consumes: `Config::from_lookup` ([config.rs](file:///e:/HUNG/Newapp/vietqora/crates/vietqora-api/src/config.rs#L78)), `vietqora_domain::ApiError`, `reqwest::Client`.
- Produces:
  - `pub struct AiConfig { pub provider: AiProviderKind, pub base_url: Option<String>, pub api_key: String, pub model: String, pub daily_quota_per_tenant: i32 }` (custom `Debug` che `api_key` bằng `<redacted>`).
  - `pub fn validate_user_prompt(input: &str) -> Result<String, ApiError>` (giới hạn `1..=2000` ký tự, trả `422` khi phát hiện PII).
  - `#[async_trait] pub trait LlmProvider: Send + Sync { async fn complete(&self, req: LlmRequest) -> Result<LlmResponse, ApiError>; }` cùng `GeminiProvider`, `OpenAiCompatProvider`, và `MockLlmProvider` (`#[cfg(any(test, feature = "test-support"))]` hoặc public helper trong lib cho integration test).

- [ ] **Step 1: Viết unit test đỏ cho `AiConfig`, `validate_user_prompt`, và parse phản hồi provider**

Thêm unit tests trong `config.rs`, `pii_guard.rs`, `provider.rs`:
- `ai_config_optional_and_redacted_in_debug`: không đặt biến `AI_*` → `config.ai == None`; đặt `AI_PROVIDER=gemini` nhưng thiếu `AI_API_KEY` → `ConfigError::Missing("AI_API_KEY")`; `format!("{c:?}")` không chứa chuỗi key thật.
- `pii_guard_rejects_cccd_phone_and_hl7_astm`: từ chối `"Tra cứu BN: Nguyễn Văn A"`, `"CCCD 012345678901"`, `"SĐT 0912345678"`, `"PID|1||123"`, `"H|...\rP|1"`; chấp nhận `"Máy AU480 bị Hard-Lock hôm nay vì sao?"`, `"Giải thích quy tắc Westgard 1-3s và Z-score 2.5"`.
- `provider_parses_tool_call_and_text_without_unwrap`: parse phản hồi JSON Gemini & OpenAI-compatible (cả nhánh text và tool_call), lỗi JSON trả `ApiError` thay vì panic.

- [ ] **Step 2: Chạy test xác nhận FAIL**

Run (WSL2): `cargo test -p vietqora-api --lib -- assistant`
Expected: FAIL (module/hàm chưa tồn tại).

- [ ] **Step 3: Triển khai `AiConfig`, `pii_guard.rs`, `dto.rs`, `provider.rs`**

- Khai báo biến mẫu `AI_PROVIDER`, `AI_BASE_URL`, `AI_API_KEY`, `AI_MODEL`, `AI_DAILY_QUOTA_PER_TENANT` (comment mặc định tắt) trong `.env.example`.
- Cập nhật `Config` và `AppState` giữ `ai_provider: Option<Arc<dyn LlmProvider>>` + `ai_daily_quota: i32`.
- Giữ mỗi file `< 280` dòng, timeout HTTP `30s`, không `.unwrap()`/`.expect()` runtime.

- [ ] **Step 4: Chạy test & clippy xác nhận PASS**

Run (WSL2): `cargo test -p vietqora-api --lib && cargo clippy --workspace --all-targets -- -D warnings`
Expected: PASS, 0 warnings.

---

### Task 3: 8 Typed Read-Only Tools & Kho Tri Thức/SOP (`TenantTx` + RBAC 2 Lớp)

**Files:**
- Create: `crates/vietqora-api/src/routes/assistant/tools.rs`
- Create: `crates/vietqora-api/src/routes/assistant/tools_ops.rs`
- Create: `crates/vietqora-api/src/routes/assistant/knowledge.rs`

**Interfaces:**
- Consumes: `TenantTx::begin_repeatable_read`, `TenantContext`, `PermissionFlag::ViewInventoryFinancial`, `RoleCode`.
- Produces:
  - `pub struct ToolExecution { pub tool_name: &'static str, pub summary_json: serde_json::Value, pub citation: Citation }`
  - `pub fn tool_definitions(ctx: &TenantContext) -> Vec<ToolSpec>`
  - `pub async fn execute_tool(tx: &mut TenantTx<'_>, ctx: &TenantContext, call: &ToolCall) -> Result<ToolExecution, ApiError>`
  - 8 tên tool cố định: `search_app_guide`, `get_hard_locks_and_iqc_alerts`, `get_inventory_alerts`, `get_equipment_status`, `get_eqa_overview`, `get_open_capas`, `search_sop_and_knowledge`, `get_lab_shift_summary`.

- [ ] **Step 1: Viết unit test đỏ cho bộ lọc quyền và sổ tay HDSD nhúng**

Thêm unit tests trong `knowledge.rs` và `tools.rs`:
- `app_guide_matches_vietnamese_diacritics_and_route`: hỏi `"hard lock"` ở route `"/iqc"` trả đúng mục hướng dẫn IQC Hard-Lock; hỏi `"2429"` trả đúng tóm tắt Tủ 2429-BYT.
- `financial_fields_omitted_without_flag`: helper dựng payload `inventory_alerts` khi `has_financial_flag = false` không chứa key `unit_price` / `total_value`.
- `sop_filter_forces_active_for_viewer_and_level2`: helper dựng điều kiện lọc SOP trả `active_only = true` cho `VIEWER` và cho `LAB_STAFF` thiếu `documents_editor`.
- `unknown_tool_name_returns_validation_error`: tool lạ ngoài danh sách 8 tool bị từ chối sạch, không panic.

- [ ] **Step 2: Chạy test xác nhận FAIL**

Run (WSL2): `cargo test -p vietqora-api --lib -- routes::assistant`
Expected: FAIL.

- [ ] **Step 3: Triển khai `knowledge.rs`, `tools.rs`, `tools_ops.rs` (mỗi file `< 290` dòng)**

- `knowledge.rs`: nhúng bảng mục lục HDSD VIETQORA + thuật ngữ QLCL (Westgard, Six Sigma, ISO 13528, FEFO, CAPA 5-Why/5M, 2429-BYT, XNGTSD) + truy vấn `sop_documents` & `knowledge_items` bằng `unaccent` + `pg_trgm` (giới hạn `LIMIT 10`, cưỡng chế `status = 'ACTIVE'` cho người xem Cấp 2).
- `tools_ops.rs`: cài 6 tool đọc dữ liệu sống trên `TenantTx::begin_repeatable_read`, giới hạn cứng `LIMIT 20` dòng/tool, EQA luôn `r.phase <> 'VOID'`, ẩn `unit_price`/`cost_amount` khi thiếu `VIEW_INVENTORY_FINANCIAL`, trả kèm `queried_at` (ISO-8601) trong `Citation`.
- `tools.rs`: dispatcher kiểm whitelist 8 tool, không cho phép bất kỳ lệnh ghi DB nào.

- [ ] **Step 4: Chạy test & clippy xác nhận PASS**

Run (WSL2): `cargo test -p vietqora-api --lib -- routes::assistant && cargo clippy --workspace --all-targets -- -D warnings`
Expected: PASS, 0 warnings.

---

### Task 4: Quota Nguyên Tử, Orchestrator SSE & Routes `/api/v1/assistant/*`

**Files:**
- Create: `crates/vietqora-api/src/routes/assistant/quota.rs`
- Create: `crates/vietqora-api/src/routes/assistant/orchestrator.rs`
- Create: `crates/vietqora-api/src/routes/assistant/mod.rs`
- Modify: `crates/vietqora-api/src/routes/mod.rs`, `crates/vietqora-api/src/routes/api_v1.rs`

**Interfaces:**
- Consumes: `pii_guard::validate_user_prompt`, `provider::LlmProvider`, `tools::{tool_definitions, execute_tool}`, `TenantTx`.
- Produces: `pub fn router() -> Router<AppState>` đăng ký 5 endpoints:
  - `GET /api/v1/assistant/status`
  - `GET /api/v1/assistant/conversations`
  - `GET /api/v1/assistant/conversations/{id}/messages`
  - `DELETE /api/v1/assistant/conversations/{id}`
  - `POST /api/v1/assistant/chat` (`text/event-stream` với các sự kiện `meta`, `tool`, `delta`, `citations`, `done`, `error`).

- [ ] **Step 1: Viết unit test đỏ cho `orchestrator` (giới hạn tối đa 3 lượt tool)**

Thêm test trong `orchestrator.rs`:
- `orchestrator_caps_tool_rounds_at_three`: mock provider luôn yêu cầu gọi tool liên tục → orchestrator dừng đúng sau `3` vòng, không treo vô hạn, trả câu trả lời tóm tắt an toàn.
- `orchestrator_injects_role_and_route_into_system_prompt`: system prompt chứa `role`, `current_route`, quy tắc không bịa số liệu và nhắc trích dẫn nguồn.

- [ ] **Step 2: Chạy test xác nhận FAIL**

Run (WSL2): `cargo test -p vietqora-api --lib -- routes::assistant::orchestrator`
Expected: FAIL.

- [ ] **Step 3: Triển khai `quota.rs`, `orchestrator.rs`, `mod.rs` và gắn vào `api_v1.rs`**

- `quota.rs`: `pub async fn reserve_daily_quota(tx: &mut TenantTx<'_>, limit: i32) -> Result<i32, ApiError>` dùng `INSERT INTO public.ai_usage_daily (...) VALUES ($1, CURRENT_DATE, 1, 0) ON CONFLICT (tenant_id, usage_date) DO UPDATE SET request_count = ai_usage_daily.request_count + 1 WHERE ai_usage_daily.request_count < $2 RETURNING request_count` → trả `429 RATE_LIMITED` nếu `None`.
- `orchestrator.rs`: lấy tối đa `10` tin nhắn gần nhất, vòng lặp gọi LLM tối đa `3` tool round, tổng hợp `citations`, lưu tin nhắn `ASSISTANT` và trả SSE stream (`Cache-Control: no-store`).
- `mod.rs`: kiểm `ensure_lab_read_access(&ctx)`, nếu `state.ai_provider.is_none()` trả `503` cho `/chat` và `{ enabled: false }` cho `/status`.

- [ ] **Step 4: Kiểm tra biên dịch & clippy**

Run (WSL2): `cargo check --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: PASS, 0 warnings.

---

### Task 5: Integration Test Postgres Thật (`mod_ai_assistant.rs`)

**Files:**
- Create: `crates/vietqora-api/tests/mod_ai_assistant.rs` (`< 300` dòng, tách fixture nếu cần)

**Interfaces:**
- Consumes: Router `vietqora-api` + `MockLlmProvider` + cụm Supabase cục bộ.
- Produces: Bộ test khóa vĩnh viễn 5 mục trong `Review Focus` và hợp đồng API `/api/v1/assistant/*`.

- [ ] **Step 1: Viết 6 integration tests trên Postgres thật**

1. `status_returns_disabled_when_ai_unconfigured`: không cấu hình `AI_*` → `GET /api/v1/assistant/status` trả `200 { enabled: false }`.
2. `chat_blocks_zero_pii_before_db_and_llm`: gửi CCCD/SĐT/`PID|` → `422 PII_REJECTED`, `0` dòng mới trong `ai_messages` và `ai_usage_daily`.
3. `conversation_isolation_cross_lab_and_same_lab_users`: Lab B gọi conversation ID của Lab A → `404`; User B cùng Lab gọi conversation ID của User A → `404`.
4. `viewer_can_chat_and_financial_and_draft_sop_are_hidden`: `VIEWER` gọi tool `get_inventory_alerts` & `search_sop_and_knowledge` thành công (`200`), payload tool không chứa `unit_price`, không trả SOP `DRAFT`/`OBSOLETE`, và loại trừ EQA `VOID`.
5. `quota_enforced_atomically_under_concurrency`: đặt `daily_quota = 1`, bắn `2` request song song bằng `tokio::join!` → đúng `1` thành công và `1` trả `429`.
6. `sse_stream_returns_meta_tool_delta_citations_done`: xác minh định dạng SSE đầy đủ và tin nhắn lưu bền vững qua `GET /conversations/{id}/messages`.

- [ ] **Step 2: Chạy bộ integration test & full workspace test**

Run (WSL2):
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
RUST_TEST_THREADS=1 cargo test -p vietqora-api --test mod_ai_assistant -- --test-threads=1
RUST_TEST_THREADS=1 cargo test --workspace -- --test-threads=1
```
Expected: 100% PASS.

---

### Task 6: Frontend Trợ Lý AI (`Clinical Compact` Right Drawer + `AppShell` + Playwright E2E)

**Files:**
- Create: `web/src/features/assistant/types.ts`
- Create: `web/src/features/assistant/api.ts`
- Create: `web/src/features/assistant/prompts.ts` *(chip gợi ý theo route & vai trò)*
- Create: `web/src/features/assistant/MessageContent.tsx` *(render markdown an toàn không `dangerouslySetInnerHTML`, `tabular-nums`)*
- Create: `web/src/features/assistant/AssistantDrawer.tsx` (`< 300` dòng)
- Create: `web/src/features/assistant/AssistantLauncher.tsx` *(nút nổi góc dưới phải + lazy-load Drawer)*
- Modify: `web/src/layouts/AppShell.tsx` *(gắn `<AssistantLauncher currentRoute={location.pathname} isLocked={isLocked} />`)*

**Interfaces:**
- Consumes: `/api/v1/assistant/{status,conversations,chat}`, `useAuth()` (`me`, `isLocked`), `RightDrawer` (`480px`).
- Produces: Nút nổi `Trợ lý AI` + Drawer chat SSE hoạt động trên mọi trang sau đăng nhập.

- [ ] **Step 1: Cài đặt `types.ts`, `api.ts` (SSE reader dùng `fetch` + `ReadableStream`, hỗ trợ `AbortController`), và `prompts.ts`**

- `prompts.ts` định nghĩa 3 chip gợi ý ngắn gọn tiếng Việt theo `currentRoute` (`/iqc`, `/eqa`, `/equipment-inventory`, `/capa`, `/catalogs`, `/dashboard`) và tự ẩn gợi ý quản trị với `VIEWER`/`LAB_STAFF`.

- [ ] **Step 2: Cài đặt `MessageContent.tsx`, `AssistantDrawer.tsx`, `AssistantLauncher.tsx` và gắn vào `AppShell.tsx`**

- Ẩn hoàn toàn khi `status.enabled === false` hoặc `isLocked === true`.
- Không hiển thị mã kỹ thuật IT (`MOD-AI`, token count raw) với `LAB_STAFF` & `VIEWER`.
- Hiển thị badge nguồn trích dẫn (`Nguồn: ...`) và dòng nhắc gọn *"Chỉ mang tính tham khảo — không nhập thông tin bệnh nhân"*.
- Dùng `React.lazy` + `ErrorBoundary` cho `AssistantDrawer`.

- [ ] **Step 3: Kiểm chứng TypeScript & Bundle (Windows PowerShell)**

Run: `npm --prefix web run typecheck; npm --prefix web run build`
Expected: `0` lỗi TypeScript, `0` lỗi build, không dùng `any`/`@ts-ignore`/`@ts-expect-error`.

- [ ] **Step 4: Kiểm thử Playwright 3 vai trò (Desktop `1440×900` & Mobile `375×812`)**

Kiểm chứng với `LAB_ADMIN`, `LAB_STAFF`, `VIEWER`:
- Nút Trợ lý AI hiển thị gọn, không che nút hành động chính, không gây tràn ngang (`scrollWidth <= innerWidth`).
- Mở Drawer gửi câu hỏi → nhận stream + badge nguồn trích dẫn; gửi chuỗi có `PID|` → hiện thông báo lỗi `422` rõ ràng; kích hoạt Khóa màn hình (`AutoLock`) → Drawer tự đóng/ẩn.
- `0 console.error`, `0 pageerror`, `0` lỗi Network 4xx/5xx ngoài ca test cố ý `422`.

---

### Cổng Bàn Giao Cuối Pha AI-1
- [ ] Chạy kiểm toán `Claude-BugHunter` + `code-quality-reviewer` trên toàn bộ diff `MOD-AI`.
- [ ] Cập nhật `HANDOFF.md` đủ 5 mục; **không** tự chạy `git commit`/`push`/`tag`, trình báo cáo để chủ dự án duyệt & chốt commit.
