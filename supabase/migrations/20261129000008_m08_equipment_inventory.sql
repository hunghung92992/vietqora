-- =============================================================================
-- VIETQORA — M08: Equipment & inventory (5 bảng)
--   inv_equipment_registry, inv_equipment_maintenance_logs,
--   inv_reagents_consumables, inv_stock_lots, inv_stock_transactions
-- =============================================================================

create table public.inv_equipment_registry (
  id                    uuid primary key default gen_random_uuid(),
  tenant_id             uuid        not null references public.saas_tenants (id) on delete restrict,
  iqc_instrument_id     uuid,
  equipment_code        varchar(64) not null,
  equipment_name        varchar(200) not null,
  manufacturer          varchar(120),
  model                 varchar(120),
  serial_no             varchar(120),
  department            varchar(100),
  status                varchar(24) not null default 'ACTIVE',
  calibration_cycle_days integer,
  next_calibration_date date,
  next_maintenance_date date,
  created_at_utc        timestamptz not null default now(),
  updated_at_utc        timestamptz not null default now(),
  deleted_at            timestamptz,
  constraint inv_equipment_registry_instrument_fkey
    foreign key (tenant_id, iqc_instrument_id)
    references public.iqc_instruments (tenant_id, id) on delete restrict,
  constraint inv_equipment_registry_status_check
    check (status in ('ACTIVE', 'MAINTENANCE', 'BROKEN', 'RETIRED')),
  constraint inv_equipment_registry_cycle_check
    check (calibration_cycle_days is null or calibration_cycle_days > 0),
  constraint inv_equipment_registry_tenant_id_id_key unique (tenant_id, id),
  constraint inv_equipment_registry_code_uk unique (tenant_id, equipment_code)
);

select app.enable_tenant_rls('public.inv_equipment_registry'::regclass);

-- --------------------- inv_equipment_maintenance_logs -----------------------
create table public.inv_equipment_maintenance_logs (
  id               uuid primary key default gen_random_uuid(),
  tenant_id        uuid        not null references public.saas_tenants (id) on delete restrict,
  equipment_id     uuid        not null,
  log_type         varchar(24) not null,
  performed_date   date        not null,
  performed_by     varchar(120),
  result_status    varchar(24),
  next_due_date    date,
  certificate_obj_key text,
  notes            text,
  created_at_utc   timestamptz not null default now(),
  updated_at_utc   timestamptz not null default now(),
  constraint inv_equipment_maintenance_logs_equipment_fkey
    foreign key (tenant_id, equipment_id)
    references public.inv_equipment_registry (tenant_id, id) on delete restrict,
  constraint inv_equipment_maintenance_logs_type_check
    check (log_type in ('CALIBRATION', 'PREVENTIVE', 'REPAIR')),
  constraint inv_equipment_maintenance_logs_tenant_id_id_key unique (tenant_id, id)
);

create index inv_equipment_maintenance_logs_equipment_date_idx
  on public.inv_equipment_maintenance_logs (tenant_id, equipment_id, performed_date desc);

select app.enable_tenant_rls('public.inv_equipment_maintenance_logs'::regclass);

-- ----------------------- inv_reagents_consumables ---------------------------
create table public.inv_reagents_consumables (
  id                uuid primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.saas_tenants (id) on delete restrict,
  item_code         varchar(64) not null,
  item_name         varchar(200) not null,
  category          varchar(24) not null,
  unit              varchar(32) not null,
  storage_condition varchar(100),
  min_stock_qty     numeric(12, 2) not null default 0,
  supplier          varchar(150),
  is_active         boolean     not null default true,
  created_at_utc    timestamptz not null default now(),
  updated_at_utc    timestamptz not null default now(),
  deleted_at        timestamptz,
  constraint inv_reagents_consumables_category_check
    check (category in ('REAGENT', 'CONSUMABLE', 'CALIBRATOR')),
  constraint inv_reagents_consumables_min_stock_check check (min_stock_qty >= 0),
  constraint inv_reagents_consumables_tenant_id_id_key unique (tenant_id, id),
  constraint inv_reagents_consumables_code_uk unique (tenant_id, item_code)
);

select app.enable_tenant_rls('public.inv_reagents_consumables'::regclass);

-- ----------------------------- inv_stock_lots -------------------------------
create table public.inv_stock_lots (
  id                uuid primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.saas_tenants (id) on delete restrict,
  item_id           uuid        not null,
  lot_number        varchar(64) not null,
  qty_on_hand       numeric(12, 2) not null default 0,
  closed_expiry_date date       not null,
  opened_at         date,
  open_expiry_date  date,
  status            varchar(24) not null default 'AVAILABLE',
  created_at_utc    timestamptz not null default now(),
  updated_at_utc    timestamptz not null default now(),
  constraint inv_stock_lots_item_fkey
    foreign key (tenant_id, item_id)
    references public.inv_reagents_consumables (tenant_id, id) on delete restrict,
  constraint inv_stock_lots_qty_check check (qty_on_hand >= 0),
  constraint inv_stock_lots_status_check
    check (status in ('AVAILABLE', 'OPENED', 'EXPIRED', 'DEPLETED')),
  constraint inv_stock_lots_expiry_check
    check (opened_at is null or closed_expiry_date >= opened_at),
  constraint inv_stock_lots_tenant_id_id_key unique (tenant_id, id),
  constraint inv_stock_lots_item_lot_uk unique (tenant_id, item_id, lot_number)
);

create index inv_stock_lots_expiry_idx
  on public.inv_stock_lots (tenant_id, closed_expiry_date)
  where status in ('AVAILABLE', 'OPENED');

select app.enable_tenant_rls('public.inv_stock_lots'::regclass);

-- ------------------------- inv_stock_transactions ---------------------------
create table public.inv_stock_transactions (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  lot_id        uuid        not null,
  tx_type       varchar(16) not null,
  qty_delta     numeric(12, 2) not null,
  reason        text,
  actor_id      uuid        not null references public.iam_users (id) on delete restrict,
  created_at_utc timestamptz not null default now(),
  constraint inv_stock_transactions_lot_fkey
    foreign key (tenant_id, lot_id) references public.inv_stock_lots (tenant_id, id) on delete restrict,
  constraint inv_stock_transactions_type_check
    check (tx_type in ('IN', 'OUT', 'OPEN_VIAL', 'DISCARD', 'ADJUST')),
  constraint inv_stock_transactions_tenant_id_id_key unique (tenant_id, id)
);

create index inv_stock_transactions_lot_time_idx
  on public.inv_stock_transactions (tenant_id, lot_id, created_at_utc desc);

-- Sổ kho bất biến (INSERT-only).
select app.enable_tenant_rls('public.inv_stock_transactions'::regclass, true);

-- Cập nhật tồn kho từ sổ giao dịch (trigger chạy với quyền owner).
create or replace function app.apply_stock_transaction()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  update public.inv_stock_lots
     set qty_on_hand = qty_on_hand + new.qty_delta
   where id = new.lot_id
     and tenant_id = new.tenant_id;

  if not found then
    raise exception 'Lo hang % khong ton tai trong tenant %', new.lot_id, new.tenant_id
      using errcode = '23503';
  end if;

  return new;
end;
$$;

create trigger inv_stock_transactions_apply
  after insert on public.inv_stock_transactions
  for each row execute function app.apply_stock_transaction();
