import * as React from "react";
import { Plus, Trash2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { NumberListField } from "./NumberListField";
import type { EditorProps } from "./Ep15Editor";
import { isRecord } from "../utils";

type ProtocolFieldDefinition =
  | { kind: "number"; key: string; label: string; initial: number; step?: number; integer?: boolean; min?: number }
  | { kind: "boolean"; key: string; label: string; initial: boolean }
  | { kind: "select"; key: string; label: string; initial: string; options: { value: string; label: string }[] }
  | { kind: "numbers"; key: string; label: string; initial?: number[] }
  | { kind: "matrix"; key: string; label: string; columns: string[]; initial?: number[][] }
  | { kind: "optionalNumber"; key: string; label: string; initial: number }
  | { kind: "tuples"; key: string; label: string; columns: string[]; initial?: number[][] }
  | { kind: "objects"; key: string; label: string; fields: ProtocolField[]; initial?: Record<string, unknown>[]; minRows?: number }
  | { kind: "cube"; key: string; label: string; initial?: number[][][] };

export type ProtocolField = ProtocolFieldDefinition & { visibleWhen?: { key: string; value: string } };

function initialObject(fields: ProtocolField[]): Record<string, unknown> {
  return fields.reduce<Record<string, unknown>>((result, field) => {
    switch (field.kind) {
      case "number": case "boolean": case "select": result[field.key] = field.initial; break;
      case "optionalNumber": result[field.key] = undefined; break;
      case "objects": result[field.key] = field.initial ?? Array.from({ length: field.minRows ?? 1 }, () => rowDefaults(field)); break;
      case "numbers": case "tuples": case "matrix": case "cube": result[field.key] = field.initial ?? []; break;
    }
    return result;
  }, {});
}

function rowDefaults(field: Extract<ProtocolField, { kind: "objects" }>): Record<string, unknown> { return initialObject(field.fields); }

function NumberCell({ value, disabled, label, integer, onValue }: {
  value: number; disabled: boolean; label: string; integer?: boolean; onValue: (value: number) => void;
}) {
  const [raw, setRaw] = React.useState(String(value));
  const lastEmitted = React.useRef(value);
  React.useEffect(() => {
    if (!Object.is(value, lastEmitted.current)) {
      lastEmitted.current = value;
      setRaw(String(value));
    }
  }, [value]);
  return <Input aria-label={label} type="text" inputMode="decimal" disabled={disabled} value={raw}
    onChange={(event) => {
      const next = event.target.value;
      setRaw(next);
      if (next.trim() === "" || next === "-" || next.endsWith(".")) return;
      const parsed = Number(next);
      if (Number.isFinite(parsed) && (!integer || Number.isInteger(parsed))) {
        lastEmitted.current = parsed;
        onValue(parsed);
      }
    }} className="tabular-nums" />;
}

function OptionalNumberCell({ value, disabled, label, onValue }: { value: unknown; disabled: boolean; label: string; onValue: (value: unknown) => void }) {
  const [raw, setRaw] = React.useState(typeof value === "number" ? String(value) : "");
  const lastEmitted = React.useRef(value);
  React.useEffect(() => {
    if (!Object.is(value, lastEmitted.current)) {
      lastEmitted.current = value;
      setRaw(typeof value === "number" ? String(value) : "");
    }
  }, [value]);
  return <Input aria-label={label} type="text" inputMode="decimal" disabled={disabled} value={raw} placeholder="Để trống nếu không áp dụng" onChange={(event) => {
    const next = event.target.value; setRaw(next);
    if (!next.trim()) { lastEmitted.current = undefined; onValue(undefined); }
    else if (next !== "-" && !next.endsWith(".")) { const parsed = Number(next); if (Number.isFinite(parsed)) { lastEmitted.current = parsed; onValue(parsed); } }
  }} className="tabular-nums" />;
}

function NestedCube({ value, disabled, onChange }: { value: number[][][]; disabled: boolean; onChange: (next: number[][][]) => void }) {
  const days = value.length ? value : [];
  const patchDay = (dayIndex: number, next: number[][]) => onChange(days.map((day, index) => index === dayIndex ? next : day));
  return <div className="space-y-3">
    {days.map((runs, dayIndex) => <fieldset key={dayIndex} className="space-y-2 rounded-md border border-border p-3">
      <legend className="px-1 text-xs font-medium">Ngày {dayIndex + 1}</legend>
      {runs.map((replicates, runIndex) => <div key={runIndex} className="grid gap-2 text-xs sm:grid-cols-[7rem_1fr_auto]">
        <span className="self-center">Lượt {runIndex + 1}</span><NumberListField values={replicates} disabled={disabled} aria-label={`Ngày ${dayIndex + 1}, lượt ${runIndex + 1}`} placeholder="Nhập các lần lặp, cách nhau bằng dấu phẩy" onChangeValues={(next) => patchDay(dayIndex, runs.map((row, index) => index === runIndex ? next : row))} />
        {!disabled && runs.length > 2 ? <Button type="button" variant="ghost" size="sm" aria-label={`Xóa lượt ${runIndex + 1} ngày ${dayIndex + 1}`} onClick={() => patchDay(dayIndex, runs.filter((_, index) => index !== runIndex))}><Trash2 aria-hidden="true" className="size-3.5" /></Button> : null}
      </div>)}
      {!disabled ? <div className="flex flex-wrap gap-2"><Button type="button" variant="outline" size="sm" onClick={() => patchDay(dayIndex, [...runs, []])}><Plus aria-hidden="true" className="size-3.5" />Thêm lượt</Button><Button type="button" variant="ghost" size="sm" disabled={days.length < 2} onClick={() => onChange(days.filter((_, index) => index !== dayIndex))}><Trash2 aria-hidden="true" className="size-3.5" />Xóa ngày</Button></div> : null}
    </fieldset>)}
    {!disabled ? <Button type="button" variant="outline" size="sm" onClick={() => { const runsCount = Math.max(days[0]?.length ?? 2, 2); onChange([...days, Array.from({ length: runsCount }, () => [])]); }}><Plus aria-hidden="true" className="size-3.5" />Thêm ngày</Button> : null}
  </div>;
}

function FieldControl({ field, source, disabled, onValue }: { field: ProtocolField; source: Record<string, unknown>; disabled: boolean; onValue: (value: unknown) => void }) {
  const raw = source[field.key];
  if (field.kind === "number") return <NumberCell label={field.label} value={typeof raw === "number" ? raw : field.initial} integer={field.integer} disabled={disabled} onValue={(next) => onValue(field.min === undefined ? next : Math.max(field.min, next))} />;
  if (field.kind === "optionalNumber") return <OptionalNumberCell label={field.label} value={raw} disabled={disabled} onValue={onValue} />;
  if (field.kind === "boolean") return <label className="flex min-h-10 items-center gap-2 text-xs"><input type="checkbox" checked={typeof raw === "boolean" ? raw : field.initial} disabled={disabled} onChange={(event) => onValue(event.target.checked)} />{field.label}</label>;
  if (field.kind === "select") return <select aria-label={field.label} className="h-10 w-full rounded-md border border-input bg-background px-3 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring" value={typeof raw === "string" ? raw : field.initial} disabled={disabled} onChange={(event) => onValue(event.target.value)}>{field.options.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}</select>;
  if (field.kind === "numbers") return <NumberListField values={Array.isArray(raw) ? raw.filter((item): item is number => typeof item === "number") : field.initial ?? []} disabled={disabled} aria-label={field.label} multiline onChangeValues={onValue} />;
  if (field.kind === "matrix" || field.kind === "tuples") {
    const rows = (Array.isArray(raw) ? raw.filter(Array.isArray) : field.initial ?? []).map((row) => Array.from({ length: field.columns.length }, (_, index) => typeof row[index] === "number" ? row[index] as number : 0));
    return <div className="space-y-2">{rows.map((row, rowIndex) => <fieldset key={rowIndex} className="space-y-2 rounded-md border border-border p-2"><legend className="px-1 text-[11px] font-medium">{field.kind === "matrix" ? `Ngày ${rowIndex + 1}` : `${field.label} ${rowIndex + 1}`}</legend><div className="grid grid-cols-2 gap-2 sm:grid-cols-5">{field.columns.map((column, columnIndex) => <div key={column} className="space-y-1 text-[10px] text-muted-foreground"><span id={`${field.key}-${rowIndex}-${columnIndex}`}>{column}</span><NumberCell label={`${field.label} ${rowIndex + 1}, ${column}`} value={row[columnIndex] ?? 0} disabled={disabled} onValue={(next) => onValue(rows.map((current, index) => index === rowIndex ? current.map((item, i) => i === columnIndex ? next : item) : current))} /></div>)}</div>{!disabled && (field.kind === "tuples" || rows.length > 1) ? <Button type="button" size="sm" variant="ghost" onClick={() => onValue(rows.filter((_, index) => index !== rowIndex))}><Trash2 aria-hidden="true" className="size-3.5" />Xóa dòng</Button> : null}</fieldset>)}{!disabled ? <Button type="button" size="sm" variant="outline" onClick={() => onValue([...rows, field.columns.map(() => 0)])}><Plus aria-hidden="true" className="size-3.5" />Thêm {field.kind === "matrix" ? "ngày" : "dòng"}</Button> : null}</div>;
  }
  if (field.kind === "cube") { const cube = Array.isArray(raw) ? raw.map((day) => Array.isArray(day) ? day.map((run) => Array.isArray(run) ? run.filter((item): item is number => typeof item === "number") : []) : []) : field.initial ?? []; return <NestedCube value={cube} disabled={disabled} onChange={onValue} />; }
  const minimum = field.minRows ?? 1;
  const actualRows = Array.isArray(raw) ? raw.filter(isRecord) : [];
  const rows = Array.isArray(raw)
    ? actualRows
    : field.initial ?? Array.from({ length: minimum }, () => rowDefaults(field));
  return <div className="space-y-3">{rows.map((row, rowIndex) => <fieldset key={rowIndex} className="space-y-2 rounded-md border border-border p-3"><legend className="px-1 text-xs font-medium">{field.label} {rowIndex + 1}</legend>{field.fields.map((child) => <div key={child.key} className="grid gap-1 text-xs sm:grid-cols-[minmax(8rem,11rem)_1fr]"><span className="self-center">{child.label}</span><FieldControl field={child} source={row} disabled={disabled} onValue={(next) => onValue(rows.map((current, index) => index === rowIndex ? { ...current, [child.key]: next } : current))} /></div>)}{!disabled && rows.length > minimum ? <Button type="button" variant="ghost" size="sm" onClick={() => onValue(rows.filter((_, index) => index !== rowIndex))}><Trash2 aria-hidden="true" className="size-3.5" />Xóa mục</Button> : null}</fieldset>)}{!disabled ? <Button type="button" variant="outline" size="sm" onClick={() => onValue([...rows, rowDefaults(field)])}><Plus aria-hidden="true" className="size-3.5" />Thêm {field.label.toLocaleLowerCase("vi")}</Button> : null}</div>;
}

export function StructuredProtocolEditor({ value, disabled, onChange, fields }: EditorProps & { fields: ProtocolField[] }) {
  const defaults = initialObject(fields);
  const displayValue = { ...defaults, ...value };
  const emit = (key: string, next: unknown) => { if (disabled) return; onChange({ ...defaults, ...value, [key]: next }); };
  const visibleFields = fields.filter((field) => !field.visibleWhen || displayValue[field.visibleWhen.key] === field.visibleWhen.value);
  return <div className="space-y-3">{visibleFields.map((field) => <section key={field.key} className="space-y-2 rounded-md border border-border bg-background/50 p-3"><h4 className="text-xs font-semibold text-foreground">{field.label}</h4><FieldControl field={field} source={displayValue} disabled={disabled} onValue={(next) => emit(field.key, next)} /></section>)}</div>;
}
