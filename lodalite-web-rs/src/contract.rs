//! Self-describing machine contract.
//!
//! The contract is static data derived from the same action declarations used
//! for dispatch. Hosts query it to learn the machine's inputs, rates, outputs,
//! and states without duplicating application constants.

use core::fmt;

use crate::policy::{
    ClockRef, ConsistencyMode, ExecutionMode, ExecutionPolicy, OnExceeded, PacingMode,
    RateLimitAlgorithm, RateLimitPolicy, TimingPolicy, WaitPolicy,
};

/// Build and source provenance for the artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provenance {
    /// Provenance schema version.
    pub schema: u32,
    /// Crate name.
    pub crate_name: &'static str,
    /// Crate version.
    pub crate_version: &'static str,
    /// License.
    pub license: &'static str,
    /// Repository URL.
    pub repository: &'static str,
    /// Source commit hash.
    pub source_commit: &'static str,
    /// Source tree hash.
    pub source_tree: &'static str,
    /// Whether the source tree was dirty.
    pub source_dirty: &'static str,
    /// Source identity hash.
    pub source_hash: &'static str,
    /// Rustc release.
    pub rustc_version: &'static str,
    /// Rustc commit hash.
    pub rustc_commit: &'static str,
    /// Rustc host triple.
    pub rustc_host: &'static str,
    /// Cargo version.
    pub cargo_version: &'static str,
    /// Compilation target.
    pub target: &'static str,
    /// Cargo profile.
    pub profile: &'static str,
    /// Optimization level.
    pub opt_level: &'static str,
    /// Enabled features.
    pub features: &'static str,
    /// Build timestamp in Unix seconds.
    pub built_at_unix: &'static str,
    /// Build identity hash.
    pub build_id: &'static str,
}

/// Screen dimensions announced by the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenSpec {
    /// Character columns.
    pub cols: usize,
    /// Character rows.
    pub rows: usize,
}

/// A logical clock rate the machine accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateSpec {
    /// Ticks per second.
    pub hz: u32,
    /// Display label.
    pub label: &'static str,
    /// Optional host key.
    pub key: &'static str,
}

/// How a host should present an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlKind {
    /// Push button.
    Button,
    /// Select / dropdown.
    Select,
    /// Not exposed as a control.
    Hidden,
}

impl ControlKind {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Select => "select",
            Self::Hidden => "hidden",
        }
    }
}

/// Visual emphasis for an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleKind {
    /// Primary action.
    Primary,
    /// Secondary action.
    Secondary,
}

impl StyleKind {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
        }
    }
}

/// Argument kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgKind {
    /// Unsigned integer.
    U32,
    /// A value from the announced rate list.
    Rate,
}

impl ArgKind {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::U32 => "u32",
            Self::Rate => "rate",
        }
    }
}

/// Allowed argument domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    /// No argument.
    None,
    /// One of the announced rates.
    Rates,
    /// Inclusive integer range.
    IntRange(i64, i64),
}

impl Domain {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Rates => "rates",
            Self::IntRange(_, _) => "int_range",
        }
    }
}

/// One action argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArgSpec {
    /// Argument name.
    pub name: &'static str,
    /// Argument kind.
    pub kind: ArgKind,
    /// Allowed domain.
    pub domain: Domain,
    /// Whether the argument is required.
    pub required: bool,
}

/// One input action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionSpec {
    /// Stable numeric id.
    pub id: u32,
    /// Stable programmatic name.
    pub name: &'static str,
    /// Display label.
    pub label: &'static str,
    /// Optional host key.
    pub key: &'static str,
    /// Control type.
    pub control: ControlKind,
    /// Visual style.
    pub style: StyleKind,
    /// Accepted arguments.
    pub args: &'static [ArgSpec],
}

/// One output artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputSpec {
    /// Stable output id.
    pub id: &'static str,
    /// Suggested filename.
    pub filename: &'static str,
    /// Source kind understood by the host.
    pub source: &'static str,
    /// Optional host key.
    pub key: &'static str,
}

/// Navigation item behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavKind {
    /// Direct action button.
    Button,
    /// Menu opened by the host.
    Menu,
    /// Host-side devtools toggle.
    Devtools,
}

impl NavKind {
    /// Manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Menu => "menu",
            Self::Devtools => "devtools",
        }
    }
}

/// One navigation-bar item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavSpec {
    /// Display label (icon or text).
    pub label: &'static str,
    /// Accessible title.
    pub title: &'static str,
    /// Navigation kind.
    pub kind: NavKind,
    /// Action id for button items; zero for menus.
    pub action: u32,
    /// Menu source for menu items: favorites, display, or empty.
    pub menu: &'static str,
}

/// One display profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayProfile {
    /// Profile id.
    pub id: &'static str,
    /// Display label.
    pub label: &'static str,
    /// Character columns.
    pub cols: usize,
    /// Character rows.
    pub rows: usize,
    /// Orientation label.
    pub orientation: &'static str,
}

/// One browser favorite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FavoriteSpec {
    /// Display label.
    pub label: &'static str,
    /// Target URL.
    pub url: &'static str,
}

/// One observable machine state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateSpec {
    /// Stable numeric id.
    pub id: u32,
    /// Display name.
    pub name: &'static str,
}

/// The machine's announced shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MachineContract {
    /// ABI version.
    pub abi: u32,
    /// Machine title.
    pub title: &'static str,
    /// Machine subtitle.
    pub subtitle: &'static str,
    /// Screen geometry.
    pub screen: ScreenSpec,
    /// Action used for rate selection.
    pub rate_action: u32,
    /// Accepted rates.
    pub rates: &'static [RateSpec],
    /// Input actions.
    pub actions: &'static [ActionSpec],
    /// Output artifacts.
    pub outputs: &'static [OutputSpec],
    /// Observable states.
    pub states: &'static [StateSpec],
    /// Execution policy announced by the machine.
    pub execution: ExecutionPolicy,
    /// Browser navigation bar.
    pub nav: &'static [NavSpec],
    /// Browser favorites.
    pub favorites: &'static [FavoriteSpec],
    /// Alternative display profiles.
    pub display_profiles: &'static [DisplayProfile],
    /// Action used to select a display profile.
    pub display_action: u32,
    /// Action used to open the current address.
    pub open_action: u32,
}

impl MachineContract {
    /// Whether `hz` is one of the announced rates.
    pub fn supports_rate(&self, hz: u32) -> bool {
        self.rates.iter().any(|rate| rate.hz == hz)
    }

    /// Find an action by its stable name.
    pub fn action(&self, name: &str) -> Option<&'static ActionSpec> {
        self.actions.iter().find(|action| action.name == name)
    }
}

/// Stable action ids used by both dispatch and the contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Action {
    /// Run the full scenario.
    Run = 0,
    /// Reset the machine.
    Reset = 1,
    /// Set the logical clock rate.
    SetTimebase = 2,
    /// Select the previous view.
    PreviousView = 3,
    /// Select the next view.
    NextView = 4,
    /// Scroll up.
    ScrollUp = 5,
    /// Scroll down.
    ScrollDown = 6,
    /// Open the current address.
    Open = 7,
    /// Show the keyboard help screen.
    ShowHelp = 8,
    /// Edit the address.
    EditAddress = 9,
    /// Quit the browser.
    Quit = 10,
    /// Return to startup.
    Startup = 11,
    /// Set screen dimensions.
    SetScreenSize = 12,
    /// Browser back.
    Back = 13,
    /// Browser forward.
    Forward = 14,
    /// Browser refresh.
    Refresh = 15,
    /// Browser cancel.
    Cancel = 16,
    /// Select a display profile.
    SetDisplayProfile = 17,
}

impl Action {
    /// Decode a numeric action id.
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Run),
            1 => Some(Self::Reset),
            2 => Some(Self::SetTimebase),
            3 => Some(Self::PreviousView),
            4 => Some(Self::NextView),
            5 => Some(Self::ScrollUp),
            6 => Some(Self::ScrollDown),
            7 => Some(Self::Open),
            8 => Some(Self::ShowHelp),
            9 => Some(Self::EditAddress),
            10 => Some(Self::Quit),
            11 => Some(Self::Startup),
            12 => Some(Self::SetScreenSize),
            13 => Some(Self::Back),
            14 => Some(Self::Forward),
            15 => Some(Self::Refresh),
            16 => Some(Self::Cancel),
            17 => Some(Self::SetDisplayProfile),
            _ => None,
        }
    }
}

const RATE_ARG: &[ArgSpec] = &[ArgSpec {
    name: "hz",
    kind: ArgKind::Rate,
    domain: Domain::Rates,
    required: true,
}];

const SCREEN_SIZE_ARGS: &[ArgSpec] = &[
    ArgSpec {
        name: "cols",
        kind: ArgKind::U32,
        domain: Domain::IntRange(
            crate::screen::MIN_SCREEN_COLS as i64,
            crate::screen::MAX_SCREEN_COLS as i64,
        ),
        required: true,
    },
    ArgSpec {
        name: "rows",
        kind: ArgKind::U32,
        domain: Domain::IntRange(
            crate::screen::MIN_SCREEN_ROWS as i64,
            crate::screen::MAX_SCREEN_ROWS as i64,
        ),
        required: true,
    },
];

const DISPLAY_PROFILE_ARGS: &[ArgSpec] = &[ArgSpec {
    name: "profile",
    kind: ArgKind::U32,
    domain: Domain::IntRange(0, (DISPLAY_PROFILES.len() - 1) as i64),
    required: true,
}];

/// Announced display profiles.
pub const DISPLAY_PROFILES: &[DisplayProfile] = &[
    DisplayProfile {
        id: "phone-portrait",
        label: "Phone portrait",
        cols: 40,
        rows: 66,
        orientation: "portrait",
    },
    DisplayProfile {
        id: "phone-landscape",
        label: "Phone landscape",
        cols: 72,
        rows: 30,
        orientation: "landscape",
    },
    DisplayProfile {
        id: "tablet-portrait",
        label: "Tablet portrait",
        cols: 64,
        rows: 48,
        orientation: "portrait",
    },
    DisplayProfile {
        id: "tablet-landscape",
        label: "Tablet landscape",
        cols: 96,
        rows: 32,
        orientation: "landscape",
    },
    DisplayProfile {
        id: "desktop",
        label: "Desktop",
        cols: 100,
        rows: 36,
        orientation: "landscape",
    },
    DisplayProfile {
        id: "desktop-wide",
        label: "Desktop wide",
        cols: 140,
        rows: 44,
        orientation: "landscape",
    },
];

/// Announced clock rates.
pub const RATES: &[RateSpec] = &[
    RateSpec {
        hz: 1000,
        label: "1000 Hz",
        key: "1",
    },
    RateSpec {
        hz: 60,
        label: "60 Hz",
        key: "2",
    },
    RateSpec {
        hz: 10,
        label: "10 Hz",
        key: "3",
    },
    RateSpec {
        hz: 1,
        label: "1 Hz",
        key: "4",
    },
];

/// Announced input actions.
pub const ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        id: Action::Run as u32,
        name: "run",
        label: "Run",
        key: "R",
        control: ControlKind::Button,
        style: StyleKind::Primary,
        args: &[],
    },
    ActionSpec {
        id: Action::Reset as u32,
        name: "reset",
        label: "Reset",
        key: "X",
        control: ControlKind::Button,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::PreviousView as u32,
        name: "previous_view",
        label: "Prev",
        key: "A",
        control: ControlKind::Button,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::NextView as u32,
        name: "next_view",
        label: "Next",
        key: "D",
        control: ControlKind::Button,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::ScrollUp as u32,
        name: "scroll_up",
        label: "PgUp",
        key: "W",
        control: ControlKind::Button,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::ScrollDown as u32,
        name: "scroll_down",
        label: "PgDn",
        key: "S",
        control: ControlKind::Button,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::SetTimebase as u32,
        name: "set_timebase",
        label: "Clock",
        key: "",
        control: ControlKind::Select,
        style: StyleKind::Secondary,
        args: RATE_ARG,
    },
    ActionSpec {
        id: Action::Open as u32,
        name: "open",
        label: "Open address",
        key: "Enter",
        control: ControlKind::Button,
        style: StyleKind::Primary,
        args: &[],
    },
    ActionSpec {
        id: Action::ShowHelp as u32,
        name: "show_help",
        label: "Show keyboard help",
        key: "?",
        control: ControlKind::Button,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::EditAddress as u32,
        name: "edit_address",
        label: "Edit address",
        key: "e",
        control: ControlKind::Button,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::Quit as u32,
        name: "quit",
        label: "Quit",
        key: "q",
        control: ControlKind::Button,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::Startup as u32,
        name: "startup",
        label: "Startup",
        key: "Esc",
        control: ControlKind::Button,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::SetScreenSize as u32,
        name: "set_screen_size",
        label: "Screen size",
        key: "",
        control: ControlKind::Hidden,
        style: StyleKind::Secondary,
        args: SCREEN_SIZE_ARGS,
    },
    ActionSpec {
        id: Action::Back as u32,
        name: "back",
        label: "Back",
        key: "",
        control: ControlKind::Hidden,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::Forward as u32,
        name: "forward",
        label: "Forward",
        key: "",
        control: ControlKind::Hidden,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::Refresh as u32,
        name: "refresh",
        label: "Refresh",
        key: "",
        control: ControlKind::Hidden,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::Cancel as u32,
        name: "cancel",
        label: "Cancel",
        key: "",
        control: ControlKind::Hidden,
        style: StyleKind::Secondary,
        args: &[],
    },
    ActionSpec {
        id: Action::SetDisplayProfile as u32,
        name: "set_display_profile",
        label: "Display profile",
        key: "",
        control: ControlKind::Hidden,
        style: StyleKind::Secondary,
        args: DISPLAY_PROFILE_ARGS,
    },
];

/// Announced output artifacts.
pub const OUTPUTS: &[OutputSpec] = &[
    OutputSpec {
        id: "screen",
        filename: "screen.txt",
        source: "screen",
        key: "",
    },
    OutputSpec {
        id: "report",
        filename: "report.md",
        source: "report",
        key: "",
    },
    OutputSpec {
        id: "manual",
        filename: "manual.txt",
        source: "manual",
        key: "",
    },
    OutputSpec {
        id: "help",
        filename: "help.txt",
        source: "help",
        key: "",
    },
];

/// Execution policy for the demo.
pub const EXECUTION: ExecutionPolicy = ExecutionPolicy {
    mode: ExecutionMode::AsFastAsPossible,
    pacing: PacingMode::None,
    min_interval_ms: 500,
    clock: ClockRef::Logical,
    rate_limit: RateLimitPolicy {
        algorithm: RateLimitAlgorithm::TokenBucket,
        limit: 10,
        window_ms: 1000,
        burst: 10,
        scope: "client",
        clock: ClockRef::Logical,
        on_exceeded: OnExceeded::Queue,
        retry_counts: true,
    },
    timing: TimingPolicy {
        reply_timeout_ms: 2000,
        propagation_ms: 500,
        queued_counts: true,
        reply_before_timeout: true,
    },
    consistency: ConsistencyMode::Eventual,
    wait: WaitPolicy::AwaitReply,
};

/// Announced observable states.
pub const STATES: &[StateSpec] = &[
    StateSpec {
        id: 0,
        name: "idle",
    },
    StateSpec {
        id: 1,
        name: "login",
    },
    StateSpec {
        id: 2,
        name: "dashboard",
    },
    StateSpec {
        id: 3,
        name: "job_detail",
    },
];

/// Browser navigation bar.
pub const NAV: &[NavSpec] = &[
    NavSpec {
        label: "←",
        title: "Back",
        kind: NavKind::Button,
        action: Action::Back as u32,
        menu: "",
    },
    NavSpec {
        label: "→",
        title: "Forward",
        kind: NavKind::Button,
        action: Action::Forward as u32,
        menu: "",
    },
    NavSpec {
        label: "↻",
        title: "Refresh",
        kind: NavKind::Button,
        action: Action::Refresh as u32,
        menu: "",
    },
    NavSpec {
        label: "✕",
        title: "Cancel",
        kind: NavKind::Button,
        action: Action::Cancel as u32,
        menu: "",
    },
    NavSpec {
        label: "⌖",
        title: "Address",
        kind: NavKind::Button,
        action: Action::EditAddress as u32,
        menu: "",
    },
    NavSpec {
        label: "★",
        title: "Favorites",
        kind: NavKind::Menu,
        action: 0,
        menu: "favorites",
    },
    NavSpec {
        label: "▦",
        title: "Resolution",
        kind: NavKind::Menu,
        action: 0,
        menu: "display",
    },
    NavSpec {
        label: "▤",
        title: "DevTools",
        kind: NavKind::Devtools,
        action: 0,
        menu: "",
    },
];

/// Browser favorites.
pub const FAVORITES: &[FavoriteSpec] = &[
    FavoriteSpec {
        label: "cp.livive.net/login",
        url: "https://cp.livive.net/login",
    },
    FavoriteSpec {
        label: "lexd.livive.net",
        url: "https://lexd.livive.net/",
    },
    FavoriteSpec {
        label: "mo-lab.livive.net",
        url: "https://mo-lab.livive.net/",
    },
];

/// The machine's complete contract.
pub const CONTRACT: MachineContract = MachineContract {
    abi: 16,
    title: "LodaLiteWeb — browser TTY",
    subtitle: "JS hypervisor + Rust no_std text screen",
    screen: ScreenSpec {
        cols: crate::screen::SCREEN_COLS,
        rows: crate::screen::SCREEN_ROWS,
    },
    rate_action: Action::SetTimebase as u32,
    rates: RATES,
    actions: ACTIONS,
    outputs: OUTPUTS,
    states: STATES,
    execution: EXECUTION,
    nav: NAV,
    favorites: FAVORITES,
    display_profiles: DISPLAY_PROFILES,
    display_action: Action::SetDisplayProfile as u32,
    open_action: Action::Open as u32,
};

/// Serialize the contract into the host manifest format.
fn write_contract(out: &mut impl fmt::Write) -> fmt::Result {
    writeln!(out, "schema|contract|1")?;
    writeln!(out, "abi|{}", CONTRACT.abi)?;
    writeln!(out, "title|{}", CONTRACT.title)?;
    writeln!(out, "subtitle|{}", CONTRACT.subtitle)?;
    writeln!(
        out,
        "screen|{}|{}",
        CONTRACT.screen.cols, CONTRACT.screen.rows
    )?;
    writeln!(
        out,
        "screen_bounds|{}|{}|{}|{}",
        crate::screen::MIN_SCREEN_COLS,
        crate::screen::MAX_SCREEN_COLS,
        crate::screen::MIN_SCREEN_ROWS,
        crate::screen::MAX_SCREEN_ROWS
    )?;
    writeln!(out, "display_action|{}", CONTRACT.display_action)?;
    writeln!(out, "open_action|{}", CONTRACT.open_action)?;
    for profile in CONTRACT.display_profiles {
        writeln!(
            out,
            "display|{}|{}|{}|{}|{}",
            profile.id, profile.label, profile.cols, profile.rows, profile.orientation
        )?;
    }
    writeln!(out, "browser|startup|about:start")?;
    writeln!(out, "browser|mode|startup")?;
    writeln!(out, "browser|mode|viewer")?;
    writeln!(out, "browser|mode|help")?;
    writeln!(out, "browser|mode|page")?;
    writeln!(out, "browser|mode|quit")?;
    for nav in CONTRACT.nav {
        writeln!(
            out,
            "nav|{}|{}|{}|{}|{}",
            nav.label,
            nav.kind.as_str(),
            nav.action,
            nav.title,
            nav.menu
        )?;
    }
    for favorite in CONTRACT.favorites {
        writeln!(out, "favorite|{}|{}", favorite.label, favorite.url)?;
    }
    writeln!(out, "devtools|toggle|F12")?;
    writeln!(out, "devtools|panel|meta|Metadata")?;
    writeln!(out, "devtools|panel|events|Events")?;
    writeln!(out, "devtools|panel|console|Console")?;
    writeln!(out, "devtools|panel|network|Network")?;
    writeln!(out, "devtools|panel|storage|Storage")?;
    writeln!(out, "devtools|panel|heap|Heap")?;
    writeln!(out, "devtools|panel|gc|GC")?;
    writeln!(out, "devtools|panel|engine|Engine")?;
    writeln!(out, "devtools|panel|scripts|Scripts")?;
    writeln!(out, "rate_action|{}", CONTRACT.rate_action)?;
    for rate in CONTRACT.rates {
        writeln!(out, "rate|{}|{}|{}", rate.hz, rate.label, rate.key)?;
    }
    let policy = CONTRACT.execution;
    writeln!(out, "mode|{}", policy.mode.as_str())?;
    writeln!(
        out,
        "pacing|{}|{}",
        policy.pacing.as_str(),
        policy.min_interval_ms
    )?;
    writeln!(out, "clock|{}", policy.clock.as_str())?;
    writeln!(
        out,
        "rate_limit|{}|{}|{}|{}|{}|{}|{}|{}",
        policy.rate_limit.algorithm.as_str(),
        policy.rate_limit.limit,
        policy.rate_limit.window_ms,
        policy.rate_limit.burst,
        policy.rate_limit.scope,
        policy.rate_limit.clock.as_str(),
        policy.rate_limit.on_exceeded.as_str(),
        policy.rate_limit.retry_counts
    )?;
    writeln!(
        out,
        "timing|reply_timeout_ms|{}|propagation_ms|{}|queued_counts|{}|reply_before_timeout|{}",
        policy.timing.reply_timeout_ms,
        policy.timing.propagation_ms,
        policy.timing.queued_counts,
        policy.timing.reply_before_timeout
    )?;
    writeln!(out, "consistency|{}", policy.consistency.as_str())?;
    writeln!(out, "wait|{}", policy.wait.as_str())?;
    writeln!(out, "event_order|{}", policy.event_order())?;
    for action in CONTRACT.actions {
        writeln!(
            out,
            "action|{}|{}|{}|{}|{}",
            action.id,
            action.label,
            action.key,
            action.control.as_str(),
            action.style.as_str()
        )?;
    }
    for action in CONTRACT.actions {
        for arg in action.args {
            write!(
                out,
                "arg|{}|{}|{}|{}|",
                action.id,
                arg.name,
                arg.kind.as_str(),
                if arg.required { "required" } else { "optional" }
            )?;
            match arg.domain {
                Domain::None => write!(out, "none")?,
                Domain::Rates => write!(out, "rates")?,
                Domain::IntRange(min, max) => write!(out, "{min}..{max}")?,
            }
            writeln!(out)?;
        }
    }
    for output in CONTRACT.outputs {
        writeln!(
            out,
            "download|{}|{}|{}|{}",
            output.id, output.filename, output.source, output.key
        )?;
    }
    for state in CONTRACT.states {
        writeln!(out, "state|{}|{}", state.id, state.name)?;
    }
    Ok(())
}

/// FNV-1a hashing sink for the contract fingerprint.
struct FnvSink {
    hash: u64,
}

impl FnvSink {
    const fn new() -> Self {
        Self {
            hash: 0xcbf29ce484222325,
        }
    }
}

impl fmt::Write for FnvSink {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        for byte in value.as_bytes() {
            self.hash ^= *byte as u64;
            self.hash = self.hash.wrapping_mul(0x100000001b3);
        }
        Ok(())
    }
}

/// Stable fingerprint of the declared contract shape.
pub fn contract_fingerprint() -> u64 {
    let mut sink = FnvSink::new();
    let _ = write_contract(&mut sink);
    sink.hash
}

/// Serialize provenance lines.
pub fn write_provenance(out: &mut impl fmt::Write, provenance: &Provenance) -> fmt::Result {
    writeln!(out, "schema|manifest|1")?;
    writeln!(out, "schema|provenance|{}", provenance.schema)?;
    writeln!(out, "provenance|crate|{}", provenance.crate_name)?;
    writeln!(out, "provenance|version|{}", provenance.crate_version)?;
    writeln!(out, "provenance|license|{}", provenance.license)?;
    writeln!(out, "provenance|repository|{}", provenance.repository)?;
    writeln!(out, "provenance|source_commit|{}", provenance.source_commit)?;
    writeln!(out, "provenance|source_tree|{}", provenance.source_tree)?;
    writeln!(out, "provenance|source_dirty|{}", provenance.source_dirty)?;
    writeln!(out, "provenance|source_hash|{}", provenance.source_hash)?;
    writeln!(out, "provenance|rustc_version|{}", provenance.rustc_version)?;
    writeln!(out, "provenance|rustc_commit|{}", provenance.rustc_commit)?;
    writeln!(out, "provenance|rustc_host|{}", provenance.rustc_host)?;
    writeln!(out, "provenance|cargo_version|{}", provenance.cargo_version)?;
    writeln!(out, "provenance|target|{}", provenance.target)?;
    writeln!(out, "provenance|profile|{}", provenance.profile)?;
    writeln!(out, "provenance|opt_level|{}", provenance.opt_level)?;
    writeln!(out, "provenance|features|{}", provenance.features)?;
    writeln!(out, "provenance|built_at_unix|{}", provenance.built_at_unix)?;
    writeln!(out, "provenance|build_id|{}", provenance.build_id)?;
    writeln!(
        out,
        "fingerprint|contract|0x{:016x}",
        contract_fingerprint()
    )?;
    Ok(())
}

/// Serialize the contract and provenance into the host manifest.
pub fn write_manifest(out: &mut impl fmt::Write, provenance: &Provenance) -> fmt::Result {
    write_contract(out)?;
    write_provenance(out, provenance)
}

/// Write the short machine help text.
pub fn write_help(out: &mut impl fmt::Write, provenance: &Provenance) -> fmt::Result {
    writeln!(out, "# {}", CONTRACT.title)?;
    writeln!(out)?;
    writeln!(out, "{}", CONTRACT.subtitle)?;
    writeln!(out)?;
    writeln!(
        out,
        "Version {} ({}{})",
        provenance.crate_version,
        provenance.source_commit,
        if provenance.source_dirty == "true" {
            ", dirty"
        } else {
            ""
        }
    )?;
    writeln!(out, "ABI {}", CONTRACT.abi)?;
    writeln!(
        out,
        "Contract fingerprint 0x{:016x}",
        contract_fingerprint()
    )?;
    writeln!(out)?;
    writeln!(out, "What it is:")?;
    writeln!(out, "  A deterministic no_std appliance state machine.")?;
    writeln!(out)?;
    writeln!(out, "How to use:")?;
    for action in CONTRACT.actions {
        write!(
            out,
            "  {} -> action {} (`{}`)",
            action.label, action.id, action.name
        )?;
        if action.args.is_empty() {
            writeln!(out)?;
        } else {
            writeln!(out)?;
            for arg in action.args {
                writeln!(out, "      {}: {}", arg.name, arg.kind.as_str())?;
            }
        }
    }
    writeln!(out)?;
    write!(out, "  Rates:")?;
    for rate in CONTRACT.rates {
        write!(out, " {}", rate.hz)?;
    }
    writeln!(out)?;
    write!(out, "  Outputs:")?;
    for output in CONTRACT.outputs {
        write!(out, " {}", output.filename)?;
    }
    writeln!(out)?;
    writeln!(out)?;
    writeln!(out)?;
    writeln!(out, "Favorites:")?;
    for favorite in CONTRACT.favorites {
        writeln!(out, "  {} — {}", favorite.label, favorite.url)?;
    }
    writeln!(out)?;
    writeln!(out, "See manual.txt for the full contract and policy.")?;
    Ok(())
}

/// Write the machine's self-describing instruction manual.
pub fn write_manual(out: &mut impl fmt::Write, provenance: &Provenance) -> fmt::Result {
    let policy = CONTRACT.execution;
    writeln!(out, "# {} — machine manual", CONTRACT.title)?;
    writeln!(out)?;
    writeln!(out, "{}", CONTRACT.subtitle)?;
    writeln!(out)?;
    writeln!(out, "ABI: {}", CONTRACT.abi)?;
    writeln!(
        out,
        "Version: {} ({}, dirty={})",
        provenance.crate_version, provenance.source_commit, provenance.source_dirty
    )?;
    writeln!(
        out,
        "Toolchain: rustc {} ({}) on {}; cargo {}",
        provenance.rustc_version,
        provenance.rustc_commit,
        provenance.rustc_host,
        provenance.cargo_version
    )?;
    writeln!(
        out,
        "Build: target {}; profile {}; opt {}; features {}; build_id {}",
        provenance.target,
        provenance.profile,
        provenance.opt_level,
        if provenance.features.is_empty() {
            "none"
        } else {
            provenance.features
        },
        provenance.build_id
    )?;
    writeln!(
        out,
        "Contract fingerprint: 0x{:016x}",
        contract_fingerprint()
    )?;
    writeln!(
        out,
        "Screen: {}x{}",
        CONTRACT.screen.cols, CONTRACT.screen.rows
    )?;
    writeln!(out, "Rate action: {}", CONTRACT.rate_action)?;
    writeln!(out)?;
    writeln!(out, "## Runtime rules")?;
    writeln!(out)?;
    writeln!(out, "- Dispatch only declared actions.")?;
    writeln!(out, "- Do not invent action ids.")?;
    writeln!(out, "- Reject unknown action ids.")?;
    writeln!(
        out,
        "- Validate action arguments against their declared domains."
    )?;
    writeln!(out, "- Read outputs from the declared output names.")?;
    writeln!(out, "- Apply the execution policy below.")?;
    writeln!(out, "- Order events by {}.", policy.event_order())?;
    writeln!(
        out,
        "- Replay from the same action ids, rates, ticks, and policy."
    )?;
    writeln!(out)?;
    writeln!(out, "## Actions")?;
    writeln!(out)?;
    writeln!(out, "| id | name | label | key | control | style | args |")?;
    writeln!(out, "|---:|---|---|---|---|---|---|")?;
    for action in CONTRACT.actions {
        writeln!(
            out,
            "| {} | `{}` | {} | {} | {} | {} | {} |",
            action.id,
            action.name,
            action.label,
            if action.key.is_empty() {
                "—"
            } else {
                action.key
            },
            action.control.as_str(),
            action.style.as_str(),
            action.args.len()
        )?;
    }
    writeln!(out)?;
    for action in CONTRACT.actions {
        for arg in action.args {
            write!(
                out,
                "- `{}` arg `{}`: kind `{}`, {}; domain ",
                action.name,
                arg.name,
                arg.kind.as_str(),
                if arg.required { "required" } else { "optional" }
            )?;
            match arg.domain {
                Domain::None => writeln!(out, "`none`")?,
                Domain::Rates => writeln!(out, "`rates`")?,
                Domain::IntRange(min, max) => writeln!(out, "`{min}..{max}`")?,
            }
        }
    }
    writeln!(out)?;
    writeln!(out, "## Rates")?;
    writeln!(out)?;
    writeln!(out, "| hz | label | key |")?;
    writeln!(out, "|---:|---|---|")?;
    for rate in CONTRACT.rates {
        writeln!(out, "| {} | {} | {} |", rate.hz, rate.label, rate.key)?;
    }
    writeln!(out)?;
    writeln!(out, "## Navigation")?;
    writeln!(out)?;
    for nav in CONTRACT.nav {
        writeln!(
            out,
            "- {} — {} (action {})",
            nav.label,
            nav.kind.as_str(),
            nav.action
        )?;
    }
    writeln!(out)?;
    writeln!(out, "## Display profiles")?;
    writeln!(out)?;
    for profile in CONTRACT.display_profiles {
        writeln!(
            out,
            "- {} (`{}`): {}x{} {}",
            profile.label, profile.id, profile.cols, profile.rows, profile.orientation
        )?;
    }
    writeln!(out)?;
    writeln!(out, "## Favorites")?;
    writeln!(out)?;
    for favorite in CONTRACT.favorites {
        writeln!(out, "- {} — {}", favorite.label, favorite.url)?;
    }
    writeln!(out)?;
    writeln!(out, "## Outputs")?;
    writeln!(out)?;
    writeln!(out, "| id | filename | source | key |")?;
    writeln!(out, "|---|---|---|---|")?;
    for output in CONTRACT.outputs {
        writeln!(
            out,
            "| `{}` | {} | `{}` | {} |",
            output.id, output.filename, output.source, output.key
        )?;
    }
    writeln!(out)?;
    writeln!(out, "## States")?;
    writeln!(out)?;
    writeln!(out, "| id | name |")?;
    writeln!(out, "|---:|---|")?;
    for state in CONTRACT.states {
        writeln!(out, "| {} | `{}` |", state.id, state.name)?;
    }
    writeln!(out)?;
    writeln!(out, "## Execution policy")?;
    writeln!(out)?;
    writeln!(out, "- Mode: `{}`", policy.mode.as_str())?;
    writeln!(
        out,
        "- Pacing: `{}`; minimum interval {} ms",
        policy.pacing.as_str(),
        policy.min_interval_ms
    )?;
    writeln!(out, "- Clock: `{}`", policy.clock.as_str())?;
    writeln!(
        out,
        "- Rate limit: `{}`; {} per {} ms; burst {}; scope `{}`; clock `{}`; on exceed `{}`; retries count `{}`",
        policy.rate_limit.algorithm.as_str(),
        policy.rate_limit.limit,
        policy.rate_limit.window_ms,
        policy.rate_limit.burst,
        policy.rate_limit.scope,
        policy.rate_limit.clock.as_str(),
        policy.rate_limit.on_exceeded.as_str(),
        policy.rate_limit.retry_counts
    )?;
    writeln!(
        out,
        "- Reply timeout: {} ms; propagation window: {} ms; queued wait counts: {}; reply-before-timeout: {}",
        policy.timing.reply_timeout_ms,
        policy.timing.propagation_ms,
        policy.timing.queued_counts,
        policy.timing.reply_before_timeout
    )?;
    writeln!(out, "- Consistency: `{}`", policy.consistency.as_str())?;
    writeln!(out, "- Wait policy: `{}`", policy.wait.as_str())?;
    writeln!(out, "- Event order: `{}`", policy.event_order())?;
    writeln!(out)?;
    writeln!(out, "## Replay")?;
    writeln!(out)?;
    writeln!(
        out,
        "Replay the same sequence of action ids and arguments at the same logical ticks."
    )?;
    writeln!(
        out,
        "Record the rate, action id, argument, tick, and output hashes."
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextSink;

    #[test]
    fn action_ids_are_unique_and_decodable() {
        for (index, action) in CONTRACT.actions.iter().enumerate() {
            assert_eq!(
                Action::from_u32(action.id).map(|a| a as u32),
                Some(action.id)
            );
            for other in CONTRACT.actions.iter().skip(index + 1) {
                assert_ne!(action.id, other.id);
            }
        }
    }

    #[test]
    fn announced_rates_are_supported() {
        for rate in CONTRACT.rates {
            assert!(CONTRACT.supports_rate(rate.hz));
        }
        assert!(!CONTRACT.supports_rate(144));
    }

    const TEST_PROVENANCE: Provenance = Provenance {
        schema: 1,
        crate_name: "lodalite-web",
        crate_version: "0.1.0",
        license: "MIT",
        repository: "test",
        source_commit: "abcdef0",
        source_tree: "1234567",
        source_dirty: "false",
        source_hash: "abcdef0",
        rustc_version: "1.99.1",
        rustc_commit: "deadbeef",
        rustc_host: "test-host",
        cargo_version: "1.99.1",
        target: "wasm32-unknown-unknown",
        profile: "release",
        opt_level: "s",
        features: "",
        built_at_unix: "0",
        build_id: "test-build",
    };

    #[test]
    fn help_and_manual_include_provenance() {
        let mut help = TextSink::<4096>::new();
        write_help(&mut help, &TEST_PROVENANCE).unwrap();
        assert!(help.as_str().contains("ABI 16"));
        assert!(help.as_str().contains("Contract fingerprint 0x"));
        assert!(help.as_str().contains("Run -> action 0"));

        let mut manual = TextSink::<8192>::new();
        write_manual(&mut manual, &TEST_PROVENANCE).unwrap();
        assert!(manual.as_str().contains("Toolchain: rustc"));
        assert!(manual.as_str().contains("Build: target"));
        assert!(manual.as_str().contains("- Mode:"));
    }

    #[test]
    fn contract_fingerprint_is_stable() {
        assert_eq!(contract_fingerprint(), contract_fingerprint());
        assert_ne!(contract_fingerprint(), 0);
    }

    #[test]
    fn manifest_is_derived_from_contract() {
        let mut sink = TextSink::<4096>::new();
        write_manifest(&mut sink, &TEST_PROVENANCE).unwrap();
        let text = sink.as_str();
        assert!(text.starts_with("schema|contract|1\nabi|16\n"));
        assert!(text.contains("rate|60|60 Hz|2\n"));
        assert!(text.contains("action|0|Run|R|button|primary\n"));
        assert!(text.contains("arg|2|hz|rate|required|rates\n"));
        assert!(text.contains("download|report|report.md|report|\n"));
        assert!(text.contains("download|manual|manual.txt|manual|\n"));
        assert!(text.contains("rate_limit|token_bucket|10|1000|10|client|logical|queue|true\n"));
        assert!(text.contains("consistency|eventual\n"));
        assert!(text.contains("nav|←|button|13|Back|\n"));
        assert!(text.contains("nav|★|menu|0|Favorites|favorites\n"));
        assert!(text.contains("nav|▦|menu|0|Resolution|display\n"));
        assert!(text.contains("nav|▤|devtools|0|DevTools|\n"));
        assert!(text.contains("devtools|panel|network|Network\n"));
        assert!(text.contains("devtools|panel|scripts|Scripts\n"));
        assert!(text.contains("favorite|cp.livive.net/login|https://cp.livive.net/login\n"));
        assert!(text.contains("display_action|17\n"));
        assert!(text.contains("display|phone-portrait|Phone portrait|40|66|portrait\n"));
        assert!(text.contains("state|3|job_detail\n"));
        assert!(text.contains("schema|provenance|1\n"));
        assert!(text.contains("fingerprint|contract|0x"));
    }
}
