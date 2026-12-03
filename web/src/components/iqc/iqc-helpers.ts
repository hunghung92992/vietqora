/**
 * Pure formatting helpers retained for `LeveyJenningsChart` (reused in Phase 2 Step 2.3).
 */
export function roundHalfUp(value: number, decimals = 2): string {
  const factor = 10 ** decimals;
  const sign = value < 0 ? -1 : 1;
  const rounded =
    (sign * Math.floor(Math.abs(value) * factor + 0.5 + Number.EPSILON)) / factor;
  return rounded.toFixed(decimals);
}

export function escapeHtml(raw: string): string {
  return raw
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}
