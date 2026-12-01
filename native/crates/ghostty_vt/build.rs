//! Builds libghostty-vt from its pinned release with Zig, or links a prebuilt one from `GHOSTTY_VT_LIB_DIR`.

use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

const VERSION: &str = "1.0.2";
const SOURCE_SHA256: &str = "1dcafa8a3357f3a6bbf4f2696e61de611400c5469518716793dfffd35f008b3e";
const DEPS_SHA256: &str = "c56156dbea82fdf71f13bf0d704cdf4393b6a04208d7f9691e0d7f60c7f9ca4d";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=GHOSTTY_VT_LIB_DIR");
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    let target = std::env::var("TARGET").unwrap();
    let lib_dir = match std::env::var_os("GHOSTTY_VT_LIB_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => build(&target),
    };
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    // Zig names the Windows static archive apart from the DLL's import library.
    let name = if target.contains("windows") { "ghostty-vt-static" } else { "ghostty-vt" };
    println!("cargo:rustc-link-lib=static={name}");
    if target.contains("windows") {
        println!("cargo:rustc-link-lib=dylib=ntdll");
    }
}

fn build(target: &str) -> PathBuf {
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let prefix = out.join("install");
    let source = fetch(&out, &format!("libghostty-vt-{VERSION}.tar.gz"), SOURCE_SHA256);
    keep_variation_selectors_after_modifier_bases(&source);
    let deps = fetch(&out, &format!("libghostty-vt-{VERSION}-deps.tar.gz"), DEPS_SHA256);
    let status = Command::new("zig")
        .current_dir(&source)
        .args(["build", "-Doptimize=ReleaseFast", "-Dcpu=baseline"])
        .arg(format!("-Dtarget={}", zig_target(target)))
        .arg("--system")
        .arg(&deps)
        .arg("--prefix")
        .arg(&prefix)
        .arg("--cache-dir")
        .arg(out.join("zig-cache"))
        .status()
        .unwrap_or_else(|error| panic!("zig 0.17 builds libghostty-vt and must be on PATH: {error}"));
    assert!(status.success(), "zig build of libghostty-vt {VERSION} failed");
    prefix.join("lib")
}

/// Downloads a release tarball, checks it against its SHA256SUMS entry and unpacks it into `out`.
fn fetch(out: &Path, file: &str, sha256: &str) -> PathBuf {
    let tarball = out.join(file);
    let url = format!("https://release.files.ghostty.org/libghostty-vt/{VERSION}/{file}");
    let status = Command::new("curl").args(["-sSfL", "--retry", "3", "-o"]).arg(&tarball).arg(&url).status().expect("curl downloads libghostty-vt");
    assert!(status.success(), "downloading {url} failed");
    let digest = Sha256::digest(std::fs::read(&tarball).unwrap());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(hex, sha256, "{file} does not match its pinned SHA-256");
    let status = Command::new("tar").arg("-xzf").arg(&tarball).arg("-C").arg(out).status().expect("tar unpacks libghostty-vt");
    assert!(status.success(), "unpacking {file} failed");
    out.join(file.trim_end_matches(".tar.gz"))
}

/// Ghostty 1.0.2 drops VS16 after an emoji modifier base (U+270C, U+1F44D) outside mode 2027, as uucode gives
/// those `emoji_modifier_base` rather than `extended_pictographic`; xterm.js keeps it, so copied text keeps it.
fn keep_variation_selectors_after_modifier_bases(source: &Path) {
    let file = source.join("src/terminal/Terminal.zig");
    let zig = std::fs::read_to_string(&file).unwrap();
    let check = "const emoji = prev_props.grapheme_break == .extended_pictographic;";
    assert_eq!(zig.matches(check).count(), 1, "Terminal.zig changed: revisit the VS16 patch");
    let fixed = "const emoji = prev_props.grapheme_break == .extended_pictographic or prev_props.grapheme_break == .emoji_modifier_base;";
    std::fs::write(&file, zig.replace(check, fixed)).unwrap();
}

/// Zig 0.17 cannot compile the bundled C++ (simdutf, highway) against cargo-xwin's MSVC SDK, so an MSVC cross
/// build links the GNU target's archive: lld-link takes it, Microsoft link.exe rejects its COMDATs (LNK1143).
fn zig_target(target: &str) -> String {
    let arch = target.split('-').next().unwrap();
    if target.ends_with("apple-darwin") {
        let deployment = std::env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| "12.0".into());
        return format!("{arch}-macos.{deployment}");
    }
    if target.ends_with("linux-gnu") {
        return format!("{arch}-linux-gnu");
    }
    if target.ends_with("windows-msvc") && cfg!(windows) {
        return format!("{arch}-windows-msvc");
    }
    if target.contains("windows") {
        return format!("{arch}-windows-gnu");
    }
    panic!("no libghostty-vt build for {target}");
}
