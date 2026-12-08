[![Livive](docs/assets/livive-banner.png)](https://www.livive.net/)

# llw-livive-net

LodaLiteWeb: a deterministic, inspectable `no_std` Rust state machine that emits its own contract, screen state, help, manual, policy, report, and provenance.

## Quick Start

```bash
# Run Rust tests
cargo test --manifest-path lodalite-web-rs/Cargo.toml

# Run browser demo locally (http://127.0.0.1:8000/)
cd browser-demo && ./build.sh
```

Live demo: <https://llw.livive.net/>

## Documentation

- [CONCEPTS.md](CONCEPTS.md) — architecture, contract, browser modes, time, policy, provenance
- [V8_APPLIANCE_SOW.md](V8_APPLIANCE_SOW.md) — statement of work for metadata, logs, storage, heap, GC, and engine lifecycle
- [dont_take_no.md](dont_take_no.md) — design philosophy and migration seams
- [browser-demo/README.md](browser-demo/README.md) — browser demo and controls
- [lodalite-web-rs/README.md](lodalite-web-rs/README.md) — `no_std` core crate
- [no_std_migration.md](no_std_migration.md) — migration inventory and history
- [browser_reduction.md](browser_reduction.md) — Playwright/happy-dom/HTTP experiment

-----

[![Mapped by AI-Atlas](https://getaiatlas.com/api/badge/jpeckenpaugh/llw-livive-net)](https://getaiatlas.com/projects/jpeckenpaugh/llw-livive-net)
