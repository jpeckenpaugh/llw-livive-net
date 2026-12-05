const navbarEl = document.getElementById("navbar");
const screenEl = document.getElementById("screen");

let wasmExports = null;
let manifest = null;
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

async function loadUrl(url) {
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

    const response = await fetch(`/page?url=${encodeURIComponent(url)}`);
    const text = await response.text();
    const pageLength = writeWasmBytes(
      () => wasmExports.lod_page_input_ptr(),
      () => wasmExports.lod_page_input_capacity(),
      text,
    );
    const endTick = Number(wasmExports.lod_clock_tick());
    wasmExports.lod_set_loading(0);
    wasmExports.lod_network_end(requestId, response.status, pageLength, BigInt(startTick), BigInt(endTick));
    setScreenFromWasm(Number(wasmExports.lod_set_page(pageLength)));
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


}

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
  } catch (error) {
    console.error(error);
    screenEl.textContent = String(error?.stack || error);
  }
}

document.addEventListener("keydown", (event) => {
  if (!wasmExports) return;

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
  return {
    cols: Number(wasmExports.lod_screen_cols()),
    rows: Number(wasmExports.lod_screen_rows()),
  };
};

boot();
