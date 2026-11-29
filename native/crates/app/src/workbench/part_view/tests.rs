use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use config::registry::Registry;
use config::service::Settings;
use config::workspace::Workspace;
use exthost::scan::scan_extension;
use gpui::{Modifiers, ScrollDelta, ScrollWheelEvent, TestAppContext, VisualTestContext, point};

use crate::host_sync::HostSync;
use crate::languages::Languages;
use crate::theme::load_theme;
use crate::workbench::Workbench;
use crate::workbench::layout::Part;
use crate::workbench::list_scroll::ListId;

/// A folder of 200 files, expanded in the Explorer.
fn explorer(cx: &mut TestAppContext) -> (PathBuf, gpui::Entity<Workbench>, &mut VisualTestContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = load_theme(&[themes], "Dark Modern").unwrap();
    let dir = std::env::temp_dir().join(format!("code-gpui-part-view-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("User")).unwrap();
    for index in 0..200 {
        std::fs::write(dir.join(format!("f{index:03}.txt")), "").unwrap();
    }
    let folder = dir.clone();
    let settings = Arc::new(Mutex::new(Settings::load(Registry::with_extensions(&[]), dir.join("User"), None)));
    let (workbench, cx) = cx.add_window_view(|_, cx| {
        let mut workbench = Workbench::new(theme, app_root.clone(), Some(Workspace::folder(folder.clone())), Languages::new(&[]), settings.clone(), HostSync::new(std::sync::mpsc::channel().0), cx);
        workbench.skip_dialogs = true;
        workbench
    });
    cx.run_until_parked();
    (dir, workbench, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| drop(window.draw(cx)));
}

fn side_bar_renders(workbench: &gpui::Entity<Workbench>, cx: &mut VisualTestContext) -> usize {
    workbench.read_with(cx, |workbench, cx| workbench.part_view_entity(Part::SideBar).expect("the side bar draws").read(cx).renders)
}

/// A frame with nothing changed reuses the side bar; a change of the workbench draws it again; a scroll of the
/// Explorer draws the side bar again without notifying the workbench, so the other parts can stay cached.
#[gpui::test]
fn the_side_bar_draws_again_on_a_workbench_change_and_its_own_scroll_only(cx: &mut TestAppContext) {
    let (dir, workbench, cx) = explorer(cx);
    let notified = Rc::new(Cell::new(0));
    let _observer = {
        let notified = notified.clone();
        cx.update(|_, cx| cx.observe(&workbench, move |_, _| notified.set(notified.get() + 1)))
    };
    draw(cx);
    let renders = side_bar_renders(&workbench, cx);
    draw(cx);
    assert_eq!(side_bar_renders(&workbench, cx), renders, "an unchanged frame reuses the side bar");

    workbench.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    draw(cx);
    assert!(side_bar_renders(&workbench, cx) > renders, "a workbench change draws the side bar");
    // The pointer enters the pane first: the hover change notifies the workbench, as upstream's does a CSS repaint.
    let bounds = workbench.read_with(cx, |workbench, _| workbench.list_scroller(ListId::Explorer).bounds());
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    cx.run_until_parked();
    draw(cx);
    cx.run_until_parked();

    let (renders, notifications) = (side_bar_renders(&workbench, cx), notified.get());
    cx.simulate_event(ScrollWheelEvent { position: bounds.center(), delta: ScrollDelta::Lines(point(0., -1.)), modifiers: Modifiers::none(), ..Default::default() });
    cx.run_until_parked();
    draw(cx);
    assert_eq!(workbench.read_with(cx, |workbench, _| workbench.list_scroller(ListId::Explorer).position().y), 50.);
    assert!(side_bar_renders(&workbench, cx) > renders, "the scroll draws the side bar");
    assert_eq!(notified.get(), notifications, "the scroll leaves the workbench unnotified");
    std::fs::remove_dir_all(dir).unwrap();
}
