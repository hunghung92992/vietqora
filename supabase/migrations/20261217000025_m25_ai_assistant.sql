-- VIETQORA v3.0-RS — M25: MOD-AI Assistant (Pha AI-1)
-- M00-M24 là bất biến. Migration này bổ sung 3 bảng hội thoại & hạn mức AI.

create table public.ai_conversations (
  id         uuid         primary key default gen_random_uuid(),
  tenant_id  uuid         not null references public.tenants (id) on delete restrict,
  user_id    uuid         not null,
  title      varchar(160) not null default 'Hội thoại mới',
  last_route varchar(128),
  created_at timestamptz  not null default now(),
  updated_at timestamptz  not null default now(),
  constraint ai_conversations_tenant_id_id_key unique (tenant_id, id),
  constraint ai_conversations_tenant_id_user_key unique (tenant_id, id, user_id),
  constraint ai_conversations_user_fk
    foreign key (tenant_id, user_id) references public.users (tenant_id, id) on delete restrict,
  constraint ai_conversations_title_nonempty check (length(btrim(title)) > 0),
  constraint ai_conversations_zero_pii_check
    check (title !~* E'((^|[\\r\\n])[\\t ]*[0-7]?P\\||\\y(PID|PD1|NK1|GT1|IN1)\\|)')
);

create index idx_ai_conversations_tenant_user_updated
  on public.ai_conversations (tenant_id, user_id, updated_at desc);

create trigger ai_conversations_touch_updated_at
  before update on public.ai_conversations
  for each row execute function app.touch_updated_at();

create table public.ai_messages (
  id              uuid        primary key default gen_random_uuid(),
  tenant_id       uuid        not null references public.tenants (id) on delete restrict,
  conversation_id uuid        not null,
  user_id         uuid        not null,
  role            varchar(16) not null,
  content         text        not null,
  citations_json  jsonb       not null default '[]'::jsonb,
  tools_used      text[]      not null default '{}'::text[],
  token_in        integer,
  token_out       integer,
  created_at      timestamptz not null default now(),
  constraint ai_messages_conversation_fk
    foreign key (tenant_id, conversation_id, user_id)
    references public.ai_conversations (tenant_id, id, user_id) on delete cascade,
  constraint ai_messages_user_fk
    foreign key (tenant_id, user_id) references public.users (tenant_id, id) on delete restrict,
  constraint ai_messages_role_check check (role in ('USER', 'ASSISTANT')),
  constraint ai_messages_content_nonempty check (length(btrim(content)) > 0),
  constraint ai_messages_zero_pii_check
    check (content !~* E'((^|[\\r\\n])[\\t ]*[0-7]?P\\||\\y(PID|PD1|NK1|GT1|IN1)\\|)'),
  constraint ai_messages_citations_array_check check (jsonb_typeof(citations_json) = 'array'),
  constraint ai_messages_token_in_check check (token_in is null or token_in >= 0),
  constraint ai_messages_token_out_check check (token_out is null or token_out >= 0)
);

create index idx_ai_messages_conversation_created
  on public.ai_messages (tenant_id, conversation_id, created_at asc);

create table public.ai_usage_daily (
  tenant_id     uuid        not null references public.tenants (id) on delete restrict,
  usage_date    date        not null,
  request_count integer     not null default 0,
  tokens_total  bigint      not null default 0,
  updated_at    timestamptz not null default now(),
  primary key (tenant_id, usage_date),
  constraint ai_usage_daily_request_count_check check (request_count >= 0),
  constraint ai_usage_daily_tokens_total_check check (tokens_total >= 0)
);

create trigger ai_usage_daily_touch_updated_at
  before update on public.ai_usage_daily
  for each row execute function app.touch_updated_at();

create or replace function app.forbid_ai_usage_daily_delete()
returns trigger
language plpgsql
security invoker
set search_path = pg_catalog, public, app
as $$
begin
  raise exception 'ai_usage_daily rows are not deletable';
end;
$$;

revoke all on function app.forbid_ai_usage_daily_delete() from public, anon, authenticated;

create trigger ai_usage_daily_forbid_delete
  before delete on public.ai_usage_daily
  for each row execute function app.forbid_ai_usage_daily_delete();

create trigger ai_usage_daily_forbid_truncate
  before truncate on public.ai_usage_daily
  for each statement execute function app.forbid_ai_usage_daily_delete();

revoke all on public.ai_conversations, public.ai_messages, public.ai_usage_daily
  from anon, authenticated, public;
grant select, insert, update, delete on public.ai_conversations to vietqora_api;
grant select, insert, delete on public.ai_messages to vietqora_api;
grant select, insert, update on public.ai_usage_daily to vietqora_api;

alter table public.ai_conversations enable row level security;
alter table public.ai_conversations force row level security;
alter table public.ai_messages enable row level security;
alter table public.ai_messages force row level security;
alter table public.ai_usage_daily enable row level security;
alter table public.ai_usage_daily force row level security;

-- Policies chính chủ cho ai_conversations (cho phép VIEWER tự quản lý hội thoại của mình)
create policy ai_conversations_owner_select on public.ai_conversations
  for select to vietqora_api
  using (tenant_id = app.current_tenant_id() and user_id = app.current_user_id() and app.tenant_is_active());
create policy ai_conversations_owner_insert on public.ai_conversations
  for insert to vietqora_api
  with check (tenant_id = app.current_tenant_id() and user_id = app.current_user_id() and app.tenant_is_active());
create policy ai_conversations_owner_update on public.ai_conversations
  for update to vietqora_api
  using (tenant_id = app.current_tenant_id() and user_id = app.current_user_id() and app.tenant_is_active())
  with check (tenant_id = app.current_tenant_id() and user_id = app.current_user_id() and app.tenant_is_active());
create policy ai_conversations_owner_delete on public.ai_conversations
  for delete to vietqora_api
  using (tenant_id = app.current_tenant_id() and user_id = app.current_user_id() and app.tenant_is_active());

-- Policies chính chủ cho ai_messages (không cấp UPDATE để giữ nguyên lịch sử tin nhắn)
create policy ai_messages_owner_select on public.ai_messages
  for select to vietqora_api
  using (tenant_id = app.current_tenant_id() and user_id = app.current_user_id() and app.tenant_is_active());
create policy ai_messages_owner_insert on public.ai_messages
  for insert to vietqora_api
  with check (tenant_id = app.current_tenant_id() and user_id = app.current_user_id() and app.tenant_is_active());
create policy ai_messages_owner_delete on public.ai_messages
  for delete to vietqora_api
  using (tenant_id = app.current_tenant_id() and user_id = app.current_user_id() and app.tenant_is_active());

-- Policies theo tenant cho ai_usage_daily (chỉ SELECT/INSERT/UPDATE, cấm DELETE)
create policy ai_usage_daily_tenant_select on public.ai_usage_daily
  for select to vietqora_api
  using (tenant_id = app.current_tenant_id() and app.tenant_is_active());
create policy ai_usage_daily_tenant_insert on public.ai_usage_daily
  for insert to vietqora_api
  with check (tenant_id = app.current_tenant_id() and app.tenant_is_active());
create policy ai_usage_daily_tenant_update on public.ai_usage_daily
  for update to vietqora_api
  using (tenant_id = app.current_tenant_id() and app.tenant_is_active())
  with check (tenant_id = app.current_tenant_id() and app.tenant_is_active());
