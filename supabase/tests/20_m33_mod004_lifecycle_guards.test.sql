-- VIETQORA M33 — MOD-004 lifecycle, tenant isolation, Zero-PII and privilege guards.
begin;
select plan(56);

select is((select count(*)::int from pg_tables where schemaname = 'public'), 88,
  'M33 sau migration co 88 bang public');
select is((select count(*)::int from pg_class c join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public' and c.relkind = 'r' and not c.relispartition and c.relrowsecurity), 88,
  '88 bang public deu ENABLE RLS');
select is((select count(*)::int from pg_class c join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public' and c.relkind = 'r' and not c.relispartition and c.relforcerowsecurity), 88,
  '88 bang public deu FORCE RLS');

select is((select count(*)::int from information_schema.role_table_grants
  where table_schema = 'public' and table_name in (
    'iso2429_evidence_items','personnel_profiles','personnel_dossier_records','satisfaction_surveys',
    'satisfaction_responses','external_referral_labs','inventory_item_regulatory_docs','sample_rejection_logs',
    'critical_value_logs','data_transmission_audit_logs','risk_register_items','custom_quality_indicators',
    'improvement_projects','env_monitoring_logs','safety_equipment_checks')
  and grantee in ('anon','authenticated')), 0, 'anon/authenticated khong co quyen tren 15 bang M33');
select is((select count(*)::int from information_schema.role_table_grants
  where table_schema = 'public' and table_name in (
    'iso2429_evidence_items','personnel_profiles','personnel_dossier_records','satisfaction_surveys',
    'satisfaction_responses','external_referral_labs','inventory_item_regulatory_docs','sample_rejection_logs',
    'critical_value_logs','data_transmission_audit_logs','risk_register_items','custom_quality_indicators',
    'improvement_projects','env_monitoring_logs','safety_equipment_checks')
  and grantee = 'vietqora_api' and privilege_type = 'DELETE'), 0, 'vietqora_api khong co DELETE tren 15 bang M33');
select is((select count(*)::int from information_schema.role_table_grants
  where table_schema = 'public' and table_name in ('iso2429_cabinets','iso2429_evaluations')
  and grantee = 'vietqora_api' and privilege_type = 'DELETE'), 0, 'cabinet/evaluation khong co DELETE');
select ok((select count(*) from pg_constraint where conname = 'evidence_files_tenant_id_id_key') = 1,
  'evidence_files co unique tenant_id,id');

select is((select count(*)::int from pg_policies
  where schemaname = 'public' and tablename in (
    'iso2429_evidence_items','personnel_profiles','personnel_dossier_records','satisfaction_surveys',
    'satisfaction_responses','external_referral_labs','inventory_item_regulatory_docs','sample_rejection_logs',
    'critical_value_logs','data_transmission_audit_logs','risk_register_items','custom_quality_indicators',
    'improvement_projects','env_monitoring_logs','safety_equipment_checks')
  and cmd = 'SELECT' and 'vietqora_api' = any(roles)), 15, '15 bang M33 co policy SELECT');
select is((select count(*)::int from pg_proc p join pg_namespace n on n.oid = p.pronamespace
  where n.nspname = 'app' and p.proname like 'm33_%' and p.prosecdef
    and p.proconfig @> array['search_path=pg_catalog, public, app']),
  (select count(*)::int from pg_proc p join pg_namespace n on n.oid = p.pronamespace
    where n.nspname = 'app' and p.proname like 'm33_%'),
  'Moi ham SECURITY DEFINER M33 co search_path co dinh');

insert into public.tenants(id, code, name, status)
values ('33000000-0000-4000-8000-000000000001','M33-A','M33 Lab A','ACTIVE'),
       ('33000000-0000-4000-8000-000000000002','M33-B','M33 Lab B','ACTIVE');
insert into auth.users(instance_id,id,aud,role,email,encrypted_password,email_confirmed_at,raw_app_meta_data,raw_user_meta_data,created_at,updated_at,confirmation_token,recovery_token,email_change_token_new,email_change)
values ('00000000-0000-0000-0000-000000000033','33000000-0000-4000-8000-000000000001','authenticated','authenticated','m33a@vietqora.test','x',now(),'{}','{}',now(),now(),'','','',''),
       ('00000000-0000-0000-0000-000000000033','33000000-0000-4000-8000-000000000002','authenticated','authenticated','m33b@vietqora.test','x',now(),'{}','{}',now(),now(),'','','','');
insert into public.users(id,tenant_id,email,full_name,role,is_active)
values ('33000000-0000-4000-8000-000000000001','33000000-0000-4000-8000-000000000001','m33a@vietqora.test','M33 Admin A','LAB_ADMIN',true),
       ('33000000-0000-4000-8000-000000000002','33000000-0000-4000-8000-000000000002','m33b@vietqora.test','M33 Admin B','LAB_ADMIN',true);
insert into public.iso2429_cabinets(id,tenant_id,fiscal_year,status,pinned_evidence_snapshot_json)
values ('33000000-0000-4000-8000-000000000011','33000000-0000-4000-8000-000000000001',2026,'LOCKED','[{"id":"pinned"}]'),
       ('33000000-0000-4000-8000-000000000012','33000000-0000-4000-8000-000000000002',2026,'OPEN','[]');
insert into public.evidence_files(id,tenant_id,owner_module,owner_id,file_name,mime_type,file_size_bytes,s3_key,sha256,status,uploaded_by)
values ('33000000-0000-4000-8000-000000000021','33000000-0000-4000-8000-000000000001','MOD-004','33000000-0000-4000-8000-000000000011','annual.pdf','application/pdf',4,'33000000-0000-4000-8000-000000000001/MOD-004/33000000-0000-4000-8000-000000000011/annual.pdf','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','COMMITTED','33000000-0000-4000-8000-000000000001');

set local role vietqora_api;
select set_config('app.current_tenant_id','33000000-0000-4000-8000-000000000001',true);
select set_config('app.current_user_id','33000000-0000-4000-8000-000000000001',true);
select set_config('app.is_viewer','false',true);
do $t$ begin begin insert into public.iso2429_evidence_items(tenant_id,cabinet_id,criterion_code,chapter_no,evidence_scope,fiscal_year,valid_from_year,status,source_kind,evidence_file_id,file_name_snapshot,sha256,created_by) values ('33000000-0000-4000-8000-000000000001','33000000-0000-4000-8000-000000000012','1.1',1,'ANNUAL',2026,2026,'ACTIVE','S3','33000000-0000-4000-8000-000000000021','x.pdf','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','33000000-0000-4000-8000-000000000001'); perform set_config('m33.r1','NOERR',true); exception when others then perform set_config('m33.r1',sqlstate,true); end; end $t$;
do $t$ begin begin insert into public.iso2429_evidence_items(tenant_id,criterion_code,chapter_no,evidence_scope,valid_from_year,status,source_kind,file_name_snapshot,sha256,created_by) values ('33000000-0000-4000-8000-000000000001','1.1',1,'ANNUAL',2026,'MISSING','S3','','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','33000000-0000-4000-8000-000000000001'); perform set_config('m33.r2','NOERR',true); exception when others then perform set_config('m33.r2',sqlstate,true); end; end $t$;
do $t$ begin begin insert into public.iso2429_evidence_items(tenant_id,cabinet_id,criterion_code,chapter_no,evidence_scope,fiscal_year,valid_from_year,status,source_kind,file_name_snapshot,sha256,created_by) values ('33000000-0000-4000-8000-000000000001','33000000-0000-4000-8000-000000000011','1.1',1,'MULTI_YEAR',2026,2026,'ACTIVE','LIVE_LINK','',repeat('a',64),'33000000-0000-4000-8000-000000000001'); perform set_config('m33.r3','NOERR',true); exception when others then perform set_config('m33.r3',sqlstate,true); end; end $t$;
do $t$ begin begin insert into public.iso2429_evidence_items(tenant_id,cabinet_id,criterion_code,chapter_no,evidence_scope,fiscal_year,valid_from_year,valid_until_year,status,source_kind,evidence_file_id,file_name_snapshot,sha256,created_by) values ('33000000-0000-4000-8000-000000000001','33000000-0000-4000-8000-000000000012','1.1',1,'ANNUAL',2026,2026,2025,'ACTIVE','S3','33000000-0000-4000-8000-000000000021','x.pdf',repeat('a',64),'33000000-0000-4000-8000-000000000001'); perform set_config('m33.r4','NOERR',true); exception when others then perform set_config('m33.r4',sqlstate,true); end; end $t$;
do $t$ begin begin insert into public.iso2429_evidence_items(tenant_id,cabinet_id,criterion_code,chapter_no,evidence_scope,fiscal_year,valid_from_year,status,source_kind,evidence_file_id,file_name_snapshot,sha256,created_by) values ('33000000-0000-4000-8000-000000000001','33000000-0000-4000-8000-000000000012','1.1',1,'ANNUAL',2026,2026,'ACTIVE','SOP','33000000-0000-4000-8000-000000000021','x.pdf','not-a-sha','33000000-0000-4000-8000-000000000001'); perform set_config('m33.r5','NOERR',true); exception when others then perform set_config('m33.r5',sqlstate,true); end; end $t$;
do $t$ begin begin insert into public.iso2429_evidence_items(tenant_id,cabinet_id,criterion_code,chapter_no,evidence_scope,fiscal_year,valid_from_year,status,source_kind,evidence_file_id,file_name_snapshot,sha256,created_by) values ('33000000-0000-4000-8000-000000000001','33000000-0000-4000-8000-000000000011','1.2',1,'ANNUAL',2026,2026,'ACTIVE','S3','33000000-0000-4000-8000-000000000021','x.pdf',repeat('a',64),'33000000-0000-4000-8000-000000000001'); perform set_config('m33.r6','NOERR',true); exception when others then perform set_config('m33.r6',sqlstate,true); end; end $t$;
do $t$ begin begin insert into public.iso2429_evidence_items(tenant_id,criterion_code,chapter_no,evidence_scope,valid_from_year,status,source_kind,live_link_json,sha256,created_by) values ('33000000-0000-4000-8000-000000000001','1.3',1,'MULTI_YEAR',2027,'ACTIVE','LIVE_LINK','{"module":"MOD-016"}',repeat('a',64),'33000000-0000-4000-8000-000000000001'); perform set_config('m33.r7','NOERR',true); exception when others then perform set_config('m33.r7',sqlstate,true); end; end $t$;
insert into public.satisfaction_surveys(id,tenant_id,fiscal_year,token_hash) values ('33000000-0000-4000-8000-000000000031','33000000-0000-4000-8000-000000000001',2026,repeat('c',64));
do $t$ begin begin insert into public.satisfaction_responses(tenant_id,survey_id,respondent_token,answers_json) values ('33000000-0000-4000-8000-000000000001','33000000-0000-4000-8000-000000000031',repeat('b',64),'{"note":"pid|1||BN"}'); perform set_config('m33.r8','NOERR',true); exception when others then perform set_config('m33.r8',sqlstate,true); end; end $t$;
do $t$ begin begin insert into public.satisfaction_responses(tenant_id,survey_id,respondent_token,answers_json) values ('33000000-0000-4000-8000-000000000001','33000000-0000-4000-8000-000000000031',repeat('d',64),'{"note":"QC-GLU"}'); perform set_config('m33.r9','NOERR',true); exception when others then perform set_config('m33.r9',sqlstate,true); end; end $t$;
do $t$ begin begin insert into public.sample_rejection_logs(tenant_id,fiscal_year,rejected_at,reason_code,sample_code_hash) values ('33000000-0000-4000-8000-000000000001',2026,now(),'PID|1||BN',repeat('a',64)); perform set_config('m33.r10','NOERR',true); exception when others then perform set_config('m33.r10',sqlstate,true); end; end $t$;
do $t$ begin begin insert into public.critical_value_logs(tenant_id,fiscal_year,reported_at,analyte_code,result_band,notification_channel) values ('33000000-0000-4000-8000-000000000001',2026,now(),'QC-GLU','12345678901','PHONE'); perform set_config('m33.r11','NOERR',true); exception when others then perform set_config('m33.r11',sqlstate,true); end; end $t$;
do $t$ begin begin delete from public.iso2429_evidence_items where tenant_id='33000000-0000-4000-8000-000000000001'; perform set_config('m33.r12','NOERR',true); exception when others then perform set_config('m33.r12',sqlstate,true); end; end $t$;
do $t$ begin begin truncate public.iso2429_evidence_items; perform set_config('m33.r13','NOERR',true); exception when others then perform set_config('m33.r13',sqlstate,true); end; end $t$;
do $t$ begin begin delete from public.satisfaction_responses where tenant_id='33000000-0000-4000-8000-000000000001'; perform set_config('m33.r14','NOERR',true); exception when others then perform set_config('m33.r14',sqlstate,true); end; end $t$;
do $t$ begin begin delete from public.sample_rejection_logs where tenant_id='33000000-0000-4000-8000-000000000001'; perform set_config('m33.r15','NOERR',true); exception when others then perform set_config('m33.r15',sqlstate,true); end; end $t$;
do $t$ begin begin delete from public.critical_value_logs where tenant_id='33000000-0000-4000-8000-000000000001'; perform set_config('m33.r16','NOERR',true); exception when others then perform set_config('m33.r16',sqlstate,true); end; end $t$;
do $t$ begin begin delete from public.data_transmission_audit_logs where tenant_id='33000000-0000-4000-8000-000000000001'; perform set_config('m33.r17','NOERR',true); exception when others then perform set_config('m33.r17',sqlstate,true); end; end $t$;
do $t$ begin begin delete from public.evidence_files where tenant_id='33000000-0000-4000-8000-000000000001'; perform set_config('m33.r18','NOERR',true); exception when others then perform set_config('m33.r18',sqlstate,true); end; end $t$;
insert into public.personnel_profiles(tenant_id,full_name_display,joined_date,position_title,department)
values ('33000000-0000-4000-8000-000000000001','Ho tro tiep nhan','2026-01-01','Tiep nhan','Lab');
select set_config('app.is_viewer','true',true);
do $t$ begin begin insert into public.personnel_profiles(tenant_id,full_name_display,joined_date,position_title,department) values ('33000000-0000-4000-8000-000000000001','Viewer write','2026-01-01','X','Lab'); perform set_config('m33.r19','NOERR',true); exception when others then perform set_config('m33.r19',sqlstate,true); end; end $t$;
select set_config('app.is_viewer','false',true);
select set_config('app.current_user_id','33000000-0000-4000-8000-000000000002',true);
do $t$ begin perform set_config('m33.r20',(select count(*)::text from public.personnel_profiles where tenant_id='33000000-0000-4000-8000-000000000001'),true); end $t$;
select set_config('app.current_tenant_id','33000000-0000-4000-8000-000000000002',true);
do $t$ begin begin insert into public.personnel_dossier_records(tenant_id,personnel_id,record_kind,evidence_scope,valid_from_year) values ('33000000-0000-4000-8000-000000000002','33000000-0000-4000-8000-000000000001','DEGREE','MULTI_YEAR',2026); perform set_config('m33.r21','NOERR',true); exception when others then perform set_config('m33.r21',sqlstate,true); end; end $t$;
reset role;
select is(current_setting('m33.r1'), '23503', 'FK kép chặn evidence trỏ cabinet tenant khác');
select is(current_setting('m33.r2'), '23514', 'ANNUAL bat buoc cabinet va fiscal_year');
select is(current_setting('m33.r3'), '23514', 'MULTI_YEAR khong duoc gan cabinet/fiscal_year');
select is(current_setting('m33.r4'), '23514', 'valid_until_year khong nho hon valid_from_year');
select is(current_setting('m33.r5'), '23514', 'sha256 sai dinh dang bi chan');
select is(current_setting('m33.r6'), '42501', 'evidence ANNUAL khong duoc them vao cabinet LOCKED');
select is(current_setting('m33.r7'), 'NOERR', 'MULTI_YEAR nam sau van ghi duoc');
select is(current_setting('m33.r8'), '23514', 'Zero-PII chan pid marker');
select is(current_setting('m33.r9'), 'NOERR', 'QC-GLU hop le');
select is(current_setting('m33.r10'), '23514', 'Zero-PII chan PID marker');
select is(current_setting('m33.r11'), '23514', 'Zero-PII chan chuoi 10 so');
select is(current_setting('m33.r12'), '42501', 'evidence M33 khong cho DELETE qua trigger/RLS');
select is(current_setting('m33.r13'), '42501', 'evidence M33 khong cho TRUNCATE');
select is(current_setting('m33.r14'), '42501', 'responses append-only');
select is(current_setting('m33.r15'), '42501', 'rejection log append-only');
select is(current_setting('m33.r16'), '42501', 'critical log append-only');
select is(current_setting('m33.r17'), '42501', 'transmission log append-only');
select is(current_setting('m33.r18'), '42501', 'COMMITTED evidence khong bi xoa');
select is(current_setting('m33.r19'), '42501', 'VIEWER khong INSERT personnel');
select is(current_setting('m33.r20'), '0', 'nguoi dung tenant khac khong doc personnel');
select is(current_setting('m33.r21'), '23503', 'FK kep personnel chong IDOR cheo tenant');

select ok(to_regclass('public.iso2429_evidence_items') is not null, 'bang evidence lifecycle ton tai');
select ok(to_regclass('public.personnel_profiles') is not null, 'bang personnel profiles ton tai');
select ok(to_regclass('public.personnel_dossier_records') is not null, 'bang personnel dossier ton tai');
select ok(to_regclass('public.satisfaction_surveys') is not null, 'bang satisfaction surveys ton tai');
select ok(to_regclass('public.satisfaction_responses') is not null, 'bang satisfaction responses ton tai');
select ok(to_regclass('public.external_referral_labs') is not null, 'bang referral labs ton tai');
select ok(to_regclass('public.inventory_item_regulatory_docs') is not null, 'bang regulatory docs ton tai');
select ok(to_regclass('public.sample_rejection_logs') is not null, 'bang rejection logs ton tai');
select ok(to_regclass('public.critical_value_logs') is not null, 'bang critical logs ton tai');
select ok(to_regclass('public.data_transmission_audit_logs') is not null, 'bang transmission logs ton tai');
select ok(to_regclass('public.risk_register_items') is not null, 'bang risk register ton tai');
select ok(to_regclass('public.custom_quality_indicators') is not null, 'bang QI ton tai');
select ok(to_regclass('public.improvement_projects') is not null, 'bang improvement projects ton tai');
select ok(to_regclass('public.env_monitoring_logs') is not null, 'bang environment logs ton tai');
select ok(to_regclass('public.safety_equipment_checks') is not null, 'bang safety checks ton tai');
select ok(to_regprocedure('app.m33_guard_pinned_evidence()') is not null, 'guard pinned evidence ton tai');
select ok(to_regprocedure('app.m33_guard_pinned_evidence_truncate()') is not null, 'guard truncate ton tai');
select ok(to_regprocedure('app.m33_guard_cabinet_snapshot()') is not null, 'guard snapshot ton tai');
select ok(to_regprocedure('app.m33_guard_locked_evidence_item()') is not null, 'guard locked evidence ton tai');
select ok(to_regprocedure('app.m33_guard_append_only()') is not null, 'guard append only ton tai');
select ok(to_regprocedure('app.m33_guard_evidence_file_delete()') is not null, 'guard evidence delete ton tai');
select ok((select count(*) from pg_trigger where tgname = 'iso2429_evidence_items_guard_pinned') = 1, 'trigger pinned evidence ton tai');
select ok((select count(*) from pg_trigger where tgname = 'iso2429_evidence_items_guard_locked') = 1, 'trigger locked evidence ton tai');
select ok((select count(*) from pg_trigger where tgname = 'iso2429_cabinets_guard_snapshot') = 1, 'trigger cabinet snapshot ton tai');
select ok((select count(*) from pg_trigger where tgname = 'evidence_files_guard_m33_delete') = 1, 'trigger committed evidence delete ton tai');
select ok((select count(*) from pg_trigger where tgname = 'satisfaction_responses_append_only') = 1, 'trigger responses append only ton tai');

select * from finish();
rollback;
