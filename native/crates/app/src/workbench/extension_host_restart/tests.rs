use std::path::Path;

use exthost::proposed_api::{Environment, ProposedApi};
use exthost::scan::{ScannedExtension, scan_extension};
use gpui::TestAppContext;
use serde_json::json;

use crate::host_sync::HostSync;
use crate::languages::Languages;
use crate::theme::load_theme;
use crate::workbench::Workbench;

#[gpui::test]
fn a_host_restart_gives_the_extensions_the_proposals_its_window_allows(cx: &mut TestAppContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let theme = load_theme(&[scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap()], "Dark Modern").unwrap();
    let dir = std::env::temp_dir().join(format!("code-gpui-restart-proposals-{}", std::process::id()));
    let settings = std::sync::Arc::new(std::sync::Mutex::new(config::service::Settings::load(config::registry::Registry::with_extensions(&[]), dir.join("User"), None)));
    let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root.clone(), None, Languages::new(&[]), settings, HostSync::new(std::sync::mpsc::channel().0), cx));
    let running = workbench.update(cx, |workbench, _| {
        let stable = Environment { is_built: true, is_extension_development: false, quality: Some("stable"), enabled_proposed_api: None };
        workbench.proposed_api = ProposedApi::new(&stable, &json!({ "vscode.sample": ["activeComment"] }));
        let description = json!({ "identifier": { "value": "vscode.sample" }, "isBuiltin": true, "enabledApiProposals": ["activeComment", "agentEditorComments"] });
        workbench.extensions_viewlet.builtins = vec![ScannedExtension { id: "vscode.sample".into(), location: dir.clone(), description }];
        workbench.extensions_to_run()
    });
    assert_eq!(running[0].description["enabledApiProposals"], json!(["activeComment"]));
}
