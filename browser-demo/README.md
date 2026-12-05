# LodaLiteWeb browser TTY demo

A one-page browser demo with two runtimes:

```text
Browser tab
└── JS hypervisor
    └── Rust no_std Wasm guest
          scenario loop
          event replay
          golden comparison
          configurable logical clock
          character-cell screen layout
          scroll and navigation
          Markdown report
```

There is no Python, Pyodide, Node runtime, Playwright, Chromium, or backend at
runtime. The local Python server only serves static files.

## Run

```bash
cd browser-demo
./build.sh
```

Then open:

```text
http://127.0.0.1:8000/
```

`build.sh` builds `lodalite-web-wasm` for `wasm32-unknown-unknown`, copies the
`.wasm` into the demo, and starts the static server.

Use a different port:

```bash
PORT=8080 ./build.sh
```

## What the page does

- Instantiates the Rust Wasm guest
- Reads the Rust-emitted UI manifest
- Builds buttons, rate selector, and download controls from the manifest
- Asks Rust to render the startup browser screen
- Starts at 100×36 by default; screen size is configurable at runtime
- Sends semantic actions to Rust
- Paints the returned screen text into one `<pre>`
- Downloads the manifest-named `screen.txt` or `report.md`

JS does not compose cards, metrics, or view layout. It loads Wasm, reads the
manifest, forwards actions, and paints the screen.

## Browser modes

```text
Startup  default browser shell
Viewer   six text snapshots and timing
Help     generated keyboard help
Quit     closed screen; Enter restarts
```

The startup screen is the default path. The address is editable state.

## Actions

Startup:

```text
Enter  Open address
e      Edit address
?      Show keyboard help
Esc    Return to startup
q      Quit
```

Viewer:

```text
R  run scenario
X  reset
A  previous view
D  next view
W  scroll up
S  scroll down
1  1000 Hz
2  60 Hz
3  10 Hz
4  1 Hz
```

Downloads are generated as buttons from the manifest.

The same actions are available as buttons above the screen.

## Rust Wasm exports

```text
lod_manifest_render
lod_manifest_ptr / lod_manifest_len
lod_manual_render
lod_manual_ptr / lod_manual_len
lod_help_render
lod_help_ptr / lod_help_len

lod_action
lod_action2
lod_set_screen_size
lod_text_input / lod_text_backspace / lod_editing

lod_screen_render
lod_screen_ptr / lod_screen_len
lod_screen_rows / lod_screen_cols
lod_selected_view / lod_scroll

lod_run_all
lod_render_view
lod_output_ptr / lod_output_len
lod_view_match
lod_matched_count
lod_report_ptr / lod_report_len

lod_set_timebase / lod_timebase_hz
lod_view_scheduled_ms
lod_view_tick
lod_view_elapsed_ms
lod_clock_tick / lod_elapsed_ms / lod_elapsed_us

lod_view_count / lod_view_name_ptr / lod_view_name_len
lod_phase / lod_transitions / lod_user_id / lod_job_id / lod_detail_job_id
lod_abi_version
```

## UI manifest

Rust emits the manifest from `lodalite-web-rs/src/contract.rs`. The JS
hypervisor builds the controls from it. JS contains no action IDs, rate values,
labels, key bindings, or download filenames.

Example:

```text
schema|contract|1
abi|9
title|LodaLiteWeb — browser TTY
subtitle|JS hypervisor + Rust no_std text screen
screen|100|36
screen_bounds|40|160|12|60
browser|startup|about:start
rate_action|2
rate|1000|1000 Hz|1
rate|60|60 Hz|2
rate|10|10 Hz|3
rate|1|1 Hz|4
mode|as_fast_as_possible
pacing|none|500
clock|logical
rate_limit|token_bucket|10|1000|10|client|logical|queue|true
timing|reply_timeout_ms|2000|propagation_ms|500|queued_counts|true|reply_before_timeout|true
consistency|eventual
wait|await_reply
event_order|tick,phase,sequence
action|0|Run|R|button|primary
action|1|Reset|X|button|secondary
action|3|Prev|A|button|secondary
action|4|Next|D|button|secondary
action|5|PgUp|W|button|secondary
action|6|PgDn|S|button|secondary
action|2|Clock||select|secondary
action|7|Open address|Enter|button|primary
action|8|Show keyboard help|?|button|secondary
action|9|Edit address|e|button|secondary
action|10|Quit|q|button|secondary
action|11|Startup|Esc|button|secondary
action|12|Screen size||hidden|secondary
arg|2|hz|rate|required|rates
arg|12|cols|u32|required|40..160
arg|12|rows|u32|required|12..60
download|screen|screen.txt|screen|
download|report|report.md|report|
download|manual|manual.txt|manual|
download|help|help.txt|help|
state|0|idle
state|1|login
state|2|dashboard
state|3|job_detail
schema|manifest|1
schema|provenance|1
provenance|crate|lodalite-web-wasm
provenance|version|0.0.1
provenance|source_commit|<git commit>
provenance|source_dirty|false
provenance|rustc_version|1.99.1
provenance|rustc_commit|<rustc commit>
provenance|rustc_host|aarch64-apple-darwin
provenance|cargo_version|1.99.1
provenance|target|wasm32-unknown-unknown
provenance|profile|release
provenance|opt_level|s
provenance|build_id|<build id>
fingerprint|contract|0x<contract fingerprint>
```

## Help and manual

Rust emits `help.txt` as the short usage guide and `manual.txt` as the full
instruction manual. Both are generated from the same contract.

`help.txt` contains:

- machine title and subtitle
- version and source commit
- ABI and contract fingerprint
- action ids and names
- rates
- outputs

`manual.txt` contains:

- ABI and screen geometry
- runtime rules
- action ids, names, labels, keys, controls, and arguments
- rates
- outputs
- states
- execution mode and pacing
- rate limiting
- reply timeout and propagation window
- consistency and wait policy
- event ordering
- replay rules
- toolchain and build provenance

The browser exposes both through generated `help.txt` and `manual.txt` buttons.

## Provenance

`lodalite-web-wasm/build.rs` captures:

- crate name, version, license, repository
- git commit, tree, dirty state
- rustc version, commit, host
- cargo version
- target triple
- profile and optimization level
- enabled features
- build timestamp
- build id

The manifest carries these fields and a stable contract fingerprint. The
contract fingerprint excludes volatile build data.

## Clock rates

```text
1000 Hz
  60 Hz
  10 Hz
   1 Hz
```

View times are scheduled canonically in milliseconds, then converted to logical
ticks with ceiling quantization. At 1 Hz, a 500 ms event becomes tick 1 and
displays 1000 ms elapsed. The rendered text stays identical across rates; only
timing metadata changes.

## Layout

```text
browser-demo/
├── index.html         controls + one text screen
├── hypervisor.js      Wasm load, action forwarding, screen paint, downloads
├── serve.py           local static server
├── build.sh           build + serve
├── lodalite.wasm      generated Wasm guest (ignored by git)
└── styles.css
```

## Notes

- The startup screen is the default view at 100×36.
- Screen size is configurable via the hidden `set_screen_size` action and `lod_set_screen_size`.
- The six generated views match the committed goldens exactly.
- Goldens are embedded into the Wasm guest at build time.
- The screen is composed in `no_std` Rust into a fixed character grid.
- Wrapping, scrolling, selection, timing, comparison, report generation, policy
  metadata, and the machine manual are all inside Rust.
- Pacing, timeout, propagation, consistency, and token-bucket rate-limit
  primitives live in `lodalite-web-rs/src/policy.rs`.
- No allocation is used in the Rust guest.
- Build provenance is static data injected by `build.rs`.
