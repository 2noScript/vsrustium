use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use config::registry::Registry;
use config::service::Settings;
use exthost::extension_management::Job;
use exthost::gallery::test_support::{gallery_entry, serve_gallery};
use exthost::gallery::{Gallery, extension_key};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::json;

use crate::host_sync::{HostMessage, HostSync};
use crate::languages::Languages;
use crate::workbench::Workbench;

struct Fixture {
    dir: PathBuf,
    messages: Receiver<HostMessage>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A workbench on a fake gallery of `entries` (id, dependencies, pack) with signature checks off; the downloads of
/// `entries` are in the cache already, and the host is a channel the test reads its jobs from.
fn workbench_on_gallery<'a>(name: &str, entries: &[(&str, &[&str], &[&str])], cx: &'a mut TestAppContext) -> (Fixture, gpui::Entity<Workbench>, &'a mut VisualTestContext) {
    let dir = std::env::temp_dir().join(format!("code-gpui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let user = dir.join("data/User");
    std::fs::create_dir_all(&user).unwrap();
    std::fs::write(user.join("settings.json"), r#"{ "extensions.verifySignature": false }"#).unwrap();
    let served = entries.iter().map(|(id, dependencies, pack)| (id.to_string(), gallery_entry(id, dependencies, pack))).collect();
    let gallery = Gallery { service_url: serve_gallery(served), product_version: crate::VERSION.clone() };
    let downloads = dir.join("data/CachedExtensionVSIXs");
    std::fs::create_dir_all(&downloads).unwrap();
    for (id, _, _) in entries {
        let extension = gallery.installable_extension(id, None, false).unwrap();
        std::fs::write(downloads.join(extension_key(&extension).to_lowercase()), b"").unwrap();
    }
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = crate::theme::load_theme(&[themes], "Dark Modern").unwrap();
    let settings = Arc::new(Mutex::new(Settings::load(Registry::with_extensions(&[]), user, None)));
    let (sender, messages) = std::sync::mpsc::channel();
    let (workbench, cx) = cx.add_window_view(|_, cx| {
        let mut workbench = Workbench::new(theme, app_root, None, Languages::new(&[]), settings, HostSync::new(sender), cx);
        workbench.gallery_url = gallery.service_url;
        workbench.trust_publishers(&[("a".into(), "Red Hat".into())]);
        workbench
    });
    (Fixture { dir, messages }, workbench, cx)
}

/// The jobs sent to the host: a gallery install by its id, a VSIX install as `vsix`.
fn sent_jobs(messages: &Receiver<HostMessage>) -> Vec<String> {
    let mut jobs = Vec::new();
    for message in messages.try_iter() {
        match message.extensions {
            Some((Job::InstallGallery(_, extension), _)) => jobs.push(extension.id),
            Some((Job::InstallVsix(_), _)) => jobs.push("vsix".into()),
            _ => {}
        }
    }
    jobs
}

fn write_vsix(dir: &Path, dependencies: &[&str], pack: &[&str]) -> PathBuf {
    let manifest = json!({ "name": "root", "publisher": "a", "version": "1.0.0", "engines": { "vscode": "^1.0.0" }, "extensionDependencies": dependencies, "extensionPack": pack }).to_string();
    let vsix = dir.join("root.vsix");
    std::fs::write(&vsix, exthost::zip::write_stored(&[("extension/package.json", manifest.as_bytes())])).unwrap();
    vsix
}

/// abstractExtensionManagementService.ts `installExtensions`: a VSIX's dependencies and pack members come from the
/// gallery and install before it.
#[gpui::test]
fn the_dependencies_and_pack_of_a_vsix_install_before_it(cx: &mut TestAppContext) {
    let entries: &[(&str, &[&str], &[&str])] = &[("a.dep", &[], &[]), ("a.member", &[], &[])];
    let (fixture, workbench, cx) = workbench_on_gallery("vsix-dependencies", entries, cx);
    let vsix = write_vsix(&fixture.dir, &["a.dep"], &["a.member"]);
    workbench.update(cx, |workbench, cx| drop(workbench.install_vsixs(vec![vsix], false, cx)));
    cx.run_until_parked();
    assert_eq!(sent_jobs(&fixture.messages), ["a.dep", "a.member", "vsix"]);
}

/// A VSIX ignores its dependencies and pack when the gallery cannot resolve them.
#[gpui::test]
fn a_vsix_installs_alone_when_the_gallery_fails(cx: &mut TestAppContext) {
    let (fixture, workbench, cx) = workbench_on_gallery("vsix-no-gallery", &[], cx);
    let vsix = write_vsix(&fixture.dir, &["a.dep"], &[]);
    workbench.update(cx, |workbench, cx| {
        workbench.gallery_url = "http://127.0.0.1:1".into();
        drop(workbench.install_vsixs(vec![vsix], false, cx));
    });
    cx.run_until_parked();
    assert_eq!(sent_jobs(&fixture.messages), ["vsix"]);
}

/// `installFromGallery` then `installExtensions`: dependencies and pack members install before the extension.
#[gpui::test]
fn a_gallery_install_brings_its_dependencies_and_pack_first(cx: &mut TestAppContext) {
    let entries: &[(&str, &[&str], &[&str])] = &[("a.root", &["a.dep"], &["a.member"]), ("a.dep", &["a.leaf"], &[]), ("a.member", &[], &[]), ("a.leaf", &[], &[])];
    let (fixture, workbench, cx) = workbench_on_gallery("gallery-dependencies", entries, cx);
    workbench.update(cx, |workbench, cx| drop(workbench.install_from_gallery("a.root".into(), None, false, cx)));
    cx.run_until_parked();
    assert_eq!(sent_jobs(&fixture.messages), ["a.dep", "a.leaf", "a.member", "a.root"]);
}
