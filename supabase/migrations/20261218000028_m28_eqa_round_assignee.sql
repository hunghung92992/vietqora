-- =============================================================================
-- VIETQORA v3.0-RS — M28: Phân công Người thực hiện theo từng Đợt × Chương trình EQA
-- =============================================================================
-- Migration tăng tiến; M00-M27 bất biến. Không tạo bảng mới (giữ nguyên 70 bảng public).

alter table public.eqa_rounds
  add column if not exists assigned_to uuid,
  add column if not exists assigned_by uuid,
  add column if not exists assigned_at timestamptz;

do $$
begin
  if not exists (select 1 from pg_constraint where conname = 'eqa_rounds_assigned_to_fkey') then
    alter table public.eqa_rounds
      add constraint eqa_rounds_assigned_to_fkey
      foreign key (tenant_id, assigned_to) references public.users (tenant_id, id)
      on delete restrict;
  end if;

  if not exists (select 1 from pg_constraint where conname = 'eqa_rounds_assigned_by_fkey') then
    alter table public.eqa_rounds
      add constraint eqa_rounds_assigned_by_fkey
      foreign key (tenant_id, assigned_by) references public.users (tenant_id, id)
      on delete restrict;
  end if;
end $$;

create index if not exists idx_eqa_rounds_tenant_assigned_to
  on public.eqa_rounds (tenant_id, assigned_to)
  where assigned_to is not null;

-- Chặn ở tầng CSDL việc phân công VIEWER hoặc nhân sự ngừng hoạt động trong cùng Lab (23514).
-- Trường hợp user khác Lab / không tồn tại sẽ để FK kép (tenant_id, assigned_to) chặn bằng 23503.
create or replace function app.eqa_rounds_assigned_to_guard()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_active boolean;
  v_role   varchar(32);
begin
  if new.assigned_to is null then
    return new;
  end if;

  if tg_op = 'UPDATE' and new.assigned_to is not distinct from old.assigned_to then
    return new;
  end if;

  select u.is_active, u.role
    into v_active, v_role
    from public.users u
   where u.tenant_id = new.tenant_id
     and u.id = new.assigned_to;

  if not found then
    return new;
  end if;

  if not v_active or v_role = 'VIEWER' then
    raise exception 'Nguoi thuc hien EQA phai la nhan su dang hoat dong va khong thuoc vai tro VIEWER'
      using errcode = '23514';
  end if;

  return new;
end;
$$;

drop trigger if exists eqa_rounds_assigned_to_guard on public.eqa_rounds;
create trigger eqa_rounds_assigned_to_guard
  before insert or update of assigned_to on public.eqa_rounds
  for each row execute function app.eqa_rounds_assigned_to_guard();

revoke all on function app.eqa_rounds_assigned_to_guard() from public, anon, authenticated, vietqora_api;
