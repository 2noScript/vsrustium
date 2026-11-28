use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{Bounds, TestAppContext, point, size};

use super::*;

#[test]
fn distance_to_rectangle_is_zero_inside_and_euclidean_outside() {
    let bounds = Bounds { origin: point(10., 10.), size: size(20., 10.) };
    assert_eq!(distance_to_rectangle(point(15., 15.), bounds), 0.);
    assert_eq!(distance_to_rectangle(point(5., 15.), bounds), 5.);
    assert_eq!(distance_to_rectangle(point(33., 24.), bounds), 5.);
}

#[test]
fn code_points_format_as_the_reference_writes_them() {
    assert_eq!(code_point_to_hex('\u{2013}'), "U+2013");
    assert_eq!(code_point_to_hex('\u{a0}'), "U+00a0");
    assert_eq!(format_code_point_markdown('\u{2013}'), "`U+2013` \"`\u{2013}`\"");
    assert_eq!(format_code_point_markdown('\u{200b}'), "`U+200b`");
}

#[test]
fn encode_uri_component_keeps_the_unreserved_marks() {
    assert_eq!(encode_uri_component("{\"a\":1}"), "%7B%22a%22%3A1%7D");
    assert_eq!(encode_uri_component("é-_.!~*'()"), "%C3%A9-_.!~*'()");
}

/// contentHoverController.ts runs per code editor: a move over another group's editor hovers that editor, a move
/// off it hides the hover.
#[gpui::test]
fn the_mouse_over_another_groups_editor_shows_its_hover(cx: &mut TestAppContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = crate::theme::load_theme(&[themes], "Dark Modern").unwrap();
    let dir = std::env::temp_dir().join(format!("vsrustium-hover-group-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("User")).unwrap();
    // `nonBasicASCII` highlights the `é`: the unicode highlighter's hover part explains it.
    std::fs::write(dir.join("User/settings.json"), r#"{ "editor.unicodeHighlight.nonBasicASCII": true }"#).unwrap();
    let file = dir.join("a.txt");
    std::fs::write(&file, "café\n").unwrap();
    let settings = Arc::new(Mutex::new(config::service::Settings::load(config::registry::Registry::with_extensions(&[]), dir.join("User"), None)));
    let (workbench, cx) = cx.add_window_view(|window, cx| {
        let mut workbench = Workbench::new(theme, app_root.clone(), None, crate::languages::Languages::new(&[]), settings, crate::host_sync::HostSync::new(std::sync::mpsc::channel().0), cx);
        workbench.open_file(file.clone(), true, window, cx);
        workbench
    });
    workbench.update_in(cx, |workbench, window, cx| drop(workbench.execute_command("workbench.action.splitEditor", vec![], window, cx)));
    cx.run_until_parked();
    let (left, left_id) = workbench.update(cx, |workbench, _| {
        let left = workbench.groups_in_grid_order()[0];
        (left, workbench.with_group(left, |workbench| workbench.editors.active().unwrap().model_id))
    });
    assert_ne!(left_id, workbench.read_with(cx, |workbench, _| workbench.editors.active().unwrap().model_id));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let (content_left, char_width, line_height) = workbench.update_in(cx, |workbench, window, _| {
        workbench.with_group(left, |workbench| {
            let metrics = workbench.editor_metrics(workbench.editors.active().unwrap(), window);
            (metrics.content_left(), metrics.char_width, metrics.line_height)
        })
    });
    let bounds = cx.debug_bounds(format!("text-area-{left_id}").leak()).unwrap();
    let on_char = bounds.origin + point(gpui::px(content_left + 3.25 * char_width), gpui::px(line_height / 2.));
    cx.simulate_mouse_move(on_char, None, gpui::Modifiers::default());
    cx.executor().advance_clock(Duration::from_millis(1000));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    workbench.read_with(cx, |workbench, _| {
        let shown = workbench.content_hover.shown.as_ref().expect("the hover shows");
        assert_eq!((shown.anchor.model_id, shown.anchor.line, shown.anchor.start), (left_id, 0, 3));
        assert!(workbench.content_hover.widget_bounds.get().is_some(), "the other group draws the hover widget");
    });
    cx.simulate_mouse_move(bounds.origin - point(gpui::px(0.), gpui::px(10.)), None, gpui::Modifiers::default());
    cx.run_until_parked();
    workbench.read_with(cx, |workbench, _| assert!(workbench.content_hover.shown.is_none(), "leaving the editor hides its hover"));
    std::fs::remove_dir_all(dir).unwrap();
}
