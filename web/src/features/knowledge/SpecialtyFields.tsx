import { Input } from "@/components/ui/input";
import type { ModuleCode } from "./types";

interface Props {
  moduleCode: ModuleCode;
  values: Record<string, string>;
  onChange: (values: Record<string, string>) => void;
}

interface Field {
  name: string;
  label: string;
  type?: string;
}

const FIELDS: Partial<Record<ModuleCode, Field[]>> = {
  "MOD-006": [
    { name: "specimen", label: "Bệnh phẩm" },
    { name: "reference_range", label: "Khoảng tham chiếu" },
  ],
  "MOD-007": [
    { name: "media_url", label: "Đường dẫn phương tiện" },
    { name: "media_type", label: "Loại phương tiện" },
  ],
  "MOD-008": [
    { name: "document_number", label: "Số hiệu văn bản" },
    { name: "effective_date", label: "Ngày hiệu lực", type: "date" },
  ],
};

export function SpecialtyFields({ moduleCode, values, onChange }: Props) {
  const fields = FIELDS[moduleCode] ?? [];
  if (!fields.length) return null;

  return (
    <div className="grid gap-3 sm:grid-cols-2">
      {fields.map(field => (
        <label key={field.name} className="block space-y-1 text-sm">
          <span>{field.label}</span>
          <Input
            type={field.type ?? "text"}
            value={values[field.name] ?? ""}
            onChange={event => onChange({ ...values, [field.name]: event.target.value })}
          />
        </label>
      ))}
    </div>
  );
}
