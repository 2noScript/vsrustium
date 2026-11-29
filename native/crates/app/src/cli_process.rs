//! cliProcessMain.ts `doRun` with extensionManagementCLI.ts: the extension commands on the profile's user extensions,
//! in the CLI process, without a window.

use std::path::{Path, PathBuf};

use anyhow::bail;
use exthost::extension_management::{UserExtensions, gallery_extension_id};
use exthost::extension_validator::semver_version;
use exthost::gallery::{ExtensionInfo, Gallery, Operation};
use exthost::scan::ScannedExtension;

use crate::argv::{ParsedArgs, Value};
use crate::extensions_model::CATEGORIES;
use crate::user_data_profile::UserDataProfilesService;

const USE_ID: &str = "Make sure you use the full extension ID, including the publisher, e.g.: ms-dotnettools.csharp";

/// cli.ts `shouldSpawnCliProcess`, for the commands the port runs.
pub fn handles(args: &ParsedArgs) -> bool {
    ["list-extensions", "install-extension", "uninstall-extension", "update-extensions", "locate-extension"].iter().any(|id| args.flag(id))
}

pub fn run(args: &ParsedArgs, user_data: &Path, working_dir: &Path) -> anyhow::Result<()> {
    let extensions_folder = args.string("extensions-dir").map_or_else(|| user_data.join("extensions"), PathBuf::from);
    let profiles = UserDataProfilesService::load(user_data, &extensions_folder).profiles;
    let profile = match args.string("profile") {
        Some(name) => match profiles.profiles().into_iter().find(|profile| profile.name == name) {
            Some(profile) => profile,
            None => bail!("Profile '{name}' not found."),
        },
        None => profiles.default_profile().clone(),
    };
    let user = UserExtensions { extensions_file: profile.extensions_resource, profiles_home: Some(profiles.profiles_home.clone()), ..UserExtensions::new(extensions_folder, &crate::VERSION) };
    let list = |id: &str| match args.values.get(id) {
        Some(Value::List(values)) => values.clone(),
        _ => Vec::new(),
    };
    if args.flag("list-extensions") {
        return list_extensions(&user, args.flag("show-versions"), args.string("category"));
    }
    if args.flag("install-extension") {
        let downloads = user_data.join("CachedExtensionVSIXs");
        return install_extensions(&user, &list("install-extension"), working_dir, &downloads, args.flag("pre-release"), args.flag("force"));
    }
    if args.flag("uninstall-extension") {
        return uninstall_extensions(&user, &list("uninstall-extension"), working_dir);
    }
    if args.flag("update-extensions") {
        return update_extensions(&user, &user_data.join("CachedExtensionVSIXs"));
    }
    // shortcut: user extensions only, upstream also finds built-ins; scan them here if a tool needs that.
    for extension in user.scan()? {
        if list("locate-extension").contains(&extension.id.to_lowercase()) {
            println!("{}", extension.location.display());
        }
    }
    Ok(())
}

fn list_extensions(user: &UserExtensions, show_versions: bool, category: Option<&str>) -> anyhow::Result<()> {
    let mut extensions = user.scan()?;
    match category {
        Some("") => {
            println!("Possible Categories: ");
            for category in CATEGORIES {
                println!("{}", category.to_lowercase());
            }
            return Ok(());
        }
        Some(category) if !CATEGORIES.iter().any(|known| known.eq_ignore_ascii_case(category)) => {
            println!("Invalid category please enter a valid category. To list valid categories run --category without a category specified");
            return Ok(());
        }
        Some(category) => extensions.retain(|extension| extension.description["categories"].as_array().is_some_and(|categories| categories.iter().any(|known| known.as_str().is_some_and(|known| known.eq_ignore_ascii_case(category))))),
        None => {}
    }
    let mut ids: Vec<(String, &str)> = extensions.iter().map(|extension| (extension.id.to_lowercase(), version(extension))).collect();
    ids.sort();
    for (id, version) in ids {
        println!("{}", if show_versions { format!("{id}@{version}") } else { id });
    }
    Ok(())
}

/// `installExtensions`: VSIX files first, then gallery ids; a failure is logged and the rest still install.
fn install_extensions(user: &UserExtensions, inputs: &[String], working_dir: &Path, downloads: &Path, pre_release: bool, force: bool) -> anyhow::Result<()> {
    println!("Installing extensions...");
    let installed = user.scan()?;
    let mut failed = Vec::new();
    for vsix in inputs.iter().filter(|input| is_vsix(input)) {
        if let Err(error) = install_vsix(user, &working_dir.join(vsix), force, &installed) {
            eprintln!("{error:#}");
            failed.push(working_dir.join(vsix).display().to_string());
        }
    }
    let gallery = Gallery::open_vsx(&crate::VERSION);
    for input in inputs.iter().filter(|input| !is_vsix(input)) {
        if let Err(error) = install_gallery(user, &gallery, input, downloads, pre_release, force, &installed) {
            eprintln!("{error:#}");
            failed.push(crate::workbench::extension_management::id_and_version(input).0);
        }
    }
    if !failed.is_empty() {
        bail!("Failed Installing Extensions: {}", failed.join(", "));
    }
    Ok(())
}

/// `installVSIX` with `validateVSIX`: a newer installed version stays unless `--force`.
fn install_vsix(user: &UserExtensions, vsix: &Path, force: bool, installed: &[ScannedExtension]) -> anyhow::Result<()> {
    let manifest = exthost::extension_management::vsix_manifest(vsix)?;
    let id = gallery_extension_id(&manifest);
    let new_version = manifest["version"].as_str().unwrap_or_default();
    if let Some(existing) = installed.iter().find(|extension| extension.id.eq_ignore_ascii_case(&id))
        && !force
        && semver_version(version(existing)) > semver_version(new_version)
    {
        println!("A newer version of extension '{}' v{} is already installed. Use '--force' option to downgrade to older version.", existing.id.to_lowercase(), version(existing));
        return Ok(());
    }
    user.install_vsix(vsix)?;
    println!("Extension '{}' was successfully installed.", vsix.file_name().unwrap_or_default().to_string_lossy());
    Ok(())
}

/// `installGalleryExtensions` for one `id[@version]`.
fn install_gallery(user: &UserExtensions, gallery: &Gallery, input: &str, downloads: &Path, pre_release: bool, force: bool, installed: &[ScannedExtension]) -> anyhow::Result<()> {
    let (id, version_arg) = crate::workbench::extension_management::id_and_version(input);
    let pre_release = pre_release || version_arg.as_deref() == Some("prerelease");
    let version_arg = version_arg.filter(|version| version != "prerelease");
    let existing = installed.iter().find(|extension| extension.id.eq_ignore_ascii_case(&id));
    if let Some(existing) = existing {
        if !force && version_arg.is_none() {
            println!("Extension '{id}' v{} is already installed. Use '--force' option to update to latest version or provide '@<version>' to install a specific version, for example: '{id}@1.2.3'.", version(existing));
            return Ok(());
        }
        if let Some(wanted) = version_arg.as_deref().filter(|wanted| *wanted == version(existing)) {
            println!("Extension '{id}@{wanted}' is already installed.");
            return Ok(());
        }
    }
    let extension = gallery.installable_extension(&id, version_arg.as_deref(), pre_release).map_err(|error| anyhow::anyhow!("{error:#}\n{USE_ID}"))?;
    let named = version_arg.as_deref().map_or_else(|| id.clone(), |version| format!("{id}@{version}"));
    if let Some(existing) = existing {
        if extension.version == version(existing) {
            println!("Extension '{named}' is already installed.");
            return Ok(());
        }
        println!("Updating the extension '{id}' to the version {}", extension.version);
    }
    match &version_arg {
        Some(version) => println!("Installing extension '{id}' v{version}..."),
        None => println!("Installing extension '{id}'..."),
    }
    let operation = if existing.is_some() { Operation::Update } else { Operation::Install };
    let vsix = gallery.download(&extension, operation, downloads, true)?;
    let local = user.install_gallery(&vsix, &extension).map_err(|error| anyhow::anyhow!("Error while installing extension {id}: {error:#}"))?;
    println!("Extension '{id}' v{} was successfully installed.", version(&local));
    Ok(())
}

/// `updateExtensions`: the gallery extensions with a newer compatible version; a failed update is logged.
fn update_extensions(user: &UserExtensions, downloads: &Path) -> anyhow::Result<()> {
    let installed: Vec<ScannedExtension> = user.scan()?.into_iter().filter(|extension| extension.description["uuid"].is_string()).collect();
    let infos: Vec<ExtensionInfo> = installed
        .iter()
        .map(|extension| ExtensionInfo { id: extension.id.clone(), uuid: extension.description["uuid"].as_str().map(Into::into), version: None, pre_release: extension.description["preRelease"] == true })
        .collect();
    let gallery = Gallery::open_vsx(&crate::VERSION);
    let mut updates = Vec::new();
    for latest in gallery.get_extensions(&infos, true)? {
        let old = installed.iter().find(|extension| extension.id.eq_ignore_ascii_case(&latest.id));
        if old.is_some_and(|old| semver_version(&latest.version) > semver_version(version(old))) {
            updates.push(latest);
        }
    }
    if updates.is_empty() {
        println!("No extension to update");
        return Ok(());
    }
    println!("Updating extensions: {}", updates.iter().map(|update| update.id.as_str()).collect::<Vec<_>>().join(", "));
    for update in updates {
        let updated = gallery.download(&update, Operation::Update, downloads, true).and_then(|vsix| user.install_gallery(&vsix, &update));
        match updated {
            Ok(local) => println!("Extension '{}' v{} was successfully updated.", update.id, version(&local)),
            Err(error) => eprintln!("Error while updating extension {}: {error:#}", update.id),
        }
    }
    Ok(())
}

/// `uninstallExtensions`: a VSIX names the extension its manifest has; the first one not installed ends the command.
fn uninstall_extensions(user: &UserExtensions, inputs: &[String], working_dir: &Path) -> anyhow::Result<()> {
    for input in inputs {
        let id = match is_vsix(input) {
            true => gallery_extension_id(&exthost::extension_management::vsix_manifest(&working_dir.join(input))?),
            false => input.clone(),
        };
        if !user.scan()?.iter().any(|extension| extension.id.eq_ignore_ascii_case(&id)) {
            bail!("Extension '{id}' is not installed.\n{USE_ID}");
        }
        println!("Uninstalling {id}...");
        user.uninstall(&id)?;
        println!("Extension '{id}' was successfully uninstalled!");
    }
    Ok(())
}

/// cliProcessMain.ts `asExtensionIdOrVSIX`.
fn is_vsix(input: &str) -> bool {
    input.to_lowercase().ends_with(".vsix")
}

fn version(extension: &ScannedExtension) -> &str {
    extension.description["version"].as_str().unwrap_or_default()
}
