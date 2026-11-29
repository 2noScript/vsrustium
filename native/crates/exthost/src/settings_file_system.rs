//! `SettingsFileSystemProvider` (workbench/contrib/preferences/common/settingsFilesystemProvider.ts): the read-only
//! `vscode` scheme serving the JSON schemas of the contribution registry, their file associations, and the
//! `vscode://defaultsettings` documents, whose content the workbench builds (`getDefaultSettingsContent`).

use std::time::{SystemTime, UNIX_EPOCH};

use config::json_schema::{INLINE_COMPLETION_PROVIDERS_SCHEMA_ID, KEYBINDINGS_SCHEMA_ID, REFERENCED_SCHEMAS, compressed_content, keybindings_schema, settings_schemas};
use config::service::Settings;
use files::{FILE, FILE_NOT_FOUND, PROVIDER_READONLY, READONLY, Resource, Stat};

/// `FileSystemProviderCapabilities.Readonly + FileReadWrite`.
pub const CAPABILITIES: u32 = PROVIDER_READONLY + 2;

const SCHEMA_ASSOCIATIONS: &str = "vscode://schemas-associations/schemas-associations.json";

pub fn read_file(settings: &Settings, resource: &Resource, default_settings_content: Option<String>) -> files::Result<Vec<u8>> {
    let content = match resource.authority.as_str() {
        // `getSchemaContent`: an unregistered schema is the empty schema.
        "schemas" => match referenced_schema(resource) {
            Some(content) => content.to_string(),
            None if uri_string(resource) == KEYBINDINGS_SCHEMA_ID => keybindings_schema(&settings.registry).to_string(),
            None if uri_string(resource) == INLINE_COMPLETION_PROVIDERS_SCHEMA_ID => serde_json::json!({ "enum": settings.registry.inline_completion_providers }).to_string(),
            None => schema(settings, resource).map_or_else(|| "{}".to_string(), |schema| compressed_content(&schema)),
        },
        // Only chat registers schema associations, and the port has no chat.
        "schemas-associations" => r#"{"schemas":[]}"#.to_string(),
        "defaultsettings" => default_settings_content.ok_or_else(|| not_found(resource))?,
        _ => return Err(not_found(resource)),
    };
    Ok(content.into_bytes())
}

pub fn stat(settings: &Settings, resource: &Resource, default_settings_content: Option<String>) -> files::Result<Stat> {
    let uri = uri_string(resource);
    let is_default_settings = resource.authority == "defaultsettings" && default_settings_content.is_some();
    if !is_default_settings && referenced_schema(resource).is_none() && schema(settings, resource).is_none() && uri != SCHEMA_ASSOCIATIONS && uri != KEYBINDINGS_SCHEMA_ID && uri != INLINE_COMPLETION_PROVIDERS_SCHEMA_ID {
        return Err(not_found(resource));
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_millis() as u64;
    Ok(Stat { file_type: FILE, ctime: now, mtime: now, size: 0, permissions: Some(READONLY) })
}

fn schema(settings: &Settings, resource: &Resource) -> Option<serde_json::Value> {
    let uri = uri_string(resource);
    let in_workspace = settings.workspace.as_ref().is_some_and(|workspace| workspace.file.is_some());
    settings_schemas(&settings.registry, in_workspace).into_iter().find(|(id, _)| *id == uri).map(|(_, schema)| schema)
}

fn referenced_schema(resource: &Resource) -> Option<&'static str> {
    let uri = uri_string(resource);
    REFERENCED_SCHEMAS.iter().find(|(id, _)| *id == uri).map(|(_, content)| *content)
}

fn uri_string(resource: &Resource) -> String {
    format!("{}://{}{}", resource.scheme, resource.authority, resource.path)
}

fn not_found(resource: &Resource) -> files::FileError {
    files::provider_error(FILE_NOT_FOUND, format!("{} not found", uri_string(resource)))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use config::registry::Registry;

    use super::*;

    #[test]
    fn default_settings_are_read_and_stated_with_the_workbench_content() {
        let settings = Settings::load(Registry::with_extensions(&[]), PathBuf::from("/nonexistent/User"), None);
        let resource = Resource { scheme: "vscode".into(), authority: "defaultsettings".into(), path: "/defaultSettings.jsonc".into(), query: String::new() };
        assert_eq!(read_file(&settings, &resource, Some("{}".into())).unwrap(), b"{}");
        assert_eq!(stat(&settings, &resource, Some("{}".into())).unwrap().file_type, FILE);
        assert_eq!(files::provider_code(&read_file(&settings, &resource, None).unwrap_err()), FILE_NOT_FOUND);
        assert_eq!(files::provider_code(&stat(&settings, &resource, None).unwrap_err()), FILE_NOT_FOUND);
    }
}
