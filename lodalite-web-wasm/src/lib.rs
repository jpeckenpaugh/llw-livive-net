//! Raw wasm ABI for the browser demo.
//!
//! The JavaScript hypervisor instantiates this module, calls the exported
//! functions, and reads rendered text, match flags, and the Markdown report
//! directly from the module's linear memory.

#![no_std]
// The demo guest is single-threaded by construction. The wasm host calls the
// exports serially, so the static machine/output cells cannot be accessed
// concurrently.
#![allow(static_mut_refs)]

use core::fmt::{self, Write};
use core::panic::PanicInfo;

use lodalite_web::{
    write_help, write_manifest, write_manual, write_metadata, Action, Clock, ConsoleLevel,
    ConsoleLog, Engine, EngineEvent, Event, EventKind, EventLog, GcState, Heap, HeapRegion,
    Machine, Metadata, NetworkLog, Phase, Provenance, Role, Screen, State, Storage, StorageKind,
    TextSink, Timebase, CONTRACT, MAX_SCREEN_COLS, MAX_SCREEN_ROWS, MIN_SCREEN_COLS,
    MIN_SCREEN_ROWS, SCENARIO,
};

const PROVENANCE: Provenance = Provenance {
    schema: 1,
    crate_name: env!("LODA_PKG_NAME"),
    crate_version: env!("LODA_PKG_VERSION"),
    license: env!("LODA_PKG_LICENSE"),
    repository: env!("LODA_PKG_REPOSITORY"),
    source_commit: env!("LODA_SOURCE_COMMIT"),
    source_tree: env!("LODA_SOURCE_TREE"),
    source_dirty: env!("LODA_SOURCE_DIRTY"),
    source_hash: env!("LODA_SOURCE_HASH"),
    rustc_version: env!("LODA_RUSTC_VERSION"),
    rustc_commit: env!("LODA_RUSTC_COMMIT"),
    rustc_host: env!("LODA_RUSTC_HOST"),
    cargo_version: env!("LODA_CARGO_VERSION"),
    target: env!("LODA_TARGET"),
    profile: env!("LODA_PROFILE"),
    opt_level: env!("LODA_OPT_LEVEL"),
    features: env!("LODA_FEATURES"),
    built_at_unix: env!("LODA_BUILT_AT_UNIX"),
    build_id: env!("LODA_BUILD_ID"),
};

const OUTPUT_CAPACITY: usize = 16_384;
const REPORT_CAPACITY: usize = 32_768;
const MAX_VIEWS: usize = 16;
const SCREEN_TEXT_CAPACITY: usize = 32_768;
const MANIFEST_CAPACITY: usize = 4096;
const MANUAL_CAPACITY: usize = 8192;
const HELP_CAPACITY: usize = 4096;
const META_CAPACITY: usize = 4096;
const EVENT_TEXT_CAPACITY: usize = 32_768;
const CONSOLE_TEXT_CAPACITY: usize = 32_768;
const NETWORK_TEXT_CAPACITY: usize = 65_536;
const STORAGE_TEXT_CAPACITY: usize = 32_768;
const HEAP_TEXT_CAPACITY: usize = 1024;
const GC_TEXT_CAPACITY: usize = 512;
const ENGINE_TEXT_CAPACITY: usize = 512;
const CONSOLE_INPUT_CAPACITY: usize = 256;
const STORAGE_INPUT_CAPACITY: usize = 512;
const STORAGE_RESULT_CAPACITY: usize = 512;
const EVENT_CAPACITY: usize = 256;
const CONSOLE_CAPACITY: usize = 128;
const NETWORK_CAPACITY: usize = 128;
const STORAGE_CAPACITY: usize = 128;

static mut MACHINE: Option<Machine<'static>> = None;
static mut OUTPUT: TextSink<OUTPUT_CAPACITY> = TextSink::new();
static mut REPORT: TextSink<REPORT_CAPACITY> = TextSink::new();
static mut MATCHES: [bool; MAX_VIEWS] = [false; MAX_VIEWS];
static mut MATCHED: u32 = 0;
static mut TIMEBASE: Timebase = Timebase::new(1000);
static mut CLOCK: Clock = Clock::new();
static mut SCREEN: Screen = Screen::new();
static mut SCREEN_TEXT: TextSink<SCREEN_TEXT_CAPACITY> = TextSink::new();
static mut MANIFEST_TEXT: TextSink<MANIFEST_CAPACITY> = TextSink::new();
static mut MANUAL_TEXT: TextSink<MANUAL_CAPACITY> = TextSink::new();
static mut HELP_TEXT: TextSink<HELP_CAPACITY> = TextSink::new();
static mut META_TEXT: TextSink<META_CAPACITY> = TextSink::new();
static mut EVENT_TEXT: TextSink<EVENT_TEXT_CAPACITY> = TextSink::new();
static mut CONSOLE_TEXT: TextSink<CONSOLE_TEXT_CAPACITY> = TextSink::new();
static mut NETWORK_TEXT: TextSink<NETWORK_TEXT_CAPACITY> = TextSink::new();
static mut STORAGE_TEXT: TextSink<STORAGE_TEXT_CAPACITY> = TextSink::new();
static mut HEAP_TEXT: TextSink<HEAP_TEXT_CAPACITY> = TextSink::new();
static mut GC_TEXT: TextSink<GC_TEXT_CAPACITY> = TextSink::new();
static mut ENGINE_TEXT: TextSink<ENGINE_TEXT_CAPACITY> = TextSink::new();
static mut CONSOLE_INPUT: [u8; CONSOLE_INPUT_CAPACITY] = [0; CONSOLE_INPUT_CAPACITY];
static mut STORAGE_INPUT: [u8; STORAGE_INPUT_CAPACITY] = [0; STORAGE_INPUT_CAPACITY];
static mut STORAGE_RESULT: TextSink<STORAGE_RESULT_CAPACITY> = TextSink::new();

static mut EVENT_LOG: EventLog<EVENT_CAPACITY> = EventLog::new();
static mut CONSOLE_LOG: ConsoleLog<CONSOLE_CAPACITY> = ConsoleLog::new();
static mut NETWORK_LOG: NetworkLog<NETWORK_CAPACITY> = NetworkLog::new();
static mut STORAGE: Storage<STORAGE_CAPACITY> = Storage::new();
static mut HEAP: Heap = Heap::new(256 * 1024, 1024 * 1024, 256 * 1024, 128 * 1024, 256 * 1024);
static mut GC: GcState = GcState::new();
static mut ENGINE: Engine = Engine::new();
static mut PAGE_ALLOC: u64 = 0;
static mut LOADING: bool = false;
static mut SELECTED_VIEW: usize = 0;
static mut SCROLL: usize = 0;
static mut RUN_COMPLETE: bool = false;

#[derive(Clone, Copy, PartialEq, Eq)]
enum BrowserMode {
    Startup,
    Viewer,
    Help,
    Page,
    Quit,
}

static mut MODE: BrowserMode = BrowserMode::Startup;
static mut EDITING: bool = false;
static mut ADDRESS: [u8; 128] = [0; 128];
static mut ADDRESS_LEN: usize = 0;

const PAGE_CAPACITY: usize = 65_536;
static mut PAGE_BYTES: [u8; PAGE_CAPACITY] = [0; PAGE_CAPACITY];
static mut PAGE_LEN: usize = 0;
static mut PAGE_SCROLL: usize = 0;

const DEFAULT_ADDRESS: &[u8] = b"https://cp.livive.net/";

const GOLDENS: &[(&str, &str)] = &[
    (
        "login",
        include_str!("../../lodalite-web-rs/golden/login.txt"),
    ),
    (
        "admin-dashboard",
        include_str!("../../lodalite-web-rs/golden/admin-dashboard.txt"),
    ),
    (
        "admin-job-detail",
        include_str!("../../lodalite-web-rs/golden/admin-job-detail.txt"),
    ),
    (
        "technician-dashboard",
        include_str!("../../lodalite-web-rs/golden/technician-dashboard.txt"),
    ),
    (
        "customer-dashboard",
        include_str!("../../lodalite-web-rs/golden/customer-dashboard.txt"),
    ),
    (
        "customer-quote",
        include_str!("../../lodalite-web-rs/golden/customer-quote.txt"),
    ),
];

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

fn phase_id(phase: Phase) -> u32 {
    match phase {
        Phase::Idle => 0,
        Phase::Login => 1,
        Phase::Dashboard => 2,
        Phase::JobDetail => 3,
    }
}

fn golden_for(name: &str) -> Option<&'static str> {
    GOLDENS
        .iter()
        .find_map(|(golden_name, text)| (*golden_name == name).then_some(*text))
}

fn reset() {
    unsafe {
        MACHINE = Some(Machine::new(&SCENARIO));
        CLOCK = Clock::new();
        OUTPUT.clear();
    }
}

fn ensure_machine() -> &'static mut Machine<'static> {
    unsafe {
        if MACHINE.is_none() {
            MACHINE = Some(Machine::new(&SCENARIO));
        }
        MACHINE.as_mut().expect("machine initialized")
    }
}

fn machine() -> &'static Machine<'static> {
    unsafe {
        MACHINE
            .as_ref()
            .expect("machine initialized by lod_reset/lod_step")
    }
}

fn state_of(machine: &Machine<'static>) -> State<'static> {
    machine.state()
}

fn prepare_view(index: u32) -> Option<(State<'static>, &'static str, bool)> {
    let view = SCENARIO.views.get(index as usize)?;
    let rate = unsafe { TIMEBASE };
    let tick = rate.ticks_for_ms_ceil(view.at_ms);
    reset();
    unsafe {
        CLOCK.set_tick(tick);
        let machine = MACHINE.as_mut().expect("machine initialized");
        for event in view.events {
            machine.step(*event);
        }
        OUTPUT.clear();
        let rendered = machine.render(&mut OUTPUT).is_ok();
        let text = OUTPUT.as_str();
        let matched = rendered && golden_for(view.name).is_some_and(|golden| text == golden);
        Some((state_of(machine), text, matched))
    }
}

fn view_tick(index: u32) -> Option<u64> {
    SCENARIO
        .views
        .get(index as usize)
        .map(|view| unsafe { TIMEBASE }.ticks_for_ms_ceil(view.at_ms))
}

fn view_elapsed_ms(index: u32) -> Option<u64> {
    view_tick(index).map(|tick| unsafe { TIMEBASE }.ticks_to_ms(tick))
}

fn write_row(screen: &mut Screen, row: usize, args: fmt::Arguments<'_>) {
    let mut line = TextSink::<160>::new();
    let _ = line.write_fmt(args);
    screen.write_line(row, line.as_str());
}

fn ensure_address() {
    unsafe {
        if ADDRESS_LEN == 0 && !EDITING {
            let count = DEFAULT_ADDRESS.len().min(ADDRESS.len());
            ADDRESS[..count].copy_from_slice(&DEFAULT_ADDRESS[..count]);
            ADDRESS_LEN = count;
        }
    }
}

fn address_str() -> &'static str {
    unsafe {
        ensure_address();
        core::str::from_utf8(&ADDRESS[..ADDRESS_LEN]).unwrap_or("")
    }
}

fn page_str() -> &'static str {
    unsafe { core::str::from_utf8(&PAGE_BYTES[..PAGE_LEN]).unwrap_or("") }
}

fn draw_border(screen: &mut Screen, row: usize) {
    let cols = screen.cols();
    if row >= screen.rows() || cols < 2 {
        return;
    }
    screen.put(0, row, '+');
    for x in 1..cols - 1 {
        screen.put(x, row, '-');
    }
    screen.put(cols - 1, row, '+');
}

fn draw_title(screen: &mut Screen, left: &str, right: &str) {
    let cols = screen.cols();
    let mut line = TextSink::<MAX_SCREEN_COLS>::new();
    let _ = write!(line, "| {left}");
    while line.as_str().chars().count() < cols.saturating_sub(right.chars().count() + 2) {
        let _ = line.write_char(' ');
    }
    let _ = write!(line, "{right} |");
    screen.write_line(1, line.as_str());
}

fn write_centered(screen: &mut Screen, row: usize, text: &str) {
    let len = text.chars().count().min(screen.cols());
    let start = screen.cols().saturating_sub(len) / 2;
    let mut line = TextSink::<MAX_SCREEN_COLS>::new();
    for _ in 0..start {
        let _ = line.write_char(' ');
    }
    let _ = line.write_str(text);
    screen.write_line(row, line.as_str());
}

fn write_left(screen: &mut Screen, row: usize, col: usize, text: &str) {
    let mut line = TextSink::<MAX_SCREEN_COLS>::new();
    for _ in 0..col {
        let _ = line.write_char(' ');
    }
    let _ = line.write_str(text);
    screen.write_line(row, line.as_str());
}

fn write_footer(screen: &mut Screen, left: &str, right: &str) {
    let row = screen.rows().saturating_sub(1);
    let cols = screen.cols();
    let mut line = TextSink::<MAX_SCREEN_COLS>::new();
    let _ = write!(line, "| {left}");
    while line.as_str().chars().count() < cols.saturating_sub(right.chars().count() + 2) {
        let _ = line.write_char(' ');
    }
    let _ = write!(line, "{right} |");
    screen.write_line(row, line.as_str());
}

fn draw_frame(screen: &mut Screen, left: &str, right: &str) {
    draw_border(screen, 0);
    draw_title(screen, left, right);
    draw_border(screen, 2);
    draw_border(screen, screen.rows().saturating_sub(2));
}

const STARTUP_LOGO: &[&str] = &[
    r"                   _              _       _     _ _",
    r"                  | |    ___   __| | __ _| |   (_) |_ ___",
    r"                  | |   / _ \ / _` |/ _` | |   | | __/ _ \",
    r"                  | |__| (_) | (_| | (_| | |___| | ||  __/",
    r"                  |_____\___/ \__,_|\__,_|_____|_|\__\___|",
];

fn write_action_hint(screen: &mut Screen, row: usize, name: &str) {
    if let Some(action) = CONTRACT.action(name) {
        let key = if action.key.is_empty() {
            "—"
        } else {
            action.key
        };
        write_row(screen, row, format_args!("  {key:<6} {}", action.label));
    }
}

fn compose_startup() -> usize {
    unsafe {
        ensure_address();
        SCREEN.clear();
        draw_frame(&mut SCREEN, "LodaLiteWeb Browser", "Startup");

        let top = 3usize;
        let bottom = SCREEN.rows().saturating_sub(3);
        let content_height = bottom.saturating_sub(top);
        let block_height = 16usize;
        let start = top + content_height.saturating_sub(block_height) / 2;

        for (index, line) in STARTUP_LOGO.iter().enumerate() {
            if start + index < bottom {
                write_centered(&mut SCREEN, start + index, line);
            }
        }
        write_centered(&mut SCREEN, start + 6, "W E B   B R O W S E R");

        let open_row = start + 9;
        write_left(&mut SCREEN, open_row, 3, "Open URL");
        let mut address_line = TextSink::<MAX_SCREEN_COLS>::new();
        let _ = write!(address_line, "> {}", address_str());
        if EDITING {
            let _ = address_line.write_char('|');
        }
        write_left(&mut SCREEN, open_row + 1, 3, address_line.as_str());

        let hint_rows = [open_row + 3, open_row + 4, open_row + 5, open_row + 6];
        let names = ["open", "edit_address", "show_help", "quit"];
        for (row, name) in hint_rows.into_iter().zip(names) {
            if row < bottom {
                write_action_hint(&mut SCREEN, row, name);
            }
        }

        let status = if EDITING { "Editing address" } else { "Ready" };
        let right = format_args!("Text mode   {} cols x {}", SCREEN.cols(), SCREEN.rows());
        let mut right_line = TextSink::<64>::new();
        let _ = right_line.write_fmt(right);
        write_footer(&mut SCREEN, status, right_line.as_str());
        flush_screen()
    }
}

fn compose_help() -> usize {
    unsafe {
        let _ = build_help();
        let text = HELP_TEXT.as_str();
        SCREEN.clear();
        draw_frame(&mut SCREEN, "Help", "Help");
        let top = 3usize;
        let bottom = SCREEN.rows().saturating_sub(3);
        let width = SCREEN.cols().saturating_sub(4);
        SCREEN.write_wrapped_scrolled(2, top, width, bottom.saturating_sub(top), text, 0);
        write_footer(&mut SCREEN, "Esc Startup", "Keyboard help");
        flush_screen()
    }
}

fn compose_page() -> usize {
    unsafe {
        ensure_address();
        SCREEN.clear();
        draw_frame(&mut SCREEN, "LodaLiteWeb Browser", "Page");
        write_row(&mut SCREEN, 3, format_args!("URL: {}", address_str()));
        let top = 5usize;
        let bottom = SCREEN.rows().saturating_sub(3);
        let width = SCREEN.cols().saturating_sub(4);
        let height = bottom.saturating_sub(top);
        let text = page_str();
        if text.is_empty() {
            write_left(&mut SCREEN, top, 3, "No page loaded.");
        } else {
            let lines = Screen::line_count(text, width);
            let max_scroll = lines.saturating_sub(height);
            let scroll = PAGE_SCROLL.min(max_scroll);
            PAGE_SCROLL = scroll;
            SCREEN.write_wrapped_scrolled(2, top, width, height, text, scroll);
        }
        let mut right = TextSink::<64>::new();
        let _ = write!(
            right,
            "Text mode   {} cols x {}",
            SCREEN.cols(),
            SCREEN.rows()
        );
        write_footer(&mut SCREEN, "Loaded", right.as_str());
        flush_screen()
    }
}

fn compose_quit() -> usize {
    unsafe {
        SCREEN.clear();
        draw_frame(&mut SCREEN, "LodaLiteWeb Browser", "Closed");
        let row = SCREEN.rows() / 2;
        write_centered(&mut SCREEN, row.saturating_sub(1), "Browser closed.");
        write_centered(&mut SCREEN, row + 1, "Press Enter to restart.");
        write_footer(&mut SCREEN, "Closed", "Quit");
        flush_screen()
    }
}

fn compose_viewer() -> usize {
    unsafe {
        let count = SCENARIO.views.len().min(MAX_VIEWS);
        if count == 0 {
            SCREEN.clear();
            write_row(&mut SCREEN, 0, format_args!("LodaLiteWeb — browser TTY"));
            write_row(&mut SCREEN, 1, format_args!("no views configured"));
            return flush_screen();
        }

        let selected = SELECTED_VIEW.min(count - 1);
        SELECTED_VIEW = selected;
        let Some((state, text, _matched_here)) = prepare_view(selected as u32) else {
            return 0;
        };
        let view = &SCENARIO.views[selected];
        let rate = TIMEBASE;
        let tick = view_tick(selected as u32).unwrap_or(0);
        let elapsed = view_elapsed_ms(selected as u32).unwrap_or(0);
        let matched = MATCHED;
        let run_complete = RUN_COMPLETE;
        let status = if !run_complete {
            "READY"
        } else if matched == count as u32 {
            "VERIFIED"
        } else {
            "DIFFERENCES"
        };

        SCREEN.clear();
        write_row(&mut SCREEN, 0, format_args!("LodaLiteWeb — browser TTY"));
        write_row(
            &mut SCREEN,
            1,
            format_args!(
                "status: {status}   rate: {} Hz   clock: {}   elapsed: {} ms",
                rate.ticks_per_second,
                CLOCK.tick,
                CLOCK.elapsed_ms(rate)
            ),
        );
        write_row(
            &mut SCREEN,
            2,
            format_args!(
                "views: {}/{} exact   view: {}/{} ({})",
                matched,
                count,
                selected + 1,
                count,
                view.name
            ),
        );
        write_row(
            &mut SCREEN,
            3,
            format_args!(
                "scheduled: {} ms   tick: {}   elapsed: {} ms   phase: {}",
                view.at_ms,
                tick,
                elapsed,
                phase_name(state.phase)
            ),
        );
        write_row(
            &mut SCREEN,
            4,
            format_args!("[R]run [X]reset [A/D]view [W/S]scroll [1-4]rate  |  downloads: buttons"),
        );

        let body_top = 5usize;
        let body_width = SCREEN.cols().saturating_sub(4);
        let body_rows = SCREEN.rows().saturating_sub(body_top + 1);
        let lines = Screen::line_count(text, body_width);
        let max_scroll = lines.saturating_sub(body_rows);
        let scroll = SCROLL.min(max_scroll);
        SCROLL = scroll;
        SCREEN.write_wrapped_scrolled(2, body_top, body_width, body_rows, text, scroll);

        let match_label = if !run_complete {
            "pending"
        } else if MATCHES[selected] {
            "exact"
        } else {
            "diff"
        };
        write_row(
            &mut SCREEN,
            SCREEN.rows().saturating_sub(1),
            format_args!(
                "scroll {}/{}   lines {}   match {}",
                scroll, max_scroll, lines, match_label
            ),
        );

        flush_screen()
    }
}

fn flush_screen() -> usize {
    unsafe {
        SCREEN_TEXT.clear();
        let _ = SCREEN.write_flattened(&mut SCREEN_TEXT);
        SCREEN_TEXT.len()
    }
}

fn mode_name() -> &'static str {
    unsafe {
        match MODE {
            BrowserMode::Startup => "startup",
            BrowserMode::Viewer => "viewer",
            BrowserMode::Help => "help",
            BrowserMode::Page => "page",
            BrowserMode::Quit => "quit",
        }
    }
}

fn render_meta() -> usize {
    unsafe {
        META_TEXT.clear();
        let metadata = Metadata {
            mode: mode_name(),
            url: address_str(),
            title: "LodaLiteWeb Browser",
            loading: LOADING,
            history_index: 0,
            history_len: 1,
            cols: SCREEN.cols(),
            rows: SCREEN.rows(),
            scroll: if MODE == BrowserMode::Page {
                PAGE_SCROLL
            } else {
                SCROLL
            },
            focus: "none",
            ready_state: if LOADING { "loading" } else { "complete" },
            pending_requests: 0,
            completed_requests: NETWORK_LOG.len() as u32,
            failed_requests: 0,
            timebase_hz: TIMEBASE.ticks_per_second,
            tick: CLOCK.tick,
            engine_state: ENGINE.state.as_str(),
            heap_used: HEAP.total_used(),
            gc_phase: GC.phase.as_str(),
        };
        let _ = write_metadata(&mut META_TEXT, &metadata);
        META_TEXT.len()
    }
}

fn render_event_log() -> usize {
    unsafe {
        EVENT_TEXT.clear();
        let _ = EVENT_LOG.write_text(&mut EVENT_TEXT);
        EVENT_TEXT.len()
    }
}

fn render_console_log() -> usize {
    unsafe {
        CONSOLE_TEXT.clear();
        let _ = CONSOLE_LOG.write_text(&mut CONSOLE_TEXT);
        CONSOLE_TEXT.len()
    }
}

fn render_network_log() -> usize {
    unsafe {
        NETWORK_TEXT.clear();
        let _ = NETWORK_LOG.write_text(&mut NETWORK_TEXT);
        NETWORK_TEXT.len()
    }
}

fn render_storage() -> usize {
    unsafe {
        STORAGE_TEXT.clear();
        let _ = STORAGE.write_text(&mut STORAGE_TEXT, CLOCK.tick);
        STORAGE_TEXT.len()
    }
}

fn render_heap() -> usize {
    unsafe {
        HEAP_TEXT.clear();
        let _ = HEAP.write_text(&mut HEAP_TEXT);
        HEAP_TEXT.len()
    }
}

fn render_gc() -> usize {
    unsafe {
        GC_TEXT.clear();
        let _ = GC.write_text(&mut GC_TEXT);
        GC_TEXT.len()
    }
}

fn render_engine() -> usize {
    unsafe {
        ENGINE_TEXT.clear();
        let _ = ENGINE.write_text(&mut ENGINE_TEXT);
        ENGINE_TEXT.len()
    }
}

fn compose_screen() -> usize {
    match unsafe { MODE } {
        BrowserMode::Startup => compose_startup(),
        BrowserMode::Viewer => compose_viewer(),
        BrowserMode::Help => compose_help(),
        BrowserMode::Page => compose_page(),
        BrowserMode::Quit => compose_quit(),
    }
}

fn memory_bytes() -> usize {
    #[cfg(target_arch = "wasm32")]
    {
        core::arch::wasm32::memory_size(0) * 65_536
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0
    }
}

fn phase_name(phase: Phase) -> &'static str {
    match phase {
        Phase::Idle => "idle",
        Phase::Login => "login",
        Phase::Dashboard => "dashboard",
        Phase::JobDetail => "job detail",
    }
}

#[no_mangle]
pub extern "C" fn lod_abi_version() -> u32 {
    CONTRACT.abi
}

fn build_manifest() -> usize {
    unsafe {
        MANIFEST_TEXT.clear();
        let _ = write_manifest(&mut MANIFEST_TEXT, &PROVENANCE);
        let _ = writeln!(MANIFEST_TEXT, "buffer|meta|{}", META_CAPACITY);
        let _ = writeln!(
            MANIFEST_TEXT,
            "buffer|event|{}|{}",
            EVENT_CAPACITY, EVENT_TEXT_CAPACITY
        );
        let _ = writeln!(
            MANIFEST_TEXT,
            "buffer|console|{}|{}",
            CONSOLE_CAPACITY, CONSOLE_TEXT_CAPACITY
        );
        let _ = writeln!(
            MANIFEST_TEXT,
            "buffer|network|{}|{}",
            NETWORK_CAPACITY, NETWORK_TEXT_CAPACITY
        );
        let _ = writeln!(
            MANIFEST_TEXT,
            "buffer|storage|{}|{}",
            STORAGE_CAPACITY, STORAGE_TEXT_CAPACITY
        );
        let _ = writeln!(MANIFEST_TEXT, "buffer|heap|5|{}", HEAP.total_capacity());
        let _ = writeln!(MANIFEST_TEXT, "buffer|gc|{}", GC_TEXT_CAPACITY);
        let _ = writeln!(MANIFEST_TEXT, "buffer|engine|{}", ENGINE_TEXT_CAPACITY);
        MANIFEST_TEXT.len()
    }
}

fn build_manual() -> usize {
    unsafe {
        MANUAL_TEXT.clear();
        let _ = write_manual(&mut MANUAL_TEXT, &PROVENANCE);
        MANUAL_TEXT.len()
    }
}

#[no_mangle]
pub extern "C" fn lod_manual_render() -> usize {
    build_manual()
}

#[no_mangle]
pub extern "C" fn lod_manual_ptr() -> *const u8 {
    if unsafe { MANUAL_TEXT.len() } == 0 {
        let _ = build_manual();
    }
    unsafe { MANUAL_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_manual_len() -> usize {
    if unsafe { MANUAL_TEXT.len() } == 0 {
        let _ = build_manual();
    }
    unsafe { MANUAL_TEXT.len() }
}

fn build_help() -> usize {
    unsafe {
        HELP_TEXT.clear();
        let _ = write_help(&mut HELP_TEXT, &PROVENANCE);
        HELP_TEXT.len()
    }
}

#[no_mangle]
pub extern "C" fn lod_help_render() -> usize {
    build_help()
}

#[no_mangle]
pub extern "C" fn lod_help_ptr() -> *const u8 {
    if unsafe { HELP_TEXT.len() } == 0 {
        let _ = build_help();
    }
    unsafe { HELP_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_help_len() -> usize {
    if unsafe { HELP_TEXT.len() } == 0 {
        let _ = build_help();
    }
    unsafe { HELP_TEXT.len() }
}

#[no_mangle]
pub extern "C" fn lod_manifest_render() -> usize {
    build_manifest()
}

#[no_mangle]
pub extern "C" fn lod_manifest_ptr() -> *const u8 {
    if unsafe { MANIFEST_TEXT.len() } == 0 {
        let _ = build_manifest();
    }
    unsafe { MANIFEST_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_manifest_len() -> usize {
    if unsafe { MANIFEST_TEXT.len() } == 0 {
        let _ = build_manifest();
    }
    unsafe { MANIFEST_TEXT.len() }
}

#[no_mangle]
pub extern "C" fn lod_reset() {
    reset();
    unsafe {
        MATCHED = 0;
        MATCHES = [false; MAX_VIEWS];
        SELECTED_VIEW = 0;
        SCROLL = 0;
        RUN_COMPLETE = false;
        REPORT.clear();
        MODE = BrowserMode::Startup;
        EDITING = false;
        ensure_address();
    }
}

#[no_mangle]
pub extern "C" fn lod_step(kind: u32, arg: u32) -> u32 {
    let event = match kind {
        1 => Event::ShowLogin,
        2 => match arg {
            1 => Event::Login(Role::Admin),
            2 => Event::Login(Role::Technician),
            3 => Event::Login(Role::Customer),
            _ => return 0xffff_ffff,
        },
        3 => Event::ShowDashboard,
        4 => Event::ShowJob(arg),
        _ => return 0xffff_ffff,
    };
    phase_id(ensure_machine().step(event))
}

#[no_mangle]
pub extern "C" fn lod_render() -> i32 {
    unsafe {
        OUTPUT.clear();
        match machine().render(&mut OUTPUT) {
            Ok(()) => OUTPUT.len() as i32,
            Err(_) => -1,
        }
    }
}

#[no_mangle]
pub extern "C" fn lod_output_ptr() -> *const u8 {
    unsafe { OUTPUT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_output_len() -> usize {
    unsafe { OUTPUT.len() }
}

#[no_mangle]
pub extern "C" fn lod_view_count() -> u32 {
    SCENARIO.views.len() as u32
}

#[no_mangle]
pub extern "C" fn lod_view_name_ptr(index: u32) -> *const u8 {
    match SCENARIO.views.get(index as usize) {
        Some(view) => view.name.as_ptr(),
        None => core::ptr::null(),
    }
}

#[no_mangle]
pub extern "C" fn lod_view_name_len(index: u32) -> usize {
    SCENARIO
        .views
        .get(index as usize)
        .map(|view| view.name.len())
        .unwrap_or(0)
}

/// Reset the machine, replay one view's events, and render it.
///
/// Also updates that view's golden-match flag. Returns the output length, or
/// `-1` for an invalid index.
#[no_mangle]
pub extern "C" fn lod_render_view(index: u32) -> i32 {
    let Some((_state, text, matched)) = prepare_view(index) else {
        return -1;
    };
    unsafe {
        if (index as usize) < MATCHES.len() {
            MATCHES[index as usize] = matched;
        }
    }
    text.len() as i32
}

/// Render every view, compare against the embedded goldens, and build the
/// Markdown report. Returns the number of exact matches.
#[no_mangle]
pub extern "C" fn lod_run_all() -> u32 {
    let count = SCENARIO.views.len().min(MAX_VIEWS);
    let mut matched = 0u32;

    // First pass: determine matches.
    for index in 0..count {
        if let Some((_state, _text, is_match)) = prepare_view(index as u32) {
            if is_match {
                matched += 1;
            }
            unsafe {
                MATCHES[index] = is_match;
            }
        }
    }

    unsafe {
        MATCHED = matched;
        let _ = build_report(count, matched);
    }
    matched
}

fn build_report(count: usize, matched: u32) -> fmt::Result {
    unsafe {
        REPORT.clear();
        writeln!(REPORT, "# LodaLiteWeb browser demo")?;
        writeln!(REPORT)?;
        writeln!(REPORT, "- Host: JavaScript")?;
        writeln!(REPORT, "- Rust ABI: `{}`", lod_abi_version())?;
        writeln!(REPORT, "- Timebase: `{} Hz`", TIMEBASE.ticks_per_second)?;
        writeln!(
            REPORT,
            "- Views: `{}/{}` exact golden matches",
            matched, count
        )?;
        writeln!(REPORT, "- Guest linear memory: `{}` bytes", memory_bytes())?;
        writeln!(REPORT)?;
    }

    // Second pass: render each view again and append it to the report.
    for index in 0..count {
        let Some((state, text, is_match)) = prepare_view(index as u32) else {
            continue;
        };
        let view = SCENARIO.views.get(index);
        let name = view.map(|view| view.name).unwrap_or("unknown");
        let scheduled_ms = view.map(|view| view.at_ms).unwrap_or(0);
        let tick = view_tick(index as u32).unwrap_or(0);
        let elapsed_ms = view_elapsed_ms(index as u32).unwrap_or(0);
        let status = if is_match { "exact" } else { "DIFF" };
        unsafe {
            writeln!(REPORT, "## {name} ({status})")?;
            writeln!(REPORT)?;
            writeln!(
                REPORT,
                "scheduled_ms=`{scheduled_ms}` tick=`{tick}` elapsed_ms=`{elapsed_ms}`"
            )?;
            writeln!(
                REPORT,
                "phase=`{}` transitions=`{}` user=`{}` job=`{}`",
                phase_name(state.phase),
                state.transitions,
                state.user.map(|user| user.id).unwrap_or(0),
                state.job.map(|job| job.id).unwrap_or(0)
            )?;
            writeln!(REPORT)?;
            writeln!(REPORT, "~~~text")?;
            write!(REPORT, "{}", text.trim_end())?;
            writeln!(REPORT)?;
            writeln!(REPORT, "~~~")?;
            writeln!(REPORT)?;
        }
    }
    Ok(())
}

#[no_mangle]
pub extern "C" fn lod_view_match(index: u32) -> u32 {
    unsafe {
        if (index as usize) < MATCHES.len() && MATCHES[index as usize] {
            1
        } else {
            0
        }
    }
}

#[no_mangle]
pub extern "C" fn lod_matched_count() -> u32 {
    unsafe { MATCHED }
}

#[no_mangle]
pub extern "C" fn lod_report_ptr() -> *const u8 {
    unsafe { REPORT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_report_len() -> usize {
    unsafe { REPORT.len() }
}

#[no_mangle]
pub extern "C" fn lod_set_timebase(ticks_per_second: u32) -> u32 {
    unsafe {
        if CONTRACT.supports_rate(ticks_per_second) {
            TIMEBASE = Timebase::new(ticks_per_second);
        }
        TIMEBASE.ticks_per_second
    }
}

#[no_mangle]
pub extern "C" fn lod_timebase_hz() -> u32 {
    unsafe { TIMEBASE.ticks_per_second }
}

#[no_mangle]
pub extern "C" fn lod_view_scheduled_ms(index: u32) -> u64 {
    SCENARIO
        .views
        .get(index as usize)
        .map(|view| view.at_ms)
        .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn lod_view_tick(index: u32) -> u64 {
    view_tick(index).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn lod_view_elapsed_ms(index: u32) -> u64 {
    view_elapsed_ms(index).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn lod_clock_tick() -> u64 {
    unsafe { CLOCK.tick }
}

#[no_mangle]
pub extern "C" fn lod_elapsed_ms() -> u64 {
    unsafe { CLOCK.elapsed_ms(TIMEBASE) }
}

#[no_mangle]
pub extern "C" fn lod_elapsed_us() -> u64 {
    unsafe { CLOCK.elapsed_us(TIMEBASE) }
}

#[no_mangle]
pub extern "C" fn lod_screen_render() -> usize {
    compose_screen()
}

#[no_mangle]
pub extern "C" fn lod_screen_ptr() -> *const u8 {
    unsafe { SCREEN_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_screen_len() -> usize {
    unsafe { SCREEN_TEXT.len() }
}

#[no_mangle]
pub extern "C" fn lod_screen_rows() -> u32 {
    unsafe { SCREEN.rows() as u32 }
}

#[no_mangle]
pub extern "C" fn lod_screen_cols() -> u32 {
    unsafe { SCREEN.cols() as u32 }
}

#[no_mangle]
pub extern "C" fn lod_selected_view() -> u32 {
    unsafe { SELECTED_VIEW as u32 }
}

#[no_mangle]
pub extern "C" fn lod_scroll() -> u32 {
    unsafe { SCROLL as u32 }
}

fn dispatch(action: u32, arg0: u32, arg1: u32) -> usize {
    match Action::from_u32(action) {
        Some(Action::Run) => {
            let _ = lod_run_all();
            unsafe {
                MODE = BrowserMode::Viewer;
                EDITING = false;
                RUN_COMPLETE = true;
                SELECTED_VIEW = 0;
                SCROLL = 0;
            }
        }
        Some(Action::Open) => unsafe {
            if MODE == BrowserMode::Quit {
                MODE = BrowserMode::Startup;
                EDITING = false;
                ensure_address();
            } else {
                let _ = lod_run_all();
                MODE = BrowserMode::Viewer;
                EDITING = false;
                RUN_COMPLETE = true;
                SELECTED_VIEW = 0;
                SCROLL = 0;
            }
        },
        Some(Action::Reset) => lod_reset(),
        Some(Action::SetTimebase) => {
            let _ = lod_set_timebase(arg0);
            unsafe {
                if MODE == BrowserMode::Viewer && RUN_COMPLETE {
                    let _ = lod_run_all();
                }
            }
        }
        Some(Action::PreviousView) => unsafe {
            if MODE == BrowserMode::Viewer {
                SELECTED_VIEW = SELECTED_VIEW.saturating_sub(1);
                SCROLL = 0;
            }
        },
        Some(Action::NextView) => unsafe {
            if MODE == BrowserMode::Viewer {
                let count = SCENARIO.views.len().min(MAX_VIEWS);
                if SELECTED_VIEW + 1 < count {
                    SELECTED_VIEW += 1;
                }
                SCROLL = 0;
            }
        },
        Some(Action::ScrollUp) => unsafe {
            if MODE == BrowserMode::Viewer {
                SCROLL = SCROLL.saturating_sub(SCREEN.rows().saturating_sub(6));
            } else if MODE == BrowserMode::Page {
                PAGE_SCROLL = PAGE_SCROLL.saturating_sub(SCREEN.rows().saturating_sub(8));
            }
        },
        Some(Action::ScrollDown) => unsafe {
            if MODE == BrowserMode::Viewer {
                SCROLL = SCROLL.saturating_add(SCREEN.rows().saturating_sub(6));
            } else if MODE == BrowserMode::Page {
                PAGE_SCROLL = PAGE_SCROLL.saturating_add(SCREEN.rows().saturating_sub(8));
            }
        },
        Some(Action::ShowHelp) => unsafe {
            MODE = BrowserMode::Help;
            EDITING = false;
        },
        Some(Action::EditAddress) => unsafe {
            MODE = BrowserMode::Startup;
            EDITING = true;
            ADDRESS_LEN = 0;
        },
        Some(Action::Quit) => unsafe {
            MODE = BrowserMode::Quit;
            EDITING = false;
        },
        Some(Action::Startup) => unsafe {
            MODE = BrowserMode::Startup;
            EDITING = false;
            ensure_address();
        },
        Some(Action::SetScreenSize) => unsafe {
            if (MIN_SCREEN_COLS..=MAX_SCREEN_COLS).contains(&(arg0 as usize))
                && (MIN_SCREEN_ROWS..=MAX_SCREEN_ROWS).contains(&(arg1 as usize))
            {
                SCREEN.resize(arg0 as usize, arg1 as usize);
                SCROLL = 0;
            }
        },
        Some(Action::SetDisplayProfile) => unsafe {
            if let Some(profile) = CONTRACT.display_profiles.get(arg0 as usize) {
                SCREEN.resize(profile.cols, profile.rows);
            }
        },
        Some(Action::Back) => unsafe {
            if MODE == BrowserMode::Viewer {
                SELECTED_VIEW = SELECTED_VIEW.saturating_sub(1);
                SCROLL = 0;
            } else {
                MODE = BrowserMode::Startup;
                EDITING = false;
            }
        },
        Some(Action::Forward) => unsafe {
            if MODE == BrowserMode::Viewer {
                let count = SCENARIO.views.len().min(MAX_VIEWS);
                if SELECTED_VIEW + 1 < count {
                    SELECTED_VIEW += 1;
                }
                SCROLL = 0;
            }
        },
        Some(Action::Refresh) => unsafe {
            if MODE == BrowserMode::Viewer {
                let _ = lod_run_all();
                RUN_COMPLETE = true;
            }
        },
        Some(Action::Cancel) => unsafe {
            if EDITING {
                EDITING = false;
                ensure_address();
            } else {
                MODE = BrowserMode::Startup;
                ensure_address();
            }
        },
        None => {}
    }
    compose_screen()
}

/// Apply a semantic UI action, rerender the screen, and return its length.
#[no_mangle]
pub extern "C" fn lod_action(action: u32, arg: u32) -> usize {
    dispatch(action, arg, 0)
}

/// Apply an action with two arguments.
#[no_mangle]
pub extern "C" fn lod_action2(action: u32, arg0: u32, arg1: u32) -> usize {
    dispatch(action, arg0, arg1)
}

#[no_mangle]
pub extern "C" fn lod_set_screen_size(cols: u32, rows: u32) -> u32 {
    let _ = dispatch(Action::SetScreenSize as u32, cols, rows);
    unsafe { (SCREEN.cols() as u32) << 16 | SCREEN.rows() as u32 }
}

#[no_mangle]
pub extern "C" fn lod_text_input(ch: u32) -> usize {
    unsafe {
        if EDITING && (32..=126).contains(&ch) && ADDRESS_LEN < ADDRESS.len() {
            ADDRESS[ADDRESS_LEN] = ch as u8;
            ADDRESS_LEN += 1;
        }
    }
    compose_screen()
}

#[no_mangle]
pub extern "C" fn lod_text_backspace() -> usize {
    unsafe {
        if EDITING && ADDRESS_LEN > 0 {
            ADDRESS_LEN -= 1;
        }
    }
    compose_screen()
}

#[no_mangle]
pub extern "C" fn lod_editing() -> u32 {
    unsafe {
        if EDITING {
            1
        } else {
            0
        }
    }
}

#[no_mangle]
pub extern "C" fn lod_address_input_ptr() -> *mut u8 {
    unsafe { ADDRESS.as_mut_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_address_input_capacity() -> usize {
    unsafe { ADDRESS.len() }
}

#[no_mangle]
pub extern "C" fn lod_set_address(len: usize) -> usize {
    unsafe {
        ADDRESS_LEN = len.min(ADDRESS.len());
        EDITING = false;
        EVENT_LOG.push(
            CLOCK.tick,
            EventKind::NavigationStart,
            "browser",
            0,
            ADDRESS_LEN as u32,
        );
    }
    compose_screen()
}

#[no_mangle]
pub extern "C" fn lod_address_len() -> usize {
    unsafe { ADDRESS_LEN }
}

#[no_mangle]
pub extern "C" fn lod_browser_mode() -> u32 {
    unsafe {
        match MODE {
            BrowserMode::Startup => 0,
            BrowserMode::Viewer => 1,
            BrowserMode::Help => 2,
            BrowserMode::Page => 3,
            BrowserMode::Quit => 4,
        }
    }
}

#[no_mangle]
pub extern "C" fn lod_page_input_ptr() -> *mut u8 {
    unsafe { PAGE_BYTES.as_mut_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_page_input_capacity() -> usize {
    PAGE_CAPACITY
}

#[no_mangle]
pub extern "C" fn lod_set_page(len: usize) -> usize {
    unsafe {
        let len = len.min(PAGE_CAPACITY);
        if PAGE_ALLOC > 0 {
            HEAP.free(HeapRegion::External, PAGE_ALLOC);
        }
        PAGE_ALLOC = len as u64;
        if len > 0 && !HEAP.alloc(HeapRegion::External, PAGE_ALLOC) {
            CONSOLE_LOG.push(
                CLOCK.tick,
                ConsoleLevel::Error,
                "heap",
                "page allocation exceeded external heap",
            );
            EVENT_LOG.push(CLOCK.tick, EventKind::ScriptError, "heap", 0, len as u32);
        }
        PAGE_LEN = len;
        PAGE_SCROLL = 0;
        MODE = BrowserMode::Page;
        EDITING = false;
        LOADING = false;
        EVENT_LOG.push(
            CLOCK.tick,
            EventKind::NavigationComplete,
            "browser",
            0,
            len as u32,
        );
    }
    compose_screen()
}

#[no_mangle]
pub extern "C" fn lod_meta_render() -> usize {
    render_meta()
}

#[no_mangle]
pub extern "C" fn lod_meta_ptr() -> *const u8 {
    unsafe { META_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_meta_len() -> usize {
    render_meta()
}

#[no_mangle]
pub extern "C" fn lod_event_render() -> usize {
    render_event_log()
}

#[no_mangle]
pub extern "C" fn lod_event_ptr() -> *const u8 {
    unsafe { EVENT_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_event_len() -> usize {
    render_event_log()
}

#[no_mangle]
pub extern "C" fn lod_event_dropped() -> u32 {
    unsafe { EVENT_LOG.dropped() }
}

#[no_mangle]
pub extern "C" fn lod_console_render() -> usize {
    render_console_log()
}

#[no_mangle]
pub extern "C" fn lod_console_ptr() -> *const u8 {
    unsafe { CONSOLE_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_console_len() -> usize {
    render_console_log()
}

#[no_mangle]
pub extern "C" fn lod_console_dropped() -> u32 {
    unsafe { CONSOLE_LOG.dropped() }
}

#[no_mangle]
pub extern "C" fn lod_console_input_ptr() -> *mut u8 {
    unsafe { CONSOLE_INPUT.as_mut_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_console_input_capacity() -> usize {
    CONSOLE_INPUT_CAPACITY
}

#[no_mangle]
pub extern "C" fn lod_console_add(level: u32, len: usize) -> usize {
    unsafe {
        let len = len.min(CONSOLE_INPUT_CAPACITY);
        let message = core::str::from_utf8(&CONSOLE_INPUT[..len]).unwrap_or("");
        let level = match level {
            0 => ConsoleLevel::Debug,
            1 => ConsoleLevel::Info,
            3 => ConsoleLevel::Warn,
            4 => ConsoleLevel::Error,
            5 => ConsoleLevel::Assert,
            6 => ConsoleLevel::Uncaught,
            _ => ConsoleLevel::Log,
        };
        CONSOLE_LOG.push(CLOCK.tick, level, "host", message);
        render_console_log()
    }
}

#[no_mangle]
pub extern "C" fn lod_network_begin(method: u32, start_tick: u64) -> u32 {
    unsafe {
        let id = NETWORK_LOG.begin();
        EVENT_LOG.push(start_tick, EventKind::RequestStart, "network", id, method);
        id
    }
}

#[no_mangle]
pub extern "C" fn lod_network_end(id: u32, status: u16, bytes: u32, end_tick: u64) -> usize {
    unsafe {
        let method = "GET";
        let url = address_str();
        NETWORK_LOG.push(id, method, url, status, bytes, CLOCK.tick, end_tick, "");
        EVENT_LOG.push(
            end_tick,
            EventKind::RequestEnd,
            "network",
            id,
            status as u32,
        );
        render_network_log()
    }
}

#[no_mangle]
pub extern "C" fn lod_network_render() -> usize {
    render_network_log()
}

#[no_mangle]
pub extern "C" fn lod_network_ptr() -> *const u8 {
    unsafe { NETWORK_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_network_len() -> usize {
    render_network_log()
}

#[no_mangle]
pub extern "C" fn lod_network_dropped() -> u32 {
    unsafe { NETWORK_LOG.dropped() }
}

#[no_mangle]
pub extern "C" fn lod_storage_input_ptr() -> *mut u8 {
    unsafe { STORAGE_INPUT.as_mut_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_storage_input_capacity() -> usize {
    STORAGE_INPUT_CAPACITY
}

#[no_mangle]
pub extern "C" fn lod_storage_result_ptr() -> *const u8 {
    unsafe { STORAGE_RESULT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_storage_result_len() -> usize {
    unsafe { STORAGE_RESULT.len() }
}

fn storage_kind(kind: u32) -> StorageKind {
    match kind {
        0 => StorageKind::Cookie,
        1 => StorageKind::Local,
        2 => StorageKind::Session,
        _ => StorageKind::Cache,
    }
}

fn storage_parts(len: usize) -> (&'static str, &'static str, &'static str) {
    unsafe {
        let len = len.min(STORAGE_INPUT_CAPACITY);
        let bytes = &STORAGE_INPUT[..len];
        let mut parts = bytes.split(|byte| *byte == 0);
        let origin = core::str::from_utf8(parts.next().unwrap_or(&[])).unwrap_or("");
        let key = core::str::from_utf8(parts.next().unwrap_or(&[])).unwrap_or("");
        let value = core::str::from_utf8(parts.next().unwrap_or(&[])).unwrap_or("");
        (origin, key, value)
    }
}

#[no_mangle]
pub extern "C" fn lod_storage_set(kind: u32, expires_tick: u64, len: usize) -> usize {
    unsafe {
        let (origin, key, value) = storage_parts(len);
        let ok = STORAGE.set(
            origin,
            storage_kind(kind),
            key,
            value,
            CLOCK.tick,
            if expires_tick == 0 {
                None
            } else {
                Some(expires_tick)
            },
        );
        EVENT_LOG.push(
            CLOCK.tick,
            EventKind::StorageWrite,
            "storage",
            0,
            if ok { 1 } else { 0 },
        );
        render_storage()
    }
}

#[no_mangle]
pub extern "C" fn lod_storage_get(kind: u32, len: usize) -> usize {
    unsafe {
        let (origin, key, _) = storage_parts(len);
        let value = STORAGE
            .get(origin, storage_kind(kind), key, CLOCK.tick)
            .unwrap_or("");
        STORAGE_RESULT.clear();
        let _ = STORAGE_RESULT.write_str(value);
        STORAGE_RESULT.len()
    }
}

#[no_mangle]
pub extern "C" fn lod_storage_delete(kind: u32, len: usize) -> u32 {
    unsafe {
        let (origin, key, _) = storage_parts(len);
        if STORAGE.delete(origin, storage_kind(kind), key) {
            EVENT_LOG.push(CLOCK.tick, EventKind::StorageVisible, "storage", 0, 1);
            1
        } else {
            0
        }
    }
}

#[no_mangle]
pub extern "C" fn lod_storage_clear_session() {
    unsafe {
        STORAGE.clear_session();
    }
}

#[no_mangle]
pub extern "C" fn lod_storage_render() -> usize {
    render_storage()
}

#[no_mangle]
pub extern "C" fn lod_storage_ptr() -> *const u8 {
    unsafe { STORAGE_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_storage_len() -> usize {
    render_storage()
}

#[no_mangle]
pub extern "C" fn lod_storage_count() -> u32 {
    unsafe { STORAGE.len() as u32 }
}

#[no_mangle]
pub extern "C" fn lod_heap_render() -> usize {
    render_heap()
}

#[no_mangle]
pub extern "C" fn lod_heap_ptr() -> *const u8 {
    unsafe { HEAP_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_heap_len() -> usize {
    render_heap()
}

#[no_mangle]
pub extern "C" fn lod_heap_capacity() -> u64 {
    unsafe { HEAP.total_capacity() }
}

#[no_mangle]
pub extern "C" fn lod_heap_used() -> u64 {
    unsafe { HEAP.total_used() }
}

#[no_mangle]
pub extern "C" fn lod_heap_oom_count() -> u32 {
    unsafe { HEAP.oom_count() }
}

#[no_mangle]
pub extern "C" fn lod_gc_render() -> usize {
    render_gc()
}

#[no_mangle]
pub extern "C" fn lod_gc_ptr() -> *const u8 {
    unsafe { GC_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_gc_len() -> usize {
    render_gc()
}

#[no_mangle]
pub extern "C" fn lod_engine_render() -> usize {
    render_engine()
}

#[no_mangle]
pub extern "C" fn lod_engine_ptr() -> *const u8 {
    unsafe { ENGINE_TEXT.as_str().as_ptr() }
}

#[no_mangle]
pub extern "C" fn lod_engine_len() -> usize {
    render_engine()
}

#[no_mangle]
pub extern "C" fn lod_engine_event(event: u32) -> u32 {
    unsafe {
        let event = match event {
            0 => EngineEvent::CompileScript,
            1 => EngineEvent::RunScript,
            2 => EngineEvent::CallFunction,
            3 => EngineEvent::EnqueueTask,
            4 => EngineEvent::DrainMicrotasks,
            5 => EngineEvent::Optimize,
            6 => EngineEvent::Deopt,
            7 => EngineEvent::RequestGc,
            8 => EngineEvent::Exception,
            9 => EngineEvent::Complete,
            _ => EngineEvent::Terminate,
        };
        let state = ENGINE.apply(event);
        EVENT_LOG.push(
            CLOCK.tick,
            EventKind::EngineTransition,
            "engine",
            0,
            state as u32,
        );
        state as u32
    }
}

#[no_mangle]
pub extern "C" fn lod_gc_begin() -> u32 {
    unsafe {
        GC.begin(HEAP.total_used());
        EVENT_LOG.push(CLOCK.tick, EventKind::GcStart, "gc", 0, GC.cycle);
        GC.phase as u32
    }
}

#[no_mangle]
pub extern "C" fn lod_gc_step() -> u32 {
    unsafe {
        let phase = GC.advance();
        if phase == lodalite_web::GcPhase::Idle {
            GC.finish(HEAP.total_used());
            EVENT_LOG.push(CLOCK.tick, EventKind::GcEnd, "gc", 0, GC.cycle);
        }
        phase as u32
    }
}

#[no_mangle]
pub extern "C" fn lod_set_loading(flag: u32) {
    unsafe {
        LOADING = flag != 0;
    }
}

#[no_mangle]
pub extern "C" fn lod_phase() -> u32 {
    unsafe {
        MACHINE
            .as_ref()
            .map(|machine| phase_id(machine.state().phase))
            .unwrap_or(0)
    }
}

#[no_mangle]
pub extern "C" fn lod_transitions() -> u32 {
    unsafe {
        MACHINE
            .as_ref()
            .map(|machine| machine.state().transitions)
            .unwrap_or(0)
    }
}

#[no_mangle]
pub extern "C" fn lod_user_id() -> u32 {
    unsafe {
        MACHINE
            .as_ref()
            .and_then(|machine| machine.state().user.map(|user| user.id))
            .unwrap_or(0)
    }
}

#[no_mangle]
pub extern "C" fn lod_job_id() -> u32 {
    unsafe {
        MACHINE
            .as_ref()
            .and_then(|machine| machine.state().job.map(|job| job.id))
            .unwrap_or(0)
    }
}

#[no_mangle]
pub extern "C" fn lod_detail_job_id() -> u32 {
    unsafe {
        MACHINE
            .as_ref()
            .and_then(|machine| machine.state().detail.map(|detail| detail.job_id))
            .unwrap_or(0)
    }
}
