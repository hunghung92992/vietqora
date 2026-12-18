import * as React from "react";

import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { parseTsvNumbers } from "../utils";

function formatNumberList(values: number[]): string {
  return values.join(", ");
}

function sameNumberArray(a: number[], b: number[]): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) {
    if (a[i] !== b[i]) return false;
  }
  return true;
}

export interface NumberListFieldProps {
  id?: string;
  values: number[];
  disabled?: boolean;
  multiline?: boolean;
  rows?: number;
  placeholder?: string;
  className?: string;
  "aria-label"?: string;
  onChangeValues: (next: number[]) => void;
}

/**
 * Ô nhập dãy số an toàn cho trải nghiệm gõ liên tục:
 * giữ nguyên chuỗi thô (dấu phẩy, dấu chấm thập phân, khoảng trắng) trong lúc đang nhập,
 * chỉ đồng bộ lại khi mảng số thay đổi từ bên ngoài (Nạp mẫu / Dán Excel / Xóa trắng / Đổi hồ sơ).
 */
export function NumberListField({
  id,
  values,
  disabled,
  multiline = false,
  rows = 4,
  placeholder,
  className,
  "aria-label": ariaLabel,
  onChangeValues,
}: NumberListFieldProps) {
  const [rawText, setRawText] = React.useState(() => formatNumberList(values));
  const lastEmittedRef = React.useRef<number[]>(values);
  const focusedRef = React.useRef(false);

  React.useEffect(() => {
    if (focusedRef.current && sameNumberArray(values, lastEmittedRef.current)) {
      return;
    }
    lastEmittedRef.current = values;
    setRawText(formatNumberList(values));
  }, [values]);

  const handleChange = (nextRaw: string) => {
    setRawText(nextRaw);
    const parsed = parseTsvNumbers(nextRaw);
    lastEmittedRef.current = parsed;
    onChangeValues(parsed);
  };

  const handleBlur = () => {
    focusedRef.current = false;
    setRawText(formatNumberList(lastEmittedRef.current));
  };

  if (multiline) {
    return (
      <Textarea
        id={id}
        rows={rows}
        disabled={disabled}
        aria-label={ariaLabel}
        placeholder={placeholder}
        className={`${className ?? ""} tabular-nums`}
        value={rawText}
        onFocus={() => {
          focusedRef.current = true;
        }}
        onBlur={handleBlur}
        onChange={(e) => handleChange(e.target.value)}
      />
    );
  }

  return (
    <Input
      id={id}
      disabled={disabled}
      aria-label={ariaLabel}
      placeholder={placeholder}
      className={`${className ?? ""} tabular-nums`}
      value={rawText}
      onFocus={() => {
        focusedRef.current = true;
      }}
      onBlur={handleBlur}
      onChange={(e) => handleChange(e.target.value)}
    />
  );
}
