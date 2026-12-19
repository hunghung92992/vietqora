# MOD-AI Phase 2 — RAG SOP với `pgvector` (`M31`)

## 1. Phạm vi

M31 mở rộng M25/M26, không sửa migration cũ: AI chỉ đọc, không text-to-SQL và không ghi nghiệp vụ. Pha 2 đọc nội dung PDF/DOCX SOP đã commit ở S3, trích xuất sạch PII, chia chunk và lập chỉ mục lexical + vector.

## 2. Schema và RLS

### 2.1. Bảng `ai_document_chunks` (M31 migration)
```sql
CREATE TABLE public.ai_document_chunks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE RESTRICT,
    sop_document_id UUID NOT NULL REFERENCES sop_documents(id) ON DELETE RESTRICT,
    doc_status_cache VARCHAR(20) NOT NULL,  -- ACTIVE|OBSOLETE|DRAFT|PENDING (cache tại thời điểm chunk)
    doc_code VARCHAR(64) NOT NULL,
    doc_version VARCHAR(16) NOT NULL,
    section_label TEXT,
    page_no INT,
    chunk_index INT NOT NULL,
    content TEXT NOT NULL,
    embedding vector(768) NOT NULL,
    source_sha256 CHAR(64) NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, sop_document_id, doc_version, chunk_index)
);

CREATE INDEX ai_document_chunks_embedding_idx ON public.ai_document_chunks USING hnsw (embedding vector_cosine_ops);
CREATE INDEX ai_document_chunks_trgm_idx ON public.ai_document_chunks USING gin (content gin_trgm_ops);
CREATE INDEX ai_document_chunks_tenant_doc_idx ON public.ai_document_chunks (tenant_id, sop_document_id);
```

- **RLS:** `ENABLE + FORCE ROW LEVEL SECURITY`; policy `tenant_id = app.current_tenant_id()`.
- **REVOKE DELETE** khỏi `vietqora_api`, `anon`, `authenticated`, `public`.
- **Không cấp `BYPASSRLS`** cho bất kỳ role ứng dụng/worker nào. `vietqora-worker` chạy dưới role `vietqora_api` trong `TenantTx` (`SET LOCAL app.current_tenant_id = ...`); thao tác thay thế/đánh dấu `OBSOLETE` chunk cũ đi qua hàm `SECURITY DEFINER` (`app.sync_ai_document_chunks(...)`, cố định `SET search_path = public, pg_catalog`, `REVOKE ALL FROM PUBLIC`, kiểm bắt buộc `tenant_id = app.current_tenant_id()`) trong transaction có ghi `audit_logs`.

### 2.2. Obsolete Lock đồng bộ
- Trigger trên `sop_documents`: khi `status` thành `OBSOLETE` hoặc `version` mới được `publish`:
  1. `UPDATE ai_document_chunks SET doc_status_cache = 'OBSOLETE' WHERE sop_document_id = NEW.id;`
  2. Hoặc `DELETE FROM ai_document_chunks WHERE sop_document_id = NEW.id AND doc_version = OLD.version;` (tuỳ cấu hình)
- Race condition publish/search: search luôn filter `doc_status_cache = 'ACTIVE'`; nếu chunk mới chưa kịp embed, search fall back lexical only.

### 2.3. Phân quyền truy xuất
- `LAB_ADMIN`/`TRUONG_KHOA`/`QA`/`documents_editor`: full search.
- `LAB_STAFF`/`VIEWER`/`Inspector View`: chỉ `status=ACTIVE`, ẩn tài liệu `DRAFT`/`PENDING`/`OBSOLETE`.

## 3. Pipeline xử lý (Worker `vietqora-worker` module `ai_ingest`)

| Bước | Mô tả | Kiểm soát |
|---|---|---|
| **1. Trigger** | Sau `POST /files/commit` thành công (status `COMMITTED`), event `evidence_files.created` đẩy vào queue `ai_ingest_queue`. | Idempotent key = `evidence_file_id`. |
| **2. Fetch S3** | `vietqora-storage::HeadObject` + `GetObject` stream. Kiểm tra `Content-Type`, magic bytes (`%PDF-` / `PK` cho DOCX), size ≤ 50MB. | Sai MIME/size → `DEAD_LETTER`, ghi audit. |
| **3. Extract text** | `pdf-extract` (Rust) / `docx-rs` → plain text + cấu trúc heading/paragraph + page number. | Corrupted file → `DEAD_LETTER`. |
| **4. PII Guard** | Regex/denylist: `\rP\|`, `^P\|`, `PID\|`, CCCD (`\d{12}`), phone (`\d{10,11}`), email, patient name patterns. **Thay thế bằng `[REDACTED]`**. Giữ lại `doc_code`, `version`, `page_no`, `section_label`. | 100% PII stripped; log count redactions. |
| **5. Chunking** | Chiến lược: heading-based (tách theo `#`, `##`, `###` trong SOP) + fallback paragraph (max 512 tokens, overlap 64 tokens). Metadata mỗi chunk: `doc_code`, `version`, `section_label`, `page_no`, `chunk_index`. | Deterministic: cùng input → cùng chunks. |
| **6. Embedding** | Gọi provider đã cấu hình (`OPENAI_EMBED_URL` / local `bge-m3` / `intfloat/multilingual-e5-large`) qua `vietqora-worker::ai::embedder` adapter. Batch 32 chunks/request. | Retry 3× exponential backoff; timeout 30s. |
| **7. Persist** | Trong transaction: `INSERT INTO ai_document_chunks ... ON CONFLICT (tenant_id, sop_document_id, doc_version, chunk_index) DO UPDATE SET content=EXCLUDED.content, embedding=EXCLUDED.embedding, source_sha256=EXCLUDED.source_sha256, updated_at=now();` | Failed job → rollback, không chunk nửa vời. |

## 4. Hybrid Search và Tools Read-Only

### 4.1. Kiến trúc tìm kiếm
```
User Query
    ↓
Lexical (pg_trgm/unaccent)  ← 30% weight
Vector (cosine similarity)  ← 70% weight
    ↓
RRF (Reciprocal Rank Fusion) k=60
    ↓
Filter: tenant_id + user scope + doc_status_cache='ACTIVE' + fiscal_year/criterion (nếu MOD-004)
    ↓
Top 20 → Return citations
```

### 4.2. Tools Read-Only (đăng ký MCP/Function Calling)

**Tool 1: `search_2429_criteria`**
```json
{
  "name": "search_2429_criteria",
  "description": "Tra cứu điểm, snapshot evidence, SOP ACTIVE và live-link citations cho 1 tiêu chí 2429 trong năm tài chính.",
  "parameters": {
    "type": "object",
    "properties": {
      "criterion_code": { "type": "string", "pattern": "^[0-9]+\\.[0-9]+$" },
      "fiscal_year": { "type": "integer", "minimum": 2020 }
    },
    "required": ["criterion_code", "fiscal_year"]
  }
}
```
- **Trả về:** `{ criterion_code, chapter_no, status, score, applied_max, earned, sub_items_json, sop_citations: [{doc_code, version, section_label, page_no, sha256}], live_links: [...] }`
- **Filter:** `tenant_id` + `iso2429_cabinets.fiscal_year` + `iso2429_evaluations.criterion_code`.

**Tool 2: `search_active_documents`**
```json
{
  "name": "search_active_documents",
  "description": "Tìm kiếm SOP/Biểu mẫu đang ACTIVE theo từ khóa, lọc theo criterion_code nếu cần.",
  "parameters": {
    "type": "object",
    "properties": {
      "query": { "type": "string", "minLength": 2 },
      "criterion_code": { "type": "string", "pattern": "^[0-9]+\\.[0-9]+$" },
      "limit": { "type": "integer", "default": 20, "maximum": 50 }
    },
    "required": ["query"]
  }
}
```
- **Trả về:** `[{ doc_code, title, version, category, effective_date, section_label, page_no, snippet, sha256, score }]`
- **Filter:** `sop_documents.status = 'ACTIVE'` + `tenant_id` + `iso2429_criteria @> ARRAY[criterion_code]`.

### 4.3. Quy tắc Output
- Tối đa 20 bản ghi mỗi tool call.
- **Không bao giờ** trả đơn giá, thành tiền, PII, secret.
- Mọi citation phải có `sha256` tồn tại trong `evidence_files` / `sop_documents`.
- Giữ quota M25 (`ai_usage_daily`), history `ai_conversations`/`ai_messages`, provider adapter, zero-PII 2 chiều, max 3 rounds/30s.

## 5. Kiểm thử bắt buộc

| Loại | Test case | Kỳ vọng |
|---|---|---|
| **pgTAP** | Cross-tenant search | Tenant A không thấy chunk Tenant B |
| **pgTAP** | Viewer ACTIVE-only | `VIEWER` chỉ nhận chunk `doc_status_cache='ACTIVE'` |
| **pgTAP** | Obsolete immediate exclusion | Chunk `OBSOLETE` bị loại khỏi kết quả ngay sau publish |
| **pgTAP** | FK tenant + vector index | Index tồn tại, query plan dùng HNSW |
| **pgTAP** | DELETE denial | `vietqora_api` không DELETE được `ai_document_chunks` |
| **Integration** | Mock embedder offline | Worker retry 3×, sau đó `DEAD_LETTER`, không crash |
| **Integration** | Worker idempotency | Gửi 2× cùng `evidence_file_id` → chỉ 1 lần embed |
| **Integration** | Corrupted PDF/DOCX | Đẩy `DEAD_LETTER`, ghi audit, không tạo chunk rác |
| **Integration** | PII rejection | Input có `P|`, `CCCD`, `phone` → output `[REDACTED]` |
| **Integration** | Version replacement | Publish v2.0 → chunk v1.0 chuyển `OBSOLETE`, v2.0 embed mới |
| **Playwright** | Drawer AI chat | Mở drawer, gửi query, hiển thị citation có link SOP |
| **Playwright** | Citation verification | Click citation → mở SOP đúng version/page |
| **Playwright** | Auto-lock hide | Auto-lock 30p ẩn AI chat, giữ context khi unlock |
| **Playwright** | Role scope | `LAB_STAFF` không thấy SOP `DRAFT`/`PENDING` |
| **Playwright** | Mobile no overflow | 375×812 drawer không tràn ngang, citation tap hoạt động |
