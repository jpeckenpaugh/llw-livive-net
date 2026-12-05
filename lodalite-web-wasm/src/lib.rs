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
    write_help, write_manifest, write_manual, Action, Clock, Event, Machine, Phase, Provenance,
    Role, Screen, State, TextSink, Timebase, CONTRACT, SCENARIO, SCREEN_COLS, SCREEN_ROWS,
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
const SCREEN_TEXT_CAPACITY: usize = (SCREEN_COLS + 1) * SCREEN_ROWS + 1;
const MANIFEST_CAPACITY: usize = 2048;
const MANUAL_CAPACITY: usize = 8192;
const HELP_CAPACITY: usize = 4096;
const BODY_TOP: usize = 5;
const BODY_X: usize = 2;
const BODY_WIDTH: usize = SCREEN_COLS - 4;
const BODY_ROWS: usize = SCREEN_ROWS - BODY_TOP - 1;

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
static mut SELECTED_VIEW: usize = 0;
static mut SCROLL: usize = 0;
static mut RUN_COMPLETE: bool = false;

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

fn compose_screen() -> usize {
    unsafe {
        let count = SCENARIO.views.len().min(MAX_VIEWS);
        if count == 0 {
            SCREEN.clear();
            write_row(&mut SCREEN, 0, format_args!("LodaLiteWeb — browser TTY"));
            write_row(&mut SCREEN, 1, format_args!("no views configured"));
            SCREEN_TEXT.clear();
            let _ = SCREEN.write_flattened(&mut SCREEN_TEXT);
            return SCREEN_TEXT.len();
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
            format_args!("[R]run [X]reset [A/D]view [W/S]scroll [1-4]rate [Q]screen [E]report [M]manual [H]help"),
        );

        let lines = Screen::line_count(text, BODY_WIDTH);
        let max_scroll = lines.saturating_sub(BODY_ROWS);
        let scroll = SCROLL.min(max_scroll);
        SCROLL = scroll;
        SCREEN.write_wrapped_scrolled(BODY_X, BODY_TOP, BODY_WIDTH, BODY_ROWS, text, scroll);

        let match_label = if !run_complete {
            "pending"
        } else if MATCHES[selected] {
            "exact"
        } else {
            "diff"
        };
        write_row(
            &mut SCREEN,
            SCREEN_ROWS - 1,
            format_args!(
                "scroll {}/{}   lines {}   match {}",
                scroll, max_scroll, lines, match_label
            ),
        );

        SCREEN_TEXT.clear();
        let _ = SCREEN.write_flattened(&mut SCREEN_TEXT);
        SCREEN_TEXT.len()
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
    SCREEN_ROWS as u32
}

#[no_mangle]
pub extern "C" fn lod_screen_cols() -> u32 {
    SCREEN_COLS as u32
}

#[no_mangle]
pub extern "C" fn lod_selected_view() -> u32 {
    unsafe { SELECTED_VIEW as u32 }
}

#[no_mangle]
pub extern "C" fn lod_scroll() -> u32 {
    unsafe { SCROLL as u32 }
}

/// Apply a semantic UI action, rerender the screen, and return its length.
///
/// Actions:
///   0 run, 1 reset, 2 set timebase (arg = Hz), 3 previous view,
///   4 next view, 5 scroll up, 6 scroll down.
#[no_mangle]
pub extern "C" fn lod_action(action: u32, arg: u32) -> usize {
    match Action::from_u32(action) {
        Some(Action::Run) => {
            let _ = lod_run_all();
            unsafe {
                RUN_COMPLETE = true;
                SELECTED_VIEW = 0;
                SCROLL = 0;
            }
        }
        Some(Action::Reset) => lod_reset(),
        Some(Action::SetTimebase) => {
            let _ = lod_set_timebase(arg);
            unsafe {
                if RUN_COMPLETE {
                    let _ = lod_run_all();
                }
            }
        }
        Some(Action::PreviousView) => unsafe {
            SELECTED_VIEW = SELECTED_VIEW.saturating_sub(1);
            SCROLL = 0;
        },
        Some(Action::NextView) => unsafe {
            let count = SCENARIO.views.len().min(MAX_VIEWS);
            if SELECTED_VIEW + 1 < count {
                SELECTED_VIEW += 1;
            }
            SCROLL = 0;
        },
        Some(Action::ScrollUp) => unsafe {
            SCROLL = SCROLL.saturating_sub(BODY_ROWS);
        },
        Some(Action::ScrollDown) => unsafe {
            SCROLL = SCROLL.saturating_add(BODY_ROWS);
        },
        None => {}
    }
    compose_screen()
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
