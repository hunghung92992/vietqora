import type { KnowledgeItem, ModuleCode } from "./types";

export function KnowledgeSpecialty({ moduleCode, item }: {
  moduleCode: ModuleCode;
  item: KnowledgeItem;
}) {
  const content = item.content_json;

  if (moduleCode === "MOD-006") {
    const referenceRange = typeof content.reference_range === "string"
      ? content.reference_range
      : "Tham khảo hồ sơ xét nghiệm";
    return (
      <div className="mt-3 rounded-md border border-amber-200 bg-amber-50 p-3 text-xs text-amber-900">
        <strong>Khoảng tham khảo</strong>
        <p className="mt-1">{referenceRange}</p>
        <p className="mt-2 font-medium">
          Chỉ mang tính tham khảo — xác nhận lại theo CLSI EP28 trước khi áp dụng
        </p>
      </div>
    );
  }

  if (moduleCode === "MOD-008") {
    const attachment = typeof content.attachment_url === "string"
      && content.attachment_url.startsWith("https://");
    return (
      <div className="mt-3 grid grid-cols-2 gap-2 text-xs">
        <span>Số hiệu</span><strong>{String(content.document_number ?? "—")}</strong>
        <span>Ban hành</span><strong>{String(content.issued_at ?? "—")}</strong>
        <span>Hiệu lực</span><strong>{String(content.effective_date ?? content.effective_at ?? "—")}</strong>
        {attachment && (
          <a href={String(content.attachment_url)} target="_blank" rel="noopener noreferrer"
            className="col-span-2 text-primary underline">Tải văn bản đính kèm</a>
        )}
      </div>
    );
  }

  if (moduleCode === "MOD-005") {
    return (
      <div className="mt-3 rounded-md bg-blue-50 p-3 text-xs text-blue-950">
        <strong>Gợi ý hình thái học</strong>
        <p className="mt-1">
          {String(content.morphology ?? "Quan sát hình thái và đối chiếu chẩn đoán phân biệt.")}
        </p>
      </div>
    );
  }

  return null;
}
