# llw-livive-net

LodaLiteWeb: a deterministic, inspectable `no_std` Rust state machine that emits
its own contract, screen state, help, manual, policy, report, and provenance.

## Start here

- [CONCEPTS.md](CONCEPTS.md) — current architecture, contract, browser modes, time, policy, provenance
- [V8_APPLIANCE_SOW.md](V8_APPLIANCE_SOW.md) — statement of work for metadata, logs, storage, heap, GC, and engine lifecycle
- [dont_take_no.md](dont_take_no.md) — design philosophy and migration seams
- [browser-demo/README.md](browser-demo/README.md) — browser demo and controls
- [lodalite-web-rs/README.md](lodalite-web-rs/README.md) — `no_std` core crate
- [no_std_migration.md](no_std_migration.md) — migration inventory and history
- [browser_reduction.md](browser_reduction.md) — Playwright/happy-dom/HTTP experiment

## Browser demo

Published at <https://llw.livive.net/>.

Local:

```bash
cd browser-demo
./build.sh
```

Open <http://127.0.0.1:8000/>.

The default screen is the LodaLiteWeb browser startup screen at 100×36.
The Rust machine owns the screen, actions, timing, contract, help, manual, and
report. JavaScript loads Wasm and paints the text screen.

## Rust checks

```bash
cd lodalite-web-rs
cargo test
cargo build --target wasm32-unknown-unknown
```
