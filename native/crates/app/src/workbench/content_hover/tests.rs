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

/// A window with `a.txt` open and the workspace folder to remove.
fn open<'a>(cx: &'a mut TestAppContext, name: &str) -> (gpui::Entity<Workbench>, &'a mut gpui::VisualTestContext, std::path::PathBuf) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = crate::theme::load_theme(&[themes], "Dark Modern").unwrap();
    let dir = std::env::temp_dir().join(format!("vsrustium-hover-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("User")).unwrap();
    let file = dir.join("a.txt");
    std::fs::write(&file, "text\n").unwrap();
    let settings = Arc::new(Mutex::new(config::service::Settings::load(config::registry::Registry::with_extensions(&[]), dir.join("User"), None)));
    let (workbench, cx) = cx.add_window_view(|window, cx| {
        let mut workbench = Workbench::new(theme, app_root.clone(), None, crate::languages::Languages::new(&[]), settings, crate::host_sync::HostSync::new(std::sync::mpsc::channel().0), cx);
        workbench.open_file(file.clone(), true, window, cx);
        workbench
    });
    cx.simulate_resize(size(gpui::px(1600.), gpui::px(900.)));
    (workbench, cx, dir)
}

/// A keyboard hover over the first word holding `markdown`, laid out.
fn show_markdown(workbench: &gpui::Entity<Workbench>, cx: &mut gpui::VisualTestContext, markdown: &str) {
    workbench.update(cx, |workbench, cx| {
        let model_id = workbench.editors.active().unwrap().model_id;
        let (start, end) = (Position::new(0, 0), Position::new(0, 4));
        let part = Part { participant: Participant::Markdown, ordinal: 0, start, end, content: PartContent::Markdown(vec![json!({ "value": markdown })]) };
        let anchor = Anchor { model_id, line: 0, start: 0, end: 4 };
        workbench.set_content_hover_result(Some(Shown { anchor, parts: vec![part], complete: true, keyboard: true, initial_mouse: None, closest_distance: None, scroll: (0., 0.) }), cx);
    });
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
}

/// resizableContentWidget.ts: below the line the east and south sashes resize the hover, within its contents'
/// width (`minSize`); the size holds until a new result lays the hover out again, and stays `_lastDimensions`.
#[gpui::test]
fn the_sashes_resize_the_hover_until_its_next_result(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton};
    let (workbench, cx, dir) = open(cx, "resize");
    let paragraphs: Vec<String> = (1..=30).map(|n| format!("paragraph {n} {}", "lorem ipsum ".repeat(6))).collect();
    let markdown = paragraphs.join("\n\n");
    let drawn = |cx: &mut gpui::VisualTestContext| {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let bounds = workbench.read_with(cx, |workbench, _| workbench.content_hover.widget_bounds.get()).expect("the hover draws");
        (bounds.size.width + 2., bounds.size.height + 2.)
    };
    let drag = |cx: &mut gpui::VisualTestContext, sash: &'static str, by: gpui::Point<gpui::Pixels>| {
        let from = cx.debug_bounds(sash).expect("the sash draws").center();
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(from + by, Some(MouseButton::Left), Modifiers::none());
        cx.simulate_mouse_up(from + by, MouseButton::Left, Modifiers::none());
    };
    show_markdown(&workbench, cx, &markdown);
    let (width, height) = drawn(cx);
    assert!(cx.debug_bounds("content-hover-sash-s").is_some() && cx.debug_bounds("content-hover-sash-n").is_none(), "below the line: no north sash");
    let south = cx.debug_bounds("content-hover-sash-s").unwrap().center();
    cx.simulate_mouse_move(south, None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(workbench.read_with(cx, |workbench, _| workbench.content_hover.hovered_sash), Some(1), "sash.hoverBorder after workbench.sash.hoverDelay");
    drag(cx, "content-hover-sash-s", point(gpui::px(0.), gpui::px(-54.)));
    assert_eq!(drawn(cx), (width, height - 54.));
    drag(cx, "content-hover-sash-e", point(gpui::px(-40.), gpui::px(0.)));
    assert_eq!(drawn(cx), (width - 40., height - 54.));
    drag(cx, "content-hover-sash-e", point(gpui::px(-2000.), gpui::px(0.)));
    assert_eq!(drawn(cx).0, 150., "minSize: the contents are wider than contentHoverWidget.ts' 150");
    assert!(workbench.read_with(cx, |workbench, _| workbench.content_hover.shown.is_some()), "dragging keeps the hover");
    show_markdown(&workbench, cx, &markdown);
    assert_eq!(drawn(cx), (width, height));
    assert_eq!(workbench.read_with(cx, |workbench, _| workbench.content_hover.last_size), (150., height - 54.));
    std::fs::remove_dir_all(dir).unwrap();
}

/// hoverCopyButton.ts `_copyContent`: the part's text goes to the clipboard and aria.ts `status` reads it out.
#[gpui::test]
fn the_copy_button_copies_the_part_and_announces_it(cx: &mut TestAppContext) {
    let (workbench, cx, dir) = open(cx, "copy");
    show_markdown(&workbench, cx, "some **docs**");
    let button = cx.debug_bounds("content-hover-copy-0").expect("the copy button draws").center();
    cx.simulate_click(button, gpui::Modifiers::none());
    assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("some docs"));
    let status = workbench.read_with(cx, |workbench, _| workbench.accessibility.status.clone().map(|(message, _)| message));
    assert_eq!(status.as_deref(), Some("Copied to clipboard"));
    std::fs::remove_dir_all(dir).unwrap();
}
