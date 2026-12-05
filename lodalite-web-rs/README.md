# lodalite-web

A reduced-fidelity, inspectable `#![no_std]` state machine that replays the
cp.livive.net snapshot scenario and emits the same six text views as the Python
`LodaLiteWeb` harness.

It deliberately does **not** implement HTTP, JSON, JavaScript, CSS, layout, or
allocation. The host supplies a static scenario; this crate owns the state
transitions and semantic text rendering.

## Layout

```text
src/machine.rs    scenario model, phases, events, reducer
src/render.rs     text rendering for login/dashboard/job-detail
src/scenario.rs   static fixture for the cp.livive.net demo scenario
src/text.rs       fixed-buffer UTF-8 sink and money formatting
src/bin/play.rs   std host harness that writes files
tests/snapshots.rs
golden/*.txt      expected outputs
```

## Run

```sh
cargo test
cargo run -- /tmp/lodalite-web-out
```

The binary writes:

```text
/tmp/lodalite-web-out/
├── text/*.txt      six text snapshots
└── state/*.txt     inspectable machine state per view
```

## Verify without std output

```sh
cargo build --target wasm32-unknown-unknown
```

The library itself is `#![no_std]`, forbids unsafe code, and has no
dependencies.

## Fidelity

The fixture dates are preformatted, so no clock or timezone code is needed.
Status labels, currency, message visibility, role-specific controls, and table
rendering are all handled in Rust.

The six generated views match the Python snapshots exactly:

```text
login
admin-dashboard
admin-job-detail
technician-dashboard
customer-dashboard
customer-quote
```
