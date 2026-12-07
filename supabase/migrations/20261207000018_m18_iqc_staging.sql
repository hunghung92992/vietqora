-- M18: Kho kết quả nội kiểm đã đối chiếu do MOD-013 tiếp nhận.
-- Hợp đồng MOD-013: sau khi xác thực thiết bị, lọc Zero-PII và đối chiếu
-- máy/XN/lô/mức, ghi bản tin PARSED và cả lượt 1–3 mức trong một TenantTx.
-- Dùng batch_id ổn định theo lượt nguồn để lần truyền lại không mở lượt mới.
create table public.iqc_staged_points (
  tenant_id uuid not null,
  batch_id uuid not null,
  chain_id uuid not null,
  source varchar(16) not null check (source in ('LIS_AUTO', 'ANALYZER_AUTO')),
  source_message_id uuid not null,
  measured_at timestamptz not null,
  value double precision,
  qual_value varchar(32),
  received_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  approved_run_id uuid,
  primary key (tenant_id, batch_id, chain_id),
  unique (tenant_id, approved_run_id),
  foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id),
  foreign key (tenant_id, source_message_id) references public.lis_device_messages (tenant_id, id),
  foreign key (tenant_id, approved_run_id) references public.iqc_runs (tenant_id, id),
  constraint iqc_stage_value_check check (
    (qual_value is null and value is not null and abs(value) <= 1e12)
    or (value is null and qual_value is not null and btrim(qual_value) = qual_value
        and qual_value <> '' and qual_value !~ '[[:cntrl:]|]'
        and qual_value !~ '[0-9]{9,}')
  )
);

select app.enable_tenant_rls('public.iqc_staged_points'::regclass);
revoke insert, update, delete on public.iqc_staged_points from vietqora_api;
revoke all on public.iqc_staged_points from service_role;
grant insert (tenant_id, batch_id, chain_id, source, source_message_id, measured_at, value, qual_value)
  on public.iqc_staged_points to vietqora_api;
grant update (approved_run_id) on public.iqc_staged_points to vietqora_api;
drop policy iqc_staged_points_tenant_insert on public.iqc_staged_points;
create policy iqc_staged_points_tenant_insert on public.iqc_staged_points for insert to vietqora_api
  with check (
    tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer()
    and approved_run_id is null
    and exists (
      select 1 from public.iqc_chains c
      join public.lis_device_messages m on (m.tenant_id, m.equipment_id) = (c.tenant_id, c.equipment_id)
      where (c.tenant_id, c.id) = (iqc_staged_points.tenant_id, iqc_staged_points.chain_id)
        and m.id = iqc_staged_points.source_message_id and m.parse_status = 'PARSED'
    )
  );
drop policy iqc_staged_points_tenant_update on public.iqc_staged_points;
create policy iqc_staged_points_tenant_update on public.iqc_staged_points for update to vietqora_api
  using (tenant_id = app.current_tenant_id() and approved_run_id is null
    and app.tenant_is_active() and not app.is_viewer())
  with check (tenant_id = app.current_tenant_id() and approved_run_id is not null
    and app.tenant_is_active() and not app.is_viewer()
    and exists (
      select 1 from public.iqc_runs r
      where (r.tenant_id, r.id, r.chain_id) = (iqc_staged_points.tenant_id, approved_run_id, iqc_staged_points.chain_id)
        and r.measured_at = iqc_staged_points.measured_at
        and r.source = case iqc_staged_points.source when 'LIS_AUTO' then 'LIS' else 'EDGE' end
    )
  );

create index iqc_staged_points_pending
  on public.iqc_staged_points (tenant_id, source, received_at, batch_id)
  where approved_run_id is null;

create index iqc_runs_history_measured on public.iqc_runs (tenant_id, measured_at desc)
  where status <> 'PENDING';
create index iqc_runs_history_batch on public.iqc_runs (tenant_id, (coalesce(batch_id, id)))
  where status <> 'PENDING';
