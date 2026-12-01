//! Retained Mode against full renders. `GPUI_RETENTION_CHECK=1 cargo test -p app` draws every frame each test draws
//! a second time from scratch once it is settled and fails the test where the two differ (vendor gpui
//! `fast/retained.rs` `check_settled_frames`); this test checks that the comparison sees a view whose state changed without a notify.

use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px, rgb};
use std::{cell::Cell, rc::Rc};

struct Swatch(Rc<Cell<u32>>);

impl Render for Swatch {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(10.)).bg(rgb(self.0.get()))
    }
}

struct Pair {
    stale: Entity<Swatch>,
    other: Entity<Swatch>,
}

impl Render for Pair {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().child(self.stale.clone()).child(self.other.clone())
    }
}

#[gpui::test]
fn a_view_changed_without_a_notify_differs_from_a_full_render(cx: &mut TestAppContext) {
    // The check under GPUI_RETENTION_CHECK=1 fails this test's deliberately stale frame first.
    if std::env::var("GPUI_RETENTION_CHECK").is_ok_and(|value| value == "1") {
        return;
    }
    let color = Rc::new(Cell::new(0xFF0000));
    let stale = cx.new(|_| Swatch(color.clone()));
    let other = cx.new(|_| Swatch(Rc::new(Cell::new(0x00FF00))));
    let (_, cx) = cx.add_window_view(|_, _| Pair { stale: stale.clone(), other: other.clone() });
    color.set(0x0000FF);
    other.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let difference = cx.update(|window, cx| window.retained_frame_difference(cx));
    assert!(difference.is_some(), "the swatch read its color outside GPUI and kept its last frame");
    stale.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(cx.update(|window, cx| window.retained_frame_difference(cx)), None);
}
