//! No global shortcuts on Linux yet: every registration fails, so each binding is reported as not registered.
//! Electron's globalShortcut registers X11 key grabs there, and portal GlobalShortcuts on Wayland.

use futures::channel::mpsc::UnboundedSender;

use super::{Candidate, ShortcutRegistry};

pub struct HotKeys;

impl HotKeys {
    pub fn new(_presses: UnboundedSender<u32>) -> HotKeys {
        HotKeys
    }

    pub fn accelerator(&self, _id: u32) -> Option<&str> {
        None
    }
}

impl ShortcutRegistry for HotKeys {
    fn register(&mut self, _binding: &Candidate) -> bool {
        false
    }

    fn unregister(&mut self, _accelerator: &str) {}
}
