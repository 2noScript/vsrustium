//! shortcut: no powerMonitor yet: active, on AC, no blockers and no events; port/ledger.md M24 row app/src/power.rs:9
//! (GetLastInputInfo, GetSystemPowerStatus, PowerSetRequest, WM_POWERBROADCAST).

use futures::channel::mpsc::UnboundedSender;

use super::PowerEvent;

pub fn system_idle_time() -> u64 {
    0
}

pub(super) fn screen_locked() -> bool {
    false
}

/// Electron has a thermal state on macOS only.
pub fn thermal_state() -> &'static str {
    "unknown"
}

pub fn on_battery_power() -> bool {
    false
}

pub(super) type Assertion = ();

pub(super) fn create_assertion(_blocker_type: &str) -> Option<Assertion> {
    None
}

pub(super) fn release_assertion(_assertion: Assertion) {}

pub fn watch(_events: UnboundedSender<PowerEvent>) {}

pub fn watch_accessibility_display(_changed: UnboundedSender<()>) {}
