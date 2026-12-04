import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const ROOT = path.resolve(import.meta.dirname, "..");
const EXE = path.join(ROOT, "src-tauri/target/debug/scanscan.exe");
const SHOTS = path.join(ROOT, "screenshots");
const SAMPLES = path.join(ROOT, "assets/samples");
fs.mkdirSync(SHOTS, { recursive: true });

function setClipboardImage(file) {
  execFileSync(
    "powershell.exe",
    ["-STA", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(ROOT, "scripts/set_clipboard_image.ps1"), "-Path", file],
    { windowsHide: true, stdio: "ignore" },
  );
}

try { execFileSync("taskkill", ["/IM", "scanscan.exe", "/T", "/F"], { stdio: "ignore" }); } catch {}
await sleep(1800);

const child = spawn(EXE, [], { stdio: "ignore", windowsHide: false });
let targets = [];
for (let i = 0; i < 80; i += 1) {
  try {
    const res = await fetch("http://127.0.0.1:9222/json/list");
    targets = await res.json();
    if (targets.some((t) => t.type === "page" && !String(t.url).includes("toast"))) break;
  } catch {}
  await sleep(300);
}
const mainTarget = targets.find((t) => t.type === "page" && !String(t.url).includes("toast") && !String(t.url).includes("about:blank"));
if (!mainTarget) throw new Error("main target not found: " + JSON.stringify(targets));

function connect(url) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    const pending = new Map();
    let id = 0;
    ws.onopen = () => resolve({
      send(method, params = {}) {
        const requestId = ++id;
        ws.send(JSON.stringify({ id: requestId, method, params }));
        return new Promise((res, rej) => pending.set(requestId, { res, rej }));
      },
      close() { try { ws.close(); } catch {} },
    });
    ws.onmessage = (event) => {
      const msg = JSON.parse(event.data);
      if (msg.id && pending.has(msg.id)) {
        const p = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) p.rej(new Error(JSON.stringify(msg.error)));
        else p.res(msg.result);
      }
    };
    ws.onerror = (event) => reject(new Error("ws error " + String(event)));
  });
}

const page = await connect(mainTarget.webSocketDebuggerUrl);
await page.send("Page.enable");
await page.send("Runtime.enable");

async function evaluate(expression, awaitPromise = true) {
  const result = await page.send("Runtime.evaluate", { expression, awaitPromise, returnByValue: true });
  if (result.exceptionDetails) {
    throw new Error("eval failed: " + (result.exceptionDetails.exception?.description ?? result.exceptionDetails.text));
  }
  return result.result?.value;
}

async function waitFor(expression, timeoutMs = 90000, label = expression) {
  const end = Date.now() + timeoutMs;
  while (Date.now() < end) {
    const value = await evaluate(expression);
    if (value) return value;
    await sleep(250);
  }
  throw new Error("timeout waiting for " + label);
}

async function screenshot(name) {
  const result = await page.send("Page.captureScreenshot", { format: "png", fromSurface: true });
  fs.writeFileSync(path.join(SHOTS, name), Buffer.from(result.data, "base64"));
  console.log("saved " + name);
}

async function click(selector) {
  const selectorJson = JSON.stringify(selector);
  const ok = await evaluate("(() => { const el = document.querySelector(" + selectorJson + "); if (!el) return false; el.click(); return true; })()");
  if (!ok) throw new Error("selector not found: " + selector);
}

async function switchMode(index) {
  await click(".rail-modes .rail-item:nth-child(" + index + ")");
  await sleep(500);
}

async function pasteAndRecognize(sample) {
  setClipboardImage(path.join(SAMPLES, sample));
  await click(".source-pane .pane-header-actions .btn");
  await waitFor("!!document.querySelector('.image-field img')", 20000, "image preview");
  await sleep(300);
  await click(".result-pane .btn-primary");
}

await waitFor("!!document.querySelector('.rail')", 20000, "app shell");
await sleep(2500);

await pasteAndRecognize("text_zh.png");
const text = await waitFor("document.querySelector('.result-textarea')?.value || ''", 90000, "text result");
if (!text.includes("星野") || !text.includes("采购")) throw new Error("unexpected OCR text: " + text.slice(0, 200));
await sleep(500);
await screenshot("ui-text-result.png");

await switchMode(2);
await pasteAndRecognize("formula.png");
await waitFor("!!document.querySelector('.latex-source')", 120000, "formula result");
await sleep(700);
await screenshot("ui-formula-result.png");

await switchMode(3);
await pasteAndRecognize("table_zh.png");
await waitFor("!!document.querySelector('.table-wrap')", 90000, "table result");
const tableInfo = await evaluate("({ rows: document.querySelectorAll('.table-wrap tbody tr').length, cells: document.querySelectorAll('.table-wrap input').length })");
if (tableInfo.rows !== 5 || tableInfo.cells !== 20) throw new Error("unexpected table size: " + JSON.stringify(tableInfo));
await sleep(500);
await screenshot("ui-table-result.png");

await click(".rail > .rail-item:last-child");
await sleep(900);
await screenshot("ui-settings.png");
await click(".drawer .btn-icon");
await sleep(300);

await switchMode(1);
await pasteAndRecognize("text_zh.png");
await waitFor("!!document.querySelector('.result-textarea')", 90000, "text result for toast");
await sleep(400);
targets = await (await fetch("http://127.0.0.1:9222/json/list")).json();
const toastTarget = targets.find((t) => String(t.url).includes("toast"));
if (toastTarget) {
  const toastPage = await connect(toastTarget.webSocketDebuggerUrl);
  await toastPage.send("Page.enable");
  await sleep(300);
  const shot = await toastPage.send("Page.captureScreenshot", { format: "png", fromSurface: true });
  fs.writeFileSync(path.join(SHOTS, "ui-toast.png"), Buffer.from(shot.data, "base64"));
  console.log("saved ui-toast.png");
  toastPage.close();
} else {
  console.log("warning: toast target not found");
}

page.close();
child.kill();
await sleep(500);
console.log("CDP SCREENSHOTS DONE");
