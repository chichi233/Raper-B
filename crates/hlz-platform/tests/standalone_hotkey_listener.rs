//! Manual integration probe for the physical single-modifier hotkey path.
//!
//! Run from a normal (Medium-integrity) copy:
//! `cargo test -p hlz-platform --test standalone_hotkey_listener -- --ignored --nocapture`
//!
//! It injects a real right-Ctrl tap plus a left-Ctrl tap. The left tap must not
//! trigger a listener bound to `rctrl`.

#![cfg(windows)]

use hlz_platform::win::HotkeyListener;
use hlz_platform::TriggerEdge;
use std::thread;
use std::time::Duration;

const VK_LCONTROL: u8 = 0xA2;
const VK_RCONTROL: u8 = 0xA3;
const SCAN_CTRL: u8 = 0x1D;
const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
const KEYEVENTF_KEYUP: u32 = 0x0002;

#[link(name = "user32")]
extern "system" {
    fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
}

fn ctrl_tap(vk: u8, extended: bool) {
    let base = if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    unsafe {
        keybd_event(vk, SCAN_CTRL, base, 0);
        thread::sleep(Duration::from_millis(90));
        keybd_event(vk, SCAN_CTRL, base | KEYEVENTF_KEYUP, 0);
    }
}

#[test]
#[ignore = "injects real modifier taps; run manually from a Medium-integrity copy"]
fn standalone_right_ctrl_emits_down_and_up_without_reacting_to_left_ctrl() {
    let (_listener, rx) = HotkeyListener::start("rctrl", "toggle").expect("rctrl must be accepted without RegisterHotKey");
    thread::sleep(Duration::from_millis(80));
    assert!(rx.try_recv().is_err(), "starting the listener must not emit a synthetic press");

    ctrl_tap(VK_LCONTROL, false);
    thread::sleep(Duration::from_millis(80));
    assert!(rx.try_recv().is_err(), "left Ctrl must not trigger the right-Ctrl binding");

    ctrl_tap(VK_RCONTROL, true);
    match rx.recv_timeout(Duration::from_millis(700)).expect("right Ctrl must emit a press edge") {
        TriggerEdge::Down => {}
        TriggerEdge::Up => panic!("first right-Ctrl edge must be Down"),
    }
    match rx.recv_timeout(Duration::from_millis(700)).expect("releasing right Ctrl must emit an Up edge") {
        TriggerEdge::Up => {}
        TriggerEdge::Down => panic!("releasing right Ctrl must emit Up, not a second Down"),
    }
    assert!(rx.try_recv().is_err(), "one tap must produce exactly Down then Up");
}
