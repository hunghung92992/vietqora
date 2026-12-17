-- =============================================================================
-- VIETQORA v3.0-RS — M27: MOD-002 Cứng hóa validation_dossiers & validation_studies
-- =============================================================================
-- M00–M26 bất biến; không tạo bảng mới (giữ nguyên 70 bảng public).
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 0) Hàm kiểm Zero-PII bất biến dùng cho CHECK (hỗ trợ cả plaintext & JSONB)
--    - Chặn ASTM/HL7 (kể cả \rPID| / \nP| đã escape trong JSONB), SĐT VN, CCCD 12 số
--    - Không dương tính giả với UUID RFC-4122, số thực thập phân f64 hay ngày DD/MM/YYYY HH:MM
-- -----------------------------------------------------------------------------
create or replace function app.validation_text_is_zero_pii(p_text text)
returns boolean
language sql
immutable
parallel safe
set search_path = pg_catalog
as $$
  with raw_val as (select coalesce(p_text, '') as s),
  no_uuid as (
    select pg_catalog.regexp_replace(
      s,
      '[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}',
      ' ',
      'g'
    ) as u,
    s
    from raw_val
  ),
  cleaned as (
    select pg_catalog.regexp_replace(u, '([0-9])\.[0-9]+', '\1', 'g') as c, u, s
    from no_uuid
  )
  select
    s !~* E'((^|[\\r\\n"\\\\]|\\\\[rnt])[\\t ]*[0-7]?P\\||(\\y|\\\\[rnt])(PID|PD1|NK1|GT1|IN1)\\|)'
    and c !~* E'(^|[^0-9])(0|\\+?84[\\s\\-]?0?|\\(\\+84\\)[\\s\\-]?0?)[35789][0-9]{8}([^0-9]|$)'
    and u !~* E'(^|[^0-9])(\\+84|\\(\\+84\\))[\\s.\\-]?0?[35789][0-9]{8}([^0-9]|$)'
    and u !~* E'(^|[^0-9])(0|\\+?84[\\s.\\-]?0?|\\(\\+84\\)[\\s.\\-]?0?)[35789]([0-9]{2}[\\s.\\-][0-9]{3}[\\s.\\-][0-9]{3}|[0-9][\\s.\\-][0-9]{3}[\\s.\\-][0-9]{4}|[0-9]{2}[\\s.\\-][0-9]{2}[\\s.\\-][0-9]{2}[\\s.\\-][0-9]{2}|[\\s.\\-][0-9]{2}[\\s.\\-][0-9]{2}[\\s.\\-][0-9]{2}[\\s.\\-][0-9]{2})([^0-9]|$)'
    and c !~* E'(^|[^0-9])[0-9]{12}([^0-9]|$)'
    and u !~* E'(^|[^0-9])0[0-9]{2}([\\s.\\-][0-9]{3}){3}([^0-9]|$)'
  from cleaned;
$$;

revoke all on function app.validation_text_is_zero_pii(text) from public, anon, authenticated;
grant execute on function app.validation_text_is_zero_pii(text) to vietqora_api;

-- -----------------------------------------------------------------------------
-- 1) Mở rộng & cứng hóa public.validation_dossiers
-- -----------------------------------------------------------------------------
alter table public.validation_dossiers
  add column if not exists title          varchar(200) not null default '',
  add column if not exists notes          text,
  add column if not exists reopen_reason  text,
  add column if not exists capa_ticket_id uuid;

do $$
begin
  if not exists (select 1 from pg_constraint where conname = 'validation_dossiers_dossier_code_check') then
    alter table public.validation_dossiers add constraint validation_dossiers_dossier_code_check
      check (btrim(dossier_code) = dossier_code and char_length(dossier_code) between 1 and 64 and dossier_code !~ '[[:cntrl:]|/\\]');
  end if;

  if not exists (select 1 from pg_constraint where conname = 'validation_dossiers_overall_verdict_check') then
    alter table public.validation_dossiers add constraint validation_dossiers_overall_verdict_check
      check (overall_verdict is null or overall_verdict in ('PASS', 'FAIL', 'CONDITIONAL'));
  end if;

  if not exists (select 1 from pg_constraint where conname = 'validation_dossiers_zero_pii_check') then
    alter table public.validation_dossiers add constraint validation_dossiers_zero_pii_check
      check (
        app.validation_text_is_zero_pii(dossier_code)
        and app.validation_text_is_zero_pii(title)
        and app.validation_text_is_zero_pii(notes)
        and app.validation_text_is_zero_pii(reopen_reason)
        and app.validation_text_is_zero_pii(template_code)
      );
  end if;

  if not exists (select 1 from pg_constraint where conname = 'validation_dossiers_created_by_tenant_fkey') then
    alter table public.validation_dossiers add constraint validation_dossiers_created_by_tenant_fkey
      foreign key (tenant_id, created_by) references public.users (tenant_id, id) on delete restrict;
  end if;

  if not exists (select 1 from pg_constraint where conname = 'validation_dossiers_approved_by_tenant_fkey') then
    alter table public.validation_dossiers add constraint validation_dossiers_approved_by_tenant_fkey
      foreign key (tenant_id, approved_by) references public.users (tenant_id, id) on delete restrict;
  end if;

  if not exists (select 1 from pg_constraint where conname = 'validation_dossiers_capa_ticket_fkey') then
    alter table public.validation_dossiers add constraint validation_dossiers_capa_ticket_fkey
      foreign key (tenant_id, capa_ticket_id) references public.capa_tickets (tenant_id, id) on delete restrict;
  end if;
end $$;

create index if not exists idx_validation_dossiers_tenant_status
  on public.validation_dossiers (tenant_id, status, updated_at desc);

create index if not exists idx_validation_dossiers_tenant_lot
  on public.validation_dossiers (tenant_id, inventory_lot_id) where inventory_lot_id is not null;

-- -----------------------------------------------------------------------------
-- 2) Mở rộng & cứng hóa public.validation_studies
-- -----------------------------------------------------------------------------
alter table public.validation_studies
  add column if not exists display_order  integer     not null default 0,
  add column if not exists engine_version varchar(64);

do $$
begin
  if not exists (select 1 from pg_constraint where conname = 'validation_studies_protocol_code_check') then
    alter table public.validation_studies add constraint validation_studies_protocol_code_check
      check (btrim(protocol_code) = protocol_code and char_length(protocol_code) between 2 and 32 and protocol_code ~ '^[A-Za-z0-9_.-]+$');
  end if;

  if not exists (select 1 from pg_constraint where conname = 'validation_studies_verdict_check') then
    alter table public.validation_studies add constraint validation_studies_verdict_check
      check (verdict is null or verdict in ('PASS', 'FAIL', 'CONDITIONAL', 'PENDING'));
  end if;

  if not exists (select 1 from pg_constraint where conname = 'validation_studies_display_order_check') then
    alter table public.validation_studies add constraint validation_studies_display_order_check
      check (display_order >= 0);
  end if;

  if not exists (select 1 from pg_constraint where conname = 'validation_studies_payload_object_check') then
    alter table public.validation_studies add constraint validation_studies_payload_object_check
      check (jsonb_typeof(input_payload) = 'object' and jsonb_typeof(result_payload) = 'object' and jsonb_typeof(cross_links_json) = 'object');
  end if;

  if not exists (select 1 from pg_constraint where conname = 'validation_studies_zero_pii_check') then
    alter table public.validation_studies add constraint validation_studies_zero_pii_check
      check (
        app.validation_text_is_zero_pii(input_payload::text)
        and app.validation_text_is_zero_pii(result_payload::text)
        and app.validation_text_is_zero_pii(cross_links_json::text)
        and app.validation_text_is_zero_pii(engine_version)
      );
  end if;
end $$;

create unique index if not exists validation_studies_tenant_dossier_proto_upper_key
  on public.validation_studies (tenant_id, dossier_id, upper(protocol_code));

create index if not exists idx_validation_studies_sample_data
  on public.validation_studies (tenant_id, dossier_id) where is_sample_data = true;

-- -----------------------------------------------------------------------------
-- 3) Siết chặt Trigger bảo vệ LOCKED, APPROVED, Zero-Sample-Data, Chống DELETE/TRUNCATE & TOCTOU
-- -----------------------------------------------------------------------------
drop trigger if exists validation_dossiers_guard_lock on public.validation_dossiers;
drop trigger if exists validation_dossiers_forbid_truncate on public.validation_dossiers;
drop trigger if exists validation_studies_guard_dossier_locked on public.validation_studies;
drop trigger if exists validation_studies_forbid_truncate on public.validation_studies;

create or replace function app.validation_dossiers_guard_lock()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_eff_role text := coalesce(nullif(current_setting('role', true), 'none'), session_user);
  v_is_api   boolean := not exists (
    select 1 from pg_catalog.pg_roles r
    where r.rolname = v_eff_role and (r.rolsuper or r.rolbypassrls)
  );
begin
  if tg_op = 'DELETE' then
    raise exception 'Ho so XNGTSD khong the xoa vat ly (DELETE); chuyen trang thai REJECTED' using errcode = '42501';
  end if;

  if tg_op = 'INSERT' then
    if new.status = 'LOCKED' then
      raise exception 'Khong the tao moi ho so XNGTSD o trang thai LOCKED (0 nghien cuu)' using errcode = 'P0001';
    end if;
    if v_is_api and not app.has_flag('APPROVE_VALIDATION_DOSSIER') then
      if new.status in ('APPROVED', 'REJECTED') then
        raise exception 'Trang thai % yeu cau co quyen APPROVE_VALIDATION_DOSSIER', new.status using errcode = '42501';
      end if;
      if new.approved_by is not null or new.approved_at is not null or new.integrity_hash is not null then
        raise exception 'Khong duoc gan thong tin phe duyet/hash khi thieu co APPROVE_VALIDATION_DOSSIER' using errcode = '42501';
      end if;
    end if;
    return new;
  end if;

  -- TG_OP = 'UPDATE': bảo vệ cột định danh bất biến
  if new.id is distinct from old.id
     or new.tenant_id is distinct from old.tenant_id
     or new.target_type is distinct from old.target_type
     or new.created_at is distinct from old.created_at
     or (old.created_by is not null and new.created_by is distinct from old.created_by) then
    raise exception 'Khong the sua cot dinh danh bat bien tren validation_dossiers' using errcode = '42501';
  end if;

  if old.status = 'LOCKED' then
    if new.status in ('REVIEW', 'DRAFT')
       and new.dossier_code is not distinct from old.dossier_code
       and new.title is not distinct from old.title
       and new.overall_verdict is not distinct from old.overall_verdict
       and new.capa_ticket_id is not distinct from old.capa_ticket_id
       and app.has_flag('REOPEN_LOCKED_PERIOD')
       and new.reopen_reason is not null
       and btrim(new.reopen_reason) <> ''
       and (old.reopen_reason is null or new.reopen_reason is distinct from old.reopen_reason) then
      -- Xóa hash & chữ ký cũ khi mở lại để buộc băm & ký duyệt lại khi tái khóa
      new.integrity_hash := null;
      new.approved_by := null;
      new.approved_at := null;
      return new;
    end if;
    raise exception 'Ho so XNGTSD da khoa bat bien (LOCKED), chi mo lai khi co REOPEN_LOCKED_PERIOD va reopen_reason moi' using errcode = '42501';
  end if;

  -- Bảo vệ hồ sơ APPROVED/REJECTED & metadata phê duyệt khỏi người thiếu quyền duyệt
  if v_is_api and not app.has_flag('APPROVE_VALIDATION_DOSSIER') then
    if old.status in ('APPROVED', 'REJECTED') or new.status in ('APPROVED', 'REJECTED', 'LOCKED') then
      raise exception 'Thao tac phe duyet/tu choi/chot ho so XNGTSD yeu cau co APPROVE_VALIDATION_DOSSIER' using errcode = '42501';
    end if;
    if new.approved_by is distinct from old.approved_by
       or new.approved_at is distinct from old.approved_at
       or new.integrity_hash is distinct from old.integrity_hash then
      raise exception 'Khong duoc sua thong tin phe duyet/hash khi thieu co APPROVE_VALIDATION_DOSSIER' using errcode = '42501';
    end if;
  end if;

  if new.status = 'LOCKED' then
    if exists (
      select 1 from public.validation_studies s
      where s.tenant_id = new.tenant_id and s.dossier_id = new.id and s.is_sample_data = true
    ) then
      raise exception 'Chan chot ho so XNGTSD: van con nghien cuu chua du lieu vi du (is_sample_data = true)' using errcode = 'P0001';
    end if;

    if not exists (
      select 1 from public.validation_studies s
      where s.tenant_id = new.tenant_id and s.dossier_id = new.id
    ) then
      raise exception 'Chan chot ho so XNGTSD: chua co nghien cuu nao (0 study)' using errcode = 'P0001';
    end if;

    if new.integrity_hash is null or new.integrity_hash !~ '^[0-9a-f]{64}$' then
      raise exception 'Chan chot ho so XNGTSD: thieu integrity_hash SHA-256 hop le' using errcode = 'P0001';
    end if;

    if v_is_api and (
      new.approved_by is null
      or new.approved_at is null
      or new.overall_verdict is null
      or new.overall_verdict not in ('PASS', 'FAIL', 'CONDITIONAL')
    ) then
      raise exception 'Chan chot ho so XNGTSD: bat buoc du approved_by, approved_at va overall_verdict' using errcode = 'P0001';
    end if;
  end if;

  return new;
end;
$$;

create trigger validation_dossiers_guard_lock
  before insert or update or delete on public.validation_dossiers
  for each row execute function app.validation_dossiers_guard_lock();

create or replace function app.validation_studies_guard_dossier_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_eff_role   text := coalesce(nullif(current_setting('role', true), 'none'), session_user);
  v_is_api     boolean := not exists (
    select 1 from pg_catalog.pg_roles r
    where r.rolname = v_eff_role and (r.rolsuper or r.rolbypassrls)
  );
  v_tenant_id  uuid;
  v_dossier_id uuid;
  v_status     varchar(20);
begin
  if tg_op = 'UPDATE' then
    if new.id is distinct from old.id
       or new.tenant_id is distinct from old.tenant_id
       or new.dossier_id is distinct from old.dossier_id
       or new.protocol_code is distinct from old.protocol_code
       or new.created_at is distinct from old.created_at then
      raise exception 'Khong the sua cot dinh danh bat bien tren validation_studies' using errcode = '42501';
    end if;
    v_tenant_id := old.tenant_id;
    v_dossier_id := old.dossier_id;
  elsif tg_op = 'DELETE' then
    v_tenant_id := old.tenant_id;
    v_dossier_id := old.dossier_id;
  else
    v_tenant_id := new.tenant_id;
    v_dossier_id := new.dossier_id;
  end if;

  -- Chặn cross-tenant existence/row-lock oracle trước khi truy vấn dưới SECURITY DEFINER
  if v_is_api and v_tenant_id is distinct from app.current_tenant_id() then
    raise exception 'Khong duoc thao tac validation_studies ngoai tenant hien tai' using errcode = '42501';
  end if;

  select d.status into v_status
    from public.validation_dossiers d
   where d.tenant_id = v_tenant_id and d.id = v_dossier_id
   for share;

  if v_status in ('LOCKED', 'APPROVED', 'REJECTED') then
    raise exception 'Ho so XNGTSD cha o trang thai %, khong the % nghien cuu', v_status, tg_op using errcode = '42501';
  end if;

  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger validation_studies_guard_dossier_locked
  before insert or update or delete on public.validation_studies
  for each row execute function app.validation_studies_guard_dossier_locked();

create or replace function app.forbid_validation_dossiers_truncate()
returns trigger
language plpgsql
security invoker
set search_path = pg_catalog, public
as $$
begin
  raise exception 'Khong duoc TRUNCATE bang du lieu XNGTSD (%).', tg_table_name using errcode = '42501';
end;
$$;

create trigger validation_dossiers_forbid_truncate
  before truncate on public.validation_dossiers
  for each statement execute function app.forbid_validation_dossiers_truncate();

create trigger validation_studies_forbid_truncate
  before truncate on public.validation_studies
  for each statement execute function app.forbid_validation_dossiers_truncate();

-- -----------------------------------------------------------------------------
-- 4) Thu hồi quyền DELETE & quyền EXECUTE công khai
-- -----------------------------------------------------------------------------
revoke delete on public.validation_dossiers from vietqora_api, anon, authenticated, public;
drop policy if exists validation_dossiers_tenant_delete on public.validation_dossiers;

drop policy if exists validation_dossiers_tenant_update on public.validation_dossiers;
create policy validation_dossiers_tenant_update on public.validation_dossiers
  for update to vietqora_api
  using (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer())
  with check (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer());

drop policy if exists validation_studies_tenant_update on public.validation_studies;
create policy validation_studies_tenant_update on public.validation_studies
  for update to vietqora_api
  using (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer())
  with check (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer());

revoke all on function app.validation_dossiers_guard_lock() from public, anon, authenticated, vietqora_api;
revoke all on function app.validation_studies_guard_dossier_locked() from public, anon, authenticated, vietqora_api;
revoke all on function app.forbid_validation_dossiers_truncate() from public, anon, authenticated, vietqora_api;
