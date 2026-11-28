//! platform/product: product.json of the VS Code tree with the port's overlay (port/product.json) over it, or the app
//! bundle's product.json (package-app merged the overlay into it), read once at startup, with package.json's version
//! when product.json has none (product.ts). Before `load` (tests, early startup) the overlay alone answers.

use std::path::Path;
use std::sync::{LazyLock, OnceLock};

use serde_json::Value;

static PRODUCT: OnceLock<Value> = OnceLock::new();
static OVERLAY: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../../../../port/product.json")).expect("port/product.json is JSON"));

/// Reads `<root>/product.json`, port/product.json over it unless `bundled`, and `<root>/package.json`; a missing or
/// broken file leaves the built-in defaults.
pub fn load(root: &Path, bundled: bool) {
    let read = |name: &str| std::fs::read(root.join(name)).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let mut product = read("product.json").unwrap_or_else(|| Value::Object(Default::default()));
    for (key, value) in OVERLAY.as_object().expect("port/product.json is a JSON object").iter().filter(|_| !bundled) {
        product[key] = value.clone();
    }
    if product["version"].is_null() {
        if let Some(version) = read("package.json").map(|package| package["version"].clone()) {
            product["version"] = version;
        }
    }
    let _ = PRODUCT.set(product);
}

pub fn get(key: &str) -> &'static Value {
    &PRODUCT.get().unwrap_or(&OVERLAY)[key]
}

pub fn name_long() -> &'static str {
    get("nameLong").as_str().expect("port/product.json has nameLong")
}

pub fn name_short() -> &'static str {
    get("nameShort").as_str().expect("port/product.json has nameShort")
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_checkout_product() {
        super::load(std::path::Path::new(env!("VSCODE_SRC")), false);
        assert_eq!(super::name_long(), "VSRustium");
        assert_eq!(super::name_short(), "VSRustium");
        assert_eq!(super::get("urlProtocol"), "vsrustium");
        assert_eq!(super::get("darwinBundleIdentifier"), "com.rokartur.vsrustium");
        assert!(super::get("version").as_str().is_some_and(|version| version.starts_with("1.147")));
    }
}
