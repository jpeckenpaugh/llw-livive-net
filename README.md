<p align="center">
  <a href="https://www.livive.net/">
    <img src="docs/assets/livive-banner.png" alt="Livive — interactive portfolio of games, AI/ML, vision, language, and dev tools" width="100%">
  </a>
</p>

# llw-livive-net

LodaLiteWeb is a deterministic, inspectable `no_std` Rust text-browser
appliance: a V8-shaped state machine that emits its own contract, character
screen, help, manual, execution policy, report, and provenance — then runs in
the browser through a small Wasm ABI.

[![CI](https://github.com/jpeckenpaugh/llw-livive-net/actions/workflows/ci.yml/badge.svg)](https://github.com/jpeckenpaugh/llw-livive-net/actions/workflows/ci.yml)
[![Pages](https://github.com/jpeckenpaugh/llw-livive-net/actions/workflows/pages.yml/badge.svg)](https://llw.livive.net/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](#license)

**▶ [Try in the browser](https://llw.livive.net/)** — open the 100×36 text
browser, resize it through display profiles, load favorites, and inspect the
Rust-emitted manifest, telemetry, and DevTools panels.

<p align="center">
  <a href="https://llw.livive.net/">
    <img src="docs/assets/demo.png" alt="LodaLiteWeb browser demo: ASCII browser shell with navigation toolbar, startup logo, address bar, and status line" width="100%">
  </a>
</p>
<p align="center"><sub><a href="https://llw.livive.net/">Try LodaLiteWeb live</a> · <a href="https://www.livive.net/p/llw-livive-net/">Livive project page</a></sub></p>

## What it is

- **A text browser as a state machine.** Startup, Viewer, Help, Page, and Quit
  modes; icon navigation; favorites; six captured `cp.livive.net` views.
- **`no_std`, allocation-free core.** Fixed-buffer text, a configurable
  40–240 × 12–80 character screen, logical clock, token-bucket policy,
  deadlines, and deterministic rendering.
- **Self-describing by design.** Rust emits a line-oriented manifest, stable
  action ids with declared arguments, generated help and manual text, and an
  FNV-1a contract fingerprint.
- **V8-shaped observability.** Metadata, event/console/network logs,
  origin-scoped storage, heap regions, GC phases, engine lifecycle, and build
  provenance — all exposed through the Wasm ABI and host DevTools.
- **Verified.** 18 core tests plus 2 snapshot tests; six golden views match
  exactly; CI tests the core and checks the `wasm32-unknown-unknown` target;
  Pages builds the Wasm guest and deploys the static demo.

## Quick start

```sh
# Core tests: 18 unit + 2 snapshot
cargo test --manifest-path lodalite-web-rs/Cargo.toml

# Native harness: writes screen/state artifacts to lodalite-web-out/
cargo run --manifest-path lodalite-web-rs/Cargo.toml --bin play
```

Run the browser demo locally:

```sh
cd browser-demo
./build.sh          # builds Wasm, serves http://127.0.0.1:8000/
```

Use a different port with `PORT=8080 ./build.sh`.

## Documentation

| Doc | Contents |
| --- | --- |
| [Concepts](CONCEPTS.md) | architecture, contract, browser modes, screen model, logical time, policy, provenance |
| [V8 appliance SOW](V8_APPLIANCE_SOW.md) | work packages for metadata, logs, storage, heap, GC, and engine lifecycle |
| [Design philosophy](dont_take_no.md) | the "impossible" platform seams and the deterministic-core argument |
| [Migration inventory](no_std_migration.md) | what moved into `no_std`, what stayed host-owned |
| [Browser reduction](browser_reduction.md) | Playwright / happy-dom / HTTP fidelity experiment |
| [Browser demo](browser-demo/README.md) | controls, modes, favorites, display profiles, and Wasm exports |
| [`lodalite-web-rs`](lodalite-web-rs/README.md) | core crate modules, screen, contract, and tests |

## Project layout

```
lodalite-web-rs/     no_std core: contract, machine, policy, render, screen,
                     telemetry, storage, heap, GC, engine
lodalite-web-wasm/   no_std Wasm adapter, host projection, build provenance
browser-demo/        JS hypervisor, local static server, Pages site builder
docs/assets/         Livive banner and browser screenshot
artifacts/           generated manifest, snapshots, text/state outputs
config/              local screen and demo URL defaults
docker/              native harness container
```

## License

MIT — see [LICENSE](LICENSE).

-----

[![Mapped by AI-Atlas](https://getaiatlas.com/api/badge/jpeckenpaugh/llw-livive-net)](https://getaiatlas.com/projects/jpeckenpaugh/llw-livive-net)
