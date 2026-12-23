-- VIETQORA M32 — Edge archive Zero-PII and SECURITY DEFINER metadata guards.
begin;
select plan(17);

select is((select count(*)::int from pg_tables where schemaname = 'public'), 89,
  'M34 adds ai_document_chunks (89 public tables)');
select ok(to_regclass('public.lis_edge_archive_entries') is not null,
  'edge archive table exists');
select ok(to_regprocedure('app.lis_edge_archive_zero_pii_guard()') is not null,
  'edge archive Zero-PII trigger function exists');
select ok((select count(*) from pg_trigger where tgname = 'lis_edge_archive_zero_pii_guard') = 1,
  'edge archive Zero-PII trigger exists');

-- Trigger behavior is checked with a synthetic row after resolving the FK dependencies.
insert into public.tenants(id, code, name, status)
values ('19000000-0000-4000-8000-000000000001', 'M32', 'M32 Lab', 'ACTIVE');
insert into public.lis_edge_agents(id, tenant_id, device_name, token_hash, token_prefix)
values ('29000000-0000-4000-8000-000000000001', '19000000-0000-4000-8000-000000000001', 'M32 Edge', repeat('a',64), 'M32EDGE1');

select throws_ok($sql$ insert into public.lis_edge_archive_entries(tenant_id, agent_id, local_archive_id, scrubbed_payload) values ('19000000-0000-4000-8000-000000000001','29000000-0000-4000-8000-000000000001','m32-pid',convert_to('pid|1||BN','UTF8')) $sql$, '23514', null, 'PID segment blocked');
select throws_ok($sql$ insert into public.lis_edge_archive_entries(tenant_id, agent_id, local_archive_id, scrubbed_payload) values ('19000000-0000-4000-8000-000000000001','29000000-0000-4000-8000-000000000001','m32-p',convert_to('  p|1||BN','UTF8')) $sql$, '23514', null, 'framed P segment blocked');
select throws_ok($sql$ insert into public.lis_edge_archive_entries(tenant_id, agent_id, local_archive_id, scrubbed_payload) values ('19000000-0000-4000-8000-000000000001','29000000-0000-4000-8000-000000000001','m32-pd1',convert_to(E'\x021p|1||BN','UTF8')) $sql$, '23514', null, 'control-framed P segment blocked');
select throws_ok($sql$ insert into public.lis_edge_archive_entries(tenant_id, agent_id, local_archive_id, scrubbed_payload) values ('19000000-0000-4000-8000-000000000001','29000000-0000-4000-8000-000000000001','m32-pd1b',convert_to('PD1|1||BN','UTF8')) $sql$, '23514', null, 'PD1 segment blocked');
select throws_ok($sql$ insert into public.lis_edge_archive_entries(tenant_id, agent_id, local_archive_id, scrubbed_payload) values ('19000000-0000-4000-8000-000000000001','29000000-0000-4000-8000-000000000001','m32-nk1',convert_to('NK1|1||BN','UTF8')) $sql$, '23514', null, 'NK1 segment blocked');
select throws_ok($sql$ insert into public.lis_edge_archive_entries(tenant_id, agent_id, local_archive_id, scrubbed_payload) values ('19000000-0000-4000-8000-000000000001','29000000-0000-4000-8000-000000000001','m32-gt1',convert_to('GT1|1||BN','UTF8')) $sql$, '23514', null, 'GT1 segment blocked');
select throws_ok($sql$ insert into public.lis_edge_archive_entries(tenant_id, agent_id, local_archive_id, scrubbed_payload) values ('19000000-0000-4000-8000-000000000001','29000000-0000-4000-8000-000000000001','m32-in1',convert_to('IN1|1||BN','UTF8')) $sql$, '23514', null, 'IN1 segment blocked');
select throws_ok($sql$ insert into public.lis_edge_archive_entries(tenant_id, agent_id, local_archive_id, scrubbed_payload) values ('19000000-0000-4000-8000-000000000001','29000000-0000-4000-8000-000000000001','m32-esc',convert_to(E'\\\\rpid|1||BN','UTF8')) $sql$, '23514', null, 'escaped CR PID blocked');
select lives_ok($sql$ insert into public.lis_edge_archive_entries(tenant_id, agent_id, local_archive_id, scrubbed_payload) values ('19000000-0000-4000-8000-000000000001','29000000-0000-4000-8000-000000000001','m32-clean',convert_to(E'MSH|^~\\&\\rOBX|1|NM|QC-GLU||5.2','UTF8')) $sql$, 'clean QC payload accepted');

select is((select proconfig from pg_proc where oid = 'app.commit_lis_ingest_batch(uuid,smallint,smallint)'::regprocedure), ARRAY['search_path=pg_catalog, public, app']::text[], 'M21 commit function search_path');
select is((select proconfig from pg_proc where oid = 'app.lookup_lis_edge_agents_by_token_prefix(text)'::regprocedure), ARRAY['search_path=pg_catalog, public, app']::text[], 'M21 lookup function search_path');
select is((select count(*)::int from pg_proc where prosecdef and pronamespace = 'app'::regnamespace and proname in ('commit_lis_ingest_batch','lookup_lis_edge_agents_by_token_prefix','lookup_ai_im_bot_tokens_by_token_prefix','touch_ai_im_bot_token_last_used') and proconfig @> array['search_path=pg_catalog, public, app']), 4, 'M21/M26 SECURITY DEFINER search_path hardened');
select ok((select proconfig = ARRAY['search_path=pg_catalog, public, app']::text[] from pg_proc where oid = 'app.lookup_ai_im_bot_tokens_by_token_prefix(text)'::regprocedure), 'M26 lookup function has search_path');

select * from finish();
rollback;
