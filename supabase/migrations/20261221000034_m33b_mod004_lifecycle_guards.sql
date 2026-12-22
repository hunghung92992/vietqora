-- VIETQORA M33b — MOD-004 lifecycle guards.

-- All new tables are private to the API role, tenant-isolated, and non-deletable.
do $m33$
declare
  table_name text;
begin
  foreach table_name in array array[
    'iso2429_evidence_items', 'personnel_profiles', 'personnel_dossier_records',
    'satisfaction_surveys', 'satisfaction_responses', 'external_referral_labs',
    'inventory_item_regulatory_docs', 'sample_rejection_logs', 'critical_value_logs',
    'data_transmission_audit_logs', 'risk_register_items', 'custom_quality_indicators',
    'improvement_projects', 'env_monitoring_logs', 'safety_equipment_checks'
  ] loop
    execute format('revoke all on public.%I from public, anon, authenticated', table_name);
    execute format('grant select, insert, update on public.%I to vietqora_api', table_name);
    execute format('revoke delete on public.%I from vietqora_api, public, anon, authenticated', table_name);
    execute format('alter table public.%I enable row level security', table_name);
    execute format('alter table public.%I force row level security', table_name);
    execute format('create policy %I on public.%I for select to vietqora_api using (tenant_id = app.current_tenant_id())', table_name || '_tenant_select', table_name);
    execute format('create policy %I on public.%I for insert to vietqora_api with check (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer())', table_name || '_tenant_insert', table_name);
    execute format('create policy %I on public.%I for update to vietqora_api using (tenant_id = app.current_tenant_id() and not app.is_viewer()) with check (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer())', table_name || '_tenant_update', table_name);
    perform app.add_updated_at_trigger(('public.' || table_name)::regclass);
  end loop;
end
$m33$;

-- Cabinet/evaluation DELETE is revoked. evidence_files keeps DELETE for the existing
-- PENDING_UPLOAD cleanup path; a trigger below blocks COMMITTED/locked evidence deletes.
revoke delete on public.iso2429_cabinets, public.iso2429_evaluations
  from vietqora_api, public, anon, authenticated;
grant select, insert, update on public.iso2429_cabinets to vietqora_api;
grant select, insert, update on public.iso2429_evaluations to vietqora_api;

-- Personnel: LAB_STAFF sees only their own linked profile; VIEWER is intentionally denied.
drop policy if exists personnel_profiles_tenant_select on public.personnel_profiles;
create policy personnel_profiles_tenant_select on public.personnel_profiles
  for select to vietqora_api using (
    tenant_id = app.current_tenant_id()
    and not app.is_viewer()
    and (
      (select u.role from public.users u where u.id = app.current_user_id() and (u.tenant_id = app.current_tenant_id() or u.role = 'SUPER_ADMIN')) in ('SUPER_ADMIN', 'LAB_ADMIN', 'TRUONG_KHOA', 'QA')
      or ((select u.role from public.users u where u.id = app.current_user_id() and u.tenant_id = app.current_tenant_id()) = 'LAB_STAFF' and user_id = app.current_user_id())
    )
  );
drop policy if exists personnel_profiles_tenant_insert on public.personnel_profiles;
create policy personnel_profiles_tenant_insert on public.personnel_profiles
  for insert to vietqora_api with check (
    tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer()
    and (select u.role from public.users u where u.id = app.current_user_id() and (u.tenant_id = app.current_tenant_id() or u.role = 'SUPER_ADMIN')) in ('SUPER_ADMIN', 'LAB_ADMIN', 'TRUONG_KHOA', 'QA')
  );
drop policy if exists personnel_profiles_tenant_update on public.personnel_profiles;
create policy personnel_profiles_tenant_update on public.personnel_profiles
  for update to vietqora_api using (
    tenant_id = app.current_tenant_id() and not app.is_viewer()
    and (select u.role from public.users u where u.id = app.current_user_id() and (u.tenant_id = app.current_tenant_id() or u.role = 'SUPER_ADMIN')) in ('SUPER_ADMIN', 'LAB_ADMIN', 'TRUONG_KHOA', 'QA')
  ) with check (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer());

drop policy if exists personnel_dossier_records_tenant_select on public.personnel_dossier_records;
create policy personnel_dossier_records_tenant_select on public.personnel_dossier_records
  for select to vietqora_api using (
    tenant_id = app.current_tenant_id()
    and not app.is_viewer()
    and exists (
      select 1 from public.personnel_profiles p
      where p.tenant_id = personnel_dossier_records.tenant_id
        and p.id = personnel_dossier_records.personnel_id
        and (
          (select u.role from public.users u where u.id = app.current_user_id() and (u.tenant_id = app.current_tenant_id() or u.role = 'SUPER_ADMIN')) in ('SUPER_ADMIN', 'LAB_ADMIN', 'TRUONG_KHOA', 'QA')
          or ((select u.role from public.users u where u.id = app.current_user_id() and u.tenant_id = app.current_tenant_id()) = 'LAB_STAFF' and p.user_id = app.current_user_id())
        )
    )
  );

-- Satisfaction answers are anonymous. Direct SELECT is limited to leadership/QA; the API
-- endpoint must validate respondent_token before INSERT. LAB_STAFF and VIEWER never see rows.
drop policy if exists satisfaction_responses_tenant_select on public.satisfaction_responses;
create policy satisfaction_responses_tenant_select on public.satisfaction_responses
  for select to vietqora_api using (
    tenant_id = app.current_tenant_id()
    and not app.is_viewer()
    and (select u.role from public.users u where u.id = app.current_user_id() and (u.tenant_id = app.current_tenant_id() or u.role = 'SUPER_ADMIN')) in ('SUPER_ADMIN', 'LAB_ADMIN', 'TRUONG_KHOA', 'QA')
  );

-- A committed/pinned evidence row is immutable by the pre-existing M02 trigger. The API
-- removes only PENDING_UPLOAD rows during failed staging cleanup, so DELETE remains granted
-- for that narrow path. This trigger blocks COMMITTED or locked rows at the database boundary.
create or replace function app.m33_guard_pinned_evidence()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $fn$
begin
  if tg_op = 'TRUNCATE' then
    raise exception 'Bằng chứng MOD-004 đã được bảo vệ, không thể TRUNCATE' using errcode = '42501';
  end if;
  if tg_op in ('UPDATE', 'DELETE')
     and exists (
       select 1
       from public.iso2429_cabinets c
       where c.tenant_id = coalesce(old.tenant_id, new.tenant_id)
         and c.id = coalesce(old.cabinet_id, new.cabinet_id)
         and c.status = 'LOCKED'
         and c.pinned_evidence_snapshot_json <> '[]'::jsonb
     ) then
    raise exception 'Bằng chứng đã được ghim trong tủ LOCKED, không thể thay đổi' using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end
$fn$;
revoke all on function app.m33_guard_pinned_evidence() from public, anon, authenticated, vietqora_api;
create trigger iso2429_evidence_items_guard_pinned
  before update or delete on public.iso2429_evidence_items
  for each row execute function app.m33_guard_pinned_evidence();

create or replace function app.m33_guard_pinned_evidence_truncate()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $fn$
begin
  raise exception 'Bằng chứng MOD-004 đã được bảo vệ, không thể TRUNCATE' using errcode = '42501';
end
$fn$;
revoke all on function app.m33_guard_pinned_evidence_truncate() from public, anon, authenticated, vietqora_api;
create trigger iso2429_evidence_items_guard_truncate
  before truncate on public.iso2429_evidence_items
  for each statement execute function app.m33_guard_pinned_evidence_truncate();

create or replace function app.m33_guard_cabinet_snapshot()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $fn$
begin
  if tg_op = 'UPDATE'
     and old.pinned_evidence_snapshot_json is distinct from new.pinned_evidence_snapshot_json
     and not (old.status = 'OPEN' and new.status = 'LOCKED' and old.pinned_evidence_snapshot_json = '[]'::jsonb)
  then
    raise exception 'Snapshot bằng chứng đã ghim là bất biến' using errcode = '42501';
  end if;
  return new;
end
$fn$;
revoke all on function app.m33_guard_cabinet_snapshot() from public, anon, authenticated, vietqora_api;
create trigger iso2429_cabinets_guard_snapshot
  before update on public.iso2429_cabinets
  for each row execute function app.m33_guard_cabinet_snapshot();

create or replace function app.m33_guard_locked_evidence_item()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $fn$
begin
  if tg_op = 'INSERT' and new.evidence_scope <> 'ANNUAL' then
    return new;
  end if;
  if exists (
    select 1 from public.iso2429_cabinets c
    where c.tenant_id = case when tg_op = 'DELETE' then old.tenant_id else new.tenant_id end
      and c.id = case when tg_op = 'DELETE' then old.cabinet_id else new.cabinet_id end
      and c.status = 'LOCKED'
  ) then
    raise exception 'Tủ hồ sơ 2429-BYT đã LOCKED, không thể % bằng chứng' , tg_op using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end
$fn$;
revoke all on function app.m33_guard_locked_evidence_item() from public, anon, authenticated, vietqora_api;
create trigger iso2429_evidence_items_guard_locked
  before insert or update or delete on public.iso2429_evidence_items
  for each row execute function app.m33_guard_locked_evidence_item();

create or replace function app.m33_guard_append_only()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $fn$
begin
  raise exception 'Sổ sự kiện MOD-004 là append-only, không thể %' , tg_op using errcode = '42501';
end
$fn$;
revoke all on function app.m33_guard_append_only() from public, anon, authenticated, vietqora_api;

create or replace function app.m33_guard_append_only_truncate()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $fn$
begin
  raise exception 'Sổ sự kiện MOD-004 là append-only, không thể TRUNCATE' using errcode = '42501';
end
$fn$;
revoke all on function app.m33_guard_append_only_truncate() from public, anon, authenticated, vietqora_api;

do $m33_triggers$
declare
  table_name text;
begin
  foreach table_name in array array['satisfaction_responses', 'sample_rejection_logs', 'critical_value_logs', 'data_transmission_audit_logs'] loop
    execute format('create trigger %I before update or delete on public.%I for each row execute function app.m33_guard_append_only()', table_name || '_append_only', table_name);
    execute format('create trigger %I before truncate on public.%I for each statement execute function app.m33_guard_append_only_truncate()', table_name || '_no_truncate', table_name);
    execute format('revoke update, delete on public.%I from vietqora_api, public, anon, authenticated', table_name);
  end loop;
end
$m33_triggers$;

create or replace function app.m33_guard_evidence_file_delete()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $fn$
begin
  if old.status = 'COMMITTED' or old.is_locked then
    raise exception 'Tệp bằng chứng đã COMMITTED hoặc bị khóa, không thể xóa' using errcode = '42501';
  end if;
  return old;
end
$fn$;
revoke all on function app.m33_guard_evidence_file_delete() from public, anon, authenticated, vietqora_api;
create trigger evidence_files_guard_m33_delete
  before delete on public.evidence_files
  for each row execute function app.m33_guard_evidence_file_delete();

revoke all on function app.m33_guard_pinned_evidence(), app.m33_guard_pinned_evidence_truncate(),
  app.m33_guard_cabinet_snapshot(), app.m33_guard_locked_evidence_item(),
  app.m33_guard_append_only(), app.m33_guard_append_only_truncate()
from public, anon, authenticated, vietqora_api;
