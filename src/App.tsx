import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { api } from "./api";
import { ModeRail } from "./components/ModeRail";
import { PdfWorkspace } from "./components/PdfWorkspace";
import { ResultPane } from "./components/ResultPane";
import { SettingsDrawer } from "./components/SettingsDrawer";
import { SourceCard } from "./components/SourceCard";
import { TitleBar } from "./components/TitleBar";
import {
  loadPdfFromBase64,
  mergePageText,
  OCR_SCALE,
  renderPageDataUrl,
  renderPagePngBase64,
  THUMB_SCALE,
} from "./lib/pdf";
import type { PdfDocumentProxy, PdfPage } from "./lib/pdf";
import type {
  FormulaResult,
  ImagePayload,
  Mode,
  PdfBatchPhase,
  RuntimeStatus,
  Settings,
  TableResult,
  TextResult,
} from "./types";
import { EMPTY_RUNTIME } from "./types";
import { applyTheme, watchSystemTheme } from "./theme";

const IS_MAC = /Mac/i.test(navigator.userAgent);
const BATCH_SIZE = 10;
type PdfResultPage = PdfPage & { rows?: string[][] };

function resetPdfPage(page: PdfResultPage): PdfResultPage {
  return { ...page, status: "idle", text: undefined, rows: undefined, ms: undefined, error: undefined };
}

function destroyPdf(doc: PdfDocumentProxy | null) {
  if (doc) void doc.loadingTask.destroy().catch(() => {});
}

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

  const pdfDoc = useRef<PdfDocumentProxy | null>(null);
  const runToken = useRef(0);
  const thumbnailRequests = useRef(new Map<string, symbol>());
  const [pdfPages, setPdfPages] = useState<PdfResultPage[]>([]);
  const [batchStart, setBatchStart] = useState(0);
  const [batchDirty, setBatchDirty] = useState(false);
  const [pendingMode, setPendingMode] = useState<Mode | null>(null);
  const [capture, setCapture] = useState<ImagePayload | null>(null);
  const hasPdf = pdfPages.length > 0;
  const pdfBusy = hasPdf && !!busy;
  const batchEnd = Math.min(batchStart + BATCH_SIZE, pdfPages.length);
  const batchPages = pdfPages.slice(batchStart, batchEnd);
  const batchDone = batchPages.length > 0 && batchPages.every((page) => page.status === "done");
  const phase: PdfBatchPhase = batchDone
    ? (batchEnd >= pdfPages.length ? "all-done" : "batch-done")
    : (batchDirty ? "dirty" : "initial");

  const setOperation = useCallback((operation: Mode | null) => {
    busyRef.current = operation;
    setBusy(operation);
  }, []);

  const replacePdf = useCallback((doc: PdfDocumentProxy | null) => {
    destroyPdf(pdfDoc.current);
    pdfDoc.current = doc;
    thumbnailRequests.current.clear();
  }, []);

  useEffect(() => () => {
    runToken.current += 1;
    replacePdf(null);
  }, [replacePdf]);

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

  const clearResults = useCallback(() => {
    setTextResult(null);
    setFormulaResult(null);
    setTableResult(null);
    setRows([]);
    setError(null);
  }, []);

  const clearSource = useCallback(() => {
    if (busyRef.current) return;
    replacePdf(null);
    setPdfPages([]);
    setBatchStart(0);
    setBatchDirty(false);
    imageRef.current = null;
    setImage(null);
    clearResults();
  }, [clearResults, replacePdf]);

  const applyImage = useCallback((payload: ImagePayload) => {
    if (busyRef.current) return;
    clearSource();
    imageRef.current = payload;
    setImage(payload);
  }, [clearSource]);

  const openPath = useCallback(async (path: string) => {
    if (busyRef.current) return;
    if (!path.toLowerCase().endsWith(".pdf")) {
      try {
        applyImage(await api.loadImagePath(path));
      } catch (error) {
        setError(message(error));
      }
      return;
    }

    const token = ++runToken.current;
    setOperation(modeRef.current);
    setError(null);
    let doc: PdfDocumentProxy | null = null;
    try {
      doc = await loadPdfFromBase64(await api.readFileBase64(path));
      const pages: PdfResultPage[] = [];
      for (let index = 0; index < doc.numPages && runToken.current === token; index += 1) {
        const thumb = await renderPageDataUrl(doc, index + 1, 0, THUMB_SCALE);
        pages.push({ id: String(index), sourceIndex: index, rotation: 0, thumb, status: "idle" });
      }
      if (runToken.current !== token) return;
      replacePdf(doc);
      doc = null;
      setPdfPages(pages);
      setBatchStart(0);
      setBatchDirty(false);
      imageRef.current = null;
      setImage(null);
      clearResults();
    } catch (error) {
      if (runToken.current === token) setError(message(error));
    } finally {
      destroyPdf(doc);
      if (runToken.current === token) setOperation(null);
    }
  }, [applyImage, clearResults, replacePdf, setOperation]);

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
          if (path) void openPath(path);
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
  }, [openPath]);

  const pasteImage = useCallback(async () => {
    try {
      applyImage(await api.loadClipboardImage());
    } catch (error) {
      setError(message(error));
    }
  }, [applyImage]);

  const pickImage = useCallback(async () => {
    try {
      const path = await api.pickFile();
      if (path) await openPath(path);
    } catch (error) {
      setError(message(error));
    }
  }, [openPath]);

  const recognize = useCallback(async (payload?: ImagePayload, requestMode = modeRef.current) => {
    const currentImage = payload ?? imageRef.current;
    if (!currentImage || busyRef.current) return;
    const requestImageId = currentImage.id;
    const token = ++runToken.current;
    const isCurrent = () => runToken.current === token &&
      imageRef.current?.id === requestImageId && modeRef.current === requestMode;
    setOperation(requestMode);
    setError(null);
    try {
      if (requestMode === "text") {
        const result = await api.recognizeText(requestImageId, settings?.textEngine);
        if (isCurrent()) setTextResult(result);
      } else if (requestMode === "formula") {
        const result = await api.recognizeFormula(requestImageId);
        if (isCurrent()) setFormulaResult(result);
      } else {
        const result = await api.recognizeTable(requestImageId);
        if (isCurrent()) {
          setTableResult(result);
          setRows(normalizeRows(result.rows));
        }
      }
    } catch (error) {
      if (isCurrent()) setError(message(error));
    } finally {
      if (runToken.current === token) {
        setOperation(null);
        void refreshRuntime();
      }
    }
  }, [settings?.textEngine, refreshRuntime, setOperation]);

  useEffect(() => {
    let disposed = false;
    const listeners = [
      listen<ImagePayload>("capture:ready", ({ payload }) => {
        if (!disposed) setCapture(payload);
      }),
      listen("capture:cancelled", () => {
        if (!disposed) void api.notify("截图已取消", undefined, "info").catch(() => {});
      }),
      listen<string>("capture:failed", ({ payload }) => {
        if (!disposed) setError(payload);
      }),
    ];
    for (const listener of listeners) void listener.catch(() => {});
    return () => {
      disposed = true;
      for (const listener of listeners) void listener.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  useEffect(() => {
    if (!capture || busy || busyRef.current) return;
    setCapture(null);
    applyImage(capture);
    void recognize(undefined, modeRef.current);
  }, [capture, busy, applyImage, recognize]);

  const mergeAndCopy = useCallback(async (pages: PdfResultPage[], requestMode: Mode, token: number) => {
    const done = pages.filter((page) => page.status === "done");
    const totalMs = done.reduce((total, page) => total + (page.ms ?? 0), 0);
    if (requestMode === "table") {
      const mergedRows = done.flatMap((page) => page.rows ?? []);
      setRows(normalizeRows(mergedRows));
      setTableResult({ rows: mergedRows, html: "", ms: totalMs });
      return;
    }

    if (done.length === 0) return;
    const merged = mergePageText(pages, (index) => String(index + 1));
    let copied = false;
    try {
      await api.copyText(merged);
      copied = true;
    } finally {
      if (runToken.current === token) {
        if (requestMode === "text") {
          setTextResult({ text: merged, engine: "pdf", ms: totalMs, copied, warning: null });
        } else {
          setFormulaResult({ latex: merged, ms: totalMs, device: "pdf" });
        }
      }
    }
  }, []);

  const runBatch = useCallback(async (requestMode = modeRef.current, pages = pdfPages, start = batchStart) => {
    const doc = pdfDoc.current;
    const end = Math.min(start + BATCH_SIZE, pages.length);
    if (!doc || busyRef.current || start >= end) return;
    const token = ++runToken.current;
    const updated = [...pages];
    const isCurrent = () => runToken.current === token;
    const updatePage = (index: number, page: PdfResultPage) => {
      updated[index] = page;
      // A pending thumbnail can finish while recognition is running.
      setPdfPages((current) => current.map((existing, position) =>
        position === index ? { ...page, thumb: existing.thumb } : existing
      ));
    };

    setOperation(requestMode);
    setError(null);
    try {
      for (let index = start; index < end; index += 1) {
        const page = resetPdfPage(updated[index]);
        updatePage(index, { ...page, status: "running" });
        try {
          const b64 = await renderPagePngBase64(doc, page.sourceIndex + 1, page.rotation, OCR_SCALE);
          if (!isCurrent()) return;
          const payload = await api.loadImageBase64(b64);
          if (!isCurrent()) return;
          let result: Pick<PdfResultPage, "text" | "rows" | "ms">;
          if (requestMode === "text") {
            const { text, ms } = await api.recognizeText(payload.id, settings?.textEngine);
            result = { text, ms };
          } else if (requestMode === "formula") {
            const { latex, ms } = await api.recognizeFormula(payload.id);
            result = { text: latex, ms };
          } else {
            const { rows, ms } = await api.recognizeTable(payload.id);
            result = { rows, ms };
          }
          if (!isCurrent()) return;
          updatePage(index, { ...page, ...result, status: "done" });
        } catch (error) {
          if (!isCurrent()) return;
          updatePage(index, { ...page, status: "error", error: message(error) });
        }
      }

      setBatchDirty(false);
      let copyError: string | null = null;
      try {
        await mergeAndCopy(updated, requestMode, token);
      } catch (error) {
        copyError = message(error);
      }
      if (!isCurrent()) return;
      const progress = `第 ${Math.min(start + 1, pages.length)}–${Math.min(end, pages.length)} 页，共 ${pages.length} 页`;
      const failed = updated.slice(start, end).some((page) => page.status === "error");
      if (copyError) setError(copyError);
      await api.notify(
        failed ? `部分页面识别失败（${progress}）` : `已识别${progress}`,
        undefined,
        failed ? "warning" : "success",
      );
    } catch (error) {
      if (isCurrent()) setError(message(error));
    } finally {
      if (isCurrent()) {
        setOperation(null);
        void refreshRuntime();
      }
    }
  }, [batchStart, pdfPages, settings?.textEngine, mergeAndCopy, refreshRuntime, setOperation]);

  const onReorder = (from: number, to: number) => {
    if (busyRef.current || from === to) return;
    const withinBatch = from >= batchStart && from < batchEnd && to >= batchStart && to < batchEnd;
    const reordered = [...pdfPages];
    const [page] = reordered.splice(from, 1);
    reordered.splice(to, 0, page);
    setPdfPages(withinBatch
      ? reordered.map((entry, index) => index >= batchStart && index < batchEnd ? resetPdfPage(entry) : entry)
      : reordered);
    if (withinBatch) setBatchDirty(true);
  };

  const onRotate = async (id: string, delta: number) => {
    const doc = pdfDoc.current;
    const index = pdfPages.findIndex((page) => page.id === id);
    if (!doc || index < 0 || busyRef.current) return;
    const page = pdfPages[index];
    const rotation = ((page.rotation + delta + 360) % 360) as PdfPage["rotation"];
    const request = Symbol();
    thumbnailRequests.current.set(id, request);
    setPdfPages((pages) => pages.map((entry) =>
      entry.id === id ? { ...resetPdfPage(entry), rotation } : entry
    ));
    if (index >= batchStart && index < batchEnd) setBatchDirty(true);

    try {
      const thumb = await renderPageDataUrl(doc, page.sourceIndex + 1, rotation, THUMB_SCALE);
      if (thumbnailRequests.current.get(id) !== request) return;
      setPdfPages((pages) => pages.map((entry) => entry.id === id ? { ...entry, thumb } : entry));
    } catch (error) {
      if (thumbnailRequests.current.get(id) === request) setError(message(error));
    } finally {
      if (thumbnailRequests.current.get(id) === request) thumbnailRequests.current.delete(id);
    }
  };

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

  const switchMode = useCallback((next: Mode) => {
    if (busyRef.current) {
      setPendingMode(next);
      return;
    }
    if (modeRef.current === next) return;
    modeRef.current = next;
    setMode(next);
    if (next === "text") setTextResult(null);
    else if (next === "formula") setFormulaResult(null);
    else {
      setTableResult(null);
      setRows([]);
    }
    setError(null);
    if (next === "formula" && runtime.formula.state === "idle") {
      void api.warmFormula();
    }

    if (hasPdf) {
      const attempted = batchPages.some((page) => page.status === "done" || page.status === "error");
      const resetPages = pdfPages.map(resetPdfPage);
      setPdfPages(resetPages);
      setBatchDirty(false);
      if (attempted) void runBatch(next, resetPages);
    } else if (imageRef.current) {
      void recognize(undefined, next);
    }
  }, [hasPdf, batchPages, pdfPages, recognize, runBatch, runtime.formula.state]);

  useEffect(() => {
    if (pendingMode === null || busy) return;
    setPendingMode(null);
    switchMode(pendingMode);
  }, [pendingMode, busy, switchMode]);

  const primaryLabel = {
    initial: `开始识别（第 ${batchStart + 1}–${batchEnd} 页）`,
    dirty: "重新识别当前 10 页",
    "batch-done": `继续识别（第 ${batchEnd + 1}–${Math.min(batchEnd + BATCH_SIZE, pdfPages.length)} 页）`,
    "all-done": "全部识别完成",
  }[phase];

  const onPrimary = useCallback(() => {
    if (busyRef.current) return;
    if (!hasPdf) void recognize();
    else if (phase === "batch-done") {
      const nextStart = batchStart + BATCH_SIZE;
      setBatchStart(nextStart);
      setBatchDirty(false);
      void runBatch(modeRef.current, pdfPages, nextStart);
    } else if (phase !== "all-done") {
      void runBatch();
    }
  }, [hasPdf, phase, batchStart, pdfPages, recognize, runBatch]);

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
      if (IS_MAC && event.metaKey && event.key.toLowerCase() === "w") {
        event.preventDefault();
        void api.windowClose();
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "enter") {
        event.preventDefault();
        onPrimary();
      } else if ((event.ctrlKey || event.metaKey) && event.key === ",") {
        event.preventDefault();
        setSettingsOpen(true);
      } else if ((event.ctrlKey || event.metaKey) && !event.shiftKey && ["1", "2", "3"].includes(event.key)) {
        event.preventDefault();
        switchMode(event.key === "1" ? "text" : event.key === "2" ? "formula" : "table");
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "o") {
        event.preventDefault();
        void pickImage();
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "v" && !editing) {
        event.preventDefault();
        void pasteImage();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onPrimary, pickImage, pasteImage, settingsOpen, switchMode]);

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
          {hasPdf ? (
            <PdfWorkspace
              // The PDF renderer already rotated each thumbnail.
              pages={pdfPages.map((page) => ({ ...page, rotation: 0 }))}
              batchStart={batchStart}
              batchEnd={batchEnd}
              busy={pdfBusy}
              onReorder={onReorder}
              onRotate={(id, delta) => void onRotate(id, delta)}
              onReset={clearSource}
            />
          ) : (
            <SourceCard
              image={image}
              dragOver={dragOver}
              busy={!!busy}
              onPaste={() => void pasteImage()}
              onPick={() => void pickImage()}
              onClear={clearSource}
            />
          )}
          <ResultPane
            mode={mode}
            hasImage={!!image || hasPdf}
            busy={pdfBusy || busy === mode}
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
            primaryLabel={hasPdf ? primaryLabel : undefined}
            onPrimary={hasPdf ? onPrimary : undefined}
            primaryDisabled={hasPdf ? phase === "all-done" : undefined}
            onCopy={copyText}
            onRowsChange={setRows}
            onDelimiterChange={(value) => void patchSettings({ tableDelimiter: value })}
            onExportTxt={() => void exportFile("txt")}
            onExportXlsx={() => void exportFile("xlsx")}
            onRetry={() => hasPdf ? void runBatch() : void recognize()}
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
