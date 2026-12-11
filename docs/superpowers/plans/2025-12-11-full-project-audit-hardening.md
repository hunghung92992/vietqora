# VIETQORA v3.0-RS — Full-Project Audit & Hardening Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix all Critical/High findings from the comprehensive audit of VIETQORA v3.0-RS (DB, Rust backend, Frontend, Performance) and verify all quality gates pass.

**Architecture:** Multi-tenant lab QC SaaS — 9 Rust crates + Supabase Hybrid (PostgreSQL RLS + Auth + Storage) + React 19 SPA. This plan addresses 4 Critical, 9 High, 9 Medium, 5 Low findings.

**Tech Stack:** Rust (Axum, SQLx, SQLx compile-time checked), PostgreSQL 16/17 (RLS, pgTAP), React 19 + TypeScript + Vite + Tailwind + ECharts + TanStack Query.

**Spec:** `WEB_SPEC.md` (v3.0-RS), `docs/IMPLEMENTATION_PLAN.md` (v3.0-RS), `CLAUDE.md` (v3.0-RS)

## Global Constraints

- All business tables must have `ENABLE ROW LEVEL SECURITY` + `FORCE ROW LEVEL SECURITY` + tenant-scoped policies
- `anon`/`authenticated` roles must have ZERO direct grants on all `public` tables
- `audit_logs` and `inv_stock_transactions` immutable via `CREATE RULE` + `REVOKE UPDATE,DELETE`
- Zero-PII: No patient identifiers in any business table (`CHECK` constraints blocking `P|`/`PID|` in HL7/ASTM)
- `vietqora_api` role must be `NOBYPASSRLS` `NOSUPERUSER` `NOLOGIN`
- VIEWER blocked from ALL writes (UI hidden + 403 at Axum middleware + RLS)
- All production code: `#![forbid(unsafe_code)]` in calc-engine; no `.unwrap()`/`.expect()` in production paths
- Clinical Compact: Right Drawer 480/720px, `tabular-nums`, 3 breakpoints, native `<dialog>` for Auto-Lock

## Review Focus (5 Risks with Pinned Tests)

1. **Cross-tenant leak via RLS bypass:** Pool connection with BYPASSRLS — every business query MUST go through `TenantTx` (`SET LOCAL ROLE vietqora_api` + `SET LOCAL app.current_tenant_id`). Pinned: pgTAP `01_rls_coverage`, `02_tenant_isolation`, integration test `TC-RLS-01`.
2. **Lockout bypass via identifier switching:** `failed_login_attempts` must be atomic on `public.users` with normalized `lower(trim(identifier))` — attacker cannot switch email↔employee_code to reset counter. Pinned: integration test `lockout_5_attempts_1m_and_11_attempts_30m_across_email_and_emp_code`.
3. **Audit Hash Chain race condition:** Concurrent `audit_logs` inserts read same `prev_hash` — advisory lock `pg_advisory_xact_lock(hashtext('audit:' || tenant_id))` INSIDE transaction required. Pinned: `03_immutability_and_hash_chain`, integration `audit_hash_chain_20_concurrent_writes_broken_detection`.
4. **File upload privilege escalation / SHA-256 forgery:** `VIEWER` blocked from `/files/presign`; server re-computes SHA-256 from S3 stream at `/files/commit`. Pinned: `05_zero_pii_and_storage_prefix`, integration `two_step_upload_commit_download_immutable_promotion_and_cross_lab_isolation`.
5. **Validation dossier lock with sample data / FEFO export blocked:** `POST /validation/dossiers/{id}/lock` returns 422 if any study has `is_sample_data=true`; FEFO trigger blocks export on `qc_status != ACCEPTED` or expired or negative stock. Pinned: `03_immutability_and_hash_chain`, `04_viewer_and_fefo_guards`, integration `test_capa_full_lifecycle_rbac_evidence_reopen_and_audit`.

---

## Task 1: Fix M12 Guard — Update Expected Tables to 55 (Blocks CI)

**Files:**
- Modify: `supabase/migrations/20261202000012_m12_rls_guard_assertions.sql:16-60`
- Test: `supabase/tests/01_rls_coverage.test.sql:11-15` (expects 55)

**Interfaces:**
- Consumes: None (standalone fix)
- Produces: M12 guard passes with 55 tables

- [ ] **Step 1.1: Write the failing test**

```sql
-- In supabase/tests/01_rls_coverage.test.sql, verify the test expects 55 tables
SELECT count(*) FROM pg_class c
JOIN pg_namespace n ON n.oid = c.relnamespace
WHERE n.nspname = 'public' AND c.relkind = 'r' AND NOT c.relispartition;
-- Expected: 55
```

- [ ] **Step 1.2: Run test to verify it fails (M12 guard still expects 43)**

```bash
npx supabase db reset --local
# Should fail: "VIETQORA M12 guard: public co 55 bang, chuan v3.0-RS phai dung 43 bang"
```

- [ ] **Step 1.3: Update M12 guard `v_expected_tables` array to include all 55 tables**

```sql
-- In 20261202000012_m12_rls_guard_assertions.sql, replace v_expected_tables array (lines 16-60)
-- Add the 12 tables from M13-M19:
-- inventory_workflow_records, inventory_suppliers, inventory_procurement_records,
-- inventory_procurement_prices, iqc_staged_points, iqc_hard_lock_events,
-- iqc_aliquot_batches, iqc_aliquot_comparisons, iqc_aliquot_tubes,
-- iqc_qualitative_records, iqc_qualitative_readings, iqc_hard_lock_policies
-- Also update count check from 43 to 55 (line 77-81)
```

- [ ] **Step 1.4: Run test to verify it passes**

```bash
npx supabase db reset --local && npx supabase test db --local
# Should pass all 9 pgTAP tests (169 tests)
```

- [ ] **Step 1.5: Commit**

```bash
git add supabase/migrations/20261202000012_m12_rls_guard_assertions.sql
git commit -m "fix(m12): update guard expected tables from 43 to 55 (M13-M19 additions)"
```

---

## Task 2: Fix knowledge_items — SUPER_ADMIN Global Rows Audit Trail

**Files:**
- Modify: `supabase/migrations/20261202000011_m11_knowledge_and_cme.sql` (add trigger)
- Modify: `crates/vietqora-api/src/routes/mod017_admin.rs` (if knowledge items endpoints exist)
- Test: `supabase/tests/03_immutability_and_hash_chain.test.sql` (add assertion)

**Interfaces:**
- Consumes: `audit_logs` table, `app.forbid_mutation()` function
- Produces: Trigger on `knowledge_items` (tenant_id IS NULL) that requires APPROVE_VALIDATION_DOSSIER flag, auto-inserts audit_logs, blocks DELETE (soft-delete via status='ARCHIVED')

- [ ] **Step 2.1: Write the failing test**

```sql
-- In supabase/tests/03_immutability_and_hash_chain.test.sql
-- Test: SUPER_ADMIN UPDATE knowledge_items WHERE tenant_id IS NULL
-- Should require APPROVE_VALIDATION_DOSSIER flag and insert into audit_logs
-- Test: DELETE should be blocked (42501), only status='ARCHIVED' allowed
```

- [ ] **Step 2.2: Run test to verify it fails**

```bash
npx supabase test db --local
# Should fail: no trigger on knowledge_items for global rows
```

- [ ] **Step 2.3: Add trigger in M11 migration**

```sql
-- In 20261202000011_m11_knowledge_and_cme.sql, after table creation
CREATE OR REPLACE FUNCTION app.knowledge_items_global_guard()
RETURNS TRIGGER LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, public, app AS $$
BEGIN
  PERFORM pg_advisory_xact_lock(hashtextextended('knowledge_global:' || NEW.id::text, 0));
  IF TG_OP = 'DELETE' THEN
    RAISE EXCEPTION 'Global knowledge items cannot be deleted, use status=ARCHIVED' USING ERRCODE = '42501';
  END IF;
  IF TG_OP = 'UPDATE' AND NEW.tenant_id IS NULL THEN
    IF NOT app.has_flag('APPROVE_VALIDATION_DOSSIER') THEN
      RAISE EXCEPTION 'Updating global knowledge requires APPROVE_VALIDATION_DOSSIER flag' USING ERRCODE = '42501';
    END IF;
    -- Insert audit_logs entry
    INSERT INTO public.audit_logs (tenant_id, actor_id, module_code, action, is_high_risk, before_json, after_json, reason)
    VALUES (NULL, app.current_user_id(), 'MOD-005', 'UPDATE_GLOBAL_KNOWLEDGE', TRUE,
            row_to_json(OLD), row_to_json(NEW), 'Global knowledge item updated');
  END IF;
  RETURN NEW;
END;
$$;

CREATE TRIGGER knowledge_items_global_guard
BEFORE UPDATE OR DELETE ON public.knowledge_items
FOR EACH ROW EXECUTE FUNCTION app.knowledge_items_global_guard();
```

- [ ] **Step 2.4: Run test to verify it passes**

```bash
npx supabase db reset --local && npx supabase test db --local
```

- [ ] **Step 2.5: Commit**

```bash
git add supabase/migrations/20261202000011_m11_knowledge_and_cme.sql
git commit -m "fix(knowledge): add global rows guard trigger with audit trail for SUPER_ADMIN"
```

---

## Task 3: Fix FEFO Trigger — Timezone Context (Asia/Ho_Chi_Minh)

**Files:**
- Modify: `supabase/migrations/20261203000013_m13_mod014_fefo_hardening.sql:14`
- Modify: `supabase/migrations/20261202000003_m03_equipment_and_inventory.sql` (drop old trigger)
- Test: `supabase/tests/04_viewer_and_fefo_guards.test.sql`

**Interfaces:**
- Consumes: `inv_stock_transactions` table, `app.current_tenant_id()`
- Produces: Consistent UTC+7 date for expiry checks

- [ ] **Step 3.1: Write the failing test**

```sql
-- In supabase/tests/04_viewer_and_fefo_guards.test.sql
-- Test: expiry_date check uses Asia/Ho_Chi_Minh timezone correctly
```

- [ ] **Step 3.2: Drop old M03 trigger and ensure only M13 version remains**

```sql
-- In 20261203000013_m13_mod014_fefo_hardening.sql, add at top:
DROP TRIGGER IF EXISTS inv_stock_tx_apply_fefo ON public.inv_stock_transactions;

-- Verify line 14 uses: v_today := (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date;
```

- [ ] **Step 3.3: Run test to verify it passes**

```bash
npx supabase db reset --local && npx supabase test db --local
```

- [ ] **Step 3.4: Commit**

```bash
git add supabase/migrations/20261203000013_m13_mod014_fefo_hardening.sql
git commit -m "fix(fefo): ensure timezone-aware expiry check (UTC+7) and drop duplicate M03 trigger"
```

---

## Task 4: Fix iqc_staged_points — Add FOR UPDATE in Insert Policy

**Files:**
- Modify: `supabase/migrations/20261207000018_m18_iqc_staging.sql:37-47`
- Test: `supabase/tests/07_iqc_m18_staging.test.sql`

**Interfaces:**
- Consumes: `lis_device_messages` table
- Produces: Race-free insert policy

- [ ] **Step 4.1: Write the failing test**

```sql
-- In supabase/tests/07_iqc_m18_staging.test.sql
-- Test: concurrent inserts for same source_message_id blocked by FOR UPDATE
```

- [ ] **Step 4.2: Add FOR UPDATE to policy subquery**

```sql
-- In 20261207000018_m18_iqc_staging.sql, lines 37-47
-- Change: EXISTS (SELECT 1 FROM ... WHERE parse_status = 'PARSED')
-- To: EXISTS (SELECT 1 FROM ... WHERE parse_status = 'PARSED' FOR UPDATE)
-- Also add unique constraint on (tenant_id, source_message_id) if not present
```

- [ ] **Step 4.3: Run test to verify it passes**

```bash
npx supabase db reset --local && npx supabase test db --local
```

- [ ] **Step 4.4: Commit**

```bash
git add supabase/migrations/20261207000018_m18_iqc_staging.sql
git commit -m "fix(iqc-staging): add FOR UPDATE to insert policy subquery to prevent race"
```

---

## Task 5: Fix Frontend Type Mismatch — EquipmentConnectionConfig

**Files:**
- Modify: `web/src/lib/types.ts:640-660` (match Rust externally-tagged enum)
- OR Modify: `crates/vietqora-domain/src/entities.rs:398-405` (add `#[serde(tag = "type")]`)
- Test: `web/src/components/mod014/EquipmentFormDrawer.tsx` (verify form works)

**Interfaces:**
- Consumes: Rust `ConnectionType` enum (externally tagged: `{ "TCP_IP": { ip, port } }`)
- Produces: TS type matching exactly

- [ ] **Step 5.1: Choose approach — update Rust to use `#[serde(tag = "type")]` (less breaking)**

```rust
// In crates/vietqora-domain/src/entities.rs
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConnectionType {
    TcpIp { ip: String, port: u16 },
    Serial { port_name: String, baud_rate: u32, data_bits: u8, parity: String },
    File { path: String },
    None,
}
```

- [ ] **Step 5.2: Run build to verify**

```bash
cd web && npm run build
# Should pass tsc --noEmit and vite build
```

- [ ] **Step 5.3: Commit**

```bash
git add crates/vietqora-domain/src/entities.rs
git commit -m "fix(types): add serde(tag=\"type\") to ConnectionType for TS discriminated union compatibility"
```

---

## Task 6: Fix VIEWER UI — Hide Procurement Tab (InventoryTab.tsx)

**Files:**
- Modify: `web/src/components/mod014/InventoryTab.tsx:407-477` (line 124-125, 407-478)
- Test: Playwright E2E verify VIEWER doesn't see Procurement tab

**Interfaces:**
- Consumes: `isViewer`, `canApprove` from auth context
- Produces: Procurement tab hidden for VIEWER

- [ ] **Step 6.1: Fix canSeeProcurement logic**

```tsx
// In InventoryTab.tsx, change line 124-125:
const canSeeProcurement = canApprove;  // Remove || isViewer
// And ensure action buttons (Nhập lô mới, Mở nắp lọ, Xuất kho) remain hidden for VIEWER (already correct)
```

- [ ] **Step 6.2: Run build and verify**

```bash
cd web && npm run build
```

- [ ] **Step 6.3: Commit**

```bash
git add web/src/components/mod014/InventoryTab.tsx
git commit -m "fix(ui): hide Procurement tab from VIEWER role (2-layer read-only)"
```

---

## Task 7: Fix VIEWER UI — Hide Decommission Tab (EquipmentTab.tsx)

**Files:**
- Modify: `web/src/components/mod014/EquipmentTab.tsx:88-106`
- Test: Playwright E2E verify VIEWER doesn't see Decommission tab

- [ ] **Step 7.1: Fix showDecommissionTab logic**

```tsx
// In EquipmentTab.tsx, change line 103:
const showDecommissionTab = canDecommission;  // Remove || isViewer
```

- [ ] **Step 7.2: Run build and verify**

```bash
cd web && npm run build
```

- [ ] **Step 7.3: Commit**

```bash
git add web/src/components/mod014/EquipmentTab.tsx
git commit -m "fix(ui): hide Decommission tab from VIEWER role (2-layer read-only)"
```

---

## Task 8: Add Error Boundary for Lazy IQC Tabs

**Files:**
- Modify: `web/src/pages/IqcPage.tsx` (wrap each Suspense with ErrorBoundary)
- Create: `web/src/components/ui/error-boundary.tsx` (if not exists)
- Test: Verify chunk load failure shows error UI not white screen

- [ ] **Step 8.1: Create ErrorBoundary component**

```tsx
// web/src/components/ui/error-boundary.tsx
'use client';
import { Component, ReactNode } from 'react';
interface Props { fallback: ReactNode; children: ReactNode; }
interface State { hasError: boolean; error: Error | null; }
export class ErrorBoundary extends Component<Props, State> {
  state: State = { hasError: false, error: null };
  static getDerivedStateFromError(error: Error) { return { hasError: true, error }; }
  render() { return this.state.hasError ? this.props.fallback : this.props.children; }
}
```

- [ ] **Step 8.2: Wrap each lazy tab in IqcPage.tsx**

```tsx
// In IqcPage.tsx, wrap each React.Suspense with <ErrorBoundary fallback={<div>Failed to load tab</div>}>
```

- [ ] **Step 7.3: Run build and verify**

```bash
cd web && npm run build
```

- [ ] **Step 7.4: Commit**

```bash
git add web/src/components/ui/error-boundary.tsx web/src/pages/IqcPage.tsx
git commit -m "fix(ui): add ErrorBoundary for lazy IQC tabs to prevent white screen on chunk failure"
```

---

## Task 9: Fix Concurrent Query Error Display

**Files:**
- Modify: `web/src/components/mod014/InventoryTab.tsx:343-364`
- Test: Verify all concurrent errors shown, not just first

- [ ] **Step 9.1: Collect and display all errors**

```tsx
// In InventoryTab.tsx, replace firstError logic:
const errors = [
  invSummaryQuery.error,
  equipmentQuery.error,
  lotsQuery.error,
  stockQuery.error,
  workflowQuery.error,
].filter(Boolean);

if (errors.length > 0) {
  return (
    <Alert variant="destructive">
      <AlertCircle className="size-4" />
      <AlertDescription>
        <ul className="list-disc pl-4 space-y-1">
          {errors.map((e, i) => <li key={i}>{extractApiErrorMessage(e, 'Unknown error')}</li>)}
        </ul>
      </AlertDescription>
    </Alert>
  );
}
```

- [ ] **Step 9.2: Run build and verify**

```bash
cd web && npm run build
```

- [ ] **Step 9.3: Commit**

```bash
git add web/src/components/mod014/InventoryTab.tsx
git commit -m "fix(ui): show all concurrent query errors instead of only first"
```

---

## Task 10: Fix logo_s3_key Double-Option Encoding

**Files:**
- Modify: `web/src/lib/api.ts` (send `undefined` for explicit null)
- Test: Verify logo clear works via updateLabSettings

- [ ] **Step 10.1: Fix api.ts updateLabSettings**

```ts
// In api.ts, updateLabSettings: send logo_s3_key as undefined to clear, null to keep
// Current: logo_s3_key: string | null
// Fix: logo_s3_key?: string | null  // optional to distinguish omit vs explicit null
```

- [ ] **Step 10.2: Run build and verify**

```bash
cd web && npm run build
```

- [ ] **Step 10.3: Commit**

```bash
git add web/src/lib/api.ts
git commit -m "fix(api): fix logo_s3_key double-option encoding for explicit null clear"
```

---

## Task 11: Add aria-label to API Status Button

**Files:**
- Modify: `web/src/layouts/AppShell.tsx:570-590`
- Test: Screen reader announces API status

- [ ] **Step 11.1: Add aria-label**

```tsx
// In AppShell.tsx, line ~570-590, add aria-label to the API status button
<Button ... aria-label={apiStatusTitle} ...>
```

- [ ] **Step 11.2: Run build and verify**

```bash
cd web && npm run build
```

- [ ] **Step 11.3: Commit**

```bash
git add web/src/layouts/AppShell.tsx
git commit -m "fix(a11y): add aria-label to API status button for screen readers"
```

---

## Task 12: Block VIEWER from IQC Export Endpoints (Rust)

**Files:**
- Modify: `crates/vietqora-api/src/routes/iqc/export.rs` (lines 1648, 2393, 2762, 3232, 3714)
- Test: Integration test `mod003_iqc_export.rs` verify VIEWER gets 403

- [ ] **Step 12.1: Add VIEWER block at start of each export handler**

```rust
// In each of the 5 export handlers in export.rs
if ctx.is_viewer() {
    return Err(ApiError::forbidden());
}
```

- [ ] **Step 12.2: Run tests**

```bash
cargo test --workspace -- --test-threads=1
# Verify mod003_iqc_export tests pass (or add new test for VIEWER block)
```

- [ ] **Step 12.3: Commit**

```bash
git add crates/vietqora-api/src/routes/iqc/export.rs
git commit -m "fix(security): block VIEWER from IQC export endpoints (5 endpoints)"
```

---

## Task 13: Fix Timing Oracle in /auth/login

**Files:**
- Modify: `crates/vietqora-api/src/routes/auth.rs:335-348`
- Test: Integration test `auth_hybrid.rs` verify constant-time failure paths

- [ ] **Step 13.1: Move equalize_failure_latency to cover ALL failure paths uniformly**

```rust
// In auth.rs, login handler: ensure constant-time comparison for all credential checks
// Use fixed-time comparison, move 120ms floor to cover unknown-user AND wrong-password paths identically
```

- [ ] **Step 13.2: Run tests**

```bash
cargo test --workspace auth_hybrid -- --test-threads=1
```

- [ ] **Step 13.3: Commit**

```bash
git add crates/vietqora-api/src/routes/auth.rs
git commit -m "fix(security): constant-time login failure paths to prevent user enumeration timing oracle"
```

---

## Task 14: Fix JWKS Crypto — Replace .expect() with Result

**Files:**
- Modify: `crates/vietqora-api/src/auth/jwks.rs:351,352,380,385,402,498-500,522,534,546,547`
- Test: Unit tests in jwks.rs verify error handling

- [ ] **Step 14.1: Replace .expect() with proper error handling**

```rust
// For each .expect() in production paths:
// - EcdsaKeyPair::generate_pkcs8 -> map_err to ApiError::internal
// - RsaKeyPair::from_pkcs8 -> map_err
// - key.sign -> map_err
// - serde_json::to_string -> map_err
```

- [ ] **Step 14.2: Run tests and clippy**

```bash
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings
```

- [ ] **Step 14.3: Commit**

```bash
git add crates/vietqora-api/src/auth/jwks.rs
git commit -m "fix(security): replace .expect() with Result in JWKS crypto production paths"
```

---

## Task 15: Fix Config .unwrap() — Use expect with Clear Message

**Files:**
- Modify: `crates/vietqora-api/src/config.rs:206,218,244`
- Test: Config loading tests

- [ ] **Step 15.1: Replace .unwrap() with expect("config: ...")**

```rust
// In config.rs, replace unwrap with expect with descriptive message
```

- [ ] **Step 15.2: Run tests and clippy**

```bash
cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings
```

- [ ] **Step 15.3: Commit**

```bash
git add crates/vietqora-api/src/config.rs
git commit -m "fix(quality): replace config .unwrap() with expect with clear messages"
```

---

## Task 16: Add Zero-PII Guards on Missing Free-Text Fields

**Files:**
- Modify: `crates/vietqora-api/src/routes/mod014_inventory.rs`, `mod011_capa.rs`, `files.rs`
- Test: Integration tests verify PII rejection

- [ ] **Step 16.1: Audit all free-text inputs (reason, note, comment) for ensure_zero_pii_text**

```bash
grep -rn "reason\|note\|comment" crates/vietqora-api/src/routes/ --include="*.rs" | grep -v test
# For each, verify ensure_zero_pii_text or normalize_optional_text is called
```

- [ ] **Step 16.2: Add guards where missing**

```rust
// Example: ensure_zero_pii_text(note)?; or normalize_optional_text(note)?;
```

- [ ] **Step 16.3: Run tests**

```bash
cargo test --workspace
```

- [ ] **Step 16.4: Commit**

```bash
git add crates/vietqora-api/src/routes/
git commit -m "fix(security): add Zero-PII guards to all free-text input fields"
```

---

## Task 17: Verify FEFO Stock Decrement FOR UPDATE

**Files:**
- Read: `crates/vietqora-api/src/routes/mod014_inventory.rs:2605-2628`
- Verify DB trigger `trg_fefo_validate_export` exists and enforces rules
- Test: Integration test `mod014_equipment_inventory.rs`

- [ ] **Step 17.1: Verify FOR UPDATE on LockedLotInfo query**

```rust
// Line 2618: verify "FOR UPDATE OF l" is present
```

- [ ] **Step 17.2: Verify DB trigger enforces negative stock, expired lot, quarantine checks**

```sql
-- In M03/M13 migration: verify trigger checks:
-- qty_on_hand + qty_delta >= 0 for EXPORT/DISCARD
-- lot.qc_status = 'ACCEPTED' before OPEN_VIAL
-- lot.expiry_date >= today, lot.open_expiry_date >= today
```

- [ ] **Step 17.3: Run tests**

```bash
cargo test --workspace mod014_equipment_inventory -- --test-threads=1
npx supabase test db --local
```

- [ ] **Step 17.4: Commit if changes needed**

---

## Task 18: Split ECharts Chunk — Lazy Import per Chart

**Files:**
- Modify: `web/src/components/mod003_iqc/IqcAnalyticsCharts.tsx` (lazy import ECharts)
- Modify: `web/src/components/mod003_iqc/IqcChartsCanvas.tsx` (lazy import ECharts)
- Modify: `web/vite.config.ts` (if needed for manualChunks)

- [ ] **Step 18.1: Convert IqcAnalyticsCharts exports to React.lazy**

```tsx
// In IqcAnalyticsCharts.tsx, wrap each canvas component:
export const CusumChartCanvas = React.lazy(() =>
  import("./IqcAnalyticsCharts").then(m => ({ default: m.CusumChartCanvas }))
);
// Similarly for YoudenChartCanvas, OpSpecsChartCanvas
```

- [ ] **Step 18.2: Ensure IqcChartsCanvas.tsx also lazy-imports ECharts**

```tsx
// In IqcChartsCanvas.tsx, move echarts imports inside component or use dynamic import
```

- [ ] **Step 18.3: Run build and verify chunk sizes**

```bash
cd web && npm run build
# Should see echarts split into ~150-180KB per chart chunk
```

- [ ] **Step 18.4: Commit**

```bash
git add web/src/components/mod003_iqc/IqcAnalyticsCharts.tsx web/src/components/mod003_iqc/IqcChartsCanvas.tsx
git commit -m "perf: split ECharts per-chart via lazy import (reduces initial IQC page ~400KB)"
```

---

## Task 19: Deduplicate docx Library — Shared Loader

**Files:**
- Create: `web/src/lib/docx-loader.ts`
- Modify: `web/src/components/mod011/capaDocxExport.ts`, `mod014/equipmentDocxExport.ts`, `mod014/inventoryDocxExport.ts`, `mod014/procurementDocxExport.ts`

- [ ] **Step 19.1: Create shared docx-loader**

```ts
// web/src/lib/docx-loader.ts
let docxPromise: Promise<any> | null = null;
export function loadDocx() {
  if (!docxPromise) docxPromise = import("docx");
  return docxPromise;
}
```

- [ ] **Step 19.2: Update all 4 export modules**

```ts
// Replace: const docx = await import("docx");
// With: const docx = await loadDocx();
```

- [ ] **Step 19.3: Run build and verify**

```bash
cd web && npm run build
# Should see docx in single shared chunk (docx-shared-*.js) ~200KB reduced
```

- [ ] **Step 19.4: Commit**

```bash
git add web/src/lib/docx-loader.ts web/src/components/mod011/capaDocxExport.ts web/src/components/mod014/equipmentDocxExport.ts web/src/components/mod014/inventoryDocxExport.ts web/src/components/mod014/procurementDocxExport.ts
git commit -m "perf: deduplicate docx library via shared loader (reduces export payloads ~200KB)"
```

---

## Task 20: Run All Quality Gates & Update HANDOFF.md

- [ ] **Step 20.1: Run pgTAP tests**

```bash
npx supabase db reset --local && npx supabase test db --local
# Expected: 9 test files, 169 tests PASS
```

- [ ] **Step 20.2: Run cargo fmt --all -- --check**

```bash
cargo fmt --all -- --check
# Expected: Exit 0 (no diff)
```

- [ ] **Step 20.3: Run cargo clippy --workspace --all-targets -- -D warnings**

```bash
cargo clippy --workspace --all-targets -- -D warnings
# Expected: Exit 0 (0 warnings)
```

- [ ] **Step 20.4: Run cargo test --workspace -- --test-threads=1**

```bash
RUST_TEST_THREADS=1 cargo test --workspace -- --test-threads=1
# Expected: 154/154 passed, 0 failed
```

- [ ] **Step 20.5: Run frontend build**

```bash
cd web && npx tsc --noEmit && npm run build
# Expected: Exit 0, chunks < 500KB (except maybe react-vendor)
```

- [ ] **Step 20.6: Update HANDOFF.md**

```markdown
# Update HANDOFF.md with:
# - Session info
# - Completed fixes (all Critical/High items)
# - Verification status (all gates green)
# - Next work items
# - Forbidden zones
```

- [ ] **Step 20.7: Commit HANDOFF.md**

```bash
git add HANDOFF.md
git commit -m "chore(handoff): update after full-project audit hardening"
```

---

## Execution Order & Dependencies

```
Phase 1 (DB - must run first, blocks CI):
  Task 1 → Task 2 → Task 3 → Task 4  (sequential, each needs db reset)

Phase 2 (Frontend Critical - can run parallel with Phase 1 after Task 1):
  Task 5 → Task 6 → Task 7 → Task 8 → Task 9 → Task 10 → Task 11

Phase 3 (Rust Backend Critical/High):
  Task 12 → Task 13 → Task 14 → Task 15 → Task 16 → Task 17

Phase 4 (Performance):
  Task 18 → Task 19  (can run anytime after Phase 1)

Phase 5 (Final Verification):
  Task 20  (must run after all above pass)
```

---

## Risk Mitigation

| Risk | Mitigation |
|------|------------|
| M12 guard change breaks other migrations | Task 1 includes full `supabase db reset` verification; pgTAP tests pin all invariants |
| knowledge_items trigger affects existing data | Trigger only fires on UPDATE/DELETE of global rows; existing data untouched |
| ECharts lazy import breaks chart rendering | Each canvas wrapped in Suspense already; ErrorBoundary added in Task 8 |
| docx-loader singleton causes issues in SSR | Vite builds SPA; singleton pattern safe for client-only dynamic imports |
| Timing oracle fix changes auth behavior | Existing integration test `lockout_5_attempts_1m_and_11_attempts_30m_across_email_and_emp_code` validates |
| VIEWER export block breaks legitimate reads | VIEWER should never export; spec says 2-layer read-only (UI + API 403) |

---

## Success Criteria

All 6 quality gates pass:
1. ✅ `npx supabase db reset --local && npx supabase test db --local` (9 pgTAP files, 169 tests)
2. ✅ `cargo fmt --all -- --check`
3. ✅ `cargo clippy --workspace --all-targets -- -D warnings`
4. ✅ `RUST_TEST_THREADS=1 cargo test --workspace -- --test-threads=1` (154 tests)
5. ✅ `cd web && npx tsc --noEmit && npm run build` (chunks < 500KB)
6. ✅ `HANDOFF.md` updated with audit results and next steps