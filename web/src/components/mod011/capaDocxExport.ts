import {
  CAPA_ACTION_TYPE_META,
  CAPA_RISK_META,
  CAPA_SOURCE_LABELS,
  CAPA_SUB_SOURCE_LABELS,
  formatDateTimeVn,
  formatDateVn,
} from "@/components/mod011/constants";
import { LAB_DEPARTMENTS } from "@/components/mod014/constants";
import type {
  CapaActionDto,
  CapaIncidentDetailDto,
  CapaIncidentDto,
  MeTenantDetail,
} from "@/lib/types";

export interface CapaDocxTemplateConfig {
  bm01Code: string;
  bm02Code: string;
  version: string;
  effectiveDate: string;
}

export const DEFAULT_CAPA_DOCX_CONFIG: CapaDocxTemplateConfig = {
  bm01Code: "XN.QTQL.025-BM.01",
  bm02Code: "XN.QTQL.025-BM.02",
  version: "1.0",
  effectiveDate: "24/11/2020",
};

const STORAGE_KEY_PREFIX = "vietqora:mod011:docx-config:";
const FONT_FAMILY = "Times New Roman";
const CHECKBOX_FONT = "Segoe UI Symbol";

/**
 * Loại bỏ ký tự điều khiển bất hợp lệ theo chuẩn XML 1.0 (`#x00-#x08`, `#x0B`, `#x0C`,
 * `#x0E-#x1F`, `#xFFFE`, `#xFFFF`) để tệp `.docx` (OOXML) luôn mở được sạch trên Word/LibreOffice.
 * Các ký tự đặc biệt XML (`&`, `<`, `>`, `"`, `'`) được thư viện `docx` escape chuẩn khi serialize.
 */
// eslint-disable-next-line no-control-regex
const INVALID_XML_CONTROL_RE = /[\u0000-\u0008\u000B\u000C\u000E-\u001F\uFFFE\uFFFF]/g;

export function sanitizeXmlText(raw: string | null | undefined): string {
  if (!raw) return "";
  return raw.replace(INVALID_XML_CONTROL_RE, "");
}

function storageKeyForTenant(tenantId: string | undefined): string | null {
  const clean = tenantId?.trim();
  return clean ? `${STORAGE_KEY_PREFIX}${clean}` : null;
}

function cleanConfigText(raw: unknown, fallback: string, maxLen = 48): string {
  if (typeof raw !== "string") return fallback;
  const trimmed = sanitizeXmlText(raw).trim().slice(0, maxLen);
  return trimmed.length > 0 ? trimmed : fallback;
}

export function loadCapaDocxConfig(tenantId: string | undefined): CapaDocxTemplateConfig {
  const key = storageKeyForTenant(tenantId);
  if (typeof window === "undefined" || !key) return { ...DEFAULT_CAPA_DOCX_CONFIG };
  try {
    const raw = window.localStorage.getItem(key);
    if (!raw) return { ...DEFAULT_CAPA_DOCX_CONFIG };
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      return { ...DEFAULT_CAPA_DOCX_CONFIG };
    }
    const rec = parsed as Partial<CapaDocxTemplateConfig>;
    return {
      bm01Code: cleanConfigText(rec.bm01Code, DEFAULT_CAPA_DOCX_CONFIG.bm01Code),
      bm02Code: cleanConfigText(rec.bm02Code, DEFAULT_CAPA_DOCX_CONFIG.bm02Code),
      version: cleanConfigText(rec.version, DEFAULT_CAPA_DOCX_CONFIG.version, 24),
      effectiveDate: cleanConfigText(
        rec.effectiveDate,
        DEFAULT_CAPA_DOCX_CONFIG.effectiveDate,
        24,
      ),
    };
  } catch {
    return { ...DEFAULT_CAPA_DOCX_CONFIG };
  }
}

export function saveCapaDocxConfig(
  tenantId: string | undefined,
  config: CapaDocxTemplateConfig,
): CapaDocxTemplateConfig {
  const sanitized: CapaDocxTemplateConfig = {
    bm01Code: cleanConfigText(config.bm01Code, DEFAULT_CAPA_DOCX_CONFIG.bm01Code),
    bm02Code: cleanConfigText(config.bm02Code, DEFAULT_CAPA_DOCX_CONFIG.bm02Code),
    version: cleanConfigText(config.version, DEFAULT_CAPA_DOCX_CONFIG.version, 24),
    effectiveDate: cleanConfigText(
      config.effectiveDate,
      DEFAULT_CAPA_DOCX_CONFIG.effectiveDate,
      24,
    ),
  };
  const key = storageKeyForTenant(tenantId);
  if (typeof window !== "undefined" && key) {
    try {
      window.localStorage.setItem(key, JSON.stringify(sanitized));
    } catch {
      // Bỏ qua nếu bộ nhớ trình duyệt bị khóa (chế độ riêng tư)
    }
  }
  return sanitized;
}

function formatDateVnInTz(iso: string | null | undefined): string {
  if (!iso) return "……/……/…………";
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) return formatDateVn(iso);
  return new Intl.DateTimeFormat("vi-VN", {
    timeZone: "Asia/Ho_Chi_Minh",
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  }).format(dt);
}

function formatDateTimeVnInTz(iso: string | null | undefined): string {
  if (!iso) return "";
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) return formatDateTimeVn(iso);
  return new Intl.DateTimeFormat("vi-VN", {
    timeZone: "Asia/Ho_Chi_Minh",
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(dt);
}

function formatDateYyyyMmDdVn(now = new Date()): string {
  const parts = new Intl.DateTimeFormat("en-CA", {
    timeZone: "Asia/Ho_Chi_Minh",
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).format(now);
  return parts.replace(/-/g, "");
}

function sanitizeFileSegment(raw: string): string {
  const cleaned = raw.trim().replace(/[^a-zA-Z0-9_-]+/g, "-").replace(/^-+|-+$/g, "");
  return cleaned || "CAPA";
}

export function buildBm01FileName(ticketCode: string): string {
  const safe = sanitizeFileSegment(ticketCode);
  return safe.toUpperCase().startsWith("SKPH-")
    ? `${safe}-BM01.docx`
    : `SKPH-${safe}-BM01.docx`;
}

export function buildBm02FileName(now = new Date()): string {
  return `So-theo-doi-SKPH-BM02-${formatDateYyyyMmDdVn(now)}.docx`;
}

function triggerBlobDownload(blob: Blob, fileName: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.style.display = "none";
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  window.setTimeout(() => URL.revokeObjectURL(url), 5000);
}

function getDepartmentLabel(code: string | null | undefined): string | null {
  if (!code) return null;
  return LAB_DEPARTMENTS.find((d) => d.code === code)?.label ?? code;
}

function splitParagraphLines(text: string): string[] {
  return text
    .replace(/\r\n/g, "\n")
    .split("\n")
    .map((l) => l.trimEnd());
}

const DOTTED_LINE_BM01 =
  "………………………………………………………………………………………………";

/**
 * Xuất Biểu mẫu 1 (`PHIẾU KHẮC PHỤC VÀ PHÒNG NGỪA`, khổ A4 dọc) khớp 100% bố cục,
 * kích thước lề/bảng, viền đơn, phông Times New Roman 13pt/15pt/11pt, giãn dòng 1.5
 * và câu chữ của mẫu gốc `docs/templates/BM01_goc.docx`.
 */
export async function exportCapaBm01Docx(params: {
  detail: CapaIncidentDetailDto;
  tenant: MeTenantDetail | undefined;
  config?: CapaDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    BorderStyle,
    Document,
    Footer,
    Header,
    Packer,
    PageNumber,
    PageOrientation,
    Paragraph,
    Table,
    TableBorders,
    TableCell,
    TableLayoutType,
    TableRow,
    TextRun,
    UnderlineType,
    VerticalAlign,
    WidthType,
  } = docx;

  const { detail, tenant } = params;
  const cfg = params.config ?? loadCapaDocxConfig(tenant?.id);

  // Kích thước chuẩn BM01_goc.docx: A4 dọc 11906 x 16838 dxa
  // Lề: top=851 (1.5cm), right=1134 (2.0cm), bottom=1134 (2.0cm), left=1418 (2.5cm)
  // Vùng in chuẩn: 11906 - 1418 - 1134 = 9354 dxa
  const pageWidth = 11906;
  const pageHeight = 16838;
  const marginTop = 851;
  const marginRight = 1134;
  const marginBottom = 1134;
  const marginLeft = 1418;
  const contentWidth = pageWidth - marginLeft - marginRight; // 9354 dxa

  const singleBorder = {
    style: BorderStyle.SINGLE,
    size: 4,
    color: "000000",
  };
  const allSingleBorders = {
    top: singleBorder,
    bottom: singleBorder,
    left: singleBorder,
    right: singleBorder,
    insideHorizontal: singleBorder,
    insideVertical: singleBorder,
  };
  const cellAllBorders = {
    top: singleBorder,
    bottom: singleBorder,
    left: singleBorder,
    right: singleBorder,
  };
  const headerCellMargins = { top: 60, bottom: 60, left: 108, right: 108 };
  const boxCellMargins = { top: 80, bottom: 80, left: 110, right: 110 };

  const run = (
    text: string,
    opts?: {
      bold?: boolean;
      italics?: boolean;
      underline?: boolean;
      size?: number;
      font?: string;
    },
  ) =>
    new TextRun({
      text: sanitizeXmlText(text),
      font: opts?.font ?? FONT_FAMILY,
      size: opts?.size ?? 26, // 13pt chuẩn thân văn bản BM01_goc
      bold: opts?.bold,
      italics: opts?.italics,
      underline: opts?.underline ? { type: UnderlineType.SINGLE } : undefined,
      color: "000000",
    });

  const checkboxRun = (checked: boolean, size = 26) =>
    run(checked ? "☑" : "☐", { font: CHECKBOX_FONT, size });

  const bodyPara = (
    children: InstanceType<typeof TextRun>[],
    opts?: {
      align?: (typeof AlignmentType)[keyof typeof AlignmentType];
      before?: number;
      after?: number;
      line?: number;
      indentLeft?: number;
    },
  ) =>
    new Paragraph({
      alignment: opts?.align,
      spacing: {
        before: opts?.before ?? 0,
        after: opts?.after ?? 0,
        line: opts?.line ?? 360, // 1.5 lines chuẩn BM01_goc
      },
      indent: opts?.indentLeft ? { left: opts.indentLeft } : undefined,
      children,
    });

  const multilineBody = (text: string, indentLeft?: number) =>
    splitParagraphLines(text).map((line) =>
      bodyPara([run(line || " ")], { indentLeft }),
    );

  const dottedFallbackParas = (count: number) =>
    Array.from({ length: count }, () => bodyPara([run(DOTTED_LINE_BM01)]));

  // =========================================================================
  // HEADER (`word/header1.xml`): Bảng 1 hàng × 2 cột viền đơn đen (tỉ lệ 5637 : 3969)
  // =========================================================================
  const hCol1 = Math.round(contentWidth * (5637 / 9606)); // ~5489 dxa
  const hCol2 = contentWidth - hCol1; // ~3865 dxa

  const docHeader = new Header({
    children: [
      new Table({
        width: { size: contentWidth, type: WidthType.DXA },
        layout: TableLayoutType.FIXED,
        borders: allSingleBorders,
        rows: [
          new TableRow({
            children: [
              new TableCell({
                width: { size: hCol1, type: WidthType.DXA },
                borders: cellAllBorders,
                margins: headerCellMargins,
                verticalAlign: VerticalAlign.CENTER,
                children: [
                  new Paragraph({
                    spacing: { before: 0, after: 0, line: 276 },
                    children: [run("Phiếu khắc phục và phòng ngừa", { size: 22 })],
                  }),
                ],
              }),
              new TableCell({
                width: { size: hCol2, type: WidthType.DXA },
                borders: cellAllBorders,
                margins: headerCellMargins,
                verticalAlign: VerticalAlign.CENTER,
                children: [
                  new Paragraph({
                    spacing: { before: 0, after: 0, line: 276 },
                    children: [run(`Mã biểu mẫu: ${cfg.bm01Code}`, { size: 22 })],
                  }),
                ],
              }),
            ],
          }),
        ],
      }),
      new Paragraph({ spacing: { before: 0, after: 0 }, children: [] }),
    ],
  });

  // =========================================================================
  // FOOTER (`word/footer1.xml`): Bảng 2 hàng × 2 cột viền đơn đen (tỉ lệ 7621 : 1667)
  // =========================================================================
  const fCol2 = Math.round(contentWidth * (1860 / 9288)); // ~1873 dxa đủ chứa "Trang 1/2"
  const fCol1 = contentWidth - fCol2;

  const docFooter = new Footer({
    children: [
      new Table({
        width: { size: contentWidth, type: WidthType.DXA },
        layout: TableLayoutType.FIXED,
        borders: allSingleBorders,
        rows: [
          new TableRow({
            children: [
              new TableCell({
                width: { size: fCol1, type: WidthType.DXA },
                borders: cellAllBorders,
                margins: headerCellMargins,
                children: [
                  new Paragraph({
                    spacing: { before: 0, after: 0 },
                    children: [run(`Phiên bản: ${cfg.version}`, { size: 22 })],
                  }),
                ],
              }),
              new TableCell({
                width: { size: fCol2, type: WidthType.DXA },
                borders: cellAllBorders,
                margins: headerCellMargins,
                children: [
                  new Paragraph({
                    alignment: AlignmentType.CENTER,
                    spacing: { before: 0, after: 0 },
                    children: [
                      run("Trang ", { size: 22 }),
                      new TextRun({
                        font: FONT_FAMILY,
                        size: 22,
                        color: "000000",
                        children: [PageNumber.CURRENT],
                      }),
                      run("/", { size: 22 }),
                      new TextRun({
                        font: FONT_FAMILY,
                        size: 22,
                        color: "000000",
                        children: [PageNumber.TOTAL_PAGES],
                      }),
                    ],
                  }),
                ],
              }),
            ],
          }),
          new TableRow({
            children: [
              new TableCell({
                columnSpan: 2,
                width: { size: contentWidth, type: WidthType.DXA },
                borders: cellAllBorders,
                margins: headerCellMargins,
                children: [
                  new Paragraph({
                    spacing: { before: 0, after: 0 },
                    children: [run(`Ngày hiệu lực: ${cfg.effectiveDate}`, { size: 22 })],
                  }),
                ],
              }),
            ],
          }),
        ],
      }),
    ],
  });

  // =========================================================================
  // PHẦN A — Mô tả chi tiết sự không phù hợp và các biện pháp xử lý tức thời
  // =========================================================================
  const deptLabel = getDepartmentLabel(detail.department);
  const sourceLabel = CAPA_SOURCE_LABELS[detail.source_type] ?? detail.source_type;
  const subSourceLabel = detail.sub_source
    ? (CAPA_SUB_SOURCE_LABELS[detail.sub_source] ?? detail.sub_source)
    : null;
  const riskLabel = CAPA_RISK_META[detail.risk_level]?.label ?? detail.risk_level;

  const metaBits = [
    sourceLabel,
    subSourceLabel,
    deptLabel ? `Bộ phận: ${deptLabel}` : null,
    `Mức độ: ${riskLabel}`,
  ].filter(Boolean);

  const linkBits: string[] = [];
  if (detail.equipment_code) {
    linkBits.push(
      detail.equipment_name
        ? `Thiết bị: ${detail.equipment_code} (${detail.equipment_name})`
        : `Thiết bị: ${detail.equipment_code}`,
    );
  }
  if (detail.inventory_lot_number) {
    linkBits.push(`Lô vật tư/hóa chất: ${detail.inventory_lot_number}`);
  }

  const partAParas: Array<InstanceType<typeof Paragraph> | InstanceType<typeof Table>> = [
    bodyPara([
      run("PHẦN A: ", { bold: true, underline: true }),
      run("Mô tả chi tiết sự không phù hợp và các biện pháp xử lý tức thời", { bold: true }),
    ]),
    bodyPara([run("1. Mô tả sự không phù hợp", { bold: true })]),
    bodyPara([run(`${detail.title}`, { bold: true })]),
    bodyPara([
      run(`(${metaBits.join(" · ")}${linkBits.length > 0 ? ` · ${linkBits.join(" · ")}` : ""})`, {
        italics: true,
        size: 24,
      }),
    ]),
    ...(detail.description?.trim()
      ? multilineBody(detail.description.trim())
      : dottedFallbackParas(3)),
    bodyPara([
      run("2. Biện pháp xử lý tức thời ", { bold: true }),
      run("(nếu có)"),
    ]),
    ...(detail.immediate_action?.trim()
      ? multilineBody(detail.immediate_action.trim())
      : dottedFallbackParas(2)),
    // Dòng Người phát hiện | Ngày (bảng 2 cột không viền cho thẳng hàng tuyệt đối)
    new Table({
      width: { size: contentWidth, type: WidthType.DXA },
      layout: TableLayoutType.FIXED,
      borders: TableBorders.NONE,
      rows: [
        new TableRow({
          cantSplit: true,
          children: [
            new TableCell({
              width: { size: Math.round(contentWidth * 0.62), type: WidthType.DXA },
              borders: TableBorders.NONE,
              margins: { top: 40, bottom: 40, left: 0, right: 80 },
              children: [
                bodyPara([
                  run("Người phát hiện: ", { bold: true }),
                  run(detail.created_by_name?.trim() || "………………………………………"),
                ]),
              ],
            }),
            new TableCell({
              width: {
                size: contentWidth - Math.round(contentWidth * 0.62),
                type: WidthType.DXA,
              },
              borders: TableBorders.NONE,
              margins: { top: 40, bottom: 40, left: 80, right: 0 },
              children: [
                bodyPara(
                  [
                    run("Ngày: ", { bold: true }),
                    run(formatDateVnInTz(detail.occurred_at ?? detail.created_at)),
                  ],
                  { align: AlignmentType.RIGHT },
                ),
              ],
            }),
          ],
        }),
      ],
    }),
  ];

  // =========================================================================
  // PHẦN B — Phần dành cho cán bộ Lãnh đạo Khoa/QLCL/QLKT
  // =========================================================================
  const pb = detail.part_b_root_cause_json;
  const whys = Array.isArray(pb?.five_why)
    ? pb.five_why
        .filter((w): w is string => typeof w === "string")
        .map((w) => w.trim())
        .filter(Boolean)
    : [];
  const fb = pb?.fishbone_5m;
  const fishEntries = [
    { label: "Con người (Man)", value: typeof fb?.man === "string" ? fb.man.trim() : "" },
    { label: "Thiết bị (Machine)", value: typeof fb?.machine === "string" ? fb.machine.trim() : "" },
    {
      label: "Hóa chất / Mẫu (Material)",
      value: typeof fb?.material === "string" ? fb.material.trim() : "",
    },
    {
      label: "Quy trình / SOP (Method)",
      value: typeof fb?.method === "string" ? fb.method.trim() : "",
    },
    {
      label: "Môi trường (Environment)",
      value: typeof fb?.environment === "string" ? fb.environment.trim() : "",
    },
  ].filter((e) => e.value.length > 0);
  const rcaSummary =
    typeof pb?.root_cause_summary === "string" ? pb.root_cause_summary.trim() : "";

  const partBParas: Array<InstanceType<typeof Paragraph> | InstanceType<typeof Table>> = [
    bodyPara(
      [
        run("PHẦN B", { bold: true, underline: true }),
        run(": Phần dành cho cán bộ Lãnh đạo Khoa/QLCL/QLKT", { bold: true }),
      ],
      { before: 120 },
    ),
    bodyPara([run("1. Phân tích nguyên nhân gốc rễ", { bold: true })]),
  ];

  if (whys.length === 0 && fishEntries.length === 0 && !rcaSummary) {
    partBParas.push(...dottedFallbackParas(4));
  } else {
    if (whys.length > 0) {
      partBParas.push(bodyPara([run("- Phân tích 5-Why:", { bold: true })], { indentLeft: 200 }));
      whys.forEach((w, idx) => {
        partBParas.push(
          bodyPara([run(`Why ${idx + 1}: `, { bold: true }), run(w)], { indentLeft: 420 }),
        );
      });
    }
    if (fishEntries.length > 0) {
      partBParas.push(
        bodyPara([run("- Phân tích biểu đồ xương cá 5M:", { bold: true })], { indentLeft: 200 }),
      );
      fishEntries.forEach((e) => {
        partBParas.push(
          bodyPara([run(`${e.label}: `, { bold: true }), run(e.value)], { indentLeft: 420 }),
        );
      });
    }
    if (rcaSummary) {
      partBParas.push(
        bodyPara([run("- Kết luận nguyên nhân gốc rễ:", { bold: true })], { indentLeft: 200 }),
        ...multilineBody(rcaSummary, 420),
      );
    }
  }

  // 2. Hành động- Kế hoạch + ô vuông Khắc phục / Phòng ngừa trên cùng 1 hàng y BM01_goc
  const hasCorrective = detail.actions.some(
    (a) => a.action_type === "CORRECTION" || a.action_type === "CORRECTIVE",
  );
  const hasPreventive = detail.actions.some((a) => a.action_type === "PREVENTIVE");

  const actTitleW = Math.round(contentWidth * 0.40);
  const actChk1W = Math.round(contentWidth * 0.30);
  const actChk2W = contentWidth - actTitleW - actChk1W;

  partBParas.push(
    new Table({
      width: { size: contentWidth, type: WidthType.DXA },
      layout: TableLayoutType.FIXED,
      borders: TableBorders.NONE,
      rows: [
        new TableRow({
          cantSplit: true,
          children: [
            new TableCell({
              width: { size: actTitleW, type: WidthType.DXA },
              borders: TableBorders.NONE,
              margins: { top: 40, bottom: 20, left: 0, right: 60 },
              children: [bodyPara([run("2. Hành động- Kế hoạch", { bold: true })])],
            }),
            new TableCell({
              width: { size: actChk1W, type: WidthType.DXA },
              borders: TableBorders.NONE,
              margins: { top: 40, bottom: 20, left: 40, right: 40 },
              children: [
                bodyPara([
                  checkboxRun(hasCorrective),
                  run(" Khắc phục", { bold: true }),
                ]),
              ],
            }),
            new TableCell({
              width: { size: actChk2W, type: WidthType.DXA },
              borders: TableBorders.NONE,
              margins: { top: 40, bottom: 20, left: 40, right: 0 },
              children: [
                bodyPara([
                  checkboxRun(hasPreventive),
                  run(" Phòng ngừa", { bold: true }),
                ]),
              ],
            }),
          ],
        }),
      ],
    }),
  );

  if (detail.actions.length === 0) {
    partBParas.push(...dottedFallbackParas(4));
  } else {
    detail.actions.forEach((act, idx) => {
      const typeLabel = CAPA_ACTION_TYPE_META[act.action_type]?.shortLabel ?? act.action_type;
      partBParas.push(
        bodyPara([run(`${idx + 1}. [${typeLabel}] `, { bold: true }), run(act.description)], {
          indentLeft: 200,
        }),
      );
    });
  }

  // 3. Thời gian thực hiện/ Người thực hiện
  partBParas.push(bodyPara([run("3. Thời gian thực hiện/ Người thực hiện", { bold: true })]));
  if (detail.actions.length === 0) {
    if (detail.assignee_name || detail.due_date) {
      partBParas.push(
        bodyPara(
          [
            run("Người phụ trách: ", { bold: true }),
            run(detail.assignee_name ?? "Chưa phân công"),
            run(" · Hạn hoàn thành: ", { bold: true }),
            run(detail.due_date ? formatDateVn(detail.due_date) : "Chưa đặt hạn"),
          ],
          { indentLeft: 200 },
        ),
      );
    } else {
      partBParas.push(...dottedFallbackParas(3));
    }
  } else {
    detail.actions.forEach((act, idx) => {
      const assigneeText = act.assignee_name?.trim() || "Chưa phân công";
      const dueText = act.due_date ? formatDateVn(act.due_date) : "Chưa đặt hạn";
      const doneText = act.completed_at
        ? `Đã hoàn thành ngày ${formatDateVnInTz(act.completed_at)}`
        : "Chưa hoàn thành";
      partBParas.push(
        bodyPara(
          [
            run(`${idx + 1}. `, { bold: true }),
            run(`${act.description} — `),
            run("Người thực hiện: ", { bold: true }),
            run(`${assigneeText}; `),
            run("Hạn: ", { bold: true }),
            run(`${dueText}; `),
            run("Tiến độ: ", { bold: true }),
            run(doneText),
          ],
          { indentLeft: 200 },
        ),
      );
    });
  }

  // 4. Đánh giá hiệu quả + ô tích Đạt yêu cầu / Không đạt yêu cầu
  const isEffective = detail.effectiveness_status === "EFFECTIVE";
  const isIneffective = detail.effectiveness_status === "INEFFECTIVE";
  const effNote =
    typeof pb?.effectiveness_note === "string" ? pb.effectiveness_note.trim() : "";
  const recurrenceNote =
    typeof pb?.recurrence_check === "string" ? pb.recurrence_check.trim() : "";

  partBParas.push(
    bodyPara([run("4. Đánh giá hiệu quả", { bold: true })]),
    bodyPara(
      [
        checkboxRun(isEffective),
        run(" Đạt yêu cầu                    "),
        checkboxRun(isIneffective),
        run(" Không đạt yêu cầu"),
      ],
      { indentLeft: 420 },
    ),
    ...(effNote ? multilineBody(effNote, 200) : dottedFallbackParas(2)),
    bodyPara([run("5. Đánh giá vấn đề không lặp lại (nếu có)", { bold: true })], { before: 60 }),
    ...(recurrenceNote ? multilineBody(recurrenceNote, 200) : dottedFallbackParas(1)),
  );

  // =========================================================================
  // BẢNG XÁC NHẬN 1 HÀNG × 2 CỘT (50% / 50%) — ĐÚNG 100% TABLE #1 CỦA BM01_goc
  // =========================================================================
  const halfW = Math.round(contentWidth / 2);
  const rightHalfW = contentWidth - halfW;
  const innerHalfLeft = halfW - 220;
  const innerHalfRight = rightHalfW - 220;

  const uniqueImplementers = Array.from(
    new Set(
      [detail.assignee_name, ...detail.actions.map((a) => a.assignee_name)].filter(
        (v): v is string => Boolean(v && v.trim()),
      ),
    ),
  );
  const implementerText =
    uniqueImplementers.length > 0 ? uniqueImplementers.join(", ") : "……………………";

  const latestCompletedIso = detail.actions
    .map((a) => a.completed_at)
    .filter((v): v is string => Boolean(v))
    .sort((a, b) => Date.parse(a) - Date.parse(b))
    .at(-1);

  const isClosed = Boolean(detail.closed_at || detail.status === "CLOSED");
  const approveYes = isClosed && isEffective;
  const approveNo = isClosed && isIneffective;

  const subTwoColRow = (
    totalW: number,
    leftRuns: InstanceType<typeof TextRun>[],
    rightRuns: InstanceType<typeof TextRun>[],
    ratio = 0.62,
  ) => {
    const w1 = Math.round(totalW * ratio);
    const w2 = totalW - w1;
    return new Table({
      width: { size: totalW, type: WidthType.DXA },
      layout: TableLayoutType.FIXED,
      borders: TableBorders.NONE,
      rows: [
        new TableRow({
          children: [
            new TableCell({
              width: { size: w1, type: WidthType.DXA },
              borders: TableBorders.NONE,
              margins: { top: 20, bottom: 20, left: 0, right: 40 },
              children: [
                new Paragraph({
                  spacing: { before: 40, after: 40 },
                  children: leftRuns,
                }),
              ],
            }),
            new TableCell({
              width: { size: w2, type: WidthType.DXA },
              borders: TableBorders.NONE,
              margins: { top: 20, bottom: 20, left: 40, right: 0 },
              children: [
                new Paragraph({
                  alignment: AlignmentType.RIGHT,
                  spacing: { before: 40, after: 40 },
                  children: rightRuns,
                }),
              ],
            }),
          ],
        }),
      ],
    });
  };

  const confirmationTable = new Table({
    width: { size: contentWidth, type: WidthType.DXA },
    layout: TableLayoutType.FIXED,
    borders: allSingleBorders,
    rows: [
      new TableRow({
        cantSplit: true,
        children: [
          // Ô trái: Người báo cáo / Ngày + Người thực hiện khắc phục / Ngày hoàn thành
          new TableCell({
            width: { size: halfW, type: WidthType.DXA },
            borders: cellAllBorders,
            margins: boxCellMargins,
            verticalAlign: VerticalAlign.TOP,
            children: [
              subTwoColRow(
                innerHalfLeft,
                [run("Người báo cáo", { bold: true, size: 24 })],
                [run("Ngày", { bold: true, size: 24 })],
              ),
              new Paragraph({ spacing: { before: 120, after: 120 }, children: [] }),
              subTwoColRow(
                innerHalfLeft,
                [run(detail.created_by_name?.trim() || "…………………….", { size: 24 })],
                [run(formatDateVnInTz(detail.created_at), { size: 24 })],
              ),
              new Paragraph({ spacing: { before: 80, after: 40 }, children: [] }),
              subTwoColRow(
                innerHalfLeft,
                [run("Người thực hiện khắc phục", { bold: true, size: 24 })],
                [run("Ngày hoàn thành", { bold: true, size: 24 })],
                0.60,
              ),
              new Paragraph({ spacing: { before: 120, after: 120 }, children: [] }),
              subTwoColRow(
                innerHalfLeft,
                [run(implementerText, { size: 24 })],
                [
                  run(
                    latestCompletedIso ? formatDateVnInTz(latestCompletedIso) : "……/……/…………",
                    { size: 24 },
                  ),
                ],
                0.60,
              ),
            ],
          }),
          // Ô phải: Phê duyệt thực hiện (☐ Đồng ý  ☐ Không đồng ý) + Người phê duyệt / Ngày
          new TableCell({
            width: { size: rightHalfW, type: WidthType.DXA },
            borders: cellAllBorders,
            margins: boxCellMargins,
            verticalAlign: VerticalAlign.TOP,
            children: [
              new Paragraph({
                alignment: AlignmentType.CENTER,
                spacing: { before: 40, after: 80 },
                children: [run("Phê duyệt thực hiện", { bold: true, size: 24 })],
              }),
              subTwoColRow(
                innerHalfRight,
                [checkboxRun(approveYes, 24), run(" Đồng ý", { size: 24 })],
                [checkboxRun(approveNo, 24), run(" Không đồng ý", { size: 24 })],
                0.45,
              ),
              new Paragraph({ spacing: { before: 260, after: 160 }, children: [] }),
              subTwoColRow(
                innerHalfRight,
                [run("Người phê duyệt", { bold: true, size: 24 })],
                [run("Ngày", { bold: true, size: 24 })],
              ),
              new Paragraph({ spacing: { before: 120, after: 120 }, children: [] }),
              subTwoColRow(
                innerHalfRight,
                [run(isClosed ? "Đã phê duyệt" : "……………………...", { size: 24 })],
                [
                  run(
                    detail.closed_at ? formatDateVnInTz(detail.closed_at) : "……/……/…………",
                    { size: 24 },
                  ),
                ],
              ),
            ],
          }),
        ],
      }),
    ],
  });

  // Ghi chú cuối phiếu (y mẫu gốc lines 74–77)
  const reopenCount = Array.isArray(pb?.reopen_history) ? pb.reopen_history.length : 0;
  const noteBits: string[] = [];
  if (detail.evidence_files.length > 0) {
    noteBits.push(`Kèm ${detail.evidence_files.length} tệp minh chứng điện tử.`);
  }
  if (reopenCount > 0) {
    const lastReopen = pb?.reopen_history?.[reopenCount - 1];
    noteBits.push(
      `Đã mở lại hồ sơ ${reopenCount} lần${lastReopen?.reason ? ` (${lastReopen.reason})` : ""}.`,
    );
  }

  const noteParas: InstanceType<typeof Paragraph>[] =
    noteBits.length > 0
      ? [
          new Paragraph({
            keepNext: true,
            spacing: { before: 80, after: 0, line: 360 },
            children: [run("Ghi chú: ", { bold: false }), run(noteBits.join(" "))],
          }),
          new Paragraph({
            keepNext: true,
            spacing: { before: 0, after: 0, line: 360 },
            children: [run(DOTTED_LINE_BM01)],
          }),
        ]
      : [
          new Paragraph({
            keepNext: true,
            spacing: { before: 80, after: 0, line: 360 },
            children: [run("Ghi chú:  …………………………………………………………………………………")],
          }),
          new Paragraph({
            keepNext: true,
            spacing: { before: 0, after: 0, line: 360 },
            children: [run(DOTTED_LINE_BM01)],
          }),
        ];

  // Dòng ký tên cuối trang: Người phê duyệt | Người lập (13pt đậm y BM01_goc line 78)
  const footerSignTable = new Table({
    width: { size: contentWidth, type: WidthType.DXA },
    layout: TableLayoutType.FIXED,
    borders: TableBorders.NONE,
    rows: [
      new TableRow({
        cantSplit: true,
        children: [
          new TableCell({
            width: { size: halfW, type: WidthType.DXA },
            borders: TableBorders.NONE,
            margins: { top: 120, bottom: 40, left: 0, right: 80 },
            children: [
              bodyPara([run("Người phê duyệt", { bold: true })], {
                align: AlignmentType.CENTER,
              }),
              bodyPara([run("(Ký và ghi rõ họ tên)", { italics: true, size: 22 })], {
                align: AlignmentType.CENTER,
                after: 480,
              }),
            ],
          }),
          new TableCell({
            width: { size: rightHalfW, type: WidthType.DXA },
            borders: TableBorders.NONE,
            margins: { top: 120, bottom: 40, left: 80, right: 0 },
            children: [
              bodyPara([run("Người lập", { bold: true })], {
                align: AlignmentType.CENTER,
              }),
              bodyPara([run("(Ký và ghi rõ họ tên)", { italics: true, size: 22 })], {
                align: AlignmentType.CENTER,
                after: 480,
              }),
            ],
          }),
        ],
      }),
    ],
  });

  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: `Phiếu Khắc phục và Phòng ngừa ${detail.ticket_code}`,
    styles: {
      default: {
        document: {
          run: {
            font: FONT_FAMILY,
            size: 26,
            color: "000000",
          },
        },
      },
    },
    sections: [
      {
        properties: {
          page: {
            size: {
              orientation: PageOrientation.PORTRAIT,
              width: pageWidth,
              height: pageHeight,
            },
            margin: {
              top: marginTop,
              right: marginRight,
              bottom: marginBottom,
              left: marginLeft,
              header: 426,
              footer: 128,
              gutter: 0,
            },
          },
        },
        headers: { default: docHeader },
        footers: { default: docFooter },
        children: [
          bodyPara([run("PHIẾU KHẮC PHỤC VÀ PHÒNG NGỪA", { bold: true, size: 30 })], {
            align: AlignmentType.CENTER,
            before: 40,
            after: 60,
          }),
          bodyPara([run(`Số: ${detail.ticket_code?.trim() || "SKPH-………"}`)], {
            align: AlignmentType.CENTER,
            after: 80,
          }),
          ...partAParas,
          ...partBParas,
          new Paragraph({ spacing: { before: 100, after: 40 }, children: [] }),
          confirmationTable,
          ...noteParas,
          footerSignTable,
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const fileName = buildBm01FileName(detail.ticket_code);
  triggerBlobDownload(blob, fileName);
  return fileName;
}

export interface CapaBm02RowInput {
  incident: CapaIncidentDto;
  actions: CapaActionDto[];
}

/**
 * Xuất Biểu mẫu 2 (`SỔ THEO DÕI SỰ KHÔNG PHÙ HỢP`, khổ A4 ngang Landscape) khớp 100% bố cục,
 * bảng Header/Footer 2 cột, tiêu đề trong Header, bảng 2 tầng tiêu đề 6+2=8 cột đúng tỷ lệ độ rộng,
 * viền dọc liền + viền ngang chấm (`dotted`) giữa các dòng dữ liệu theo `docs/templates/BM02_goc.docx`.
 */
export async function exportCapaBm02Docx(params: {
  rows: CapaBm02RowInput[];
  tenant: MeTenantDetail | undefined;
  config?: CapaDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    BorderStyle,
    Document,
    Footer,
    Header,
    HeightRule,
    Packer,
    PageNumber,
    PageOrientation,
    Paragraph,
    Table,
    TableCell,
    TableLayoutType,
    TableRow,
    TextRun,
    VerticalAlign,
    WidthType,
  } = docx;

  const { rows, tenant } = params;
  const cfg = params.config ?? loadCapaDocxConfig(tenant?.id);

  // Khớp chính xác 100% thông số BM02_goc.docx:
  // w:pgSz w="15840" h="12240" orient="landscape"
  // w:pgMar top="295" right="340" bottom="1134" left="1361" header="720"
  // Header/Footer rộng 15168 dxa, bảng chính rộng 14885 dxa, cùng tblInd="-743" dxa
  const portraitWidth = 12240;
  const portraitHeight = 15840;
  const tblIndent = { size: -743, type: WidthType.DXA };
  const hfWidth = 15168;
  const colWidths = [993, 1276, 3402, 1559, 1842, 1277, 1275, 3261];
  const tableWidth = colWidths.reduce((a, b) => a + b, 0); // 14885 dxa

  const singleBorder = {
    style: BorderStyle.SINGLE,
    size: 4,
    color: "000000",
  };
  const dottedBorder = {
    style: BorderStyle.DOTTED,
    size: 4,
    color: "000000",
  };
  const allSingleTableBorders = {
    top: singleBorder,
    bottom: singleBorder,
    left: singleBorder,
    right: singleBorder,
    insideHorizontal: singleBorder,
    insideVertical: singleBorder,
  };
  const cellAllSingle = {
    top: singleBorder,
    bottom: singleBorder,
    left: singleBorder,
    right: singleBorder,
  };
  const headerFooterMargins = { top: 60, bottom: 60, left: 108, right: 108 };
  const tableCellMargins = { top: 60, bottom: 60, left: 80, right: 80 };

  const run = (
    text: string,
    opts?: { bold?: boolean; italics?: boolean; size?: number },
  ) =>
    new TextRun({
      text: sanitizeXmlText(text),
      font: FONT_FAMILY,
      size: opts?.size ?? 22, // 11pt cho dữ liệu dễ đọc trong 8 cột
      bold: opts?.bold,
      italics: opts?.italics,
      color: "000000",
    });

  // =========================================================================
  // HEADER (`word/header1.xml`): Bảng 1×2 đúng 10207 + 4961 = 15168 dxa + Tiêu đề 14pt đậm căn giữa
  // =========================================================================
  const hCol1 = 10207;
  const hCol2 = 4961;

  const docHeader = new Header({
    children: [
      new Table({
        width: { size: hfWidth, type: WidthType.DXA },
        indent: tblIndent,
        layout: TableLayoutType.FIXED,
        borders: allSingleTableBorders,
        rows: [
          new TableRow({
            children: [
              new TableCell({
                width: { size: hCol1, type: WidthType.DXA },
                borders: cellAllSingle,
                margins: headerFooterMargins,
                verticalAlign: VerticalAlign.CENTER,
                children: [
                  new Paragraph({
                    spacing: { before: 0, after: 0, line: 276 },
                    children: [run("Sổ theo dõi sự không phù hợp", { size: 22 })],
                  }),
                ],
              }),
              new TableCell({
                width: { size: hCol2, type: WidthType.DXA },
                borders: cellAllSingle,
                margins: headerFooterMargins,
                verticalAlign: VerticalAlign.CENTER,
                children: [
                  new Paragraph({
                    spacing: { before: 0, after: 0, line: 276 },
                    children: [run(`Mã biểu mẫu: ${cfg.bm02Code}`, { size: 22 })],
                  }),
                ],
              }),
            ],
          }),
        ],
      }),
      new Paragraph({
        alignment: AlignmentType.CENTER,
        spacing: { before: 100, after: 80 },
        children: [run("SỔ THEO DÕI SỰ KHÔNG PHÙ HỢP", { bold: true, size: 28 })],
      }),
    ],
  });

  // =========================================================================
  // FOOTER (`word/footer1.xml`): Bảng 2×2 đúng 11766 + 3402 = 15168 dxa viền đơn đen
  // =========================================================================
  const fCol1 = 11766;
  const fCol2 = 3402;

  const docFooter = new Footer({
    children: [
      new Table({
        width: { size: hfWidth, type: WidthType.DXA },
        indent: tblIndent,
        layout: TableLayoutType.FIXED,
        borders: allSingleTableBorders,
        rows: [
          new TableRow({
            children: [
              new TableCell({
                width: { size: fCol1, type: WidthType.DXA },
                borders: cellAllSingle,
                margins: headerFooterMargins,
                children: [
                  new Paragraph({
                    spacing: { before: 0, after: 0 },
                    children: [run(`Phiên bản: ${cfg.version}`, { size: 22 })],
                  }),
                ],
              }),
              new TableCell({
                width: { size: fCol2, type: WidthType.DXA },
                borders: cellAllSingle,
                margins: headerFooterMargins,
                children: [
                  new Paragraph({
                    alignment: AlignmentType.CENTER,
                    spacing: { before: 0, after: 0 },
                    children: [
                      run("Trang ", { size: 22 }),
                      new TextRun({
                        font: FONT_FAMILY,
                        size: 22,
                        color: "000000",
                        children: [PageNumber.CURRENT],
                      }),
                      run("/", { size: 22 }),
                      new TextRun({
                        font: FONT_FAMILY,
                        size: 22,
                        color: "000000",
                        children: [PageNumber.TOTAL_PAGES],
                      }),
                    ],
                  }),
                ],
              }),
            ],
          }),
          new TableRow({
            children: [
              new TableCell({
                columnSpan: 2,
                width: { size: hfWidth, type: WidthType.DXA },
                borders: cellAllSingle,
                margins: headerFooterMargins,
                children: [
                  new Paragraph({
                    spacing: { before: 0, after: 0 },
                    children: [run(`Ngày hiệu lực: ${cfg.effectiveDate}`, { size: 22 })],
                  }),
                ],
              }),
            ],
          }),
        ],
      }),
    ],
  });

  // =========================================================================
  // BẢNG SỔ 8 CỘT — ĐÚNG TỪNG TWIP `tblGrid` CỦA BM02_goc:
  // [993, 1276, 3402, 1559, 1842, 1277, 1275, 3261] = 14885 dxa
  // =========================================================================
  const group1Width = colWidths.slice(0, 6).reduce((a, b) => a + b, 0); // 10349 dxa
  const group2Width = colWidths[6] + colWidths[7]; // 4536 dxa

  const headerRowTier1 = new TableRow({
    tableHeader: true,
    cantSplit: true,
    children: [
      new TableCell({
        columnSpan: 6,
        width: { size: group1Width, type: WidthType.DXA },
        borders: cellAllSingle,
        margins: tableCellMargins,
        verticalAlign: VerticalAlign.CENTER,
        children: [
          new Paragraph({
            alignment: AlignmentType.CENTER,
            spacing: { before: 0, after: 0, line: 360 },
            children: [
              run("Phần dành cho người phát hiện sự không phù hợp", { bold: true, size: 26 }),
            ],
          }),
        ],
      }),
      new TableCell({
        columnSpan: 2,
        width: { size: group2Width, type: WidthType.DXA },
        borders: cellAllSingle,
        margins: tableCellMargins,
        verticalAlign: VerticalAlign.CENTER,
        children: [
          new Paragraph({
            alignment: AlignmentType.CENTER,
            spacing: { before: 0, after: 0, line: 360 },
            children: [
              run("Phần dành cho người tiếp nhận và thực hiện khắc phục", {
                bold: true,
                size: 26,
              }),
            ],
          }),
        ],
      }),
    ],
  });

  const headerRowTier2 = new TableRow({
    tableHeader: true,
    cantSplit: true,
    children: [
      // Cột 1: 2 dòng "Số" / "SKPH" y hệt BM02_goc lines 18-19 (13pt đậm)
      new TableCell({
        width: { size: colWidths[0], type: WidthType.DXA },
        borders: cellAllSingle,
        margins: tableCellMargins,
        verticalAlign: VerticalAlign.CENTER,
        children: [
          new Paragraph({
            alignment: AlignmentType.CENTER,
            spacing: { before: 0, after: 0, line: 320 },
            children: [run("Số", { bold: true, size: 26 })],
          }),
          new Paragraph({
            alignment: AlignmentType.CENTER,
            spacing: { before: 0, after: 0, line: 320 },
            children: [run("SKPH", { bold: true, size: 26 })],
          }),
        ],
      }),
      ...[
        "Ngày, giờ phát hiện",
        "Mô tả sự cố/ Sự không phù hợp",
        "Mức độ ảnh hưởng",
        "Hành động tức thì(nếu có)",
        "Người phát hiện",
        "Người tiếp nhận",
        "Hành động khắc phục được thực hiện",
      ].map(
        (label, idx) =>
          new TableCell({
            width: { size: colWidths[idx + 1], type: WidthType.DXA },
            borders: cellAllSingle,
            margins: tableCellMargins,
            verticalAlign: VerticalAlign.CENTER,
            children: [
              new Paragraph({
                alignment: AlignmentType.CENTER,
                spacing: { before: 0, after: 0, line: 320 },
                children: [run(label, { bold: true, size: 26 })],
              }),
            ],
          }),
      ),
    ],
  });

  // Đúng 16 dòng dữ liệu/trang giống 100% BM02_goc (tổng 18 hàng = 2 hàng tiêu đề + 16 hàng dữ liệu kẻ chấm ngang)
  const MIN_LOGBOOK_ROWS = 16;
  const totalDataRowCount = Math.max(rows.length, MIN_LOGBOOK_ROWS);

  const buildRowBorders = (rowIdx: number) => ({
    top: rowIdx === 0 ? singleBorder : dottedBorder,
    bottom: rowIdx === totalDataRowCount - 1 ? singleBorder : dottedBorder,
    left: singleBorder,
    right: singleBorder,
  });

  const dataRows: InstanceType<typeof TableRow>[] = [];

  for (let rowIdx = 0; rowIdx < totalDataRowCount; rowIdx += 1) {
    const rowBorders = buildRowBorders(rowIdx);
    const entry = rows[rowIdx];

    if (!entry) {
      dataRows.push(
        new TableRow({
          cantSplit: true,
          height: { value: 460, rule: HeightRule.ATLEAST },
          children: colWidths.map(
            (w) =>
              new TableCell({
                width: { size: w, type: WidthType.DXA },
                borders: rowBorders,
                margins: tableCellMargins,
                children: [new Paragraph({ spacing: { before: 0, after: 0 }, children: [] })],
              }),
          ),
        }),
      );
      continue;
    }

    const { incident, actions } = entry;
    const descParagraphs: InstanceType<typeof Paragraph>[] = [
      new Paragraph({
        spacing: { before: 0, after: 30, line: 276 },
        children: [run(incident.title, { bold: true, size: 21 })],
      }),
      ...splitParagraphLines(incident.description).map(
        (line) =>
          new Paragraph({
            spacing: { before: 0, after: 20, line: 276 },
            children: [run(line || " ", { size: 21 })],
          }),
      ),
    ];

    const rowLinkParts: string[] = [];
    if (incident.equipment_code) {
      rowLinkParts.push(
        `Thiết bị: ${incident.equipment_code}${incident.equipment_name ? ` (${incident.equipment_name})` : ""}`,
      );
    }
    if (incident.inventory_lot_number) {
      rowLinkParts.push(`Lô kho: ${incident.inventory_lot_number}`);
    }
    if (rowLinkParts.length > 0) {
      descParagraphs.push(
        new Paragraph({
          spacing: { before: 20, after: 0, line: 276 },
          children: [run(rowLinkParts.join(" · "), { italics: true, size: 19 })],
        }),
      );
    }

    const immediateParagraphs = incident.immediate_action?.trim()
      ? splitParagraphLines(incident.immediate_action.trim()).map(
          (l) =>
            new Paragraph({
              spacing: { before: 0, after: 20, line: 276 },
              children: [run(l || " ", { size: 21 })],
            }),
        )
      : [new Paragraph({ spacing: { before: 0, after: 0 }, children: [run("", { size: 21 })] })];

    const actionParagraphs =
      actions.length === 0
        ? [
            new Paragraph({
              spacing: { before: 0, after: 0, line: 276 },
              children: [
                run(
                  incident.actions_count > 0
                    ? `${incident.completed_actions_count}/${incident.actions_count} hành động`
                    : "",
                  { size: 21 },
                ),
              ],
            }),
          ]
        : actions.map((act) => {
            const typeLabel =
              CAPA_ACTION_TYPE_META[act.action_type]?.shortLabel ?? act.action_type;
            const statusSuffix = act.completed_at
              ? ` (Xong ${formatDateVnInTz(act.completed_at)})`
              : act.due_date
                ? ` (Hạn ${formatDateVn(act.due_date)})`
                : "";
            return new Paragraph({
              spacing: { before: 0, after: 30, line: 276 },
              children: [
                run(`- [${typeLabel}] `, { bold: true, size: 20 }),
                run(`${act.description}${statusSuffix}`, { size: 20 }),
              ],
            });
          });

    dataRows.push(
      new TableRow({
        cantSplit: true,
        height: { value: 460, rule: HeightRule.ATLEAST },
        children: [
          // 1. Số SKPH
          new TableCell({
            width: { size: colWidths[0], type: WidthType.DXA },
            borders: rowBorders,
            margins: tableCellMargins,
            verticalAlign: VerticalAlign.CENTER,
            children: [
              new Paragraph({
                alignment: AlignmentType.CENTER,
                spacing: { before: 0, after: 0, line: 276 },
                children: [run(incident.ticket_code, { size: 20 })],
              }),
            ],
          }),
          // 2. Ngày, giờ phát hiện
          new TableCell({
            width: { size: colWidths[1], type: WidthType.DXA },
            borders: rowBorders,
            margins: tableCellMargins,
            verticalAlign: VerticalAlign.CENTER,
            children: [
              new Paragraph({
                alignment: AlignmentType.CENTER,
                spacing: { before: 0, after: 0, line: 276 },
                children: [
                  run(formatDateTimeVnInTz(incident.occurred_at ?? incident.created_at), {
                    size: 20,
                  }),
                ],
              }),
            ],
          }),
          // 3. Mô tả sự cố/ Sự không phù hợp
          new TableCell({
            width: { size: colWidths[2], type: WidthType.DXA },
            borders: rowBorders,
            margins: tableCellMargins,
            verticalAlign: VerticalAlign.TOP,
            children: descParagraphs,
          }),
          // 4. Mức độ ảnh hưởng
          new TableCell({
            width: { size: colWidths[3], type: WidthType.DXA },
            borders: rowBorders,
            margins: tableCellMargins,
            verticalAlign: VerticalAlign.CENTER,
            children: [
              new Paragraph({
                alignment: AlignmentType.CENTER,
                spacing: { before: 0, after: 0, line: 276 },
                children: [
                  run(CAPA_RISK_META[incident.risk_level]?.label ?? incident.risk_level, {
                    size: 20,
                  }),
                ],
              }),
            ],
          }),
          // 5. Hành động tức thì (nếu có)
          new TableCell({
            width: { size: colWidths[4], type: WidthType.DXA },
            borders: rowBorders,
            margins: tableCellMargins,
            verticalAlign: VerticalAlign.TOP,
            children: immediateParagraphs,
          }),
          // 6. Người phát hiện
          new TableCell({
            width: { size: colWidths[5], type: WidthType.DXA },
            borders: rowBorders,
            margins: tableCellMargins,
            verticalAlign: VerticalAlign.CENTER,
            children: [
              new Paragraph({
                alignment: AlignmentType.CENTER,
                spacing: { before: 0, after: 0, line: 276 },
                children: [run(incident.created_by_name ?? "", { size: 20 })],
              }),
            ],
          }),
          // 7. Người tiếp nhận
          new TableCell({
            width: { size: colWidths[6], type: WidthType.DXA },
            borders: rowBorders,
            margins: tableCellMargins,
            verticalAlign: VerticalAlign.CENTER,
            children: [
              new Paragraph({
                alignment: AlignmentType.CENTER,
                spacing: { before: 0, after: 0, line: 276 },
                children: [run(incident.assignee_name ?? "", { size: 20 })],
              }),
            ],
          }),
          // 8. Hành động khắc phục được thực hiện
          new TableCell({
            width: { size: colWidths[7], type: WidthType.DXA },
            borders: rowBorders,
            margins: tableCellMargins,
            verticalAlign: VerticalAlign.TOP,
            children: actionParagraphs,
          }),
        ],
      }),
    );
  }

  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: "Sổ theo dõi sự không phù hợp",
    styles: {
      default: {
        document: {
          run: {
            font: FONT_FAMILY,
            size: 22,
            color: "000000",
          },
        },
      },
    },
    sections: [
      {
        properties: {
          page: {
            size: {
              orientation: PageOrientation.LANDSCAPE,
              // `docx` tự hoán đổi width/height khi orientation = LANDSCAPE -> truyền 12240 x 15840 ra đúng 15840 x 12240 gốc
              width: portraitWidth,
              height: portraitHeight,
            },
            margin: {
              top: 295,
              right: 340,
              bottom: 1134,
              left: 1361,
              header: 720,
              footer: 128,
              gutter: 0,
            },
          },
        },
        headers: { default: docHeader },
        footers: { default: docFooter },
        children: [
          new Table({
            width: { size: tableWidth, type: WidthType.DXA },
            indent: tblIndent,
            layout: TableLayoutType.FIXED,
            borders: {
              top: singleBorder,
              bottom: singleBorder,
              left: singleBorder,
              right: singleBorder,
              insideHorizontal: dottedBorder,
              insideVertical: singleBorder,
            },
            rows: [headerRowTier1, headerRowTier2, ...dataRows],
          }),
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const fileName = buildBm02FileName();
  triggerBlobDownload(blob, fileName);
  return fileName;
}
