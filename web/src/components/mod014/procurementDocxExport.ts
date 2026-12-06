import bm01 from "@/assets/templates/mod014/muasam/XN.QTQL.017-BM.01_Bang_Du_Tru_HCSP_VTTH.docx?url";
import bm02 from "@/assets/templates/mod014/muasam/XN.QTQL.017-BM.02_Danh_Sach_Nha_Cung_Cap.docx?url";
import bm03 from "@/assets/templates/mod014/muasam/XN.QTQL.017-BM.03_Danh_Muc_Hang_Hoa_Xet_Nghiem.docx?url";
import bm04 from "@/assets/templates/mod014/muasam/XN.QTQL.017-BM.04_Phieu_Phan_Hoi_Nha_Cung_Cap.docx?url";
import bm05 from "@/assets/templates/mod014/muasam/XN.QTQL.017-BM.05_Phieu_Danh_Gia_Nha_Cung_Cap.docx?url";
import kh01 from "@/assets/templates/mod014/muasam/XN.QTQL.017-KH.01_Ke_Hoach_Du_Tru_Mua_Sam_Nam.docx?url";
import { sanitizeXmlText } from "./equipmentDocxConfig";
import { formTitles, formatAmount, money, quantity, recommendations, type CatalogItem, type ProcurementForm,
  type ProcurementRecord, type Supplier, type TemplateConfig } from "./procurement";

const templates = { "BM.01": bm01, "BM.02": bm02, "BM.03": bm03, "BM.04": bm04, "BM.05": bm05, "KH.01": kh01 };
const w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const xml = "http://www.w3.org/XML/1998/namespace";
const mime = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

export interface ProcurementExport {
  form: ProcurementForm;
  config: TemplateConfig;
  date: string;
  year: number;
  canViewFinancial: boolean;
  suppliers: Supplier[];
  items?: CatalogItem[];
  record?: ProcurementRecord;
}

const elements = (parent: Element, name: string) =>
  Array.from(parent.children).filter((e) => e.namespaceURI === w && e.localName === name);
const descendants = (parent: Element, name: string) => Array.from(parent.getElementsByTagNameNS(w, name));
const visibleText = (p: Element) => descendants(p, "t").map((t) => t.textContent).join("");
const text = (value: unknown) => typeof value === "string" ? sanitizeXmlText(value) : "";
const num = (value: unknown, format = quantity) => typeof value === "number" && Number.isFinite(value) ? format.format(value) : "";
const box = (value: boolean) => value ? "☑" : "☐";

function node(parent: Element, name: string) {
  return parent.ownerDocument.createElementNS(w, "w:" + name);
}

function setText(p: Element, value: string) {
  const textNodes = descendants(p, "t");
  const first = textNodes[0];
  const run = first?.parentElement ?? elements(p, "r")[0] ?? p.appendChild(node(p, "r"));
  const t = first ?? run.appendChild(node(p, "t"));
  for (const leftover of textNodes.slice(1)) leftover.textContent = "";
  for (const br of descendants(p, "br")) br.remove();

  const [line, ...lines] = text(value).split(/\r\n?|\n/);
  t.textContent = line;
  t.setAttributeNS(xml, "xml:space", "preserve");
  let cursor = t;
  for (const next of lines) {
    const separator = run.insertBefore(node(run, "br"), cursor.nextSibling);
    cursor = run.insertBefore(node(run, "t"), separator.nextSibling);
    cursor.textContent = next;
    cursor.setAttributeNS(xml, "xml:space", "preserve");
  }
}

function replaceText(p: Element, pattern: RegExp, value: string) {
  const parts = descendants(p, "t");
  const matches = Array.from(visibleText(p).matchAll(pattern));
  for (const match of matches.reverse()) {
    const start = match.index;
    const end = start + match[0].length;
    let offset = 0;
    for (const part of parts) {
      const data = part.textContent ?? "";
      const next = offset + data.length;
      if (offset < end && next > start) {
        const left = data.slice(0, Math.max(0, start - offset));
        const middle = offset <= start ? text(value) : "";
        const right = data.slice(Math.min(data.length, end - offset));
        part.textContent = left + middle + right;
        part.setAttributeNS(xml, "xml:space", "preserve");
      }
      offset = next;
    }
  }
}

function setCell(cell: Element, value: string) {
  const [first, ...remaining] = elements(cell, "p");
  setText(first, value);
  remaining.forEach((p) => setText(p, ""));
}

function cells(table: Element, row: number) {
  return elements(elements(table, "tr")[row], "tc");
}

function fillRows(table: Element, start: number, slots: number, data: string[][], compact = false) {
  const original = elements(table, "tr").slice(start, start + slots);
  const pattern = original[original.length - 1];
  const anchor = pattern.nextSibling;
  data.forEach((values, i) => {
    const row = original[i] ?? pattern.cloneNode(true) as Element;
    if (i >= slots) {
      for (const p of descendants(row, "p")) {
        for (const attr of Array.from(p.attributes)) {
          if (attr.localName === "paraId" || attr.localName === "textId") p.removeAttributeNode(attr);
        }
      }
      table.insertBefore(row, anchor);
    }
    elements(row, "tc").forEach((cell, col) => setCell(cell, values[col] ?? ""));
  });
  if (compact && data.length > 0) original.slice(data.length).forEach((row) => row.remove());
}

function signature(table: Element, config: TemplateConfig, estimate = false) {
  const names = [config.preparer, config.departmentHead, config.planningHead, config.director];
  cells(table, 2).forEach((cell, i) => setCell(cell, names[i] ?? ""));
  setCell(cells(table, 0)[1], "TRƯỞNG KHOA");
  if (estimate) setCell(cells(table, 0)[2], "TRƯỞNG PHÒNG KHNV");
}

function dateParts(value: string) {
  const [year, month, day] = value.split("-");
  return { year, month, day };
}
function shortDate(value: string) {
  const { year, month, day } = dateParts(value);
  return day && month && year ? [day, month, year].join("/") : "";
}
function signatureDate(date: string, location: string) {
  const { year, month, day } = dateParts(date);
  return (location ? location + ", " : "") + "ngày " + day + " tháng " + month + " năm " + year;
}

const organizationPattern = /Trung tâm Y tế khu vực Cần Đước/giu;
const departmentPattern = /Khoa Xét nghiệm\s*[–-]\s*(?:Chẩn đoán hình ảnh|CĐHA)/giu;
const rolePattern = /Trưởng khoa XN\s*[–-]\s*CĐHA/giu;

function localize(root: Element, config: TemplateConfig, year: number) {
  for (const p of descendants(root, "p")) {
    replaceText(p, organizationPattern, config.organization);
    replaceText(p, departmentPattern, config.department || "Khoa Xét nghiệm");
    replaceText(p, rolePattern, "Trưởng khoa");
    replaceText(p, /20……/gu, String(year));
  }
}

function shrinkParagraph(p: Element) {
  const props = elements(p, "pPr")[0] ?? p.insertBefore(node(p, "pPr"), p.firstChild);
  const spacing = elements(props, "spacing")[0] ?? props.appendChild(node(p, "spacing"));
  for (const [name, value] of [["before", "0"], ["after", "0"], ["line", "20"], ["lineRule", "exact"]]) {
    spacing.setAttributeNS(w, "w:" + name, value);
  }
}

function styleCheckboxes(body: Element) {
  for (const run of descendants(body, "r")) {
    if (!/[☑☐]/u.test(visibleText(run))) continue;
    const props = elements(run, "rPr")[0];
    for (const child of Array.from(run.children)) {
      if (child === props) continue;
      if (child.localName !== "t") {
        const copy = node(run, "r");
        if (props) copy.appendChild(props.cloneNode(true));
        copy.appendChild(child.cloneNode(true));
        run.before(copy);
        continue;
      }
      for (const part of (child.textContent ?? "").split(/([☑☐])/u).filter(Boolean)) {
        const copy = node(run, "r");
        const styles = props ? props.cloneNode(true) as Element : node(run, "rPr");
        if (part === "☑" || part === "☐") {
          const fonts = elements(styles, "rFonts")[0] ?? styles.insertBefore(node(styles, "rFonts"), styles.firstChild);
          for (const key of ["ascii", "hAnsi", "eastAsia", "cs"]) fonts.setAttributeNS(w, "w:" + key, "Segoe UI Symbol");
          for (const key of ["asciiTheme", "hAnsiTheme", "eastAsiaTheme", "cstheme"]) fonts.removeAttributeNS(w, key);
        }
        copy.appendChild(styles);
        const content = child.cloneNode(false) as Element;
        content.textContent = part;
        content.setAttributeNS(xml, "xml:space", "preserve");
        copy.appendChild(content);
        run.before(copy);
      }
    }
    run.remove();
  }
}

function populate(body: Element, input: ProcurementExport, organizationPatch: string) {
  const { config, record } = input;
  const date = record?.record_date ?? input.date;
  const year = record?.kind === "annual" ? record.payload.plan_year : input.year;
  const [head, t1, t2, t3, t4, , t6, , t8] = elements(body, "tbl");
  const p = elements(body, "p");
  const [left, right] = cells(head, 0);
  const leftPs = elements(left, "p");
  const rightPs = elements(right, "p");
  const dateLine = signatureDate(date, config.location);
  const supplier = input.suppliers.find((s) => s.id === record?.supplier_id);
  const code = "XN.QTQL.017-" + input.form;
  replaceText(leftPs[0], organizationPattern, organizationPatch);
  if (input.form === "KH.01") {
    replaceText(leftPs[0], /…+\/KH-XNCĐHA/gu, record?.code ?? "");
    replaceText(rightPs[0], /Cần Đước, ngày …+ tháng …+ năm 20…+/gu, dateLine);
  }
  localize(body, config, year);
  if (input.form !== "KH.01") {
    for (const header of rightPs) {
      replaceText(header, /XN\.QTQL\.017-BM\.?\d{2}/gu, code);
      replaceText(header, /2\.0/gu, config.version);
      replaceText(header, /…+(?:\/(?:PH|ĐG)-XN)?/gu, record?.code ?? "");
    }
  }

  switch (input.form) {
    case "BM.01": {
      if (record?.kind !== "estimate") throw new Error("Chọn đợt dự trù để xuất.");
      const estimate = record.payload;
      const lines = Array.isArray(estimate.lines) ? estimate.lines : [];
      replaceText(p[0], /\(Định kỳ tháng[^)]*\)/gu, "(Định kỳ tháng " + estimate.period_month + " / " + estimate.period_year
        + " " + box(estimate.plan_type === "MONTHLY") + "  |  Bổ sung đột xuất " + box(estimate.plan_type === "SUPPLEMENTAL")
        + ")");
      if (estimate.reason) {
        const paragraph = node(p[0], "p");
        paragraph.appendChild(elements(p[0], "pPr")[0]?.cloneNode(true) ?? node(p[0], "pPr"));
        p[0].after(paragraph);
        setText(paragraph, "Lý do: " + estimate.reason);
      }
      const row = (l: typeof lines[number], i: number) => [
        String(i + 1), l.name, text(l.trade_name), text(l.manufacturer), l.unit, text(l.bid_decision), text(l.supplier_name),
        input.canViewFinancial ? num(l.unit_price, money) : "", num(l.qty),
        input.canViewFinancial ? formatAmount(l.total_amount) : "",
      ];
      fillRows(t1, 6, 3, lines.filter((l) => l.warehouse_group === "VTTH").map(row));
      fillRows(t1, 2, 3, lines.filter((l) => l.warehouse_group !== "VTTH").map(row));
      setCell(cells(t1, elements(t1, "tr").length - 1)[1], input.canViewFinancial ? formatAmount(estimate.total_amount) : "");
      setText(p[1], dateLine);
      signature(t2, config, true);
      break;
    }
    case "BM.02":
      fillRows(t1, 1, 7, input.suppliers.filter((s) => s.is_active).map((s, i) => [
        String(i + 1), s.name, s.address, s.phone, s.supplied_categories, s.support_engineer_name, s.support_engineer_phone,
      ]));
      setText(p[1], dateLine);
      signature(t2, config);
      break;
    case "BM.03": {
      const items = input.items ?? [];
      fillRows(t1, 1, 6, items.filter((i) => i.warehouse_group === "SINH_PHAM")
        .map((i, n) => [String(n + 1), i.name, i.unit, text(i.manufacturer), text(i.supplier_name)]), true);
      fillRows(t2, 1, 4, items.filter((i) => i.warehouse_group === "HOA_CHAT_XN")
        .map((i, n) => [String(n + 1), i.name, i.unit, [i.manufacturer, i.supplier_name].filter(Boolean).join(" / "), text(i.equipment_name)]), true);
      fillRows(t3, 1, 4, items.filter((i) => i.warehouse_group === "VTTH")
        .map((i, n) => [String(n + 1), i.name, i.unit, text(i.manufacturer), text(i.supplier_name)]), true);
      setText(p[4], dateLine);
      signature(t4, config);
      break;
    }
    case "BM.04": {
      if (record?.kind !== "feedback") throw new Error("Chọn phiếu phản hồi để xuất.");
      const data = record.payload;
      setText(p[1], "Tên nhà cung cấp: " + text(supplier?.name));
      setText(p[2], "Loại hàng hóa phản hồi: " + text(data.item_category));
      setText(p[3], "Số lô / Hạn dùng (nếu có): " + text(data.lot_and_expiry));
      for (let i = 0; i < 7; i++) setCell(cells(t1, i + 1)[1], text(data.criteria?.[i]));
      setText(p[4], "Đề nghị khắc phục: " + text(data.remediation_request)
        + "\nThời hạn hoàn thành khắc phục: " + shortDate(text(data.remediation_deadline)));
      setText(p[5], dateLine);
      signature(t2, config);
      break;
    }
    case "BM.05": {
      if (record?.kind !== "evaluation") throw new Error("Chọn phiếu đánh giá để xuất.");
      const data = record.payload;
      setText(p[1], "Ngày đánh giá: " + shortDate(date) + "  ·  Năm đánh giá: " + data.evaluation_year);
      setText(p[2], "Tên nhà cung cấp: " + text(supplier?.name));
      setText(p[3], "Loại hàng hóa cung cấp: " + text(data.supplied_categories));
      for (let i = 0; i < 7; i++) {
        const result = data.criteria?.[i];
        const [, pass, fail, note] = cells(t1, i + 1);
        setCell(pass, box(result?.passed === true));
        setCell(fail, box(result?.passed === false));
        setCell(note, text(result?.note));
      }
      setCell(cells(t1, 8)[1], box(data.overall_passed === true) + " ĐẠT");
      setCell(cells(t1, 8)[2], box(data.overall_passed === false) + " KHÔNG");
      setText(p[4], "Đề nghị của " + (config.department || "Khoa Xét nghiệm") + ":\n"
        + Object.entries(recommendations).map(([key, label]) => box(data.recommendation === key) + " " + label).join("   ")
        + "\nÝ kiến cụ thể: " + text(data.specific_comments));
      setText(p[5], dateLine);
      signature(t2, config);
      break;
    }
    case "KH.01": {
      if (record?.kind !== "annual") throw new Error("Chọn kế hoạch năm để xuất.");
      const plan = record.payload;
      if (plan.notes) setText(p[12], visibleText(p[12]) + "\nGhi chú: " + plan.notes);
      const signatureNames = [config.departmentHead, config.planningHead, config.director];
      cells(t2, 0).forEach((cell, i) => {
        const paragraphs = elements(cell, "p");
        const target = paragraphs.at(-1)!;
        if (paragraphs.length > 1) setText(target, signatureNames[i]);
        else if (signatureNames[i]) setText(target, visibleText(target) + "\n" + signatureNames[i]);
      });
      fillRows(t4, 1, 10, (Array.isArray(plan.appendix_1) ? plan.appendix_1 : []).map((r, i) => [
        String(i + 1), r.name, r.packaging, r.model, r.manufacturer, r.specifications, num(r.qty), r.note,
      ]));
      fillRows(t6, 1, 10, (Array.isArray(plan.appendix_2) ? plan.appendix_2 : []).map((r, i) => [
        String(i + 1), r.name, r.packaging, r.equipment, r.specifications, num(r.qty), r.note,
      ]));
      fillRows(t8, 1, 10, (Array.isArray(plan.appendix_3) ? plan.appendix_3 : []).map((r, i) => [
        String(i + 1), r.name, r.packaging, r.specifications, num(r.qty), r.note,
      ]));
      // Keep the three existing page boundaries and minimize the empty boundary paragraphs.
      p.filter((para) => !visibleText(para)).forEach(shrinkParagraph);
      break;
    }
  }
  shrinkParagraph(p[p.length - 1]);
  styleCheckboxes(body);
}

function parseXml(raw: string) {
  const doc = new DOMParser().parseFromString(raw, "application/xml");
  if (doc.getElementsByTagNameNS("*", "parsererror").length) throw new Error("XML mẫu mua sắm không hợp lệ.");
  return doc;
}

export async function buildProcurementDocx(input: ProcurementExport, signal: AbortSignal) {
  const response = await fetch(templates[input.form], { signal });
  if (!response.ok) throw new Error("Không tải được phôi Word mua sắm.");
  const [{ unzipSync, zipSync, strToU8, strFromU8 }, { patchDocument, PatchType, TextRun }] = await Promise.all([
    import("fflate"), import("docx"),
  ]);
  const archive = unzipSync(new Uint8Array(await response.arrayBuffer()));
  const part = "word/document.xml";
  const doc = parseXml(strFromU8(archive[part]));
  const body = doc.getElementsByTagNameNS(w, "body")[0];
  if (!body) throw new Error("Thiếu nội dung phôi Word mua sắm.");
  const marker = "org" + crypto.randomUUID().replaceAll("-", "");
  populate(body, input, "{{" + marker + "}}");
  const serializer = new XMLSerializer();
  archive[part] = strToU8(serializer.serializeToString(doc));

  for (const name of Object.keys(archive)) {
    if (/^word\/(?:header|footer)\d+\.xml$/u.test(name)) {
      const part = parseXml(strFromU8(archive[name]));
      localize(part.documentElement, input.config, input.year);
      archive[name] = strToU8(serializer.serializeToString(part));
    }
  }

  const metadata = {
    "docProps/core.xml": { title: formTitles[input.form], creator: input.config.organization, lastModifiedBy: input.config.organization },
    "docProps/app.xml": { Company: input.config.organization, Manager: input.config.departmentHead },
  };
  const obsolete = ["description", "subject", "keywords", "TitlesOfParts", "HeadingPairs", "Template", "Pages", "Words", "Characters", "CharactersWithSpaces", "Lines", "Paragraphs"];
  for (const [name, values] of Object.entries(metadata)) {
    if (!archive[name]) continue;
    const props = parseXml(strFromU8(archive[name]));
    for (const field of obsolete) Array.from(props.getElementsByTagNameNS("*", field)).forEach((n) => n.remove());
    for (const [field, value] of Object.entries(values)) {
      const existing = props.getElementsByTagNameNS("*", field)[0];
      const ns = ["title", "creator"].includes(field) ? "http://purl.org/dc/elements/1.1/" : props.documentElement.namespaceURI;
      const element = existing ?? props.documentElement.appendChild(props.createElementNS(ns, field));
      element.textContent = text(value);
    }
    archive[name] = strToU8(serializer.serializeToString(props));
  }
  signal.throwIfAborted();
  const result = await patchDocument({
    data: zipSync(archive), outputType: "arraybuffer", keepOriginalStyles: true, recursive: false,
    patches: { [marker]: { type: PatchType.PARAGRAPH, children: [new TextRun(text(input.config.organization) || " ")] } },
  });
  signal.throwIfAborted();
  return new Blob([result], { type: mime });
}

