import { loadPyodide } from "/pyodide/pyodide.mjs";

const statusEl = document.getElementById("status");
const summaryEl = document.getElementById("summary");
const cardsEl = document.getElementById("cards");
const runButton = document.getElementById("run");
const resetButton = document.getElementById("reset");
const downloadButton = document.getElementById("download");

const phaseNames = ["idle", "login", "dashboard", "job detail"];
let pyodide = null;
let wasmExports = null;
let wasmBytes = 0;
let guest = null;
let currentMarkdown = "";

function setStatus(text, kind = "") {
  statusEl.textContent = text;
  statusEl.className = `status ${kind}`.trim();
}

function setSummary(text) {
  summaryEl.textContent = text;
}

function fail(error) {
  console.error(error);
  setStatus("error", "err");
  setSummary(String(error));
  cardsEl.innerHTML = "";
  const box = document.createElement("div");
  box.className = "error-box";
  box.textContent = String(error?.stack || error);
  cardsEl.append(box);
}

function readString(ptr, len) {
  return new TextDecoder().decode(new Uint8Array(wasmExports.memory.buffer, ptr, len));
}

function stateObject() {
  const phase = Number(wasmExports.lod_phase());
  return {
    phase,
    phaseName: phaseNames[phase] || `unknown(${phase})`,
    transitions: Number(wasmExports.lod_transitions()),
    userId: Number(wasmExports.lod_user_id()),
    jobId: Number(wasmExports.lod_job_id()),
    detailJobId: Number(wasmExports.lod_detail_job_id()),
  };
}

function viewName(index) {
  const ptr = wasmExports.lod_view_name_ptr(index);
  const len = Number(wasmExports.lod_view_name_len(index));
  return readString(ptr, len);
}

function renderViewJson(index) {
  const len = Number(wasmExports.lod_render_view(index));
  if (len < 0) return JSON.stringify({ error: `invalid view ${index}` });
  const text = readString(wasmExports.lod_output_ptr(), len);
  return JSON.stringify({
    index,
    name: viewName(index),
    text,
    ...stateObject(),
  });
}

function stepJson(kind, arg) {
  const phase = Number(wasmExports.lod_step(kind, arg));
  const len = Number(wasmExports.lod_render());
  const text = len >= 0 ? readString(wasmExports.lod_output_ptr(), len) : "";
  return JSON.stringify({ text, ...stateObject(), phaseReturned: phase });
}

window.lodaBridge = {
  abiVersion: () => Number(wasmExports.lod_abi_version()),
  viewCount: () => Number(wasmExports.lod_view_count()),
  viewName,
  reset: () => wasmExports.lod_reset(),
  stepJson,
  renderViewJson,
  stateJson: () => JSON.stringify(stateObject()),
  guestMemoryBytes: () => wasmExports.memory.buffer.byteLength,
};

function updateMetrics(data) {
  document.getElementById("wasm-size").textContent = `${(wasmBytes / 1024).toFixed(1)} KiB`;
  document.getElementById("guest-mem").textContent =
    `${(wasmExports.memory.buffer.byteLength / 1024).toFixed(0)} KiB`;
  document.getElementById("view-count").textContent = String(data.summary.views);
  document.getElementById("abi").textContent = String(data.summary.abi);
  const last = data.views.at(-1);
  document.getElementById("phase").textContent = last?.phaseName ?? "idle";
  document.getElementById("transitions").textContent = String(last?.transitions ?? 0);
}

function renderCards(data) {
  cardsEl.innerHTML = "";
  for (const view of data.views) {
    const card = document.createElement("article");
    card.className = "card";

    const head = document.createElement("div");
    head.className = "card-head";
    const title = document.createElement("h2");
    title.textContent = view.name;
    const badge = document.createElement("span");
    badge.className = `badge ${view.golden_match ? "ok" : "bad"}`;
    badge.textContent = view.golden_match ? "exact" : "diff";
    head.append(title, badge);

    const pre = document.createElement("pre");
    pre.textContent = view.text;

    const foot = document.createElement("div");
    foot.className = "card-foot";
    foot.textContent =
      `phase: ${view.phaseName} · transitions: ${view.transitions} · ` +
      `user: ${view.userId || "—"} · job: ${view.jobId || "—"}`;

    card.append(head, pre, foot);
    cardsEl.append(card);
  }
}

async function loadGoldens(count) {
  const entries = await Promise.all(
    Array.from({ length: count }, async (_, index) => {
      const name = viewName(index);
      const response = await fetch(`/golden/${name}.txt`);
      if (!response.ok) throw new Error(`missing golden for ${name}`);
      return [name, await response.text()];
    }),
  );
  window.lodaGoldens = Object.fromEntries(entries);
  window.lodaGolden = (name) => window.lodaGoldens[name] ?? "";
}

async function boot() {
  try {
    setStatus("loading rust", "");
    const response = await fetch("/lodalite.wasm");
    if (!response.ok) throw new Error("failed to fetch /lodalite.wasm");
    const bytes = await response.arrayBuffer();
    wasmBytes = bytes.byteLength;
    const { instance } = await WebAssembly.instantiate(bytes, {});
    wasmExports = instance.exports;
    guest = wasmExports;
    await loadGoldens(Number(wasmExports.lod_view_count()));
    document.getElementById("wasm-size").textContent = `${(wasmBytes / 1024).toFixed(1)} KiB`;
    document.getElementById("guest-mem").textContent =
      `${(wasmExports.memory.buffer.byteLength / 1024).toFixed(0)} KiB`;
    document.getElementById("abi").textContent = String(wasmExports.lod_abi_version());
    document.getElementById("view-count").textContent = String(wasmExports.lod_view_count());

    setStatus("loading pyodide", "");
    setSummary("Downloading and booting CPython-in-Wasm…");
    pyodide = await loadPyodide({ indexURL: "/pyodide/" });
    const runner = await fetch("/runner.py").then((res) => res.text());
    await pyodide.runPythonAsync(runner);

    setStatus("ready", "ok");
    setSummary("Pyodide and the Rust guest are loaded. Run the scenario.");
    runButton.disabled = false;
    resetButton.disabled = false;
  } catch (error) {
    fail(error);
  }
}

async function runScenario() {
  if (!pyodide) return;
  runButton.disabled = true;
  setStatus("running", "");
  setSummary("Python is driving the Rust event sequence…");
  try {
    const raw = await pyodide.runPythonAsync("make_report()");
    const data = JSON.parse(raw);
    if (data.error) throw new Error(data.error);
    renderCards(data);
    updateMetrics(data);
    currentMarkdown = data.markdown || "";
    downloadButton.disabled = !currentMarkdown;
    const { matched, views } = data.summary;
    setStatus(matched === views ? "verified" : "differences", matched === views ? "ok" : "err");
    setSummary(`${matched}/${views} snapshots match the Rust goldens exactly.`);
  } catch (error) {
    fail(error);
  } finally {
    runButton.disabled = false;
  }
}

function resetGuest() {
  if (!guest) return;
  guest.lod_reset();
  document.getElementById("phase").textContent = "idle";
  document.getElementById("transitions").textContent = "0";
  setSummary("Guest reset. Run the scenario again.");
  setStatus("ready", "ok");
}

function downloadReport() {
  if (!currentMarkdown) return;
  const blob = new Blob([currentMarkdown], { type: "text/markdown;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = "report.md";
  link.click();
  URL.revokeObjectURL(url);
}

runButton.addEventListener("click", runScenario);
resetButton.addEventListener("click", resetGuest);
downloadButton.addEventListener("click", downloadReport);

boot();
