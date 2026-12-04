import { IconChevron, IconFile, IconImage, IconPaste, IconTrash } from "../icons";
import type { ImagePayload, PdfViewState } from "../types";
import { Kbd, Spinner } from "./Ui";

export function SourceCard({
  image,
  pdf,
  dragOver,
  busy,
  pageLoading,
  onPdfPage,
  onPaste,
  onPick,
  onClear,
}: {
  image: ImagePayload | null;
  pdf: PdfViewState | null;
  dragOver: boolean;
  busy: boolean;
  pageLoading: boolean;
  onPdfPage: (index: number) => void;
  onPaste: () => void;
  onPick: () => void;
  onClear: () => void;
}) {
  return (
    <section className="pane source-pane" aria-label="原图">
      <div className="pane-header">
        <span className="pane-title">原图</span>
        <div className="pane-header-actions">
          {pdf ? (
            <div className="pdf-pager" aria-label="PDF 页码">
              <span className="badge">PDF</span>
              <button
                type="button"
                className="btn btn-ghost btn-icon"
                aria-label="上一页"
                disabled={busy || pageLoading || pdf.pageIndex <= 0}
                onClick={() => onPdfPage(pdf.pageIndex - 1)}
              >
                <IconChevron size={14} style={{ transform: "rotate(180deg)" }} />
              </button>
              <span className="meta tabular pdf-page-label">
                {pdf.pageIndex + 1} / {pdf.pageCount}
              </span>
              <button
                type="button"
                className="btn btn-ghost btn-icon"
                aria-label="下一页"
                disabled={busy || pageLoading || pdf.pageIndex >= pdf.pageCount - 1}
                onClick={() => onPdfPage(pdf.pageIndex + 1)}
              >
                <IconChevron size={14} />
              </button>
            </div>
          ) : image ? (
            <span className="meta dims">
              {image.width} × {image.height}
            </span>
          ) : null}
          <button type="button" className="btn btn-ghost btn-compact" onClick={onPaste} disabled={busy}>
            <IconPaste size={15} /> 粘贴
          </button>
          <button type="button" className="btn btn-ghost btn-compact" onClick={onPick} disabled={busy}>
            <IconFile size={15} /> 打开文件
          </button>
        </div>
      </div>
      <div className="pane-body">
        {image ? (
          <div className={"image-field" + (dragOver ? " drag-over" : "")}>
            <img
              src={image.dataUrl}
              alt={pdf ? "待识别的 PDF 当前页" : "待识别的原图"}
              draggable={false}
            />
            {pageLoading ? (
              <div className="page-loading" aria-live="polite">
                <Spinner size={18} />
                <span>加载页面…</span>
              </div>
            ) : null}
            <button type="button" className="image-clear" aria-label="清除文件" onClick={onClear} disabled={busy}>
              <IconTrash size={15} />
            </button>
            {dragOver ? <div className="drop-overlay">松开以替换文件</div> : null}
          </div>
        ) : (
          <div
            className={"dropzone" + (dragOver ? " drag-over" : "")}
            role="button"
            tabIndex={0}
            aria-label="选择图片或 PDF 文件，也可以粘贴或拖放文件"
            aria-disabled={busy}
            onClick={() => { if (!busy) onPick(); }}
            onKeyDown={(event) => {
              if ((event.key === "Enter" || event.key === " ") && !busy) {
                event.preventDefault();
                onPick();
              }
            }}
          >
            <span className="dropzone-icon">
              <IconImage size={40} />
            </span>
            <h2 className="dropzone-title">{dragOver ? "松开以载入图片或 PDF" : "放入一张图片或 PDF"}</h2>
            <p className="dropzone-sub">粘贴图片、拖放图片/PDF，或选择文件；全部识别在本地完成。</p>
            <div className="dropzone-hints">
              <div className="hint-row">
                <IconPaste size={16} />
                <span>粘贴剪贴板图片</span>
                <Kbd>Ctrl</Kbd><Kbd>V</Kbd>
              </div>
              <div className="hint-row">
                <IconImage size={16} />
                <span>拖放图片或 PDF 到此处</span>
              </div>
              <div className="hint-row">
                <IconFile size={16} />
                <span>点击选择文件</span>
                <Kbd>Ctrl</Kbd><Kbd>O</Kbd>
              </div>
            </div>
            <div className="dropzone-hotkey">
              <span>随时识别剪贴板</span>
              <Kbd>Alt</Kbd><Kbd>Shift</Kbd><Kbd>O</Kbd>
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
