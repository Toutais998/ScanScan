import type { Theme } from "./types";

export function resolveTheme(theme: Theme): "dark" | "light" {
  if (theme === "system") {
    return window.matchMedia?.("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  return theme;
}

export function applyTheme(theme: Theme) {
  const resolved = resolveTheme(theme);
  document.documentElement.dataset.theme = resolved;
  document.documentElement.style.colorScheme = resolved;
}

export function watchSystemTheme(theme: Theme, onChange: () => void): () => void {
  if (theme !== "system" || !window.matchMedia) return () => {};
  const query = window.matchMedia("(prefers-color-scheme: dark)");
  const handler = () => {
    onChange();
    applyTheme("system");
  };
  query.addEventListener("change", handler);
  return () => query.removeEventListener("change", handler);
}
