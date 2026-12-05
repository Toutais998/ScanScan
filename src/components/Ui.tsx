import type { ReactNode } from "react";

export function Spinner({ size = 14 }: { size?: number }) {
  return <span className="spinner" style={{ width: size, height: size }} aria-hidden="true" />;
}

export function Badge({
  children,
  tone = "neutral",
  dotState,
}: {
  children: ReactNode;
  tone?: "neutral" | "success" | "warning" | "danger";
  dotState?: string;
}) {
  return (
    <span className={"badge" + (tone !== "neutral" ? " badge-" + tone : "")}>
      {dotState ? <span className={"status-dot " + dotState} /> : null}
      {children}
    </span>
  );
}

export function StatusDot({ state }: { state: string }) {
  return <span className={"status-dot " + state} aria-hidden="true" />;
}

export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="kbd">{children}</kbd>;
}

export function Switch({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className={"switch" + (checked ? " on" : "")}
      onClick={() => onChange(!checked)}
    >
      <span className="switch-thumb" />
    </button>
  );
}

export function Segmented<T extends string | number>({
  value,
  options,
  onChange,
  ariaLabel,
}: {
  value: T;
  options: { value: T; label: string }[];
  onChange: (value: T) => void;
  ariaLabel: string;
}) {
  return (
    <div className="segmented" role="radiogroup" aria-label={ariaLabel}>
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          role="radio"
          aria-checked={value === option.value}
          className={"segment" + (value === option.value ? " selected" : "")}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function StatusRow({
  label,
  state,
  detail,
  action,
}: {
  label: string;
  state: string;
  detail?: string;
  action?: ReactNode;
}) {
  return (
    <div className="diag-row">
      <span className="diag-label">{label}</span>
      <span className="diag-value">
        <StatusDot state={state} />
        <span className="diag-detail">{detail ?? state}</span>
        {action}
      </span>
    </div>
  );
}
