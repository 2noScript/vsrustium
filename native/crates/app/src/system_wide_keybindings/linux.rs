//! Chromium's X11 global accelerator listener (`XGlobalShortcutListener`), which Electron's globalShortcut uses on
//! Linux: a key grab on the root window per accelerator, with and without Caps Lock and Num Lock. Without an X
//! server every registration fails, so each binding is reported as not registered.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use futures::channel::mpsc::UnboundedSender;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, ModMask, Window};
use x11rb::rust_connection::RustConnection;

use super::{Candidate, ShortcutRegistry};
use crate::keybindings;

const CAPS_LOCK: u16 = 1 << 1;
const NUM_LOCK: u16 = 1 << 4;
/// Caps Lock and Num Lock (Mod2) do not change the accelerator, so each grab is repeated with them.
const LOCK_MASKS: [u16; 4] = [0, CAPS_LOCK, NUM_LOCK, CAPS_LOCK | NUM_LOCK];

/// The grabs of one X connection; a press of a grabbed key sends its id to the receiver `HotKeys::new` was given.
pub struct HotKeys {
    x11: Option<(Arc<RustConnection>, Window)>,
    grabs: Arc<Mutex<HashMap<(u8, u16), u32>>>,
    accelerators: HashMap<String, (u32, (u8, u16))>,
    next_id: u32,
}

impl HotKeys {
    /// Connects to the X server and reads its key presses on a thread that lives as long as the process.
    pub fn new(presses: UnboundedSender<u32>) -> HotKeys {
        let grabs = Arc::new(Mutex::new(HashMap::new()));
        let x11 = RustConnection::connect(None).ok().map(|(connection, screen)| {
            let root = connection.setup().roots[screen].root;
            let connection = Arc::new(connection);
            let (events, grabs) = (connection.clone(), grabs.clone());
            std::thread::spawn(move || read_presses(&events, &grabs, &presses));
            (connection, root)
        });
        HotKeys { x11, grabs, accelerators: HashMap::new(), next_id: 1 }
    }

    pub fn accelerator(&self, id: u32) -> Option<&str> {
        self.accelerators.iter().find(|(_, (grab_id, _))| *grab_id == id).map(|(accelerator, _)| accelerator.as_str())
    }
}

impl ShortcutRegistry for HotKeys {
    fn register(&mut self, binding: &Candidate) -> bool {
        let Some((connection, root)) = &self.x11 else { return false };
        let chord = &binding.chord;
        // Electron maps the accelerator's key to the keycode of its US position.
        let Some(key_code) = keybindings::us_scan_code(chord.key).and_then(crate::keyboard_layout::xkb_key_code) else { return false };
        let Ok(key_code) = u8::try_from(key_code) else { return false };
        let modifiers = [(chord.ctrl, ModMask::CONTROL), (chord.shift, ModMask::SHIFT), (chord.alt, ModMask::M1), (chord.meta, ModMask::M4)];
        let modifiers = modifiers.iter().filter(|(pressed, _)| *pressed).fold(0, |all, (_, modifier)| all | u16::from(*modifier));
        for (index, lock) in LOCK_MASKS.iter().enumerate() {
            let grab = connection.grab_key(false, *root, ModMask::from(modifiers | lock), key_code, GrabMode::ASYNC, GrabMode::ASYNC);
            // Another client holding the key answers BadAccess.
            if grab.map_err(|_| ()).and_then(|cookie| cookie.check().map_err(|_| ())).is_err() {
                for granted in &LOCK_MASKS[..index] {
                    let _ = connection.ungrab_key(key_code, *root, ModMask::from(modifiers | granted));
                }
                let _ = connection.flush();
                return false;
            }
        }
        let id = self.next_id;
        self.next_id += 1;
        self.grabs.lock().unwrap().insert((key_code, modifiers), id);
        self.accelerators.insert(binding.accelerator.clone(), (id, (key_code, modifiers)));
        true
    }

    fn unregister(&mut self, accelerator: &str) {
        let (Some((connection, root)), Some((_, (key_code, modifiers)))) = (&self.x11, self.accelerators.remove(accelerator)) else { return };
        self.grabs.lock().unwrap().remove(&(key_code, modifiers));
        for lock in LOCK_MASKS {
            let _ = connection.ungrab_key(key_code, *root, ModMask::from(modifiers | lock));
        }
        let _ = connection.flush();
    }
}

fn read_presses(connection: &RustConnection, grabs: &Mutex<HashMap<(u8, u16), u32>>, presses: &UnboundedSender<u32>) {
    while let Ok(event) = connection.wait_for_event() {
        let Event::KeyPress(press) = event else { continue };
        let modifiers = u16::from(press.state) & !(CAPS_LOCK | NUM_LOCK);
        if let Some(id) = grabs.lock().unwrap().get(&(press.detail, modifiers)) {
            let _ = presses.unbounded_send(*id);
        }
    }
}
