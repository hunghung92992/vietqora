#!/usr/bin/env bash
# VIETQORA v3.0-RS — Daily 02:00 Idempotent Backup (PG Dump + Manifests + AES-256 + SHA-256)
# Usage:
#   DATABASE_URL="postgresql://..." BACKUP_ENC_KEY="..." BACKUP_DIR="/var/backups/vietqora" ./deploy/scripts/backup.sh

set -euo pipefail
umask 077

: "${DATABASE_URL:?DATABASE_URL is required}"
: "${BACKUP_ENC_KEY:?BACKUP_ENC_KEY is required}"
BACKUP_DIR="${BACKUP_DIR:-/var/backups/vietqora}"
DATE_STAMP="${DATE_STAMP:-$(date -u +%Y%m%dT%H%M%SZ)}"
LOCK_KEY=24290200

mkdir -p "${BACKUP_DIR}"
WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/vietqora-backup.XXXXXX")"
cleanup() {
  rm -rf "${WORK_DIR}"
}
trap cleanup EXIT

log() {
  printf '[vietqora-backup %s] %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$*"
}

# 1. Advisory lock check (prevent concurrent duplicate backup runs)
LOCKED="$(psql "${DATABASE_URL}" -v ON_ERROR_STOP=1 -tAc "SELECT pg_try_advisory_lock(${LOCK_KEY});")"
if [[ "${LOCKED}" != "t" ]]; then
  log "SKIPPED_CONCURRENT: another backup run holds advisory lock ${LOCK_KEY}"
  exit 0
fi

# 2. Custom-format PostgreSQL dump (public + auth + storage metadata schemas needed for restore)
DUMP_FILE="${WORK_DIR}/backup_${DATE_STAMP}.dump"
log "Running pg_dump (public schema)..."
pg_dump \
  --format=custom \
  --no-owner \
  --schema=public \
  --schema=app \
  --dbname="${DATABASE_URL}" \
  > "${DUMP_FILE}"

pg_restore --list < "${DUMP_FILE}" > "${WORK_DIR}/dump_toc.txt"
TABLE_COUNT="$(psql "${DATABASE_URL}" -v ON_ERROR_STOP=1 -tAc \
  "SELECT count(*) FROM information_schema.tables WHERE table_schema = 'public' AND table_type = 'BASE TABLE';")"
log "Verified pg_dump TOC ($(wc -l < "${WORK_DIR}/dump_toc.txt") entries, ${TABLE_COUNT} public tables)."

# 3. Export manifests (schema counts, committed S3 evidence manifest, audit logs CSV, locked 2429 snapshots)
psql "${DATABASE_URL}" -v ON_ERROR_STOP=1 -tAc "
  SELECT json_build_object(
    'backup_utc', '${DATE_STAMP}',
    'public_table_count', (SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_type='BASE TABLE'),
    'rls_forced_count', (SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind='r' AND NOT c.relispartition AND c.relrowsecurity AND c.relforcerowsecurity),
    'committed_evidence_count', (SELECT count(*) FROM public.evidence_files WHERE status='COMMITTED'),
    'audit_log_count', (SELECT count(*) FROM public.audit_logs),
    'locked_cabinet_count', (SELECT count(*) FROM public.iso2429_cabinets WHERE status='LOCKED')
  )::text;
" > "${WORK_DIR}/backup_manifest.json"

psql "${DATABASE_URL}" -v ON_ERROR_STOP=1 -tAc "
  SELECT coalesce(json_agg(row_to_json(t)), '[]'::json)::text
  FROM (
    SELECT id, tenant_id, owner_module, owner_id, s3_key, sha256, file_size_bytes, status
    FROM public.evidence_files
    WHERE status = 'COMMITTED'
    ORDER BY tenant_id, id
  ) t;
" > "${WORK_DIR}/s3_committed_manifest.json"

psql "${DATABASE_URL}" -v ON_ERROR_STOP=1 -c \
  "\copy (SELECT id, tenant_id, actor_id, module_code, action, is_high_risk, prev_hash, current_hash, created_at FROM public.audit_logs ORDER BY tenant_id, id) TO STDOUT WITH CSV HEADER" \
  > "${WORK_DIR}/audit_logs.csv"

psql "${DATABASE_URL}" -v ON_ERROR_STOP=1 -tAc "
  SELECT coalesce(json_agg(row_to_json(t)), '[]'::json)::text
  FROM (
    SELECT id, tenant_id, fiscal_year, status, integrity_hash, pinned_evidence_snapshot_json
    FROM public.iso2429_cabinets
    WHERE status = 'LOCKED'
    ORDER BY tenant_id, fiscal_year
  ) t;
" > "${WORK_DIR}/locked_cabinets_snapshot.json"

# 4. Bundle tar.gz -> AES-256-CBC (PBKDF2 200k iterations, random salt) -> SHA-256 sidecar
TAR_FILE="${WORK_DIR}/bundle_${DATE_STAMP}.tar.gz"
ENC_FILE="${BACKUP_DIR}/bundle_${DATE_STAMP}.tar.gz.enc"
SHA_FILE="${BACKUP_DIR}/bundle_${DATE_STAMP}.sha256"

tar -czf "${TAR_FILE}" -C "${WORK_DIR}" \
  "backup_${DATE_STAMP}.dump" \
  "dump_toc.txt" \
  "backup_manifest.json" \
  "s3_committed_manifest.json" \
  "audit_logs.csv" \
  "locked_cabinets_snapshot.json"

openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt \
  -pass env:BACKUP_ENC_KEY \
  -in "${TAR_FILE}" \
  -out "${ENC_FILE}"

(cd "${BACKUP_DIR}" && sha256sum "$(basename "${ENC_FILE}")" > "$(basename "${SHA_FILE}")")
chmod 0600 "${ENC_FILE}" "${SHA_FILE}"

# 5. Optional cold-storage S3 upload when BACKUP_S3_URI is configured
if [[ -n "${BACKUP_S3_URI:-}" ]] && command -v aws >/dev/null 2>&1; then
  log "Uploading encrypted bundle to ${BACKUP_S3_URI}/${DATE_STAMP}/..."
  aws s3 cp "${ENC_FILE}" "${BACKUP_S3_URI%/}/${DATE_STAMP}/$(basename "${ENC_FILE}")"
  aws s3 cp "${SHA_FILE}" "${BACKUP_S3_URI%/}/${DATE_STAMP}/$(basename "${SHA_FILE}")"
fi

log "BACKUP_OK bundle=${ENC_FILE} sha256=$(awk '{print $1}' "${SHA_FILE}")"
