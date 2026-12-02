-- =============================================================================
-- VIETQORA v3.0-RS — M03: Thiết bị LIS & Kho FEFO 2429-BYT (5 bảng — MOD-014)
-- =============================================================================
-- Bảng:
--   8.  equipment
--   9.  equipment_maintenance_logs
--   10. inventory_items
--   11. inventory_lots
--   12. inv_stock_transactions (bất biến 3 lớp + trigger FEFO)
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 8) equipment (4 nhóm thiết bị & cấu hình LIS)
-- -----------------------------------------------------------------------------
create table public.equipment (
  id                        uuid                 primary key default gen_random_uuid(),
  tenant_id                 uuid                 not null references public.tenants (id) on delete restrict,
  code                      varchar(64)          not null,
  name                      text                 not null,
  department                varchar(64)          not null default 'GENERAL',
  group_type                varchar(32)          not null,
  model                     text                 not null default '',
  serial_number             varchar(128),
  protocol                  varchar(16)          not null default 'NONE',
  connection_config         jsonb                not null default '{"type":"NONE"}'::jsonb,
  lis_driver_profile        jsonb,
  maintenance_interval_days int                  not null default 180,
  last_maintenance_date     date,
  next_calibration_date     date,
  status                    public.device_status not null default 'ACTIVE',
  is_deleted                boolean              not null default false,
  version                   bigint               not null default 1,
  created_at                timestamptz          not null default now(),
  updated_at                timestamptz          not null default now(),
  constraint equipment_tenant_id_id_key unique (tenant_id, id),
  constraint equipment_tenant_code_key unique (tenant_id, code),
  constraint equipment_group_type_check
    check (group_type in ('MAIN_ANALYZER', 'SUPPORT_EQUIPMENT', 'MEASURING_TOOL', 'IT_INFRA')),
  constraint equipment_protocol_check
    check (protocol in ('ASTM_1394', 'HL7_V2', 'RAW_ASCII', 'NONE')),
  constraint equipment_maintenance_interval_check
    check (maintenance_interval_days >= 0)
);

select app.enable_tenant_rls('public.equipment'::regclass);

-- -----------------------------------------------------------------------------
-- 9) equipment_maintenance_logs (Nhật ký bảo trì, hiệu chuẩn, sửa chữa)
-- -----------------------------------------------------------------------------
create table public.equipment_maintenance_logs (
  id               uuid           primary key default gen_random_uuid(),
  tenant_id        uuid           not null references public.tenants (id) on delete restrict,
  equipment_id     uuid           not null,
  log_type         varchar(24)    not null,
  reported_at      timestamptz,
  started_at       timestamptz,
  completed_at     timestamptz,
  downtime_minutes int,
  cost_amount      numeric(14,2),
  performed_by     text,
  notes            text,
  created_by       uuid           references public.users (id) on delete restrict,
  created_at       timestamptz    not null default now(),
  updated_at       timestamptz    not null default now(),
  constraint equipment_maintenance_logs_tenant_id_id_key unique (tenant_id, id),
  constraint equipment_maintenance_logs_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict,
  constraint equipment_maintenance_logs_type_check
    check (log_type in ('MAINTENANCE', 'CALIBRATION', 'REPAIR')),
  constraint equipment_maintenance_logs_downtime_check
    check (downtime_minutes is null or downtime_minutes >= 0),
  constraint equipment_maintenance_logs_cost_check
    check (cost_amount is null or cost_amount >= 0)
);

create index idx_eq_maint_logs_equipment
  on public.equipment_maintenance_logs (tenant_id, equipment_id, created_at desc);

select app.enable_tenant_rls('public.equipment_maintenance_logs'::regclass);

-- -----------------------------------------------------------------------------
-- 10) inventory_items (Danh mục gốc vật tư & hóa chất)
-- -----------------------------------------------------------------------------
create table public.inventory_items (
  id                     uuid          primary key default gen_random_uuid(),
  tenant_id              uuid          not null references public.tenants (id) on delete restrict,
  sku_code               varchar(64)   not null,
  name                   text          not null,
  category               varchar(64)   not null default 'REAGENT',
  unit                   varchar(32)   not null,
  min_stock_qty          numeric(12,2) not null default 0,
  expiry_warn_mode       varchar(16)   not null default 'FIXED_DAYS',
  expiry_warn_value      int           not null default 30,
  default_open_vial_days int,
  is_iqc_material        boolean       not null default false,
  is_active              boolean       not null default true,
  created_at             timestamptz   not null default now(),
  updated_at             timestamptz   not null default now(),
  constraint inventory_items_tenant_id_id_key unique (tenant_id, id),
  constraint inventory_items_tenant_sku_key unique (tenant_id, sku_code),
  constraint inventory_items_min_stock_check
    check (min_stock_qty >= 0),
  constraint inventory_items_expiry_warn_mode_check
    check (expiry_warn_mode in ('FIXED_DAYS', 'LIFESPAN_PCT')),
  constraint inventory_items_expiry_warn_value_check
    check (expiry_warn_value >= 0),
  constraint inventory_items_open_vial_days_check
    check (default_open_vial_days is null or default_open_vial_days > 0)
);

select app.enable_tenant_rls('public.inventory_items'::regclass);

-- -----------------------------------------------------------------------------
-- 11) inventory_lots (Lô kho FEFO & trạng thái nghiệm thu Chương VII 2429-BYT)
-- -----------------------------------------------------------------------------
create table public.inventory_lots (
  id                    uuid          primary key default gen_random_uuid(),
  tenant_id             uuid          not null references public.tenants (id) on delete restrict,
  item_id               uuid          not null,
  item_name             text          not null,
  lot_number            varchar(64)   not null,
  mfg_date              date,
  expiry_date           date          not null,
  open_date             date,
  open_vial_days        int,
  open_expiry_date      date,
  qty_on_hand           numeric(12,2) not null default 0,
  unit_price            numeric(14,2),
  qc_status             varchar(24)   not null default 'PENDING_ACCEPTANCE',
  validation_dossier_id uuid,
  created_at            timestamptz   not null default now(),
  updated_at            timestamptz   not null default now(),
  constraint inventory_lots_tenant_id_id_key unique (tenant_id, id),
  constraint inventory_lots_tenant_item_lot_key unique (tenant_id, item_id, lot_number),
  constraint inventory_lots_item_fkey
    foreign key (tenant_id, item_id) references public.inventory_items (tenant_id, id)
    on delete restrict,
  constraint inventory_lots_qty_check
    check (qty_on_hand >= 0),
  constraint inventory_lots_unit_price_check
    check (unit_price is null or unit_price >= 0),
  constraint inventory_lots_open_vial_days_check
    check (open_vial_days is null or open_vial_days > 0),
  constraint inventory_lots_qc_status_check
    check (qc_status in ('PENDING_ACCEPTANCE', 'ACCEPTED', 'QUARANTINED'))
);

create index idx_inventory_lots_fefo
  on public.inventory_lots (tenant_id, item_id, expiry_date asc)
  where qty_on_hand > 0;

select app.enable_tenant_rls('public.inventory_lots'::regclass);

-- -----------------------------------------------------------------------------
-- 12) inv_stock_transactions (Thẻ kho BYT bất biến 3 lớp + Trigger FEFO)
-- -----------------------------------------------------------------------------
create table public.inv_stock_transactions (
  id                  uuid               primary key default gen_random_uuid(),
  tenant_id           uuid               not null references public.tenants (id) on delete restrict,
  lot_id              uuid               not null,
  tx_type             public.inv_tx_type not null,
  qty_delta           numeric(12,2)      not null,
  balance_after       numeric(12,2)      not null default 0,
  unit_price_snapshot numeric(14,2),
  ref_code            varchar(64),
  actor_id            uuid               not null references public.users (id) on delete restrict,
  reason              text,
  created_at          timestamptz        not null default now(),
  constraint inv_stock_transactions_tenant_id_id_key unique (tenant_id, id),
  constraint inv_stock_transactions_lot_fkey
    foreign key (tenant_id, lot_id) references public.inventory_lots (tenant_id, id)
    on delete restrict,
  constraint inv_stock_transactions_balance_check
    check (balance_after >= 0)
);

create index idx_inv_stock_tx_lot_created
  on public.inv_stock_transactions (tenant_id, lot_id, created_at desc);

-- Bất biến 3 lớp trên inv_stock_transactions
create rule inv_tx_no_update as
  on update to public.inv_stock_transactions do instead nothing;
create rule inv_tx_no_delete as
  on delete to public.inv_stock_transactions do instead nothing;

revoke all on public.inv_stock_transactions from anon, authenticated, public;
revoke update, delete on public.inv_stock_transactions from vietqora_api, anon, authenticated, public;
grant select, insert on public.inv_stock_transactions to vietqora_api;

alter table public.inv_stock_transactions enable row level security;
alter table public.inv_stock_transactions force row level security;

create policy inv_stock_transactions_tenant_select on public.inv_stock_transactions
  for select to vietqora_api
  using (tenant_id = app.current_tenant_id());

create policy inv_stock_transactions_tenant_insert on public.inv_stock_transactions
  for insert to vietqora_api
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and not app.is_viewer()
  );

-- Trigger FEFO & toàn vẹn tồn kho:
--   * Chặn EXPORT lô chưa ACCEPTED (PENDING_ACCEPTANCE / QUARANTINED)
--   * Chặn EXPORT lô đã hết HSD (expiry_date < CURRENT_DATE hoặc open_expiry_date < CURRENT_DATE)
--   * Chặn xuất âm kho (qty_on_hand + qty_delta < 0)
--   * Tự động tính balance_after, cập nhật inventory_lots.qty_on_hand và ngày mở nắp (OPEN_VIAL)
create or replace function app.inv_stock_tx_apply_fefo()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_lot             public.inventory_lots%rowtype;
  v_new_balance     numeric(12,2);
  v_new_open_date   date;
  v_new_open_expiry date;
begin
  select *
    into v_lot
  from public.inventory_lots
  where tenant_id = new.tenant_id
    and id = new.lot_id
  for update;

  if not found then
    raise exception 'Khong tim thay lo kho % thuoc tenant hien tai', new.lot_id
      using errcode = '23503';
  end if;

  if new.tx_type = 'IMPORT' and new.qty_delta <= 0 then
    raise exception 'Giao dich IMPORT phai co qty_delta > 0'
      using errcode = '22023';
  end if;

  if new.tx_type in ('EXPORT', 'DISCARD') and new.qty_delta >= 0 then
    raise exception 'Giao dich % phai co qty_delta < 0', new.tx_type
      using errcode = '22023';
  end if;

  if new.tx_type = 'OPEN_VIAL' and new.qty_delta > 0 then
    raise exception 'Giao dich OPEN_VIAL phai co qty_delta <= 0'
      using errcode = '22023';
  end if;

  if new.tx_type = 'EXPORT' then
    if v_lot.qc_status <> 'ACCEPTED' then
      raise exception 'Chan xuat kho: lo % dang o trang thai % (phai la ACCEPTED)',
        v_lot.lot_number, v_lot.qc_status
        using errcode = 'P0001';
    end if;

    if v_lot.expiry_date < current_date then
      raise exception 'Chan xuat kho: lo % da het han su dung (%)',
        v_lot.lot_number, v_lot.expiry_date
        using errcode = 'P0001';
    end if;

    if v_lot.open_expiry_date is not null and v_lot.open_expiry_date < current_date then
      raise exception 'Chan xuat kho: lo % da het han sau mo nap (%)',
        v_lot.lot_number, v_lot.open_expiry_date
        using errcode = 'P0001';
    end if;
  end if;

  v_new_balance := v_lot.qty_on_hand + new.qty_delta;
  if v_new_balance < 0 then
    raise exception 'Chan xuat am kho: lo % chi con %, yeu cau thay doi %',
      v_lot.lot_number, v_lot.qty_on_hand, new.qty_delta
      using errcode = 'P0001';
  end if;

  v_new_open_date := v_lot.open_date;
  v_new_open_expiry := v_lot.open_expiry_date;
  if new.tx_type = 'OPEN_VIAL' and v_lot.open_date is null then
    v_new_open_date := current_date;
    if v_lot.open_vial_days is not null then
      v_new_open_expiry := least(v_lot.expiry_date, current_date + v_lot.open_vial_days);
    else
      v_new_open_expiry := v_lot.expiry_date;
    end if;
  end if;

  update public.inventory_lots
  set qty_on_hand      = v_new_balance,
      open_date        = v_new_open_date,
      open_expiry_date = v_new_open_expiry,
      updated_at       = now()
  where tenant_id = new.tenant_id
    and id = new.lot_id;

  new.balance_after := v_new_balance;
  if new.unit_price_snapshot is null then
    new.unit_price_snapshot := v_lot.unit_price;
  end if;

  return new;
end;
$$;

create trigger inv_stock_tx_apply_fefo
  before insert on public.inv_stock_transactions
  for each row execute function app.inv_stock_tx_apply_fefo();
