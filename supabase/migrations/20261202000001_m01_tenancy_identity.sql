-- =============================================================================
-- VIETQORA v3.0-RS — M01: Tenancy & Identity (5 bảng) + Hàm Helper RLS
-- =============================================================================
-- Bảng:
--   1. tenants
--   2. users                  (1-to-1 auth.users(id) ON DELETE RESTRICT)
--   3. user_menu_settings
--   4. super_lab_sessions
--   5. auth_sessions_log      (tenant_id NULLABLE, INSERT-only)
--
-- Biến GUC đồng bộ 100% với crates/vietqora-db/src/tenant_tx.rs:
--   * app.current_tenant_id
--   * app.current_user_id
--   * app.is_super
--   * app.is_viewer
--   * app.permission_flags    (CSV: FLAG_A,FLAG_B)
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 1) tenants (1 bản ghi = 1 Phòng xét nghiệm / Lab; vòng đời LAB-01..LAB-05)
-- -----------------------------------------------------------------------------
create table public.tenants (
  id                uuid primary key default gen_random_uuid(),
  code              varchar(32) not null unique,
  name              text        not null,
  organization_name text,
  logo_s3_key       text,
  status            varchar(20) not null default 'PENDING',
  plan_code         varchar(32) not null default 'TRIAL_6M',
  expires_at        timestamptz,
  max_users         int         not null default 50,
  storage_quota_gb  int         not null default 50,
  enabled_modules   text[]      not null default array[
    'MOD-001','MOD-002','MOD-003','MOD-004','MOD-005','MOD-006',
    'MOD-007','MOD-008','MOD-009','MOD-010','MOD-011','MOD-012',
    'MOD-013','MOD-014','MOD-015','MOD-016','MOD-017','MOD-018'
  ],
  settings_json     jsonb       not null default '{}'::jsonb,
  owner_user_id     uuid,
  rejection_reason  text,
  approved_by       uuid,
  approved_at       timestamptz,
  created_at        timestamptz not null default now(),
  updated_at        timestamptz not null default now(),
  deleted_at        timestamptz,
  constraint tenants_status_check
    check (status in ('PENDING', 'APPROVED', 'REJECTED', 'ACTIVE', 'SUSPENDED')),
  constraint tenants_max_users_check
    check (max_users > 0),
  constraint tenants_storage_quota_check
    check (storage_quota_gb > 0),
  constraint tenants_logo_s3_key_prefix_check
    check (
      logo_s3_key is null
      or (
        length(logo_s3_key) <= 512
        and logo_s3_key like (id::text || '/%')
        and length(logo_s3_key) > length(id::text) + 1
        and position('/_staging/' in lower(logo_s3_key)) = 0
        and position('/_verifying/' in lower(logo_s3_key)) = 0
        and position('..' in logo_s3_key) = 0
        and position('\' in logo_s3_key) = 0
        and position('//' in logo_s3_key) = 0
        and logo_s3_key !~ '[[:cntrl:]]'
        and lower(logo_s3_key) ~ '/[^/.][^/]*\.(png|jpe?g|webp)$'
      )
    )
);

-- -----------------------------------------------------------------------------
-- 2) users (liên kết 1-to-1 auth.users(id), 6 vai trò RBAC + 7 flags + scopes)
-- -----------------------------------------------------------------------------
create table public.users (
  id                    uuid primary key references auth.users (id) on delete restrict,
  tenant_id             uuid         not null references public.tenants (id) on delete restrict,
  email                 citext       not null,
  employee_code         varchar(64),
  full_name             text         not null,
  role                  varchar(32)  not null,
  permission_flags      text[]       not null default '{}'::text[],
  scoped_permissions    jsonb        not null default '{}'::jsonb,
  signature_s3_key      text,
  totp_secret_enc       text,
  totp_enabled          boolean      not null default false,
  failed_login_attempts int          not null default 0,
  locked_until          timestamptz,
  delegation_json       jsonb        not null default '{}'::jsonb,
  is_active             boolean      not null default true,
  created_at            timestamptz  not null default now(),
  updated_at            timestamptz  not null default now(),
  constraint users_role_check
    check (role in ('SUPER_ADMIN', 'LAB_ADMIN', 'TRUONG_KHOA', 'QA', 'LAB_STAFF', 'VIEWER')),
  constraint users_permission_flags_check
    check (permission_flags <@ array[
      'VIEW_INVENTORY_FINANCIAL',
      'EMERGENCY_UNLOCK_HARDLOCK',
      'REOPEN_LOCKED_PERIOD',
      'APPROVE_VALIDATION_DOSSIER',
      'MANAGE_LIS_BRIDGE_SANDBOX',
      'EXPORT_RAW_BI_DATA',
      'VIEW_EXPORT_AUDIT_LOGS'
    ]::text[]),
  constraint users_failed_login_attempts_check
    check (failed_login_attempts >= 0),
  constraint users_tenant_id_id_key unique (tenant_id, id),
  constraint users_tenant_email_key unique (tenant_id, email),
  constraint users_tenant_employee_code_key unique (tenant_id, employee_code)
);

create index idx_users_tenant_id on public.users (tenant_id);
create index idx_users_upper_employee_code
  on public.users (upper(employee_code))
  where employee_code is not null;

-- Hoàn tất FK deferrable từ tenants -> users
alter table public.tenants
  add constraint tenants_owner_user_id_fkey
    foreign key (owner_user_id) references public.users (id)
    on delete restrict deferrable initially deferred,
  add constraint tenants_approved_by_fkey
    foreign key (approved_by) references public.users (id)
    on delete restrict deferrable initially deferred;

-- -----------------------------------------------------------------------------
-- 3) user_menu_settings (tùy biến hiển thị menu theo người dùng)
-- -----------------------------------------------------------------------------
create table public.user_menu_settings (
  id         uuid        primary key default gen_random_uuid(),
  tenant_id  uuid        not null references public.tenants (id) on delete restrict,
  user_id    uuid        not null,
  menu_json  jsonb       not null default '{}'::jsonb,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint user_menu_settings_tenant_id_id_key unique (tenant_id, id),
  constraint user_menu_settings_tenant_user_key unique (tenant_id, user_id),
  constraint user_menu_settings_user_fkey
    foreign key (tenant_id, user_id) references public.users (tenant_id, id)
    on delete restrict
);

-- -----------------------------------------------------------------------------
-- 4) super_lab_sessions (phiên kiểm toán Super Lab Switcher)
-- -----------------------------------------------------------------------------
create table public.super_lab_sessions (
  id               uuid        primary key default gen_random_uuid(),
  super_user_id    uuid        not null references public.users (id) on delete restrict,
  target_tenant_id uuid        not null references public.tenants (id) on delete restrict,
  reason           text        not null,
  started_at       timestamptz not null default now(),
  ended_at         timestamptz,
  source_ip        inet,
  created_at       timestamptz not null default now(),
  constraint super_lab_sessions_time_check
    check (ended_at is null or ended_at >= started_at)
);

create index idx_super_lab_sessions_target on public.super_lab_sessions (target_tenant_id, started_at desc);

-- -----------------------------------------------------------------------------
-- 5) auth_sessions_log (nhật ký xác thực / khóa 5-11 lần / Auto-Lock — INSERT-only)
-- -----------------------------------------------------------------------------
create table public.auth_sessions_log (
  id               uuid        primary key default gen_random_uuid(),
  tenant_id        uuid        references public.tenants (id) on delete restrict,
  user_id          uuid        references public.users (id) on delete restrict,
  identifier_tried text        not null,
  event_type       varchar(24) not null,
  ip_addr          inet,
  user_agent       text,
  created_at       timestamptz not null default now(),
  constraint auth_sessions_log_event_type_check
    check (event_type in (
      'LOGIN_OK',
      'LOGIN_FAIL',
      'LOCKOUT_1M',
      'LOCKOUT_30M',
      'AUTO_LOCK',
      'UNLOCK',
      '2FA_FAIL',
      'FORBIDDEN'
    ))
);

create index idx_auth_sessions_log_tenant_created
  on public.auth_sessions_log (tenant_id, created_at desc);

-- =============================================================================
-- 6 HÀM HELPER RLS (SECURITY DEFINER + search_path cố định)
-- =============================================================================

create or replace function app.current_tenant_id()
returns uuid
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select nullif(current_setting('app.current_tenant_id', true), '')::uuid;
$$;

create or replace function app.current_user_id()
returns uuid
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select nullif(current_setting('app.current_user_id', true), '')::uuid;
$$;

-- Chỉ true khi GUC app.is_super = 'true' VÀ tài khoản thật sự là SUPER_ADMIN đang hoạt động
create or replace function app.is_super()
returns boolean
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select
    coalesce(current_setting('app.is_super', true) = 'true', false)
    and exists (
      select 1
      from public.users u
      where u.id = app.current_user_id()
        and u.role = 'SUPER_ADMIN'
        and u.is_active
    );
$$;

-- Lab phải ở trạng thái ACTIVE (LAB-04) mới cho phép ghi nghiệp vụ
create or replace function app.tenant_is_active(p_tenant_id uuid default null)
returns boolean
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select exists (
    select 1
    from public.tenants t
    where t.id = coalesce(p_tenant_id, app.current_tenant_id())
      and t.status = 'ACTIVE'
      and t.deleted_at is null
  );
$$;

-- Khóa 2 lớp VIEWER: true nếu GUC app.is_viewer = 'true' HOẶC role trong DB là VIEWER
create or replace function app.is_viewer()
returns boolean
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select
    coalesce(current_setting('app.is_viewer', true) = 'true', false)
    or exists (
      select 1
      from public.users u
      where u.id = app.current_user_id()
        and u.role = 'VIEWER'
    );
$$;

-- Kiểm tra cờ quyền nhạy cảm (Lớp 2) từ GUC app.permission_flags (CSV) hoặc tài khoản LAB_ADMIN/SUPER_ADMIN
create or replace function app.has_flag(p_flag text)
returns boolean
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select
    app.is_super()
    or (
      p_flag is not null
      and p_flag <> ''
      and p_flag = any(string_to_array(coalesce(current_setting('app.permission_flags', true), ''), ','))
    )
    or exists (
      select 1
      from public.users u
      where u.id = app.current_user_id()
        and u.is_active
        and (u.role = 'LAB_ADMIN' or p_flag = any(u.permission_flags))
    );
$$;

-- LAB_ADMIN đang hoạt động của đúng tenant (hoặc SUPER_ADMIN)
create or replace function app.is_tenant_admin(p_tenant_id uuid default null)
returns boolean
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select
    app.is_super()
    or (
      not app.is_viewer()
      and exists (
        select 1
        from public.users u
        where u.tenant_id = coalesce(p_tenant_id, app.current_tenant_id())
          and u.id = app.current_user_id()
          and u.role = 'LAB_ADMIN'
          and u.is_active
      )
    );
$$;

-- Gắn trigger updated_at cho bảng nếu có cột updated_at
create or replace function app.add_updated_at_trigger(p_table regclass)
returns void
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_name text;
begin
  select c.relname into v_name from pg_class c where c.oid = p_table;
  if exists (
    select 1 from pg_attribute a
    where a.attrelid = p_table and a.attname = 'updated_at' and not a.attisdropped
  ) then
    if not exists (
      select 1 from pg_trigger t
      where t.tgrelid = p_table and t.tgname = v_name || '_touch_updated_at'
    ) then
      execute format(
        'create trigger %I before update on %s for each row execute function app.touch_updated_at()',
        v_name || '_touch_updated_at', p_table::text
      );
    end if;
  end if;
end;
$$;

-- -----------------------------------------------------------------------------
-- Helper áp dụng chính sách RLS chuẩn STD-TENANT cho bảng nghiệp vụ
--   SELECT : tenant_id = app.current_tenant_id()
--   Ghi    : tenant_id = app.current_tenant_id() AND app.tenant_is_active() AND NOT app.is_viewer()
-- -----------------------------------------------------------------------------
create or replace function app.enable_tenant_rls(
  p_table regclass,
  p_insert_only boolean default false
)
returns void
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_rel  text := p_table::text;
  v_name text;
begin
  select c.relname into v_name from pg_class c where c.oid = p_table;

  execute format('revoke all on %s from anon, authenticated, PUBLIC', v_rel);
  execute format('grant select, insert on %s to vietqora_api', v_rel);

  execute format('alter table %s enable row level security', v_rel);
  execute format('alter table %s force row level security', v_rel);

  execute format('drop policy if exists %I on %s', v_name || '_tenant_select', v_rel);
  execute format(
    'create policy %I on %s for select to vietqora_api using (tenant_id = app.current_tenant_id())',
    v_name || '_tenant_select', v_rel
  );

  execute format('drop policy if exists %I on %s', v_name || '_tenant_insert', v_rel);
  execute format(
    'create policy %I on %s for insert to vietqora_api with check (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer())',
    v_name || '_tenant_insert', v_rel
  );

  if p_insert_only then
    execute format('drop policy if exists %I on %s', v_name || '_tenant_update', v_rel);
    execute format('drop policy if exists %I on %s', v_name || '_tenant_delete', v_rel);
    execute format('revoke update, delete on %s from vietqora_api', v_rel);
  else
    execute format('grant update, delete on %s to vietqora_api', v_rel);
    execute format('drop policy if exists %I on %s', v_name || '_tenant_update', v_rel);
    execute format(
      'create policy %I on %s for update to vietqora_api using (tenant_id = app.current_tenant_id()) with check (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer())',
      v_name || '_tenant_update', v_rel
    );
    execute format('drop policy if exists %I on %s', v_name || '_tenant_delete', v_rel);
    execute format(
      'create policy %I on %s for delete to vietqora_api using (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer())',
      v_name || '_tenant_delete', v_rel
    );
  end if;

  perform app.add_updated_at_trigger(p_table);
end;
$$;

-- Thu hồi EXECUTE công khai trên toàn bộ hàm app.*, chỉ cấp cho vietqora_api
revoke all on function
  app.current_tenant_id(),
  app.current_user_id(),
  app.is_super(),
  app.tenant_is_active(uuid),
  app.is_viewer(),
  app.has_flag(text),
  app.is_tenant_admin(uuid),
  app.add_updated_at_trigger(regclass),
  app.enable_tenant_rls(regclass, boolean)
from public, anon, authenticated;

grant execute on function
  app.current_tenant_id(),
  app.current_user_id(),
  app.is_super(),
  app.tenant_is_active(uuid),
  app.is_viewer(),
  app.has_flag(text),
  app.is_tenant_admin(uuid)
to vietqora_api;

-- =============================================================================
-- RLS & TRIGGER CHO 5 BẢNG M01
-- =============================================================================

-- --------------------------- 1) tenants --------------------------------------
revoke all on public.tenants from anon, authenticated, public;
grant select, insert, update, delete on public.tenants to vietqora_api;
alter table public.tenants enable row level security;
alter table public.tenants force row level security;

create policy tenants_select on public.tenants
  for select to vietqora_api
  using (id = app.current_tenant_id() or app.is_super());

create policy tenants_insert on public.tenants
  for insert to vietqora_api
  with check (
    app.is_super()
    or (status = 'PENDING' and not app.is_viewer())
  );

create policy tenants_update on public.tenants
  for update to vietqora_api
  using (
    app.is_super()
    or (id = app.current_tenant_id() and app.tenant_is_active(id) and app.is_tenant_admin(id))
  )
  with check (
    app.is_super()
    or (id = app.current_tenant_id() and app.tenant_is_active(id) and app.is_tenant_admin(id))
  );

create policy tenants_delete on public.tenants
  for delete to vietqora_api
  using (app.is_super());

select app.add_updated_at_trigger('public.tenants'::regclass);

create or replace function app.tenants_guard_update()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if not app.is_super() then
    if new.status is distinct from old.status
       or new.code is distinct from old.code
       or new.plan_code is distinct from old.plan_code
       or new.expires_at is distinct from old.expires_at
       or new.max_users is distinct from old.max_users
       or new.storage_quota_gb is distinct from old.storage_quota_gb
       or new.enabled_modules is distinct from old.enabled_modules
       or new.owner_user_id is distinct from old.owner_user_id
       or new.approved_by is distinct from old.approved_by
       or new.approved_at is distinct from old.approved_at
       or new.rejection_reason is distinct from old.rejection_reason then
      raise exception 'Chi SUPER_ADMIN duoc doi trang thai, goi cuoc hoac chu so huu cua Lab'
        using errcode = '42501';
    end if;
  end if;
  return new;
end;
$$;

create trigger tenants_guard_update
  before update on public.tenants
  for each row execute function app.tenants_guard_update();

-- ---------------------------- 2) users ---------------------------------------
revoke all on public.users from anon, authenticated, public;
grant select, insert, update, delete on public.users to vietqora_api;
alter table public.users enable row level security;
alter table public.users force row level security;

create policy users_select on public.users
  for select to vietqora_api
  using (
    tenant_id = app.current_tenant_id()
    or id = app.current_user_id()
    or app.is_super()
  );

create policy users_insert on public.users
  for insert to vietqora_api
  with check (
    app.is_super()
    or (tenant_id = app.current_tenant_id() and app.tenant_is_active(tenant_id) and app.is_tenant_admin(tenant_id))
  );

create policy users_update on public.users
  for update to vietqora_api
  using (
    app.is_super()
    or (tenant_id = app.current_tenant_id() and app.is_tenant_admin(tenant_id))
  )
  with check (
    app.is_super()
    or (tenant_id = app.current_tenant_id() and app.tenant_is_active(tenant_id) and app.is_tenant_admin(tenant_id))
  );

create policy users_delete on public.users
  for delete to vietqora_api
  using (app.is_super());

select app.add_updated_at_trigger('public.users'::regclass);

-- WS-BR-007: cấm tự chuyển Lab (đổi tenant_id)
create or replace function app.users_guard_update()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if new.tenant_id is distinct from old.tenant_id and not app.is_super() then
    raise exception 'Khong duoc doi tenant_id cua tai khoan (WS-BR-007)'
      using errcode = '42501';
  end if;
  return new;
end;
$$;

create trigger users_guard_update
  before update on public.users
  for each row execute function app.users_guard_update();

-- --------------------- 3) user_menu_settings ---------------------------------
revoke all on public.user_menu_settings from anon, authenticated, public;
grant select, insert, update, delete on public.user_menu_settings to vietqora_api;
alter table public.user_menu_settings enable row level security;
alter table public.user_menu_settings force row level security;

create policy user_menu_settings_select on public.user_menu_settings
  for select to vietqora_api
  using (
    tenant_id = app.current_tenant_id()
    and (user_id = app.current_user_id() or app.is_tenant_admin(tenant_id))
  );

create policy user_menu_settings_insert on public.user_menu_settings
  for insert to vietqora_api
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and not app.is_viewer()
    and (user_id = app.current_user_id() or app.is_tenant_admin(tenant_id))
  );

create policy user_menu_settings_update on public.user_menu_settings
  for update to vietqora_api
  using (
    tenant_id = app.current_tenant_id()
    and (user_id = app.current_user_id() or app.is_tenant_admin(tenant_id))
  )
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and not app.is_viewer()
    and (user_id = app.current_user_id() or app.is_tenant_admin(tenant_id))
  );

create policy user_menu_settings_delete on public.user_menu_settings
  for delete to vietqora_api
  using (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and not app.is_viewer()
    and (user_id = app.current_user_id() or app.is_tenant_admin(tenant_id))
  );

select app.add_updated_at_trigger('public.user_menu_settings'::regclass);

-- ---------------------- 4) super_lab_sessions --------------------------------
revoke all on public.super_lab_sessions from anon, authenticated, public;
grant select, insert, update on public.super_lab_sessions to vietqora_api;
alter table public.super_lab_sessions enable row level security;
alter table public.super_lab_sessions force row level security;

create policy super_lab_sessions_select on public.super_lab_sessions
  for select to vietqora_api
  using (app.is_super() or target_tenant_id = app.current_tenant_id());

create policy super_lab_sessions_insert on public.super_lab_sessions
  for insert to vietqora_api
  with check (app.is_super() and super_user_id = app.current_user_id());

create policy super_lab_sessions_update on public.super_lab_sessions
  for update to vietqora_api
  using (app.is_super())
  with check (app.is_super());

create trigger super_lab_sessions_forbid_delete
  before delete on public.super_lab_sessions
  for each row execute function app.forbid_mutation();

create or replace function app.super_lab_sessions_guard_update()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if new.id is distinct from old.id
     or new.super_user_id is distinct from old.super_user_id
     or new.target_tenant_id is distinct from old.target_tenant_id
     or new.reason is distinct from old.reason
     or new.started_at is distinct from old.started_at
     or new.source_ip is distinct from old.source_ip then
    raise exception 'Chi duoc cap nhat ended_at cua phien Super Lab Switcher'
      using errcode = '42501';
  end if;
  return new;
end;
$$;

create trigger super_lab_sessions_guard_update
  before update on public.super_lab_sessions
  for each row execute function app.super_lab_sessions_guard_update();

-- ----------------------- 5) auth_sessions_log --------------------------------
revoke all on public.auth_sessions_log from anon, authenticated, public;
grant select, insert on public.auth_sessions_log to vietqora_api;
alter table public.auth_sessions_log enable row level security;
alter table public.auth_sessions_log force row level security;

create policy auth_sessions_log_select on public.auth_sessions_log
  for select to vietqora_api
  using (
    (tenant_id = app.current_tenant_id() and app.has_flag('VIEW_EXPORT_AUDIT_LOGS'))
    or app.is_super()
  );

-- Cho phép ghi log sự kiện đăng nhập/khóa 5-11 lần/Auto-Lock/403 (kể cả khi tenant_id NULL hoặc VIEWER)
create policy auth_sessions_log_insert on public.auth_sessions_log
  for insert to vietqora_api
  with check (
    tenant_id is null
    or tenant_id = app.current_tenant_id()
    or app.is_super()
  );

create trigger auth_sessions_log_forbid_mutation
  before update or delete on public.auth_sessions_log
  for each row execute function app.forbid_mutation();
