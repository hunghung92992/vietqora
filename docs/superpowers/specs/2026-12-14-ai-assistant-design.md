# Thiết kế Kiến trúc — Trợ lý Chatbot AI VIETQORA (`MOD-AI`)

- **Ngày lập:** `2026-12-14`
- **Trạng thái:** `PROPOSED — CHỜ CHỦ DỰ ÁN PHÊ DUYỆT`
- **Phương án đã chọn:** **Phương án A** — Rust Native AI Gateway + Typed Read-Only Tools + Hybrid RAG + Cloud LLM Provider Adapter (hỗ trợ chuyển sang LLM nội bộ qua `.env`).
- **Lộ trình triển khai đã chọn:**
  - **Pha AI-1:** Triển khai ngay sau khi hoàn tất **Gói 3.1B (`/eqa`)** — Hướng dẫn dùng VIETQORA + Kiến thức chuyên môn QLCL + Tra cứu dữ liệu sống theo từng Lab + Tìm kiếm SOP/Tri thức dạng văn bản.
  - **Pha AI-2:** Triển khai cùng phân hệ **`/documents` (Giai đoạn 5)** — Trích xuất & đánh chỉ mục sâu nội dung tệp PDF/DOCX SOP trên S3 bằng `pgvector`.

---

## 1. Mục tiêu, Phi mục tiêu & Tiêu chí chống thất bại

### Mục tiêu (Goals)
1. Giúp mọi nhân viên Khoa Xét nghiệm (`LAB_ADMIN`, `TRUONG_KHOA`, `QA`, `LAB_STAFF`, `VIEWER`) hỏi đáp ngay trong quá trình làm việc trên 3 nhóm nhu cầu:
   - **Hướng dẫn sử dụng VIETQORA:** Cách thao tác từng phân hệ theo đúng màn hình đang mở và đúng vai trò (không hướng dẫn các nút mà vai trò đó không có quyền).
   - **Giải thích chuyên môn QLCL:** Quy tắc Westgard (12 luật + `7T` + Across-Level), Six Sigma, EQA ISO 13528 (`Z-score`, `SDI`, `%Bias`, $E_n$), FEFO, CAPA `5-Why`/`5M`, XNGTSD 22 chuẩn CLSI/ISO, QĐ 2429-BYT.
   - **Tra cứu dữ liệu sống & SOP nội bộ của đúng Lab:** Máy đang `Hard-Lock`, vi phạm Westgard hôm nay, lô sắp/đã hết HSD, tồn tối thiểu, máy hỏng/sắp đến hạn hiệu chuẩn, đợt EQA sắp hạn, phiếu SKPH đang mở, và tra cứu SOP nội bộ đang có hiệu lực.
2. Giữ trọn 100% kiến trúc **Rust Native** (`vietqora-api`) và các rào chắn bảo mật lõi của VIETQORA: **Zero-PII**, **RLS đa Lab**, **RBAC 2 lớp + Scoped Permissions**, **Auto-Lock 30 phút**, và **Clinical Compact**.

### Phi mục tiêu (Non-Goals)
- **Không cho AI ghi/sửa/xóa dữ liệu nghiệp vụ** (không tự nhập IQC, không tự mở `Hard-Lock`, không tự tạo CAPA hay duyệt hồ sơ).
- **Không cho AI tự sinh SQL (`text-to-SQL`).**
- **Không chẩn đoán bệnh, không đọc/xử lý kết quả bệnh nhân.**
- **Không thêm service Python/Node hay nền tảng chatbot ngoài.**

### Chống thất bại (Anti-Goals)
- Lộ dữ liệu giữa Lab A và Lab B (IDOR).
- Lộ cột đơn giá/thành tiền cho `VIEWER` hoặc tài khoản thiếu cờ `VIEW_INVENTORY_FINANCIAL`.
- Lộ SOP bản `DRAFT` hoặc `OBSOLETE` cho người xem Cấp 2 / `VIEWER`.
- Gửi thông tin bệnh nhân (PII) ra Cloud LLM API.
- Bịa số liệu QC/tồn kho hoặc mã SOP không tồn tại.
- Chi phí API không kiểm soát do spam hoặc vòng lặp gọi tool vô hạn.

---

## 2. Phương án Kiến trúc Đã Cân Nhắc

| Phương án | Tóm tắt | Đánh đổi | Quyết định |
| :--- | :--- | :--- | :---: |
| **A. Rust Native AI Gateway + Typed Read-Only Tools + Hybrid RAG + Provider Adapter** | Tích hợp trực tiếp vào `vietqora-api` (Axum + SSE + `reqwest`). AI gọi danh sách cố định Rust Tools chạy trong `TenantTx`. Mặc định dùng Cloud LLM API (Gemini / OpenAI-compatible), đổi được sang Ollama/vLLM nội bộ qua `.env`. | Tốn phí API nhẹ theo token (khống chế bằng quota/Lab); text sạch PII đi qua Cloud trừ khi bật endpoint nội bộ. | **ĐÃ CHỌN** |
| **B. 100% Self-Hosted LLM (Ollama/vLLM nội bộ)** | Bắt buộc chạy model mở trên GPU riêng của từng bệnh viện. | Đòi hỏi GPU ≥ 16–24GB VRAM, khó thương mại hóa SaaS đa Lab, chất lượng tiếng Việt y khoa kém hơn Cloud LLM. | Loại (nhưng vẫn tương thích qua adapter của A) |
| **C. Nhúng công cụ ngoài (Dify / n8n / Python sidecar)** | Dựng service ngoài và nhúng widget/webhook. | Phá vỡ ngăn xếp Rust Native (`CLAUDE.md`), rủi ro rò rỉ RLS/RBAC/PII/Auto-Lock. | Loại |

---

## 3. Kiến Trúc Tổng Thể & Luồng Xử Lý

```mermaid
flowchart LR
    UI["AppShell (React 19)<br/>Nút Trợ lý AI + Right Drawer 480px<br/>Tự ẩn khi AutoLock"]
    AUTH["auth_middleware<br/>JWKS + TenantContext<br/>+ Check AutoLock & LAB-04"]
    PII["Zero-PII Input Guard<br/>Chặn CCCD, SĐT, P|/PID|"]
    QUOTA["Tenant Daily Quota<br/>Atomic INSERT..ON CONFLICT"]
    ORCH["Assistant Orchestrator<br/>(Max 3 tool rounds · Timeout 30s)"]
    TOOLS["8 Typed Read-Only Tools<br/>TenantTx::begin_repeatable_read<br/>RLS + 7 Permission Flags"]
    RAG["Hybrid Knowledge & SOP<br/>Pha 1: App Guide + PG trgm/unaccent<br/>Pha 2: S3 PDF/DOCX + pgvector"]
    LLM["LlmProvider Trait<br/>Gemini / OpenAI-compatible<br/>(hoặc Ollama/vLLM nội bộ)"]

    UI -->|"POST /api/v1/assistant/chat (SSE)"| AUTH
    AUTH --> PII
    PII --> QUOTA
    QUOTA --> ORCH
    ORCH <--> LLM
    ORCH --> TOOLS
    ORCH --> RAG
    ORCH -->|"SSE delta + citations + disclaimer"| UI
```

---

## 4. Ràng Buộc Bảo Mật & Dữ Liệu Bắt Buộc

### 4.1. Zero-PII 2 Chiều
1. **Đầu vào (Trước khi lưu DB và trước khi gọi LLM):** Mọi nội dung câu hỏi đi qua `pii_guard.rs` tái sử dụng quy tắc Zero-PII hiện có + regex bổ sung chặn: phân đoạn `P|` / `PID|`, chuỗi 12 số CCCD, số điện thoại Việt Nam (`0[35789]\d{8}`), nhãn định danh bệnh nhân (`BN:`, `Bệnh nhân:`, `Họ tên BN`, `Ngày sinh BN`). Vi phạm trả `422 PII_REJECTED` kèm hướng dẫn không dán thông tin bệnh nhân.
2. **Đầu ra của Tool:** Chỉ chọn các cột nghiệp vụ/mã thiết bị/mã lô/mã xét nghiệm; không bao giờ truy vấn trường định danh nhạy cảm; cắt cứng tối đa `20` bản ghi/lần gọi tool để tránh tràn context.

### 4.2. RBAC 2 Lớp, RLS & Cấp Độ Truy Cập
- **Quyền sử dụng Chatbot:** Mọi thành viên đang hoạt động của Lab `ACTIVE` (`LAB_ADMIN`, `TRUONG_KHOA`, `QA`, `LAB_STAFF`, `VIEWER`, và `SUPER_ADMIN` khi đang ở trong một phiên `Super Lab Switcher` hợp lệ) đều có quyền hỏi đáp và chỉ thấy lịch sử hội thoại của **chính mình** (`tenant_id = app.current_tenant_id() AND user_id = app.current_user_id()`).
- **Lọc theo cờ nhạy cảm trong mọi Tool:**
  - Thiếu `VIEW_INVENTORY_FINANCIAL` → loại hoàn toàn `unit_price`, `cost_amount`, tổng giá trị tồn kho khỏi JSON trả cho LLM.
  - `VIEWER` hoặc thiếu `scoped_permissions.documents_editor` (người xem Cấp 2) → công cụ tìm SOP **bắt buộc** lọc `status = 'ACTIVE'`; không bao giờ trả `DRAFT`, `PENDING`, `OBSOLETE`.
  - Mọi truy vấn EQA **bắt buộc** JOIN `eqa_rounds` với điều kiện `r.phase <> 'VOID'`.
  - Hệ thống truyền vai trò hiện tại vào system prompt để AI chỉ gợi ý thao tác phù hợp (ví dụ: không bảo `VIEWER` bấm nút duyệt/nhập liệu).

### 4.3. Cô Lập Lỗi & Khởi Động An Toàn (`Config`)
- Thêm nhánh cấu hình tùy chọn `pub ai: Option<AiConfig>` vào `crates/vietqora-api/src/config.rs` (đọc tên biến từ `.env.example`, che `<redacted>` cho `AI_API_KEY` trong `Debug`):
  - `AI_PROVIDER` (`gemini` | `openai_compatible`, mặc định `gemini`)
  - `AI_BASE_URL` (tùy chọn — dùng khi trỏ sang proxy nội bộ hoặc Ollama/vLLM)
  - `AI_API_KEY` *(ẩn khỏi log)*
  - `AI_MODEL` (ví dụ `gemini-2.5-flash`)
  - `AI_DAILY_QUOTA_PER_TENANT` (mặc định `100`)
- Nếu không cấu hình `AI_*`, `vietqora-api` **vẫn khởi động bình thường**; `GET /api/v1/assistant/status` trả `{ enabled: false }` và UI tự ẩn nút Trợ lý AI.

---

## 5. Thiết Kế Cơ Sở Dữ Liệu (Migration Tăng Tiến Mới `Mxx`, Không Chạm `M00–M22`)

*(Chọn số migration kế tiếp khả dụng tại thời điểm thi công Pha AI-1; tuyệt đối không sửa `M00–M22`.)*

### 5.1. Pha AI-1 — 3 Bảng Hội Thoại & Hạn Mức (100% `ENABLE + FORCE RLS`)
1. `public.ai_conversations`: `id UUID PK`, `tenant_id UUID NOT NULL REFERENCES tenants(id)`, `user_id UUID NOT NULL`, `title VARCHAR(160)`, `last_route VARCHAR(128)`, `created_at TIMESTAMPTZ`, `updated_at TIMESTAMPTZ`.
   - RLS: `SELECT`/`INSERT`/`UPDATE`/`DELETE` chỉ cho chính chủ (`tenant_id = app.current_tenant_id() AND user_id = app.current_user_id() AND app.tenant_is_active()` — **cho phép `VIEWER` thao tác hội thoại của chính mình**, tương tự ngoại lệ `document_acknowledgements`).
2. `public.ai_messages`: `id UUID PK`, `tenant_id UUID NOT NULL`, `conversation_id UUID NOT NULL` (FK kép `(tenant_id, conversation_id)`), `user_id UUID NOT NULL`, `role VARCHAR(16) CHECK (role IN ('USER','ASSISTANT'))`, `content TEXT NOT NULL` (kèm `CHECK` Zero-PII cơ bản chống `P|`/`PID|`), `citations_json JSONB NOT NULL DEFAULT '[]'`, `tools_used TEXT[] NOT NULL DEFAULT '{}'`, `token_in INT`, `token_out INT`, `created_at TIMESTAMPTZ`.
   - RLS: cùng nguyên tắc chính chủ theo `(tenant_id, user_id)`.
3. `public.ai_usage_daily`: `tenant_id UUID NOT NULL`, `usage_date DATE NOT NULL`, `request_count INT NOT NULL DEFAULT 0`, `tokens_total BIGINT NOT NULL DEFAULT 0`, `PRIMARY KEY (tenant_id, usage_date)`.
   - `REVOKE DELETE` từ `vietqora_api`, `anon`, `authenticated`; cập nhật nguyên tử bằng `INSERT ... ON CONFLICT (tenant_id, usage_date) DO UPDATE ... WHERE request_count < $limit RETURNING request_count` để chặn race condition vượt hạn mức.
- **Kèm pgTAP test riêng:** kiểm chứng `ENABLE + FORCE RLS`, chặn chéo Lab, chặn User A đọc hội thoại User B cùng Lab, cho phép `VIEWER` hỏi nhưng chặn ghi bảng nghiệp vụ, chặn `PID|`, và khóa quyền `anon`/`authenticated`.

### 5.2. Pha AI-2 (Khi triển khai `/documents`) — Chỉ Mục RAG Tài Liệu SOP
- Bật extension `vector` (`pgvector`) trong migration của Pha AI-2.
- Tạo bảng `public.ai_document_chunks`: `id UUID PK`, `tenant_id UUID NOT NULL`, `sop_document_id UUID NOT NULL` (FK kép `(tenant_id, sop_document_id) REFERENCES sop_documents(tenant_id, id) ON DELETE CASCADE`), `doc_status_cache VARCHAR(20)`, `section_label TEXT`, `page_no INT`, `chunk_index INT`, `content TEXT NOT NULL`, `embedding vector(768)`, `updated_at TIMESTAMPTZ` + HNSW index + `ENABLE + FORCE RLS`.
- Khi `sop_documents` đổi phiên bản (`OBSOLETE Lock`), trigger/service đồng bộ xóa hoặc gắn cờ loại trừ ngay các chunk bản cũ khỏi truy vấn Cấp 2.

---

## 6. Thiết Kế Backend (`crates/vietqora-api/src/routes/assistant/`)

Tách mô-đun gọn `< 300` dòng/file, không `.unwrap()`/`.expect()` runtime:
- `mod.rs`: Đăng ký router trong `api_v1.rs`:
  - `GET /api/v1/assistant/status` — `{ enabled, daily_used, daily_limit, phase }`
  - `GET /api/v1/assistant/conversations` — Danh sách hội thoại gần nhất của user hiện tại
  - `GET /api/v1/assistant/conversations/{id}/messages` — Chi tiết tin nhắn
  - `DELETE /api/v1/assistant/conversations/{id}` — Xóa hội thoại của chính user
  - `POST /api/v1/assistant/chat` — Trả về `text/event-stream` (`SSE`): sự kiện `meta` (conversation_id), `tool` (đang tra cứu gì), `delta` (từng đoạn chữ), `citations` (danh sách nguồn trích dẫn), `done` / `error`.
- `dto.rs`, `pii_guard.rs`, `quota.rs`, `provider.rs` (trait `LlmProvider` hỗ trợ Gemini API & OpenAI-compatible `/chat/completions`, có mock provider cho integration test không cần mạng ngoài).
- `tools.rs` & `tools_ops.rs` — **8 Typed Read-Only Tools cho Pha AI-1:**
  1. `search_app_guide(query, current_route)` — Tra cứu tài liệu HDSD VIETQORA & sổ tay chuyên môn QLCL nhúng sẵn (tĩnh, có phiên bản, 0 DB I/O).
  2. `get_hard_locks_and_iqc_alerts(department?)` — Đọc `iqc_schedules` (`hard_lock_active = true`) + `iqc_violations` / `iqc_runs` (`WARNING`/`REJECT` hôm nay).
  3. `get_inventory_alerts(days_ahead?)` — Đọc `inventory_lots` + `inventory_items` (hết hạn, cận hạn, dưới tồn tối thiểu, `PENDING_ACCEPTANCE`; **bỏ qua đơn giá nếu thiếu `VIEW_INVENTORY_FINANCIAL`**).
  4. `get_equipment_status(status?)` — Đọc `equipment` (máy `BROKEN`, `MAINTENANCE`, quá hạn/sắp hạn `next_calibration_date`).
  5. `get_eqa_overview(days_ahead?)` — Đọc `eqa_rounds` + `eqa_results` (`r.phase <> 'VOID'`, sắp hết hạn nộp, chỉ tiêu `WARNING`/`FAIL`).
  6. `get_open_capas(risk_level?)` — Đọc `capa_tickets` + `capa_actions` (đang mở, hành động quá hạn).
  7. `search_sop_and_knowledge(query)` — Tìm trên `sop_documents` (Cấp 2 bắt buộc `status = 'ACTIVE'`) và `knowledge_items` (`PUBLISHED`, Global + Nội bộ Lab) bằng `unaccent` + `pg_trgm`. *(Pha AI-2 nâng cấp thành Hybrid RRF kết hợp `ai_document_chunks`.)*
  8. `get_lab_shift_summary()` — Tổng hợp nhanh 5 chỉ số ca trực (Hard-Lock, lỗi IQC hôm nay, lô cận/hết HSD, máy hỏng, CAPA/EQA cần xử lý).

---

## 7. Thiết Kế Frontend (`web/src/features/assistant/`)

Tuân thủ tuyệt đối `Clinical Compact` (§2.4) & tối giản theo vai trò (§2.5):

```text
+---------------------------------------------------------------+-----------------------+
|  MÀN HÌNH LÀM VIỆC HIỆN TẠI (VD: /iqc, /eqa, /equipment...)  | TRỢ LÝ AI VIETQORA [X]|
|                                                               |-----------------------|
|                                                               | [Hôm nay cần chú ý?]  |
|                                                               | [Giải thích lỗi 1-3s] |
|                                                               | [Cách mở khóa máy]    |
|                                                               |-----------------------|
|                                                               | User: Máy AU480 bị    |
|                                                               | khóa cứng vì sao?     |
|                                                               |                       |
|                                                               | AI: Theo dữ liệu lúc  |
|                                                               | 23:25, AU480 đang...  |
|                                                               | Nguồn: [IQC Hard-Lock]|
|                                                               |-----------------------|
|                                                    [Trợ lý AI]| Nhập câu hỏi... [Gửi] |
|                                                               | *Tham khảo, không PII*|
+---------------------------------------------------------------+-----------------------+
```

- **Tích hợp vào `AppShell.tsx`:** Nút nổi gọn ở góc dưới phải (nền `#0F4C81`, nhãn ngắn `Trợ lý AI`, không dùng gradient lòe loẹt). Khi `isLocked === true` (`AutoLockOverlay`) hoặc `status.enabled === false` → tự đóng & ẩn hoàn toàn.
- **Right Drawer `480px`** (trên Mobile `≤ 767px` mở toàn màn hình `100vw`, `0` tràn ngang):
  - Tự đính kèm `current_route` để hiển thị 3 chip câu hỏi gợi ý sát màn hình đang đứng và đúng vai trò.
  - Render Markdown an toàn (danh sách, bảng số `tabular-nums`, đậm/nghiêng, trích dẫn) bằng component thuần React — không dùng `dangerouslySetInnerHTML`.
  - Hiển thị khung **Nguồn trích dẫn** (tên công cụ/thời điểm tra cứu DB hoặc `doc_code` + `version` của SOP) và dòng lưu ý gọn dưới ô nhập: *"Chỉ mang tính tham khảo — không nhập tên/CCCD/thông tin bệnh nhân"*.
  - Hỗ trợ chuyển/tạo mới/xóa lịch sử hội thoại và nút `[Sao chép]`.

---

## 8. Quy Định Tự Quyết & Phần Để Lại Cho Bước Lập Kế Hoạch

### Các quyết định kỹ thuật đã tự chốt theo chuẩn VIETQORA (bạn có thể chỉnh nếu muốn)
1. **Cho phép `VIEWER` dùng Chatbot:** `VIEWER` được hỏi đáp và lưu lịch sử hội thoại của riêng mình, nhưng toàn bộ công cụ dữ liệu vẫn khóa chỉ đọc và ẩn mọi thông tin tài chính + SOP bản nháp/hết hiệu lực.
2. **Hội thoại riêng từng người dùng:** Không chia sẻ lịch sử chat giữa các nhân viên trong cùng Lab để tránh lẫn ngữ cảnh quyền khác nhau (`LAB_ADMIN` vs `VIEWER`).
3. **Tắt êm khi chưa có API Key:** Không làm sập môi trường local/CI khi thiếu `AI_API_KEY`; integration test dùng `MockLlmProvider` chạy hoàn toàn offline trên Postgres thật.
4. **Hạn mức mặc định `100` câu hỏi/ngày/Lab:** Có thể cấu hình qua biến môi trường hoặc sau này đưa vào gói thương mại `tenants.settings_json`.

### Phần để lại cho bước lập kế hoạch (`writing-plans`) sau khi bạn duyệt thiết kế này
- Chốt số migration cụ thể (`M23` hoặc `M24` tùy thời điểm sau `MOD-002` hay trước `MOD-002`).
- Định nghĩa JSON Schema chính xác cho từng công cụ trong 8 Typed Tools và nội dung Markdown sổ tay HDSD nhúng sẵn.
- Lập ma trận kiểm thử chi tiết (pgTAP RLS, `mod_ai_assistant.rs` với `MockLlmProvider`, Playwright 3 vai trò Desktop/Mobile).
