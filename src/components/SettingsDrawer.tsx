import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { IconClose, IconRefresh } from "../icons";
import type { RuntimeStatus, Settings, Theme, TextEngine } from "../types";
import { Segmented, StatusRow, Switch } from "./Ui";

const IS_MAC = typeof navigator !== "undefined" && /Mac/i.test(navigator.userAgent);
const PATH_PLACEHOLDER = {
  ocrPython: IS_MAC ? "…/sidecar/.venv/bin/python3" : "D:\\...\\sidecar\\.venv\\Scripts\\python.exe",
  formulaPython: IS_MAC ? "…/TexTeller/.venv/bin/python3" : "D:\\...\\TexTeller\\.venv\\Scripts\\python.exe",
  formulaModelDir: IS_MAC ? "留空则使用 HuggingFace 本地缓存" : "D:\\...\\TexTeller\\hf_texteller",
};

export function SettingsDrawer({
  open,
  settings,
  runtime,
  onClose,
  onPatch,
  onRestart,
}: {
  open: boolean;
  settings: Settings | null;
  runtime: RuntimeStatus;
  onClose: () => void;
  onPatch: (patch: Partial<Settings>) => void;
  onRestart: () => void;
}) {
  const [paths, setPaths] = useState({ ocrPython: "", formulaPython: "", formulaModelDir: "" });
  const closeRef = useRef<HTMLButtonElement>(null);
  const panelRef = useRef<HTMLElement>(null);

  useEffect(() => {
    if (settings) {
      setPaths({
        ocrPython: settings.ocrPython,
        formulaPython: settings.formulaPython,
        formulaModelDir: settings.formulaModelDir,
      });
    }
  }, [settings]);

  useEffect(() => {
    if (!open) return;
    const previous = document.activeElement as HTMLElement | null;
    closeRef.current?.focus();
    function onKeyDown(event: KeyboardEvent) {
      if (event.key !== "Tab" || !panelRef.current) return;
      const nodes = Array.from(
        panelRef.current.querySelectorAll<HTMLElement>(
          "button:not([disabled]), input:not([disabled]), [tabindex]:not([tabindex=\"-1\"])",
        ),
      ).filter((element) => element.offsetParent !== null);
      if (nodes.length === 0) return;
      const first = nodes[0];
      const last = nodes[nodes.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("keydown", onKeyDown);
      previous?.focus?.();
    };
  }, [open]);

  async function browse(kind: "file" | "folder", key: keyof typeof paths) {
    const value = await api.pickPath(kind);
    if (!value) return;
    setPaths((prev) => ({ ...prev, [key]: value }));
    onPatch({ [key]: value } as Partial<Settings>);
  }

  if (!open) return null;

  return (
    <>
      <div className="scrim" onClick={onClose} aria-hidden="true" />
      <aside ref={panelRef} className="drawer" role="dialog" aria-modal="true" aria-labelledby="settings-title">
        <header className="drawer-header">
          <h2 id="settings-title">设置</h2>
          <button ref={closeRef} type="button" className="btn btn-ghost btn-icon" aria-label="关闭设置" onClick={onClose}>
            <IconClose size={17} />
          </button>
        </header>
        <div className="drawer-body">
          {!settings ? (
            <div className="skeleton-wrap">
              {[80, 60, 90, 70].map((width, index) => (
                <span key={index} className="skeleton-line" style={{ width: width + "%" }} />
              ))}
            </div>
          ) : (
            <>
              <section className="settings-section">
                <h3 className="section-title">通用</h3>
                <div className="settings-row">
                  <div className="settings-label">
                    <span>识别后自动复制</span>
                    <span className="meta">文本识别成功后直接写入 Windows 剪贴板，并弹出 3 秒提示。</span>
                  </div>
                  <Switch
                    label="识别后自动复制"
                    checked={settings.autoCopy}
                    onChange={(value) => onPatch({ autoCopy: value })}
                  />
                </div>
                <div className="settings-row">
                  <div className="settings-label">
                    <span>文本识别引擎</span>
                    <span className="meta">本机 OCR 更快；RapidOCR 对复杂版式更稳。</span>
                  </div>
                  <Segmented<TextEngine>
                    ariaLabel="文本识别引擎"
                    value={settings.textEngine}
                    options={[
                      { value: "native", label: "本机" },
                      { value: "rapid", label: "RapidOCR" },
                    ]}
                    onChange={(value) => onPatch({ textEngine: value })}
                  />
                </div>
                <div className="settings-row">
                  <div className="settings-label">
                    <span>主题</span>
                    <span className="meta">深色适合长时间识别工作。</span>
                  </div>
                  <Segmented<Theme>
                    ariaLabel="主题"
                    value={settings.theme}
                    options={[
                      { value: "dark", label: "深色" },
                      { value: "light", label: "浅色" },
                      { value: "system", label: "系统" },
                    ]}
                    onChange={(value) => onPatch({ theme: value })}
                  />
                </div>
                <div className="settings-row">
                  <div className="settings-label">
                    <span>TXT 默认分隔符</span>
                    <span className="meta">导出 TXT 时使用，默认 “|”。</span>
                  </div>
                  <input
                    className="input mono delimiter-settings"
                    value={settings.tableDelimiter}
                    maxLength={8}
                    aria-label="TXT 默认分隔符"
                    onChange={(event) => onPatch({ tableDelimiter: event.target.value })}
                  />
                </div>
                <div className="settings-row">
                  <div className="settings-label">
                    <span>启动时预加载公式模型</span>
                    <span className="meta">提前占用约 1 GB 内存/显存，首次识别更快。</span>
                  </div>
                  <Switch
                    label="启动时预加载公式模型"
                    checked={settings.preloadFormula}
                    onChange={(value) => onPatch({ preloadFormula: value })}
                  />
                </div>
                <div className="settings-row">
                  <div className="settings-label">
                    <span>公式精度</span>
                    <span className="meta">默认 4 兼顾准确率；数值越大越慢。</span>
                  </div>
                  <div className="beams-settings">
                    <Segmented<number>
                      ariaLabel="公式识别束数"
                      options={[1, 2, 3, 4, 5, 6].map((n) => ({ value: n, label: String(n) }))}
                      value={settings.formulaBeams}
                      onChange={(value) => onPatch({ formulaBeams: value })}
                    />
                  </div>
                </div>
              </section>

              

              <section className="settings-section">
                <h3 className="section-title">
                  诊断
                  <button type="button" className="btn btn-ghost btn-compact" onClick={onRestart}>
                    <IconRefresh size={14} /> 重启 Worker
                  </button>
                </h3>
                <div className="diag-list">
                  <StatusRow label="本机 OCR" state={runtime.nativeOcr.state} detail={runtime.nativeOcr.detail} />
                  <StatusRow label="RapidOCR / 表格" state={runtime.ocr.state} detail={runtime.ocr.detail} />
                  <StatusRow label="TexTeller 公式" state={runtime.formula.state} detail={runtime.formula.detail} />
                  <StatusRow
                    label="GPU"
                    state={runtime.gpu === "检测中" ? "loading" : "ready"}
                    detail={runtime.gpu}
                  />
                </div>
                {runtime.warnings.length > 0 ? (
                  <ul className="warnings">
                    {runtime.warnings.map((warning) => (
                      <li key={warning}>{warning}</li>
                    ))}
                  </ul>
                ) : null}
              </section>

              <section className="settings-section">
                <h3 className="section-title">热键</h3>
                <div className="settings-row">
                  <div className="settings-label">
                    <span>识别剪贴板图片</span>
                    <span className="meta">无需打开主窗口，识别成功后自动复制。</span>
                  </div>
                  <span className="hotkey-group">
                    <kbd className="kbd">Alt</kbd>
                    <kbd className="kbd">Shift</kbd>
                    <kbd className="kbd">O</kbd>
                  </span>
                </div>
                <div className="settings-row">
                  <div className="settings-label">
                    <span>粘贴 / 打开 / 识别</span>
                    <span className="meta">窗口内快捷键。</span>
                  </div>
                  <span className="hotkey-group">
                    <kbd className="kbd">Ctrl</kbd><kbd className="kbd">V</kbd>
                    <kbd className="kbd">Ctrl</kbd><kbd className="kbd">O</kbd>
                    <kbd className="kbd">Ctrl</kbd><kbd className="kbd">Enter</kbd>
                  </span>
                </div>
              </section>

              
              <section className="settings-section">
                <h3 className="section-title">路径</h3>
                <PathField
                  label="OCR Python"
                  value={paths.ocrPython}
                  placeholder={PATH_PLACEHOLDER.ocrPython}
                  onChange={(value) => setPaths((prev) => ({ ...prev, ocrPython: value }))}
                  onCommit={() => onPatch({ ocrPython: paths.ocrPython })}
                  onBrowse={() => void browse("file", "ocrPython")}
                />
                <PathField
                  label="TexTeller Python"
                  value={paths.formulaPython}
                  placeholder={PATH_PLACEHOLDER.formulaPython}
                  onChange={(value) => setPaths((prev) => ({ ...prev, formulaPython: value }))}
                  onCommit={() => onPatch({ formulaPython: paths.formulaPython })}
                  onBrowse={() => void browse("file", "formulaPython")}
                />
                <PathField
                  label="TexTeller 模型目录"
                  value={paths.formulaModelDir}
                  placeholder={PATH_PLACEHOLDER.formulaModelDir}
                  onChange={(value) => setPaths((prev) => ({ ...prev, formulaModelDir: value }))}
                  onCommit={() => onPatch({ formulaModelDir: paths.formulaModelDir })}
                  onBrowse={() => void browse("folder", "formulaModelDir")}
                />
                <p className="meta settings-note">
                  修改路径会自动重启对应 worker。RapidOCR 模型随 Python 包安装；TexTeller 模型目录留空时使用本机 HuggingFace 缓存的默认模型。
                </p>
              </section>

            </>
          )}
        </div>
        <footer className="drawer-footer meta">设置自动保存 · 识别全程离线</footer>
      </aside>
    </>
  );
}

function PathField({
  label,
  value,
  placeholder,
  onChange,
  onCommit,
  onBrowse,
}: {
  label: string;
  value: string;
  placeholder: string;
  onChange: (value: string) => void;
  onCommit: () => void;
  onBrowse: () => void;
}) {
  return (
    <label className="path-field">
      <span className="path-label">{label}</span>
      <span className="path-input-row">
        <input
          className="input mono"
          value={value}
          placeholder={placeholder}
          title={value}
          spellCheck={false}
          onChange={(event) => onChange(event.target.value)}
          onBlur={onCommit}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.currentTarget.blur();
            }
          }}
        />
        <button type="button" className="btn btn-secondary btn-compact" onClick={onBrowse}>
          浏览
        </button>
      </span>
    </label>
  );
}
