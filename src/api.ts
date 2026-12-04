import { invoke } from "@tauri-apps/api/core";
import type {
  FormulaResult,
  ImagePayload,
  LoadedInput,
  RuntimeStatus,
  Settings,
  TableResult,
  TextEngine,
  TextResult,
} from "./types";

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    if (typeof error === "string") throw new Error(error);
    if (error instanceof Error) throw error;
    throw new Error(JSON.stringify(error));
  }
}

export const api = {
  loadClipboardImage: () => call<ImagePayload>("load_clipboard_image"),
  pickInput: () => call<LoadedInput | null>("pick_input"),
  loadInputPath: (path: string) => call<LoadedInput>("load_input_path", { path }),
  loadPdfPage: (docId: string, pageIndex: number) =>
    call<ImagePayload>("load_pdf_page", { docId, pageIndex }),
  recognizeText: (imageId: string, engine?: TextEngine) =>
    call<TextResult>("recognize_text", { imageId, engine: engine ?? null }),
  recognizeFormula: (imageId: string) =>
    call<FormulaResult>("recognize_formula", { imageId }),
  recognizeTable: (imageId: string) =>
    call<TableResult>("recognize_table", { imageId }),
  copyText: (text: string, subtitle?: string) =>
    call<void>("copy_text", { text, subtitle: subtitle ?? null }),
  saveTableTxt: (rows: string[][], delimiter: string) =>
    call<string>("save_table_txt", { rows, delimiter }),
  saveTableXlsx: (rows: string[][]) => call<string>("save_table_xlsx", { rows }),
  getSettings: () => call<Settings>("get_settings"),
  updateSettings: (settings: Settings) =>
    call<Settings>("update_settings", { settings }),
  getRuntimeStatus: () => call<RuntimeStatus>("get_runtime_status"),
  warmWorkers: () => call<void>("warm_workers"),
  warmFormula: () => call<void>("warm_formula"),
  restartWorkers: () => call<void>("restart_workers"),
  pickPath: (kind: "file" | "folder") => call<string | null>("pick_path", { kind }),
  notify: (title: string, subtitle?: string, kind = "success") =>
    call<void>("notify", { title, subtitle: subtitle ?? null, kind }),
  windowMinimize: () => call<void>("window_minimize"),
  windowToggleMaximize: () => call<void>("window_toggle_maximize"),
  windowClose: () => call<void>("window_close"),
  toastHide: () => call<void>("toast_hide"),
};
