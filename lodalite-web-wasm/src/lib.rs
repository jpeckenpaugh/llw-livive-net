//! Raw wasm ABI for the browser demo.
//!
//! The JavaScript hypervisor instantiates this module, calls the exported
//! functions, and reads rendered text and state directly from the module's
//! linear memory.

#![no_std]
// The demo guest is single-threaded by construction. The wasm host calls the
// exports serially, so the static machine/output cells cannot be accessed
// concurrently.
#![allow(static_mut_refs)]

use core::panic::PanicInfo;

use lodalite_web::{Event, Machine, Phase, Role, TextSink, SCENARIO};

const OUTPUT_CAPACITY: usize = 16_384;

static mut MACHINE: Option<Machine<'static>> = None;
static mut OUTPUT: TextSink<OUTPUT_CAPACITY> = TextSink::new();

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

fn reset() {
    unsafe {
        MACHINE = Some(Machine::new(&SCENARIO));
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

#[no_mangle]
pub extern "C" fn lod_abi_version() -> u32 {
    1
}

#[no_mangle]
pub extern "C" fn lod_reset() {
    reset();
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
/// Returns the output length, or `-1` for an invalid index.
#[no_mangle]
pub extern "C" fn lod_render_view(index: u32) -> i32 {
    let Some(view) = SCENARIO.views.get(index as usize) else {
        return -1;
    };

    reset();
    unsafe {
        let machine = MACHINE.as_mut().expect("machine initialized");
        for event in view.events {
            machine.step(*event);
        }
        OUTPUT.clear();
        match machine.render(&mut OUTPUT) {
            Ok(()) => OUTPUT.len() as i32,
            Err(_) => -1,
        }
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
