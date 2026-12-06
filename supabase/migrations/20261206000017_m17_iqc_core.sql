-- =============================================================================
-- VIETQORA v3.0-RS — M17: Lõi vận hành Nội kiểm IQC (MOD-003 Gói 1A)
-- =============================================================================
-- Bổ sung đích theo bậc (SEMI_QUANT/QUAL), snapshot TEa tại thời điểm tạo mốc,
-- nhóm lượt đa mức batch_id, chống trùng SKPH theo iqc_batch_id, bất biến điểm
-- đo & vi phạm IQC theo ISO 15189, và bảo vệ khóa kỳ theo múi giờ Việt Nam.
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 1) Mốc kiểm soát CLSI C24: hỗ trợ đích định lượng (Mean/SD + TEa) và theo bậc
-- -----------------------------------------------------------------------------
alter table public.iqc_control_limits
  alter column target_mean drop not null,
  alter column target_sd drop not null,
  add column step_target jsonb,
  add column tea_percent double precision,
  add constraint iqc_limit_target_kind check (
    (
      step_target is null
      and target_mean is not null
      and target_sd is not null
      and coalesce(abs(target_mean) < 'Infinity'::float8, false)
      and coalesce(target_sd > 0 and target_sd < 'Infinity'::float8, false)
    )
    or (
      step_target is not null
      and jsonb_typeof(step_target) = 'object'
      and coalesce(
        case
          when jsonb_typeof(step_target->'levels') = 'array'
            then jsonb_array_length(step_target->'levels') >= 2
          else false
        end,
        false
      )
      and coalesce(jsonb_typeof(step_target->'expected') = 'string', false)
      and coalesce(jsonb_typeof(step_target->'tolerance_steps') = 'number', false)
      and target_mean is null
      and target_sd is null
      and tea_percent is null
    )
  ),
  add constraint iqc_limit_tea_finite check (
    tea_percent is null or coalesce(tea_percent > 0 and tea_percent < 'Infinity'::float8, false)
  );

-- Các mốc định lượng cũ trước M17 không có lịch sử TEa gốc nên giữ NULL.
create or replace function app.iqc_snapshot_limit_tea()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if new.step_target is null then
    select t.tea_percent into new.tea_percent
    from public.iqc_chains c
    join public.test_catalogs t on (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
    where (c.tenant_id, c.id) = (new.tenant_id, new.chain_id);
  end if;
  return new;
end;
$$;

create trigger iqc_snapshot_limit_tea
  before insert on public.iqc_control_limits
  for each row execute function app.iqc_snapshot_limit_tea();

create or replace function app.iqc_control_limits_guard_in_use()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if exists (
    select 1 from public.iqc_runs r
    where (r.tenant_id, r.control_limit_id) = (old.tenant_id, old.id)
  ) then
    if tg_op = 'DELETE'
       or new.tenant_id is distinct from old.tenant_id
       or new.chain_id is distinct from old.chain_id
       or new.target_mean is distinct from old.target_mean
       or new.target_sd is distinct from old.target_sd
       or new.step_target is distinct from old.step_target
       or new.tea_percent is distinct from old.tea_percent
       or new.effective_from is distinct from old.effective_from
       or new.source_type is distinct from old.source_type then
      raise exception 'Moc CLSI C24 da co diem IQC, khong the sua/xoa' using errcode = '42501';
    end if;
    if new.effective_to is not null and exists (
      select 1 from public.iqc_runs r
      where (r.tenant_id, r.control_limit_id) = (old.tenant_id, old.id)
        and (r.measured_at at time zone 'Asia/Ho_Chi_Minh')::date > new.effective_to
    ) then
      raise exception 'Moc CLSI C24 khong the ket thuc truoc diem IQC' using errcode = '42501';
    end if;
  end if;
  if tg_op = 'DELETE' then return old; end if;
  return new;
end;
$$;

-- -----------------------------------------------------------------------------
-- 2) Nhóm lượt chạy đa mức, chỉ mục truy vấn lịch sử & liên kết 1 CAPA / lượt
-- -----------------------------------------------------------------------------
alter table public.iqc_runs add column batch_id uuid;
create unique index iqc_runs_batch_level on public.iqc_runs (tenant_id, batch_id, level_no)
  where batch_id is not null;
create index iqc_runs_test_history
  on public.iqc_runs (tenant_id, equipment_id, test_id, level_no, measured_at desc);
create index idx_iqc_runs_control_limit
  on public.iqc_runs (tenant_id, control_limit_id, measured_at desc);

alter table public.iqc_violations drop constraint iqc_violations_rule_code_check,
  add constraint iqc_violations_rule_code_check check (rule_code in (
    '1-2s', '1-3s', '2-2s', 'R-4s', '4-1s', '10x',
    '8x', '9x', '12x', '3-1s', '6x', '2of3-2s', '7T', 'STEP_TARGET'
  ));

-- 1 phiếu SKPH cho mỗi lượt chạy IQC (khóa trực tiếp trên iqc_batch_id bất biến
-- trong part_a_json, không phụ thuộc cột source_ref_id có thể đổi khi sửa phiếu).
create unique index capa_iqc_batch_unique
  on public.capa_tickets (tenant_id, (part_a_json->>'iqc_batch_id'))
  where source_type = 'IQC' and nullif(part_a_json->>'iqc_batch_id', '') is not null;

-- -----------------------------------------------------------------------------
-- 3) Khóa tuần tự thao tác IQC & kiểm tra kỳ khóa theo giờ Việt Nam (UTC+7)
-- -----------------------------------------------------------------------------
create or replace function app.lock_iqc_operations(target_tenant uuid)
returns void
language plpgsql
set search_path = pg_catalog, public, app
as $$
begin
  if current_user = 'vietqora_api' and target_tenant is distinct from app.current_tenant_id() then
    raise exception 'Khong duoc khoa thao tac IQC cua tenant khac' using errcode = '42501';
  end if;
  perform pg_advisory_xact_lock(hashtextextended('iqc:' || target_tenant::text, 0));
end;
$$;

-- Helper nội bộ SECURITY DEFINER chỉ dùng trong các trigger M17 (không cấp cho vietqora_api).
-- Phải giữ VOLATILE để câu lệnh sau khi chờ advisory lock luôn thấy bản ghi khóa vừa commit.
create or replace function app._iqc_period_is_locked_internal(
  target_tenant uuid, target_chain uuid, run_at timestamptz
)
returns boolean
language sql
volatile
security definer
set search_path = pg_catalog, public, app
as $$
  select exists (
    select 1 from public.iqc_month_locks m
    join public.iqc_chains c on c.tenant_id = m.tenant_id
    join public.test_catalogs t on (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
    join public.qc_lots l on (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
    where (c.tenant_id, c.id) = (target_tenant, target_chain)
      and m.department in (t.department, l.department)
      and m.period_ym = to_char(run_at at time zone 'Asia/Ho_Chi_Minh', 'YYYY-MM')::char(7)
      and m.status = 'LOCKED'
  ) or exists (
    select 1 from public.iqc_sigma_snapshots s
    where (s.tenant_id, s.chain_id) = (target_tenant, target_chain)
      and s.period_ym = to_char(run_at at time zone 'Asia/Ho_Chi_Minh', 'YYYY-MM')::char(7)
      and s.approval_status = 'LOCKED'
  );
$$;

-- Hàm kiểm tra kỳ khóa dành cho API (SECURITY INVOKER, chạy dưới RLS + kiểm tenant).
create or replace function app.iqc_period_is_locked(
  target_tenant uuid, target_chain uuid, run_at timestamptz
)
returns boolean
language plpgsql
volatile
set search_path = pg_catalog, public, app
as $$
begin
  if current_user = 'vietqora_api' and target_tenant is distinct from app.current_tenant_id() then
    raise exception 'Khong duoc kiem tra ky khoa IQC cua tenant khac' using errcode = '42501';
  end if;
  return exists (
    select 1 from public.iqc_month_locks m
    join public.iqc_chains c on c.tenant_id = m.tenant_id
    join public.test_catalogs t on (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
    join public.qc_lots l on (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
    where (c.tenant_id, c.id) = (target_tenant, target_chain)
      and m.department in (t.department, l.department)
      and m.period_ym = to_char(run_at at time zone 'Asia/Ho_Chi_Minh', 'YYYY-MM')::char(7)
      and m.status = 'LOCKED'
  ) or exists (
    select 1 from public.iqc_sigma_snapshots s
    where (s.tenant_id, s.chain_id) = (target_tenant, target_chain)
      and s.period_ym = to_char(run_at at time zone 'Asia/Ho_Chi_Minh', 'YYYY-MM')::char(7)
      and s.approval_status = 'LOCKED'
  );
end;
$$;

-- -----------------------------------------------------------------------------
-- 4) Bảo vệ bảng khóa kỳ, chặn lách khóa qua đổi khoa, bất biến iqc_runs & iqc_violations
-- -----------------------------------------------------------------------------
create or replace function app.iqc_guard_month_lock_write()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  perform pg_advisory_xact_lock(
    hashtextextended('iqc:' || coalesce(new.tenant_id, old.tenant_id)::text, 0)
  );
  if tg_op = 'DELETE' then
    if old.status = 'LOCKED' then
      raise exception 'Ky IQC da khoa, khong the xoa ban ghi chot so' using errcode = '42501';
    end if;
    return old;
  end if;
  if tg_op = 'UPDATE' and old.status = 'LOCKED' then
    if new.status <> 'LOCKED' and app.has_flag('REOPEN_LOCKED_PERIOD') then
      return new;
    end if;
    raise exception 'Ky IQC da khoa, can quyen REOPEN_LOCKED_PERIOD de mo lai' using errcode = '42501';
  end if;
  return new;
end;
$$;

create or replace function app.iqc_guard_sigma_snapshot_write()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  perform pg_advisory_xact_lock(
    hashtextextended('iqc:' || coalesce(new.tenant_id, old.tenant_id)::text, 0)
  );
  if tg_op = 'DELETE' then
    if old.approval_status = 'LOCKED' then
      raise exception 'Ban ghi Six Sigma thang da khoa, khong the xoa' using errcode = '42501';
    end if;
    return old;
  end if;
  if tg_op = 'UPDATE' and old.approval_status = 'LOCKED' then
    if new.approval_status <> 'LOCKED' and app.has_flag('REOPEN_LOCKED_PERIOD') then
      return new;
    end if;
    raise exception 'Ban ghi Six Sigma thang da khoa, can quyen REOPEN_LOCKED_PERIOD de mo lai' using errcode = '42501';
  end if;
  return new;
end;
$$;

create trigger iqc_month_lock_interlock
  before insert or update or delete on public.iqc_month_locks
  for each row execute function app.iqc_guard_month_lock_write();

create trigger iqc_sigma_lock_interlock
  before insert or update or delete on public.iqc_sigma_snapshots
  for each row execute function app.iqc_guard_sigma_snapshot_write();

create or replace function app.iqc_guard_department_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if new.department is not distinct from old.department then
    return new;
  end if;
  if tg_table_name = 'test_catalogs' then
    if exists (
      select 1 from public.iqc_month_locks m
      join public.iqc_chains c on c.tenant_id = m.tenant_id
      where m.tenant_id = old.tenant_id
        and m.department = old.department
        and m.status = 'LOCKED'
        and c.test_id = old.id
        and not c.is_deleted
    ) then
      raise exception 'Khong duoc doi khoa khi da co ky IQC chot so' using errcode = 'P0001';
    end if;
  elsif tg_table_name = 'qc_lots' then
    if exists (
      select 1 from public.iqc_month_locks m
      join public.iqc_chains c on c.tenant_id = m.tenant_id
      where m.tenant_id = old.tenant_id
        and m.department = old.department
        and m.status = 'LOCKED'
        and c.qc_lot_id = old.id
        and not c.is_deleted
    ) then
      raise exception 'Khong duoc doi khoa khi da co ky IQC chot so' using errcode = 'P0001';
    end if;
  end if;
  return new;
end;
$$;

create trigger test_catalogs_guard_iqc_dept_lock
  before update on public.test_catalogs
  for each row execute function app.iqc_guard_department_locked();

create trigger qc_lots_guard_iqc_dept_lock
  before update on public.qc_lots
  for each row execute function app.iqc_guard_department_locked();

create or replace function app.iqc_guard_run_write()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_locked boolean;
  v_only_lock_marker boolean;
begin
  if tg_op = 'DELETE' then
    raise exception 'Khong duoc xoa diem IQC' using errcode = '42501';
  end if;

  perform pg_advisory_xact_lock(hashtextextended('iqc:' || new.tenant_id::text, 0));

  if tg_op = 'INSERT' then
    if app._iqc_period_is_locked_internal(new.tenant_id, new.chain_id, new.measured_at) then
      raise exception 'Ky IQC da khoa' using errcode = 'P0001';
    end if;
    return new;
  end if;

  -- Bất biến toàn bộ cột đo lường/định danh của điểm IQC (kể cả trong kỳ đang mở).
  if new.id is distinct from old.id
     or new.tenant_id is distinct from old.tenant_id
     or new.batch_id is distinct from old.batch_id
     or new.equipment_id is distinct from old.equipment_id
     or new.test_id is distinct from old.test_id
     or new.qc_lot_id is distinct from old.qc_lot_id
     or new.chain_id is distinct from old.chain_id
     or new.control_limit_id is distinct from old.control_limit_id
     or new.level_no is distinct from old.level_no
     or new.value is distinct from old.value
     or new.qual_value is distinct from old.qual_value
     or new.z_score is distinct from old.z_score
     or new.westgard_rules is distinct from old.westgard_rules
     or new.status is distinct from old.status
     or new.source is distinct from old.source
     or new.measured_at is distinct from old.measured_at
     or new.actor_id is distinct from old.actor_id
     or new.created_at is distinct from old.created_at then
    raise exception 'Khong duoc sua ket qua do IQC bat bien' using errcode = '42501';
  end if;

  v_locked := old.month_locked_at is not null
    or app._iqc_period_is_locked_internal(old.tenant_id, old.chain_id, old.measured_at)
    or app._iqc_period_is_locked_internal(new.tenant_id, new.chain_id, new.measured_at);

  if v_locked then
    v_only_lock_marker := (to_jsonb(new) - 'month_locked_at' - 'updated_at')
      = (to_jsonb(old) - 'month_locked_at' - 'updated_at');

    -- Chốt sổ: chỉ được đóng dấu month_locked_at, không đổi cột nghiệp vụ nào khác.
    if old.month_locked_at is null and new.month_locked_at is not null and v_only_lock_marker then
      return new;
    end if;

    -- Mở khóa ngược (phối hợp với M05 iqc_runs_guard_month_locked): chỉ cho phép xóa dấu
    -- month_locked_at khi có cờ REOPEN_LOCKED_PERIOD và giữ nguyên mọi cột còn lại.
    if old.month_locked_at is not null
       and new.month_locked_at is null
       and v_only_lock_marker
       and app.has_flag('REOPEN_LOCKED_PERIOD') then
      return new;
    end if;

    raise exception 'Ky IQC da khoa' using errcode = 'P0001';
  end if;

  return new;
end;
$$;

create trigger iqc_guard_run_write
  before insert or update or delete on public.iqc_runs
  for each row execute function app.iqc_guard_run_write();

revoke delete on public.iqc_runs from vietqora_api;

create or replace function app.iqc_guard_violation_write()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_run_chain uuid;
  v_run_measured timestamptz;
  v_run_month_locked timestamptz;
begin
  if tg_op = 'DELETE' then
    raise exception 'Khong duoc xoa vi pham IQC' using errcode = '42501';
  end if;

  perform pg_advisory_xact_lock(hashtextextended('iqc:' || new.tenant_id::text, 0));

  if tg_op = 'UPDATE' then
    if new.id is distinct from old.id
       or new.tenant_id is distinct from old.tenant_id
       or new.run_id is distinct from old.run_id
       or new.chain_id is distinct from old.chain_id
       or new.rule_code is distinct from old.rule_code
       or new.severity is distinct from old.severity
       or new.scope is distinct from old.scope
       or new.created_at is distinct from old.created_at then
      raise exception 'Khong duoc sua vi pham IQC bat bien' using errcode = '42501';
    end if;
    if old.capa_ticket_id is not null and new.capa_ticket_id is distinct from old.capa_ticket_id then
      raise exception 'Khong duoc go hoac doi lien ket SKPH cua vi pham IQC' using errcode = '42501';
    end if;
  end if;

  select r.chain_id, r.measured_at, r.month_locked_at
    into v_run_chain, v_run_measured, v_run_month_locked
  from public.iqc_runs r
  where (r.tenant_id, r.id) = (new.tenant_id, new.run_id);

  if found and (
    v_run_month_locked is not null
    or app._iqc_period_is_locked_internal(new.tenant_id, v_run_chain, v_run_measured)
  ) then
    raise exception 'Ky IQC da khoa' using errcode = 'P0001';
  end if;

  return new;
end;
$$;

create trigger iqc_guard_violation_write
  before insert or update or delete on public.iqc_violations
  for each row execute function app.iqc_guard_violation_write();

revoke delete on public.iqc_violations from vietqora_api;

-- -----------------------------------------------------------------------------
-- 5) Thu hồi quyền thực thi công khai trên toàn bộ hàm app.* mới ở M17
-- -----------------------------------------------------------------------------
revoke all on function
  app.iqc_snapshot_limit_tea(),
  app.iqc_control_limits_guard_in_use(),
  app.lock_iqc_operations(uuid),
  app._iqc_period_is_locked_internal(uuid, uuid, timestamptz),
  app.iqc_period_is_locked(uuid, uuid, timestamptz),
  app.iqc_guard_month_lock_write(),
  app.iqc_guard_sigma_snapshot_write(),
  app.iqc_guard_department_locked(),
  app.iqc_guard_run_write(),
  app.iqc_guard_violation_write()
from public, anon, authenticated, vietqora_api;

grant execute on function
  app.lock_iqc_operations(uuid),
  app.iqc_period_is_locked(uuid, uuid, timestamptz)
to vietqora_api;
