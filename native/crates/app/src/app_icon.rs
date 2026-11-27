//! `window.appIcon`, a VSRustium setting: the Dock icon look, its light or dark rendering following the system
//! appearance. Finder and Launchpad keep the bundle's icon; only `NSApplication.applicationIconImage` changes.

const DEFAULT_LIGHT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/AppIcon-Default.png"));
const DEFAULT_DARK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/AppIcon-Dark.png"));
pub const INVERTED_LIGHT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/AppIconInverted-Default.png"));
pub const INVERTED_DARK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/AppIconInverted-Dark.png"));

/// The PNG the Dock shows for the setting's `look`; `None` is the bundle's own icon (its Assets.car follows the
/// appearance itself), which a run outside VSRustium.app does not have.
pub fn image(look: &str, dark: bool, bundled: bool) -> Option<&'static [u8]> {
    match (look, dark) {
        ("inverted", false) => Some(INVERTED_LIGHT),
        ("inverted", true) => Some(INVERTED_DARK),
        _ if bundled => None,
        (_, false) => Some(DEFAULT_LIGHT),
        (_, true) => Some(DEFAULT_DARK),
    }
}

/// Sets the Dock icon; `None` restores the bundle's.
#[cfg(not(test))]
pub fn set(image: Option<&[u8]>) {
    use objc2::AllocAnyThread;
    let mtm = objc2::MainThreadMarker::new().expect("the Dock icon is set on the main thread");
    let image = image.map(|png| {
        let data = objc2_foundation::NSData::with_bytes(png);
        objc2_app_kit::NSImage::initWithData(objc2_app_kit::NSImage::alloc(), &data).expect("build.rs renders readable PNGs")
    });
    // SAFETY: on the main thread, with a valid image or nil.
    unsafe { objc2_app_kit::NSApplication::sharedApplication(mtm).setApplicationIconImage(image.as_deref()) };
}

/// Tests run off the main thread without an NSApplication; the workbench's `app_icon` records the swap.
#[cfg(test)]
pub fn set(_image: Option<&[u8]>) {}
