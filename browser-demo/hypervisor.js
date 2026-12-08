const navbarEl = document.getElementById("navbar");
const screenEl = document.getElementById("screen");
const devtoolsEl = document.getElementById("devtools");
const devtoolsTabsEl = document.getElementById("devtools-tabs");
const devtoolsBodyEl = document.getElementById("devtools-body");
const devtoolsCloseEl = document.getElementById("devtools-close");
const appShellEl = document.getElementById("app");
const splitterEl = document.getElementById("devtools-splitter");
const screenViewportEl = document.querySelector(".screen-viewport");
const cellMeasureEl = document.getElementById("cell-measure");

let wasmExports = null;
let manifest = null;
let activeDevtoolsPanel = "meta";
let devtoolsMode = "hidden";
let devtoolsButtonEl = null;
let scriptsSource = "1 + 2";
let scriptsOutput = "";
const DEVTOOLS_MODES = ["hidden", "right", "bottom"];
const ENGINE_EVENT = {
  compile: 0,
  run: 1,
  call: 2,
  enqueueTask: 3,
  drainMicrotasks: 4,
  optimize: 5,
  deopt: 6,
  requestGc: 7,
  exception: 8,
  complete: 9,
  terminate: 10,
};
const CONSOLE_LEVEL = {
  debug: 0,
  info: 1,
  log: 2,
  warn: 3,
  error: 4,
  assert: 5,
  uncaught: 6,
};
const keyMap = new Map();

function readString(ptr, len) {
  return new TextDecoder().decode(
    new Uint8Array(wasmExports.memory.buffer, Number(ptr), Number(len)),
  );
}

function parseManifest(text) {
  const parsed = {
    abi: 0,
    title: "LodaLiteWeb Browser",
    rates: [],
    nav: [],
    favorites: [],
    displayProfiles: [],
    displayAction: 0,
    devtoolsToggle: "",
    devtoolsPanels: [],
    openAction: 0,
    screenCols: 0,
    screenRows: 0,
    actions: [],
    rateAction: 0,
  };

  for (const line of text.split("\n")) {
    if (!line) continue;
    const fields = line.split("|");
    const kind = fields[0];
    const rest = fields.slice(1);
    if (kind === "abi") parsed.abi = Number(rest[0]);
    else if (kind === "title") parsed.title = rest.join("|");
    else if (kind === "rate_action") parsed.rateAction = Number(rest[0]);
    else if (kind === "rate") {
      parsed.rates.push({ hz: Number(rest[0]), label: rest[1], key: rest[2] });
    } else if (kind === "nav") {
      parsed.nav.push({
        label: rest[0],
        kind: rest[1] || "button",
        action: Number(rest[2] || 0),
        title: rest[3] || rest[0],
        menu: rest[4] || "",
      });
    } else if (kind === "favorite") {
      parsed.favorites.push({ label: rest[0], url: rest[1] });
    } else if (kind === "display_action") {
      parsed.displayAction = Number(rest[0]);
    } else if (kind === "open_action") {
      parsed.openAction = Number(rest[0]);
    } else if (kind === "devtools") {
      if (rest[0] === "toggle") parsed.devtoolsToggle = rest[1] || "";
      else if (rest[0] === "panel") {
        parsed.devtoolsPanels.push({ id: rest[1], label: rest[2] });
      }
    } else if (kind === "display") {
      parsed.displayProfiles.push({
        id: rest[0],
        label: rest[1],
        cols: Number(rest[2]),
        rows: Number(rest[3]),
        orientation: rest[4],
      });
    } else if (kind === "screen") {
      parsed.screenCols = Number(rest[0]);
      parsed.screenRows = Number(rest[1]);
    } else if (kind === "action") {
      parsed.actions.push({
        id: Number(rest[0]),
        label: rest[1],
        key: rest[2],
        control: rest[3],
      });
    }
  }
  return parsed;
}

function setScreenFromWasm(length) {
  screenEl.textContent = readString(wasmExports.lod_screen_ptr(), length);
}

function applyAction(action, arg = 0) {
  if (!wasmExports) return;
  try {
    const length = Number(wasmExports.lod_action(action, arg));
    setScreenFromWasm(length);
    fitScreen();
    refreshDevtools();
  } catch (error) {
    console.error(error);
    screenEl.textContent = String(error?.stack || error);
  }
}

function setRate(hz) {
  if (!manifest) return;
  applyAction(manifest.rateAction, hz);
}

function writeWasmBytes(getPtr, getCapacity, text) {
  const bytes = new TextEncoder().encode(text);
  const capacity = Number(getCapacity());
  const length = Math.min(bytes.length, capacity);
  const ptr = Number(getPtr());
  new Uint8Array(wasmExports.memory.buffer, ptr, length).set(bytes.subarray(0, length));
  return length;
}

function engineEvent(event) {
  if (!wasmExports || !wasmExports.lod_engine_event) return;
  try {
    wasmExports.lod_engine_event(event);
  } catch (error) {
    console.warn("engine event failed", error);
  }
}

function addHostConsole(level, message) {
  if (!wasmExports || !wasmExports.lod_console_add) return;
  const text = String(message).slice(0, 2000);
  const length = writeWasmBytes(
    () => wasmExports.lod_console_input_ptr(),
    () => wasmExports.lod_console_input_capacity(),
    text,
  );
  wasmExports.lod_console_add(level, length);
}

function inspectValue(value) {
  if (value === undefined) return "undefined";
  if (value === null) return "null";
  if (typeof value === "string") return value;
  if (typeof value === "function") return `[Function ${value.name || "anonymous"}]`;
  if (typeof value === "bigint") return `${value}n`;
  if (typeof value === "symbol") return value.toString();
  if (typeof value !== "object") return String(value);
  try {
    const seen = new WeakSet();
    return JSON.stringify(value, (key, item) => {
      if (typeof item === "object" && item !== null) {
        if (seen.has(item)) return "[Circular]";
        seen.add(item);
      }
      if (typeof item === "bigint") return `${item}n`;
      if (typeof item === "function") return `[Function ${item.name || "anonymous"}]`;
      return item;
    });
  } catch (error) {
    return String(value);
  }
}

function formatResult(value) {
  if (value === undefined) return "";
  if (typeof value === "string") return value;
  return inspectValue(value);
}

function deterministicMath() {
  const math = Object.create(Math);
  math.random = () => 0.5;
  return math;
}

function buildSandbox(logs) {
  const emit = (level) => (...args) => {
    const text = args.map(inspectValue).join(" ");
    logs.push({ level, text });
    addHostConsole(CONSOLE_LEVEL[level], text);
  };
  const sandboxConsole = {
    log: emit("log"),
    info: emit("info"),
    warn: emit("warn"),
    error: emit("error"),
    debug: emit("debug"),
    assert: (condition, ...args) => {
      if (!condition) emit("assert")(...args);
    },
  };
  // Shadow host globals so the oracle only sees explicit, deterministic inputs.
  // This is a usability sandbox, not a security boundary.
  return {
    console: sandboxConsole,
    browser: {
      url: currentAddress(),
      title: manifest?.title || "LodaLiteWeb Browser",
      mode: Number(wasmExports.lod_browser_mode()),
    },
    Math: deterministicMath(),
    Date: undefined,
    Function: undefined,
    window: undefined,
    document: undefined,
    globalThis: undefined,
    self: undefined,
    top: undefined,
    parent: undefined,
    fetch: undefined,
    XMLHttpRequest: undefined,
    WebSocket: undefined,
    Worker: undefined,
    SharedWorker: undefined,
    localStorage: undefined,
    sessionStorage: undefined,
    indexedDB: undefined,
    navigator: undefined,
    location: undefined,
    history: undefined,
    setTimeout: undefined,
    setInterval: undefined,
    queueMicrotask: undefined,
    requestAnimationFrame: undefined,
  };
}

function recordScriptResult(source, result) {
  scriptsSource = source;
  scriptsOutput = result.ok ? result.text || "(no value)" : result.error;
  const output = devtoolsBodyEl?.querySelector(".scripts-output");
  if (output) output.textContent = scriptsOutput;
}

function runJavascript(source) {
  const result = { ok: true, value: undefined, text: "", error: "", logs: [] };
  if (!wasmExports) {
    result.ok = false;
    result.error = "Wasm is not loaded.";
    return result;
  }
  if (!source.trim()) {
    result.text = "(no source)";
    return result;
  }

  engineEvent(ENGINE_EVENT.compile);
  engineEvent(ENGINE_EVENT.run);
  engineEvent(ENGINE_EVENT.call);
  try {
    const sandbox = buildSandbox(result.logs);
    const names = Object.keys(sandbox);
    const evaluate = new Function(
      ...names,
      `"use strict"; return eval(${JSON.stringify(source)});`,
    );
    result.value = evaluate(...names.map((name) => sandbox[name]));
    result.text = formatResult(result.value);
  } catch (error) {
    result.ok = false;
    result.error = String(error?.stack || error);
    addHostConsole(CONSOLE_LEVEL.uncaught, result.error);
    engineEvent(ENGINE_EVENT.exception);
  } finally {
    engineEvent(ENGINE_EVENT.complete);
  }
  recordScriptResult(source, result);
  return result;
}

function isJavascriptUrl(url) {
  return /^javascript:/i.test(url.trim());
}

function runJavascriptUrl(url) {
  const code = url.trim().replace(/^javascript:/i, "");
  const urlLength = writeWasmBytes(
    () => wasmExports.lod_address_input_ptr(),
    () => wasmExports.lod_address_input_capacity(),
    url.trim(),
  );
  wasmExports.lod_set_address(urlLength);

  const result = runJavascript(code);
  const pageText = result.ok
    ? result.text || "(no value)"
    : `JavaScript error:\n\n${result.error}`;
  const pageLength = writeWasmBytes(
    () => wasmExports.lod_page_input_ptr(),
    () => wasmExports.lod_page_input_capacity(),
    pageText,
  );
  setScreenFromWasm(Number(wasmExports.lod_set_page(pageLength)));
  fitScreen();
  refreshDevtools();
}

async function loadUrl(url) {
  if (isJavascriptUrl(url)) {
    runJavascriptUrl(url);
    return;
  }
  try {
    const urlLength = writeWasmBytes(
      () => wasmExports.lod_address_input_ptr(),
      () => wasmExports.lod_address_input_capacity(),
      url,
    );
    wasmExports.lod_set_address(urlLength);

    const startTick = Number(wasmExports.lod_clock_tick());
    const requestId = Number(wasmExports.lod_network_begin(0, BigInt(startTick)));
    wasmExports.lod_set_loading(1);

    const loading = `Loading ${url}...`;
    const loadingLength = writeWasmBytes(
      () => wasmExports.lod_page_input_ptr(),
      () => wasmExports.lod_page_input_capacity(),
      loading,
    );
    setScreenFromWasm(Number(wasmExports.lod_set_page(loadingLength)));

    const page = await fetchPageText(url);
    const text = page.text;
    const pageLength = writeWasmBytes(
      () => wasmExports.lod_page_input_ptr(),
      () => wasmExports.lod_page_input_capacity(),
      text,
    );
    const endTick = Number(wasmExports.lod_clock_tick());
    wasmExports.lod_set_loading(0);
    wasmExports.lod_network_end(requestId, page.status, pageLength, BigInt(startTick), BigInt(endTick));
    setScreenFromWasm(Number(wasmExports.lod_set_page(pageLength)));
    fitScreen();
    refreshDevtools();
  } catch (error) {
    console.error(error);
    wasmExports.lod_set_loading(0);
    setScreenFromWasm(Number(wasmExports.lod_set_page(0)));
    const message = String(error?.stack || error);
    const length = writeWasmBytes(
      () => wasmExports.lod_console_input_ptr(),
      () => wasmExports.lod_console_input_capacity(),
      message,
    );
    wasmExports.lod_console_add(6, length);
    screenEl.textContent = message;
  }
}

let staticPagesPromise = null;

async function staticPages() {
  if (!staticPagesPromise) {
    staticPagesPromise = fetch("/pages.json")
      .then((response) => (response.ok ? response.json() : {}))
      .catch(() => ({}));
  }
  return staticPagesPromise;
}

async function fetchPageText(url) {
  try {
    const response = await fetch(`/page?url=${encodeURIComponent(url)}`);
    const contentType = response.headers.get("content-type") || "";
    const text = await response.text();
    if (contentType.includes("text/plain")) {
      return { status: response.status, text };
    }
  } catch (error) {
    console.warn("page proxy unavailable", error);
  }

  const pages = await staticPages();
  const path = pages[url];
  if (path) {
    const response = await fetch(path);
    if (response.ok) {
      return { status: 200, text: await response.text() };
    }
  }
  return {
    status: 0,
    text:
      `Static deployment: no captured page for ${url}.\n\n` +
      "Use the Favorites menu to open one of the captured pages.",
  };
}

function currentAddress() {
  const ptr = Number(wasmExports.lod_address_input_ptr());
  const len = Number(wasmExports.lod_address_len());
  return new TextDecoder().decode(
    new Uint8Array(wasmExports.memory.buffer, ptr, len),
  ).trim();
}

async function loadAddress() {
  const url = currentAddress();
  if (!url) return;
  if (isJavascriptUrl(url)) {
    runJavascriptUrl(url);
    return;
  }
  await loadUrl(url);
}

function closeMenus() {
  for (const menu of document.querySelectorAll(".nav-menu.open")) {
    menu.classList.remove("open");
  }
}

function buildNavbar(parsed) {
  navbarEl.innerHTML = "";
  keyMap.clear();

  for (const item of parsed.nav) {
    if (item.kind === "devtools") {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = item.label;
      button.title = item.title;
      button.setAttribute("aria-label", item.title);
      button.dataset.devtoolsToggle = "";
      button.addEventListener("click", cycleDevtools);
      devtoolsButtonEl = button;
      navbarEl.append(button);
      continue;
    }
    if (item.kind === "menu") {
      const wrapper = document.createElement("div");
      wrapper.className = "nav-menu";
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = item.label;
      button.title = item.title;
      button.setAttribute("aria-label", item.title);
      button.className = "nav-menu__button";
      const dropdown = document.createElement("div");
      dropdown.className = "nav-menu__dropdown";
      if (item.menu === "display") {
        parsed.displayProfiles.forEach((profile, index) => {
          const choice = document.createElement("button");
          choice.type = "button";
          choice.textContent = `${profile.label} ${profile.cols}x${profile.rows}`;
          choice.addEventListener("click", () => {
            closeMenus();
            applyAction(parsed.displayAction, index);
          });
          dropdown.append(choice);
        });
      } else {
        for (const favorite of parsed.favorites) {
          const choice = document.createElement("button");
          choice.type = "button";
          choice.textContent = favorite.label;
          choice.addEventListener("click", () => {
            closeMenus();
            void loadUrl(favorite.url);
          });
          dropdown.append(choice);
        }
      }
      button.addEventListener("click", (event) => {
        event.stopPropagation();
        wrapper.classList.toggle("open");
      });
      wrapper.append(button, dropdown);
      navbarEl.append(wrapper);
      continue;
    }

    const button = document.createElement("button");
    button.type = "button";
    button.textContent = item.label;
    button.title = item.title;
    button.setAttribute("aria-label", item.title);
    button.dataset.action = String(item.action);
    button.addEventListener("click", () => applyAction(item.action));
    navbarEl.append(button);
  }

  for (const action of parsed.actions) {
    if (action.key) {
      keyMap.set(action.key.toLowerCase(), { type: "action", id: action.id });
    }
  }
  for (const rate of parsed.rates) {
    if (rate.key) {
      keyMap.set(rate.key.toLowerCase(), { type: "rate", hz: rate.hz });
    }
  }

  updateDevtoolsButton();
}

function updateDevtoolsButton() {
  if (!devtoolsButtonEl) return;
  const next = DEVTOOLS_MODES[(DEVTOOLS_MODES.indexOf(devtoolsMode) + 1) % DEVTOOLS_MODES.length];
  const state = devtoolsMode === "hidden" ? "Hidden" : devtoolsMode === "right" ? "Right" : "Bottom";
  const nextLabel = next === "hidden" ? "Hidden" : next === "right" ? "Right" : "Bottom";
  const title = `DevTools: ${state} (click for ${nextLabel})`;
  devtoolsButtonEl.title = title;
  devtoolsButtonEl.setAttribute("aria-label", title);
  devtoolsButtonEl.dataset.mode = devtoolsMode;
}

function setDevtoolsMode(mode) {
  devtoolsMode = DEVTOOLS_MODES.includes(mode) ? mode : "hidden";
  const open = devtoolsMode !== "hidden";
  devtoolsEl.hidden = !open;
  splitterEl.hidden = !open;
  appShellEl.classList.toggle("inspector-right", devtoolsMode === "right");
  appShellEl.classList.toggle("inspector-bottom", devtoolsMode === "bottom");
  updateDevtoolsButton();
  if (open) {
    buildDevtoolsTabs();
    refreshDevtools();
  }
  fitScreen();
}

function closeDevtools() {
  setDevtoolsMode("hidden");
}

function cycleDevtools() {
  if (!devtoolsEl) return;
  const index = DEVTOOLS_MODES.indexOf(devtoolsMode);
  setDevtoolsMode(DEVTOOLS_MODES[(index + 1) % DEVTOOLS_MODES.length]);
}

function buildDevtoolsTabs() {
  if (!manifest || devtoolsTabsEl.childElementCount > 0) return;
  for (const panel of manifest.devtoolsPanels) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = panel.label;
    button.dataset.panel = panel.id;
    button.addEventListener("click", () => {
      activeDevtoolsPanel = panel.id;
      for (const tab of devtoolsTabsEl.querySelectorAll("button")) {
        tab.classList.toggle("active", tab.dataset.panel === activeDevtoolsPanel);
      }
      refreshDevtools();
    });
    devtoolsTabsEl.append(button);
  }
  const first = manifest.devtoolsPanels.find((panel) => panel.id === activeDevtoolsPanel)
    || manifest.devtoolsPanels[0];
  if (first) activeDevtoolsPanel = first.id;
  for (const tab of devtoolsTabsEl.querySelectorAll("button")) {
    tab.classList.toggle("active", tab.dataset.panel === activeDevtoolsPanel);
  }
}

function tablePanel(headers, rows) {
  if (rows.length === 0) {
    const empty = document.createElement("div");
    empty.className = "devtools-empty";
    empty.textContent = "No entries.";
    return empty;
  }
  const table = document.createElement("table");
  const head = document.createElement("thead");
  const headRow = document.createElement("tr");
  for (const label of headers) {
    const th = document.createElement("th");
    th.textContent = label;
    headRow.append(th);
  }
  head.append(headRow);
  const body = document.createElement("tbody");
  for (const row of rows) {
    const tr = document.createElement("tr");
    for (let index = 0; index < headers.length; index++) {
      const td = document.createElement("td");
      td.textContent = row[index] ?? "";
      tr.append(td);
    }
    body.append(tr);
  }
  table.append(head, body);
  return table;
}

function prePanel(text) {
  const pre = document.createElement("pre");
  pre.textContent = text.trimEnd();
  return pre;
}

function buildScriptsPanel() {
  if (devtoolsBodyEl.querySelector(".scripts-panel")) return;
  devtoolsBodyEl.innerHTML = "";

  const panel = document.createElement("div");
  panel.className = "scripts-panel";

  const label = document.createElement("label");
  label.className = "scripts-label";
  label.textContent = "Run DOM-less JavaScript in the host oracle (Step 0, not a security sandbox)";

  const textarea = document.createElement("textarea");
  textarea.className = "scripts-input";
  textarea.spellcheck = false;
  textarea.value = scriptsSource;
  textarea.placeholder = "1 + 2";
  textarea.addEventListener("input", () => {
    scriptsSource = textarea.value;
  });
  textarea.addEventListener("keydown", (event) => {
    if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
      event.preventDefault();
      runScriptsPanel();
    }
  });

  const actions = document.createElement("div");
  actions.className = "scripts-actions";
  const run = document.createElement("button");
  run.type = "button";
  run.textContent = "Run";
  run.addEventListener("click", runScriptsPanel);
  const hint = document.createElement("span");
  hint.className = "scripts-hint";
  hint.textContent = "Ctrl/Cmd + Enter";
  actions.append(run, hint);

  const output = document.createElement("pre");
  output.className = "scripts-output";
  output.textContent = scriptsOutput || "(no output yet)";

  panel.append(label, textarea, actions, output);
  devtoolsBodyEl.append(panel);
  textarea.focus();
}

function runScriptsPanel() {
  if (!wasmExports) return;
  runJavascript(scriptsSource);
  refreshDevtools();
}

function refreshDevtools() {
  if (!wasmExports || devtoolsEl.hidden) return;
  if (activeDevtoolsPanel === "scripts") {
    buildScriptsPanel();
    return;
  }
  const data = window.lodaTelemetry();
  const text = data[activeDevtoolsPanel] || "";
  const lines = text.split("\n").filter(Boolean);
  devtoolsBodyEl.innerHTML = "";

  if (activeDevtoolsPanel === "meta") {
    const rows = lines.map((line) => {
      const index = line.indexOf("|");
      return index === -1 ? [line, ""] : [line.slice(0, index), line.slice(index + 1)];
    });
    devtoolsBodyEl.append(tablePanel(["Key", "Value"], rows));
    return;
  }

  if (activeDevtoolsPanel === "events") {
    const rows = lines.slice(1).map((line) => line.split("|"));
    devtoolsBodyEl.append(tablePanel(["Seq", "Tick", "Kind", "Actor", "Corr", "Detail"], rows));
    return;
  }

  if (activeDevtoolsPanel === "console") {
    const rows = lines.slice(1).map((line) => line.split("|"));
    devtoolsBodyEl.append(tablePanel(["Seq", "Tick", "Level", "Source", "Message"], rows));
    return;
  }

  if (activeDevtoolsPanel === "network") {
    const rows = lines.slice(1).map((line) => line.split("|"));
    devtoolsBodyEl.append(
      tablePanel(["Seq", "ID", "Method", "URL", "Status", "Bytes", "Start", "End", "Error"], rows),
    );
    return;
  }

  if (activeDevtoolsPanel === "storage") {
    const rows = lines.slice(1).map((line) => line.split("|"));
    devtoolsBodyEl.append(
      tablePanel(["Origin", "Kind", "Key", "Value", "Created", "Expires", "State"], rows),
    );
    return;
  }

  devtoolsBodyEl.append(prePanel(text));
}

devtoolsCloseEl.addEventListener("click", closeDevtools);
setInterval(refreshDevtools, 1000);

function fitScreen() {
  if (!wasmExports || !screenEl || !screenViewportEl) return;
  const computed = getComputedStyle(screenEl);
  const family = computed.fontFamily;
  const canvas = fitScreen.canvas || (fitScreen.canvas = document.createElement("canvas"));
  const context = canvas.getContext("2d");
  context.font = `100px ${family}`;
  const cellRatio = context.measureText("M").width / 100;
  const lineRatio = 1.35;

  const viewportStyle = getComputedStyle(screenViewportEl);
  const padX = parseFloat(viewportStyle.paddingLeft) + parseFloat(viewportStyle.paddingRight);
  const padY = parseFloat(viewportStyle.paddingTop) + parseFloat(viewportStyle.paddingBottom);
  const availableWidth = Math.max(40, screenViewportEl.clientWidth - padX);
  const availableHeight = Math.max(40, screenViewportEl.clientHeight - padY);
  const cols = Number(wasmExports.lod_screen_cols());
  const rows = Number(wasmExports.lod_screen_rows());
  const fontSize = Math.min(
    availableWidth / (cols * cellRatio),
    availableHeight / (rows * lineRatio),
  );
  const fitted = Math.max(4, Math.floor(fontSize * 10) / 10);
  screenEl.style.fontSize = `${fitted}px`;
  cellMeasureEl.style.fontFamily = family;
  cellMeasureEl.style.fontSize = `${fitted}px`;
}

let splitterDragging = false;
splitterEl.addEventListener("pointerdown", (event) => {
  splitterDragging = true;
  splitterEl.setPointerCapture(event.pointerId);
  event.preventDefault();
});
splitterEl.addEventListener("pointermove", (event) => {
  if (!splitterDragging) return;
  const rect = appShellEl.getBoundingClientRect();
  if (devtoolsMode === "right") {
    const width = clamp(rect.right - event.clientX - 8, 220, window.innerWidth - 320);
    appShellEl.style.setProperty("--inspector-width", `${width}px`);
  } else {
    const height = clamp(rect.bottom - event.clientY - 8, 120, window.innerHeight - 180);
    appShellEl.style.setProperty("--inspector-height", `${height}px`);
  }
  fitScreen();
});
splitterEl.addEventListener("pointerup", (event) => {
  splitterDragging = false;
  splitterEl.releasePointerCapture(event.pointerId);
});
splitterEl.addEventListener("pointercancel", () => { splitterDragging = false; });

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

if (typeof ResizeObserver !== "undefined") {
  new ResizeObserver(() => fitScreen()).observe(screenViewportEl);
}
window.addEventListener("resize", fitScreen);

async function boot() {
  try {
    const response = await fetch("/lodalite.wasm");
    if (!response.ok) throw new Error("failed to fetch /lodalite.wasm");
    const bytes = await response.arrayBuffer();
    const { instance } = await WebAssembly.instantiate(bytes, {});
    wasmExports = instance.exports;
    window.lodaWasm = wasmExports;

    const manifestLength = Number(wasmExports.lod_manifest_render());
    manifest = parseManifest(
      readString(wasmExports.lod_manifest_ptr(), manifestLength),
    );
    document.title = manifest.title;
    buildNavbar(manifest);

    const screenLength = Number(wasmExports.lod_screen_render());
    setScreenFromWasm(screenLength);
    fitScreen();
  } catch (error) {
    console.error(error);
    screenEl.textContent = String(error?.stack || error);
  }
}

document.addEventListener("keydown", (event) => {
  if (!wasmExports) return;

  if (event.key === "F12") {
    event.preventDefault();
    cycleDevtools();
    return;
  }

  if (event.key === "Escape" && !devtoolsEl.hidden) {
    event.preventDefault();
    closeDevtools();
    return;
  }

  if (Number(wasmExports.lod_editing()) === 1) {
    if (event.key === "Enter" || event.key === "Escape") {
      // Fall through to the manifest binding.
    } else if (event.key === "Backspace") {
      setScreenFromWasm(Number(wasmExports.lod_text_backspace()));
      event.preventDefault();
      return;
    } else if (event.key.length === 1) {
      setScreenFromWasm(Number(wasmExports.lod_text_input(event.key.charCodeAt(0))));
      event.preventDefault();
      return;
    }
  }

  const keyName = event.key === "Escape" ? "esc" : event.key.toLowerCase();
  const binding = keyMap.get(keyName);
  if (!binding) return;
  event.preventDefault();
  if (binding.type === "action") {
    if (binding.id === manifest.openAction && Number(wasmExports.lod_browser_mode()) !== 4) {
      void loadAddress();
    } else {
      applyAction(binding.id);
    }
  } else if (binding.type === "rate") setRate(binding.hz);
});

document.addEventListener("click", closeMenus);

window.lodaTelemetry = () => {
  if (!wasmExports) return null;
  const read = (render, ptr, len) => {
    render();
    return readString(ptr(), len());
  };
  return {
    meta: read(wasmExports.lod_meta_render, wasmExports.lod_meta_ptr, wasmExports.lod_meta_len),
    events: read(wasmExports.lod_event_render, wasmExports.lod_event_ptr, wasmExports.lod_event_len),
    console: read(wasmExports.lod_console_render, wasmExports.lod_console_ptr, wasmExports.lod_console_len),
    network: read(wasmExports.lod_network_render, wasmExports.lod_network_ptr, wasmExports.lod_network_len),
    storage: read(wasmExports.lod_storage_render, wasmExports.lod_storage_ptr, wasmExports.lod_storage_len),
    heap: read(wasmExports.lod_heap_render, wasmExports.lod_heap_ptr, wasmExports.lod_heap_len),
    gc: read(wasmExports.lod_gc_render, wasmExports.lod_gc_ptr, wasmExports.lod_gc_len),
    engine: read(wasmExports.lod_engine_render, wasmExports.lod_engine_ptr, wasmExports.lod_engine_len),
  };
};

window.lodaResize = (cols, rows) => {
  if (!wasmExports) return null;
  const length = Number(wasmExports.lod_action2(12, cols, rows));
  setScreenFromWasm(length);
  fitScreen();
  return {
    cols: Number(wasmExports.lod_screen_cols()),
    rows: Number(wasmExports.lod_screen_rows()),
  };
};

boot();
