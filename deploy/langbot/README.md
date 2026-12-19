# Triển khai Sidecar LangBot (Telegram / Zalo / Discord) cho VIETQORA `MOD-AI`

Thư mục này đóng gói **`langbot-app/langbot`** như một sidecar Docker tách rời hoàn toàn khỏi lõi Rust (`crates/`) và cơ sở dữ liệu PostgreSQL/Supabase của VIETQORA.

## 1. Kiến trúc Cách ly 4 Lớp

1. **Lớp 1 — Cách ly Container & Mạng (`deploy/langbot/docker-compose.langbot.yml`):**
   - Chạy trên mạng bridge riêng `vietqora_langbot_isolated`, giới hạn RAM `512m` / CPU `1.0` / `pids_limit: 256` / `cap_drop: [ALL]` / `no-new-privileges:true`, xoay vòng log (`10m × 3`), chỉ bind giao diện quản trị vào `127.0.0.1:5300`.
   - Ghim phiên bản ảnh mặc định `rockchin/langbot:v4.3.0` (khuyến nghị ghim thêm `@sha256:<digest>` theo kiểm soát thay đổi ISO 15189 trước khi triển khai production).
   - Compose ép chạy UID/GID không phải root qua `LANGBOT_UID_GID` (mặc định `1000:1000`). Trước khi khởi chạy, cấp quyền thư mục dữ liệu: `sudo chown -R 1000:1000 deploy/langbot/data` hoặc thay `1000:1000` bằng UID/GID đã đặt trong `.env.langbot`.
   - Tuyệt đối **không** truyền `DATABASE_URL`, `SUPABASE_*`, `S3_*` và **không** mount volume DB/Storage.
   - Điểm giao tiếp duy nhất là HTTP API Read-Only của `vietqora-api`.
2. **Lớp 2 — Xác thực Scoped Bot Token (`ai_im_bot_tokens`):**
   - Token sinh từ CSPRNG (`vqbot_` + 32 ký tự base64url), chỉ lưu `token_prefix` (12 byte ASCII) và `SHA-256` (`token_hash`, bị ẩn khỏi quyền `SELECT` trực tiếp của `vietqora_api`).
   - Tra cứu qua hàm `SECURITY DEFINER` hạn hẹp, so khớp thời gian hằng số (`subtle::ConstantTimeEq`), xác minh lại trạng thái Lab `ACTIVE` và token `ACTIVE`/chưa hết hạn bên trong `TenantTx` (`NOBYPASSRLS`).
   - Thu hồi tức thì bằng `status = 'REVOKED'` (cấm hard `DELETE` và đóng băng dòng đã thu hồi).
3. **Lớp 3 — Quyền Tối Thiểu Cứng (`RoleCode::Viewer` + `0` Cờ Quyền):**
   - Mọi yêu cầu từ sidecar chạy dưới `RoleCode::Viewer`, `permission_flags = []`, `scoped_permissions = default`.
   - Khóa 100% đơn giá/thành tiền kho (`VIEW_INVENTORY_FINANCIAL = false`), ẩn SOP `DRAFT`/`OBSOLETE` (chỉ đọc `ACTIVE`), loại trừ đợt EQA `VOID`, cô lập nghiêm ngặt theo `tenant_id` của chính token.
4. **Lớp 4 — Zero-PII 2 Chiều & Hạn Mức Ngày Nguyên Tử:**
   - Bộ lọc Zero-PII chặn mọi câu hỏi, nhãn token hoặc đối số JSON (chuỗi, khóa, số) chứa CCCD 12 số, SĐT Việt Nam, nhãn bệnh nhân hoặc khung `P|`/`PID|` **trước khi** chạm DB, trừ quota hay gọi LLM.
   - Hạn mức ngày dùng chung nguyên tử trên `public.ai_usage_daily` cho cả Web Chat, `/im/query` và `/im/mcp`.

## 2. Tạo & Thu hồi Scoped Bot Token (`LAB_ADMIN`)

- Tài khoản **`LAB_ADMIN`** của chính Lab có quyền tạo mới, xem danh sách và thu hồi Scoped Bot Token (tối đa `20` token `ACTIVE`/Lab).
- Tài khoản **`SUPER_ADMIN`** khi đã mở phiên `Super Lab Switcher` vào một Lab có thể xem danh sách và thu hồi khẩn cấp token của Lab đó.

```bash
# 1. Tạo token mới (raw_token chỉ hiển thị ĐÚNG 1 LẦN DUY NHẤT)
curl -X POST http://127.0.0.1:3000/api/v1/assistant/im/tokens \
  -H "Authorization: Bearer <LAB_ADMIN_JWT>" \
  -H "Content-Type: application/json" \
  -d '{"label":"Bot Telegram Khoa Hoa Sinh","channel_hint":"TELEGRAM","expires_in_days":90}'

# 2. Liệt kê metadata token đang có (ưu tiên ACTIVE lên đầu, không bao giờ trả raw_token hay token_hash)
curl http://127.0.0.1:3000/api/v1/assistant/im/tokens \
  -H "Authorization: Bearer <LAB_ADMIN_JWT>"

# 3. Thu hồi ngay lập tức khi cần xoay khóa hoặc nghi ngờ lộ token
curl -X POST http://127.0.0.1:3000/api/v1/assistant/im/tokens/<TOKEN_ID>/revoke \
  -H "Authorization: Bearer <LAB_ADMIN_JWT>"
```

## 3. Khởi chạy & Tắt Sidecar Độc Lập

```bash
# Tạo tệp cấu hình cục bộ (KHÔNG đưa vào Git) và siết quyền tệp
cp deploy/langbot/.env.langbot.example deploy/langbot/.env.langbot
chmod 600 deploy/langbot/.env.langbot
# Mở deploy/langbot/.env.langbot và điền VIETQORA_IM_BOT_TOKEN cùng khóa kênh IM

# Khởi chạy sidecar (không ảnh hưởng vietqora-api hay Supabase)
docker compose -f deploy/langbot/docker-compose.langbot.yml \
  --env-file deploy/langbot/.env.langbot up -d

# Dừng và gỡ container sidecar độc lập
docker compose -f deploy/langbot/docker-compose.langbot.yml \
  --env-file deploy/langbot/.env.langbot down
```

> **Lưu ý mạng Linux & Production:** Trên máy chủ Linux, `host.docker.internal` phân giải về IP gateway cầu nối Docker (không phải `127.0.0.1`). Hãy bảo đảm `vietqora-api` hoặc reverse proxy nội bộ lắng nghe trên interface/mạng Docker tương ứng (và dùng HTTPS/TLS kèm rate-limit theo IP tại reverse proxy trên production thay vì mở rộng `host-gateway`).

## 4. Hai Chế Độ Kết Nối vào `vietqora-api`

### Chế độ A — MCP Streamable-HTTP (`/api/v1/assistant/im/mcp`, khuyến nghị cho LangBot)

1. Mở bảng điều khiển LangBot tại `http://127.0.0.1:5300`.
2. Vào **Plugin Management → MCP Management → Add → Remote Mode**.
3. Dùng cấu hình mẫu trong [`mcp-vietqora.example.json`](./mcp-vietqora.example.json) *(thay thế trực tiếp `${VIETQORA_API_BASE_URL}` và `${VIETQORA_IM_BOT_TOKEN}` bằng giá trị thật khi nhập vào Web UI)*:
   - URL: `http://host.docker.internal:3000/api/v1/assistant/im/mcp`
   - Header: `Authorization: Bearer <VIETQORA_IM_BOT_TOKEN>`
4. Nhấn **Test** → xác nhận handshake trả về `vietqora-assistant-mcp` với đúng **8 công cụ đọc-chỉ** (`search_app_guide`, `search_sop_and_knowledge`, `get_hard_locks_and_iqc_alerts`, `get_inventory_alerts`, `get_equipment_status`, `get_eqa_overview`, `get_open_capas`, `get_lab_shift_summary`).

### Chế độ B — Direct Read-Only Query (`/api/v1/assistant/im/query`)

Phù hợp khi muốn dùng thẳng LLM Provider đã cấu hình sẵn trong `vietqora-api` (không cần cấp thêm khóa LLM riêng cho sidecar):

```bash
curl -X POST http://127.0.0.1:3000/api/v1/assistant/im/query \
  -H "Authorization: Bearer <VIETQORA_IM_BOT_TOKEN>" \
  -H "Content-Type: application/json" \
  -d '{"message":"Tóm tắt tình trạng Hard-Lock và lô cận HSD hôm nay","channel":"TELEGRAM"}'
```

## 5. Cảnh Báo Vận Hành Zero-PII trên Nhóm Chat IM

- **Tuyệt đối không gửi dữ liệu bệnh nhân** (họ tên, ngày sinh, CCCD 12 số, số điện thoại, mã bệnh nhân, ảnh phiếu kết quả hay khung ASTM/HL7 `P|`/`PID|`) lên nhóm chat Telegram / Zalo / Discord.
- Chỉ kết nối bot vào nhóm nội bộ đã kiểm soát thành viên của Khoa Xét nghiệm; đặt thời hạn `expires_in_days` (khuyến nghị `<= 90` ngày) và thu hồi ngay khi có nhân sự thay đổi hoặc thiết bị quản trị bị mất.
- Khi Lab chuyển trạng thái `SUSPENDED`, mọi Scoped Bot Token của Lab đó tự động bị từ chối (`403 LAB_NOT_ACTIVE`) ở ngay tầng xác thực.
