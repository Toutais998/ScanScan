import { useEffect, useState } from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ToastPayload } from "./types";
import { applyTheme } from "./theme";
import "./styles/tokens.css";
import "./styles/toast.css";

function ToastIcon({ kind }: { kind: string }) {
  if (kind === "error" || kind === "warning" || kind === "info") {
    return (
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" aria-hidden="true">
        {kind === "info" ? (
          <>
            <circle cx="12" cy="12" r="8.5" />
            <path d="M12 11v5" />
            <circle cx="12" cy="8" r=".7" fill="currentColor" stroke="none" />
          </>
        ) : (
          <>
            <path d="M12 4 3.5 19h17z" />
            <path d="M12 9v4.5" />
            <circle cx="12" cy="17" r=".65" fill="currentColor" stroke="none" />
          </>
        )}
      </svg>
    );
  }
  return (
    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="m5 12.5 4.5 4.5L19 6.5" />
    </svg>
  );
}

export default function ToastWindow() {
  const [payload, setPayload] = useState<ToastPayload | null>(null);
  const [epoch, setEpoch] = useState(0);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    listen<ToastPayload>("toast:show", (event) => {
      setPayload(event.payload);
      setLeaving(false);
      setEpoch((value) => value + 1);
      applyTheme(event.payload.theme);
    })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (!payload) return;
    const leaveTimer = window.setTimeout(() => setLeaving(true), 3000);
    const hideTimer = window.setTimeout(() => {
      void invoke("toast_hide").catch(() => {});
    }, 3130);
    return () => {
      window.clearTimeout(leaveTimer);
      window.clearTimeout(hideTimer);
    };
  }, [payload, epoch]);

  if (!payload) return null;
  const kind = payload.kind || "success";

  return (
    <div className="toast-shell" role="status" aria-live="polite">
      <div className={"toast-card toast-" + kind + (leaving ? " leaving" : "")} key={epoch}>
        <div className="toast-content">
          <span className="toast-icon">
            <ToastIcon kind={kind} />
          </span>
          <span className="toast-text">
            <span className="toast-title">{payload.title}</span>
            {payload.subtitle ? <span className="toast-subtitle">{payload.subtitle}</span> : null}
          </span>
        </div>
        <div className="toast-progress" aria-hidden="true">
          <div className="toast-fill">
            <span className="toast-shimmer" />
          </div>
        </div>
      </div>
    </div>
  );
}

ReactDOM.createRoot(document.getElementById("toast-root") as HTMLElement).render(
  <ToastWindow />,
);
