-- =============================================================================
-- VIETQORA v3.0-RS — M21: MOD-013 LIS Bridge Management Tables
-- =============================================================================
-- Extends MOD-013 (LIS Edge Bridge) with 7 management tables.
-- The M12 RLS guard (in M12 migration) already verified 55 tables at M20.
-- This migration adds 7 tables → final count 62.
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 1) lis_edge_agents (Hồ sơ trạm Edge & Ed25519 Device Token)
-- -----------------------------------------------------------------------------
create table public.lis_edge_agents (
  id                    uuid        primary key default gen_random_uuid(),
  tenant_id             uuid        not null references public.tenants (id) on delete restrict,
  device_name           text        not null,
  token_hash            char(64)    not null,                              -- SHA256(token) hex
  token_prefix          char(8)     not null,                             -- first 8 chars of token
  status                varchar(20) not null default 'OFFLINE',           -- OFFLINE/ACTIVE/REVOKED
  last_heartbeat_at     timestamptz,
  daemon_version        varchar(32),
  pending_offline_count int         not null default 0,
  connection_info_json  jsonb       not null default '{}'::jsonb,
  created_at            timestamptz not null default now(),
  updated_at            timestamptz not null default now(),
  constraint lis_edge_agents_tenant_id_id_key unique (tenant_id, id),
  constraint lis_edge_agents_status_check
    check (status in ('OFFLINE', 'ACTIVE', 'REVOKED')),
  constraint lis_edge_agents_token_hash_check
    check (char_length(token_hash) = 64),
  constraint lis_edge_agents_token_prefix_check
    check (char_length(token_prefix) = 8)
);

select app.enable_tenant_rls('public.lis_edge_agents'::regclass);

-- -----------------------------------------------------------------------------
-- 2) lis_channel_mappings (Ánh xạ mã thô từ LIS/Máy → equipment_id/test_id/level_no/unit_multiplier)
-- -----------------------------------------------------------------------------
create table public.lis_channel_mappings (
  id                uuid        primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.tenants (id) on delete restrict,
  source_type       varchar(16) not null,                            -- LIS | ANALYZER
  raw_test_code     varchar(64) not null,
  qc_sample_pattern varchar(128),
  raw_level_code    varchar(32),
  equipment_id      uuid        not null,
  test_id           uuid        not null,
  level_no          smallint    not null,
  unit_multiplier   double precision not null default 1.0,
  is_active         boolean     not null default true,
  created_at        timestamptz not null default now(),
  updated_at        timestamptz not null default now(),
  constraint lis_channel_mappings_tenant_id_id_key unique (tenant_id, id),
  constraint lis_channel_mappings_unique_code unique (tenant_id, equipment_id, raw_test_code),
  constraint lis_channel_mappings_source_type_check
    check (source_type in ('LIS', 'ANALYZER')),
  constraint lis_channel_mappings_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict,
  constraint lis_channel_mappings_test_fkey
    foreign key (tenant_id, test_id) references public.test_catalogs (tenant_id, id)
    on delete restrict
);

select app.enable_tenant_rls('public.lis_channel_mappings'::regclass);

-- -----------------------------------------------------------------------------
-- 3) lis_ingest_batches (Nhật ký lô đẩy dữ liệu idempotent từ Edge → Cloud)
-- -----------------------------------------------------------------------------
create table public.lis_ingest_batches (
  id                uuid        primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.tenants (id) on delete restrict,
  agent_id          uuid        not null references public.lis_edge_agents (id) on delete restrict,
  idempotency_key   uuid        not null,
  status            varchar(20) not null default 'PENDING',          -- PENDING/COMMITTED/FAILED
  points_received   smallint    not null default 0,
  points_staged     smallint    not null default 0,
  points_quarantined smallint    not null default 0,
  received_at       timestamptz not null default now(),
  committed_at      timestamptz,
  failed_reason     text,
  created_at        timestamptz not null default now(),
  updated_at        timestamptz not null default now(),
  constraint lis_ingest_batches_tenant_id_id_key unique (tenant_id, id),
  constraint lis_ingest_batches_tenant_agent_key unique (tenant_id, agent_id, idempotency_key),
  constraint lis_ingest_batches_status_check
    check (status in ('PENDING', 'COMMITTED', 'FAILED'))
);

select app.enable_tenant_rls('public.lis_ingest_batches'::regclass, true);

-- Batch finalization is intentionally SECURITY DEFINER: the table remains
-- INSERT-only to the API role, while this narrow function can update only the
-- tenant-scoped status/count columns after the ingest transaction has staged
-- or quarantined every point.
create or replace function app.commit_lis_ingest_batch(
  p_batch_id uuid,
  p_points_staged smallint,
  p_points_quarantined smallint
)
returns boolean
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  update public.lis_ingest_batches
  set status = 'COMMITTED',
      points_staged = p_points_staged,
      points_quarantined = p_points_quarantined,
      committed_at = now(),
      updated_at = now()
  where id = p_batch_id
    and tenant_id = app.current_tenant_id()
    and status = 'PENDING';
  return found;
end;
$$;
revoke all on function app.commit_lis_ingest_batch(uuid, smallint, smallint)
  from public, anon, authenticated;
grant execute on function app.commit_lis_ingest_batch(uuid, smallint, smallint)
  to vietqora_api;

-- -----------------------------------------------------------------------------
-- 4) lis_quarantine_items (Hàng đợi cách ly bản ghi chưa khớp mapping hoặc sai định dạng)
-- -----------------------------------------------------------------------------
create table public.lis_quarantine_items (
  id                uuid        primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.tenants (id) on delete restrict,
  batch_id          uuid        not null references public.lis_ingest_batches (id) on delete cascade,
  chain_id          uuid,
  source            varchar(16) not null,                            -- LIS_AUTO | ANALYZER_AUTO
  source_message_id uuid        not null,
  measured_at       timestamptz not null,
  value             double precision,
  qual_value        varchar(32),
  reason            varchar(32) not null,                            -- NO_MAPPING | INVALID_FORMAT | PII_DETECTED
  ingested_at       timestamptz not null default now(),
  reprocessed_at    timestamptz,
  created_at        timestamptz not null default now(),
  updated_at        timestamptz not null default now(),
  constraint lis_quarantine_items_tenant_id_id_key unique (tenant_id, id),
  constraint lis_quarantine_items_reason_check
    check (reason in ('NO_MAPPING', 'INVALID_FORMAT', 'PII_DETECTED')),
  constraint lis_quarantine_items_fk_chain
    foreign key (chain_id) references public.iqc_chains (id) on delete set null
);

select app.enable_tenant_rls('public.lis_quarantine_items'::regclass);

-- -----------------------------------------------------------------------------
-- 5) lis_edge_channels (Cấu hình cổng vật lý từng máy XN gắn với trạm)
-- -----------------------------------------------------------------------------
create table public.lis_edge_channels (
  id                 uuid        primary key default gen_random_uuid(),
  tenant_id          uuid        not null references public.tenants (id) on delete restrict,
  agent_id           uuid        not null references public.lis_edge_agents (id) on delete cascade,
  equipment_id       uuid        not null references public.equipment (id) on delete restrict,
  source_type        varchar(16) not null,                            -- LIS | ANALYZER
  channel_type       varchar(16) not null,                            -- SERIAL | TCP_SERVER | TCP_CLIENT | DROP_FOLDER
  enabled            boolean     not null default true,
  transport_config   jsonb       not null default '{}'::jsonb,
  dialect_profile    jsonb       not null default '{}'::jsonb,        -- AnalyzerDialectProfile JSON
  config_version     int         not null default 1,
  created_at         timestamptz not null default now(),
  updated_at         timestamptz not null default now(),
  constraint lis_edge_channels_tenant_id_id_key unique (tenant_id, id),
  constraint lis_edge_channels_type_check
    check (channel_type in ('SERIAL', 'TCP_SERVER', 'TCP_CLIENT', 'DROP_FOLDER')),
  constraint lis_edge_channels_source_type_check
    check (source_type in ('LIS', 'ANALYZER'))
);

select app.enable_tenant_rls('public.lis_edge_channels'::regclass);

-- -----------------------------------------------------------------------------
-- 6) lis_edge_commands (Hàng đợi lệnh điều khiển từ Web xuống Trạm Edge)
-- -----------------------------------------------------------------------------
create table public.lis_edge_commands (
  id               uuid        primary key default gen_random_uuid(),
  tenant_id        uuid        not null references public.tenants (id) on delete restrict,
  agent_id         uuid        not null references public.lis_edge_agents (id) on delete cascade,
  channel_id       uuid        references public.lis_edge_channels (id) on delete set null,
  command_type     varchar(32) not null,                            -- REPLAY_ARCHIVE | TEST_PORT | RELOAD_CONFIG
  payload          jsonb       not null,
  status           varchar(20) not null default 'PENDING',          -- PENDING | DISPATCHED | SUCCEEDED | FAILED
  result_message   text,
  created_by       uuid        references public.users (id) on delete set null,
  created_at       timestamptz not null default now(),
  updated_at       timestamptz not null default now(),
  completed_at     timestamptz,
  constraint lis_edge_commands_tenant_id_id_key unique (tenant_id, id),
  constraint lis_edge_commands_status_check
    check (status in ('PENDING', 'DISPATCHED', 'SUCCEEDED', 'FAILED')),
  constraint lis_edge_commands_command_type_check
    check (command_type in ('REPLAY_ARCHIVE', 'TEST_PORT', 'RELOAD_CONFIG'))
);

select app.enable_tenant_rls('public.lis_edge_commands'::regclass);

-- Revoke DELETE for lis_edge_commands (append-only status transitions, cấm xóa hoàn toàn)
revoke delete on public.lis_edge_commands from vietqora_api;

-- -----------------------------------------------------------------------------
-- 7) lis_edge_archive_entries (Bản sao chỉ mục & khung tin đã lọc Zero-PII)
-- -----------------------------------------------------------------------------
create table public.lis_edge_archive_entries (
  id                 uuid        primary key default gen_random_uuid(),
  tenant_id          uuid        not null references public.tenants (id) on delete restrict,
  agent_id           uuid        not null references public.lis_edge_agents (id) on delete cascade,
  channel_id         uuid        references public.lis_edge_channels (id) on delete set null,
  local_archive_id   varchar(64) not null,                            -- Internal SQLite WAL entry ID
  received_at        timestamptz not null default now(),
  transport_meta     jsonb       not null default '{}'::jsonb,
  scrubbed_payload   bytea       not null,                            -- Zero-PII đã lọc, đã mã hoá
  parse_status       varchar(16) not null default 'CAPTURED',       -- CAPTURED | PARSED | PARSE_FAILED
  sync_status        varchar(16) not null default 'PENDING',        -- PENDING | SYNCED | FAILED
  error_reason       text,
  retention_until    timestamptz,
  created_at         timestamptz not null default now(),
  updated_at         timestamptz not null default now(),
  constraint lis_edge_archive_entries_tenant_id_id_key unique (tenant_id, id),
  constraint lis_edge_archive_entries_local_id_key unique (tenant_id, local_archive_id),
  constraint lis_edge_archive_entries_parse_status_check
    check (parse_status in ('CAPTURED', 'PARSED', 'PARSE_FAILED')),
  constraint lis_edge_archive_entries_sync_status_check
    check (sync_status in ('PENDING', 'SYNCED', 'FAILED'))
);

select app.enable_tenant_rls('public.lis_edge_archive_entries'::regclass);

-- Edge token lookup must not inherit a caller-provided tenant context.  The
-- function returns only the candidate rows for an 8-byte prefix; Rust performs
-- the constant-time SHA-256 comparison and then re-reads the row through RLS.
create or replace function app.lookup_lis_edge_agents_by_token_prefix(p_prefix text)
returns table(agent_id uuid, tenant_id uuid, token_hash text, status text)
language sql
stable
security definer
set search_path = pg_catalog, public
as $$
  select a.id, a.tenant_id, a.token_hash::text, a.status::text
  from public.lis_edge_agents a
  where a.token_prefix = p_prefix
$$;

revoke all on function app.lookup_lis_edge_agents_by_token_prefix(text)
  from public, anon, authenticated;
grant execute on function app.lookup_lis_edge_agents_by_token_prefix(text)
  to vietqora_api;

-- Revoke DELETE for lis_edge_archive_entries (append-only, chỉ cho UPDATE status/retention)
revoke delete on public.lis_edge_archive_entries from vietqora_api;

-- -----------------------------------------------------------------------------
-- 8) Index hỗ trợ hiệu suất
-- -----------------------------------------------------------------------------
create index if not exists lis_ingest_batches_tenant_agent_key_idx
  on public.lis_ingest_batches (tenant_id, agent_id, idempotency_key);

create index if not exists lis_ingest_batches_status_idx
  on public.lis_ingest_batches (tenant_id, status);

create index if not exists lis_quarantine_items_tenant_batch_idx
  on public.lis_quarantine_items (tenant_id, batch_id);

create index if not exists lis_quarantine_items_reason_idx
  on public.lis_quarantine_items (tenant_id, reason);

create index if not exists lis_edge_channels_agent_idx
  on public.lis_edge_channels (tenant_id, agent_id);

create index if not exists lis_edge_commands_agent_status_idx
  on public.lis_edge_commands (tenant_id, agent_id, status);

create index if not exists lis_edge_archive_entries_sync_status_idx
  on public.lis_edge_archive_entries (tenant_id, sync_status, received_at);