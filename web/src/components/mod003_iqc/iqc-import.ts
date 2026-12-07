import type { IqcOperationalChainDto } from "@/lib/types";
import { chainGroupKey, groupOperationalChains } from "./constants";

export interface IqcImportedPoint {
  line: number;
  test: string;
  lot: string;
  level: string;
  value: string;
  chain?: IqcOperationalChainDto;
  error?: string;
}

const headers = ["Mã xét nghiệm", "Lô QC", "Mức", "Kết quả", "Phương pháp"];

function delimitedRows(text: string): string[][] {
  const input = text.replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n").replace(/\n+$/, "");
  const firstLine = input.split("\n", 1)[0] ?? "";
  const separator = firstLine.includes("\t") ? "\t" : firstLine.includes(";") ? ";" : ",";
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let quoted = false;
  let closedQuote = false;
  for (let index = 0; index < input.length; index++) {
    const char = input[index];
    if (quoted) {
      if (char === '"' && input[index + 1] === '"') {
        cell += '"';
        index++;
      } else if (char === '"') {
        quoted = false;
        closedQuote = true;
      } else {
        cell += char;
      }
    } else if (char === separator || char === "\n") {
      row.push(cell);
      cell = "";
      closedQuote = false;
      if (char === "\n") {
        rows.push(row);
        row = [];
      }
    } else if (char === '"' && !cell && !closedQuote) {
      quoted = true;
    } else if (closedQuote) {
      if (char !== " ") throw new Error("Kiểm tra dấu ngoặc kép trong tệp CSV.");
    } else {
      cell += char;
    }
  }
  if (quoted) throw new Error("Tệp CSV có ô chưa đóng dấu ngoặc kép.");
  rows.push([...row, cell]);
  return rows;
}

export function pastedIqcRows(text: string) {
  const lines = text.trim().split(/\r?\n/).filter((line) => line.trim() !== "");
  if (
    lines.length > 0
    && lines.every((line) => /^[-+]?\d+(?:,\d+)?$/.test(line.trim()))
    && lines.some((line) => line.includes(","))
  ) {
    return lines.map((line) => [line.trim()]);
  }
  return delimitedRows(text);
}

export async function readIqcWorkbook(file: File): Promise<string[][]> {
  if (file.size > 5 * 1024 * 1024) throw new Error("Tệp nhập IQC tối đa 5 MB.");
  if (/\.csv$/i.test(file.name)) return delimitedRows(await file.text());
  if (!/\.xlsx$/i.test(file.name)) throw new Error("Chọn tệp .xlsx hoặc .csv.");
  const { readSheet } = await import("read-excel-file/browser");
  return (await readSheet(file, 1)).map((row) => row.map((cell) => cell == null ? "" : String(cell)));
}

function csvCell(value: string): string {
  const safe = /^[=+\-@\t\r]/.test(value) ? "'" + value : value;
  return '"' + safe.replaceAll('"', '""') + '"';
}

export function downloadIqcTemplate(chains: IqcOperationalChainDto[]) {
  const rows = [headers, ...groupOperationalChains(chains).flatMap((group) =>
    group.levels.flatMap((level) => level.chains.map((chain) => [
      chain.test_code, chain.lot_number, `L${chain.level_no}`, "", chain.method_name ?? "",
    ])),
  )];
  const csv = rows.map((row) => row.map(csvCell).join(",")).join("\r\n");
  const url = URL.createObjectURL(new Blob(["\uFEFF", csv], { type: "text/csv;charset=utf-8" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = "mau-nhap-noi-kiem-iqc.csv";
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

const matches = (value: string, input: string) =>
  value.toLocaleLowerCase("vi") === input.replace(/^'(?=[=+\-@])/, "").toLocaleLowerCase("vi");

export function matchIqcRows(
  rawRows: string[][],
  machineChains: IqcOperationalChainDto[],
  scopedChains: IqcOperationalChainDto[],
): IqcImportedPoint[] {
  if (rawRows.length > 1501) throw new Error("Mỗi tệp hỗ trợ tối đa 1.500 dòng.");
  const rows = rawRows.map((cells, index) => ({ cells: cells.map((value) => value.trim()), line: index + 1 }))
    .filter(({ cells }) => cells.some(Boolean));
  const header = rows[0]?.cells[0]?.toLocaleLowerCase("vi");
  const hasHeader = header === "mã xét nghiệm" || header === "test_code";
  const data = hasHeader ? rows.slice(1) : rows;
  const groups = groupOperationalChains(scopedChains);
  const compact = !hasHeader && data.length > 0 && (
    data.every(({ cells }) => cells.length === 1) || (data.length === 1 && data[0].cells.length <= 3)
  );

  if (compact) {
    if (groups.length !== 1) throw new Error("Chọn một xét nghiệm để dán các giá trị đơn, hoặc dán kèm mã xét nghiệm, lô và mức.");
    const values = data.flatMap(({ cells }) => cells);
    if (values.length > 3) throw new Error("Dán giá trị cho tối đa ba mức hoặc dùng bảng đối chiếu mã xét nghiệm, lô và mức.");
    const group = groups[0];
    return values.flatMap((value, index) => {
      const level = group.levels[index];
      const candidates = level?.chains ?? [];
      if (!value) return [];
      const chain = candidates.length === 1 ? candidates[0] : undefined;
      return [{
        line: index + 1, test: group.test_code, lot: chain?.lot_number ?? "",
        level: String(level?.level_no ?? index + 1), value, chain,
        error: chain ? undefined : "Có nhiều lô hoặc thiếu mức. Hãy dùng tệp mẫu để chỉ rõ lô QC.",
      }];
    });
  }

  const result = data.flatMap(({ cells, line }): IqcImportedPoint[] => {
    const [test = "", lot = "", level = "", value = "", method = ""] = cells;
    if (!value && cells.length >= 4) return [];
    const number = Number(level.replace(/^L/i, ""));
    const candidates = machineChains.filter((chain) =>
      matches(chain.test_code, test) && matches(chain.lot_number, lot) && chain.level_no === number
      && (method ? matches(chain.method_name ?? "", method) : !hasHeader || cells.length < 5 || chain.method_name === null),
    );
    const chain = candidates.length === 1 ? candidates[0] : undefined;
    return [{
      line, test, lot, level, value, chain,
      error: cells.length < 4 || cells.some((cell) => cell.length > 256) ? "Cần mã xét nghiệm, lô, mức và kết quả hợp lệ."
        : candidates.length > 1 ? "Trùng mã/lô/mức. Hãy ghi rõ phương pháp."
        : !chain ? "Mã xét nghiệm, lô hoặc mức không khớp với máy và ngày chạy."
        : !chain.target ? "Chưa có mục tiêu hiệu lực."
        : undefined,
    }];
  });
  const levelCounts = new Map<string, number>();
  const levelKey = (chain: IqcOperationalChainDto) =>
    JSON.stringify([chainGroupKey(chain.equipment_id, chain.test_id, chain.method_name), chain.level_no]);
  for (const { chain } of result) {
    if (chain) {
      const key = levelKey(chain);
      levelCounts.set(key, (levelCounts.get(key) ?? 0) + 1);
    }
  }
  return result.map((row) => row.chain && (levelCounts.get(levelKey(row.chain)) ?? 0) > 1
    ? { ...row, error: "Trùng mức trong cùng lượt IQC." }
    : row);
}
