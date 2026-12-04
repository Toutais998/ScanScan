import { IconFile, IconImage, IconPaste, IconTrash } from "../icons";
import type { ImagePayload } from "../types";
import { Kbd } from "./Ui";

export function SourceCard({
  image,
  dragOver,
  busy,
  onPaste,
  onPick,
  onClear,
}: {
  image: ImagePayload | null;
  dragOver: boolean;
  busy: boolean;
  onPaste: () => void;
  onPick: () => void;
  onClear: () => void;
}) {
  return (
    <section className="pane source-pane" aria-label="原图">
      <div className="pane-header">
        <span className="pane-title">原图</span>
        <div className="pane-header-actions">
          {image ? (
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
            <img src={image.dataUrl} alt="待识别的原图" draggable={false} />
            <button type="button" className="image-clear" aria-label="清除图片" onClick={onClear} disabled={busy}>
              <IconTrash size={15} />
            </button>
            {dragOver ? <div className="drop-overlay">松开以替换图片</div> : null}
          </div>
        ) : (
          <div
            className={"dropzone" + (dragOver ? " drag-over" : "")}
            role="button"
            tabIndex={0}
            aria-label="选择图片文件，也可以粘贴或拖放图片"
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
            <h2 className="dropzone-title">{dragOver ? "松开以载入图片" : "放入一张图片"}</h2>
            <p className="dropzone-sub">粘贴、拖放或选择文件；全部识别在本地完成。</p>
            <div className="dropzone-hints">
              <div className="hint-row">
                <IconPaste size={16} />
                <span>粘贴剪贴板图片</span>
                <Kbd>Ctrl</Kbd><Kbd>V</Kbd>
              </div>
              <div className="hint-row">
                <IconImage size={16} />
                <span>拖放图片到此处</span>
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
