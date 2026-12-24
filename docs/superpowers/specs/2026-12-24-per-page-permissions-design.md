# Thiết kế Phân quyền Chi tiết Từng Trang con (Phương án A — 3 mức)

- **Ngày:** 2026-12-24
- **Phạm vi:** Quản trị Lab (`LAB_ADMIN` / `SUPER_ADMIN` qua Super Lab Switcher) cấu hình quyền truy cập chi tiết theo 3 mức cho từng trang con (20 trang thuộc 6 nhóm) đối với mọi thành viên trong Lab.
- **Lựa chọn đã chốt:** Phương án A — Ma trận 3 mức (`NONE` Không truy cập · `VIEW` Chỉ xem · `EDIT` Xem & Sửa), giữ nút `Mặc định vai trò` (không ghi đè) để tương thích ngược 100%.

## 1. Lưu trữ dữ liệu (0 migration mới)
- Mở rộng `ScopedPermissions` trong `public.users.scoped_permissions JSONB` (không đổi schema DB, giữ nguyên 96 bảng `FORCE RLS`):
  ```json
  {
    "page_permissions": {
      "dashboard": "VIEW",
      "iqc": "EDIT",
      "hiv-dossier": "VIEW",
      "equipment-inventory": "NONE"
    }
  }
  ```
- **20 mã trang chuẩn (`ALLOWED_PAGE_KEYS`):** `dashboard`, `catalogs`, `iqc`, `eqa`, `validation`, `capa`, `iso-2429`, `hiv-dossier`, `documents`, `equipment-inventory`, `lis-bridge`, `calendar`, `reports`, `audit-logs`, `slides`, `test-library`, `3d-simulation`, `regulations`, `news`, `articles`.
- **Quy tắc tương thích ngược & bất biến bảo mật:**
  1. Trang nào không có trong `page_permissions` sẽ dùng đúng quyền mặc định theo vai trò hiện tại.
  2. `LAB_ADMIN` và `SUPER_ADMIN` luôn giữ toàn quyền (không tự khóa mình khỏi `/system-admin`).
  3. Vai trò `VIEWER` có thể được giới hạn `NONE` (ẩn trang — ví dụ Đoàn thẩm định HIV chỉ thấy `/hiv-dossier` và `/documents`) hoặc `VIEW`, nhưng **bị chặn tuyệt đối mức `EDIT`** ở cả UI và Backend (`422` khi lưu, `403` khi gọi API).

## 2. Cưỡng chế 2 lớp (Backend + Frontend)
- **Backend (`crates/vietqora-domain` + `crates/vietqora-api`):**
  - `ScopedPermissions::page_permissions: BTreeMap<String, PageAccessLevel>` (`None | View | Edit`).
  - `mod017_admin.rs`: whitelist kiểm 20 mã trang hợp lệ; chặn `VIEWER` nhận `EDIT`.
  - `auth/middleware.rs`: ánh xạ prefix `/api/v1/*` → mã trang chuẩn; nếu `NONE` chặn `403` mọi HTTP method; nếu `VIEW` chặn `403` mọi `POST/PUT/PATCH/DELETE` (giữ ngoại lệ `POST /documents/{id}/ack` và `POST /knowledge/items/{id}/practice`).
  - `routes/knowledge/{portal,studio}.rs` & `routes/mod018_audit.rs`: áp dụng thêm `page_permissions` cho 6 phân hệ Tri thức (`MOD-005..010`) và `audit-logs`.
- **Frontend (`web/src/`):**
  - `web/src/lib/page-permissions.ts`: danh mục 20 trang theo 6 nhóm + helper `canViewPage`, `canEditPage`, `getEffectivePageAccess`.
  - `web/src/lib/navigation.ts`: lọc Sidebar & `QuickSearchDialog` theo `canViewPage`, ẩn nhóm trống.
  - `web/src/components/auth/PagePermissionGuard.tsx`: bọc mọi route trong `App.tsx`; trả `AccessDeniedCard` nếu `NONE`; hiển thị dải thông báo `Chế độ Chỉ xem` nếu bị khóa ở `VIEW`.
  - `web/src/features/system-admin/PagePermissionsMatrix.tsx`: ma trận 6 nhóm × 20 trang chọn nhanh `Mặc định / Ẩn / Xem / Sửa` (có preset toàn bộ & theo từng nhóm) trong ngăn trượt Tab 1 `/system-admin`.
