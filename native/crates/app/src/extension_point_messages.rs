//! The collector messages of the extension points whose workbench handler only validates: the port has no other
//! use for their values in the window, or reads them elsewhere.

use std::path::{Path, PathBuf};

use exthost::scan::ScannedExtension;
use serde_json::Value;

use crate::notifications::Severity;

/// Reports every point's messages for the running extensions.
pub fn report(extensions: &[ScannedExtension]) {
    json_validation(extensions);
    json_validation_registry(extensions);
}

/// jsonValidationExtensionPoint.ts `configurationExtPoint` handler; a value that is not an array ends the handler.
fn json_validation(extensions: &[ScannedExtension]) {
    for extension in extensions {
        let Some(value) = extension.description["contributes"].get("jsonValidation") else { continue };
        let report = |severity, message| crate::perf::extension_point_message(&extension.id, severity, message);
        let Some(entries) = value.as_array() else {
            report(Severity::Error, "'configuration.jsonValidation' must be a array".into());
            return;
        };
        for entry in entries {
            let file_match = &entry["fileMatch"];
            if !file_match.is_string() && !file_match.as_array().is_some_and(|patterns| patterns.iter().all(Value::is_string)) {
                report(Severity::Error, "'configuration.jsonValidation.fileMatch' must be defined as a string or an array of strings.".into());
                continue;
            }
            let Some(url) = entry["url"].as_str() else {
                report(Severity::Error, "'configuration.jsonValidation.url' must be a URL or relative path".into());
                continue;
            };
            if url.starts_with("./") {
                let location = join_path(&extension.location, url);
                if !location.starts_with(&extension.location) {
                    report(Severity::Warning, outside_message("jsonValidation", &location, &extension.location));
                }
            } else if !has_scheme(url) {
                report(Severity::Error, "'configuration.jsonValidation.url' must be an absolute URL or start with './'  to reference schemas located in the extension.".into());
            }
        }
    }
}

/// jsonValidationExtensionPoint.ts `registryExtPoint` handler.
fn json_validation_registry(extensions: &[ScannedExtension]) {
    for extension in extensions {
        let Some(value) = extension.description["contributes"].get("jsonValidationRegistry") else { continue };
        let report = |severity, message| crate::perf::extension_point_message(&extension.id, severity, message);
        let Some(catalogs) = value.as_array() else {
            report(Severity::Error, "'configuration.jsonValidationRegistry' must be an array".into());
            continue;
        };
        for catalog in catalogs {
            let Some(url) = catalog["url"].as_str() else {
                report(Severity::Error, "'configuration.jsonValidationRegistry.url' must be a URI or relative path".into());
                continue;
            };
            if url.starts_with("./") {
                let location = join_path(&extension.location, url);
                if !location.starts_with(&extension.location) {
                    report(Severity::Warning, outside_message("jsonValidationRegistry", &location, &extension.location));
                }
            } else if !has_scheme(url) {
                report(Severity::Error, "'configuration.jsonValidationRegistry.url' must be an absolute URI or start with './' to reference a registry located in the extension.".into());
            }
        }
    }
}

fn outside_message(point: &str, location: &Path, extension_location: &Path) -> String {
    let location = crate::editor_history::file_uri_string(location);
    format!("Expected `contributes.{point}.url` ({location}) to be included inside extension's folder ({}). This might make the extension non-portable.", extension_location.display())
}

/// `resources.joinPath`: the relative path's `.` and `..` segments resolved against the root.
pub fn join_path(root: &Path, relative: &str) -> PathBuf {
    let mut location = root.to_path_buf();
    for segment in relative.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                location.pop();
            }
            segment => location.push(segment),
        }
    }
    location
}

/// `/^[^:/?#]+:\/\//`.
fn has_scheme(url: &str) -> bool {
    url.split_once("://").is_some_and(|(scheme, _)| !scheme.is_empty() && !scheme.contains([':', '/', '?', '#']))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn extension(id: &str, contributes: Value) -> ScannedExtension {
        ScannedExtension { id: id.into(), location: "/ext/schemas".into(), description: json!({ "contributes": contributes }) }
    }

    #[test]
    fn invalid_json_validation_is_an_extension_message() {
        use Severity::{Error, Warning};
        report(&[
            extension("test.json-validation", json!({
                "jsonValidation": [
                    { "fileMatch": "a.json", "url": "./a.schema.json" },
                    { "fileMatch": ["b.json", 2], "url": "./b.json" },
                    { "fileMatch": "c.json" },
                    { "fileMatch": "d.json", "url": "./../d.schema.json" },
                    { "fileMatch": "e.json", "url": "e.schema.json" },
                    { "fileMatch": "f.json", "url": "https://example.com/f.json" },
                ],
                "jsonValidationRegistry": [{ "url": "catalog.json" }, null, { "url": "./../c d.json" }],
            })),
            extension("test.json-validation-2", json!({ "jsonValidation": {} })),
            extension("test.json-validation-3", json!({ "jsonValidation": "x", "jsonValidationRegistry": {} })),
        ]);
        let expected = |messages: &[(Severity, &str)]| messages.iter().map(|(severity, message)| (*severity, message.to_string())).collect::<Vec<_>>();
        assert_eq!(crate::perf::messages("test.json-validation"), expected(&[
            (Error, "'configuration.jsonValidation.fileMatch' must be defined as a string or an array of strings."),
            (Error, "'configuration.jsonValidation.url' must be a URL or relative path"),
            (Warning, "Expected `contributes.jsonValidation.url` (file:///ext/d.schema.json) to be included inside extension's folder (/ext/schemas). This might make the extension non-portable."),
            (Error, "'configuration.jsonValidation.url' must be an absolute URL or start with './'  to reference schemas located in the extension."),
            (Error, "'configuration.jsonValidationRegistry.url' must be an absolute URI or start with './' to reference a registry located in the extension."),
            (Error, "'configuration.jsonValidationRegistry.url' must be a URI or relative path"),
            (Warning, "Expected `contributes.jsonValidationRegistry.url` (file:///ext/c%20d.json) to be included inside extension's folder (/ext/schemas). This might make the extension non-portable."),
        ]));
        assert_eq!(crate::perf::messages("test.json-validation-2"), expected(&[(Error, "'configuration.jsonValidation' must be a array")]));
        assert_eq!(crate::perf::messages("test.json-validation-3"), expected(&[(Error, "'configuration.jsonValidationRegistry' must be an array")]), "the first array error ends the jsonValidation handler");
    }
}
