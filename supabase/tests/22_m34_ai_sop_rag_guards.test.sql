-- VIETQORA pgTAP — M34 pgvector SOP RAG guards (metadata + behavioral RLS/trigger/Zero-PII).
begin;
select plan(17);

select has_table('public', 'ai_document_chunks', 'M34: bảng chunk SOP tồn tại');
select has_column('public', 'ai_document_chunks', 'embedding', 'M34: chunk có vector embedding');
select ok(
  exists(select 1 from pg_indexes where schemaname='public' and tablename='ai_document_chunks' and indexname='ai_document_chunks_embedding_hnsw'),
  'M34: có HNSW cosine index');
select ok(
  exists(select 1 from pg_indexes where schemaname='public' and tablename='ai_document_chunks' and indexname='ai_document_chunks_content_trgm'),
  'M34: có GIN trigram index');
select is((select count(*)::int from pg_tables where schemaname = 'public'), 89,
  'M34: schema public tăng lên 89 bảng');
select is((select relrowsecurity from pg_class where oid = 'public.ai_document_chunks'::regclass), true,
  'M34: ENABLE RLS');
select is((select relforcerowsecurity from pg_class where oid = 'public.ai_document_chunks'::regclass), true,
  'M34: FORCE RLS');
select ok(
  exists(select 1 from pg_policies where schemaname='public' and tablename='ai_document_chunks'
    and policyname='ai_document_chunks_active_select'
    and qual like '%sop_documents%'
    and qual ~ 'status.*ACTIVE'),
  'M34: active-only select policy và source ACTIVE coupling tồn tại');
select is(
  (select count(*)::int from information_schema.role_table_grants
    where table_schema='public' and table_name='ai_document_chunks'
      and grantee='vietqora_api' and privilege_type='DELETE'),
  0,
  'M34: vietqora_api không có quyền DELETE');

-- Seed isolated fixtures for behavioral RLS + Obsolete Lock + Zero-PII checks
insert into public.tenants(id, code, name, status) values
  ('34000000-0000-4000-8000-000000000001', 'M34-A', 'M34 Lab A', 'ACTIVE'),
  ('34000000-0000-4000-8000-000000000002', 'M34-B', 'M34 Lab B', 'ACTIVE');

insert into public.sop_documents(id, tenant_id, doc_code, title, category, version, status, s3_key, sha256) values
  ('34000000-0000-4000-8000-000000000101', '34000000-0000-4000-8000-000000000001', 'SOP-M34-DRAFT', 'SOP Nhap', 'SOP', '1.0', 'DRAFT', 'tenants/34000000-0000-4000-8000-000000000001/documents/draft.pdf', repeat('a', 64)),
  ('34000000-0000-4000-8000-000000000102', '34000000-0000-4000-8000-000000000001', 'SOP-M34-ACT', 'SOP Hieu luc', 'SOP', '1.0', 'ACTIVE', 'tenants/34000000-0000-4000-8000-000000000001/documents/active.pdf', repeat('b', 64));

-- 10) RLS blocks INSERT for DRAFT SOP
select throws_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '34000000-0000-4000-8000-000000000001', true);
  select set_config('app.current_role', 'LAB_ADMIN', true);
  insert into public.ai_document_chunks(
    tenant_id, sop_document_id, doc_status_cache, doc_code, doc_version, chunk_index, content, embedding, source_sha256
  ) values (
    '34000000-0000-4000-8000-000000000001', '34000000-0000-4000-8000-000000000101',
    'ACTIVE', 'SOP-M34-DRAFT', '1.0', 0, 'Noi dung nhap',
    ('[' || array_to_string(array_fill(0.01::real, array[768]), ',') || ']')::extensions.vector,
    repeat('a', 64)
  );
$$, '42501', null, 'M34: RLS chặn INSERT chunk cho SOP DRAFT');

-- 11) RLS allows LAB_ADMIN INSERT for ACTIVE SOP
select lives_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '34000000-0000-4000-8000-000000000001', true);
  select set_config('app.current_role', 'LAB_ADMIN', true);
  insert into public.ai_document_chunks(
    tenant_id, sop_document_id, doc_status_cache, doc_code, doc_version, page_no, chunk_index, content, embedding, source_sha256
  ) values (
    '34000000-0000-4000-8000-000000000001', '34000000-0000-4000-8000-000000000102',
    'ACTIVE', 'SOP-M34-ACT', '1.0', 1, 0, 'Quy trinh kiem tra noi kiem Westgard 1-3s',
    ('[' || array_to_string(array_fill(0.02::real, array[768]), ',') || ']')::extensions.vector,
    repeat('b', 64)
  );
  reset role;
$$, 'M34: LAB_ADMIN chèn chunk cho SOP ACTIVE thành công');

-- 12) Zero-PII blocks HL7 PID|
select throws_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '34000000-0000-4000-8000-000000000001', true);
  select set_config('app.current_role', 'LAB_ADMIN', true);
  insert into public.ai_document_chunks(
    tenant_id, sop_document_id, doc_status_cache, doc_code, doc_version, chunk_index, content, embedding, source_sha256
  ) values (
    '34000000-0000-4000-8000-000000000001', '34000000-0000-4000-8000-000000000102',
    'ACTIVE', 'SOP-M34-ACT', '1.0', 1, 'PID|1|BN001|Nguyen Van A',
    ('[' || array_to_string(array_fill(0.02::real, array[768]), ',') || ']')::extensions.vector,
    repeat('b', 64)
  );
$$, '23514', null, 'M34: Zero-PII CHECK chặn HL7 PID| trong chunk');

-- 13) Zero-PII blocks 10+ digit CCCD/phone
select throws_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '34000000-0000-4000-8000-000000000001', true);
  select set_config('app.current_role', 'LAB_ADMIN', true);
  insert into public.ai_document_chunks(
    tenant_id, sop_document_id, doc_status_cache, doc_code, doc_version, chunk_index, content, embedding, source_sha256
  ) values (
    '34000000-0000-4000-8000-000000000001', '34000000-0000-4000-8000-000000000102',
    'ACTIVE', 'SOP-M34-ACT', '1.0', 2, 'CCCD 079099123456 khong duoc luu',
    ('[' || array_to_string(array_fill(0.02::real, array[768]), ',') || ']')::extensions.vector,
    repeat('b', 64)
  );
$$, '23514', null, 'M34: Zero-PII CHECK chặn chuỗi >=10 chữ số trong chunk');

-- 14) VIEWER same tenant can SELECT ACTIVE chunk under vietqora_api
select lives_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '34000000-0000-4000-8000-000000000001', true);
  select set_config('app.is_viewer', 'true', true);
  do $d$
  declare v_cnt int;
  begin
    select count(*) into v_cnt from public.ai_document_chunks
     where sop_document_id = '34000000-0000-4000-8000-000000000102';
    if v_cnt <> 1 then
      raise exception 'VIEWER expected 1 ACTIVE chunk, got %', v_cnt;
    end if;
  end $d$;
  reset role;
$$, 'M34: VIEWER cùng tenant đọc được chunk ACTIVE qua RLS');

-- 15) VIEWER blocked from INSERT
select throws_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '34000000-0000-4000-8000-000000000001', true);
  select set_config('app.is_viewer', 'true', true);
  insert into public.ai_document_chunks(
    tenant_id, sop_document_id, doc_status_cache, doc_code, doc_version, chunk_index, content, embedding, source_sha256
  ) values (
    '34000000-0000-4000-8000-000000000001', '34000000-0000-4000-8000-000000000102',
    'ACTIVE', 'SOP-M34-ACT', '1.0', 3, 'Viewer khong duoc ghi',
    ('[' || array_to_string(array_fill(0.02::real, array[768]), ',') || ']')::extensions.vector,
    repeat('b', 64)
  );
$$, '42501', null, 'M34: RLS chặn VIEWER INSERT vào ai_document_chunks');

-- 16) Cross-tenant isolation under vietqora_api
select lives_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '34000000-0000-4000-8000-000000000002', true);
  select set_config('app.current_role', 'LAB_ADMIN', true);
  do $d$
  declare v_cnt int;
  begin
    select count(*) into v_cnt from public.ai_document_chunks;
    if v_cnt <> 0 then
      raise exception 'Cross-tenant leak detected: % rows', v_cnt;
    end if;
  end $d$;
  reset role;
$$, 'M34: Tenant B không thể đọc chunk của Tenant A qua RLS');

-- 17) Immediate Obsolete Lock trigger hides chunks immediately when SOP turns OBSOLETE
update public.sop_documents set status = 'OBSOLETE' where id = '34000000-0000-4000-8000-000000000102';
select lives_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '34000000-0000-4000-8000-000000000001', true);
  select set_config('app.current_role', 'LAB_ADMIN', true);
  do $d$
  declare v_cnt int;
  begin
    select count(*) into v_cnt from public.ai_document_chunks
     where sop_document_id = '34000000-0000-4000-8000-000000000102';
    if v_cnt <> 0 then
      raise exception 'Obsolete SOP chunk still visible: % rows', v_cnt;
    end if;
  end $d$;
  reset role;
$$, 'M34: Trigger sop_documents_ai_obsolete_lock lập tức ẩn chunk khi SOP chuyển OBSOLETE');

select * from finish();
rollback;
