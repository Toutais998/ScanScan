import { useEffect, useMemo, useState } from "react";
import katex from "katex";
import {
  IconCheck,
  IconCopy,
  IconDownload,
  IconFormula,
  IconScan,
  IconTable,
  IconText,
  IconWarning,
} from "../icons";
import type { FormulaResult, Mode, TableResult, TextEngine, TextResult } from "../types";
import { Badge, Spinner } from "./Ui";

const IDLE_COPY: Record<Mode, string> = {
  text: "识别结果将显示在这里",
  formula: "公式 LaTeX 将显示在这里",
  table: "表格结构将显示在这里",
};

export function ResultPane({
  mode,
  hasImage,
  busy,
  error,
  warning,
  textResult,
  formulaResult,
  tableResult,
  rows,
  delimiter,
  engine,
  formulaLoading,
  onRecognize,
  primaryLabel,
  onPrimary,
  primaryDisabled = !hasImage,
  onCopy,
  onRowsChange,
  onDelimiterChange,
  onExportTxt,
  onExportXlsx,
  onRetry,
}: {
  mode: Mode;
  hasImage: boolean;
  busy: boolean;
  error: string | null;
  warning: string | null;
  textResult: TextResult | null;
  formulaResult: FormulaResult | null;
  tableResult: TableResult | null;
  rows: string[][];
  delimiter: string;
  engine: TextEngine;
  formulaLoading: boolean;
  onRecognize: () => void;
  primaryLabel?: string;
  onPrimary?: () => void;
  primaryDisabled?: boolean;
  onCopy: (text: string, subtitle?: string) => Promise<void>;
  onRowsChange: (rows: string[][]) => void;
  onDelimiterChange: (value: string) => void;
  onExportTxt: () => void;
  onExportXlsx: () => void;
  onRetry: () => void;
}) {
  const [textDraft, setTextDraft] = useState("");
  const [latexDraft, setLatexDraft] = useState("");
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (textResult) setTextDraft(textResult.text);
  }, [textResult]);
  useEffect(() => {
    if (formulaResult) setLatexDraft(formulaResult.latex);
  }, [formulaResult]);

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1500);
    return () => window.clearTimeout(timer);
  }, [copied]);

  const title = mode === "text" ? "识别结果" : mode === "formula" ? "LaTeX" : "表格";
  const hasResult =
    mode === "text" ? !!textResult : mode === "formula" ? !!formulaResult : !!tableResult;
  const resultWarning =
    mode === "text"
      ? textResult?.warning ?? null
      : mode === "table" && tableResult && rows.length === 0
        ? "未识别到表格内容，请尝试裁剪到仅包含表格区域"
        : null;
  const emptyText = mode === "text" && textResult && !textDraft.trim();

  const metaLeft = useMemo(() => {
    if (mode === "text" && textResult) {
      const chars = textDraft.replace(/\s/g, "").length;
      const lines = textDraft.split(/\r?\n/).filter((line, index, all) => line.length > 0 || all.length === 1).length;
      return chars + " 字 · " + lines + " 行";
    }
    if (mode === "formula" && formulaResult) {
      const device = formulaResult.device === "cuda" ? "GPU" : formulaResult.device === "mps" ? "MPS" : "CPU";
      return device + " · TexTeller";
    }
    if (mode === "table" && tableResult) {
      return rows.length + " 行 × " + (rows[0]?.length ?? 0) + " 列";
    }
    return "本地离线识别";
  }, [mode, textDraft, textResult, formulaResult, tableResult, rows]);

  const metaRight = useMemo(() => {
    if (mode === "text" && textResult) return textResult.ms + " ms";
    if (mode === "formula" && formulaResult) return formulaResult.ms + " ms";
    if (mode === "table" && tableResult) return tableResult.ms + " ms";
    return "Alt+Shift+O 全局识别";
  }, [mode, textResult, formulaResult, tableResult]);

  const badge = (() => {
    if (mode === "text" && textResult) {
      return (
        <Badge>{textResult.engine === "windows" ? "WINDOWS OCR" : "RAPIDOCR"}</Badge>
      );
    }
    if (mode === "formula" && formulaResult) {
      return (
        <Badge>{formulaResult.device === "cuda" ? "GPU · CUDA" : formulaResult.device === "mps" ? "MPS" : "CPU"}</Badge>
      );
    }
    return null;
  })();

  async function handleCopy() {
    if (mode === "text") {
      await onCopy(textDraft, textResult ? textDraft.replace(/\s/g, "").length + " 字 · " + textResult.ms + " ms" : undefined);
    } else if (mode === "formula") {
      await onCopy(latexDraft, formulaResult ? "LaTeX · " + formulaResult.ms + " ms" : undefined);
    }
    setCopied(true);
  }

  function isNumericCell(value: string) {
    return /^-?[\d,.]+%?$/.test(value.trim());
  }

  function updateCell(rowIndex: number, colIndex: number, value: string) {
    const next = rows.map((row) => row.slice());
    next[rowIndex][colIndex] = value;
    onRowsChange(next);
  }

  function cellKeyDown(
    event: React.KeyboardEvent<HTMLInputElement>,
    rowIndex: number,
    colIndex: number,
  ) {
    const move = (dr: number, dc: number) => {
      const targetRow = rowIndex + dr;
      const targetCol = colIndex + dc;
      const input = document.querySelector<HTMLInputElement>(
        'input[data-cell="' + targetRow + "-" + targetCol + '"]',
      );
      input?.focus();
      input?.select();
    };
    if (event.key === "ArrowDown" || event.key === "Enter") {
      event.preventDefault();
      move(1, 0);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      move(-1, 0);
    } else if (event.key === "Tab") {
      const atEnd = colIndex === (rows[0]?.length ?? 0) - 1;
      if (!event.shiftKey && atEnd) {
        event.preventDefault();
        move(1, -colIndex);
      } else if (event.shiftKey && colIndex === 0) {
        event.preventDefault();
        move(-1, (rows[0]?.length ?? 1) - 1);
      }
    }
  }

  return (
    <section className="pane result-pane" aria-label={title}>
      <div className="pane-header">
        <span className="pane-title">{title}</span>
        {mode === "text" && textResult?.copied && !busy ? (
          <Badge tone="success" dotState="ready">已自动复制</Badge>
        ) : null}
        {badge}
        <div className="pane-header-actions">
          {(mode === "text" || mode === "formula") && hasResult ? (
            <button type="button" className="btn btn-secondary" onClick={() => void handleCopy()}>
              {copied ? <IconCheck size={15} /> : <IconCopy size={15} />}
              {copied ? "已复制" : "复制"}
            </button>
          ) : null}
          <button
            type="button"
            className="btn btn-primary"
            disabled={primaryDisabled || busy}
            onClick={onPrimary ?? onRecognize}
          >
            {busy ? <Spinner size={14} /> : <IconScan size={15} />}
            {primaryLabel ?? (busy ? "识别中" : "识别")}
          </button>
        </div>
      </div>

      <div className="pane-body">
        {error ? (
          <div className="banner banner-error" role="alert">
            <IconWarning size={17} />
            <span>{error}</span>
            <button type="button" className="btn btn-ghost btn-compact" onClick={onRetry}>
              重试
            </button>
          </div>
        ) : null}
        {resultWarning ? (
          <div className="banner banner-warning" role="status">
            <IconWarning size={17} />
            <span>{resultWarning}</span>
          </div>
        ) : null}

        {busy ? (
          <div className="skeleton-wrap" aria-busy="true" aria-label="正在识别">
            {[100, 92, 96, 64, 80].map((width, index) => (
              <span key={index} className="skeleton-line" style={{ width: width + "%" }} />
            ))}
            <span className="visually-hidden">处理中</span>
          </div>
        ) : mode === "text" ? (
          textResult ? (
            emptyText ? (
              <div className="empty-result">
                <IconText size={30} />
                <p>未识别到文字</p>
                <span className="meta">试试裁剪更紧的区域，或在设置中切换 RapidOCR 引擎。</span>
              </div>
            ) : (
              <textarea
                className="result-textarea"
                value={textDraft}
                spellCheck={false}
                aria-label="文本识别结果"
                onChange={(event) => setTextDraft(event.target.value)}
              />
            )
          ) : (
            <IdleState mode={mode} />
          )
        ) : mode === "formula" ? (
          formulaResult ? (
            <div className="formula-body">
              <textarea
                className="latex-source"
                value={latexDraft}
                spellCheck={false}
                aria-label="LaTeX 源码"
                onChange={(event) => setLatexDraft(event.target.value)}
              />
              <div className="formula-preview-caption">预览</div>
              <div className="math-preview" aria-label="公式预览">
                <MathPreview latex={latexDraft} />
              </div>
            </div>
          ) : (
            <IdleState mode={mode} loading={formulaLoading} />
          )
        ) : tableResult ? (
          rows.length === 0 ? (
            <div className="empty-result">
              <IconTable size={30} />
              <p>未识别到表格</p>
              <span className="meta">请将图片裁剪到仅包含表格，再试一次。</span>
            </div>
          ) : (
            <div className="table-body">
              <div className="table-wrap" role="grid" aria-label="表格识别结果">
                <table>
                  <tbody>
                    {rows.map((row, rowIndex) => (
                      <tr key={rowIndex} className={rowIndex === 0 ? "header-row" : ""}>
                        <th className="row-index" scope="row">{rowIndex + 1}</th>
                        {row.map((cell, colIndex) => (
                          <td key={colIndex}>
                            <input
                              data-cell={rowIndex + "-" + colIndex}
                              aria-label={"第 " + (rowIndex + 1) + " 行 第 " + (colIndex + 1) + " 列"}
                              value={cell}
                              className={isNumericCell(cell) ? "num" : undefined}
                              onChange={(event) => updateCell(rowIndex, colIndex, event.target.value)}
                              onKeyDown={(event) => cellKeyDown(event, rowIndex, colIndex)}
                            />
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <div className="delimiter-row">
                <label className="field-inline">
                  <span>分隔符</span>
                  <input
                    className="delimiter-input"
                    value={delimiter}
                    maxLength={8}
                    aria-label="TXT 分隔符"
                    onChange={(event) => onDelimiterChange(event.target.value)}
                  />
                </label>
                <span className="meta">TXT 预览</span>
                <div className="footer-actions">
                  <button type="button" className="btn btn-secondary btn-compact" onClick={onExportTxt}>
                    <IconDownload size={15} /> 导出 TXT
                  </button>
                  <button type="button" className="btn btn-secondary btn-compact" onClick={onExportXlsx}>
                    <IconDownload size={15} /> 导出 XLSX
                  </button>
                </div>
              </div>
              <pre className="table-preview" aria-label="TXT 预览">
                {rows.map((row) => row.join(delimiter)).join("\n")}
              </pre>
            </div>
          )
        ) : (
          <IdleState mode={mode} />
        )}
      </div>

      <footer className="pane-footer">
        <span className="meta">{metaLeft}</span>
        <span className="meta tabular">{metaRight}</span>
      </footer>
    </section>
  );
}

function IdleState({ mode, loading }: { mode: Mode; loading?: boolean }) {
  const Icon = mode === "text" ? IconText : mode === "formula" ? IconFormula : IconTable;
  return (
    <div className="idle-state">
      <span className="idle-icon"><Icon size={30} /></span>
      <p>{IDLE_COPY[mode]}</p>
      <span className="meta">
        {loading
          ? "正在加载 TexTeller 模型，首次使用约需数秒…"
          : mode === "text"
            ? "粘贴图片后点击「识别」，结果会自动复制到剪贴板。"
            : mode === "table"
              ? "推荐使用只包含表格区域的清晰截图。"
              : "支持手写与印刷公式，识别结果为 LaTeX。"}
      </span>
    </div>
  );
}

function MathPreview({ latex }: { latex: string }) {
  const rendered = useMemo(() => {
    if (!latex.trim()) return { html: "", error: "" };
    try {
      return {
        html: katex.renderToString(latex, {
          displayMode: true,
          throwOnError: true,
          strict: "ignore",
        }),
        error: "",
      };
    } catch (error) {
      return { html: "", error: error instanceof Error ? error.message : String(error) };
    }
  }, [latex]);

  if (rendered.error) {
    return (
      <span className="render-error">
        <IconWarning size={16} /> 无法渲染预览，仍可复制 LaTeX 源码
      </span>
    );
  }
  return <div className="katex-host" dangerouslySetInnerHTML={{ __html: rendered.html }} />;
}
