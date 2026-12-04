import type { KeyboardEvent } from "react";
import { IconFormula, IconSettings, IconTable, IconText } from "../icons";
import type { Mode } from "../types";

const MODES: { id: Mode; label: string; icon: typeof IconText }[] = [
  { id: "text", label: "文本", icon: IconText },
  { id: "formula", label: "公式", icon: IconFormula },
  { id: "table", label: "表格", icon: IconTable },
];

export function ModeRail({
  mode,
  onMode,
  onOpenSettings,
}: {
  mode: Mode;
  onMode: (mode: Mode) => void;
  onOpenSettings: () => void;
}) {
  function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const index = MODES.findIndex((item) => item.id === mode);
    const next = event.key === "ArrowDown" ? (index + 1) % MODES.length : (index - 1 + MODES.length) % MODES.length;
    onMode(MODES[next].id);
    const buttons = event.currentTarget.querySelectorAll<HTMLButtonElement>(".rail-item");
    buttons[next]?.focus();
  }

  return (
    <nav className="rail" aria-label="识别模式">
      <div className="rail-modes" role="tablist" aria-orientation="vertical" onKeyDown={handleKeyDown}>
        {MODES.map((item) => {
          const Icon = item.icon;
          const active = mode === item.id;
          return (
            <button
              key={item.id}
              type="button"
              role="tab"
              aria-selected={active}
              aria-controls="workspace-panel"
              aria-label={item.label + "识别"}
              tabIndex={active ? 0 : -1}
              className={"rail-item" + (active ? " active" : "")}
              title={item.label + "识别"}
              onClick={() => onMode(item.id)}
            >
              <Icon size={20} />
              <span>{item.label}</span>
            </button>
          );
        })}
      </div>
      <div className="rail-spacer" />
      <button type="button" className="rail-item" onClick={onOpenSettings} title="设置 (Ctrl+,)">
        <IconSettings size={20} />
        <span>设置</span>
      </button>
    </nav>
  );
}
