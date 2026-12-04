import { useRef, useState } from 'react';
import type { JSX } from 'react';
import type { PdfPage } from '../lib/pdf';
import '../styles/pdf.css';

const statusLabels: Record<PdfPage['status'], string> = {
  idle: '待识别',
  running: '识别中',
  done: '已完成',
  error: '失败',
};

export function PdfWorkspace({ pages, batchStart, batchEnd, busy, onReorder, onRotate, onReset }: {
  pages: PdfPage[];
  batchStart: number;
  batchEnd: number;
  busy: boolean;
  onReorder: (from: number, to: number) => void;
  onRotate: (pageId: string, delta: 90 | -90) => void;
  onReset: () => void;
}): JSX.Element {
  const dragSource = useRef<number | null>(null);
  const [dragging, setDragging] = useState<number | null>(null);

  function endDrag() {
    dragSource.current = null;
    setDragging(null);
  }

  return (
    <section className="pdf-workspace" aria-label="PDF 页面">
      <div className="pdf-head">
        <h2>PDF · {pages.length} 页</h2>
        <span className="meta tabular">当前批次 第 {batchStart + 1}–{Math.min(batchEnd, pages.length)} 页</span>
        <button type="button" className="btn btn-ghost" disabled={busy} onClick={onReset}>移除 PDF</button>
      </div>
      <div className="pdf-grid" role="list">
        {pages.map((page, index) => {
          const inBatch = index >= batchStart && index < batchEnd;
          const batchClass = inBatch ? 'pdf-card--active' : 'pdf-card--muted';
          const dragClass = !busy && dragging === index ? ' pdf-card--dragging' : '';

          return (
            <div
              key={page.id}
              className={`pdf-card ${batchClass}${dragClass}`}
              role="listitem"
              draggable={!busy}
              onDragStart={(event) => {
                if (busy) {
                  event.preventDefault();
                  return;
                }
                event.dataTransfer.effectAllowed = 'move';
                event.dataTransfer.setData('text/plain', String(index));
                dragSource.current = index;
                setDragging(index);
              }}
              onDragOver={(event) => {
                if (busy || dragSource.current === null) return;
                event.preventDefault();
                event.dataTransfer.dropEffect = 'move';
              }}
              onDrop={(event) => {
                const from = dragSource.current;
                if (busy || from === null) return;
                event.preventDefault();
                endDrag();
                if (from !== index) onReorder(from, index);
              }}
              onDragEnd={endDrag}
            >
              <div className="pdf-thumb">
                <img
                  src={page.thumb}
                  alt=""
                  draggable={false}
                  style={{ transform: `rotate(${page.rotation}deg)` }}
                />
                <span className="pdf-page-badge" aria-label={`第 ${index + 1} 页`}>{index + 1}</span>
                <div className="pdf-card-tools">
                  <button type="button" aria-label="向左旋转" title="向左旋转" disabled={busy} onClick={() => onRotate(page.id, -90)}>↺</button>
                  <button type="button" aria-label="向右旋转" title="向右旋转" disabled={busy} onClick={() => onRotate(page.id, 90)}>↻</button>
                </div>
              </div>
              <span className={`pdf-status pdf-status--${page.status}`}>
                {statusLabels[page.status]}
                {page.status === 'done' && page.ms !== undefined && ` ${page.ms} ms`}
              </span>
            </div>
          );
        })}
      </div>
    </section>
  );
}
