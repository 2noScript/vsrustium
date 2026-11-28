use super::super::Workbench;
use gpui::{FontWeight, px, size};
use std::path::Path;

/// The title toolbar's boxes in the reference's DOM at 1024x768 with no folder (port/tools/ref-dom): New Terminal at
/// 841, its profile chevron 3px over it at 860, Split at 880 and the "..." at 932.
#[gpui::test]
fn the_title_toolbar_sits_where_the_reference_lays_it_out(cx: &mut gpui::TestAppContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = crate::theme::load_theme(&[themes], "Dark Modern").unwrap();
    let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root.clone(), None, crate::languages::Languages::new(&[]), crate::default_settings(), crate::host_sync::HostSync::new(std::sync::mpsc::channel().0), cx));
    cx.simulate_resize(size(px(1024.), px(768.)));
    workbench.update_in(cx, |workbench, window, cx| workbench.execute_command("workbench.action.terminal.new", Vec::new(), window, cx));
    cx.run_until_parked();
    let boxes: Vec<f32> = ["terminal-new", "terminal-new-profile", "terminal-split", "terminal-more"].into_iter().map(|name| f32::from(cx.debug_bounds(name).unwrap().origin.x)).collect();
    assert_eq!(boxes, [841., 860., 880., 932.]);
}

/// terminalTabsList.ts: a row 4px in from the pane's edges (modernUI padding.css) with 8px padding (tabs.css), and its label
/// one line of text, `┌ $(terminal) zsh`, so the icon follows the prefix's space.
#[gpui::test]
fn a_tab_row_is_inset_and_its_label_is_one_line_of_text(cx: &mut gpui::TestAppContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = crate::theme::load_theme(&[themes], "Dark Modern").unwrap();
    let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root.clone(), None, crate::languages::Languages::new(&[]), crate::default_settings(), crate::host_sync::HostSync::new(std::sync::mpsc::channel().0), cx));
    cx.simulate_resize(size(px(1024.), px(768.)));
    workbench.update_in(cx, |workbench, window, cx| workbench.execute_command("workbench.action.terminal.new", Vec::new(), window, cx));
    workbench.update_in(cx, |workbench, window, cx| workbench.execute_command("workbench.action.terminal.split", Vec::new(), window, cx));
    cx.run_until_parked();
    let list = cx.debug_bounds("terminal-tabs").unwrap();
    let row = cx.debug_bounds("terminal-tab-row").unwrap();
    let prefix = cx.debug_bounds("terminal-tab-prefix").unwrap();
    let icon = cx.debug_bounds("terminal-tab-icon").unwrap();
    assert_eq!(f32::from(list.right() - row.right()), 4.);
    assert_eq!(f32::from(prefix.origin.x - row.origin.x), 8.);
    assert_eq!(icon.origin.x, prefix.right());
}

/// The quiet-fail ui-pair: a 710px panel fits 97 columns in the reference, Menlo 12 at 2x taking 14 device pixels.
#[test]
fn columns_divide_by_the_rendered_cell_not_the_advance() {
    let metrics = super::grid::CellMetrics { family: "Menlo".into(), font_size: 12., bold_weight: FontWeight::BOLD, normal_weight: FontWeight::NORMAL, line_height: 1., letter_spacing: 0., cell_width: 7., cell_height: 16., descent: 3.3, scale: 2. };
    assert_eq!(metrics.grid_size(710. - super::grid::GUTTER - super::grid::SCROLLBAR_WIDTH_MODERN, 196.), (97, 12));
}
