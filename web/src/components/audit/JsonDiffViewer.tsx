import * as React from "react";

import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";

type DiffKind = "ADDED" | "REMOVED" | "CHANGED" | "UNCHANGED";

interface DiffEntry {
  key: string;
  kind: DiffKind;
  beforeText: string;
  afterText: string;
}

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return v !== null && typeof v === "object" && !Array.isArray(v);
}

function safeFormatValue(val: unknown): string {
  if (val === undefined) return "—";
  if (val === null) return "null";
  if (typeof val === "string") return val;
  if (typeof val === "number" || typeof val === "boolean") return String(val);
  try {
    return JSON.stringify(val, null, 2);
  } catch {
    return "[Unserializable]";
  }
}

function sortKeysRecursive(val: unknown): unknown {
  if (Array.isArray(val)) {
    return val.map(sortKeysRecursive);
  }
  if (isPlainObject(val)) {
    const out: Record<string, unknown> = {};
    for (const k of Object.keys(val).sort()) {
      out[k] = sortKeysRecursive(val[k]);
    }
    return out;
  }
  return val;
}

function stableJson(val: unknown): string {
  try {
    return JSON.stringify(sortKeysRecursive(val));
  } catch {
    return "";
  }
}

function buildDiffEntries(before: unknown, after: unknown): DiffEntry[] {
  const bHasRoot = before !== null && before !== undefined;
  const aHasRoot = after !== null && after !== undefined;

  if (!bHasRoot && !aHasRoot) {
    return [];
  }

  // Nếu dữ liệu gốc là mảng hoặc giá trị đơn lẻ (không phải JSON object), hiển thị 1 dòng đối chiếu gốc
  if (
    (bHasRoot && !isPlainObject(before)) ||
    (aHasRoot && !isPlainObject(after))
  ) {
    let kind: DiffKind = "UNCHANGED";
    if (!bHasRoot && aHasRoot) kind = "ADDED";
    else if (bHasRoot && !aHasRoot) kind = "REMOVED";
    else if (stableJson(before) !== stableJson(after)) kind = "CHANGED";
    return [
      {
        key: "(root)",
        kind,
        beforeText: bHasRoot ? safeFormatValue(before) : "—",
        afterText: aHasRoot ? safeFormatValue(after) : "—",
      },
    ];
  }

  const bObj = isPlainObject(before) ? before : {};
  const aObj = isPlainObject(after) ? after : {};

  const keys = Array.from(
    new Set([...Object.keys(bObj), ...Object.keys(aObj)]),
  ).sort();

  return keys.map((key) => {
    const hasB = Object.prototype.hasOwnProperty.call(bObj, key);
    const hasA = Object.prototype.hasOwnProperty.call(aObj, key);
    const bVal = bObj[key];
    const aVal = aObj[key];

    let kind: DiffKind = "UNCHANGED";
    if (!hasB && hasA) {
      kind = "ADDED";
    } else if (hasB && !hasA) {
      kind = "REMOVED";
    } else if (stableJson(bVal) !== stableJson(aVal)) {
      kind = "CHANGED";
    }

    return {
      key,
      kind,
      beforeText: hasB ? safeFormatValue(bVal) : "—",
      afterText: hasA ? safeFormatValue(aVal) : "—",
    };
  });
}

interface JsonDiffViewerProps {
  beforeJson: unknown | null;
  afterJson: unknown | null;
}

/**
 * Hiển thị đối chiếu `Before / After (JSON Diff)` an toàn tuyệt đối chống XSS:
 * 100% nội dung JSON được render qua React text nodes (`<span>` / `<pre><code>`),
 * tuyệt đối không dùng `dangerouslySetInnerHTML` hay nội suy HTML.
 */
export function JsonDiffViewer({ beforeJson, afterJson }: JsonDiffViewerProps) {
  const [onlyChanges, setOnlyChanges] = React.useState(false);

  const entries = React.useMemo(
    () => buildDiffEntries(beforeJson, afterJson),
    [beforeJson, afterJson],
  );

  const visibleEntries = onlyChanges
    ? entries.filter((e) => e.kind !== "UNCHANGED")
    : entries;

  const changedCount = entries.filter((e) => e.kind !== "UNCHANGED").length;

  return (
    <div className="space-y-3" data-testid="json-diff-viewer">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs">
          <span className="font-semibold text-foreground">
            Đối chiếu trường thay đổi (Before / After)
          </span>
          <Badge variant="outline" className="font-mono tabular-nums">
            {changedCount} thay đổi / {entries.length} trường
          </Badge>
        </div>
        {entries.length > 0 ? (
          <label className="inline-flex cursor-pointer items-center gap-1.5 text-xs text-muted-foreground">
            <input
              type="checkbox"
              checked={onlyChanges}
              onChange={(e) => setOnlyChanges(e.target.checked)}
              className="h-3.5 w-3.5 rounded border-input accent-primary"
            />
            <span>Chỉ hiện trường thay đổi</span>
          </label>
        ) : null}
      </div>

      {entries.length === 0 ? (
        <div className="rounded-md border border-border bg-background px-3.5 py-4 text-xs text-muted-foreground">
          Bản ghi kiểm toán này không có dữ liệu JSON đính kèm.
        </div>
      ) : (
        <div
          className="clinical-table-wrap"
          role="region"
          tabIndex={0}
          aria-label="Bảng đối chiếu các trường JSON trước và sau thay đổi"
        >
          <table className="clinical-table">
            <thead>
              <tr>
                <th className="w-40">Trường</th>
                <th className="w-24">Loại</th>
                <th>Trước (Before)</th>
                <th>Sau (After)</th>
              </tr>
            </thead>
            <tbody>
              {visibleEntries.length === 0 ? (
                <tr>
                  <td
                    colSpan={4}
                    className="py-5 text-center text-xs text-muted-foreground"
                  >
                    Không có trường nào thay đổi giá trị.
                  </td>
                </tr>
              ) : (
                visibleEntries.map((row) => (
                  <tr
                    key={row.key}
                    className={cn(
                      row.kind === "ADDED" && "bg-success/5",
                      row.kind === "REMOVED" && "bg-destructive/5",
                      row.kind === "CHANGED" && "bg-warning/5",
                    )}
                  >
                    <td className="font-mono text-xs font-medium text-foreground align-top">
                      {row.key}
                    </td>
                    <td className="align-top">
                      <Badge
                        variant={
                          row.kind === "ADDED"
                            ? "success"
                            : row.kind === "REMOVED"
                              ? "destructive"
                              : row.kind === "CHANGED"
                                ? "warning"
                                : "secondary"
                        }
                      >
                        {row.kind === "ADDED"
                          ? "Thêm"
                          : row.kind === "REMOVED"
                            ? "Xóa"
                            : row.kind === "CHANGED"
                              ? "Sửa"
                              : "Giữ nguyên"}
                      </Badge>
                    </td>
                    <td className="align-top">
                      <pre className="max-w-[210px] whitespace-pre-wrap break-all font-mono text-[11px] text-muted-foreground">
                        <code>{row.beforeText}</code>
                      </pre>
                    </td>
                    <td className="align-top">
                      <pre className="max-w-[210px] whitespace-pre-wrap break-all font-mono text-[11px] text-foreground">
                        <code>{row.afterText}</code>
                      </pre>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      )}

      {/* Raw JSON snapshots side-by-side (pure text nodes) */}
      <details className="rounded-md border border-border bg-background p-3">
        <summary className="cursor-pointer text-xs font-semibold text-foreground">
          Xem JSON thô đầy đủ (Before / After)
        </summary>
        <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-2">
          <div>
            <div className="mb-1 text-[11px] font-semibold text-muted-foreground">
              before_json
            </div>
            <pre className="max-h-56 overflow-auto overscroll-contain rounded border border-border bg-card p-2.5 font-mono text-[11px] text-muted-foreground">
              <code>
                {beforeJson !== null
                  ? JSON.stringify(beforeJson, null, 2)
                  : "null"}
              </code>
            </pre>
          </div>
          <div>
            <div className="mb-1 text-[11px] font-semibold text-muted-foreground">
              after_json
            </div>
            <pre className="max-h-56 overflow-auto overscroll-contain rounded border border-border bg-card p-2.5 font-mono text-[11px] text-foreground">
              <code>
                {afterJson !== null
                  ? JSON.stringify(afterJson, null, 2)
                  : "null"}
              </code>
            </pre>
          </div>
        </div>
      </details>
    </div>
  );
}
