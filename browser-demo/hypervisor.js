const statusEl = document.getElementById("status");
const screenEl = document.getElementById("screen");
const controlsEl = document.getElementById("controls");
const titleEl = document.getElementById("app-title");
const subtitleEl = document.getElementById("app-subtitle");

let wasmExports = null;
let manifest = null;
let rateSelect = null;
const keyMap = new Map();
const downloads = new Map();

function setStatus(text, kind = "") {
  statusEl.textContent = text;
  statusEl.className = `status ${kind}`.trim();
}

function readString(ptr, len) {
  return new TextDecoder().decode(
    new Uint8Array(wasmExports.memory.buffer, Number(ptr), Number(len)),
  );
}

function parseManifest(text) {
  const parsed = {
    abi: 0,
    title: "LodaLiteWeb",
    subtitle: "",
    cols: 0,
    rows: 0,
    rateAction: 0,
    rates: [],
    actions: [],
    downloads: [],
  };

  for (const line of text.split("\n")) {
    if (!line) continue;
    const fields = line.split("|");
    const kind = fields[0];
    const rest = fields.slice(1);
    if (kind === "abi") parsed.abi = Number(rest[0]);
    else if (kind === "title") parsed.title = rest.join("|");
    else if (kind === "subtitle") parsed.subtitle = rest.join("|");
    else if (kind === "screen") {
      parsed.cols = Number(rest[0]);
      parsed.rows = Number(rest[1]);
    } else if (kind === "rate_action") {
      parsed.rateAction = Number(rest[0]);
    } else if (kind === "rate") {
      parsed.rates.push({
        hz: Number(rest[0]),
        label: rest[1],
        key: rest[2],
      });
    } else if (kind === "action") {
      parsed.actions.push({
        id: Number(rest[0]),
        label: rest[1],
        key: rest[2],
        control: rest[3],
        style: rest[4] || "secondary",
      });
    } else if (kind === "download") {
      parsed.downloads.push({
        id: rest[0],
        filename: rest[1],
        source: rest[2],
        key: rest[3],
      });
    }
  }
  return parsed;
}

function applyAction(action, arg = 0) {
  if (!wasmExports) return;
  try {
    const length = Number(wasmExports.lod_action(action, arg));
    screenEl.textContent = readString(wasmExports.lod_screen_ptr(), length);
    updateDownloads();
    setStatus("ready", "ok");
  } catch (error) {
    console.error(error);
    setStatus("error", "err");
    screenEl.textContent = String(error?.stack || error);
  }
}

function setRate(hz) {
  if (!manifest) return;
  if (rateSelect) rateSelect.value = String(hz);
  applyAction(manifest.rateAction, hz);
}

function buildControls(parsed) {
  controlsEl.innerHTML = "";
  rateSelect = null;
  keyMap.clear();

  for (const action of parsed.actions) {
    if (action.control === "hidden") continue;
    if (action.control === "select") {
      const label = document.createElement("label");
      label.className = "rate-control";
      const caption = document.createElement("span");
      caption.textContent = action.label;
      const select = document.createElement("select");
      for (const rate of parsed.rates) {
        const option = document.createElement("option");
        option.value = String(rate.hz);
        option.textContent = rate.label;
        select.append(option);
      }
      select.addEventListener("change", () => setRate(Number(select.value)));
      label.append(caption, select);
      controlsEl.append(label);
      rateSelect = select;
      if (action.key) {
        keyMap.set(action.key.toLowerCase(), { type: "action", id: action.id });
      }
    } else {
      const button = document.createElement("button");
      button.textContent = action.label;
      button.dataset.action = String(action.id);
      if (action.style !== "primary") button.className = "secondary";
      button.addEventListener("click", () => applyAction(action.id));
      controlsEl.append(button);
      if (action.key) {
        keyMap.set(action.key.toLowerCase(), { type: "action", id: action.id });
      }
    }
  }

  for (const rate of parsed.rates) {
    if (rate.key) keyMap.set(rate.key.toLowerCase(), { type: "rate", hz: rate.hz });
  }

  for (const item of parsed.downloads) {
    const button = document.createElement("button");
    button.textContent = item.filename;
    button.className = "secondary";
    button.addEventListener("click", () => downloadById(item.id));
    controlsEl.append(button);
    downloads.set(item.id, { ...item, button });
    if (item.key) {
      keyMap.set(item.key.toLowerCase(), { type: "download", id: item.id });
    }
  }
}

function readDownloadText(source) {
  if (source === "screen") return screenEl.textContent;
  if (source === "report") {
    return readString(
      wasmExports.lod_report_ptr(),
      wasmExports.lod_report_len(),
    );
  }
  if (source === "manual") {
    return readString(
      wasmExports.lod_manual_ptr(),
      wasmExports.lod_manual_len(),
    );
  }
  if (source === "help") {
    return readString(
      wasmExports.lod_help_ptr(),
      wasmExports.lod_help_len(),
    );
  }
  return "";
}

function downloadById(id) {
  const item = downloads.get(id);
  if (!item) return;
  const text = readDownloadText(item.source);
  if (!text) return;
  const blob = new Blob([text], { type: "text/plain;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = item.filename;
  link.click();
  URL.revokeObjectURL(url);
}

function updateDownloads() {
  for (const item of downloads.values()) {
    item.button.disabled = item.source === "report"
      ? Number(wasmExports.lod_report_len()) === 0
      : false;
  }
}

async function boot() {
  try {
    setStatus("loading", "");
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
    titleEl.textContent = manifest.title;
    subtitleEl.textContent = manifest.subtitle;
    buildControls(manifest);

    const screenLength = Number(wasmExports.lod_screen_render());
    screenEl.textContent = readString(wasmExports.lod_screen_ptr(), screenLength);
    updateDownloads();
    setStatus("ready", "ok");
  } catch (error) {
    console.error(error);
    setStatus("error", "err");
    screenEl.textContent = String(error?.stack || error);
  }
}

document.addEventListener("keydown", (event) => {
  if (!wasmExports || event.target instanceof HTMLSelectElement) return;

  if (Number(wasmExports.lod_editing()) === 1) {
    if (event.key === "Enter" || event.key === "Escape") {
      // Fall through to the manifest binding.
    } else if (event.key === "Backspace") {
      const length = Number(wasmExports.lod_text_backspace());
      screenEl.textContent = readString(wasmExports.lod_screen_ptr(), length);
      event.preventDefault();
      return;
    } else if (event.key.length === 1) {
      const length = Number(wasmExports.lod_text_input(event.key.charCodeAt(0)));
      screenEl.textContent = readString(wasmExports.lod_screen_ptr(), length);
      event.preventDefault();
      return;
    }
  }

  const keyName = event.key === "Escape" ? "esc" : event.key.toLowerCase();
  const binding = keyMap.get(keyName);
  if (!binding) return;
  event.preventDefault();
  if (binding.type === "action") applyAction(binding.id);
  else if (binding.type === "rate") setRate(binding.hz);
  else if (binding.type === "download") downloadById(binding.id);
});

window.lodaResize = (cols, rows) => {
  if (!wasmExports) return null;
  const length = Number(wasmExports.lod_action2(12, cols, rows));
  screenEl.textContent = readString(wasmExports.lod_screen_ptr(), length);
  return {
    cols: Number(wasmExports.lod_screen_cols()),
    rows: Number(wasmExports.lod_screen_rows()),
  };
};

boot();
