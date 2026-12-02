-- =============================================================================
-- VIETQORA v3.0-RS — M08: XNGTSD 22 chuẩn Plugin (2 bảng — MOD-002)
-- =============================================================================
-- Bảng:
--   32. validation_dossiers  (khóa LOCKED; chặn chốt nếu còn is_sample_data = true)
--   33. validation_studies   (đa hình JSONB theo ProtocolRegistry; khóa theo hồ sơ cha)
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 32) validation_dossiers (Hồ sơ XNGTSD phương pháp / lô hóa chất / vật tư)
-- -----------------------------------------------------------------------------
create table public.validation_dossiers (
  id               uuid        primary key default gen_random_uuid(),
  tenant_id        uuid        not null references public.tenants (id) on delete restrict,
  dossier_code     varchar(64) not null,
  target_type      varchar(24) not null,
  equipment_id     uuid,
  test_id          uuid,
  inventory_lot_id uuid,
  template_code    varchar(32),
  status           varchar(20) not null default 'DRAFT',
  overall_verdict  varchar(24),
  integrity_hash   char(64),
  approved_by      uuid        references public.users (id) on delete restrict,
  approved_at      timestamptz,
  created_by       uuid        references public.users (id) on delete restrict,
  created_at       timestamptz not null default now(),
  updated_at       timestamptz not null default now(),
  constraint validation_dossiers_tenant_id_id_key unique (tenant_id, id),
  constraint validation_dossiers_tenant_code_key unique (tenant_id, dossier_code),
  constraint validation_dossiers_target_type_check
    check (target_type in ('METHOD', 'REAGENT_LOT', 'CONSUMABLE')),
  constraint validation_dossiers_status_check
    check (status in ('DRAFT', 'REVIEW', 'APPROVED', 'REJECTED', 'LOCKED')),
  constraint validation_dossiers_hash_check
    check (integrity_hash is null or integrity_hash ~ '^[0-9a-f]{64}$'),
  constraint validation_dossiers_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict,
  constraint validation_dossiers_test_fkey
    foreign key (tenant_id, test_id) references public.test_catalogs (tenant_id, id)
    on delete restrict,
  constraint validation_dossiers_inventory_lot_fkey
    foreign key (tenant_id, inventory_lot_id) references public.inventory_lots (tenant_id, id)
    on delete restrict
);

select app.enable_tenant_rls('public.validation_dossiers'::regclass);

-- Hoàn tất liên kết FK kép từ inventory_lots -> validation_dossiers
alter table public.inventory_lots
  add constraint inventory_lots_validation_dossier_fkey
    foreign key (tenant_id, validation_dossier_id) references public.validation_dossiers (tenant_id, id)
    on delete restrict deferrable initially deferred;

-- -----------------------------------------------------------------------------
-- 33) validation_studies (Nghiên cứu đa hình cho 22 chuẩn CLSI/ISO + Plugin mới)
-- -----------------------------------------------------------------------------
create table public.validation_studies (
  id               uuid        primary key default gen_random_uuid(),
  tenant_id        uuid        not null references public.tenants (id) on delete restrict,
  dossier_id       uuid        not null,
  protocol_code    varchar(32) not null,
  protocol_version varchar(16) not null default '1.0',
  is_sample_data   boolean     not null default false,
  input_payload    jsonb       not null default '{}'::jsonb,
  result_payload   jsonb       not null default '{}'::jsonb,
  cross_links_json jsonb       not null default '{}'::jsonb,
  verdict          varchar(24),
  created_at       timestamptz not null default now(),
  updated_at       timestamptz not null default now(),
  constraint validation_studies_tenant_id_id_key unique (tenant_id, id),
  constraint validation_studies_dossier_fkey
    foreign key (tenant_id, dossier_id) references public.validation_dossiers (tenant_id, id)
    on delete restrict
);

create index idx_validation_studies_dossier
  on public.validation_studies (tenant_id, dossier_id);

select app.enable_tenant_rls('public.validation_studies'::regclass);

-- -----------------------------------------------------------------------------
-- Trigger bảo vệ validation_dossiers:
--   1. Chặn sửa/xóa khi đã LOCKED (trừ reopen với cờ REOPEN_LOCKED_PERIOD)
--   2. Chặn chốt sang LOCKED nếu bất kỳ study nào còn is_sample_data = true
-- -----------------------------------------------------------------------------
create or replace function app.validation_dossiers_guard_lock()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if tg_op in ('UPDATE', 'DELETE') and old.status = 'LOCKED' then
    if tg_op = 'UPDATE'
       and new.status <> 'LOCKED'
       and app.has_flag('REOPEN_LOCKED_PERIOD') then
      return new;
    end if;
    raise exception 'Ho so XNGTSD da khoa bat bien (LOCKED), khong the %', tg_op
      using errcode = '42501';
  end if;

  if tg_op in ('INSERT', 'UPDATE') and new.status = 'LOCKED' then
    if exists (
      select 1
      from public.validation_studies s
      where s.tenant_id = new.tenant_id
        and s.dossier_id = new.id
        and s.is_sample_data = true
    ) then
      raise exception 'Chan chot ho so XNGTSD: van con nghien cuu chua du lieu vi du (is_sample_data = true)'
        using errcode = 'P0001';
    end if;
  end if;

  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger validation_dossiers_guard_lock
  before insert or update or delete on public.validation_dossiers
  for each row execute function app.validation_dossiers_guard_lock();

-- Chặn thêm/sửa/xóa validation_studies khi hồ sơ cha đã LOCKED
create or replace function app.validation_studies_guard_dossier_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_tenant_id  uuid := coalesce(new.tenant_id, old.tenant_id);
  v_dossier_id uuid := coalesce(new.dossier_id, old.dossier_id);
begin
  if exists (
    select 1
    from public.validation_dossiers d
    where d.tenant_id = v_tenant_id
      and d.id = v_dossier_id
      and d.status = 'LOCKED'
  ) then
    raise exception 'Ho so XNGTSD cha da khoa (LOCKED), khong the % nghien cuu', tg_op
      using errcode = '42501';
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
