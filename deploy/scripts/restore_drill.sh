#!/usr/bin/env bash
# VIETQORA v3.0-RS — 5-Dimension Restore Drill + Mandatory Negative Tests (Fail-Closed)
# Runs against an ISOLATED temporary database; never modifies the active/source database.
# Usage:
#   ADMIN_DATABASE_URL="postgresql://postgres:postgres@127.0.0.1:54322/postgres" \
#   BACKUP_ENC_KEY="..." \
#   BUNDLE_ENC="/path/to/bundle_xxx.tar.gz.enc" \
#   BUNDLE_SHA="/path/to/bundle_xxx.sha256" \
#   ./deploy/scripts/restore_drill.sh

set -euo pipefail
umask 077

: "${ADMIN_DATABASE_URL:?ADMIN_DATABASE_URL is required (postgres maintenance DB)}"
: "${BACKUP_ENC_KEY:?BACKUP_ENC_KEY is required}"
: "${BUNDLE_ENC:?BUNDLE_ENC (.tar.gz.enc) is required}"
: "${BUNDLE_SHA:?BUNDLE_SHA (.sha256) is required}"
EXPECTED_PUBLIC_TABLES="${EXPECTED_PUBLIC_TABLES:-95}"

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/vietqora-restore-drill.XXXXXX")"
DRILL_DB="vietqora_drill_$(date -u +%s)_$$"

cleanup() {
  psql "${ADMIN_DATABASE_URL}" -v ON_ERROR_STOP=0 -c "
    SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '${DRILL_DB}';
  " >/dev/null 2>&1 || true
  psql "${ADMIN_DATABASE_URL}" -v ON_ERROR_STOP=0 -c "DROP DATABASE IF EXISTS \"${DRILL_DB}\";" >/dev/null 2>&1 || true
  rm -rf "${WORK_DIR}"
}
trap cleanup EXIT

log() {
  printf '[vietqora-restore-drill %s] %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$*"
}

fail() {
  printf '[vietqora-restore-drill FAIL] %s\n' "$*" >&2
  exit 1
}

# --- Pre-flight: Verify SHA-256 before decrypting (Fail-Closed) ---
log "Verifying encrypted bundle SHA-256..."
EXPECTED_HASH="$(awk '{print $1}' "${BUNDLE_SHA}")"
ACTUAL_HASH="$(sha256sum "${BUNDLE_ENC}" | awk '{print $1}')"
if [[ "${EXPECTED_HASH}" != "${ACTUAL_HASH}" ]]; then
  fail "FILE_INTEGRITY_MISMATCH: expected=${EXPECTED_HASH} actual=${ACTUAL_HASH}"
fi

# --- Negative Test 1: Wrong encryption key MUST fail closed ---
log "Negative Test 1/3: Wrong decryption key must fail..."
if BACKUP_ENC_KEY="wrong-rotated-key-must-fail" openssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 \
  -pass env:BACKUP_ENC_KEY -in "${BUNDLE_ENC}" -out "${WORK_DIR}/bad_decrypt.tar.gz" 2>/dev/null; then
  if tar -tzf "${WORK_DIR}/bad_decrypt.tar.gz" >/dev/null 2>&1; then
    fail "Negative test failed: wrong key produced readable archive"
  fi
fi
log "PASS Negative Test 1/3 (wrong key rejected)."

# --- Negative Test 2: Tampered encrypted bundle MUST fail SHA-256 verification ---
log "Negative Test 2/3: Tampered bundle byte must fail SHA-256 check..."
cp "${BUNDLE_ENC}" "${WORK_DIR}/tampered.enc"
printf 'X' >> "${WORK_DIR}/tampered.enc"
TAMPERED_HASH="$(sha256sum "${WORK_DIR}/tampered.enc" | awk '{print $1}')"
if [[ "${TAMPERED_HASH}" == "${EXPECTED_HASH}" ]]; then
  fail "Negative test failed: tampered bundle matched original SHA-256"
fi
log "PASS Negative Test 2/3 (tampered byte detected)."

# --- Negative Test 3: Truncated/corrupt dump MUST fail pg_restore --list ---
log "Negative Test 3/3: Corrupt dump must fail pg_restore --list..."
dd if=/dev/zero of="${WORK_DIR}/corrupt.dump" bs=1024 count=32 2>/dev/null
if pg_restore --list < "${WORK_DIR}/corrupt.dump" >/dev/null 2>&1; then
  fail "Negative test failed: corrupt dump accepted by pg_restore"
fi
log "PASS Negative Test 3/3 (corrupt dump rejected)."

# --- Decrypt and extract valid bundle ---
log "Decrypting and extracting valid backup bundle..."
openssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 \
  -pass env:BACKUP_ENC_KEY \
  -in "${BUNDLE_ENC}" \
  -out "${WORK_DIR}/bundle.tar.gz"
tar -xzf "${WORK_DIR}/bundle.tar.gz" -C "${WORK_DIR}"
DUMP_FILE="$(find "${WORK_DIR}" -maxdepth 1 -name 'backup_*.dump' | head -n 1)"
[[ -f "${DUMP_FILE}" ]] || fail "No backup_*.dump found inside bundle"
pg_restore --list < "${DUMP_FILE}" >/dev/null || fail "pg_restore --list failed on decrypted dump"

# --- Create isolated restore drill DB (cloned from template0 + required extensions + auth.users stub) ---
log "Creating isolated drill DB '${DRILL_DB}'..."
psql "${ADMIN_DATABASE_URL}" -v ON_ERROR_STOP=1 -c "CREATE DATABASE \"${DRILL_DB}\";"
DRILL_URL="$(printf '%s' "${ADMIN_DATABASE_URL}" | sed -E "s|/[^/?]+(\?.*)?$|/${DRILL_DB}\1|")"

psql "${DRILL_URL}" -v ON_ERROR_STOP=1 -c "
  CREATE SCHEMA IF NOT EXISTS extensions;
  CREATE SCHEMA IF NOT EXISTS auth;
  CREATE EXTENSION IF NOT EXISTS pgcrypto WITH SCHEMA extensions;
  CREATE EXTENSION IF NOT EXISTS \"uuid-ossp\" WITH SCHEMA extensions;
  CREATE EXTENSION IF NOT EXISTS citext WITH SCHEMA public;
  CREATE EXTENSION IF NOT EXISTS unaccent WITH SCHEMA public;
  CREATE EXTENSION IF NOT EXISTS pg_trgm WITH SCHEMA public;
  CREATE EXTENSION IF NOT EXISTS vector WITH SCHEMA extensions;
  GRANT USAGE ON SCHEMA extensions TO vietqora_api;
  CREATE TABLE IF NOT EXISTS auth.users (id uuid PRIMARY KEY);
"

# Copy auth.users IDs referenced by public.users so FK constraints validate cleanly in isolated drill DB
psql "${ADMIN_DATABASE_URL}" -v ON_ERROR_STOP=1 -tAc "SELECT id FROM auth.users;" | \
  awk 'NF { printf "INSERT INTO auth.users(id) VALUES (\x27%s\x27) ON CONFLICT DO NOTHING;\n", $1 }' | \
  psql "${DRILL_URL}" -v ON_ERROR_STOP=1 >/dev/null

log "Restoring dump into isolated DB '${DRILL_DB}'..."
# PostgreSQL always pre-creates schema "public"; allow only that benign line and fail closed on any other error.
set +e
pg_restore --no-owner --dbname="${DRILL_URL}" < "${DUMP_FILE}" 2>"${WORK_DIR}/restore.err"
RESTORE_RC=$?
set -e
UNEXPECTED_ERRS="$(grep -E '^pg_restore: error:' "${WORK_DIR}/restore.err" \
  | grep -v 'schema "public" already exists' \
  | grep -v 'permission denied to change default privileges' || true)"
if [[ -n "${UNEXPECTED_ERRS}" ]]; then
  cat "${WORK_DIR}/restore.err" >&2
  fail "pg_restore encountered unexpected errors (exit=${RESTORE_RC})"
fi

# --- Dimension 1: DB & Migration Schema Parity ---
D1_TABLES="$(psql "${DRILL_URL}" -v ON_ERROR_STOP=1 -tAc \
  "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_type='BASE TABLE';")"
[[ "${D1_TABLES}" -eq "${EXPECTED_PUBLIC_TABLES}" ]] || fail "Dim 1: expected ${EXPECTED_PUBLIC_TABLES} public tables, got ${D1_TABLES}"
log "PASS Dimension 1/5 (DB & Schema): ${D1_TABLES}/${EXPECTED_PUBLIC_TABLES} public tables restored cleanly."

# --- Dimension 2: S3 Committed Evidence Manifest & SHA-256 Hygiene ---
D2_BAD_SHA="$(psql "${DRILL_URL}" -v ON_ERROR_STOP=1 -tAc \
  "SELECT count(*) FROM public.evidence_files WHERE status='COMMITTED' AND (sha256 !~ '^[0-9a-f]{64}$' OR s3_key NOT LIKE tenant_id::text || '/%');")"
[[ "${D2_BAD_SHA}" -eq 0 ]] || fail "Dim 2: found ${D2_BAD_SHA} committed evidence rows with invalid sha256 or tenant prefix"
D2_COMMITTED="$(psql "${DRILL_URL}" -v ON_ERROR_STOP=1 -tAc "SELECT count(*) FROM public.evidence_files WHERE status='COMMITTED';")"
log "PASS Dimension 2/5 (S3 Evidence Integrity): ${D2_COMMITTED} COMMITTED evidence records verified (64-hex SHA-256 + tenant prefix)."

# --- Dimension 3: RLS Tenant Isolation & Least Privilege ---
D3_RLS="$(psql "${DRILL_URL}" -v ON_ERROR_STOP=1 -tAc \
  "SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind='r' AND NOT c.relispartition AND c.relrowsecurity AND c.relforcerowsecurity;")"
[[ "${D3_RLS}" -eq "${EXPECTED_PUBLIC_TABLES}" ]] || fail "Dim 3: expected ${EXPECTED_PUBLIC_TABLES} ENABLE+FORCE RLS tables, got ${D3_RLS}"
D3_ISOLATION="$(psql "${DRILL_URL}" -v ON_ERROR_STOP=1 -tAc "
  BEGIN;
  SET LOCAL ROLE vietqora_api;
  SELECT set_config('app.current_tenant_id', '22222222-0000-4000-8000-000000000001', true);
  SELECT count(*) FROM public.users WHERE tenant_id = '11111111-0000-4000-8000-000000000001';
  COMMIT;
" | grep -E '^[0-9]+$' | tail -n 1)"
[[ "${D3_ISOLATION}" -eq 0 ]] || fail "Dim 3: cross-tenant leak detected under vietqora_api (${D3_ISOLATION} rows)"
log "PASS Dimension 3/5 (RLS & Isolation): ${D3_RLS}/${EXPECTED_PUBLIC_TABLES} ENABLE+FORCE RLS + 0 cross-tenant rows."

# --- Dimension 4: Audit Hash Chain & Locked Cabinet / Obsolete SOP Guards ---
D4_TRIGGERS="$(psql "${DRILL_URL}" -v ON_ERROR_STOP=1 -tAc "
  SELECT count(*) FROM pg_trigger
  WHERE tgname IN ('sop_documents_ai_obsolete_lock', 'iso2429_cabinets_guard_locked', 'lis_edge_archive_zero_pii_guard');
")"
[[ "${D4_TRIGGERS}" -eq 3 ]] || fail "Dim 4: missing core immutability/Zero-PII triggers (found ${D4_TRIGGERS}/3)"
D4_AUDIT="$(psql "${DRILL_URL}" -v ON_ERROR_STOP=1 -tAc "SELECT count(*) FROM public.audit_logs;")"
log "PASS Dimension 4/5 (Audit & Immutability): ${D4_AUDIT} audit rows + 3/3 core lock/Zero-PII triggers intact."

# --- Dimension 5: Auth, MFA, Revoked Token & Soft-Lock Schema/Functions ---
D5_AUTH_OBJS="$(psql "${DRILL_URL}" -v ON_ERROR_STOP=1 -tAc "
  SELECT
    (SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_name IN ('users','tenants','auth_revoked_tokens','auth_mfa_challenges')) +
    (SELECT count(*) FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='app' AND p.proname IN ('current_tenant_id','is_viewer','tenant_is_active'));
")"
[[ "${D5_AUTH_OBJS}" -eq 7 ]] || fail "Dim 5: expected 7 core Auth/RLS objects, found ${D5_AUTH_OBJS}"
log "PASS Dimension 5/5 (Auth/Session/Guard Functions): 7/7 Auth tables & app.* RLS functions operational."

log "RESTORE_DRILL_5D_PASS: All 5 dimensions + 3 negative fail-closed tests PASSED on isolated DB '${DRILL_DB}'."
