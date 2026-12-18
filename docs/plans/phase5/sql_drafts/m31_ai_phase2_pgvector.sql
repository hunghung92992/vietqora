-- VIETQORA M31 draft: read-only AI chunks with immediate Obsolete Lock.
create extension if not exists vector;
create extension if not exists pg_trgm;

create table public.ai_document_chunks (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  sop_document_id uuid not null,
  doc_status_cache varchar(20) not null check (doc_status_cache in ('ACTIVE','OBSOLETE','DRAFT','PENDING')),
  doc_code varchar(64) not null,
  doc_version varchar(16) not null,
  section_label text,
  page_no integer check (page_no is null or page_no > 0),
  chunk_index integer not null check (chunk_index >= 0),
  content text not null,
  embedding vector(768) not null,
  source_sha256 char(64) not null check (source_sha256 ~ '^[0-9a-f]{64}$'),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id),
  unique (tenant_id, sop_document_id, doc_version, chunk_index),
  foreign key (tenant_id, sop_document_id)
    references public.sop_documents(tenant_id, id) on delete restrict
);
create index ai_document_chunks_embedding_hnsw
  on public.ai_document_chunks using hnsw (embedding vector_cosine_ops);
create index ai_document_chunks_content_trgm
  on public.ai_document_chunks using gin (content gin_trgm_ops);
create index ai_document_chunks_tenant_doc
  on public.ai_document_chunks (tenant_id, sop_document_id, doc_status_cache);

revoke all on public.ai_document_chunks from public, anon, authenticated;
grant select, insert, update on public.ai_document_chunks to vietqora_api;
revoke delete on public.ai_document_chunks from vietqora_api, public, anon, authenticated;
alter table public.ai_document_chunks enable row level security;
alter table public.ai_document_chunks force row level security;
create policy ai_document_chunks_active_select on public.ai_document_chunks
  for select to vietqora_api using (
    tenant_id = app.current_tenant_id()
    and doc_status_cache = 'ACTIVE'
    and app.tenant_is_active()
  );
create policy ai_document_chunks_insert on public.ai_document_chunks
  for insert to vietqora_api with check (
    tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer()
  );
create policy ai_document_chunks_update on public.ai_document_chunks
  for update to vietqora_api using (
    tenant_id = app.current_tenant_id() and not app.is_viewer()
  ) with check (tenant_id = app.current_tenant_id());

create or replace function app.sync_ai_document_chunks(
  p_tenant_id uuid,
  p_sop_document_id uuid,
  p_doc_version varchar,
  p_source_sha256 char(64)
)
returns void
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if p_tenant_id is distinct from app.current_tenant_id()
     or p_source_sha256 !~ '^[0-9a-f]{64}$' then
    raise exception 'AI chunk tenant or hash mismatch' using errcode = '42501';
  end if;
  update public.ai_document_chunks
  set doc_status_cache = 'OBSOLETE', updated_at = now()
  where tenant_id = p_tenant_id
    and sop_document_id = p_sop_document_id
    and doc_version <> p_doc_version;
end;
$$;
revoke all on function app.sync_ai_document_chunks(uuid, uuid, varchar, char) from public, anon, authenticated;
grant execute on function app.sync_ai_document_chunks(uuid, uuid, varchar, char) to vietqora_api;

create or replace function app.sync_ai_chunks_on_sop_obsolete()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if new.status = 'OBSOLETE' or new.version is distinct from old.version then
    update public.ai_document_chunks
    set doc_status_cache = 'OBSOLETE', updated_at = now()
    where tenant_id = new.tenant_id and sop_document_id = new.id;
  end if;
  return new;
end;
$$;
revoke all on function app.sync_ai_chunks_on_sop_obsolete() from public, anon, authenticated, vietqora_api;
create trigger sop_documents_ai_obsolete_lock
  after update of status, version on public.sop_documents
  for each row execute function app.sync_ai_chunks_on_sop_obsolete();
