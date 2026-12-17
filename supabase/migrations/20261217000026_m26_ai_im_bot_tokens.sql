-- VIETQORA v3.0-RS — M26: MOD-AI Scoped IM / MCP Bot Tokens (Read-Only Sidecar Bridge)
-- M00-M25 là bất biến. Migration này bổ sung bảng public.ai_im_bot_tokens (bảng thứ 70)
-- cùng 2 hàm SECURITY DEFINER cô lập cho xác thực bearer token của sidecar LangBot / MCP.

create table public.ai_im_bot_tokens (
  id           uuid        primary key default gen_random_uuid(),
  tenant_id    uuid        not null references public.tenants (id) on delete restrict,
  label        text        not null,
  channel_hint text        not null default 'IM',
  token_prefix text        not null,
  token_hash   text        not null unique,
  status       text        not null default 'ACTIVE',
  expires_at   timestamptz,
  last_used_at timestamptz,
  created_by   uuid        not null,
  revoked_by   uuid        references public.users (id) on delete restrict,
  revoked_at   timestamptz,
  created_at   timestamptz not null default now(),
  constraint ai_im_bot_tokens_creator_fk
    foreign key (tenant_id, created_by) references public.users (tenant_id, id) on delete restrict,
  constraint ai_im_bot_tokens_label_len_check
    check (char_length(btrim(label)) between 1 and 120),
  constraint ai_im_bot_tokens_zero_pii_check
    check (
      label !~* E'((^|[\\r\\n])[\\t ]*[0-7]?P\\||\\y(PID|PD1|NK1|GT1|IN1)\\||(^|[^0-9])(0|\\+84[\\s.\\-/]*0?)[35789]([\\s.\\-/]*[0-9]){8}($|[^0-9])|(^|[^0-9])[0-9]{12}($|[^0-9])|(^|[^0-9])0[0-9]{2}([\\s.\\-/][0-9]{3}){3}($|[^0-9]))'
    ),
  constraint ai_im_bot_tokens_channel_hint_check
    check (channel_hint in ('IM', 'TELEGRAM', 'ZALO', 'DISCORD', 'MCP')),
  constraint ai_im_bot_tokens_token_prefix_check
    check (
      char_length(token_prefix) = 12
      and octet_length(token_prefix) = 12
      and token_prefix ~ '^[!-~]{12}$'
    ),
  constraint ai_im_bot_tokens_token_hash_check
    check (token_hash ~ '^[0-9a-f]{64}$'),
  constraint ai_im_bot_tokens_status_check
    check (status in ('ACTIVE', 'REVOKED')),
  constraint ai_im_bot_tokens_revoked_state_check
    check (
      (status = 'ACTIVE' and revoked_at is null and revoked_by is null)
      or (status = 'REVOKED' and revoked_at is not null and revoked_by is not null)
    )
);

create index idx_ai_im_bot_tokens_prefix
  on public.ai_im_bot_tokens (token_prefix);

create index idx_ai_im_bot_tokens_tenant_created
  on public.ai_im_bot_tokens (tenant_id, created_at desc);

-- Chặn tuyệt đối hard DELETE / TRUNCATE (chỉ thu hồi qua status = 'REVOKED')
create or replace function app.forbid_ai_im_bot_tokens_delete()
returns trigger
language plpgsql
security invoker
set search_path = pg_catalog, public
as $$
begin
  raise exception 'ai_im_bot_tokens rows are not deletable';
end;
$$;

revoke all on function app.forbid_ai_im_bot_tokens_delete() from public, anon, authenticated;

create trigger ai_im_bot_tokens_forbid_delete
  before delete on public.ai_im_bot_tokens
  for each row execute function app.forbid_ai_im_bot_tokens_delete();

create trigger ai_im_bot_tokens_forbid_truncate
  before truncate on public.ai_im_bot_tokens
  for each statement execute function app.forbid_ai_im_bot_tokens_delete();

-- Chặn sửa các cột bất biến và đóng băng hoàn toàn dòng đã REVOKED
create or replace function app.guard_ai_im_bot_tokens_update()
returns trigger
language plpgsql
security invoker
set search_path = pg_catalog, public
as $$
begin
  if old.status = 'REVOKED' then
    raise exception 'revoked ai_im_bot_tokens rows are immutable';
  end if;
  if new.id is distinct from old.id
     or new.tenant_id is distinct from old.tenant_id
     or new.token_prefix is distinct from old.token_prefix
     or new.token_hash is distinct from old.token_hash
     or new.created_by is distinct from old.created_by
     or new.created_at is distinct from old.created_at then
    raise exception 'immutable columns on ai_im_bot_tokens cannot be modified';
  end if;
  return new;
end;
$$;

revoke all on function app.guard_ai_im_bot_tokens_update() from public, anon, authenticated;

create trigger ai_im_bot_tokens_guard_update
  before update on public.ai_im_bot_tokens
  for each row execute function app.guard_ai_im_bot_tokens_update();

-- Quyền bảng (ẩn cột token_hash khỏi quyền SELECT trực tiếp của vietqora_api) & RLS bắt buộc
revoke all on public.ai_im_bot_tokens from public, anon, authenticated;
grant select (
  id, tenant_id, label, channel_hint, token_prefix, status,
  expires_at, last_used_at, created_by, revoked_by, revoked_at, created_at
) on public.ai_im_bot_tokens to vietqora_api;
grant insert, update on public.ai_im_bot_tokens to vietqora_api;

alter table public.ai_im_bot_tokens enable row level security;
alter table public.ai_im_bot_tokens force row level security;

-- Cách ly chặt theo tenant_id = app.current_tenant_id() (KHÔNG có ngoại lệ or app.is_super()).
create policy ai_im_bot_tokens_tenant_select on public.ai_im_bot_tokens
  for select to vietqora_api
  using (tenant_id = app.current_tenant_id());

create policy ai_im_bot_tokens_admin_insert on public.ai_im_bot_tokens
  for insert to vietqora_api
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and not app.is_viewer()
    and app.is_tenant_admin(tenant_id)
  );

create policy ai_im_bot_tokens_admin_update on public.ai_im_bot_tokens
  for update to vietqora_api
  using (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and not app.is_viewer()
    and app.is_tenant_admin(tenant_id)
  )
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and not app.is_viewer()
    and app.is_tenant_admin(tenant_id)
  );

-- Pre-auth lookup theo prefix đúng 12 ký tự ASCII; Rust so khớp SHA-256 constant-time
-- rồi xác minh lại trong TenantTx::begin_repeatable_read (NOBYPASSRLS).
create or replace function app.lookup_ai_im_bot_tokens_by_token_prefix(p_prefix text)
returns table(
  token_id   uuid,
  tenant_id  uuid,
  token_hash text,
  status     text,
  expires_at timestamptz
)
language sql
stable
security definer
set search_path = pg_catalog, public
as $$
  select t.id, t.tenant_id, t.token_hash, t.status, t.expires_at
  from public.ai_im_bot_tokens t
  where p_prefix is not null
    and char_length(p_prefix) = 12
    and octet_length(p_prefix) = 12
    and p_prefix ~ '^[!-~]{12}$'
    and t.token_prefix = p_prefix
$$;

revoke all on function app.lookup_ai_im_bot_tokens_by_token_prefix(text)
  from public, anon, authenticated;
grant execute on function app.lookup_ai_im_bot_tokens_by_token_prefix(text)
  to vietqora_api;

-- Cập nhật last_used_at fail-closed: bắt buộc nằm trong TenantTx của đúng tenant ACTIVE.
create or replace function app.touch_ai_im_bot_token_last_used(
  p_token_id  uuid,
  p_tenant_id uuid
)
returns boolean
language plpgsql
security definer
set search_path = pg_catalog, public
as $$
begin
  if p_token_id is null or p_tenant_id is null then
    return false;
  end if;

  if app.current_tenant_id() is distinct from p_tenant_id
     or not app.tenant_is_active(p_tenant_id) then
    return false;
  end if;

  update public.ai_im_bot_tokens
  set last_used_at = now()
  where id = p_token_id
    and tenant_id = p_tenant_id
    and status = 'ACTIVE'
    and (expires_at is null or expires_at > now());

  return found;
end;
$$;

revoke all on function app.touch_ai_im_bot_token_last_used(uuid, uuid)
  from public, anon, authenticated;
grant execute on function app.touch_ai_im_bot_token_last_used(uuid, uuid)
  to vietqora_api;
