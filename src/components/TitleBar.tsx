import { api } from "../api";
import type { RuntimeStatus } from "../types";

const IS_MAC = typeof navigator !== "undefined" && /Mac/i.test(navigator.userAgent);

function overallStatus(runtime: RuntimeStatus): { state: string; label: string } {
  if (runtime.ocr.state === "error" || runtime.formula.state === "error")
    return { state: "error", label: "服务异常" };
  if (runtime.ocr.state === "loading" || runtime.formula.state === "loading")
    return { state: "loading", label: "服务启动中" };
  if (runtime.ocr.state === "ready") return { state: "ready", label: "服务就绪" };
  return { state: "idle", label: "服务待启动" };
}

export function TitleBar({
  runtime,
  onOpenSettings,
}: {
  runtime: RuntimeStatus;
  onOpenSettings: () => void;
}) {
  const status = overallStatus(runtime);
  return (
    <header className={"titlebar" + (IS_MAC ? " titlebar--macos" : "")}>
      <div className="titlebar-brand" data-tauri-drag-region>
        <span className="brand-mark">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <path d="M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
            <circle cx="12" cy="12" r="1.7" fill="currentColor" />
          </svg>
        </span>
        <span className="brand-name">ScanScan</span>
      </div>
      <button type="button" className="titlebar-status" onClick={onOpenSettings} title="打开设置与诊断">
        <span className={"status-dot " + status.state} />
        {status.label}
      </button>
      <div
        className="titlebar-drag"
        data-tauri-drag-region
        onDoubleClick={IS_MAC ? undefined : () => void api.windowToggleMaximize()}
      />
      {!IS_MAC && (
        <div className="window-actions">
          <button type="button" className="window-btn" aria-label="最小化" onClick={() => void api.windowMinimize()}>
            <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 6h8" stroke="currentColor" strokeWidth="1.2" /></svg>
          </button>
          <button type="button" className="window-btn" aria-label="最大化/还原" onClick={() => void api.windowToggleMaximize()}>
            <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><rect x="2.3" y="2.3" width="7.4" height="7.4" rx="1" fill="none" stroke="currentColor" strokeWidth="1.2" /></svg>
          </button>
          <button type="button" className="window-btn close" aria-label="关闭到托盘" onClick={() => void api.windowClose()}>
            <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="m2.6 2.6 6.8 6.8M9.4 2.6 2.6 9.4" stroke="currentColor" strokeWidth="1.2" /></svg>
          </button>
        </div>
      )}
    </header>
  );
}
