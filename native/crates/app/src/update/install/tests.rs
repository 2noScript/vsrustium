use std::process::Command;

use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vsrustium-update-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// An ad-hoc signed bundle around a copy of /usr/bin/true.
fn bundle(dir: &Path, id: &str) -> PathBuf {
    let app = dir.join("VSRustium.app");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::copy("/usr/bin/true", app.join("Contents/MacOS/vsrustium")).unwrap();
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleExecutable</key><string>vsrustium</string></dict></plist>"#
    );
    std::fs::write(app.join("Contents/Info.plist"), plist).unwrap();
    assert!(Command::new("codesign").args(["--force", "-s", "-"]).arg(&app).status().unwrap().success());
    app
}

fn zip(source: &Path, zip: &Path) {
    assert!(Command::new("ditto").args(["-c", "-k", "--keepParent"]).arg(source).arg(zip).status().unwrap().success());
}

#[test]
fn a_zip_with_another_hash_is_refused_before_it_is_extracted() {
    let dir = scratch("hash");
    let app = bundle(&dir.join("new"), "com.rokartur.vsrustium");
    zip(&app, &dir.join("update.zip"));
    let error = verify_download(&dir.join("update.zip"), &"0".repeat(64), &dir, &app).unwrap_err();
    assert!(error.to_string().contains("is not the feed's"), "{error:#}");
    assert!(!dir.join("extracted").exists());
}

#[test]
fn a_zip_without_exactly_one_app_is_refused() {
    let dir = scratch("contents");
    std::fs::create_dir_all(dir.join("payload/a.app")).unwrap();
    std::fs::create_dir_all(dir.join("payload/b.app")).unwrap();
    zip(&dir.join("payload/a.app"), &dir.join("one.zip"));
    let hash = sha256_file(&dir.join("one.zip")).unwrap();
    assert!(Command::new("ditto").args(["-c", "-k"]).arg(dir.join("payload")).arg(dir.join("two.zip")).status().unwrap().success());
    let error = verify_download(&dir.join("two.zip"), &sha256_file(&dir.join("two.zip")).unwrap(), &dir, &dir).unwrap_err();
    assert!(error.to_string().contains("exactly one app bundle"), "{error:#}");
    // One app passes the layout check and reaches the signature check, which an unsigned folder fails.
    let error = verify_download(&dir.join("one.zip"), &hash, &dir, &dir.join("payload/a.app")).unwrap_err();
    assert!(error.to_string().contains("is not signed"), "{error:#}");
}

#[test]
fn an_ad_hoc_signed_app_verifies_no_update() {
    let dir = scratch("adhoc");
    let installed = bundle(&dir.join("installed"), "com.rokartur.vsrustium");
    let candidate = bundle(&dir.join("candidate"), "com.rokartur.vsrustium");
    let error = verify_signature(&candidate, &installed).unwrap_err();
    assert!(error.to_string().contains("not signed with a Developer ID"), "{error:#}");
}

#[test]
fn the_sha256_matches_shasum() {
    let dir = scratch("sha");
    std::fs::write(dir.join("file"), b"abc").unwrap();
    assert_eq!(sha256_file(&dir.join("file")).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

#[test]
fn a_read_only_or_translocated_bundle_cannot_update() {
    let dir = scratch("writable");
    std::fs::create_dir_all(dir.join("VSRustium.app")).unwrap();
    check_writable(&dir.join("VSRustium.app")).unwrap();
    let error = check_writable(Path::new("/System/Applications/Calculator.app")).unwrap_err();
    assert!(error.to_string().starts_with("Cannot update while running on a read-only volume."));
    let translocated = dir.join("AppTranslocation/ABCD/d/VSRustium.app");
    std::fs::create_dir_all(&translocated).unwrap();
    assert!(check_writable(&translocated).is_err());
}

fn app_with(dir: &Path, name: &str, marker: &str) -> PathBuf {
    let app = dir.join(name);
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    std::fs::write(app.join("Contents/marker"), marker).unwrap();
    app
}

fn marker(app: &Path) -> String {
    std::fs::read_to_string(app.join("Contents/marker")).unwrap()
}

#[test]
fn replace_moves_the_update_in_and_the_old_app_aside() {
    let dir = scratch("replace");
    let installed = app_with(&dir, "VSRustium.app", "N");
    let new = app_with(&dir.join("staging"), "VSRustium.app", "N+1");
    replace(&new, &installed, &dir.join(".VSRustium.app.old")).unwrap();
    assert_eq!(marker(&installed), "N+1");
    assert_eq!(marker(&dir.join(".VSRustium.app.old")), "N");
    assert!(!new.exists());
}

#[test]
fn a_failed_move_in_puts_the_installed_app_back() {
    let dir = scratch("rollback");
    let installed = app_with(&dir, "VSRustium.app", "N");
    let aside = dir.join(".VSRustium.app.old");
    let error = replace(&dir.join("missing.app"), &installed, &aside).unwrap_err();
    assert!(format!("{error:#}").contains("the installed app was put back"), "{error:#}");
    assert_eq!(marker(&installed), "N");
    assert!(!aside.exists());
    // An immutable update cannot be renamed, the failure port/tools/update-check uses for the end-to-end rollback.
    let new = app_with(&dir.join("staging"), "VSRustium.app", "N+1");
    assert!(Command::new("chflags").arg("uchg").arg(&new).status().unwrap().success());
    let result = replace(&new, &installed, &aside);
    assert!(Command::new("chflags").arg("nouchg").arg(&new).status().unwrap().success());
    assert!(result.is_err());
    assert_eq!(marker(&installed), "N");
}

#[test]
fn a_test_binary_runs_outside_a_bundle() {
    assert_eq!(running_bundle(), None);
}
