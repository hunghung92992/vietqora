/**
 * Pure lab constants and safe formatting helpers shared across features
 * (`equipment-inventory`, `capa`, etc.) to maintain 0 cross-feature imports.
 */
export const LAB_DEPARTMENTS: { code: string; label: string }[] = [
  { code: "GENERAL", label: "Chung toàn khoa" },
  { code: "BIOCHEMISTRY", label: "Sinh hóa" },
  { code: "HEMATOLOGY", label: "Huyết học" },
  { code: "IMMUNOLOGY", label: "Miễn dịch" },
  { code: "COAGULATION", label: "Đông máu" },
  { code: "MICROBIOLOGY", label: "Vi sinh" },
  { code: "MOLECULAR", label: "Sinh học phân tử" },
  { code: "URINALYSIS", label: "Nước tiểu & Dịch" },
];

export function isSafeHttpUrl(url: string): boolean {
  return /^https?:\/\//i.test(url);
}

export function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
