import { Button } from "@/components/ui/button";

export interface GuideTextListEditorProps {
  label: string;
  values: string[];
  onChange: (values: string[]) => void;
}

export function GuideTextListEditor({ label, values, onChange }: GuideTextListEditorProps) {
  const addRow = () => {
    if (values.length < 20) onChange([...values, ""]);
  };

  return (
    <fieldset className="space-y-2">
      <legend className="text-xs font-semibold text-foreground">{label}</legend>
      <div className="space-y-2">
        {values.map((value, index) => (
          <div key={index} className="flex min-w-0 items-start gap-2">
            <label className="min-w-0 flex-1 space-y-1 text-xs">
              <span className="text-muted-foreground">Dòng {index + 1}</span>
              <textarea
                value={value}
                rows={2}
                maxLength={500}
                aria-label={label + ", dòng " + (index + 1)}
                onChange={(event) => {
                  const next = [...values];
                  next[index] = event.target.value;
                  onChange(next);
                }}
                className="block w-full resize-y rounded-md border border-input bg-background px-3 py-2 text-sm text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              />
            </label>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              aria-label={"Xóa " + label.toLowerCase() + " dòng " + (index + 1)}
              disabled={values.length <= 1}
              onClick={() => onChange(values.filter((_, row) => row !== index))}
            >
              Xóa
            </Button>
          </div>
        ))}
      </div>
      <Button type="button" size="sm" variant="outline" disabled={values.length >= 20} onClick={addRow}>
        Thêm dòng
      </Button>
      <p className="text-[11px] text-muted-foreground">{values.length}/20 dòng</p>
    </fieldset>
  );
}
