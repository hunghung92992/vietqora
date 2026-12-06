import template0 from "@/assets/templates/mod014/kho/01D_BV-01_Phieu_Linh_Nhan_Hang_Hoa_VNPT_HIS.docx?url";
import template1 from "@/assets/templates/mod014/kho/04D_BV-01_The_Kho.docx?url";
import template2 from "@/assets/templates/mod014/kho/05D_BV-01_Phieu_Tra_Lai_Thuoc_Hoa_Chat_VTTH.docx?url";
import template3 from "@/assets/templates/mod014/kho/14D_BV-01_Bien_Ban_Xac_Nhan_Mat_Hong_Vo.docx?url";
import template4 from "@/assets/templates/mod014/kho/XN.QTQL.020-BM.01_Bien_Ban_Kiem_Tra_Hang_Hoa.docx?url";
import template5 from "@/assets/templates/mod014/kho/XN.QTQL.020-BM.02_Phieu_Bao_Cao_So_Sanh_Hoa_Chat_Lot_to_Lot.docx?url";
import template6 from "@/assets/templates/mod014/kho/XN.QTQL.020-BM.03_So_Theo_Doi_Xuat_Mo_Hop_HCSP.docx?url";
import template7 from "@/assets/templates/mod014/kho/XN.QTQL.020-BM.04_So_Theo_Doi_Xuat_Vat_Tu_Tieu_Hao.docx?url";
import template8 from "@/assets/templates/mod014/kho/XN.QTQL.020-BM.05_So_Pha_Che_Hoa_Chat.docx?url";
import template9 from "@/assets/templates/mod014/kho/XN.QTQL.020-BM.06_Bao_Cao_Su_Dung_Ton_Kho_Thang.docx?url";
import { sanitizeXmlText } from "./equipmentDocxConfig";
import {
  incidentTypes, returnReasons, valuesList, warehouseFormCodes, warehouseText,
  type WarehouseForm, type WarehouseTemplateConfig, type WarehouseValues,
} from "./inventoryWorkflow";

const urls: Record<WarehouseForm, string> = {
  "01D": template0, "04D": template1, "05D": template2, "14D": template3,
  "BM.01": template4, "BM.02": template5, "BM.03": template6, "BM.04": template7,
  "BM.05": template8, "BM.06": template9,
};

const w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const xmlSpace = "http://www.w3.org/XML/1998/namespace";
const mime = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

export interface WarehouseExportInput {
  form: WarehouseForm;
  config: WarehouseTemplateConfig;
  canViewFinancial: boolean;
  date: string;
  number?: string;
  from?: string;
  to?: string;
  month?: string;
  record?: WarehouseValues;
  rows?: WarehouseValues[];
}

function children(element: Element | undefined, type: string): Element[] {
  return Array.from(element?.children ?? []).filter((node) => node.namespaceURI === w && node.localName === type);
}

function textNodes(element: Element) {
  return Array.from(element.getElementsByTagNameNS(w, "t"));
}

function getText(element: Element) {
  return textNodes(element).map((node) => node.textContent).join("");
}

function setText(paragraph: Element | undefined, value: unknown) {
  if (!paragraph) return;
  const doc = paragraph.ownerDocument;
  const texts = textNodes(paragraph);
  for (const node of Array.from(paragraph.getElementsByTagNameNS(w, "br"))) node.remove();
  let first = texts[0];
  if (!first) {
    const run = children(paragraph, "r")[0] ?? paragraph.appendChild(doc.createElementNS(w, "w:r"));
    first = run.appendChild(doc.createElementNS(w, "w:t"));
  }
  for (const node of texts.slice(1)) node.textContent = "";
  const [line, ...rest] = sanitizeXmlText(warehouseText(value)).split(/\r?\n/);
  first.textContent = line;
  first.setAttributeNS(xmlSpace, "xml:space", "preserve");
  const run = first.parentElement!;
  let after: Element = first;
  for (const line of rest) {
    after = run.insertBefore(doc.createElementNS(w, "w:br"), after.nextSibling);
    const text = doc.createElementNS(w, "w:t");
    text.textContent = line;
    text.setAttributeNS(xmlSpace, "xml:space", "preserve");
    after = run.insertBefore(text, after.nextSibling);
  }
}

function replaceParagraphLines(paragraph: Element | undefined, lines: string[]) {
  if (!paragraph) return;
  const nodes = Array.from(paragraph.getElementsByTagNameNS(w, "*")).filter((node) => node.localName === "t" || node.localName === "br");
  const groups: Element[][] = [[]];
  for (const node of nodes) {
    if (node.localName === "br") groups.push([]);
    else groups.at(-1)!.push(node);
  }
  if (groups.length !== lines.length || groups.some((group) => !group.length)) {
    setText(paragraph, lines.join("\n"));
    return;
  }
  groups.forEach((group, index) => {
    group[0].textContent = sanitizeXmlText(lines[index]);
    group[0].setAttributeNS(xmlSpace, "xml:space", "preserve");
    for (const node of group.slice(1)) node.textContent = "";
  });
}

function rowCells(table: Element | undefined, row: number) {
  return children(children(table, "tr")[row], "tc");
}

function cellText(cell: Element | undefined, value: unknown) {
  setText(children(cell, "p")[0], value);
}

function fillRows(table: Element, start: number, slots: number, rows: unknown[][], spareRowsToRemove = 0) {
  const originals = children(table, "tr");
  const last = originals[start + slots - 1];
  if (!last) throw new Error("Bố cục bảng của mẫu Kho không hợp lệ.");
  const reference = last.nextSibling;
  rows.forEach((values, index) => {
    let row = index < slots ? originals[start + index] : undefined;
    if (!row) {
      row = last.cloneNode(true) as Element;
      for (const paragraph of Array.from(row.getElementsByTagNameNS(w, "p"))) {
        for (const attr of Array.from(paragraph.attributes)) {
          if (attr.localName === "paraId" || attr.localName === "textId") paragraph.removeAttributeNode(attr);
        }
      }
      table.insertBefore(row, reference);
    }
    const cells = children(row, "tc");
    values.forEach((value, column) => cellText(cells[column], value));
  });
  // Keep the printed grid for blank forms and free space for wrapping in populated forms.
  if (rows.length) {
    const firstUnused = start + Math.max(rows.length, slots - spareRowsToRemove);
    originals.slice(firstUnused, start + slots).forEach((row) => row.remove());
  }
}

function shortDate(value: unknown) {
  const [year, month, day] = warehouseText(value).slice(0, 10).split("-");
  return day ? `${day}/${month}/${year}` : "";
}

function localTransactionDate(value: unknown) {
  const date = new Date(warehouseText(value));
  return Number.isNaN(date.valueOf()) ? "" : new Intl.DateTimeFormat("sv-SE", {
    timeZone: "Asia/Ho_Chi_Minh", day: "2-digit", month: "2-digit", year: "numeric",
  }).format(date);
}

function transactionDate(value: unknown) {
  return shortDate(localTransactionDate(value));
}

function dateLine(value: string, location = "") {
  const [year, month, day] = value.split("-");
  return `${location ? `${location}, ` : ""}ngày ${day || "…"} tháng ${month || "…"} năm ${year || "…"}`;
}

const numeric = new Intl.NumberFormat("vi-VN", { maximumFractionDigits: 4 });
const numberText = (value: unknown) => typeof value === "number" && Number.isFinite(value) ? numeric.format(value) : "";
const passed = (value: unknown) => value === true ? "Đạt" : "Không đạt";
const box = (checked: boolean) => checked ? "☑" : "☐";
const valueOf = (row: WarehouseValues, key: string) => warehouseText(row[key]);
const lotAndDate = (row: WarehouseValues) => [row.lot_number, shortDate(row.expiry_date)].filter(Boolean).join(" / ");
const origin = (row: WarehouseValues) => [row.manufacturer, row.country_of_origin].filter(Boolean).join(" / ");

function sign(table: Element | undefined, column: number, name: unknown, title?: string) {
  if (title) cellText(rowCells(table, 0)[column], title);
  if (!name) return;
  const cells = rowCells(table, 2);
  if (cells[column]) {
    const paragraphs = children(cells[column], "p");
    setText(paragraphs.at(-1), name);
    return;
  }
  const cell = rowCells(table, 1)[column];
  const signature = children(cell, "p")[0];
  if (!cell || !signature) return;
  const line = signature.cloneNode(true) as Element;
  setText(line, name);
  cell.appendChild(line);
}

function header(table: Element, input: WarehouseExportInput) {
  const { form, config, number, from, to, month } = input;
  const cells = rowCells(table, 0);
  const p = children(cells[0], "p")[0];
  const labels = form === "01D"
    ? ["BV: {{warehouseFacility}}", "Khoa: {{warehouseDepartment}}"]
    : ["{{warehouseFacility}}", "{{warehouseDepartment}}"];
  replaceParagraphLines(p, labels);
  const metadata = children(cells.at(-1), "p");
  const code = config.codes[form];
  const prefix = ["01D", "05D"].includes(form) ? "MS" : "MBM";
  const codeLine = `${prefix}: ${code}`;
  const lines = [codeLine];
  if (form.startsWith("BM.")) lines.push(`Phiên bản: ${config.version}`);
  if (form === "BM.03" || form === "BM.04" || form === "BM.05") {
    lines.push(`Bắt đầu sử dụng: ${shortDate(from)}`, `Hết sổ, nộp lưu: ${shortDate(to)}`);
  } else if (form === "BM.06") {
    lines.push(`Tháng ${month?.split("-").reverse().join("/") ?? ""}`);
  } else {
    const label = form === "04D" ? "Số thẻ" : form === "BM.01" ? "Số phiếu lưu" : "Số";
    lines.push(`${label}: ${number || "………………………"}`);
  }
  if (config.effectiveDate) lines.push(`Hiệu lực: ${shortDate(config.effectiveDate) || config.effectiveDate}`);
  if (form === "05D") {
    setText(metadata[0], lines[0]);
    setText(metadata[1], lines.slice(1).join("\n"));
    setText(children(cells[1], "p")[1], dateLine(input.date));
  } else replaceParagraphLines(metadata[0], lines);
}

function populate(body: Element, input: WarehouseExportInput) {
  const p = children(body, "p");
  const [head, table, signatures] = children(body, "tbl");
  if (!head || !table) throw new Error("Thiếu bảng trong mẫu Kho.");
  header(head, input);
  const { form, config, date } = input;
  const record = input.record ?? {};
  const rows = input.rows ?? valuesList(record.lines);
  const money = (value: unknown) => input.canViewFinancial ? numberText(value) : "";
  const dated = dateLine(date, config.location);
  switch (form) {
    case "01D":
      setText(p[2], dated);
      setText(p[3], getText(p[3]).replace(/Khoa XN\s*[–-]\s*CĐHA/iu, config.department || "Khoa nhận"));
      fillRows(table, 2, 11, rows.map((row, i) => [i + 1, row.sku_code, row.item_name, row.unit, row.qty_requested, row.qty_issued, lotAndDate(row), row.note]));
      cellText(rowCells(table, children(table, "tr").length - 1)[0], `Cộng: ${rows.length} khoản`);
      sign(signatures, 1, record.deliverer_name);
      sign(signatures, 2, record.inspector_name || config.signerName, config.signerTitle);
      break;
    case "04D":
      setText(p[1], `Tên thuốc / Hóa chất / Vật dụng y tế tiêu hao: ${valueOf(record, "name")}   Mã số: ${valueOf(record, "sku_code")}`);
      setText(p[2], `Hàm lượng / Nồng độ / Quy cách: ………………   Mã vạch: ${valueOf(record, "barcode")}`);
      setText(p[3], `Đơn vị tính: ${valueOf(record, "unit")}   Hãng / Nước sản xuất: ${origin(record)}`);
      fillRows(table, 3, 20, rows.map((row) => {
        const delta = Number(row.qty_delta);
        return [transactionDate(row.created_at), delta > 0 ? row.document_number : "", delta < 0 ? row.document_number : "",
          lotAndDate(row), delta > 0 ? numberText(delta) : "", delta < 0 ? numberText(-delta) : "", numberText(row.item_balance), row.reason];
      }), 3);
      break;
    case "05D": {
      setText(p[0], `Kính gửi: ${[config.returnRecipient, config.organization].filter(Boolean).join(", ")}`);
      const reasons = Object.entries(returnReasons).map(([key, label]) => `${box(key === record.reason)} ${label}`);
      setText(p[1], `Lý do trả lại:   ${reasons.join("     ")}${record.note ? `: ${valueOf(record, "note")}` : ""}`);
      setText(p[2], dated);
      if (config.signerName) {
        setText(p[4], `${config.signerTitle} ${config.signerName}`.trim());
      }
      fillRows(table, 2, 23, rows.map((row, i) => [i + 1, row.item_name, row.unit, row.lot_number, row.qty, money(row.unit_price), money(row.total_amount), row.note]), 3);
      cellText(rowCells(table, children(table, "tr").length - 1)[0], `Cộng khoản: ${rows.length} khoản`);
      break;
    }
    case "14D": {
      const [hours, minutes] = valueOf(record, "time").split(":");
      setText(p[1], `Hồi: ${hours || "…"} giờ ${minutes || "…"}, ${dateLine(date)}`);
      valuesList(record.council).slice(0, 5).forEach((member, i) => {
        setText(p[i + 3], `${i + 1}. Ông/Bà: ${valueOf(member, "name")}   Chức vụ: ${valueOf(member, "position")}`);
      });
      setText(p[9], `Biện pháp xử lý đề nghị: ${valueOf(record, "resolution")}`);
      setText(p[10], dated);
      const type = incidentTypes[record.incident_type as keyof typeof incidentTypes] ?? "";
      fillRows(table, 1, 7, rows.map((row, i) => [i + 1, row.item_name, row.unit, lotAndDate(row), row.country_of_origin, money(row.unit_price), row.qty, money(row.total_amount), [type, row.note].filter(Boolean).join(" · ")]));
      cellText(rowCells(table, children(table, "tr").length - 1)[0], `Cộng khoản: ${rows.length} khoản`);
      sign(signatures, 2, record.approver_name || config.signerName, config.signerTitle);
      break;
    }
    case "BM.01":
      setText(p[0], getText(p[0]).trim().replace(/\)$/, ""));
      setText(p[1], `Ngày kiểm tra nhận hàng: ${shortDate(date)}    Số phiếu xuất kho Khoa Dược: ${valueOf(record, "pharmacy_issue_code")}`);
      setText(p[2], `Người kiểm tra khi nhận: ${valueOf(record, "inspector_name")}    Đơn vị giao: ${[config.returnRecipient, valueOf(record, "deliverer_name")].filter(Boolean).join(" · ")}`);
      setText(p[3], `Kết luận kiểm tra:   ${box(record.overall_passed === true)} ĐẠT TOÀN BỘ tiêu chuẩn nhận hàng     ${box(record.overall_passed === false)} KHÔNG ĐẠT`);
      setText(p[4], dated);
      fillRows(table, 2, 12, rows.map((row, i) => [i + 1, [row.item_name, row.note].filter(Boolean).join(" · "), row.unit, lotAndDate(row), row.qty_issued, row.transport_temp_status === "COLD" ? "Lạnh" : "Thường", passed(row.integrity_passed), passed(row.expiry_passed)]));
      sign(signatures, 0, record.deliverer_name);
      sign(signatures, 1, record.inspector_name || config.signerName, config.signerTitle);
      break;
    case "BM.02":
      setText(p[2], `Tên hóa chất: ${valueOf(record, "item_name")}   Máy phân tích: ${valueOf(record, "equipment_name")}`);
      setText(p[3], `Số lô mới: ${valueOf(record, "new_lot_number")}   Nồng độ / Quy cách: …………   Hạn sử dụng: ${shortDate(record.new_expiry_date)}`);
      setText(p[5], `Tên hóa chất: ${valueOf(record, "item_name")}`);
      setText(p[6], `Số lô cũ: ${valueOf(record, "old_lot_number")}   Nồng độ / Quy cách: …………   Hạn sử dụng: ${shortDate(record.old_expiry_date)}`);
      replaceParagraphLines(p[8], ["Tiêu chuẩn đánh giá:  Đạt khi CV% LOT < 0,5 TEa;   Không đạt khi CV% LOT ≥ 0,5 TEa.",
        `Kết luận nghiệm thu: ${box(record.passed === true)} ĐẠT CHẤT LƯỢNG     ${box(record.passed === false)} KHÔNG ĐẠT ${valueOf(record, "conclusion")}`]);
      setText(p[9], dated);
      fillRows(table, 1, 9, valuesList(record.measurements).map((row) => [row.parameter_name, row.unit, numberText(row.old_lot_result), numberText(row.new_lot_result), numberText(row.cv_lot_pct), numberText(row.tea_half_limit), passed(row.passed)]));
      sign(signatures, 0, record.evaluator_name);
      sign(signatures, 1, record.approver_name || config.signerName, config.signerTitle);
      break;
    case "BM.03":
    case "BM.04":
      populateRegister(table, p, input, rows, money);
      break;
    case "BM.05":
      fillRows(table, 1, 13, rows.map((row, i) => [i + 1, shortDate(row.prepared_date), row.reagent_name, row.formula_guide, row.volume_or_qty, row.prepared_by, row.checked_by, row.note]), 2);
      break;
    case "BM.06":
      populateMonthly(table, p, input, rows, dated, money);
      sign(signatures, 0, config.signerName, config.signerTitle);
      sign(signatures, 2, "", config.department ? `TRƯỞNG ${config.department.toLocaleUpperCase("vi-VN")}` : "TRƯỞNG KHOA");
      break;
  }
  // A terminal empty paragraph can spill onto a blank page after a full table.
  let tail = body.lastElementChild;
  if (tail?.localName === "sectPr") tail = tail.previousElementSibling;
  while (tail?.localName === "p" && !getText(tail).trim() && !tail.getElementsByTagNameNS(w, "sectPr").length) {
    const previous = tail.previousElementSibling;
    tail.remove();
    tail = previous;
  }
}

function populateRegister(
  table: Element, p: Element[], input: WarehouseExportInput, rows: WarehouseValues[],
  money: (value: unknown) => string,
) {
  const isSupplies = input.form === "BM.04";
  const first: WarehouseValues = rows[0] ?? {};
  const sameItem = rows.length > 0 && rows.every((row) => row.sku_code === first.sku_code);
  const itemName = sameItem ? valueOf(first, "item_name") : "";
  const price = sameItem && rows.every((row) => row.unit_price === first.unit_price) ? money(first.unit_price) : "";
  setText(p[1], `${isSupplies ? "Tên vật tư tiêu hao" : "Tên hóa chất sinh phẩm"}: ${itemName}   Hãng / Nước sản xuất: ${sameItem ? origin(first) : ""}`);
  if (isSupplies) {
    setText(p[2], `Mẫu mã / Quy cách: ………………   Đơn vị tính: ${sameItem ? valueOf(first, "unit") : ""}   Đơn giá: ${price}`);
    fillRows(table, 1, 12, rows.map((row, i) => [i + 1, transactionDate(row.created_at), row.item_name, numberText(-Number(row.qty_delta)), row.lot_number, shortDate(row.expiry_date), row.actor_name, row.recipient_name, "", row.reason]));
  } else {
    setText(p[2], `Mẫu mã / Quy cách: ………………   Máy phân tích sử dụng: ${sameItem ? valueOf(first, "equipment_name") : ""}`);
    fillRows(table, 1, 13, rows.map((row, i) => {
      const alreadyOpened = row.opened_at_transaction === true;
      return [i + 1, row.item_name, row.equipment_name,
        row.tx_type === "OPEN_VIAL" && row.qty_delta === 0 ? "" : numberText(-Number(row.qty_delta)),
        row.lot_number, shortDate(row.expiry_date), alreadyOpened ? shortDate(row.open_date) : "",
        alreadyOpened ? shortDate(row.open_expiry_date) : "", row.recipient_name || row.actor_name, ""];
    }));
  }
}

function populateMonthly(
  table: Element, p: Element[], input: WarehouseExportInput, rows: WarehouseValues[],
  dated: string, money: (value: unknown) => string,
) {
  const [year, month] = (input.month ?? "").split("-").map(Number);
  const period = new Date(Date.UTC(year, month - 1, 1));
  const next = new Date(Date.UTC(year, month, 1));
  const formatMonth = (date: Date) => `${String(date.getUTCMonth() + 1).padStart(2, "0")}/${date.getUTCFullYear()}`;
  replaceParagraphLines(p[0], [`BÁO CÁO SỬ DỤNG, TỒN KHO THÁNG ${formatMonth(period)}`,
    `VÀ DỰ TRÙ HÓA CHẤT, SINH PHẨM, VẬT TƯ Y TẾ TIÊU HAO THÁNG ${formatMonth(next)}`]);
  setText(p[1], dated);
  const groups = [["VTTH", 8], ["SINH_PHAM", 5], ["HOA_CHAT_XN", 2]] as const;
  for (const [group, start] of groups) {
    const groupRows = rows.filter((row) => row.warehouse_group === group);
    fillRows(table, start, 2, groupRows.map((row, i) => [
      i + 1, row.item_name, row.unit, row.opening, row.received, row.total_received, row.used,
      row.discarded, money(row.unit_price), money(row.total_amount), row.closing, row.forecast, "",
    ]));
  }
  const cells = rowCells(table, children(table, "tr").length - 1);
  const totals = rows.filter((row) => typeof row.total_amount === "number");
  if (input.canViewFinancial && totals.length && !rows.some((row) => Number(row.used) > 0 && typeof row.total_amount !== "number")) {
    let column = 0;
    for (const cell of cells) {
      const span = children(children(cell, "tcPr")[0], "gridSpan")[0];
      const end = column + Number(span?.getAttributeNS(w, "val") || 1);
      if (column <= 9 && end > 9 && column !== 0) {
        cellText(cell, money(totals.reduce((sum, row) => sum + Number(row.total_amount), 0)));
        break;
      }
      column = end;
    }
  }
}

export async function buildInventoryDocx(input: WarehouseExportInput): Promise<Blob> {
  const response = await fetch(urls[input.form]);
  if (!response.ok) throw new Error("Không tải được bản mẫu Kho.");
  const [{ unzipSync, zipSync, strToU8, strFromU8 }, { patchDocument, PatchType, TextRun }] = await Promise.all([
    import("fflate"),
    import("docx"),
  ]);
  const archive = unzipSync(new Uint8Array(await response.arrayBuffer()));
  const partName = "word/document.xml";
  const source = archive[partName];
  if (!source) throw new Error("Bản mẫu Kho thiếu nội dung Word.");
  const doc = new DOMParser().parseFromString(strFromU8(source), "application/xml");
  const body = doc.getElementsByTagNameNS(w, "body")[0];
  if (!body || doc.querySelector("parsererror")) throw new Error("XML bản mẫu Kho không hợp lệ.");
  populate(body, input);
  archive[partName] = strToU8(new XMLSerializer().serializeToString(doc));

  for (const [part, fields] of [
    ["docProps/core.xml", ["title", "creator", "lastModifiedBy", "description", "subject", "keywords"]],
    ["docProps/app.xml", ["Company", "Manager", "TitlesOfParts", "HeadingPairs"]],
  ] as const) {
    if (!archive[part]) continue;
    const properties = new DOMParser().parseFromString(strFromU8(archive[part]), "application/xml");
    for (const field of fields) {
      for (const node of Array.from(properties.getElementsByTagNameNS("*", field))) node.remove();
    }
    archive[part] = strToU8(new XMLSerializer().serializeToString(properties));
  }

  // Use docx's text patches for shared header fields and preserve the original run styles.
  const patch = (value: string) => ({
    type: PatchType.PARAGRAPH,
    children: [new TextRun(sanitizeXmlText(value) || " ")],
  });
  const result = await patchDocument({
    outputType: "arraybuffer",
    data: zipSync(archive),
    keepOriginalStyles: true,
    recursive: false,
    patches: {
      warehouseFacility: patch(input.config.organization),
      warehouseDepartment: patch(input.config.department),
    },
  });
  return new Blob([result], { type: mime });
}

export function inventoryDocxFilename(input: WarehouseExportInput) {
  const suffix = input.number || input.month || input.date;
  return `${warehouseFormCodes[input.form]}_${suffix}.docx`.replace(/[\\/:*?"<>|]/g, "-");
}
