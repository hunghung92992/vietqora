-- =============================================================================
-- VIETQORA v3.0-RS — M04: Danh mục XN, Lô QC & Giới hạn Kiểm soát (5 bảng)
-- =============================================================================
-- Bảng (MOD-003-CAT):
--   13. test_catalogs
--   14. qc_lots
--   15. iqc_chains
--   16. iqc_control_limits
--   17. iqc_westgard_configs
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 13) test_catalogs (Danh mục Xét nghiệm: Định lượng / Bán định lượng / Định tính)
-- -----------------------------------------------------------------------------
create table public.test_catalogs (
  id                    uuid             primary key default gen_random_uuid(),
  tenant_id             uuid             not null references public.tenants (id) on delete restrict,
  code                  varchar(32)      not null,
  name                  text             not null,
  department            varchar(64)      not null default 'BIOCHEMISTRY',
  data_type             varchar(16)      not null default 'QUANT',
  unit                  varchar(32),
  tea_percent           double precision,
  ref_range_json        jsonb            not null default '{}'::jsonb,
  semi_quant_scale_json jsonb,
  is_active             boolean          not null default true,
  created_at            timestamptz      not null default now(),
  updated_at            timestamptz      not null default now(),
  constraint test_catalogs_tenant_id_id_key unique (tenant_id, id),
  constraint test_catalogs_tenant_code_key unique (tenant_id, code),
  constraint test_catalogs_data_type_check
    check (data_type in ('QUANT', 'SEMI_QUANT', 'QUAL')),
  constraint test_catalogs_tea_check
    check (tea_percent is null or tea_percent > 0)
);

select app.enable_tenant_rls('public.test_catalogs'::regclass);

-- -----------------------------------------------------------------------------
-- 14) qc_lots (Lô vật liệu nội kiểm QC — liên kết tùy chọn [Từ Kho])
-- -----------------------------------------------------------------------------
create table public.qc_lots (
  id                 uuid        primary key default gen_random_uuid(),
  tenant_id          uuid        not null references public.tenants (id) on delete restrict,
  inventory_lot_id   uuid,
  lot_number         varchar(64) not null,
  name               text        not null,
  department         varchar(64) not null default 'BIOCHEMISTRY',
  manufacturer       text,
  level              varchar(16) not null,
  closed_expiry_date date        not null,
  open_date          date,
  open_expiry_date   date,
  is_active          boolean     not null default true,
  is_deleted         boolean     not null default false,
  version            bigint      not null default 1,
  created_at         timestamptz not null default now(),
  updated_at         timestamptz not null default now(),
  constraint qc_lots_tenant_id_id_key unique (tenant_id, id),
  constraint qc_lots_level_check
    check (level in ('L1', 'L2', 'L3')),
  constraint qc_lots_inventory_lot_fkey
    foreign key (tenant_id, inventory_lot_id) references public.inventory_lots (tenant_id, id)
    on delete restrict
);

create index idx_qc_lots_tenant_dept
  on public.qc_lots (tenant_id, department, is_active);

select app.enable_tenant_rls('public.qc_lots'::regclass);

-- -----------------------------------------------------------------------------
-- 15) iqc_chains (Chuỗi phân tích IQC: Thiết bị x Xét nghiệm x Lô QC x Mức)
-- -----------------------------------------------------------------------------
create table public.iqc_chains (
  id           uuid        primary key default gen_random_uuid(),
  tenant_id    uuid        not null references public.tenants (id) on delete restrict,
  equipment_id uuid        not null,
  test_id      uuid        not null,
  qc_lot_id    uuid        not null,
  level_no     smallint    not null,
  method_name  text,
  is_active    boolean     not null default true,
  is_deleted   boolean     not null default false,
  version      bigint      not null default 1,
  created_at   timestamptz not null default now(),
  updated_at   timestamptz not null default now(),
  constraint iqc_chains_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_chains_level_no_check
    check (level_no between 1 and 3),
  constraint iqc_chains_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict,
  constraint iqc_chains_test_fkey
    foreign key (tenant_id, test_id) references public.test_catalogs (tenant_id, id)
    on delete restrict,
  constraint iqc_chains_qc_lot_fkey
    foreign key (tenant_id, qc_lot_id) references public.qc_lots (tenant_id, id)
    on delete restrict
);

create index idx_iqc_chains_lookup
  on public.iqc_chains (tenant_id, equipment_id, test_id, qc_lot_id, level_no);

select app.enable_tenant_rls('public.iqc_chains'::regclass);

-- -----------------------------------------------------------------------------
-- 16) iqc_control_limits (Lịch sử mốc hiệu lực Mean/SD chuẩn CLSI C24)
-- -----------------------------------------------------------------------------
create table public.iqc_control_limits (
  id               uuid             primary key default gen_random_uuid(),
  tenant_id        uuid             not null references public.tenants (id) on delete restrict,
  chain_id         uuid             not null,
  effective_from   date             not null,
  effective_to     date,
  target_mean      double precision not null,
  target_sd        double precision not null,
  source_type      varchar(32)      not null default 'LAB_ESTABLISHED',
  superseded_by_id uuid,
  created_by       uuid             references public.users (id) on delete restrict,
  created_at       timestamptz      not null default now(),
  updated_at       timestamptz      not null default now(),
  constraint iqc_control_limits_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_control_limits_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id)
    on delete restrict,
  constraint iqc_control_limits_superseded_fkey
    foreign key (tenant_id, superseded_by_id) references public.iqc_control_limits (tenant_id, id)
    on delete restrict,
  constraint iqc_control_limits_sd_check
    check (target_sd > 0),
  constraint iqc_control_limits_date_range_check
    check (effective_to is null or effective_to >= effective_from)
);

create index idx_iqc_control_limits_chain_effective
  on public.iqc_control_limits (tenant_id, chain_id, effective_from desc);

select app.enable_tenant_rls('public.iqc_control_limits'::regclass);

-- -----------------------------------------------------------------------------
-- 17) iqc_westgard_configs (Cấu hình 12 luật Westgard + 7T + Across-Level)
-- -----------------------------------------------------------------------------
create table public.iqc_westgard_configs (
  id                   uuid        primary key default gen_random_uuid(),
  tenant_id            uuid        not null references public.tenants (id) on delete restrict,
  chain_id             uuid        not null,
  rules_json           jsonb       not null default '{}'::jsonb,
  across_level_enabled boolean     not null default true,
  reset_on_lot_change  boolean     not null default true,
  auto_sigma_mode      boolean     not null default false,
  created_at           timestamptz not null default now(),
  updated_at           timestamptz not null default now(),
  constraint iqc_westgard_configs_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_westgard_configs_tenant_chain_key unique (tenant_id, chain_id),
  constraint iqc_westgard_configs_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id)
    on delete restrict
);

select app.enable_tenant_rls('public.iqc_westgard_configs'::regclass);
