-- VIETQORA M30 — GATE-P3 regression guards.
begin;
select plan(5);

select ok(
  (select allowed_mime_types @> array['video/mp4','video/webm']::text[]
     from storage.buckets where id = 'vietqora-evidence'),
  'vietqora-evidence cho phép video/mp4 và video/webm'
);

insert into public.tenants(id, code, name, status)
values
  ('17000000-0000-4000-8000-000000000001', 'T17-A', 'M30 Lab A', 'ACTIVE'),
  ('17000000-0000-4000-8000-000000000002', 'T17-B', 'M30 Lab B', 'ACTIVE');
insert into auth.users(instance_id,id,aud,role,email,encrypted_password,email_confirmed_at,
  raw_app_meta_data,raw_user_meta_data,created_at,updated_at,confirmation_token,recovery_token,
  email_change_token_new,email_change)
values ('00000000-0000-0000-0000-000000000017','27000000-0000-4000-8000-000000000001',
  'authenticated','authenticated','m30@vietqora.test','x',now(),'{}','{}',now(),now(),'','','','');
insert into public.users(id,tenant_id,email,employee_code,full_name,role)
values ('27000000-0000-4000-8000-000000000001','17000000-0000-4000-8000-000000000001',
  'm30@vietqora.test','M30','M30 User','LAB_ADMIN');
insert into public.eqa_programs(id,tenant_id,provider_name,program_name,program_code,cycle_year)
values ('37000000-0000-4000-8000-000000000001','17000000-0000-4000-8000-000000000001','M30','M30','M30',2026);

select throws_ok($sql$
  insert into public.eqa_rounds(tenant_id,program_id,program_name,round_code,due_date,phase)
  values ('17000000-0000-4000-8000-000000000001','37000000-0000-4000-8000-000000000001','M30','LOCKED',current_date,'LOCKED')
$sql$, '42501', null, 'INSERT trực tiếp LOCKED bị chặn');
select throws_ok($sql$
  insert into public.eqa_rounds(tenant_id,program_id,program_name,round_code,due_date,phase)
  values ('17000000-0000-4000-8000-000000000001','37000000-0000-4000-8000-000000000001','M30','VOID',current_date,'VOID')
$sql$, '42501', null, 'INSERT trực tiếp VOID bị chặn');
select lives_ok($sql$
  insert into public.eqa_rounds(tenant_id,program_id,program_name,round_code,due_date,phase)
  values ('17000000-0000-4000-8000-000000000001','37000000-0000-4000-8000-000000000001','M30','PHASE-A',current_date,'PHASE_A_SUBMIT')
$sql$, 'INSERT PHASE_A_SUBMIT hợp lệ');

select throws_ok($sql$
  insert into public.auth_mfa_challenges(jti,user_id,tenant_id,secret_hash,expires_at)
  values ('47000000-0000-4000-8000-000000000001','27000000-0000-4000-8000-000000000001',
    '17000000-0000-4000-8000-000000000002','m30',now()+interval '5 minutes')
$sql$, '23503', null, 'MFA challenge chéo tenant bị chặn bởi FK kép');

select * from finish();
rollback;
