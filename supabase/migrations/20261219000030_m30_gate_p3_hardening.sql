-- VIETQORA M30 — GATE-P3 hardening (no new public tables).
-- M00-M29 are immutable; this migration only tightens existing invariants.

-- Existing environments do not re-run seed.sql, so synchronize the evidence bucket here.
do $$
begin
  update storage.buckets
     set allowed_mime_types = array_append(
       coalesce(allowed_mime_types, array[]::text[]), 'video/mp4'
     )
   where id = 'vietqora-evidence'
     and not ('video/mp4' = any(coalesce(allowed_mime_types, array[]::text[])));

  update storage.buckets
     set allowed_mime_types = array_append(
       coalesce(allowed_mime_types, array[]::text[]), 'video/webm'
     )
   where id = 'vietqora-evidence'
     and not ('video/webm' = any(coalesce(allowed_mime_types, array[]::text[])));
end $$;

-- A round must enter through PHASE_A_SUBMIT. LOCKED/VOID require lifecycle guards.
create or replace function app.eqa_rounds_guard_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if tg_op = 'INSERT' then
    if new.phase in ('LOCKED', 'VOID') then
      raise exception 'Khong the tao truc tiep dot EQA o trang thai %', new.phase
        using errcode = '42501';
    end if;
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

-- MFA challenge identity is tenant-bound at the database layer too.
do $$
begin
  if not exists (
    select 1 from pg_constraint
    where conname = 'auth_mfa_challenges_tenant_user_fkey'
      and conrelid = 'public.auth_mfa_challenges'::regclass
  ) then
    alter table public.auth_mfa_challenges
      drop constraint if exists auth_mfa_challenges_user_id_fkey,
      drop constraint if exists auth_mfa_challenges_tenant_id_fkey,
      add constraint auth_mfa_challenges_tenant_user_fkey
      foreign key (tenant_id, user_id)
      references public.users (tenant_id, id)
      on delete cascade;
  end if;
end $$;
