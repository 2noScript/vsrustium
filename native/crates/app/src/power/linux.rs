//! IPowerService on Linux, not wired to the desktop yet: no idle time, lock or battery state, no sleep inhibitors and
//! no power events. Electron reads these from XScreenSaver, logind and UPower.

use futures::channel::mpsc::UnboundedSender;

use super::PowerEvent;

pub fn system_idle_time() -> u64 {
    0
}

pub(super) fn screen_locked() -> bool {
    false
}

pub fn thermal_state() -> &'static str {
    "unknown"
}

pub fn on_battery_power() -> bool {
    false
}

/// A blocker that is reported started but inhibits nothing.
pub(super) fn create_assertion(_blocker_type: &str) -> Option<u32> {
    Some(0)
}

pub(super) fn release_assertion(_assertion: u32) {}

pub fn watch(_events: UnboundedSender<PowerEvent>) {}

pub fn watch_accessibility_display(_changed: UnboundedSender<()>) {}
