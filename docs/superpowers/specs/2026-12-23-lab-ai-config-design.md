# Design Spec — Gói 5.6: Cấu hình Trợ lý AI riêng theo từng Lab (BYOK + OpenRouter OAuth PKCE)

- **Ngày chốt:** 2026-12-23
- **Chủ dự án chọn:** Phương án A (3 chế độ: Mặc định hệ thống / Tắt · Nhập API Key BYOK · Đăng nhập tài khoản AI 1-chạm OpenRouter OAuth PKCE + nút bánh răng cấu hình nhanh trong khung chat cho `LAB_ADMIN`)
- **Phạm vi:** Migration `M36` (`95 → 96` bảng FORCE RLS) · Backend `vietqora-api` (`/api/v1/assistant/settings*`) · Frontend `/system-admin` (Tab `Trợ lý AI`) & `AssistantDrawer`
- **Vai trò phân công:** Claude Code triển khai → AGY kiểm toán độc lập, chạy `supabase db reset && test db`, `cargo test`, `typecheck/build` và Playwright E2E 3 vai trò.

---

## 1. Mục tiêu & Chế độ hoạt động

Mỗi Phòng Xét nghiệm (`tenant_id`) do **Quản lý Lab** (`LAB_ADMIN`, hoặc `SUPER_ADMIN` khi đang mở phiên Super Lab Switcher) tự chủ cấu hình Trợ lý AI với 4 chế độ (`mode`):

1. **`SYSTEM_DEFAULT`** *(mặc định khi chưa cấu hình)*: Dùng chung cấu hình AI mặc định của máy chủ (`.env` `AI_*`) nếu máy chủ có bật.
2. **`DISABLED`**: Tắt hoàn toàn Trợ lý AI cho Lab hiện tại (kể cả khi máy chủ có bật AI mặc định).
3. **`LAB_API_KEY` (BYOK)**: Lab tự nhập API Key riêng & chọn nhà cung cấp từ danh sách preset:
   - `gemini` — Google Gemini (`https://generativelanguage.googleapis.com/v1beta`, mặc định `gemini-2.5-flash`) + link nhanh lấy key tại Google AI Studio.
   - `openai` — OpenAI (`https://api.openai.com/v1`, mặc định `gpt-4o-mini`).
   - `openrouter` — OpenRouter (`https://openrouter.ai/api/v1`, mặc định `google/gemini-2.5-flash`).
   - `deepseek` — DeepSeek (`https://api.deepseek.com/v1`, mặc định `deepseek-chat`).
   - `groq` — Groq (`https://api.groq.com/openai/v1`, mặc định `llama-3.3-70b-versatile`).
   - `custom_openai` — Máy chủ OpenAI-Compatible tùy chỉnh (Ollama / vLLM / LiteLLM / Gateway riêng).
4. **`OPENROUTER_OAUTH` (Đăng nhập tài khoản AI 1-chạm)**:
   - Quản lý Lab bấm **"Đăng nhập tài khoản OpenRouter"** → chuyển hướng chuẩn OAuth PKCE (`S256`) sang `https://openrouter.ai/auth?callback_url=<origin>/system-admin?tab=ai&code_challenge=...&code_challenge_method=S256`.
   - Khi quay lại `/system-admin?tab=ai&code=...`, trình duyệt gửi `{ code, code_verifier }` lên backend `POST /api/v1/assistant/settings/openrouter/exchange`.
   - Backend đổi `code` lấy API key từ `https://openrouter.ai/api/v1/auth/keys`, **mã hóa ngay bằng AES-256-GCM** vào `public.tenant_ai_settings`, và **không bao giờ trả raw key về trình duyệt**.

---

## 2. Cơ sở dữ liệu (`M36` — `supabase/migrations/20261224000038_m36_tenant_ai_settings.sql`)

- Thêm 1 bảng `public.tenant_ai_settings` (nâng tổng bảng `public` từ **95 → 96**):
  - `tenant_id uuid PRIMARY KEY REFERENCES public.tenants(id) ON DELETE RESTRICT`
  - `mode text NOT NULL DEFAULT 'SYSTEM_DEFAULT' CHECK (mode IN ('SYSTEM_DEFAULT', 'DISABLED', 'LAB_API_KEY', 'OPENROUTER_OAUTH'))`
  - `provider_preset text NOT NULL DEFAULT 'gemini' CHECK (provider_preset IN ('gemini', 'openai', 'openrouter', 'deepseek', 'groq', 'custom_openai'))`
  - `provider_kind text NOT NULL DEFAULT 'gemini' CHECK (provider_kind IN ('gemini', 'openai_compatible'))`
  - `base_url text CHECK (base_url IS NULL OR char_length(base_url) <= 255)`
  - `model text NOT NULL DEFAULT 'gemini-2.5-flash' CHECK (char_length(model) BETWEEN 1 AND 128)`
  - `api_key_enc text` *(AES-256-GCM ciphertext, KHÔNG lưu plaintext)*
  - `api_key_hint text CHECK (api_key_hint IS NULL OR char_length(api_key_hint) <= 24)`
  - `daily_quota integer NOT NULL DEFAULT 100 CHECK (daily_quota BETWEEN 1 AND 100000)`
  - `oauth_connected_at timestamptz`
  - `last_tested_at timestamptz`, `last_test_ok boolean`
  - `updated_by uuid`, `created_at timestamptz NOT NULL DEFAULT now()`, `updated_at timestamptz NOT NULL DEFAULT now()`
  - FK kép cùng tenant: `FOREIGN KEY (tenant_id, updated_by) REFERENCES public.users(tenant_id, id)`
- Bảo mật tầng DB:
  - `ENABLE ROW LEVEL SECURITY` + `FORCE ROW LEVEL SECURITY`.
  - `REVOKE ALL ON public.tenant_ai_settings FROM PUBLIC, anon, authenticated;`
  - `GRANT SELECT, INSERT, UPDATE ON public.tenant_ai_settings TO vietqora_api;` (KHÔNG cấp `DELETE` — xóa key thực hiện bằng `UPDATE SET api_key_enc = NULL, api_key_hint = NULL`).
  - Policy `SELECT`: `tenant_id = app.current_tenant_id()` (cho phép `chat_handler`, `get_status`, `im_bridge` nạp cấu hình Lab trong `TenantTx`; quyền xem cấu hình HTTP vẫn khóa chặt `LAB_ADMIN` ở Rust).
  - Policy `INSERT`/`UPDATE`: `tenant_id = app.current_tenant_id() AND NOT app.is_viewer()`.
- Kiểm thử DB:
  - Thêm `supabase/tests/24_m36_tenant_ai_settings_guards.test.sql` (≥ 14 assertions: table count 96, FORCE RLS, REVOKE DELETE, cross-tenant isolation, VIEWER write block, CHECK constraints, composite FK).
  - Cập nhật mốc `96` bảng trong `01_rls_coverage.test.sql` (thêm `tenant_ai_settings` đúng thứ tự alphabet), `06`, `18..23`, và `deploy/scripts/restore_drill.sh` (`EXPECTED_PUBLIC_TABLES:-96`).

---

## 3. Kiến trúc Backend Rust (`crates/vietqora-api`)

- **Mã hóa AES-256-GCM (`ring` có sẵn — 0 dependency mới):**
  - Bổ sung 2 hàm tái sử dụng trên `TotpCrypto` (`crates/vietqora-api/src/auth/totp.rs`): `encrypt_scoped_secret(aad: &[u8], plaintext: &str)` và `decrypt_scoped_secret(aad: &[u8], token: &str)` dùng AAD riêng `b"vietqora:tenant_ai_key:v1"` (cô lập miền mật mã với TOTP).
  - Tạo hàm `mask_api_key(raw: &str) -> String` trả tối đa 4 ký tự đầu + `…` + 4 ký tự cuối (hoặc `••••` nếu ngắn). Tuyệt đối không log hoặc trả plaintext key.
- **Giải quyết nhà cung cấp theo Tenant (`routes/assistant/tenant_provider.rs`):**
  - `resolve_tenant_ai(state, tx) -> Result<ResolvedTenantAi, ApiError>` trả `{ provider: Option<Arc<dyn LlmProvider>>, daily_quota: i32, mode: String }`.
  - Nối vào cả 3 điểm gọi: `GET /api/v1/assistant/status`, `POST /api/v1/assistant/chat`, và `POST /api/v1/assistant/im/query`.
  - Khi `mode == 'DISABLED'` → trả `enabled: false` ngay cả khi server có `.env` `AI_*`.
- **4 Endpoints quản trị cấu hình (`routes/assistant/settings.rs` & `settings_oauth.rs`):**
  - Gate RBAC chặt: chỉ `RoleCode::LabAdmin` hoặc `RoleCode::SuperAdmin` (đã chọn Lab qua Super Lab Switcher). `TRUONG_KHOA`, `QA`, `LAB_STAFF`, `VIEWER` đều trả `403 FORBIDDEN`.
  - `GET /api/v1/assistant/settings` → trả trạng thái & metadata đã che key (`has_api_key`, `api_key_hint`, `system_ai_available`, danh sách preset).
  - `PUT /api/v1/assistant/settings` → xác thực preset, `validate_base_url` (SSRF guard từ `config_ai.rs` — cấm IP nội bộ/loopback/metadata trên production, bắt buộc HTTPS), `validate_model`, `daily_quota`, mã hóa key nếu có, giữ nguyên key cũ nếu không gửi key mới, hỗ trợ `clear_api_key: true`, ghi `audit_logs` (`UPDATE_LAB_AI_SETTINGS`, `is_high_risk: true`, KHÔNG ghi key vào `after_json`).
  - `POST /api/v1/assistant/settings/test` → gửi 1 yêu cầu thử nghiệm nhỏ tới nhà cung cấp (từ draft hoặc key đã lưu), cập nhật `last_tested_at` / `last_test_ok`, trả `{ ok, latency_ms, detail }` (đã lọc không rò secret).
  - `POST /api/v1/assistant/settings/openrouter/exchange` → nhận `{ code, code_verifier, model?, daily_quota? }`, gọi `POST https://openrouter.ai/api/v1/auth/keys` (`redirect::Policy::none()`, timeout 10s, bounded body ≤ 64 KiB), mã hóa key nhận được vào `tenant_ai_settings` (`mode = 'OPENROUTER_OAUTH'`), ghi `audit_logs` (`CONNECT_LAB_AI_OAUTH`, `is_high_risk: true`), trả `LabAiSettingsDto`.

---

## 4. Kiến trúc Frontend (`web/src/features/system-admin/` & `web/src/features/assistant/`)

- **Tab `Trợ lý AI` trong `/system-admin` (`AiSettingsTab.tsx`, `aiSettingsApi.ts`, `aiSettingsUtils.ts`):**
  - Đọc `?tab=ai` (qua `useSearchParams`) để mở thẳng tab khi bấm nút bánh răng từ khung chat.
  - Chọn 1 trong 4 chế độ rõ ràng: `Mặc định hệ thống` / `Tắt Trợ lý AI` / `Dùng API Key riêng` / `Đăng nhập tài khoản OpenRouter (1-chạm)`.
  - Với `Dùng API Key riêng`: chọn Preset (Gemini, OpenAI, OpenRouter, DeepSeek, Groq, Tự cấu hình Ollama/vLLM), link mở nhanh lấy API key, ô mật khẩu nhập key (hiện `Đã lưu: sk-…xxxx` + nút "Xóa key đã lưu"), chọn/nhập Model, giới hạn lượt/ngày, nút **"Kiểm tra kết nối"** & **"Lưu cấu hình"**.
  - Với `Đăng nhập tài khoản OpenRouter`: sinh PKCE `code_verifier` + SHA-256 `code_challenge` bằng Web Crypto API (`crypto.subtle`), lưu tạm `code_verifier` vào `sessionStorage` (tuyệt đối KHÔNG dùng `localStorage`), chuyển hướng tới `https://openrouter.ai/auth?...`; khi quay về `/system-admin?tab=ai&code=...` tự động gọi `/openrouter/exchange`, xóa ngay `sessionStorage` và xóa `?code=` khỏi URL bằng `history.replaceState`.
- **Nút cài đặt nhanh trong `AssistantDrawer.tsx`:**
  - Nếu `canAccessSystemAdmin(me)` là `true`, hiển thị 1 nút biểu tượng bánh răng nhỏ *"Cấu hình AI"* trên thanh thao tác của `AssistantDrawer` → đóng drawer và điều hướng `/system-admin?tab=ai`. Giữ `AssistantDrawer.tsx` `< 300` dòng.

---

## 5. Ràng buộc chất lượng & Kiểm chứng (AGY nghiệm thu)

- Mọi tệp Rust/TS mới hoặc sửa đều `< 300` dòng (ngoại trừ `SystemAdminPage.tsx` vốn đã có sẵn từ Phase 1 — chỉ thêm tối thiểu số dòng nối tab).
- Rust: `#![forbid(unsafe_code)]`, `0` `.unwrap()`/`.expect()`/`panic!()` trên đường runtime, `0` dependency mới.
- Frontend: `0` `any`, `0` `@ts-ignore`/`@ts-expect-error`, `0` `dangerouslySetInnerHTML`, `0` `localStorage`, `0` cross-feature import trái phép.
- Kiểm chứng bắt buộc sau khi Claude Code xong: `supabase db reset && test db` (`25/25` pgTAP), `cargo fmt/clippy -D warnings`, `mod_ai_lab_settings` integration test Postgres thật, `typecheck`/`unit tests`/`build`, và Playwright E2E (`LABA-ADM` cấu hình & kiểm tra kết nối, `LABA-KTV`/`LABA-VWR` bị chặn `403` & không thấy nút cấu hình).
