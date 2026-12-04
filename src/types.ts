export type Mode = "text" | "formula" | "table";
export type Theme = "dark" | "light" | "system";
export type TextEngine = "native" | "rapid";

export interface Settings {
  autoCopy: boolean;
  textEngine: TextEngine;
  tableDelimiter: string;
  theme: Theme;
  formulaPython: string;
  formulaModelDir: string;
  ocrPython: string;
  preloadFormula: boolean;
}

export interface ImagePayload {
  id: string;
  width: number;
  height: number;
  dataUrl: string;
}

export interface PdfPayload {
  docId: string;
  pageCount: number;
  pageIndex: number;
  page: ImagePayload;
}

export interface PdfViewState {
  docId: string;
  pageCount: number;
  pageIndex: number;
}

export interface LoadedInput {
  kind: "image" | "pdf";
  image?: ImagePayload | null;
  pdf?: PdfPayload | null;
}

export interface TextResult {
  text: string;
  engine: string;
  ms: number;
  copied: boolean;
  warning?: string | null;
}

export interface FormulaResult {
  latex: string;
  ms: number;
  device: string;
}

export interface TableResult {
  rows: string[][];
  html: string;
  ms: number;
}

export interface WorkerStatus {
  state: "idle" | "loading" | "ready" | "error" | string;
  detail: string;
}

export interface RuntimeStatus {
  ocr: WorkerStatus;
  formula: WorkerStatus;
  nativeOcr: WorkerStatus;
  gpu: string;
  warnings: string[];
}

export interface ToastPayload {
  title: string;
  subtitle?: string | null;
  kind: "success" | "error" | "warning" | "info" | string;
  theme: Theme;
}

export const EMPTY_RUNTIME: RuntimeStatus = {
  ocr: { state: "idle", detail: "待启动" },
  formula: { state: "idle", detail: "待启动" },
  nativeOcr: { state: "checking", detail: "检测中" },
  gpu: "检测中",
  warnings: [],
};
