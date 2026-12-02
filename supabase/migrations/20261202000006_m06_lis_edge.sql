-- =============================================================================
-- VIETQORA v3.0-RS — M06: Cầu nối LIS & Đồng bộ Ngoại tuyến (4 bảng — MOD-013)
-- =============================================================================
-- Bảng:
--   23. lis_driver_profiles
--   24. lis_device_test_maps
--   25. lis_device_messages   (CHECK Zero-PII chặn P| và PID|)
--   26. edge_sync_states
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 23) lis_driver_profiles (Hồ sơ phân tích giao thức ASTM / HL7 / ASCII)
-- -----------------------------------------------------------------------------
create table public.lis_driver_profiles (
  id                 uuid        primary key default gen_random_uuid(),
  tenant_id          uuid        not null references public.tenants (id) on delete restrict,
  name               text        not null,
  vendor             text,
  protocol           varchar(16) not null,
  parsing_rules_json jsonb       not null default '{}'::jsonb,
  hot_reload_version int         not null default 1,
  created_at         timestamptz not null default now(),
  updated_at         timestamptz not null default now(),
  constraint lis_driver_profiles_tenant_id_id_key unique (tenant_id, id),
  constraint lis_driver_profiles_protocol_check
    check (protocol in ('ASTM_1394', 'HL7_V2', 'RAW_ASCII')),
  constraint lis_driver_profiles_version_check
    check (hot_reload_version >= 1)
);

select app.enable_tenant_rls('public.lis_driver_profiles'::regclass);

-- -----------------------------------------------------------------------------
-- 24) lis_device_test_maps (Ánh xạ mã xét nghiệm LIS -> test_catalogs)
-- -----------------------------------------------------------------------------
create table public.lis_device_test_maps (
  id                uuid             primary key default gen_random_uuid(),
  tenant_id         uuid             not null references public.tenants (id) on delete restrict,
  equipment_id      uuid             not null,
  lis_test_code     varchar(64)      not null,
  test_id           uuid             not null,
  qc_sample_pattern varchar(128),
  conversion_factor double precision not null default 1.0,
  is_active         boolean          not null default true,
  created_at        timestamptz      not null default now(),
  updated_at        timestamptz      not null default now(),
  constraint lis_device_test_maps_tenant_id_id_key unique (tenant_id, id),
  constraint lis_device_test_maps_unique_code unique (tenant_id, equipment_id, lis_test_code),
  constraint lis_device_test_maps_factor_check
    check (conversion_factor > 0),
  constraint lis_device_test_maps_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict,
  constraint lis_device_test_maps_test_fkey
    foreign key (tenant_id, test_id) references public.test_catalogs (tenant_id, id)
    on delete restrict
);

select app.enable_tenant_rls('public.lis_device_test_maps'::regclass);

-- -----------------------------------------------------------------------------
-- 25) lis_device_messages (Khung tin LIS — cưỡng chế Zero-PII tuyệt đối)
-- -----------------------------------------------------------------------------
create table public.lis_device_messages (
  id             uuid        primary key default gen_random_uuid(),
  tenant_id      uuid        not null references public.tenants (id) on delete restrict,
  equipment_id   uuid        not null,
  raw_payload    text        not null,
  parse_status   varchar(16) not null default 'PARSED',
  unmapped_code  varchar(64),
  ingested_at    timestamptz not null default now(),
  reprocessed_at timestamptz,
  created_at     timestamptz not null default now(),
  updated_at     timestamptz not null default now(),
  constraint lis_device_messages_tenant_id_id_key unique (tenant_id, id),
  constraint lis_device_messages_status_check
    check (parse_status in ('PARSED', 'UNMAPPED', 'ERROR')),
  -- Zero-PII tuyệt đối: cấm mọi phân đoạn ASTM P| hoặc HL7 PID|
  constraint lis_device_messages_zero_pii_check
    check (
      raw_payload !~ E'(^|[\r\n])P\\|'
      and raw_payload !~ E'(^|[\r\n]|\\|)PID\\|'
    ),
  constraint lis_device_messages_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict
);

create index idx_lis_messages_unmapped
  on public.lis_device_messages (tenant_id, parse_status, ingested_at desc);

select app.enable_tenant_rls('public.lis_device_messages'::regclass);

-- -----------------------------------------------------------------------------
-- 26) edge_sync_states (Trạng thái vietqora-edge-bridge & Ed25519 Device Token)
-- -----------------------------------------------------------------------------
create table public.edge_sync_states (
  id                    uuid        primary key default gen_random_uuid(),
  tenant_id             uuid        not null references public.tenants (id) on delete restrict,
  device_name           text        not null,
  public_key_ed25519    text        not null,
  token_revoked_at      timestamptz,
  last_heartbeat_at     timestamptz,
  last_push_at          timestamptz,
  last_pull_watermark   bigint      not null default 0,
  pending_offline_count int         not null default 0,
  created_at            timestamptz not null default now(),
  updated_at            timestamptz not null default now(),
  constraint edge_sync_states_tenant_id_id_key unique (tenant_id, id),
  constraint edge_sync_states_pending_check
    check (pending_offline_count >= 0)
);

select app.enable_tenant_rls('public.edge_sync_states'::regclass);
