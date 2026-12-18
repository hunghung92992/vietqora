export function unitLabel(mode: unknown): string {
  return mode === "PERCENT" ? "Tương đối (%)" : "Tuyệt đối";
}

export function ep17ModeLabel(mode: unknown): string {
  if (mode === "ESTABLISH_PARAMETRIC") return "Thiết lập tham số";
  if (mode === "ESTABLISH_NON_PARAMETRIC") return "Thiết lập phi tham số";
  return "Xác nhận";
}

export function loqModelLabel(mode: unknown): string {
  if (mode === "RMS") return "RMS";
  if (mode === "CV_ONLY") return "CV%";
  return "Westgard 2SD";
}

export function regMethodLabel(mode: unknown): string {
  if (mode === "DEMING") return "Deming";
  if (mode === "WEIGHTED_DEMING") return "Weighted Deming";
  return "Passing-Bablok";
}
