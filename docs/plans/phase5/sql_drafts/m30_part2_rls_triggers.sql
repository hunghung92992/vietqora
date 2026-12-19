-- VIETQORA M30 draft: RLS, grants and immutable lifecycle guards.

-- Every M30 table is tenant-isolated and cannot be reached by public roles.
do $$
declare
  table_name text;
begin
  foreach table_name in array array[
    'iso2429_evidence_items','personnel_profiles','personnel_dossier_records',
    'satisfaction_surveys','satisfaction_responses','external_referral_labs',
    'inventory_item_regulatory_docs','sample_rejection_logs','critical_value_logs',
    'data_transmission_audit_logs','risk_register_items','custom_quality_indicators',
    'improvement_projects','env_monitoring_logs','safety_equipment_checks'
  ] loop
    execute format('revoke all on public.%I from public, anon, authenticated', table_name);
    execute format('grant select, insert, update on public.%I to vietqora_api', table_name);
    execute format('revoke delete on public.%I from vietqora_api, public, anon, authenticated', table_name);
    execute format('alter table public.%I enable row level security', table_name);
    execute format('alter table public.%I force row level security', table_name);
    execute format('create policy %I on public.%I for select to vietqora_api using (tenant_id = app.current_tenant_id())', table_name || '_tenant_select', table_name);
    execute format('create policy %I on public.%I for insert to vietqora_api with check (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer())', table_name || '_tenant_insert', table_name);
    execute format('create policy %I on public.%I for update to vietqora_api using (tenant_id = app.current_tenant_id() and not app.is_viewer()) with check (tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer())', table_name || '_tenant_update', table_name);
  end loop;
end;
$$;

-- Personnel records: LAB_STAFF sees only own linked profile; leadership/QA/Inspector View see tenant scope.
drop policy if exists personnel_profiles_tenant_select on public.personnel_profiles;
create policy personnel_profiles_tenant_select on public.personnel_profiles
  for select to vietqora_api using (
    tenant_id = app.current_tenant_id()
    and (
      user_id = app.current_user_id()
      or app.current_role() in ('SUPER_ADMIN', 'LAB_ADMIN', 'TRUONG_KHOA', 'QA', 'VIEWER')
    )
  );
drop policy if exists personnel_dossier_records_tenant_select on public.personnel_dossier_records;
create policy personnel_dossier_records_tenant_select on public.personnel_dossier_records
  for select to vietqora_api using (
    tenant_id = app.current_tenant_id()
    and exists (
      select 1 from public.personnel_profiles p
      where p.tenant_id = personnel_dossier_records.tenant_id
        and p.id = personnel_dossier_records.personnel_id
        and (
          p.user_id = app.current_user_id()
          or app.current_role() in ('SUPER_ADMIN', 'LAB_ADMIN', 'TRUONG_KHOA', 'QA', 'VIEWER')
        )
    )
  );

create or replace function app.m30_guard_pinned_evidence()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if tg_op = 'TRUNCATE' then
    raise exception 'M30 evidence cannot be truncated' using errcode = '42501';
  end if;
  if tg_op in ('UPDATE', 'DELETE') and exists (
    select 1 from public.iso2429_cabinets c
    where c.tenant_id = coalesce(old.tenant_id, new.tenant_id)
      and c.id = coalesce(old.cabinet_id, new.cabinet_id)
      and c.status = 'LOCKED'
      and c.pinned_evidence_snapshot_json <> '[]'::jsonb
  ) then
    raise exception 'Pinned ISO 2429 evidence is immutable' using errcode = '42501';
  end if;
  return coalesce(new, old);
end;
$$;
revoke all on function app.m30_guard_pinned_evidence() from public, anon, authenticated, vietqora_api;
create trigger iso2429_evidence_items_guard_pinned
  before update or delete on public.iso2429_evidence_items
  for each row execute function app.m30_guard_pinned_evidence();
create trigger iso2429_evidence_items_guard_truncate
  before truncate on public.iso2429_evidence_items
  for each statement execute function app.m30_guard_pinned_evidence();

create or replace function app.m30_guard_immutable_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if tg_op = 'TRUNCATE' then
    raise exception 'Locked M30 data cannot be truncated' using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    raise exception 'M30 lifecycle data is append-only' using errcode = '42501';
  end if;
  return new;
end;
$$;
revoke all on function app.m30_guard_immutable_locked() from public, anon, authenticated, vietqora_api;
create trigger satisfaction_responses_no_delete
  before delete or truncate on public.satisfaction_responses
  for each statement execute function app.m30_guard_immutable_locked();
create trigger sample_rejection_logs_no_delete
  before delete or truncate on public.sample_rejection_logs
  for each statement execute function app.m30_guard_immutable_locked();
create trigger critical_value_logs_no_delete
  before delete or truncate on public.critical_value_logs
  for each statement execute function app.m30_guard_immutable_locked();
create trigger data_transmission_audit_logs_no_delete
  before delete or truncate on public.data_transmission_audit_logs
  for each statement execute function app.m30_guard_immutable_locked();

-- Existing rows gain the requested retention and lifecycle protections.
revoke delete on public.evidence_files, public.iso2429_cabinets, public.iso2429_evaluations
  from vietqora_api, public, anon, authenticated;
