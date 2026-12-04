import * as pdfjs from 'pdfjs-dist';
import workerUrl from 'pdfjs-dist/build/pdf.worker.mjs?url';

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

export type PdfPage = {
  id: string;
  sourceIndex: number;
  rotation: 0 | 90 | 180 | 270;
  thumb: string;
  status: 'idle' | 'running' | 'done' | 'error';
  text?: string;
  ms?: number;
  error?: string;
};

export type PdfDocumentProxy = pdfjs.PDFDocumentProxy;
export const THUMB_SCALE = 0.35;
export const OCR_SCALE = 2;

export async function loadPdfFromBase64(b64: string): Promise<PdfDocumentProxy> {
  const data = Uint8Array.from(atob(stripDataUrlPrefix(b64)), (char) => char.charCodeAt(0));
  const task = pdfjs.getDocument({ data });
  try {
    return await task.promise;
  } catch (error) {
    await task.destroy();
    throw error;
  }
}

export async function renderPageDataUrl(
  doc: PdfDocumentProxy,
  pageNumber: number,
  rotation: number,
  scale: number,
): Promise<string> {
  const page = await doc.getPage(pageNumber);
  try {
    const viewport = page.getViewport({ scale, rotation });
    const canvas = document.createElement('canvas');
    canvas.width = Math.ceil(viewport.width);
    canvas.height = Math.ceil(viewport.height);
    const canvasContext = canvas.getContext('2d');
    if (!canvasContext) throw new Error('无法创建 PDF 渲染画布');

    await page.render({ canvas, canvasContext, viewport }).promise;
    return canvas.toDataURL('image/png');
  } finally {
    page.cleanup();
  }
}

export async function renderPagePngBase64(
  doc: PdfDocumentProxy,
  pageNumber: number,
  rotation: number,
  scale = OCR_SCALE,
): Promise<string> {
  return stripDataUrlPrefix(await renderPageDataUrl(doc, pageNumber, rotation, scale));
}

export function stripDataUrlPrefix(dataUrl: string): string {
  return dataUrl.replace(/^data:[^,]*,/, '');
}

export function mergePageText(pages: PdfPage[], label: (index0: number) => string): string {
  return pages
    .flatMap((page, index) => page.text ? [`--- 第 ${label(index)} 页 ---\n${page.text}`] : [])
    .join('\n\n');
}
