-- =============================================================================
-- VIETQORA — M09: LIS bridge & Edge sync (3 bảng)
--   lis_device_messages, lis_device_test_maps, edge_sync_states
-- =============================================================================

create table public.lis_device_messages (
  id               uuid primary key default gen_random_uuid(),
  tenant_id        uuid        not null references public.saas_tenants (id) on delete restrict,
  instrument_id    uuid        not null,
  edge_node_id     varchar(64),
  protocol         varchar(16) not null,
  raw_payload      text        not null,
  payload_checksum char(64),
  parse_status     varchar(24) not null default 'PENDING',
  error_detail     text,
  received_at_utc  timestamptz not null default now(),
  created_at_utc   timestamptz not null default now(),
  updated_at_utc   timestamptz not null default now(),
  constraint lis_device_messages_instrument_fkey
    foreign key (tenant_id, instrument_id)
    references public.iqc_instruments (tenant_id, id) on delete restrict,
  constraint lis_device_messages_protocol_check
    check (protocol in ('ASTM', 'HL7')),
  constraint lis_device_messages_parse_status_check
    check (parse_status in ('PENDING', 'PROCESSED', 'UNMAPPED', 'REJECTED_PII', 'ERROR')),
  -- NFR-015: tuyệt đối không lưu phân đoạn P/PID của bệnh nhân.
  constraint lis_device_messages_no_pii_check
    check (
      position(chr(13) || 'P|' in raw_payload) = 0
      and position('PID|' in raw_payload) = 0
    ),
  constraint lis_device_messages_checksum_check
    check (payload_checksum is null or char_length(payload_checksum) = 64),
  constraint lis_device_messages_tenant_id_id_key unique (tenant_id, id)
);

create unique index lis_device_messages_dedup_uk
  on public.lis_device_messages (instrument_id, payload_checksum, received_at_utc);

select app.enable_tenant_rls('public.lis_device_messages'::regclass);

-- ------------------------- lis_device_test_maps -----------------------------
create table public.lis_device_test_maps (
  id               uuid primary key default gen_random_uuid(),
  tenant_id        uuid        not null references public.saas_tenants (id) on delete restrict,
  instrument_id    uuid        not null,
  device_test_code varchar(64) not null,
  qc_sample_code   varchar(64) not null,
  chain_id         uuid        not null,
  level_no         smallint    not null,
  unit_factor      double precision not null default 1.0,
  is_active        boolean     not null default true,
  created_at_utc   timestamptz not null default now(),
  updated_at_utc   timestamptz not null default now(),
  constraint lis_device_test_maps_instrument_fkey
    foreign key (tenant_id, instrument_id)
    references public.iqc_instruments (tenant_id, id) on delete restrict,
  constraint lis_device_test_maps_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id) on delete restrict,
  constraint lis_device_test_maps_level_check check (level_no between 1 and 3),
  constraint lis_device_test_maps_factor_check check (unit_factor > 0),
  constraint lis_device_test_maps_tenant_id_id_key unique (tenant_id, id),
  constraint lis_device_test_maps_identity_uk
    unique (instrument_id, device_test_code, qc_sample_code)
);

select app.enable_tenant_rls('public.lis_device_test_maps'::regclass);

-- ----------------------------- edge_sync_states -----------------------------
create table public.edge_sync_states (
  id                uuid primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.saas_tenants (id) on delete restrict,
  client_node_id    varchar(64) not null,
  table_name        varchar(64) not null,
  last_pull_utc     timestamptz not null,
  last_push_utc     timestamptz,
  device_token_hash char(64),
  status            varchar(16) not null default 'ACTIVE',
  created_at_utc    timestamptz not null default now(),
  updated_at_utc    timestamptz not null default now(),
  constraint edge_sync_states_token_hash_check
    check (device_token_hash is null or char_length(device_token_hash) = 64),
  constraint edge_sync_states_status_check
    check (status in ('ACTIVE', 'PAUSED', 'REVOKED')),
  constraint edge_sync_states_tenant_id_id_key unique (tenant_id, id),
  constraint edge_sync_states_node_table_uk unique (tenant_id, client_node_id, table_name)
);

select app.enable_tenant_rls('public.edge_sync_states'::regclass);
