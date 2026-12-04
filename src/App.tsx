import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { api } from "./api";
import { ModeRail } from "./components/ModeRail";
import { ResultPane } from "./components/ResultPane";
import { SettingsDrawer } from "./components/SettingsDrawer";
import { SourceCard } from "./components/SourceCard";
import { TitleBar } from "./components/TitleBar";
import type {
  FormulaResult,
  ImagePayload,
  LoadedInput,
  Mode,
  PdfPayload,
  PdfViewState,
  RuntimeStatus,
  Settings,
  TableResult,
  TextResult,
} from "./types";
import { EMPTY_RUNTIME } from "./types";
import { applyTheme, watchSystemTheme } from "./theme";

function message(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

function normalizeRows(rows: string[][]): string[][] {
  const cols = rows.reduce((max, row) => Math.max(max, row.length), 0);
  return rows.map((row) => Array.from({ length: cols }, (_, index) => row[index] ?? ""));
}

export default function App() {
  const [mode, setMode] = useState<Mode>("text");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [runtime, setRuntime] = useState<RuntimeStatus>(EMPTY_RUNTIME);
  const [image, setImage] = useState<ImagePayload | null>(null);
  const [pdfDoc, setPdfDoc] = useState<PdfViewState | null>(null);
  const [pageLoading, setPageLoading] = useState(false);
  const [textResult, setTextResult] = useState<TextResult | null>(null);
  const [formulaResult, setFormulaResult] = useState<FormulaResult | null>(null);
  const [tableResult, setTableResult] = useState<TableResult | null>(null);
  const [rows, setRows] = useState<string[][]>([]);
  const [busy, setBusy] = useState<Mode | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  const busyRef = useRef<Mode | null>(null);
  const imageRef = useRef<ImagePayload | null>(null);
  const modeRef = useRef<Mode>("text");
  const pageLoadingRef = useRef(false);

  busyRef.current = busy;
  imageRef.current = image;
  modeRef.current = mode;
  pageLoadingRef.current = pageLoading;

  const refreshRuntime = useCallback(async () => {
    try {
      setRuntime(await api.getRuntimeStatus());
    } catch {
      /* diagnostics are best-effort */
    }
  }, []);

  useEffect(() => {
    let disposed = false;
    (async () => {
      try {
        const [loadedSettings, loadedRuntime] = await Promise.all([
          api.getSettings(),
          api.getRuntimeStatus(),
        ]);
        if (disposed) return;
        setSettings(loadedSettings);
        setRuntime(loadedRuntime);
        applyTheme(loadedSettings.theme);
      } catch (error) {
        setError(message(error));
      }
    })();
    const timer = window.setInterval(() => void refreshRuntime(), 2500);
    return () => {
      disposed = true;
      window.clearInterval(timer);
    };
  }, [refreshRuntime]);

  useEffect(() => {
    if (!settings) return;
    applyTheme(settings.theme);
    return watchSystemTheme(settings.theme, () => applyTheme(settings.theme));
  }, [settings]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    getCurrentWebviewWindow()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          setDragOver(true);
        } else if (event.payload.type === "drop") {
          setDragOver(false);
          const path = event.payload.paths[0];
          if (path) void loadPath(path);
        } else {
          setDragOver(false);
        }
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

  const applyImage = useCallback(async (payload: ImagePayload) => {
    if (busyRef.current || pageLoadingRef.current) return;
    setImage(payload);
    setPdfDoc(null);
    setTextResult(null);
    setFormulaResult(null);
    setTableResult(null);
    setRows([]);
    setError(null);
  }, []);

  const applyPdf = useCallback(async (payload: PdfPayload) => {
    if (busyRef.current || pageLoadingRef.current) return;
    setImage(payload.page);
    setPdfDoc({
      docId: payload.docId,
      pageCount: payload.pageCount,
      pageIndex: payload.pageIndex,
    });
    setTextResult(null);
    setFormulaResult(null);
    setTableResult(null);
    setRows([]);
    setError(null);
  }, []);

  const applyLoadedInput = useCallback(
    async (input: LoadedInput) => {
      if (input.kind === "pdf" && input.pdf) {
        await applyPdf(input.pdf);
      } else if (input.image) {
        await applyImage(input.image);
      }
    },
    [applyImage, applyPdf],
  );

  const loadPath = useCallback(
    async (path: string) => {
      try {
        await applyLoadedInput(await api.loadInputPath(path));
      } catch (error) {
        setError(message(error));
      }
    },
    [applyLoadedInput],
  );

  const pasteImage = useCallback(async () => {
    try {
      await applyImage(await api.loadClipboardImage());
    } catch (error) {
      setError(message(error));
    }
  }, [applyImage]);

  const pickImage = useCallback(async () => {
    try {
      const picked = await api.pickInput();
      if (picked) await applyLoadedInput(picked);
    } catch (error) {
      setError(message(error));
    }
  }, [applyLoadedInput]);

  const changePdfPage = useCallback(
    async (nextIndex: number) => {
      const document = pdfDoc;
      if (
        !document ||
        busyRef.current ||
        pageLoadingRef.current ||
        nextIndex < 0 ||
        nextIndex >= document.pageCount
      ) {
        return;
      }
      setPageLoading(true);
      setError(null);
      try {
        const page = await api.loadPdfPage(document.docId, nextIndex);
        setImage(page);
        setPdfDoc({ ...document, pageIndex: nextIndex });
        setTextResult(null);
        setFormulaResult(null);
        setTableResult(null);
        setRows([]);
      } catch (error) {
        setError(message(error));
      } finally {
        setPageLoading(false);
      }
    },
    [pdfDoc],
  );

  const recognize = useCallback(async () => {
    const currentImage = imageRef.current;
    if (!currentImage || busyRef.current) return;
    const requestMode = mode;
    const requestImageId = currentImage.id;
    setBusy(mode);
    setError(null);
    try {
      if (requestMode === "text") {
        const result = await api.recognizeText(requestImageId, settings?.textEngine);
        if (imageRef.current?.id === requestImageId && modeRef.current === requestMode) setTextResult(result);
      } else if (requestMode === "formula") {
        const result = await api.recognizeFormula(requestImageId);
        if (imageRef.current?.id === requestImageId && modeRef.current === requestMode) setFormulaResult(result);
      } else {
        const result = await api.recognizeTable(requestImageId);
        if (imageRef.current?.id === requestImageId && modeRef.current === requestMode) {
          setTableResult(result);
          setRows(normalizeRows(result.rows));
        }
      }
    } catch (error) {
      setError(message(error));
    } finally {
      setBusy(null);
      void refreshRuntime();
    }
  }, [mode, settings?.textEngine, refreshRuntime]);

  const patchSettings = useCallback(
    async (patch: Partial<Settings>) => {
      if (!settings) return;
      const next = { ...settings, ...patch };
      setSettings(next);
      if (patch.theme) applyTheme(next.theme);
      try {
        const saved = await api.updateSettings(next);
        setSettings(saved);
      } catch (error) {
        setError(message(error));
      }
    },
    [settings],
  );

  const switchMode = useCallback(
    (next: Mode) => {
      setMode(next);
      setError(null);
      if (next === "formula" && runtime.formula.state === "idle") {
        void api.warmFormula();
      }
    },
    [runtime.formula.state],
  );

  const copyText = useCallback(async (text: string, subtitle?: string) => {
    try {
      await api.copyText(text, subtitle);
    } catch (error) {
      setError(message(error));
    }
  }, []);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      const target = event.target as HTMLElement | null;
      const editing =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.isContentEditable === true;
      if (event.key === "Escape" && settingsOpen) {
        setSettingsOpen(false);
        return;
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "enter") {
        event.preventDefault();
        void recognize();
      } else if ((event.ctrlKey || event.metaKey) && event.key === ",") {
        event.preventDefault();
        setSettingsOpen(true);
      } else if ((event.ctrlKey || event.metaKey) && !event.shiftKey && ["1", "2", "3"].includes(event.key)) {
        event.preventDefault();
        switchMode(event.key === "1" ? "text" : event.key === "2" ? "formula" : "table");
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "o") {
        event.preventDefault();
        void pickImage();
      } else if (!editing && pdfDoc && event.key === "PageDown") {
        event.preventDefault();
        void changePdfPage(pdfDoc.pageIndex + 1);
      } else if (!editing && pdfDoc && event.key === "PageUp") {
        event.preventDefault();
        void changePdfPage(pdfDoc.pageIndex - 1);
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "v" && !editing) {
        event.preventDefault();
        void pasteImage();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [recognize, pickImage, pasteImage, settingsOpen, switchMode, pdfDoc, changePdfPage]);

  async function exportFile(kind: "txt" | "xlsx") {
    if (!rows.length) return;
    try {
      const path =
        kind === "txt"
          ? await api.saveTableTxt(rows, settings?.tableDelimiter ?? "|")
          : await api.saveTableXlsx(rows);
      await api.notify(kind === "txt" ? "已导出 TXT" : "已导出 Excel", path, "success");
    } catch (error) {
      const text = message(error);
      if (!text.includes("取消")) setError(text);
    }
  }

  return (
    <div className="app">
      <TitleBar runtime={runtime} onOpenSettings={() => setSettingsOpen(true)} />
      <div className="app-body">
        <ModeRail mode={mode} onMode={switchMode} onOpenSettings={() => setSettingsOpen(true)} />
        <main
          id="workspace-panel"
          className={"workspace" + (mode === "table" ? " table-mode" : "")}
          role="tabpanel"
          aria-label={mode === "text" ? "文本识别" : mode === "formula" ? "公式识别" : "表格识别"}
        >
          <SourceCard
            image={image}
            pdf={pdfDoc}
            dragOver={dragOver}
            busy={!!busy || pageLoading}
            pageLoading={pageLoading}
            onPdfPage={(index) => void changePdfPage(index)}
            onPaste={() => void pasteImage()}
            onPick={() => void pickImage()}
            onClear={() => {
              if (busy) return;
              setImage(null);
              setPdfDoc(null);
              setTextResult(null);
              setFormulaResult(null);
              setTableResult(null);
              setRows([]);
              setError(null);
            }}
          />
          <ResultPane
            mode={mode}
            hasImage={!!image}
            busy={busy === mode || pageLoading}
            error={error}
            warning={null}
            textResult={textResult}
            formulaResult={formulaResult}
            tableResult={tableResult}
            rows={rows}
            delimiter={settings?.tableDelimiter ?? "|"}
            engine={settings?.textEngine ?? "native"}
            formulaLoading={runtime.formula.state === "loading"}
            onRecognize={() => void recognize()}
            onCopy={copyText}
            onRowsChange={setRows}
            onDelimiterChange={(value) => void patchSettings({ tableDelimiter: value })}
            onExportTxt={() => void exportFile("txt")}
            onExportXlsx={() => void exportFile("xlsx")}
            onRetry={() => void recognize()}
          />
        </main>
      </div>
      <SettingsDrawer
        open={settingsOpen}
        settings={settings}
        runtime={runtime}
        onClose={() => setSettingsOpen(false)}
        onPatch={(patch) => void patchSettings(patch)}
        onRestart={() => {
          void api.restartWorkers();
          window.setTimeout(() => void refreshRuntime(), 400);
        }}
      />
    </div>
  );
}
