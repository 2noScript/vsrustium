//! shortcut: no WebView2 yet, so `supported` is false and the views show their fallback; port/ledger.md M24 row
//! app/src/webview.rs:11 (webview2-com).

use std::path::PathBuf;

use futures::channel::mpsc::UnboundedSender;
use gpui::{Bounds, Pixels, Window};
use serde_json::Value;

pub use std::rc::Rc as Retained;

use super::WebviewEvent;

pub enum View {}

pub enum Webview {}

pub enum ClipView {}

pub fn supported() -> bool {
    false
}

impl Webview {
    pub fn new(_window: &Window, _id: &str, _origin: &str, _extension_id: &str, _pre_dir: PathBuf, _roots: Vec<files::Resource>, _events: UnboundedSender<WebviewEvent>) -> Self {
        unreachable!("webview::supported() is false on Windows")
    }

    pub fn send(&mut self, _channel: &str, _data: Value) {
        match *self {}
    }

    pub fn did_become_ready(&mut self) {
        match *self {}
    }

    pub fn set_local_resource_roots(&self, _roots: Vec<files::Resource>) {
        match *self {}
    }

    pub fn view(&self) -> View {
        match *self {}
    }

    pub fn hide(&self) {
        match *self {}
    }

    pub fn focus(&mut self) {
        match *self {}
    }

    pub fn clipboard_command(&mut self, _command: &str) {
        match *self {}
    }

    pub fn take_keyboard(&self) {
        match *self {}
    }

    pub fn release_keyboard(&self) {
        match *self {}
    }

    pub fn has_keyboard(&self) -> bool {
        match *self {}
    }

    pub fn show_find(&self, _styles: &Value, _icons: [String; 3]) {
        match *self {}
    }

    pub fn hide_find(&self) {
        match *self {}
    }

    pub fn find(&self, _previous: bool) {
        match *self {}
    }

    pub fn open_inspector(&self) {
        match *self {}
    }
}

pub fn place(view: &View, _window: &Window, _bounds: Bounds<Pixels>) {
    match *view {}
}

impl ClipView {
    pub fn hide(&self) {
        match *self {}
    }

    pub fn remove(&self) {
        match *self {}
    }

    pub fn new(_window: &Window, webview: &Webview) -> Retained<Self> {
        match *webview {}
    }

    pub fn place(&self, _webview: &View, _window: &Window, _bounds: Bounds<Pixels>, _webview_frame: Bounds<Pixels>, _hit_rects: Vec<Bounds<Pixels>>, _hole: Option<Bounds<Pixels>>) {
        match *self {}
    }
}
