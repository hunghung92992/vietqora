import {
  BM03_DAILY_ROWS,
  CALIBRATION_REVIEW_RESULT_META,
  DECONTAMINATION_POST_STATUS_LABELS,
  DECONTAMINATION_REASON_LABELS,
  DEVICE_STATUS_META,
  formatCalibrationFrequency,
  formatMaintenanceFrequency,
} from "@/features/equipment-inventory/constants";
import {
  type EquipmentDocxTemplateConfig,
  formatVnDateParts,
  formatVnDateShort,
  formatVnDateTimeShort,
  loadEquipmentDocxConfig,
  resolveTenantUnitNames,
  sanitizeFileSegment,
  sanitizeXmlText,
  triggerBlobDownload,
} from "@/features/equipment-inventory/equipmentDocxConfig";
import type {
  CalibrationDetailsJson,
  DecontaminationDetailsJson,
  EquipmentDto,
  EquipmentLogWithDeviceDto,
  MaintenanceLogDto,
  MeTenantDetail,
  UsageLogData,
} from "@/lib/types";

const FONT_FAMILY = "Times New Roman";
const CHECKBOX_FONT = "Segoe UI Symbol";

export type EquipmentLabelType = "ACTIVE_IDENT" | "NOT_IN_USE" | "OUT_OF_SERVICE";

export interface EquipmentLabelItem {
  equipment: EquipmentDto;
  labelType: EquipmentLabelType;
  dateText: string;
}

type DocxModule = typeof import("docx");

function makeHelpers(docx: DocxModule) {
  const {
    AlignmentType,
    BorderStyle,
    Footer,
    Header,
    PageNumber,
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
  const hfMargins = { top: 60, bottom: 60, left: 100, right: 100 };
  const cellMargins = { top: 60, bottom: 60, left: 80, right: 80 };

  const run = (
    text: string,
    opts?: {
      bold?: boolean;
      italics?: boolean;
      underline?: boolean;
      size?: number;
      font?: string;
      color?: string;
    },
  ) =>
    new TextRun({
      text: sanitizeXmlText(text),
      font: opts?.font ?? FONT_FAMILY,
      size: opts?.size ?? 24, // 12pt mặc định
      bold: opts?.bold,
      italics: opts?.italics,
      underline: opts?.underline ? { type: UnderlineType.SINGLE } : undefined,
      color: opts?.color ?? "000000",
    });

  const checkboxRun = (checked: boolean, size = 24) =>
    run(checked ? "☑" : "☐", { font: CHECKBOX_FONT, size });

  const diamondRun = (checked: boolean, size = 24) =>
    run(checked ? "◆" : "◇", { font: CHECKBOX_FONT, size });

  const para = (
    children: InstanceType<typeof TextRun>[],
    opts?: {
      align?: (typeof AlignmentType)[keyof typeof AlignmentType];
      before?: number;
      after?: number;
      line?: number;
      indentLeft?: number;
      keepNext?: boolean;
    },
  ) =>
    new Paragraph({
      alignment: opts?.align,
      keepNext: opts?.keepNext,
      spacing: {
        before: opts?.before ?? 0,
        after: opts?.after ?? 40,
        line: opts?.line ?? 276,
      },
      indent: opts?.indentLeft ? { left: opts.indentLeft } : undefined,
      children,
    });

  const buildHeader = (title: string, docCode: string, contentWidth: number) => {
    const col1 = Math.round(contentWidth * 0.62);
    const col2 = contentWidth - col1;
    return new Header({
      children: [
        new Table({
          width: { size: contentWidth, type: WidthType.DXA },
          layout: TableLayoutType.FIXED,
          borders: allSingleBorders,
          rows: [
            new TableRow({
              children: [
                new TableCell({
                  width: { size: col1, type: WidthType.DXA },
                  borders: cellAllBorders,
                  margins: hfMargins,
                  verticalAlign: VerticalAlign.CENTER,
                  children: [
                    new Paragraph({
                      spacing: { before: 0, after: 0 },
                      children: [run(title, { size: 22 })],
                    }),
                  ],
                }),
                new TableCell({
                  width: { size: col2, type: WidthType.DXA },
                  borders: cellAllBorders,
                  margins: hfMargins,
                  verticalAlign: VerticalAlign.CENTER,
                  children: [
                    new Paragraph({
                      spacing: { before: 0, after: 0 },
                      children: [run(`Mã tài liệu: ${docCode}`, { size: 22 })],
                    }),
                  ],
                }),
              ],
            }),
          ],
        }),
        new Paragraph({ spacing: { before: 0, after: 60 }, children: [] }),
      ],
    });
  };

  const buildFooter = (cfg: EquipmentDocxTemplateConfig, contentWidth: number) => {
    const col2 = Math.min(2600, Math.round(contentWidth * 0.22));
    const col1 = contentWidth - col2;
    return new Footer({
      children: [
        new Table({
          width: { size: contentWidth, type: WidthType.DXA },
          layout: TableLayoutType.FIXED,
          borders: allSingleBorders,
          rows: [
            new TableRow({
              children: [
                new TableCell({
                  width: { size: col1, type: WidthType.DXA },
                  borders: cellAllBorders,
                  margins: hfMargins,
                  children: [
                    new Paragraph({
                      spacing: { before: 0, after: 0 },
                      children: [run(`Phiên bản: ${cfg.version}`, { size: 22 })],
                    }),
                  ],
                }),
                new TableCell({
                  width: { size: col2, type: WidthType.DXA },
                  borders: cellAllBorders,
                  margins: hfMargins,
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
                  margins: hfMargins,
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
  };

  const buildNationalBanner = (
    orgName: string,
    deptName: string,
    locationName: string,
    contentWidth: number,
  ) => {
    const leftW = Math.round(contentWidth * 0.44);
    const rightW = contentWidth - leftW;
    const today = formatVnDateParts();
    const dateLine = locationName
      ? `${locationName}, ngày ${today.day} tháng ${today.month} năm ${today.year}`
      : `Ngày ${today.day} tháng ${today.month} năm ${today.year}`;
    return new Table({
      width: { size: contentWidth, type: WidthType.DXA },
      layout: TableLayoutType.FIXED,
      borders: TableBorders.NONE,
      rows: [
        new TableRow({
          cantSplit: true,
          children: [
            new TableCell({
              width: { size: leftW, type: WidthType.DXA },
              borders: TableBorders.NONE,
              margins: { top: 20, bottom: 20, left: 0, right: 60 },
              children: [
                para([run(orgName, { bold: true, size: 22 })], {
                  align: AlignmentType.CENTER,
                  after: 20,
                }),
                para([run(deptName, { bold: true, size: 22, underline: true })], {
                  align: AlignmentType.CENTER,
                  after: 20,
                }),
              ],
            }),
            new TableCell({
              width: { size: rightW, type: WidthType.DXA },
              borders: TableBorders.NONE,
              margins: { top: 20, bottom: 20, left: 60, right: 0 },
              children: [
                para([run("CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM", { bold: true, size: 22 })], {
                  align: AlignmentType.CENTER,
                  after: 20,
                }),
                para(
                  [run("Độc lập – Tự do – Hạnh phúc", { bold: true, size: 22, underline: true })],
                  { align: AlignmentType.CENTER, after: 40 },
                ),
                para([run(dateLine, { italics: true, size: 22 })], {
                  align: AlignmentType.CENTER,
                  after: 0,
                }),
              ],
            }),
          ],
        }),
      ],
    });
  };

  const buildTwoColumnSignature = (
    leftTitle: string,
    rightTitle: string,
    contentWidth: number,
    opts?: {
      leftTop?: string;
      rightTop?: string;
      leftSubtitle?: string;
      rightSubtitle?: string;
      compact?: boolean;
    },
  ) => {
    const half = Math.round(contentWidth / 2);
    const other = contentWidth - half;
    return new Table({
      width: { size: contentWidth, type: WidthType.DXA },
      layout: TableLayoutType.FIXED,
      borders: TableBorders.NONE,
      rows: [
        new TableRow({
          cantSplit: true,
          children: [
            new TableCell({
              width: { size: half, type: WidthType.DXA },
              borders: TableBorders.NONE,
              margins: { top: opts?.compact ? 60 : 140, bottom: 40, left: 0, right: 60 },
              children: [
                ...(opts?.leftTop
                  ? [
                      para([run(opts.leftTop, { italics: true, size: 22 })], {
                        align: AlignmentType.CENTER,
                        after: 20,
                      }),
                    ]
                  : []),
                para([run(leftTitle, { bold: true, size: 24 })], {
                  align: AlignmentType.CENTER,
                  after: 20,
                }),
                para(
                  [run(opts?.leftSubtitle ?? "(Ký và ghi rõ họ tên)", { italics: true, size: 22 })],
                  { align: AlignmentType.CENTER, after: opts?.compact ? 280 : 520 },
                ),
              ],
            }),
            new TableCell({
              width: { size: other, type: WidthType.DXA },
              borders: TableBorders.NONE,
              margins: { top: opts?.compact ? 60 : 140, bottom: 40, left: 60, right: 0 },
              children: [
                ...(opts?.rightTop
                  ? [
                      para([run(opts.rightTop, { italics: true, size: 22 })], {
                        align: AlignmentType.CENTER,
                        after: 20,
                      }),
                    ]
                  : []),
                para([run(rightTitle, { bold: true, size: 24 })], {
                  align: AlignmentType.CENTER,
                  after: 20,
                }),
                para(
                  [run(opts?.rightSubtitle ?? "(Ký và ghi rõ họ tên)", { italics: true, size: 22 })],
                  { align: AlignmentType.CENTER, after: opts?.compact ? 280 : 520 },
                ),
              ],
            }),
          ],
        }),
      ],
    });
  };

  const makeHeaderCell = (
    text: string,
    width: number,
    opts?: {
      columnSpan?: number;
      rowSpan?: number;
      size?: number;
      margins?: { top: number; bottom: number; left: number; right: number };
    },
  ) =>
    new TableCell({
      width: { size: width, type: WidthType.DXA },
      columnSpan: opts?.columnSpan,
      rowSpan: opts?.rowSpan,
      borders: cellAllBorders,
      margins: opts?.margins ?? cellMargins,
      verticalAlign: VerticalAlign.CENTER,
      shading: { fill: "F1F5F9" },
      children: [
        new Paragraph({
          alignment: AlignmentType.CENTER,
          spacing: { before: 0, after: 0 },
          children: [run(text, { bold: true, size: opts?.size ?? 22 })],
        }),
      ],
    });

  const makeDataCell = (
    text: string,
    width: number,
    opts?: {
      align?: (typeof AlignmentType)[keyof typeof AlignmentType];
      bold?: boolean;
      size?: number;
      margins?: { top: number; bottom: number; left: number; right: number };
    },
  ) =>
    new TableCell({
      width: { size: width, type: WidthType.DXA },
      borders: cellAllBorders,
      margins: opts?.margins ?? cellMargins,
      verticalAlign: VerticalAlign.CENTER,
      children: [
        new Paragraph({
          alignment: opts?.align ?? AlignmentType.LEFT,
          spacing: { before: 0, after: 0 },
          children: [run(text, { bold: opts?.bold, size: opts?.size ?? 22 })],
        }),
      ],
    });

  return {
    singleBorder,
    allSingleBorders,
    cellAllBorders,
    hfMargins,
    cellMargins,
    run,
    checkboxRun,
    diamondRun,
    para,
    buildHeader,
    buildFooter,
    buildNationalBanner,
    buildTwoColumnSignature,
    makeHeaderCell,
    makeDataCell,
  };
}

// =============================================================================
// 1. BM.03 — PHIẾU THEO DÕI SỬ DỤNG MÁY (A4 Landscape, 31 ngày + 5 tuần + Tháng)
// =============================================================================
export async function exportEquipmentBm03Docx(params: {
  equipment: EquipmentDto;
  month: string; // YYYY-MM
  usageData: UsageLogData;
  tenant: MeTenantDetail | undefined;
  config?: EquipmentDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    Document,
    Packer,
    PageOrientation,
    Table,
    TableLayoutType,
    TableRow,
    WidthType,
  } = docx;
  const h = makeHelpers(docx);
  const { equipment, month, usageData, tenant } = params;
  const cfg = params.config ?? loadEquipmentDocxConfig(tenant?.id);
  const { orgName, deptName } = resolveTenantUnitNames(tenant, cfg);

  // Landscape Letter/A4: w=15840, h=12240 (khớp mẫu gốc BM 03)
  const pageWidth = 15840;
  const pageHeight = 12240;
  const marginLeft = 1247;
  const marginRight = 1134;
  const contentWidth = pageWidth - marginLeft - marginRight;

  const [yearStr = "2026", monthStr = "01"] = month.split("-");
  const actualLabelW = 1985;
  const dayColWidths = [
    434, 434, 435, 434, 434, 435, 434, 435, 434, 434, 435, 434, 435, 434, 434, 435,
    434, 435, 434, 434, 435, 434, 435, 434, 434, 435, 434, 434, 435, 434, 435,
  ];
  const tightMargins = { top: 40, bottom: 40, left: 30, right: 30 };

  const days = Array.from({ length: 31 }, (_, i) => i + 1);
  const dailyMap = usageData.daily ?? {};
  const weeklyMap = usageData.weekly ?? {};
  const monthlyEntry = usageData.monthly ?? {};
  const customLabels = usageData.custom_labels ?? {};

  const dailyHeaderRow = new TableRow({
    tableHeader: true,
    cantSplit: true,
    children: [
      h.makeHeaderCell("Ngày", actualLabelW, { size: 18, margins: tightMargins }),
      ...days.map((d) => h.makeHeaderCell(String(d), dayColWidths[d - 1], { size: 18, margins: tightMargins })),
    ],
  });

  const dailyCheckRows = BM03_DAILY_ROWS.map(
    (item) =>
      new TableRow({
        cantSplit: true,
        children: [
          h.makeDataCell(customLabels[item.key]?.trim() || item.label, actualLabelW, {
            bold: true,
            size: 18,
            margins: tightMargins,
          }),
          ...days.map((d) => {
            const entry = dailyMap[String(d)];
            const checked = Boolean(entry?.[item.key]);
            return h.makeDataCell(checked ? "✓" : "", dayColWidths[d - 1], {
              align: AlignmentType.CENTER,
              bold: checked,
              size: 18,
              margins: tightMargins,
            });
          }),
        ],
      }),
  );

  const dailyStaffRow = new TableRow({
    cantSplit: true,
    children: [
      h.makeDataCell("Nhân viên thực hiện", actualLabelW, {
        bold: true,
        size: 18,
        margins: tightMargins,
      }),
      ...days.map((d) => {
        const staffRaw = dailyMap[String(d)]?.staff?.trim() ?? "";
        const shortStaff = staffRaw.length > 6 ? staffRaw.slice(0, 6) : staffRaw;
        return h.makeDataCell(shortStaff, dayColWidths[d - 1], {
          align: AlignmentType.CENTER,
          size: 15,
          margins: tightMargins,
        });
      }),
    ],
  });

  const dailyTable = new Table({
    width: { size: 15451, type: WidthType.DXA },
    indent: { size: -1026, type: WidthType.DXA },
    columnWidths: [actualLabelW, ...dayColWidths],
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [dailyHeaderRow, ...dailyCheckRows, dailyStaffRow],
  });

  // Bảng 2: Hàng tuần (Tuần 1..5)
  const wkColW = 2599;
  const wkActualLabelW = 2598;
  const weeks = [1, 2, 3, 4, 5];

  const weeklyTable = new Table({
    width: { size: 15593, type: WidthType.DXA },
    indent: { size: -1026, type: WidthType.DXA },
    columnWidths: [wkActualLabelW, ...weeks.map(() => wkColW)],
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [
      new TableRow({
        tableHeader: true,
        cantSplit: true,
        children: [
          h.makeHeaderCell("Hàng tuần", wkActualLabelW, { size: 20 }),
          ...weeks.map((w) => h.makeHeaderCell(`Tuần ${w}`, wkColW, { size: 20 })),
        ],
      }),
      new TableRow({
        cantSplit: true,
        children: [
          h.makeDataCell(customLabels.weekly_item?.trim() || "Rửa buồng đếm", wkActualLabelW, {
            bold: true,
            size: 20,
          }),
          ...weeks.map((w) =>
            h.makeDataCell(weeklyMap[String(w)]?.wash_chamber ? "✓ Đã thực hiện" : "", wkColW, {
              align: AlignmentType.CENTER,
              size: 20,
            }),
          ),
        ],
      }),
      new TableRow({
        cantSplit: true,
        children: [
          h.makeDataCell("Nhân viên thực hiện", wkActualLabelW, { bold: true, size: 20 }),
          ...weeks.map((w) =>
            h.makeDataCell(weeklyMap[String(w)]?.staff ?? "", wkColW, {
              align: AlignmentType.CENTER,
              size: 20,
            }),
          ),
        ],
      }),
      new TableRow({
        cantSplit: true,
        children: [
          h.makeDataCell("Ghi chú (tình trạng TTB)", wkActualLabelW, { bold: true, size: 20 }),
          ...weeks.map((w) => h.makeDataCell(weeklyMap[String(w)]?.note ?? "", wkColW, { size: 19 })),
        ],
      }),
    ],
  });

  // Bảng 3: Hàng tháng
  const mCol1 = 2574;
  const mCol2 = 5220;
  const mCol3 = 7799;

  const monthlyTable = new Table({
    width: { size: 15593, type: WidthType.DXA },
    indent: { size: -1026, type: WidthType.DXA },
    columnWidths: [mCol1, mCol2, mCol3],
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [
      new TableRow({
        tableHeader: true,
        cantSplit: true,
        children: [
          h.makeHeaderCell("Tháng", mCol1, { size: 20 }),
          h.makeHeaderCell("Ngày thực hiện", mCol2, { size: 20 }),
          h.makeHeaderCell("Nhân viên thực hiện", mCol3, { size: 20 }),
        ],
      }),
      new TableRow({
        cantSplit: true,
        children: [
          h.makeDataCell(
            customLabels.monthly_item?.trim() || "Rửa khe đếm",
            mCol1,
            { bold: true, size: 20 },
          ),
          h.makeDataCell(
            monthlyEntry.wash_aperture_date
              ? formatVnDateShort(monthlyEntry.wash_aperture_date)
              : "",
            mCol2,
            { align: AlignmentType.CENTER, size: 20 },
          ),
          h.makeDataCell(monthlyEntry.staff ?? "", mCol3, {
            align: AlignmentType.CENTER,
            size: 20,
          }),
        ],
      }),
    ],
  });

  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: `Phiếu theo dõi sử dụng máy ${sanitizeXmlText(equipment.code)} (${month})`,
    sections: [
      {
        properties: {
          page: {
            size: {
              orientation: PageOrientation.LANDSCAPE,
              width: pageHeight,
              height: pageWidth,
            },
            margin: {
              top: 227,
              right: marginRight,
              bottom: 397,
              left: marginLeft,
              header: 454,
              footer: 113,
            },
          },
        },
        headers: {
          default: h.buildHeader(
            `Phiếu theo dõi sử dụng máy (${equipment.name})`,
            cfg.bm03Code,
            contentWidth,
          ),
        },
        footers: { default: h.buildFooter(cfg, contentWidth) },
        children: [
          h.para([h.run(orgName, { bold: true, size: 22 })], { after: 0 }),
          h.para([h.run(deptName, { bold: true, size: 22 })], { after: 60 }),
          h.para([h.run("PHIẾU THEO DÕI SỬ DỤNG MÁY", { bold: true, size: 28 })], {
            align: AlignmentType.CENTER,
            after: 40,
          }),
          h.para(
            [
              h.run(`Tháng: ${monthStr}   `, { bold: true, size: 22 }),
              h.run(`Năm: ${yearStr}`, { bold: true, size: 22 }),
            ],
            { align: AlignmentType.CENTER, after: 40 },
          ),
          h.para(
            [
              h.run("Tên trang thiết bị: ", { bold: true, size: 22 }),
              h.run(`${equipment.name}        `, { size: 22 }),
              h.run("Mã số: ", { bold: true, size: 22 }),
              h.run(equipment.code, { bold: true, size: 22 }),
              ...(equipment.serial_number
                ? [h.run(`        Số seri: ${equipment.serial_number}`, { size: 22 })]
                : []),
            ],
            { after: 80 },
          ),
          dailyTable,
          h.para([], { after: 80 }),
          weeklyTable,
          h.para([], { after: 80 }),
          monthlyTable,
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const fileName = `Phieu-theo-doi-su-dung-${sanitizeFileSegment(equipment.code)}-${month}-BM03.docx`;
  triggerBlobDownload(blob, fileName);
  return fileName;
}

// =============================================================================
// 2. BM.04 — PHIẾU ĐỀ NGHỊ BẢO TRÌ SỬA CHỮA TRANG THIẾT BỊ (A4 Portrait)
// =============================================================================
export interface Bm04RequestItem {
  equipment: EquipmentDto;
  quantity?: number;
  conditionText?: string;
  note?: string;
}

export async function exportEquipmentBm04Docx(params: {
  items: Bm04RequestItem[];
  tenant: MeTenantDetail | undefined;
  config?: EquipmentDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    Document,
    Packer,
    PageOrientation,
    Table,
    TableLayoutType,
    TableRow,
    WidthType,
  } = docx;
  const h = makeHelpers(docx);
  const { items, tenant } = params;
  const cfg = params.config ?? loadEquipmentDocxConfig(tenant?.id);
  const { orgName, deptName } = resolveTenantUnitNames(tenant, cfg);

  const pageWidth = 12240;
  const pageHeight = 15840;
  const marginLeft = 1701;
  const marginRight = 1134;
  const contentWidth = pageWidth - marginLeft - marginRight;
  const colWidths = [679, 1286, 975, 1261, 1231, 1504, 1853, 724];

  const rowsToRender: Bm04RequestItem[] =
    items.length > 0 ? items : [];

  const dataRows = rowsToRender.map((it, idx) => {
    const eq = it.equipment;
    const statusText =
      it.conditionText?.trim() ||
      DEVICE_STATUS_META[eq.status]?.label ||
      eq.status;
    return new TableRow({
      cantSplit: true,
      children: [
        h.makeDataCell(String(idx + 1), colWidths[0], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(eq.name, colWidths[1], { size: 20 }),
        h.makeDataCell(eq.code, colWidths[2], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(eq.model || "", colWidths[3], { size: 20 }),
        h.makeDataCell(String(it.quantity ?? 1).padStart(2, "0"), colWidths[4], {
          align: AlignmentType.CENTER,
          size: 20,
        }),
        h.makeDataCell(eq.operating_range || "", colWidths[5], { size: 20 }),
        h.makeDataCell(statusText, colWidths[6], { size: 20 }),
        h.makeDataCell(it.note || "", colWidths[7], { size: 20 }),
      ],
    });
  });

  // Đảm bảo tối thiểu 3 dòng trống khi ít mục để ký/bổ sung tay
  const blankCount = Math.max(0, 3 - dataRows.length);
  for (let i = 0; i < blankCount; i++) {
    dataRows.push(
      new TableRow({
        cantSplit: true,
        children: colWidths.map((w, cIdx) =>
          h.makeDataCell(cIdx === 0 ? String(rowsToRender.length + i + 1) : "", w, {
            align: cIdx === 0 ? AlignmentType.CENTER : AlignmentType.LEFT,
            size: 20,
          }),
        ),
      }),
    );
  }

  const mainTable = new Table({
    width: { size: 0, type: WidthType.AUTO },
    indent: { size: 108, type: WidthType.DXA },
    columnWidths: colWidths,
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [
      new TableRow({
        tableHeader: true,
        cantSplit: true,
        children: [
          h.makeHeaderCell("STT", colWidths[0], { size: 20 }),
          h.makeHeaderCell("Trang thiết bị", colWidths[1], { size: 20 }),
          h.makeHeaderCell("Mã / kí hiệu", colWidths[2], { size: 20 }),
          h.makeHeaderCell("Model", colWidths[3], { size: 20 }),
          h.makeHeaderCell("Số lượng", colWidths[4], { size: 20 }),
          h.makeHeaderCell("Giới hạn thường dùng", colWidths[5], { size: 20 }),
          h.makeHeaderCell("Tình trạng trang thiết bị", colWidths[6], { size: 20 }),
          h.makeHeaderCell("Ghi chú", colWidths[7], { size: 20 }),
        ],
      }),
      ...dataRows,
    ],
  });

  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: "Phiếu đề nghị bảo trì sửa chữa trang thiết bị (BM.04)",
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
              top: 1134,
              right: marginRight,
              bottom: 1134,
              left: marginLeft,
              header: 720,
              footer: 720,
            },
          },
        },
        headers: {
          default: h.buildHeader(
            "Phiếu đề nghị bảo trì sửa chữa",
            cfg.bm04Code,
            contentWidth,
          ),
        },
        footers: { default: h.buildFooter(cfg, contentWidth) },
        children: [
          h.buildNationalBanner(orgName, deptName, cfg.locationName, contentWidth),
          h.para(
            [h.run("PHIẾU ĐỀ NGHỊ BẢO TRÌ SỬA CHỮA TRANG THIẾT BỊ", { bold: true, size: 28 })],
            { align: AlignmentType.CENTER, before: 160, after: 100 },
          ),
          h.para(
            [h.run("Danh mục trang thiết bị cần được bảo trì sửa chữa:", { bold: true, size: 24 })],
            { after: 80 },
          ),
          mainTable,
          h.buildTwoColumnSignature("Duyệt P. KHTH", "Trưởng khoa", contentWidth),
          h.para([h.run("Nơi nhận:", { bold: true, italics: true, size: 20 })], { after: 20 }),
          h.para([h.run("- P. KHTH;", { size: 20 })], { after: 10, indentLeft: 200 }),
          h.para([h.run("- Lưu khoa.", { size: 20 })], { after: 0, indentLeft: 200 }),
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const { stamp } = formatVnDateParts();
  const fileName = `Phieu-de-nghi-bao-tri-sua-chua-BM04-${stamp}.docx`;
  triggerBlobDownload(blob, fileName);
  return fileName;
}

// =============================================================================
// 3. BM.06 — DANH MỤC TRANG THIẾT BỊ (A4 Portrait, 5 cột)
// =============================================================================
export async function exportEquipmentBm06Docx(params: {
  items: EquipmentDto[];
  tenant: MeTenantDetail | undefined;
  config?: EquipmentDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    Document,
    HeightRule,
    Paragraph,
    Packer,
    PageOrientation,
    PageBreak,
    Table,
    TableCell,
    TableLayoutType,
    TableRow,
    TextRun,
    VerticalAlign,
    WidthType,
  } = docx;
  const h = makeHelpers(docx);
  const { items, tenant } = params;
  const cfg = params.config ?? loadEquipmentDocxConfig(tenant?.id);
  const { orgName, deptName } = resolveTenantUnitNames(tenant, cfg);

  const pageWidth = 11906;
  const pageHeight = 16838;
  const marginLeft = 850;
  const marginRight = 850;
  const contentWidth = pageWidth - marginLeft - marginRight;
  const colWidths = [650, 3650, 1600, 2056, 2250];
  const rowsPerPage = 28;
  const cellMargins = { top: 12, bottom: 12, left: 72, right: 72 };
  const rowHeight = { value: 390, rule: HeightRule.EXACT };
  const textMeasure = document.createElement("canvas").getContext("2d");
  const dataCell = (value: string, column: number) => {
    const text = sanitizeXmlText(value).replace(/\s+/g, " ").trim();
    const width = colWidths[column];
    const availableWidth = width - cellMargins.left - cellMargins.right - 36;
    const bold = column === 2;
    if (textMeasure) textMeasure.font = `${bold ? "bold " : ""}10pt "${FONT_FAMILY}"`;
    const textWidth = textMeasure ? textMeasure.measureText(text).width * 15 : text.length * 100;
    return new TableCell({
      width: { size: width, type: WidthType.DXA },
      borders: h.cellAllBorders,
      margins: cellMargins,
      verticalAlign: VerticalAlign.CENTER,
      children: [
        new Paragraph({
          alignment: [0, 2, 4].includes(column) ? AlignmentType.CENTER : AlignmentType.LEFT,
          spacing: { before: 0, after: 0 },
          children: [new TextRun({
            text, font: FONT_FAMILY, size: 20, bold,
            fitText: textWidth > availableWidth ? { width: availableWidth } : undefined,
          })],
        }),
      ],
    });
  };

  const rows = items.map((eq, idx) => {
    const maintLabel = formatMaintenanceFrequency(eq.maintenance_interval_days);
    const calPart = eq.requires_calibration
      ? ` · HC: ${formatCalibrationFrequency(eq.calibration_interval_months)}`
      : "";
    return new TableRow({
      cantSplit: true,
      height: rowHeight,
      children: [
        dataCell(String(idx + 1), 0),
        dataCell(eq.name, 1),
        dataCell(eq.code, 2),
        dataCell(eq.serial_number ? `${eq.model || "—"} (SN: ${eq.serial_number})` : eq.model || "—", 3),
        dataCell(`${maintLabel}${calPart}`, 4),
      ],
    });
  });

  const minRows = Math.max(rows.length, rowsPerPage);
  for (let i = rows.length; i < minRows; i++) {
    rows.push(
      new TableRow({
        cantSplit: true,
        height: rowHeight,
        children: colWidths.map((_, column) => dataCell(column === 0 ? String(i + 1) : "", column)),
      }),
    );
  }

  const buildTable = (pageRows: typeof rows) => new Table({
    width: { size: contentWidth, type: WidthType.DXA },
    columnWidths: colWidths,
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [
      new TableRow({
        tableHeader: true,
        cantSplit: true,
        children: [
          h.makeHeaderCell("STT", colWidths[0], { size: 20, margins: cellMargins }),
          h.makeHeaderCell("TÊN MÁY", colWidths[1], { size: 20, margins: cellMargins }),
          h.makeHeaderCell("MÃ SỐ", colWidths[2], { size: 20, margins: cellMargins }),
          h.makeHeaderCell("MODEL", colWidths[3], { size: 20, margins: cellMargins }),
          h.makeHeaderCell("THỜI GIAN BẢO TRÌ", colWidths[4], { size: 20, margins: cellMargins }),
        ],
      }),
      ...pageRows,
    ],
  });

  const today = formatVnDateParts();
  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: "Danh mục trang thiết bị (BM.06)",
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
              top: 1360,
              right: marginRight,
              bottom: 1080,
              left: marginLeft,
              header: 480,
              footer: 480,
            },
          },
        },
        headers: {
          default: h.buildHeader("Danh mục trang thiết bị", cfg.bm06Code, contentWidth),
        },
        footers: { default: h.buildFooter(cfg, contentWidth) },
        children: [
          h.para([h.run(orgName, { bold: true, size: 22 })], { after: 0 }),
          h.para([h.run(deptName, { bold: true, size: 22 })], { after: 32 }),
          h.para([h.run("DANH MỤC TRANG THIẾT BỊ", { bold: true, size: 30 })], {
            align: AlignmentType.CENTER,
            after: 72,
          }),
          ...Array.from({ length: Math.ceil(rows.length / rowsPerPage) }, (_, page) => {
            const table = buildTable(rows.slice(page * rowsPerPage, (page + 1) * rowsPerPage));
            return page === 0 ? [table] : [new Paragraph({ children: [new PageBreak()] }), table];
          }).flat(),
          h.buildTwoColumnSignature("Duyệt Trưởng khoa", "Người thực hiện", contentWidth, {
            rightTop: `Ngày ${today.day} tháng ${today.month} năm ${today.year}`,
            rightSubtitle: "(Ký tên)",
            compact: true,
          }),
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const fileName = `Danh-muc-trang-thiet-bi-BM06-${today.stamp}.docx`;
  triggerBlobDownload(blob, fileName);
  return fileName;
}

// =============================================================================
// 4. BM.07 — KẾ HOẠCH BẢO TRÌ, BẢO DƯỠNG VÀ HIỆU CHUẨN TRANG THIẾT BỊ (A4 Portrait)
// =============================================================================
export async function exportEquipmentBm07Docx(params: {
  items: EquipmentDto[];
  tenant: MeTenantDetail | undefined;
  config?: EquipmentDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    Document,
    Packer,
    PageOrientation,
    Table,
    TableLayoutType,
    TableRow,
    WidthType,
  } = docx;
  const h = makeHelpers(docx);
  const { items, tenant } = params;
  const cfg = params.config ?? loadEquipmentDocxConfig(tenant?.id);
  const { orgName, deptName } = resolveTenantUnitNames(tenant, cfg);

  const pageWidth = 12240;
  const pageHeight = 15840;
  const marginLeft = 1701;
  const marginRight = 1134;
  const contentWidth = pageWidth - marginLeft - marginRight;

  const activeItems = items.filter((e) => e.status !== "RETIRED");
  const calItems = activeItems.filter(
    (e) =>
      e.requires_calibration ||
      Boolean(e.next_calibration_date) ||
      (e.calibration_interval_months !== null && e.calibration_interval_months > 0) ||
      e.group_type === "MEASURING_TOOL",
  );
  const maintItems = activeItems.filter((e) => e.maintenance_interval_days > 0);

  // Bảng 2.1: Hiệu chuẩn (6 cột)
  const calColW = [711, 1969, 1416, 1757, 2108, 1552];
  const calRows = calItems.map((eq, idx) =>
    new TableRow({
      cantSplit: true,
      children: [
        h.makeDataCell(String(idx + 1), calColW[0], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(eq.name, calColW[1], { size: 20 }),
        h.makeDataCell(eq.code, calColW[2], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(eq.model || "—", calColW[3], { size: 20 }),
        h.makeDataCell("01", calColW[4], {
          align: AlignmentType.CENTER,
          size: 20,
        }),
        h.makeDataCell(
          formatCalibrationFrequency(eq.calibration_interval_months),
          calColW[5],
          { align: AlignmentType.CENTER, size: 20 },
        ),
      ],
    }),
  );
  if (calRows.length === 0) {
    calRows.push(
      new TableRow({
        children: calColW.map((w, i) =>
          h.makeDataCell(i === 1 ? "(Chưa có thiết bị thuộc diện hiệu chuẩn)" : "", w, { size: 20 }),
        ),
      }),
    );
  }

  const calTable = new Table({
    width: { size: 0, type: WidthType.AUTO },
    indent: { size: 108, type: WidthType.DXA },
    columnWidths: calColW,
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [
      new TableRow({
        tableHeader: true,
        cantSplit: true,
        children: [
          h.makeHeaderCell("STT", calColW[0], { size: 20 }),
          h.makeHeaderCell("Trang thiết bị", calColW[1], { size: 20 }),
          h.makeHeaderCell("Mã / kí hiệu", calColW[2], { size: 20 }),
          h.makeHeaderCell("Model", calColW[3], { size: 20 }),
          h.makeHeaderCell("Số lượng", calColW[4], { size: 20 }),
          h.makeHeaderCell("Định kỳ", calColW[5], { size: 20 }),
        ],
      }),
      ...calRows,
    ],
  });

  // Bảng 2.2: Bảo dưỡng (5 cột)
  const mColW = [843, 3118, 1944, 2034, 1574];
  const maintRows = maintItems.map((eq, idx) =>
    new TableRow({
      cantSplit: true,
      children: [
        h.makeDataCell(String(idx + 1), mColW[0], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(eq.name, mColW[1], { size: 20 }),
        h.makeDataCell(
          eq.model ? `${eq.code} (${eq.model})` : eq.code,
          mColW[2],
          { align: AlignmentType.CENTER, size: 20 },
        ),
        h.makeDataCell("01", mColW[3], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(formatMaintenanceFrequency(eq.maintenance_interval_days), mColW[4], {
          align: AlignmentType.CENTER,
          size: 20,
        }),
      ],
    }),
  );
  if (maintRows.length === 0) {
    maintRows.push(
      new TableRow({
        children: mColW.map((w, i) =>
          h.makeDataCell(i === 1 ? "(Chưa có thiết bị có chu kỳ bảo dưỡng)" : "", w, { size: 20 }),
        ),
      }),
    );
  }

  const maintTable = new Table({
    width: { size: 0, type: WidthType.AUTO },
    indent: { size: 108, type: WidthType.DXA },
    columnWidths: mColW,
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [
      new TableRow({
        tableHeader: true,
        cantSplit: true,
        children: [
          h.makeHeaderCell("STT", mColW[0], { size: 20 }),
          h.makeHeaderCell("Trang thiết bị", mColW[1], { size: 20 }),
          h.makeHeaderCell("Mã / kí hiệu", mColW[2], { size: 20 }),
          h.makeHeaderCell("Số lượng", mColW[3], { size: 20 }),
          h.makeHeaderCell("Định kỳ", mColW[4], { size: 20 }),
        ],
      }),
      ...maintRows,
    ],
  });

  const today = formatVnDateParts();
  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: `Kế hoạch bảo trì, bảo dưỡng và hiệu chuẩn trang thiết bị năm ${today.year} (BM.07)`,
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
              top: 1134,
              right: marginRight,
              bottom: 1134,
              left: marginLeft,
              header: 720,
              footer: 720,
            },
          },
        },
        headers: {
          default: h.buildHeader(
            "Kế hoạch bảo dưỡng và hiệu chuẩn trang thiết bị",
            cfg.bm07Code,
            contentWidth,
          ),
        },
        footers: { default: h.buildFooter(cfg, contentWidth) },
        children: [
          h.buildNationalBanner(orgName, deptName, cfg.locationName, contentWidth),
          h.para([h.run("KẾ HOẠCH BẢO TRÌ,", { bold: true, size: 28 })], {
            align: AlignmentType.CENTER,
            before: 140,
            after: 20,
          }),
          h.para(
            [
              h.run(
                `BẢO DƯỠNG VÀ HIỆU CHUẨN TRANG THIẾT BỊ NĂM ${today.year}`,
                { bold: true, size: 28 },
              ),
            ],
            { align: AlignmentType.CENTER, after: 100 },
          ),
          h.para(
            [
              h.run(
                "Căn cứ theo Thông tư 01/2013/TT-BYT về Hướng dẫn thực hiện quản lý chất lượng xét nghiệm tại cơ sở khám bệnh, chữa bệnh;",
                { italics: true, size: 22 },
              ),
            ],
            { after: 40 },
          ),
          h.para(
            [
              h.run(
                "Căn cứ Quyết định số 2429/QĐ-BYT của Bộ trưởng Bộ Y tế về Tiêu chí đánh giá mức chất lượng phòng xét nghiệm y học;",
                { italics: true, size: 22 },
              ),
            ],
            { after: 80 },
          ),
          h.para([h.run("1. Mục đích:", { bold: true, size: 24 })], { after: 30 }),
          h.para(
            [
              h.run(
                "Để nâng cao năng lực quản lý, đảm bảo toàn bộ trang thiết bị trong khoa hoạt động ổn định và chuẩn xác kết quả xét nghiệm.",
                { size: 23 },
              ),
            ],
            { indentLeft: 200, after: 80 },
          ),
          h.para([h.run("2. Danh mục:", { bold: true, size: 24 })], { after: 40 }),
          h.para([h.run("Trang thiết bị cần được hiệu chuẩn:", { bold: true, size: 23 })], {
            after: 40,
            keepNext: true,
          }),
          calTable,
          h.para([h.run("Trang thiết bị cần được bảo dưỡng:", { bold: true, size: 23 })], {
            before: 120,
            after: 40,
            keepNext: true,
          }),
          maintTable,
          h.para([h.run("3. Kiểm tra giám sát:", { bold: true, size: 24 })], {
            before: 120,
            after: 30,
          }),
          h.para([h.run("- Có hồ sơ kiểm định và hiệu chuẩn các trang thiết bị trong năm.", { size: 23 })], {
            indentLeft: 200,
          }),
          h.para([h.run("- Có hồ sơ lưu trữ các sự cố, tai nạn xảy ra trong phòng xét nghiệm.", { size: 23 })], {
            indentLeft: 200,
          }),
          h.para(
            [
              h.run(
                "- Đề xuất hành động thích hợp để khắc phục cũng như điều tra, cải thiện sau khi sự cố xảy ra.",
                { size: 23 },
              ),
            ],
            { indentLeft: 200 },
          ),
          h.para([h.run("- Có phiếu theo dõi bảo dưỡng dự phòng.", { size: 23 })], {
            indentLeft: 200,
            after: 80,
          }),
          h.para([h.run("4. Đề nghị:", { bold: true, size: 24 })], { after: 30 }),
          h.para(
            [
              h.run(
                "- Đề nghị Ban Giám đốc quan tâm và tạo điều kiện thuận lợi để khoa hoàn thành kế hoạch đề ra.",
                { size: 23 },
              ),
            ],
            { indentLeft: 200 },
          ),
          h.para(
            [
              h.run(
                "- Trên đây là Kế hoạch bảo trì, bảo dưỡng và hiệu chuẩn trang thiết bị Khoa Xét nghiệm, tập thể khoa phấn đấu hoàn thành kế hoạch trên.",
                { size: 23 },
              ),
            ],
            { indentLeft: 200, after: 80 },
          ),
          h.buildTwoColumnSignature("Duyệt lãnh đạo", "Trưởng khoa", contentWidth),
          h.para([h.run("Nơi nhận:", { bold: true, italics: true, size: 20 })], { after: 20 }),
          h.para([h.run("- P. KHTH;", { size: 20 })], { after: 10, indentLeft: 200 }),
          h.para([h.run("- Lưu khoa.", { size: 20 })], { after: 0, indentLeft: 200 }),
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const fileName = `Ke-hoach-bao-duong-hieu-chuan-BM07-${today.year}.docx`;
  triggerBlobDownload(blob, fileName);
  return fileName;
}

// =============================================================================
// 5. BM.08 — PHIẾU XEM XÉT HIỆU CHUẨN TRANG THIẾT BỊ (A4 Portrait, 6 cột 2 tầng)
// =============================================================================
export async function exportEquipmentBm08Docx(params: {
  equipment: EquipmentDto;
  log: MaintenanceLogDto | EquipmentLogWithDeviceDto;
  tenant: MeTenantDetail | undefined;
  config?: EquipmentDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    Document,
    Packer,
    PageOrientation,
    Table,
    TableLayoutType,
    TableRow,
    WidthType,
  } = docx;
  const h = makeHelpers(docx);
  const { equipment, log, tenant } = params;
  const cfg = params.config ?? loadEquipmentDocxConfig(tenant?.id);

  const pageWidth = 12240;
  const pageHeight = 15840;
  const marginLeft = 1701;
  const marginRight = 1134;
  const contentWidth = pageWidth - marginLeft - marginRight;
  const colWidths = [1504, 1599, 1597, 1599, 1614, 1600];

  const details = (log.details_json ?? {}) as CalibrationDetailsJson;
  const points = Array.isArray(details.points) ? details.points : [];
  const overallKey = details.overall_result;
  const overallLabel = overallKey
    ? (CALIBRATION_REVIEW_RESULT_META[overallKey]?.label ?? overallKey)
    : "";
  const calDateStr = formatVnDateShort(log.completed_at ?? log.started_at ?? log.created_at);
  const certNo = sanitizeXmlText(details.certificate_no).trim() || "…………………";

  const pointRows = points.map((pt) =>
    new TableRow({
      cantSplit: true,
      children: [
        h.makeDataCell(pt.standard_value ?? "", colWidths[0], {
          align: AlignmentType.CENTER,
          size: 21,
        }),
        h.makeDataCell(pt.indicated_value ?? "", colWidths[1], {
          align: AlignmentType.CENTER,
          size: 21,
        }),
        h.makeDataCell(pt.error_value ?? "", colWidths[2], {
          align: AlignmentType.CENTER,
          size: 21,
        }),
        h.makeDataCell(pt.passed === true ? "✓" : "", colWidths[3], {
          align: AlignmentType.CENTER,
          bold: true,
          size: 22,
        }),
        h.makeDataCell(pt.passed === false ? "✓" : "", colWidths[4], {
          align: AlignmentType.CENTER,
          bold: true,
          size: 22,
        }),
        h.makeDataCell(pt.note ?? "", colWidths[5], { size: 20 }),
      ],
    }),
  );

  const minPointRows = Math.max(pointRows.length, 6);
  for (let i = pointRows.length; i < minPointRows; i++) {
    pointRows.push(
      new TableRow({
        cantSplit: true,
        children: colWidths.map((w) => h.makeDataCell("", w, { size: 21 })),
      }),
    );
  }

  const table = new Table({
    width: { size: 0, type: WidthType.AUTO },
    indent: { size: 108, type: WidthType.DXA },
    columnWidths: colWidths,
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [
      new TableRow({
        tableHeader: true,
        cantSplit: true,
        children: [
          h.makeHeaderCell("Điểm / giá trị chuẩn", colWidths[0], { rowSpan: 2, size: 21 }),
          h.makeHeaderCell("Giá trị chỉ thị", colWidths[1], { rowSpan: 2, size: 21 }),
          h.makeHeaderCell("Sai số", colWidths[2], { rowSpan: 2, size: 21 }),
          h.makeHeaderCell("Kết quả", colWidths[3] + colWidths[4], { columnSpan: 2, size: 21 }),
          h.makeHeaderCell("Ghi chú", colWidths[5], { rowSpan: 2, size: 21 }),
        ],
      }),
      new TableRow({
        tableHeader: true,
        cantSplit: true,
        children: [
          h.makeHeaderCell("Đạt", colWidths[3], { size: 20 }),
          h.makeHeaderCell("Không đạt", colWidths[4], { size: 20 }),
        ],
      }),
      ...pointRows,
    ],
  });

  const reviewedDate = details.reviewed_at
    ? formatVnDateShort(details.reviewed_at)
    : formatVnDateShort(new Date().toISOString());

  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: `Phiếu xem xét hiệu chuẩn ${sanitizeXmlText(equipment.code)} (BM.08)`,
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
              top: 1134,
              right: marginRight,
              bottom: 1134,
              left: marginLeft,
              header: 720,
              footer: 0,
            },
          },
        },
        headers: {
          default: h.buildHeader(
            "Phiếu xem xét hiệu chuẩn trang thiết bị",
            cfg.bm08Code,
            contentWidth,
          ),
        },
        footers: { default: h.buildFooter(cfg, contentWidth) },
        children: [
          h.para(
            [h.run("PHIẾU XEM XÉT HIỆU CHUẨN TRANG THIẾT BỊ", { bold: true, size: 28 })],
            { align: AlignmentType.CENTER, before: 60, after: 140 },
          ),
          h.para([
            h.run("Tên thiết bị: ", { bold: true }),
            h.run(equipment.name),
          ]),
          h.para([
            h.run("Mã số: ", { bold: true }),
            h.run(equipment.code),
            ...(equipment.model ? [h.run(`    ·    Model: ${equipment.model}`)] : []),
          ]),
          h.para([
            h.run("Số hiệu (Chứng nhận HC / Serial): ", { bold: true }),
            h.run(certNo),
          ]),
          h.para([
            h.run("Ngày hiệu chuẩn: ", { bold: true }),
            h.run(calDateStr),
            ...(log.performed_by ? [h.run(`    ·    Đơn vị hiệu chuẩn: ${log.performed_by}`)] : []),
          ]),
          h.para([
            h.run("Kết quả hiệu chuẩn: ", { bold: true }),
            h.run(overallLabel, { bold: true }),
            ...(details.manufacturer_spec
              ? [h.run(`  (Độ chính xác NSX: ${details.manufacturer_spec})`)]
              : []),
          ]),
          ...(details.correction_factor
            ? [
                h.para([
                  h.run("Hệ số hiệu chính áp dụng (Mục 5.3.2): ", { bold: true }),
                  h.run(details.correction_factor),
                ]),
              ]
            : []),
          ...(log.notes
            ? [h.para([h.run("Nhận xét: ", { bold: true }), h.run(log.notes)], { after: 80 })]
            : [h.para([], { after: 60 })]),
          table,
          h.buildTwoColumnSignature("Người xem xét", "Người thực hiện", contentWidth, {
            leftTop: `Ngày ${reviewedDate}`,
            rightTop: `Ngày ${calDateStr}`,
            leftSubtitle: details.reviewer_name
              ? `(${details.reviewer_name})`
              : "(Ký và ghi rõ họ tên)",
            rightSubtitle: log.performed_by ? `(${log.performed_by})` : "(Ký và ghi rõ họ tên)",
          }),
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const { stamp } = formatVnDateParts();
  const fileName = `Phieu-xem-xet-hieu-chuan-${sanitizeFileSegment(equipment.code)}-BM08-${stamp}.docx`;
  triggerBlobDownload(blob, fileName);
  return fileName;
}

// =============================================================================
// 6. BM.09 — DANH SÁCH THIẾT BỊ KHÔNG SỬ DỤNG / CHỜ THANH LÝ (A4 Portrait, 7 cột)
// =============================================================================
export async function exportEquipmentBm09Docx(params: {
  items: EquipmentDto[];
  tenant: MeTenantDetail | undefined;
  config?: EquipmentDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    Document,
    Packer,
    PageOrientation,
    Table,
    TableLayoutType,
    TableRow,
    WidthType,
  } = docx;
  const h = makeHelpers(docx);
  const { items, tenant } = params;
  const cfg = params.config ?? loadEquipmentDocxConfig(tenant?.id);
  const { orgName, deptName } = resolveTenantUnitNames(tenant, cfg);

  const pageWidth = 11907;
  const pageHeight = 16839;
  const marginLeft = 1418;
  const marginRight = 1134;
  const contentWidth = pageWidth - marginLeft - marginRight;
  const colWidths = [852, 2126, 1276, 1134, 1134, 1984, 1843];

  const rows = items.map((eq, idx) => {
    const yearInUse = eq.commissioned_date ? eq.commissioned_date.slice(0, 4) : "—";
    const metaNoteBits: string[] = [];
    if (eq.qtql014_meta?.decommission_reason) {
      metaNoteBits.push(String(eq.qtql014_meta.decommission_reason));
    }
    if (eq.qtql014_meta?.last_decontamination_at) {
      metaNoteBits.push(`Đã khử nhiễm ${formatVnDateShort(eq.qtql014_meta.last_decontamination_at)}`);
    }
    return new TableRow({
      cantSplit: true,
      children: [
        h.makeDataCell(String(idx + 1), colWidths[0], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(`${eq.name} (${eq.code})`, colWidths[1], { size: 20 }),
        h.makeDataCell(eq.model || "—", colWidths[2], { size: 20 }),
        h.makeDataCell(eq.serial_number || "—", colWidths[3], { size: 20 }),
        h.makeDataCell(eq.country_of_origin || "—", colWidths[4], {
          align: AlignmentType.CENTER,
          size: 20,
        }),
        h.makeDataCell(yearInUse, colWidths[5], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(metaNoteBits.join(" · "), colWidths[6], { size: 19 }),
      ],
    });
  });

  const minRows = Math.max(rows.length, 10);
  for (let i = rows.length; i < minRows; i++) {
    rows.push(
      new TableRow({
        cantSplit: true,
        children: colWidths.map((w, cIdx) =>
          h.makeDataCell(cIdx === 0 ? String(i + 1) : "", w, {
            align: cIdx === 0 ? AlignmentType.CENTER : AlignmentType.LEFT,
            size: 20,
          }),
        ),
      }),
    );
  }

  const table = new Table({
    width: { size: 10349, type: WidthType.DXA },
    indent: { size: -318, type: WidthType.DXA },
    columnWidths: colWidths,
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [
      new TableRow({
        tableHeader: true,
        cantSplit: true,
        children: [
          h.makeHeaderCell("STT", colWidths[0], { size: 20 }),
          h.makeHeaderCell("Tên thiết bị", colWidths[1], { size: 20 }),
          h.makeHeaderCell("MODEL", colWidths[2], { size: 20 }),
          h.makeHeaderCell("Số seri", colWidths[3], { size: 20 }),
          h.makeHeaderCell("Nước sản xuất", colWidths[4], { size: 20 }),
          h.makeHeaderCell("Năm hoạt động", colWidths[5], { size: 20 }),
          h.makeHeaderCell("Ghi chú", colWidths[6], { size: 20 }),
        ],
      }),
      ...rows,
    ],
  });

  const today = formatVnDateParts();
  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: "Danh sách thiết bị không sử dụng / chờ thanh lý (BM.09)",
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
              top: 1276,
              right: marginRight,
              bottom: 851,
              left: marginLeft,
              header: 1008,
              footer: 432,
            },
          },
        },
        headers: {
          default: h.buildHeader(
            "Phiếu danh sách thiết bị không sử dụng / chờ thanh lý",
            cfg.bm09Code,
            contentWidth,
          ),
        },
        footers: { default: h.buildFooter(cfg, contentWidth) },
        children: [
          h.para([h.run(orgName, { bold: true, size: 22 })], { after: 0 }),
          h.para([h.run(deptName, { bold: true, size: 22 })], { after: 80 }),
          h.para(
            [h.run("DANH SÁCH THIẾT BỊ KHÔNG SỬ DỤNG / CHỜ THANH LÝ", { bold: true, size: 28 })],
            { align: AlignmentType.CENTER, after: 120 },
          ),
          table,
          h.buildTwoColumnSignature("Duyệt Trưởng Khoa", "Người Lập", contentWidth, {
            rightTop: `Ngày ${today.day} tháng ${today.month} năm ${today.year}`,
          }),
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const fileName = `Danh-sach-thiet-bi-cho-thanh-ly-BM09-${today.stamp}.docx`;
  triggerBlobDownload(blob, fileName);
  return fileName;
}

// =============================================================================
// 7. BM.10 — PHIẾU ĐỀ NGHỊ THANH LÝ THIẾT BỊ (A4 Portrait, khung 4 hàng × 4 cột)
// =============================================================================
export async function exportEquipmentBm10Docx(params: {
  equipment: EquipmentDto;
  tenant: MeTenantDetail | undefined;
  config?: EquipmentDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    Document,
    Packer,
    PageOrientation,
    Table,
    TableCell,
    TableLayoutType,
    TableRow,
    WidthType,
  } = docx;
  const h = makeHelpers(docx);
  const { equipment, tenant } = params;
  const cfg = params.config ?? loadEquipmentDocxConfig(tenant?.id);
  const { orgName, deptName } = resolveTenantUnitNames(tenant, cfg);

  const pageWidth = 11907;
  const pageHeight = 16839;
  const marginLeft = 1418;
  const marginRight = 1134;
  const contentWidth = pageWidth - marginLeft - marginRight;
  const colW = [2774, 2139, 2386, 2590];
  const pad = { top: 100, bottom: 100, left: 110, right: 110 };

  const meta = equipment.qtql014_meta ?? {};
  const managingUnit = meta.managing_unit?.trim() || deptName;
  const decomDateStr = meta.decommission_date
    ? formatVnDateShort(meta.decommission_date)
    : formatVnDateShort(new Date().toISOString());
  const damageText = meta.decommission_reason?.trim() || "……………………………………………………………………………………";
  const deconSuffix = meta.last_decontamination_at
    ? ` (Đã khử nhiễm ngày ${formatVnDateShort(meta.last_decontamination_at)})`
    : "";
  const otherReq = (meta.decommission_request?.trim() || "") + deconSuffix;

  const isPending = meta.director_decision === "PENDING" || !meta.director_decision;
  const isApproved = meta.director_decision === "APPROVED_TRANSFER";
  const targets = Array.isArray(meta.director_transfer_targets)
    ? meta.director_transfer_targets
    : [];
  const dirNotes = Array.isArray(meta.director_notes) ? meta.director_notes : [];

  const today = formatVnDateParts();

  const mainTable = new Table({
    width: { size: 0, type: WidthType.AUTO },
    indent: { size: -318, type: WidthType.DXA },
    columnWidths: colW,
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [
      // Hàng 1: 1. Tên thiết bị (cs=2) | 2. Loại/Sêri | 3. Mã số thiết bị
      new TableRow({
        cantSplit: true,
        children: [
          new TableCell({
            columnSpan: 2,
            width: { size: colW[0] + colW[1], type: WidthType.DXA },
            borders: h.cellAllBorders,
            margins: pad,
            children: [
              h.para([h.run("1. Tên thiết bị dụng cụ:", { bold: true, size: 22 })], { after: 30 }),
              h.para([h.run(equipment.name, { size: 22 })], { after: 0 }),
            ],
          }),
          new TableCell({
            width: { size: colW[2], type: WidthType.DXA },
            borders: h.cellAllBorders,
            margins: pad,
            children: [
              h.para([h.run("2. Loại / Sêri:", { bold: true, size: 22 })], { after: 30 }),
              h.para(
                [
                  h.run(
                    [equipment.model, equipment.serial_number].filter(Boolean).join(" / ") || "—",
                    { size: 22 },
                  ),
                ],
                { after: 0 },
              ),
            ],
          }),
          new TableCell({
            width: { size: colW[3], type: WidthType.DXA },
            borders: h.cellAllBorders,
            margins: pad,
            children: [
              h.para([h.run("3. Mã số thiết bị:", { bold: true, size: 22 })], { after: 30 }),
              h.para([h.run(equipment.code, { bold: true, size: 22 })], { after: 0 }),
            ],
          }),
        ],
      }),
      // Hàng 2: 4. Hãng SX | 5. Người quản lý | 6. Đơn vị quản lý | 7. Ngày
      new TableRow({
        cantSplit: true,
        children: [
          new TableCell({
            width: { size: colW[0], type: WidthType.DXA },
            borders: h.cellAllBorders,
            margins: pad,
            children: [
              h.para([h.run("4. Hãng sản xuất:", { bold: true, size: 22 })], { after: 30 }),
              h.para(
                [
                  h.run(
                    [equipment.manufacturer, equipment.country_of_origin]
                      .filter(Boolean)
                      .join(" · ") || "—",
                    { size: 22 },
                  ),
                ],
                { after: 0 },
              ),
            ],
          }),
          new TableCell({
            width: { size: colW[1], type: WidthType.DXA },
            borders: h.cellAllBorders,
            margins: pad,
            children: [
              h.para([h.run("5. Người quản lý:", { bold: true, size: 22 })], { after: 30 }),
              h.para([h.run(equipment.manager_name || "—", { size: 22 })], { after: 0 }),
            ],
          }),
          new TableCell({
            width: { size: colW[2], type: WidthType.DXA },
            borders: h.cellAllBorders,
            margins: pad,
            children: [
              h.para([h.run("6. Đơn vị quản lý:", { bold: true, size: 22 })], { after: 30 }),
              h.para([h.run(managingUnit, { size: 22 })], { after: 0 }),
            ],
          }),
          new TableCell({
            width: { size: colW[3], type: WidthType.DXA },
            borders: h.cellAllBorders,
            margins: pad,
            children: [
              h.para([h.run("7. Ngày:", { bold: true, size: 22 })], { after: 30 }),
              h.para([h.run(decomDateStr, { size: 22 })], { after: 0 }),
            ],
          }),
        ],
      }),
      // Hàng 3 (cs=4): 8. Tình trạng hư hỏng + 9. Yêu cầu khác + Duyệt Trưởng Khoa
      new TableRow({
        cantSplit: true,
        children: [
          new TableCell({
            columnSpan: 4,
            width: { size: contentWidth, type: WidthType.DXA },
            borders: h.cellAllBorders,
            margins: pad,
            children: [
              h.para([h.run("8. Tình trạng hư hỏng:", { bold: true, size: 23 })], { after: 40 }),
              h.para([h.run(damageText, { size: 23 })], { indentLeft: 200, after: 100 }),
              h.para([h.run("9. Yêu cầu khác:", { bold: true, size: 23 })], { after: 40 }),
              h.para(
                [h.run(otherReq.trim() || "……………………………………………………………………………………", { size: 23 })],
                { indentLeft: 200, after: 180 },
              ),
              h.para(
                [
                  h.run(
                    `Ngày ${today.day} tháng ${today.month} năm ${today.year}`,
                    { italics: true, size: 22 },
                  ),
                ],
                { align: AlignmentType.RIGHT, after: 30 },
              ),
              h.para([h.run("Duyệt Trưởng Khoa", { bold: true, size: 23 })], {
                align: AlignmentType.RIGHT,
                after: 460,
              }),
            ],
          }),
        ],
      }),
      // Hàng 4 (cs=4): 10. Lãnh đạo BV
      new TableRow({
        cantSplit: true,
        children: [
          new TableCell({
            columnSpan: 4,
            width: { size: contentWidth, type: WidthType.DXA },
            borders: h.cellAllBorders,
            margins: pad,
            children: [
              h.para([h.run("10. Lãnh đạo BV:", { bold: true, size: 23 })], { after: 60 }),
              h.para([h.checkboxRun(isPending, 23), h.run("  Chờ giải quyết", { size: 23 })], {
                indentLeft: 200,
                after: 50,
              }),
              h.para(
                [
                  h.checkboxRun(isApproved, 23),
                  h.run("  Đồng ý chuyển đến:     ", { size: 23 }),
                  h.diamondRun(targets.includes("APPRAISAL"), 23),
                  h.run(" Thẩm định      ", { size: 23 }),
                  h.diamondRun(targets.includes("REPAIR"), 23),
                  h.run(" Sửa chữa      ", { size: 23 }),
                  h.diamondRun(targets.includes("MAINTENANCE"), 23),
                  h.run(" Bảo trì", { size: 23 }),
                ],
                { indentLeft: 200, after: 60 },
              ),
              h.para(
                [h.run(`○  ${dirNotes[0]?.trim() || "………………………………………………………………………………"}`, { size: 22 })],
                { indentLeft: 400, after: 40 },
              ),
              h.para(
                [h.run(`○  ${dirNotes[1]?.trim() || "………………………………………………………………………………"}`, { size: 22 })],
                { indentLeft: 400, after: 420 },
              ),
            ],
          }),
        ],
      }),
    ],
  });

  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: `Phiếu đề nghị thanh lý thiết bị ${sanitizeXmlText(equipment.code)} (BM.10)`,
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
              top: 1276,
              right: marginRight,
              bottom: 851,
              left: marginLeft,
              header: 720,
              footer: 720,
            },
          },
        },
        headers: {
          default: h.buildHeader("Phiếu đề nghị thanh lý thiết bị", cfg.bm10Code, contentWidth),
        },
        footers: { default: h.buildFooter(cfg, contentWidth) },
        children: [
          h.para([h.run(orgName, { bold: true, size: 22 })], { after: 0 }),
          h.para([h.run(deptName, { bold: true, size: 22 })], { after: 80 }),
          h.para([h.run("PHIẾU ĐỀ NGHỊ THANH LÝ THIẾT BỊ", { bold: true, size: 30 })], {
            align: AlignmentType.CENTER,
            after: 140,
          }),
          mainTable,
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const fileName = `Phieu-de-nghi-thanh-ly-${sanitizeFileSegment(equipment.code)}-BM10-${today.stamp}.docx`;
  triggerBlobDownload(blob, fileName);
  return fileName;
}

// =============================================================================
// 8. BM.11 — PHIẾU THEO DÕI KHỬ NHIỄM TRANG THIẾT BỊ (A4 Landscape, 9 cột)
// =============================================================================
export async function exportEquipmentBm11Docx(params: {
  logs: EquipmentLogWithDeviceDto[];
  tenant: MeTenantDetail | undefined;
  config?: EquipmentDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    Document,
    Packer,
    PageOrientation,
    Table,
    TableLayoutType,
    TableRow,
    WidthType,
  } = docx;
  const h = makeHelpers(docx);
  const { logs, tenant } = params;
  const cfg = params.config ?? loadEquipmentDocxConfig(tenant?.id);
  const { orgName, deptName } = resolveTenantUnitNames(tenant, cfg);

  const pageWidth = 15840;
  const pageHeight = 12240;
  const marginLeft = 1134;
  const marginRight = 1134;
  const contentWidth = pageWidth - marginLeft - marginRight;
  const colWidths = [817, 1276, 1814, 1814, 1815, 1814, 1815, 1417, 1134];

  const rows = logs.map((log, idx) => {
    const details = (log.details_json ?? {}) as Partial<DecontaminationDetailsJson>;
    const reasonText = details.decon_reason
      ? (DECONTAMINATION_REASON_LABELS[details.decon_reason] ?? details.decon_reason)
      : "";
    const postText = details.post_status
      ? (DECONTAMINATION_POST_STATUS_LABELS[details.post_status] ?? details.post_status)
      : "";
    const timeText = formatVnDateTimeShort(log.completed_at ?? log.created_at);

    return new TableRow({
      cantSplit: true,
      children: [
        h.makeDataCell(String(idx + 1), colWidths[0], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(timeText, colWidths[1], { align: AlignmentType.CENTER, size: 19 }),
        h.makeDataCell(log.equipment_name, colWidths[2], { size: 20 }),
        h.makeDataCell(log.equipment_code, colWidths[3], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(reasonText, colWidths[4], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(details.decon_agent ?? "", colWidths[5], { size: 20 }),
        h.makeDataCell(postText, colWidths[6], { align: AlignmentType.CENTER, size: 20 }),
        h.makeDataCell(log.performed_by ?? "", colWidths[7], { size: 20 }),
        h.makeDataCell(log.notes ?? "", colWidths[8], { size: 19 }),
      ],
    });
  });

  const minRows = Math.max(rows.length, 4);
  for (let i = rows.length; i < minRows; i++) {
    rows.push(
      new TableRow({
        cantSplit: true,
        children: colWidths.map((w, cIdx) =>
          h.makeDataCell(cIdx === 0 ? String(i + 1) : "", w, {
            align: cIdx === 0 ? AlignmentType.CENTER : AlignmentType.LEFT,
            size: 20,
          }),
        ),
      }),
    );
  }

  const table = new Table({
    width: { size: 0, type: WidthType.AUTO },
    columnWidths: colWidths,
    layout: TableLayoutType.FIXED,
    borders: h.allSingleBorders,
    rows: [
      new TableRow({
        tableHeader: true,
        cantSplit: true,
        children: [
          h.makeHeaderCell("STT", colWidths[0], { size: 20 }),
          h.makeHeaderCell("Thời gian", colWidths[1], { size: 20 }),
          h.makeHeaderCell("Tên thiết bị", colWidths[2], { size: 20 }),
          h.makeHeaderCell("Mã số thiết bị", colWidths[3], { size: 20 }),
          h.makeHeaderCell("Lý do cần khử nhiễm (*)", colWidths[4], { size: 20 }),
          h.makeHeaderCell("Vật liệu dùng khử nhiễm", colWidths[5], { size: 20 }),
          h.makeHeaderCell("Trang thiết bị sau khi khử nhiễm (**)", colWidths[6], { size: 20 }),
          h.makeHeaderCell("Người thực hiện", colWidths[7], { size: 20 }),
          h.makeHeaderCell("Ghi chú", colWidths[8], { size: 20 }),
        ],
      }),
      ...rows,
    ],
  });

  const today = formatVnDateParts();
  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: "Phiếu theo dõi khử nhiễm trang thiết bị (BM.11)",
    sections: [
      {
        properties: {
          page: {
            size: {
              orientation: PageOrientation.LANDSCAPE,
              width: pageHeight,
              height: pageWidth,
            },
            margin: {
              top: 1701,
              right: marginRight,
              bottom: 1134,
              left: marginLeft,
              header: 720,
              footer: 720,
            },
          },
        },
        headers: {
          default: h.buildHeader(
            "Phiếu theo dõi khử nhiễm trang thiết bị",
            cfg.bm11Code,
            contentWidth,
          ),
        },
        footers: { default: h.buildFooter(cfg, contentWidth) },
        children: [
          h.para([h.run(orgName, { bold: true, size: 22 })], { after: 0 }),
          h.para([h.run(deptName, { bold: true, size: 22 })], { after: 60 }),
          h.para(
            [h.run("PHIẾU THEO DÕI KHỬ NHIỄM TRANG THIẾT BỊ", { bold: true, size: 28 })],
            { align: AlignmentType.CENTER, after: 60 },
          ),
          h.para(
            [
              h.run("Chú thích: ", { bold: true, italics: true, size: 20 }),
              h.run(
                "(*) Lý do khử nhiễm: Hiệu chuẩn / bảo trì / sửa chữa / thanh lý.",
                { italics: true, size: 20 },
              ),
            ],
            { after: 20 },
          ),
          h.para(
            [
              h.run(
                "(**) Tình trạng thiết bị sau khi khử nhiễm: Hoạt động bình thường / gửi hiệu chuẩn / gửi sửa chữa / thanh lý.",
                { italics: true, size: 20 },
              ),
            ],
            { after: 80, indentLeft: 960 },
          ),
          table,
          h.buildTwoColumnSignature("Duyệt Trưởng khoa", "Người lập bảng", contentWidth),
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const fileName = `Phieu-theo-doi-khu-nhiem-TTB-BM11-${today.stamp}.docx`;
  triggerBlobDownload(blob, fileName);
  return fileName;
}

// =============================================================================
// 9. XUẤT 3 NHÃN THIẾT BỊ (XN.QTQL.014 Mục 5.2.3 & 5.5) RA FILE WORD (.docx)
//    - Nhãn 1 (Xanh): Nhận biết TTB đang sử dụng (Cơ quan/Khoa, Tên TTB, Mã, Ngày SD, Người QL, ĐT)
//    - Nhãn 2 (Vàng): THIẾT BỊ KHÔNG SỬ DỤNG / Ngày
//    - Nhãn 3 (Đỏ):   THIẾT BỊ NGỪNG HOẠT ĐỘNG / Ngày
// =============================================================================
export async function exportEquipmentLabelsDocx(params: {
  labels: EquipmentLabelItem[];
  tenant: MeTenantDetail | undefined;
  config?: EquipmentDocxTemplateConfig;
}): Promise<string> {
  const docx = await import("docx");
  const {
    AlignmentType,
    BorderStyle,
    Document,
    Packer,
    PageOrientation,
    Paragraph,
    Table,
    TableBorders,
    TableCell,
    TableLayoutType,
    TableRow,
    VerticalAlign,
    WidthType,
  } = docx;
  const h = makeHelpers(docx);
  const { labels, tenant } = params;
  const cfg = params.config ?? loadEquipmentDocxConfig(tenant?.id);
  const { orgName, deptName } = resolveTenantUnitNames(tenant, cfg);

  const pageWidth = 11906;
  const pageHeight = 16838;
  const marginX = 720;
  const contentWidth = pageWidth - marginX * 2; // 10466 dxa
  const gapW = 366;
  const cardW = Math.floor((contentWidth - gapW) / 2); // 5050 dxa (~8.9 cm)

  const buildStickerCard = (item: EquipmentLabelItem) => {
    const eq = item.equipment;
    if (item.labelType === "ACTIVE_IDENT") {
      const greenBorder = { style: BorderStyle.SINGLE, size: 12, color: "15803D" };
      const innerBorder = { style: BorderStyle.SINGLE, size: 4, color: "15803D" };
      return new Table({
        width: { size: cardW, type: WidthType.DXA },
        layout: TableLayoutType.FIXED,
        borders: {
          top: greenBorder,
          bottom: greenBorder,
          left: greenBorder,
          right: greenBorder,
          insideHorizontal: innerBorder,
          insideVertical: innerBorder,
        },
        rows: [
          new TableRow({
            cantSplit: true,
            children: [
              new TableCell({
                width: { size: cardW, type: WidthType.DXA },
                shading: { fill: "DCFCE7" },
                margins: { top: 70, bottom: 70, left: 100, right: 100 },
                children: [
                  h.para([h.run(orgName, { bold: true, size: 20, color: "14532D" })], {
                    align: AlignmentType.CENTER,
                    after: 10,
                  }),
                  h.para([h.run(deptName, { bold: true, size: 20, color: "14532D" })], {
                    align: AlignmentType.CENTER,
                    after: 0,
                  }),
                ],
              }),
            ],
          }),
          new TableRow({
            cantSplit: true,
            children: [
              new TableCell({
                width: { size: cardW, type: WidthType.DXA },
                margins: { top: 70, bottom: 70, left: 100, right: 100 },
                children: [
                  h.para(
                    [h.run("Tên TTB: ", { bold: true, size: 21 }), h.run(eq.name, { bold: true, size: 21 })],
                    { after: 20 },
                  ),
                  h.para(
                    [h.run("Mã: ", { bold: true, size: 21 }), h.run(eq.code, { bold: true, size: 22, color: "0F4C81" })],
                    { after: 0 },
                  ),
                ],
              }),
            ],
          }),
          new TableRow({
            cantSplit: true,
            children: [
              new TableCell({
                width: { size: cardW, type: WidthType.DXA },
                margins: { top: 60, bottom: 60, left: 100, right: 100 },
                children: [
                  h.para(
                    [
                      h.run("Ngày đưa vào SD: ", { bold: true, size: 20 }),
                      h.run(item.dateText, { size: 20 }),
                    ],
                    { after: 0 },
                  ),
                ],
              }),
            ],
          }),
          new TableRow({
            cantSplit: true,
            children: [
              new TableCell({
                width: { size: cardW, type: WidthType.DXA },
                margins: { top: 60, bottom: 70, left: 100, right: 100 },
                children: [
                  h.para(
                    [
                      h.run("Người QL-TTB: ", { bold: true, size: 20 }),
                      h.run(eq.manager_name || "…………………………", { size: 20 }),
                    ],
                    { after: 20 },
                  ),
                  h.para(
                    [
                      h.run("ĐT liên lạc: ", { bold: true, size: 20 }),
                      h.run(eq.manager_phone || "…………………………", { size: 20 }),
                    ],
                    { after: 0 },
                  ),
                ],
              }),
            ],
          }),
        ],
      });
    }

    const isOutOfService = item.labelType === "OUT_OF_SERVICE";
    const borderColor = isOutOfService ? "DC2626" : "D97706";
    const bgFill = isOutOfService ? "FEE2E2" : "FEF3C7";
    const textColor = isOutOfService ? "991B1B" : "92400E";
    const headline = isOutOfService ? "THIẾT BỊ NGỪNG HOẠT ĐỘNG" : "THIẾT BỊ KHÔNG SỬ DỤNG";
    const thickBorder = { style: BorderStyle.SINGLE, size: 16, color: borderColor };
    const diagBorder = { style: BorderStyle.SINGLE, size: 10, color: borderColor };

    return new Table({
      width: { size: cardW, type: WidthType.DXA },
      layout: TableLayoutType.FIXED,
      borders: {
        top: thickBorder,
        bottom: thickBorder,
        left: thickBorder,
        right: thickBorder,
        insideHorizontal: { style: BorderStyle.SINGLE, size: 4, color: borderColor },
        insideVertical: { style: BorderStyle.SINGLE, size: 4, color: borderColor },
      },
      rows: [
        new TableRow({
          cantSplit: true,
          children: [
            new TableCell({
              width: { size: cardW, type: WidthType.DXA },
              borders: {
                top: thickBorder,
                bottom: thickBorder,
                left: thickBorder,
                right: thickBorder,
                diagonalDown: diagBorder,
                diagonalUp: diagBorder,
              },
              shading: { fill: bgFill },
              verticalAlign: VerticalAlign.CENTER,
              margins: { top: 140, bottom: 140, left: 120, right: 120 },
              children: [
                h.para([h.run(headline, { bold: true, size: 26, color: textColor })], {
                  align: AlignmentType.CENTER,
                  after: 80,
                }),
                h.para(
                  [
                    h.run("Ngày: ", { bold: true, size: 22, color: textColor }),
                    h.run(item.dateText, { bold: true, size: 22, color: textColor }),
                  ],
                  { align: AlignmentType.CENTER, after: 80 },
                ),
                h.para(
                  [
                    h.run(`${eq.code} — ${eq.name}`, { size: 19, color: "334155" }),
                  ],
                  { align: AlignmentType.CENTER, after: 0 },
                ),
              ],
            }),
          ],
        }),
      ],
    });
  };

  const gridRows: InstanceType<typeof TableRow>[] = [];
  for (let i = 0; i < labels.length; i += 2) {
    const leftItem = labels[i];
    const rightItem = labels[i + 1];
    gridRows.push(
      new TableRow({
        cantSplit: true,
        children: [
          new TableCell({
            width: { size: cardW, type: WidthType.DXA },
            borders: TableBorders.NONE,
            margins: { top: 80, bottom: 160, left: 0, right: 0 },
            children: [buildStickerCard(leftItem)],
          }),
          new TableCell({
            width: { size: gapW, type: WidthType.DXA },
            borders: TableBorders.NONE,
            children: [new Paragraph({ children: [] })],
          }),
          new TableCell({
            width: { size: cardW, type: WidthType.DXA },
            borders: TableBorders.NONE,
            margins: { top: 80, bottom: 160, left: 0, right: 0 },
            children: rightItem
              ? [buildStickerCard(rightItem)]
              : [new Paragraph({ children: [] })],
          }),
        ],
      }),
    );
  }

  const sheetTable = new Table({
    width: { size: contentWidth, type: WidthType.DXA },
    layout: TableLayoutType.FIXED,
    borders: TableBorders.NONE,
    rows: gridRows,
  });

  const today = formatVnDateParts();
  const doc = new Document({
    creator: "VIETQORA LIS/QC",
    title: "Nhãn nhận biết & cảnh báo trang thiết bị (XN.QTQL.014)",
    sections: [
      {
        properties: {
          page: {
            size: {
              orientation: PageOrientation.PORTRAIT,
              width: pageWidth,
              height: pageHeight,
            },
            margin: { top: 720, right: marginX, bottom: 720, left: marginX },
          },
        },
        children: [
          h.para(
            [
              h.run("NHÃN NHẬN BIẾT & CẢNH BÁO TRANG THIẾT BỊ (XN.QTQL.014)", {
                bold: true,
                size: 24,
                color: "0F4C81",
              }),
            ],
            { align: AlignmentType.CENTER, after: 120 },
          ),
          sheetTable,
        ],
      },
    ],
  });

  const blob = await Packer.toBlob(doc);
  const fileName = `Nhan-thiet-bi-QTQL014-${today.stamp}.docx`;
  triggerBlobDownload(blob, fileName);
  return fileName;
}
