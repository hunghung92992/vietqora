-- =============================================================================
-- VIETQORA v3.0-RS — M22: EQA đa mẫu, Zero-PII và khóa bất biến
-- =============================================================================
-- M22 chỉ mở rộng ba bảng EQA hiện hữu; không tạo bảng mới.

-- Chương trình: mã chương trình và chu kỳ giúp phân biệt các đợt cùng tên.
alter table public.eqa_programs
  add column if not exists program_code varchar(64),
  add column if not exists cycle_year smallint,
  add column if not exists plan_meta_json jsonb not null default '{}'::jsonb;

do $$
begin
  if not exists (select 1 from pg_constraint where conname = 'eqa_programs_code_check') then
    alter table public.eqa_programs add constraint eqa_programs_code_check
      check (program_code is null or (btrim(program_code) = program_code and length(program_code) between 1 and 64));
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_programs_cycle_year_check') then
    alter table public.eqa_programs add constraint eqa_programs_cycle_year_check
      check (cycle_year is null or cycle_year between 2000 and 2200);
  end if;
end $$;

create unique index if not exists eqa_programs_tenant_code_year_key
  on public.eqa_programs (tenant_id, program_code, cycle_year)
  where program_code is not null and cycle_year is not null;

-- Đợt: báo cáo, số mẫu và lý do bắt buộc khi mở lại LOCKED.
alter table public.eqa_rounds
  add column if not exists report_date date,
  add column if not exists sample_count smallint not null default 0,
  add column if not exists reopen_reason text,
  add column if not exists received_date date,
  add column if not exists analyzed_date date,
  add column if not exists report_received_date date;

alter table public.eqa_rounds
  drop constraint if exists eqa_rounds_phase_check;

do $$
begin
  if not exists (select 1 from pg_constraint where conname = 'eqa_rounds_phase_check') then
    alter table public.eqa_rounds add constraint eqa_rounds_phase_check
      check (phase in ('PHASE_A_SUBMIT', 'PHASE_B_EVAL', 'LOCKED', 'VOID'));
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_rounds_sample_count_check') then
    alter table public.eqa_rounds add constraint eqa_rounds_sample_count_check check (sample_count >= 0);
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_rounds_zero_pii_check') then
    alter table public.eqa_rounds add constraint eqa_rounds_zero_pii_check check (
      coalesce(review_form_json::text, '') !~* E'(^|[\\r\\n])P\\|'
      and coalesce(review_form_json::text, '') !~* E'(^|[\\r\\n])PID\\|'
      and coalesce(results_json::text, '') !~* E'(^|[\\r\\n])P\\|'
      and coalesce(results_json::text, '') !~* E'(^|[\\r\\n])PID\\|'
      and coalesce(review_form_json::text, '') !~* E'(^|[^0-9])0[0-9]{9,10}([^0-9]|$)'
      and coalesce(results_json::text, '') !~* E'(^|[^0-9])0[0-9]{9,10}([^0-9]|$)'
      and coalesce(review_form_json::text, '') !~* E'(^|[^0-9])[0-9]{12}([^0-9]|$)'
      and coalesce(results_json::text, '') !~* E'(^|[^0-9])[0-9]{12}([^0-9]|$)'
    );
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_rounds_reopen_reason_check') then
    alter table public.eqa_rounds add constraint eqa_rounds_reopen_reason_check
      check (reopen_reason is null or (btrim(reopen_reason) <> '' and length(btrim(reopen_reason)) >= 10));
  end if;
end $$;

create index if not exists idx_eqa_rounds_chart
  on public.eqa_rounds (tenant_id, phase, due_date, report_date);

-- Kết quả: đa mẫu/đa mức, liên kết tenant-safe và các đại lượng ISO 13528.
alter table public.eqa_results
  add column if not exists sample_code varchar(64) not null default 'S1',
  add column if not exists assessment_type varchar(16) not null default 'QUANT',
  add column if not exists u_lab double precision,
  add column if not exists u_peer double precision,
  add column if not exists u_bias double precision,
  add column if not exists equipment_id uuid,
  add column if not exists capa_ticket_id uuid,
  add column if not exists note text,
  add column if not exists is_assessable boolean not null default true,
  -- Phiếu XN.QTQL.016-BM.01: giá trị chuẩn, độ không đảm bảo chuẩn, kết quả định tính và đơn vị.
  add column if not exists assigned_value double precision,
  add column if not exists u_ref double precision,
  add column if not exists qualitative_expected text,
  add column if not exists qualitative_reported text,
  add column if not exists unit text;

alter table public.eqa_results
  drop constraint if exists eqa_results_sample_code_check;

do $$
begin
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_sample_code_check') then
    alter table public.eqa_results add constraint eqa_results_sample_code_check check (
      btrim(sample_code) = sample_code and length(sample_code) between 1 and 64
      and sample_code !~ '[[:cntrl:]|/\\]'
      and sample_code !~* E'(^|[\\r\\n])P\\|'
      and sample_code !~* E'(^|[\\r\\n])PID\\|');
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_assessment_type_check') then
    alter table public.eqa_results add constraint eqa_results_assessment_type_check
      check (assessment_type in ('QUANT', 'SEMI_QUANT', 'QUAL'));
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_uncertainty_check') then
    alter table public.eqa_results add constraint eqa_results_uncertainty_check
      check (u_lab is null or (u_lab >= 0 and u_lab not in ('NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision)));
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_peer_uncertainty_check') then
    alter table public.eqa_results add constraint eqa_results_peer_uncertainty_check
      check (u_peer is null or (u_peer >= 0 and u_peer not in ('NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision)));
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_u_bias_check') then
    alter table public.eqa_results add constraint eqa_results_u_bias_check
      check (u_bias is null or (u_bias >= 0 and u_bias not in ('NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision)));
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_assigned_value_check') then
    alter table public.eqa_results add constraint eqa_results_assigned_value_check
      check (assigned_value is null or assigned_value not in ('NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision));
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_u_ref_check') then
    alter table public.eqa_results add constraint eqa_results_u_ref_check
      check (u_ref is null or (u_ref >= 0 and u_ref not in ('NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision)));
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_unit_check') then
    alter table public.eqa_results add constraint eqa_results_unit_check
      check (unit is null or (btrim(unit) = unit and length(unit) between 1 and 32 and unit !~ '[[:cntrl:]|/\\]'));
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_qualitative_expected_check') then
    alter table public.eqa_results add constraint eqa_results_qualitative_expected_check
      check (qualitative_expected is null or (btrim(qualitative_expected) = qualitative_expected
        and length(qualitative_expected) between 1 and 64 and qualitative_expected !~ '[[:cntrl:]|/\\]'));
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_qualitative_reported_check') then
    alter table public.eqa_results add constraint eqa_results_qualitative_reported_check
      check (qualitative_reported is null or (btrim(qualitative_reported) = qualitative_reported
        and length(qualitative_reported) between 1 and 64 and qualitative_reported !~ '[[:cntrl:]|/\\]'));
  end if;
  alter table public.eqa_results drop constraint if exists eqa_results_zero_pii_check;
  alter table public.eqa_results add constraint eqa_results_zero_pii_check check (
    coalesce(note, '') !~* E'(^|[\\r\\n])P\\|'
    and coalesce(note, '') !~* E'(^|[\\r\\n])PID\\|'
    and coalesce(note, '') !~* E'(^|[^0-9])0[0-9]{9,10}([^0-9]|$)'
    and coalesce(note, '') !~* E'(^|[^0-9])[0-9]{12}([^0-9]|$)'
    and coalesce(qualitative_expected, '') !~* E'(^|[\\r\\n])P\\|'
    and coalesce(qualitative_expected, '') !~* E'(^|[\\r\\n])PID\\|'
    and coalesce(qualitative_expected, '') !~* E'(^|[^0-9])0[0-9]{9,10}([^0-9]|$)'
    and coalesce(qualitative_expected, '') !~* E'(^|[^0-9])[0-9]{12}([^0-9]|$)'
    and coalesce(qualitative_reported, '') !~* E'(^|[\\r\\n])P\\|'
    and coalesce(qualitative_reported, '') !~* E'(^|[\\r\\n])PID\\|'
    and coalesce(qualitative_reported, '') !~* E'(^|[^0-9])0[0-9]{9,10}([^0-9]|$)'
    and coalesce(qualitative_reported, '') !~* E'(^|[^0-9])[0-9]{12}([^0-9]|$)');
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_equipment_fkey') then
    alter table public.eqa_results add constraint eqa_results_equipment_fkey
      foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id) on delete restrict;
  end if;
  if not exists (select 1 from pg_constraint where conname = 'eqa_results_capa_ticket_fkey') then
    alter table public.eqa_results add constraint eqa_results_capa_ticket_fkey
      foreign key (tenant_id, capa_ticket_id) references public.capa_tickets (tenant_id, id) on delete restrict;
  end if;
end $$;

alter table public.eqa_results
  drop constraint if exists eqa_results_tenant_round_test_peer_key,
  add constraint eqa_results_tenant_round_sample_test_peer_key
    unique (tenant_id, round_id, sample_code, test_id, peer_tier);

create index if not exists idx_eqa_results_chart
  on public.eqa_results (tenant_id, test_id, sample_code, peer_tier, updated_at desc);

create index if not exists idx_eqa_results_mu_bias
  on public.eqa_results (tenant_id, test_id, sample_code, peer_tier)
  where u_bias is not null;

-- Xóa trigger cũ trước khi thay bằng guard có VOID, INSERT và lý do reopen.
drop trigger if exists eqa_rounds_guard_locked on public.eqa_rounds;
drop trigger if exists eqa_results_guard_round_locked on public.eqa_results;

create or replace function app.eqa_rounds_guard_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if tg_op = 'INSERT' then
    return new;
  end if;

  if tg_op = 'DELETE' then
    raise exception 'Dot EQA da co du lieu kiem toan, khong the DELETE'
      using errcode = '42501';
  end if;

  if old.phase = 'VOID' then
    raise exception 'Dot EQA da VOID, khong the thay doi'
      using errcode = '42501';
  end if;

  if old.phase = 'LOCKED' then
    if new.phase = 'PHASE_B_EVAL'
       and app.has_flag('REOPEN_LOCKED_PERIOD')
       and new.reopen_reason is not null
       and length(btrim(new.reopen_reason)) >= 10 then
      return new;
    end if;
    raise exception 'Dot EQA da khoa bat bien (LOCKED), chi reopen co kiem quyen va ly do'
      using errcode = '42501';
  end if;

  return new;
end;
$$;

create trigger eqa_rounds_guard_locked
  before insert or update or delete on public.eqa_rounds
  for each row execute function app.eqa_rounds_guard_locked();

create or replace function app.eqa_results_guard_round_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_tenant_id uuid := coalesce(new.tenant_id, old.tenant_id);
  v_round_id uuid := coalesce(new.round_id, old.round_id);
  v_phase varchar(24);
begin
  select r.phase into v_phase
    from public.eqa_rounds r
   where r.tenant_id = v_tenant_id and r.id = v_round_id;

  if v_phase in ('LOCKED', 'VOID') then
    raise exception 'Khong the % ket qua EQA khi dot cha o trang thai %', tg_op, v_phase
      using errcode = '42501';
  end if;

  if tg_op = 'DELETE' then
    raise exception 'Ket qua EQA khong the DELETE; dung phase = VOID de loai tru'
      using errcode = '42501';
  end if;

  return new;
end;
$$;

create trigger eqa_results_guard_round_locked
  before insert or update or delete on public.eqa_results
  for each row execute function app.eqa_results_guard_round_locked();

-- Hủy hợp lệ chỉ được biểu diễn bằng phase = VOID; không xóa vật lý.
revoke delete on public.eqa_rounds, public.eqa_results from vietqora_api, anon, authenticated, public;
revoke all on function app.eqa_rounds_guard_locked() from public, anon, authenticated, vietqora_api;
revoke all on function app.eqa_results_guard_round_locked() from public, anon, authenticated, vietqora_api;
