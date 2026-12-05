# LodaLiteWeb browser demo

A one-page browser demo with three runtimes:

```text
Browser tab
└── JS hypervisor
    ├── Pyodide (CPython 3.14 in Wasm)
    │     drives the scenario, reads guest output, compares goldens
    └── Rust no_std Wasm guest
          six views, state machine, fixed-buffer text renderer
```

No server-side application, database, Node runtime, Playwright, or Chromium is
used at runtime. The local Python server only serves static files.

## Run

```bash
cd browser-demo
./build.sh
```

Then open:

```text
http://127.0.0.1:8000/
```

`build.sh`:

1. Builds `lodalite-web-wasm` for `wasm32-unknown-unknown`
2. Copies the `.wasm` into `browser-demo/lodalite.wasm`
3. Installs the local Pyodide npm package if needed
4. Starts the static server

Use a different port:

```bash
PORT=8080 ./build.sh
```

## What the page does

- Boots Pyodide locally from `node_modules/pyodide`
- Instantiates the Rust Wasm guest
- Loads the six golden text files
- Lets Python drive the guest through all six views
- Displays each rendered view, its phase/transition state, and whether it
  matches the golden exactly
- Offers a generated `report.md` download

## Files

```text
browser-demo/
├── index.html         UI
├── hypervisor.js      JS host, Wasm ABI bridge, Pyodide boot
├── runner.py          Python scenario driver and golden comparison
├── serve.py           local static server with Pyodide/golden routes
├── build.sh           build + install + serve
├── lodalite.wasm      generated Wasm guest (ignored by git)
└── package.json       local Pyodide dependency
```

## Runtime shape

- **JS hypervisor** owns Wasm instantiation, memory reads, page lifecycle, and UI.
- **Pyodide** owns scenario orchestration, JSON, comparison, and report generation.
- **Rust no_std guest** owns event transitions and text rendering.

The Rust guest exports:

```text
lod_reset
lod_step
lod_render
lod_render_view
lod_output_ptr / lod_output_len
lod_view_count / lod_view_name_ptr / lod_view_name_len
lod_phase / lod_transitions / lod_user_id / lod_job_id / lod_detail_job_id
lod_abi_version
```

## Notes

- Pyodide is served from the local `pyodide` npm package, not a CDN.
- The demo has no live backend. The scenario is compiled into the Rust guest.
- The six generated views currently match the committed goldens exactly.
