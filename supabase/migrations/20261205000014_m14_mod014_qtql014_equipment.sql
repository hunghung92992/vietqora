-- =============================================================================
-- VIETQORA v3.0-RS — M14: Hoàn thiện Quy trình Quản lý Trang Thiết Bị XN.QTQL.014 v2.0
--                        (MOD-014 — 8 Biểu mẫu BM.03..BM.11 & 3 Nhãn thiết bị)
-- =============================================================================
-- Bảo toàn tuyệt đối 43 bảng trong schema `public` (không thêm bảng mới — giữ nguyên
-- bất biến M12 & pgTAP 01_rls_coverage). Toàn bộ dữ liệu mở rộng nằm trên 2 bảng
-- hiện hữu đã bật ENABLE + FORCE RLS (`public.equipment` & `public.equipment_maintenance_logs`).
-- =============================================================================

-- 1) Bổ sung hồ sơ quản lý thiết bị theo XN.QTQL.014 v2.0 (Nhãn 1-3, BM.04, BM.06, BM.07, BM.09, BM.10)
alter table public.equipment
  add column if not exists manufacturer                text,
  add column if not exists country_of_origin           text,
  add column if not exists commissioned_date           date,
  add column if not exists operating_range             text,
  add column if not exists manager_name                text,
  add column if not exists manager_phone               varchar(32),
  add column if not exists calibration_interval_months int,
  add column if not exists requires_calibration        boolean not null default false,
  add column if not exists qtql014_meta                jsonb   not null default '{}'::jsonb;

alter table public.equipment
  drop constraint if exists equipment_cal_interval_months_check,
  add constraint equipment_cal_interval_months_check
    check (
      calibration_interval_months is null
      or (calibration_interval_months >= 0 and calibration_interval_months <= 120)
    );

alter table public.equipment
  drop constraint if exists equipment_qtql014_meta_object_check,
  add constraint equipment_qtql014_meta_object_check
    check (jsonb_typeof(qtql014_meta) = 'object');

-- 2) Mở rộng nhật ký thiết bị cho đủ chu trình XN.QTQL.014 v2.0:
--    * USAGE_LOG       — BM.03: Phiếu theo dõi sử dụng máy (Hằng ngày 1..31 / Tuần 1..5 / Tháng)
--    * MAINTENANCE     — BM.04 / BM.07: Bảo trì / bảo dưỡng định kỳ
--    * CALIBRATION     — BM.08: Hiệu chuẩn & Phiếu xem xét kết quả hiệu chuẩn
--    * REPAIR          — BM.04: Đề nghị bảo trì / sửa chữa & Downtime
--    * DECONTAMINATION — BM.11: Phiếu theo dõi khử nhiễm trang thiết bị
--    * DECOMMISSION    — BM.09 / BM.10: Đề nghị ngừng sử dụng / thanh lý thiết bị
alter table public.equipment_maintenance_logs
  add column if not exists details_json jsonb not null default '{}'::jsonb;

alter table public.equipment_maintenance_logs
  drop constraint if exists equipment_maintenance_logs_type_check,
  add constraint equipment_maintenance_logs_type_check
    check (
      log_type in (
        'MAINTENANCE',
        'CALIBRATION',
        'REPAIR',
        'USAGE_LOG',
        'DECONTAMINATION',
        'DECOMMISSION'
      )
    );

alter table public.equipment_maintenance_logs
  drop constraint if exists equipment_maintenance_logs_details_object_check,
  add constraint equipment_maintenance_logs_details_object_check
    check (jsonb_typeof(details_json) = 'object');

create index if not exists idx_eq_maint_logs_tenant_type_created
  on public.equipment_maintenance_logs (tenant_id, log_type, created_at desc);

-- Chặn trùng lặp phiếu theo dõi sử dụng BM.03 theo cặp (thiết bị, tháng YYYY-MM)
create unique index if not exists idx_eq_maint_logs_usage_month
  on public.equipment_maintenance_logs (tenant_id, equipment_id, (details_json->>'month'))
  where log_type = 'USAGE_LOG' and details_json ? 'month';
