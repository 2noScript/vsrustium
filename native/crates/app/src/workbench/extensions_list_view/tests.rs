use std::path::Path;

use exthost::scan::{ScannedExtension, scan_extension};
use gpui::TestAppContext;
use serde_json::json;

use crate::extension_enablement::EnablementState;
use crate::extensions_model::{Extension, ExtensionState};
use crate::host_sync::HostSync;
use crate::languages::Languages;
use crate::menus::MenuAction;
use crate::theme::load_theme;
use crate::workbench::Workbench;

#[test]
fn only_a_stable_build_installs_the_release_version_first() {
    let install = |quality| {
        let _quality = crate::product::test_quality::set(quality);
        let button = super::install_dropdown("pub.ext".into(), true);
        let [MenuAction::Command { id, title, .. }] = button.dropdown.as_slice() else { panic!("one dropdown command") };
        (button.label, button.args[1].clone(), id.clone(), title.clone())
    };
    assert_eq!(install(Some("stable")), ("Install".into(), json!(false), "extensions.installPreRelease".into(), "Install Pre-Release Version".into()));
    for quality in [Some("insider"), None] {
        assert_eq!(install(quality), ("Install Pre-Release".into(), json!(true), "extensions.install".into(), "Install Release Version".into()));
    }
}

/// extensionsActions.ts `ManageExtensionAction.getActionGroups`: after enablement, auto update and uninstall come the
/// `MenuId.ExtensionContext` groups, the workbench's Copy and Settings items with an extension's `extension/context`
/// item read with the extension's keys.
#[gpui::test]
fn the_manage_menu_lists_the_extension_context_menu(cx: &mut TestAppContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = load_theme(&[themes], "Dark Modern").unwrap();
    let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root.clone(), None, Languages::new(&[]), crate::default_settings(), HostSync::new(std::sync::mpsc::channel().0), cx));
    let contributor = ScannedExtension {
        id: "test.contributor".into(),
        location: app_root.clone(),
        description: json!({ "contributes": {
            "commands": [{ "command": "c.report", "title": "Report Extension" }, { "command": "c.other", "title": "Other Extension" }],
            "menus": { "extension/context": [
                { "command": "c.report", "group": "4_port", "when": "extension == test.configured && extensionStatus == installed" },
                { "command": "c.other", "group": "4_port", "when": "extension == test.other" }
            ] }
        } }),
    };
    let configured = Extension {
        local: Some(ScannedExtension { id: "test.configured".into(), location: app_root.clone(), description: json!({ "contributes": { "configuration": {} } }) }),
        gallery: None,
        state: ExtensionState::Installed,
        enablement: EnablementState::EnabledGlobally,
        running: true,
        restart_required: false,
    };
    let builtin = Extension { local: Some(ScannedExtension { id: "vscode.emmet".into(), location: app_root.clone(), description: json!({ "isBuiltin": true }) }), ..configured.clone() };
    workbench.update(cx, |workbench, _| {
        workbench.menus.extend(crate::menus::extension_menus(&[contributor]));
        workbench.extensions_viewlet.installed = vec![configured.local.clone().unwrap(), builtin.local.clone().unwrap()];
    });
    let mut menu = |extension: &Extension| {
        let actions = workbench.update_in(cx, |workbench, window, _| workbench.manage_extension_actions(extension, window));
        actions.iter().map(|action| match action {
            MenuAction::Command { title, enabled: true, .. } => title.clone(),
            MenuAction::Command { title, enabled: false, .. } => format!("{title} (disabled)"),
            MenuAction::Separator => "---".into(),
            MenuAction::Submenu { title, .. } => title.clone(),
        }).collect::<Vec<_>>()
    };
    let enablement = ["Enable (disabled)", "Enable (Workspace) (disabled)", "---", "Disable", "Disable (Workspace) (disabled)", "---"];
    let context = ["---", "Copy", "Copy Extension ID", "---", "Settings"];
    assert_eq!(menu(&configured), [&enablement[..], &["Auto Update", "---", "Install Specific Version... (disabled)", "Uninstall"], &context[..], &["---", "Report Extension"]].concat());
    assert_eq!(menu(&builtin), [&enablement[..], &["Install Specific Version... (disabled)", "Uninstall (disabled)", "---", "Copy", "Copy Extension ID"]].concat());
}
