-- =============================================================================
-- VIETQORA v3.0-RS — M12: Tự kiểm chứng toàn vẹn Schema, 43 bảng RLS & Rules
-- =============================================================================
-- Chốt chặn cuối cùng trong chuỗi migration: nếu bất kỳ điều kiện nào sai,
-- `npx supabase db reset` PHẢI dừng ngay lập tức:
--   1. Schema `public` có đúng 43 bảng chuẩn v3.0-RS.
--   2. 43/43 bảng bật ENABLE ROW LEVEL SECURITY và FORCE ROW LEVEL SECURITY.
--   3. 43/43 bảng có policy cho `vietqora_api` và có ít nhất 1 policy SELECT.
--   4. Tồn tại đầy đủ 4 CREATE RULE bất biến trên `audit_logs` và `inv_stock_transactions`.
--   5. `anon` và `authenticated` có 0 quyền truy cập trực tiếp trên 43 bảng `public`.
--   6. Role `vietqora_api` không có `BYPASSRLS` và không phải `SUPERUSER`.
-- =============================================================================

do $$
declare
  v_expected_tables constant text[] := array[
    'alerts',
    'audit_logs',
    'auth_sessions_log',
    'calendar_events',
    'capa_actions',
    'capa_tickets',
    'document_acknowledgements',
    'edge_sync_states',
    'eqa_programs',
    'eqa_results',
    'eqa_rounds',
    'equipment',
    'equipment_maintenance_logs',
    'evidence_files',
    'inv_stock_transactions',
    'inventory_items',
    'inventory_lots',
    'iqc_chains',
    'iqc_control_limits',
    'iqc_month_locks',
    'iqc_runs',
    'iqc_schedules',
    'iqc_sigma_snapshots',
    'iqc_violations',
    'iqc_westgard_configs',
    'iso2429_cabinets',
    'iso2429_evaluations',
    'knowledge_items',
    'knowledge_practice_logs',
    'lis_device_messages',
    'lis_device_test_maps',
    'lis_driver_profiles',
    'qc_lots',
    'saved_reports',
    'shift_handovers',
    'sop_documents',
    'super_lab_sessions',
    'tenants',
    'test_catalogs',
    'user_menu_settings',
    'users',
    'validation_dossiers',
    'validation_studies'
  ];
  v_actual_tables text[];
  v_total         integer;
  v_offenders     text;
  v_rule_count    integer;
  v_api_bypass    boolean;
  v_api_super     boolean;
begin
  -- 1) Kiểm tra chính xác 43 bảng và khớp danh mục chuẩn
  select array_agg(c.relname::text order by c.relname::text), count(*)::integer
    into v_actual_tables, v_total
  from pg_class c
  join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public'
    and c.relkind = 'r'
    and not c.relispartition;

  if v_total <> 43 then
    raise exception
      'VIETQORA M12 guard: public co % bang, chuan v3.0-RS phai dung 43 bang',
      v_total
      using errcode = 'P0001';
  end if;

  if v_actual_tables <> v_expected_tables then
    raise exception
      'VIETQORA M12 guard: danh sach 43 bang trong public khong khop chuan v3.0-RS'
      using errcode = 'P0001';
  end if;

  -- 2) 43/43 bảng bật ENABLE + FORCE RLS
  select string_agg(c.relname::text, ', ' order by c.relname)
    into v_offenders
  from pg_class c
  join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public'
    and c.relkind = 'r'
    and not c.relispartition
    and (not c.relrowsecurity or not c.relforcerowsecurity);

  if v_offenders is not null then
    raise exception
      'VIETQORA M12 guard: bang chua bat/force RLS: %',
      v_offenders
      using errcode = 'P0001';
  end if;

  -- 3) 43/43 bảng có policy cho vietqora_api và có policy SELECT
  select string_agg(c.relname::text, ', ' order by c.relname)
    into v_offenders
  from pg_class c
  join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public'
    and c.relkind = 'r'
    and not c.relispartition
    and not exists (
      select 1
      from pg_policies p
      where p.schemaname = 'public'
        and p.tablename = c.relname
        and p.cmd = 'SELECT'
        and 'vietqora_api' = any(p.roles)
    );

  if v_offenders is not null then
    raise exception
      'VIETQORA M12 guard: bang thieu policy SELECT cho vietqora_api: %',
      v_offenders
      using errcode = 'P0001';
  end if;

  -- 4) Đủ 4 RULE bất biến trên audit_logs và inv_stock_transactions
  select count(*)::integer
    into v_rule_count
  from pg_rules r
  where r.schemaname = 'public'
    and (
      (r.tablename = 'audit_logs' and r.rulename in ('audit_logs_no_update', 'audit_logs_no_delete'))
      or (r.tablename = 'inv_stock_transactions' and r.rulename in ('inv_tx_no_update', 'inv_tx_no_delete'))
    );

  if v_rule_count <> 4 then
    raise exception
      'VIETQORA M12 guard: thieu CREATE RULE bat bien (tim thay %/4)',
      v_rule_count
      using errcode = 'P0001';
  end if;

  -- 5) anon & authenticated có 0 quyền trực tiếp trên toàn bộ 43 bảng public
  select string_agg(c.relname::text, ', ' order by c.relname)
    into v_offenders
  from pg_class c
  join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public'
    and c.relkind = 'r'
    and not c.relispartition
    and (
      has_table_privilege('anon', c.oid, 'SELECT')
      or has_table_privilege('anon', c.oid, 'INSERT')
      or has_table_privilege('anon', c.oid, 'UPDATE')
      or has_table_privilege('anon', c.oid, 'DELETE')
      or has_table_privilege('authenticated', c.oid, 'SELECT')
      or has_table_privilege('authenticated', c.oid, 'INSERT')
      or has_table_privilege('authenticated', c.oid, 'UPDATE')
      or has_table_privilege('authenticated', c.oid, 'DELETE')
    );

  if v_offenders is not null then
    raise exception
      'VIETQORA M12 guard: anon/authenticated van con quyen tren bang: %',
      v_offenders
      using errcode = 'P0001';
  end if;

  -- 6) Role vietqora_api bắt buộc NOBYPASSRLS & NOSUPERUSER
  select rolbypassrls, rolsuper
    into v_api_bypass, v_api_super
  from pg_roles
  where rolname = 'vietqora_api';

  if v_api_bypass is distinct from false or v_api_super is distinct from false then
    raise exception
      'VIETQORA M12 guard: role vietqora_api phai la NOBYPASSRLS va NOSUPERUSER'
      using errcode = 'P0001';
  end if;

  raise notice 'VIETQORA M12 guard OK: % bang public, 43/43 FORCE RLS, 4/4 RULE bat bien, anon/authenticated bi khoa.', v_total;
end;
$$;

comment on schema public is
  'VIETQORA v3.0-RS — 43 bang nghiep vu, 43/43 FORCE RLS, 4 RULE bat bien, khoa anon/authenticated (M12 guard).';
