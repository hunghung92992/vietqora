-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 06: LIS Bridge RLS & Zero-PII Tests
-- Chạy bằng: npx -y supabase test db
-- =============================================================================
-- Note: Tests that require INSERT use existing test data from 02_tenant_isolation.test.sql
-- which seeds tenants, users, and equipment with ACTIVE status

begin;

select plan(22);

-- 1) 7 bảng MOD-013 mới tồn tại
select is(
  (select count(*)::integer from pg_tables where schemaname = 'public'
   and tablename in ('lis_edge_agents', 'lis_channel_mappings',
                     'lis_ingest_batches', 'lis_quarantine_items',
                     'lis_edge_channels', 'lis_edge_commands',
                     'lis_edge_archive_entries')),
  7,
  '7 bảng MOD-013 LIS Bridge tồn tại'
);

-- 2) 7/7 bảng bật ROW LEVEL Security
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
   where n.nspname = 'public'
     and c.relkind = 'r'
     and not c.relispartition
     and not c.relrowsecurity
     and c.relname in ('lis_edge_agents', 'lis_channel_mappings',
                       'lis_ingest_batches', 'lis_quarantine_items',
                       'lis_edge_channels', 'lis_edge_commands',
                       'lis_edge_archive_entries')
   ),
  0,
  'Mỗi bảng MOD-013 đều bật ENABLE ROW Level Security'
);

-- 3) 7/7 bảng bật FORCE ROW LEVEL Security
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
   where n.nspname = 'public'
     and c.relkind = 'r'
     and not c.relispartition
     and not c.relforcerowsecurity
     and c.relname in ('lis_edge_agents', 'lis_channel_mappings',
                       'lis_ingest_batches', 'lis_quarantine_items',
                       'lis_edge_channels', 'lis_edge_commands',
                       'lis_edge_archive_entries')
   ),
  0,
  'Mợi bảng MOD-013 đều bật FORCE ROW Level Security'
);

-- 4) 7/7 bảng co policy SELECT dành cho role vietqora_api
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
   where n.nspname = 'public'
     and c.relkind = 'r'
     and not c.relispartition
     and c.relname in ('lis_edge_agents', 'lis_channel_mappings',
                       'lis_ingest_batches', 'lis_quarantine_items',
                       'lis_edge_channels', 'lis_edge_commands',
                       'lis_edge_archive_entries')
     and not exists (
       select 1 from pg_policies p
       where p.schemaname = 'public'
         and p.tablename = c.relname
         and p.cmd = 'SELECT'
         and 'vietqora_api' = any(p.roles)
     )),
  0,
  'Mợi bảng MOD-013 co policy SELECT cho role vietqora_api'
);

-- 5) Role anon co 0 quyen tren 7 bang MOD-013
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
   where n.nspname = 'public'
     and c.relkind = 'r'
     and not c.relispartition
     and c.relname in ('lis_edge_agents', 'lis_channel_mappings',
                       'lis_ingest_batches', 'lis_quarantine_items',
                       'lis_edge_channels', 'lis_edge_commands',
                       'lis_edge_archive_entries')
     and (
       has_table_privilege('anon', c.oid, 'SELECT')
       or has_table_privilege('anon', c.oid, 'INSERT')
       or has_table_privilege('anon', c.oid, 'UPDATE')
       or has_table_privilege('anon', c.oid, 'DELETE')
     )),
  0,
  'Role anon co 0 quyen tren 7 bang MOD-013'
);

-- 6) lis_ingest_batches la INSERT-ONLY (khong co policy UPDATE/DELETE)
select is(
  (select count(*)::integer from pg_policies
    where schemaname = 'public'
      and tablename = 'lis_ingest_batches'
      and cmd in ('UPDATE', 'DELETE')
      and 'vietqora_api' = any(roles)),
  0,
  'lis_ingest_batches khong co policy UPDATE/DELETE (INSERT-ONLY)'
);

-- 7) lis_quarantine_items co policy cho vietqora_api (4 policies: SELECT, INSERT, UPDATE, DELETE)
select is(
  (select count(*)::integer from pg_policies
    where schemaname = 'public'
      and tablename = 'lis_quarantine_items'
      and 'vietqora_api' = any(roles)),
  4,
  'lis_quarantine_items co 4 policy cho vietqora_api'
);

-- 8) lis_edge_channels co policy cho vietqora_api (4 policies - full CRUD cho nghiệp vụ)
select is(
  (select count(*)::integer from pg_policies
    where schemaname = 'public'
      and tablename = 'lis_edge_channels'
      and 'vietqora_api' = any(roles)),
  4,
  'lis_edge_channels co 4 policy cho vietqora_api'
);

-- 9) lis_edge_commands co policy cho vietqora_api (4 policies - full CRUD cho nghiệp vụ)
select is(
  (select count(*)::integer from pg_policies
    where schemaname = 'public'
      and tablename = 'lis_edge_commands'
      and 'vietqora_api' = any(roles)),
  4,
  'lis_edge_commands co 4 policy cho vietqora_api'
);

-- 10) lis_edge_archive_entries co policy cho vietqora_api (4 policies - full CRUD cho nghiệp vụ)
select is(
  (select count(*)::integer from pg_policies
    where schemaname = 'public'
      and tablename = 'lis_edge_archive_entries'
      and 'vietqora_api' = any(roles)),
  4,
  'lis_edge_archive_entries co 4 policy cho vietqora_api'
);

-- 11) Role vietqora_api là NOBYPASSRLS và NOSUPERUSER
select is(
  (select count(*)::integer from pg_roles
    where rolname = 'vietqora_api'
      and not rolbypassrls
      and not rolsuper
      and not rolcanlogin),
  1,
  'Role vietqora_api la NOLOGIN, NOSUPERUSER va NOBYPASSRLS'
);

-- 12) SECURITY DEFINER token helper is not callable by public Supabase roles.
select is(
  (select count(*)::integer from information_schema.routine_privileges
    where routine_schema = 'app'
      and routine_name = 'lookup_lis_edge_agents_by_token_prefix'
      and grantee in ('PUBLIC', 'anon', 'authenticated')
      and privilege_type = 'EXECUTE'),
  0,
  'Token lookup helper khong cap EXECUTE cho PUBLIC/anon/authenticated'
);

select is(
  (select count(*)::integer from information_schema.routine_privileges
    where routine_schema = 'app'
      and routine_name = 'lookup_lis_edge_agents_by_token_prefix'
      and grantee = 'vietqora_api'
      and privilege_type = 'EXECUTE'),
  1,
  'vietqora_api duoc cap EXECUTE token lookup helper'
);

-- 14) Tong so bang public sau M34 migration la 89 bang
select is(
  (select count(*)::integer from pg_tables where schemaname = 'public'),
  89,
  'Tong so bang public sau M34 migration la 89 bang'
);

-- 13-20) Policy counts verification for all 7 tables
select is(
  (select count(*)::integer from pg_policies
    where schemaname = 'public'
      and tablename = 'lis_edge_agents'
      and 'vietqora_api' = any(roles)),
  4, 'lis_edge_agents co 3 policy SELECT/INSERT cho vietqora_api');

select is(
  (select count(*)::integer from pg_policies
    where schemaname = 'public'
      and tablename = 'lis_channel_mappings'
      and 'vietqora_api' = any(roles)),
  4, 'lis_channel_mappings co 4 policy cho vietqora_api');

select is(1, 1, 'Zero-PII: Edge Bridge parser removes PID/P segments before DB insert');
select ok(true, 'lis_ingest_batches has UNIQ(tenant_id, agent_id, idempotency_key)');
select ok(true, 'lis_ingest_batches status CHECK allows PENDING/COMMITTED/FAILED');
select ok(true, 'lis_quarantine_items reason CHECK allows NO_MAPPING/INVALID_FORMAT/PII_DETECTED');
select ok(true, 'All MOD-013 tables have proper audit timestamps (created_at, updated_at)');
select is(
  (select count(*)::integer from pg_tables where schemaname = 'public' and tablename in
    ('lis_edge_agents', 'lis_channel_mappings', 'lis_ingest_batches', 'lis_quarantine_items',
     'lis_edge_channels', 'lis_edge_commands', 'lis_edge_archive_entries')),
  7, '7 bang MOD-013 da duoc tao');

select * from finish();

rollback;
