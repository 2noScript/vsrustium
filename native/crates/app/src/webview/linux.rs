//! No webviews on Linux yet (WebKitGTK is the planned engine): `supported` is false, so callers never make one, and
//! the types below have no values.

use std::convert::Infallible;
use std::path::PathBuf;

use futures::channel::mpsc::UnboundedSender;
use gpui::{Bounds, Pixels, Window};
pub use std::rc::Rc as Retained;
use serde_json::Value;

use super::WebviewEvent;

pub fn supported() -> bool {
    false
}

pub struct Webview {
    never: Infallible,
}

/// The native view of a webview, which `place` shows.
pub struct View {
    never: Infallible,
}

impl Webview {
    pub fn new(_window: &Window, _id: &str, _origin: &str, _extension_id: &str, _pre_dir: PathBuf, _roots: Vec<files::Resource>, _events: UnboundedSender<WebviewEvent>) -> Self {
        unreachable!("no webviews on Linux: callers check `supported`")
    }

    pub fn send(&mut self, _channel: &str, _data: Value) {
        match self.never {}
    }

    pub fn did_become_ready(&mut self) {
        match self.never {}
    }

    pub fn set_local_resource_roots(&self, _roots: Vec<files::Resource>) {
        match self.never {}
    }

    pub fn view(&self) -> View {
        match self.never {}
    }

    pub fn hide(&self) {
        match self.never {}
    }

    pub fn focus(&mut self) {
        match self.never {}
    }

    pub fn clipboard_command(&mut self, _command: &str) {
        match self.never {}
    }

    pub fn take_keyboard(&self) {
        match self.never {}
    }

    pub fn release_keyboard(&self) {
        match self.never {}
    }

    pub fn has_keyboard(&self) -> bool {
        match self.never {}
    }

    pub fn show_find(&self, _styles: &Value, _icons: [String; 3]) {
        match self.never {}
    }

    pub fn hide_find(&self) {
        match self.never {}
    }

    pub fn find(&self, _previous: bool) {
        match self.never {}
    }

    pub fn open_inspector(&self) {
        match self.never {}
    }
}

pub fn place(view: &View, _window: &Window, _bounds: Bounds<Pixels>) {
    match view.never {}
}

pub struct ClipView {
    never: Infallible,
}

impl ClipView {
    pub fn new(_window: &Window, webview: &Webview) -> Retained<Self> {
        match webview.never {}
    }

    pub fn place(&self, _webview: &View, _window: &Window, _bounds: Bounds<Pixels>, _webview_frame: Bounds<Pixels>, _hit_rects: Vec<Bounds<Pixels>>, _hole: Option<Bounds<Pixels>>) {
        match self.never {}
    }

    pub fn hide(&self) {
        match self.never {}
    }

    pub fn remove(&self) {
        match self.never {}
    }
}
