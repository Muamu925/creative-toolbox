import { ChevronsUpDown, FolderOpen } from "lucide-react";
import { pickSinglePathDialog } from "../lib/tauri";
import type { ConfigField } from "../types/plugin";
import { AppleSlider } from "./AppleSlider";
import { AppleSwitch } from "./AppleSwitch";

interface SchemaFormProps {
  fields: ConfigField[];
  values: Record<string, unknown>;
  onChange: (next: Record<string, unknown>) => void;
  disabled?: boolean;
}

/**
 * Renders fields as authentic macOS System Settings grouped rows:
 * Tahoe switches, inline pop-up selects with double chevrons, and blue capsule sliders.
 */
export function SchemaForm({ fields, values, onChange, disabled }: SchemaFormProps) {
  if (fields.length === 0) {
    return (
      <div className="apple-row justify-center py-6 text-[12.5px] text-[var(--ink-muted)]">
        无可调参数
      </div>
    );
  }

  const updateField = (key: string, value: unknown) => {
    onChange({ ...values, [key]: value });
  };

  const handleBrowsePath = async (key: string) => {
    try {
      const selected = await pickSinglePathDialog(true);
      if (selected) updateField(key, selected);
    } catch {
      // 保留手动输入
    }
  };

  return (
    <>
      {fields.map((field) => {
        const rawVal = values[field.key] ?? field.default;

        if (field.field_type === "boolean") {
          const checked = Boolean(rawVal);
          return (
            <div key={field.key} className="apple-row">
              <label
                htmlFor={`field-${field.key}`}
                className="cursor-pointer text-[13px] text-[var(--ink-primary)]"
              >
                {field.label}
              </label>
              <AppleSwitch
                id={`field-${field.key}`}
                checked={checked}
                disabled={disabled}
                ariaLabel={field.label}
                onChange={(next) => updateField(field.key, next)}
              />
            </div>
          );
        }

        if (field.field_type === "select") {
          const strVal = typeof rawVal === "string" ? rawVal : String(rawVal ?? "");
          return (
            <div key={field.key} className="apple-row">
              <label
                htmlFor={`field-${field.key}`}
                className="text-[13px] text-[var(--ink-primary)]"
              >
                {field.label}
              </label>
              <div className="apple-inline-select-wrap">
                <select
                  id={`field-${field.key}`}
                  value={strVal}
                  disabled={disabled}
                  onChange={(e) => updateField(field.key, e.target.value)}
                  className="apple-inline-select"
                >
                  {field.options.map((opt) => (
                    <option key={opt.value} value={opt.value}>
                      {opt.label}
                    </option>
                  ))}
                </select>
                <ChevronsUpDown
                  className="pointer-events-none absolute right-1.5 h-3.5 w-3.5 text-[var(--ink-muted)]"
                  strokeWidth={2}
                />
              </div>
            </div>
          );
        }

        if (field.field_type === "slider") {
          const numVal =
            typeof rawVal === "number" ? rawVal : Number(rawVal ?? field.min ?? 0);
          return (
            <div key={field.key} className="apple-row">
              <label
                htmlFor={`field-${field.key}`}
                className="shrink-0 text-[13px] text-[var(--ink-primary)]"
              >
                {field.label}
              </label>
              <div className="flex w-full max-w-[300px] items-center gap-3">
                <AppleSlider
                  id={`field-${field.key}`}
                  min={field.min ?? 0}
                  max={field.max ?? 100}
                  step={field.step ?? 1}
                  value={numVal}
                  disabled={disabled}
                  onChange={(next) => updateField(field.key, next)}
                />
                <span className="tabular-nums w-7 shrink-0 text-right font-mono text-[12px] text-[var(--ink-secondary)]">
                  {numVal}
                </span>
              </div>
            </div>
          );
        }

        if (field.field_type === "number") {
          const numVal = typeof rawVal === "number" ? rawVal : Number(rawVal ?? 0);
          return (
            <div key={field.key} className="apple-row">
              <label
                htmlFor={`field-${field.key}`}
                className="text-[13px] text-[var(--ink-primary)]"
              >
                {field.label}
              </label>
              <input
                id={`field-${field.key}`}
                type="number"
                min={field.min ?? undefined}
                max={field.max ?? undefined}
                step={field.step ?? 1}
                value={numVal}
                disabled={disabled}
                onChange={(e) => updateField(field.key, Number(e.target.value))}
                className="apple-input tabular-nums h-8 w-[110px] px-2.5 text-right font-mono text-[12.5px]"
              />
            </div>
          );
        }

        if (field.field_type === "path") {
          const strVal = typeof rawVal === "string" ? rawVal : "";
          return (
            <div key={field.key} className="apple-row">
              <label
                htmlFor={`field-${field.key}`}
                className="shrink-0 text-[13px] text-[var(--ink-primary)]"
              >
                {field.label}
              </label>
              <div className="flex w-full max-w-[340px] items-center gap-2">
                <input
                  id={`field-${field.key}`}
                  type="text"
                  value={strVal}
                  disabled={disabled}
                  placeholder="默认路径"
                  onChange={(e) => updateField(field.key, e.target.value)}
                  className="apple-input h-8 min-w-0 flex-1 px-2.5 font-mono text-[12px]"
                />
                <button
                  type="button"
                  disabled={disabled}
                  onClick={() => handleBrowsePath(field.key)}
                  className="apple-btn apple-btn-secondary h-8 shrink-0 px-3 text-[12px]"
                >
                  <FolderOpen className="h-3.5 w-3.5" strokeWidth={1.75} />
                  <span>目录</span>
                </button>
              </div>
            </div>
          );
        }

        const textVal = typeof rawVal === "string" ? rawVal : String(rawVal ?? "");
        return (
          <div key={field.key} className="apple-row">
            <label
              htmlFor={`field-${field.key}`}
              className="shrink-0 text-[13px] text-[var(--ink-primary)]"
            >
              {field.label}
            </label>
            <input
              id={`field-${field.key}`}
              type="text"
              value={textVal}
              disabled={disabled}
              onChange={(e) => updateField(field.key, e.target.value)}
              className="apple-input h-8 w-[190px] px-2.5 text-[12.5px]"
            />
          </div>
        );
      })}
    </>
  );
}
