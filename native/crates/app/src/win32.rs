//! Win32 calls on GPUI's windows.

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, WS_EX_TOPMOST,
};

/// The HWND of a GPUI window, which GPUI's Windows platform always has.
pub fn hwnd(window: &Window) -> HWND {
    match HasWindowHandle::window_handle(window).expect("a GPUI window has a handle").as_raw() {
        RawWindowHandle::Win32(handle) => handle.hwnd.get() as HWND,
        handle => unreachable!("GPUI's Windows platform gave {handle:?}"),
    }
}

/// Chromium's HWNDMessageHandler `SetAlwaysOnTop` reads it back from the extended style.
pub fn is_always_on_top(window: &Window) -> bool {
    // SAFETY: a live window's HWND.
    unsafe { GetWindowLongPtrW(hwnd(window), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 }
}

pub fn set_always_on_top(window: &Window, on_top: bool) {
    let after = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
    // SAFETY: a live window's HWND; only the z-order changes.
    unsafe { SetWindowPos(hwnd(window), after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}
