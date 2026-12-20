-- VIETQORA v3.0-RS — M32: Edge archive Zero-PII guard and SECURITY DEFINER hardening.
-- No tables are created by this migration.

create or replace function app.lis_edge_archive_zero_pii_guard()
returns trigger
language plpgsql
security invoker
set search_path = pg_catalog, public, app
as $$
declare
  payload text;
begin
  begin
    payload := convert_from(new.scrubbed_payload, 'UTF8');
  exception when others then
    raise exception 'VIETQORA Zero-PII: payload khong phai UTF-8 hop le'
      using errcode = '23514';
  end;

  if payload ~* E'(^|[\r\n]|\\r|\\n)[[:space:]\x02\x03\x17\x0b\x1c]*([0-9]?p|pid|pd1|nk1|gt1|in1)[|]'
     or payload ~* E'\\\\r[[:space:]]*(p|pid|pd1|nk1|gt1|in1)[|]'
     or payload ~* '(patient_name|patient_dob|ho_ten_benh_nhan|so_cccd|cccd:|cmnd:)'
     or payload ~ '(^|[^0-9])[0-9]{12}($|[^0-9])' then
    raise exception 'VIETQORA Zero-PII: Tu choi payload chua dinh danh benh nhan'
      using errcode = '23514';
  end if;
  return new;
end;
$$;

revoke all on function app.lis_edge_archive_zero_pii_guard() from public, anon, authenticated;

drop trigger if exists lis_edge_archive_zero_pii_guard on public.lis_edge_archive_entries;
create trigger lis_edge_archive_zero_pii_guard
  before insert or update on public.lis_edge_archive_entries
  for each row execute function app.lis_edge_archive_zero_pii_guard();

alter function app.commit_lis_ingest_batch(uuid, smallint, smallint)
  set search_path = pg_catalog, public, app;
alter function app.lookup_lis_edge_agents_by_token_prefix(text)
  set search_path = pg_catalog, public, app;
alter function app.lookup_ai_im_bot_tokens_by_token_prefix(text)
  set search_path = pg_catalog, public, app;
alter function app.touch_ai_im_bot_token_last_used(uuid, uuid)
  set search_path = pg_catalog, public, app;
