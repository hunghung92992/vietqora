-- =============================================================================
-- VIETQORA — M01: tenancy & identity (5 bảng)
--   saas_tenants, iam_users, iam_member_permissions,
--   iam_user_menu_settings, iam_super_lab_sessions
-- =============================================================================
-- Vòng FK saas_tenants <-> iam_users được xử lý bằng ALTER TABLE sau khi cả hai
-- bảng đã tồn tại. Các hàm helper RLS được tạo sau iam_users để tránh đệ quy vô
-- hạn: mọi helper là SECURITY DEFINER (owner = postgres), nên khi policy gọi
-- helper để đọc iam_users thì RLS không bị áp dụng lần hai.
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 1) Bảng tenant (chưa có FK owner/approved, bổ sung sau khi có iam_users)
-- -----------------------------------------------------------------------------
create table public.saas_tenants (
  id                uuid primary key default gen_random_uuid(),
  lab_code          varchar(32)  not null unique,
  lab_name          varchar(200) not null,
  owner_user_id     uuid unique,
  status            varchar(16)  not null default 'LAB-01',
  rejection_reason  text,
  subscription_plan varchar(32)  not null default 'FREE',
  quota_json        jsonb        not null default '{}'::jsonb,
  config_json       jsonb        not null default '{}'::jsonb,
  approved_by       uuid,
  approved_at       timestamptz,
  created_at_utc    timestamptz  not null default now(),
  updated_at_utc    timestamptz  not null default now(),
  deleted_at        timestamptz,
  constraint saas_tenants_status_check
    check (status in ('LAB-01', 'LAB-02', 'LAB-03', 'LAB-04', 'LAB-05'))
);

-- -----------------------------------------------------------------------------
-- 2) Người dùng: id = auth.users.id
-- -----------------------------------------------------------------------------
create table public.iam_users (
  id            uuid primary key references auth.users (id) on delete restrict,
  tenant_id     uuid references public.saas_tenants (id) on delete restrict,
  email         citext       not null,
  role_code     varchar(24)  not null,
  is_active     boolean      not null default true,
  version       integer      not null default 1,
  is_deleted    boolean      not null default false,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint iam_users_role_code_check
    check (role_code in ('SUPERADMIN', 'ADMIN', 'TRUONG_KHOA', 'QA', 'LAB_STAFF', 'VIEWER')),
  -- Super là tài khoản toàn hệ thống nên được phép không gắn tenant.
  constraint iam_users_tenant_required
    check (tenant_id is not null or role_code = 'SUPERADMIN'),
  constraint iam_users_tenant_id_id_key unique (tenant_id, id)
);

create unique index iam_users_tenant_email_uk
  on public.iam_users (tenant_id, email)
  where is_deleted = false;

-- -----------------------------------------------------------------------------
-- 3) Hoàn tất vòng FK saas_tenants -> iam_users
-- -----------------------------------------------------------------------------
alter table public.saas_tenants
  add constraint saas_tenants_owner_user_id_fkey
    foreign key (owner_user_id) references public.iam_users (id)
    on delete restrict deferrable initially deferred,
  add constraint saas_tenants_approved_by_fkey
    foreign key (approved_by) references public.iam_users (id)
    on delete restrict deferrable initially deferred;

-- -----------------------------------------------------------------------------
-- 4) Phân quyền CRUD theo từng module + tùy biến menu
-- -----------------------------------------------------------------------------
create table public.iam_member_permissions (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  user_id       uuid        not null,
  module_code   varchar(16) not null,
  can_view      boolean     not null default false,
  can_create    boolean     not null default false,
  can_update    boolean     not null default false,
  can_delete    boolean     not null default false,
  can_approve   boolean     not null default false,
  can_export    boolean     not null default false,
  updated_by    uuid references public.iam_users (id) on delete restrict,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint iam_member_permissions_module_code_check
    check (module_code ~ '^MOD-(00[1-9]|01[0-8])$'),
  constraint iam_member_permissions_user_tenant_fkey
    foreign key (tenant_id, user_id) references public.iam_users (tenant_id, id)
    on delete restrict,
  constraint iam_member_permissions_tenant_id_id_key unique (tenant_id, id),
  constraint iam_member_permissions_unique
    unique (tenant_id, user_id, module_code)
);

create table public.iam_user_menu_settings (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  user_id       uuid        not null,
  menu_key      varchar(64) not null,
  is_visible    boolean     not null default true,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint iam_user_menu_settings_user_tenant_fkey
    foreign key (tenant_id, user_id) references public.iam_users (tenant_id, id)
    on delete restrict,
  constraint iam_user_menu_settings_tenant_id_id_key unique (tenant_id, id),
  constraint iam_user_menu_settings_unique
    unique (tenant_id, user_id, menu_key)
);

-- -----------------------------------------------------------------------------
-- 5) Phiên can thiệp của Super vào một Lab (INSERT-only, chỉ sửa ended_at)
-- -----------------------------------------------------------------------------
create table public.iam_super_lab_sessions (
  id               uuid primary key default gen_random_uuid(),
  super_user_id    uuid        not null references public.iam_users (id) on delete restrict,
  target_tenant_id uuid        not null references public.saas_tenants (id) on delete restrict,
  reason           text,
  started_at       timestamptz not null default now(),
  ended_at         timestamptz,
  source_ip        inet,
  created_at_utc   timestamptz not null default now(),
  constraint iam_super_lab_sessions_time_check
    check (ended_at is null or ended_at >= started_at)
);

-- =============================================================================
-- HÀM HELPER RLS — tất cả SECURITY DEFINER + search_path cố định
-- =============================================================================

-- Người dùng hiện tại: ưu tiên GUC do TenantTx set, sau đó JWT claims.
create or replace function app.current_user_id()
returns uuid
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select coalesce(
    nullif(current_setting('app.current_user_id', true), '')::uuid,
    nullif(current_setting('request.jwt.claim.sub', true), '')::uuid,
    case
      when nullif(current_setting('request.jwt.claims', true), '') is not null
        then (current_setting('request.jwt.claims', true)::jsonb ->> 'sub')::uuid
    end
  );
$$;

-- Tenant hiện tại: GUC do TenantTx set; nếu thiếu thì tra iam_users của JWT.
-- Trả NULL khi không xác định được — khi đó mọi policy đều từ chối.
create or replace function app.current_tenant_id()
returns uuid
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select coalesce(
    nullif(current_setting('app.current_tenant_id', true), '')::uuid,
    (
      select u.tenant_id
      from public.iam_users u
      where u.id = app.current_user_id()
        and u.is_active
        and not u.is_deleted
    )
  );
$$;

-- Cờ Super: GUC app.is_super phải bật VÀ tài khoản thật sự là SUPERADMIN.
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
      from public.iam_users u
      where u.id = app.current_user_id()
        and u.role_code = 'SUPERADMIN'
        and u.is_active
        and not u.is_deleted
    );
$$;

create or replace function app.current_user_role()
returns text
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select u.role_code
  from public.iam_users u
  where u.id = app.current_user_id()
    and u.is_active
    and not u.is_deleted;
$$;

-- Lab phải ở LAB-04 mới được ghi.
create or replace function app.tenant_is_active(p_tenant_id uuid default null)
returns boolean
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select exists (
    select 1
    from public.saas_tenants t
    where t.id = coalesce(p_tenant_id, app.current_tenant_id())
      and t.status = 'LAB-04'
      and t.deleted_at is null
  );
$$;

-- ADMIN của chính tenant (hoặc Super).
create or replace function app.is_tenant_admin(p_tenant_id uuid default null)
returns boolean
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select app.is_super() or exists (
    select 1
    from public.iam_users u
    where u.tenant_id = coalesce(p_tenant_id, app.current_tenant_id())
      and u.id = app.current_user_id()
      and u.role_code = 'ADMIN'
      and u.is_active
      and not u.is_deleted
  );
$$;

-- -----------------------------------------------------------------------------
-- Helper gắn trigger updated_at
-- -----------------------------------------------------------------------------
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
    where a.attrelid = p_table and a.attname = 'updated_at_utc' and not a.attisdropped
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
-- Helper chuẩn cho bảng nghiệp vụ có tenant_id NOT NULL.
--   p_insert_only = true  -> chỉ SELECT + INSERT, chặn UPDATE/DELETE bằng
--                            cả 3 lớp: không policy, REVOKE, trigger.
--   p_insert_only = false -> SELECT/INSERT/UPDATE/DELETE theo tenant hiện tại.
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
    'create policy %I on %s for insert to vietqora_api with check (tenant_id = app.current_tenant_id() and app.tenant_is_active())',
    v_name || '_tenant_insert', v_rel
  );

  if p_insert_only then
    execute format('drop policy if exists %I on %s', v_name || '_tenant_update', v_rel);
    execute format('drop policy if exists %I on %s', v_name || '_tenant_delete', v_rel);
    execute format('revoke update, delete on %s from vietqora_api', v_rel);
    if not exists (
      select 1 from pg_trigger t
      where t.tgrelid = p_table and t.tgname = v_name || '_forbid_update_delete'
    ) then
      execute format(
        'create trigger %I before update or delete on %s for each row execute function app.forbid_update_delete()',
        v_name || '_forbid_update_delete', v_rel
      );
    end if;
  else
    execute format('grant update, delete on %s to vietqora_api', v_rel);
    execute format('drop policy if exists %I on %s', v_name || '_tenant_update', v_rel);
    execute format(
      'create policy %I on %s for update to vietqora_api using (tenant_id = app.current_tenant_id()) with check (tenant_id = app.current_tenant_id() and app.tenant_is_active())',
      v_name || '_tenant_update', v_rel
    );
    execute format('drop policy if exists %I on %s', v_name || '_tenant_delete', v_rel);
    execute format(
      'create policy %I on %s for delete to vietqora_api using (tenant_id = app.current_tenant_id() and app.tenant_is_active())',
      v_name || '_tenant_delete', v_rel
    );
  end if;

  perform app.add_updated_at_trigger(p_table);
end;
$$;

-- =============================================================================
-- RLS + POLICY cho 5 bảng M01
-- =============================================================================

-- --------------------------- saas_tenants -----------------------------------
revoke all on public.saas_tenants from anon, authenticated, PUBLIC;
grant select, insert, update, delete on public.saas_tenants to vietqora_api;
alter table public.saas_tenants enable row level security;
alter table public.saas_tenants force row level security;

create policy saas_tenants_select on public.saas_tenants
  for select to vietqora_api
  using (id = app.current_tenant_id() or app.is_super());

create policy saas_tenants_insert on public.saas_tenants
  for insert to vietqora_api
  with check (
    app.is_super()
    or (owner_user_id = app.current_user_id() and status = 'LAB-01')
  );

create policy saas_tenants_update on public.saas_tenants
  for update to vietqora_api
  using (app.is_super() or (id = app.current_tenant_id() and app.is_tenant_admin(id)))
  with check (app.is_super() or (id = app.current_tenant_id() and app.is_tenant_admin(id)));

create policy saas_tenants_delete on public.saas_tenants
  for delete to vietqora_api
  using (app.is_super());

select app.add_updated_at_trigger('public.saas_tenants'::regclass);

-- Chỉ Super được đổi vòng đời/owner/duyệt; ADMIN chỉ sửa cấu hình Lab.
create or replace function app.saas_tenants_guard_update()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if not app.is_super() then
    if new.status is distinct from old.status
       or new.owner_user_id is distinct from old.owner_user_id
       or new.approved_by is distinct from old.approved_by
       or new.approved_at is distinct from old.approved_at
       or new.lab_code is distinct from old.lab_code
       or new.rejection_reason is distinct from old.rejection_reason then
      raise exception 'Chi SUPERADMIN duoc doi trang thai/chu so huu/phe duyet cua Lab'
        using errcode = '42501';
    end if;
  end if;
  return new;
end;
$$;

create trigger saas_tenants_guard_update
  before update on public.saas_tenants
  for each row execute function app.saas_tenants_guard_update();

-- ------------------------------ iam_users -----------------------------------
revoke all on public.iam_users from anon, authenticated, PUBLIC;
grant select, insert, update, delete on public.iam_users to vietqora_api;
alter table public.iam_users enable row level security;
alter table public.iam_users force row level security;

create policy iam_users_select on public.iam_users
  for select to vietqora_api
  using (
    tenant_id = app.current_tenant_id()
    or id = app.current_user_id()
    or app.is_super()
  );

create policy iam_users_insert on public.iam_users
  for insert to vietqora_api
  with check (
    app.is_super()
    or (tenant_id = app.current_tenant_id() and app.is_tenant_admin(tenant_id))
  );

create policy iam_users_update on public.iam_users
  for update to vietqora_api
  using (
    app.is_super()
    or (tenant_id = app.current_tenant_id() and app.is_tenant_admin(tenant_id))
  )
  with check (
    app.is_super()
    or (tenant_id = app.current_tenant_id() and app.is_tenant_admin(tenant_id))
  );

create policy iam_users_delete on public.iam_users
  for delete to vietqora_api
  using (
    app.is_super()
    or (tenant_id = app.current_tenant_id() and app.is_tenant_admin(tenant_id))
  );

select app.add_updated_at_trigger('public.iam_users'::regclass);

-- WS-BR-007: thành viên không tự chuyển Lab.
create or replace function app.iam_users_guard_update()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if new.tenant_id is distinct from old.tenant_id and not app.is_super() then
    raise exception 'Khong duoc tu doi tenant_id cua tai khoan (WS-BR-007)'
      using errcode = '42501';
  end if;
  return new;
end;
$$;

create trigger iam_users_guard_update
  before update on public.iam_users
  for each row execute function app.iam_users_guard_update();

-- ------------------- iam_member_permissions / menu --------------------------
select app.enable_tenant_rls('public.iam_member_permissions'::regclass);
select app.enable_tenant_rls('public.iam_user_menu_settings'::regclass);

-- ----------------------- iam_super_lab_sessions -----------------------------
revoke all on public.iam_super_lab_sessions from anon, authenticated, PUBLIC;
grant select, insert, update on public.iam_super_lab_sessions to vietqora_api;
alter table public.iam_super_lab_sessions enable row level security;
alter table public.iam_super_lab_sessions force row level security;

create policy iam_super_lab_sessions_select on public.iam_super_lab_sessions
  for select to vietqora_api
  using (app.is_super() or target_tenant_id = app.current_tenant_id());

create policy iam_super_lab_sessions_insert on public.iam_super_lab_sessions
  for insert to vietqora_api
  with check (app.is_super() and super_user_id = app.current_user_id());

create policy iam_super_lab_sessions_update on public.iam_super_lab_sessions
  for update to vietqora_api
  using (app.is_super())
  with check (app.is_super());

create trigger iam_super_lab_sessions_forbid_delete
  before delete on public.iam_super_lab_sessions
  for each row execute function app.forbid_update_delete();

-- Chỉ cột ended_at được phép thay đổi.
create or replace function app.iam_super_lab_sessions_guard_update()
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
    raise exception 'Chi duoc cap nhat ended_at cua phien Super'
      using errcode = '42501';
  end if;
  return new;
end;
$$;

create trigger iam_super_lab_sessions_guard_update
  before update on public.iam_super_lab_sessions
  for each row execute function app.iam_super_lab_sessions_guard_update();

comment on table public.saas_tenants is '1 tenant = 1 Lab (D-02); vòng đời LAB-01..LAB-05';
comment on table public.iam_users is 'id = auth.users.id; 6 role_code (D-10); tenant_id NULL chỉ cho SUPERADMIN';
