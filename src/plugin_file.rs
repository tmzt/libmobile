//! Plugin files (plan 20261212_01_PLUGIN_FILES_PLAN, feature
//! `plugin-files`): an app plugin described by its own TOML, so the app's
//! build.rs registers it by where it is, with
//! [`Project::plugin_root`](super::Project::plugin_root).
//!
//! ```toml
//! # libmobile-plugin.toml, at the plugin's root
//! schema = 1
//!
//! [group.main]
//! plugins = ["dev.tmzt.adsim.AdsimPlugin"]
//! sources = ["android/java"]
//! application = ['''<activity android:name="dev.tmzt.adsim.AdsimActivity" />''']
//! ```
//!
//! A group's keys are `plugins` (required here), `sources` (relative to
//! the file's folder), `permissions`, `manifest`, `application` and
//! `dependencies`; each value is checked as the [`AppPlugin`] builder call
//! it becomes, and an error names the file and the group. Unknown keys are
//! refused. `main` is the group taken when none is named.
//!
//! Read now: a folder's `libmobile-plugin.toml`, and a companion `.toml`
//! given by path (for a plugin compiled into an AAR from Maven: no
//! `sources`). AAR and JAR files, and catalogs, are later steps of the plan.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{AppPlugin, valid_coordinate, valid_element, valid_permission};
use crate::codegen;

/// The schema this libmobile reads.
pub const SCHEMA: u32 = 1;
/// The file at a plugin's source root.
pub const FILE_NAME: &str = "libmobile-plugin.toml";
/// The file inside an AAR or JAR, or an unpacked one.
pub const ENTRY: &str = "META-INF/dev.highbay.libmobile/plugin.toml";
/// The suffix of a companion file beside an AAR or JAR.
pub const COMPANION_SUFFIX: &str = ".libmobile.toml";
/// The group taken when none is named.
pub const MAIN_GROUP: &str = "main";

/// Where the file was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// `<folder>/libmobile-plugin.toml`.
    SourceRoot(PathBuf),
    /// `<folder>/META-INF/dev.highbay.libmobile/plugin.toml`.
    Unpacked(PathBuf),
    /// The entry inside an AAR or JAR.
    Entry { archive: PathBuf },
    /// A companion file, beside `archive` when there is one.
    Companion {
        file: PathBuf,
        archive: Option<PathBuf>,
    },
}

impl Found {
    /// The file read.
    pub fn file(&self) -> PathBuf {
        match self {
            Found::SourceRoot(f) | Found::Unpacked(f) => f.clone(),
            Found::Entry { archive } => archive.join(ENTRY),
            Found::Companion { file, .. } => file.clone(),
        }
    }
}

const GROUP_KEYS: [&str; 6] = [
    "plugins",
    "sources",
    "permissions",
    "manifest",
    "application",
    "dependencies",
];

/// Finds the plugin file for `path` and returns its group `group` (or
/// `main`) as checked [`AppPlugin`]s, with where it was found. `path` is
/// a folder holding `libmobile-plugin.toml`, or a companion `.toml` file.
pub fn read(path: &Path, group: Option<&str>) -> io::Result<(Found, Vec<AppPlugin>)> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let found = if path.is_dir() {
        let file = path.join(FILE_NAME);
        if !file.is_file() {
            return Err(io::Error::other(format!(
                "libmobile: no plugin file for {}: looked for {}",
                path.display(),
                file.display()
            )));
        }
        Found::SourceRoot(file)
    } else if ext == "toml" && path.is_file() {
        Found::Companion {
            file: path.to_path_buf(),
            archive: None,
        }
    } else if ext == "aar" || ext == "jar" {
        return Err(io::Error::other(format!(
            "libmobile: {}: plugin files in AAR and JAR files are not read yet",
            path.display()
        )));
    } else {
        return Err(io::Error::other(format!(
            "libmobile: no plugin file for {}: not a folder or a .toml file",
            path.display()
        )));
    };
    let file = found.file();
    let text = fs::read_to_string(&file)?;
    let plugins = parse(&text, &file, &found, group)?;
    Ok((found, plugins))
}

fn err(file: &Path, message: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("libmobile: {}: {message}", file.display()))
}

/// The plugins of `group` in the file `text` read from `file`.
fn parse(
    text: &str,
    file: &Path,
    found: &Found,
    group: Option<&str>,
) -> io::Result<Vec<AppPlugin>> {
    let table: toml::Table = text.parse().map_err(|e| err(file, e))?;
    for key in table.keys() {
        if key != "schema" && key != "group" {
            return Err(err(file, format!("unknown key {key:?}")));
        }
    }
    match table.get("schema").and_then(|v| v.as_integer()) {
        Some(n) if n == i64::from(SCHEMA) => {}
        Some(n) => {
            return Err(err(
                file,
                format!("schema {n} is not read by this libmobile (it reads {SCHEMA})"),
            ));
        }
        None => return Err(err(file, "no `schema = 1`")),
    }
    let groups = table
        .get("group")
        .and_then(|v| v.as_table())
        .ok_or_else(|| err(file, "no [group.<name>] table"))?;
    for name in groups.keys() {
        let ok = name.starts_with(|c: char| c.is_ascii_lowercase())
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !ok {
            return Err(err(
                file,
                format!("group name {name:?} is not [a-z][a-z0-9-]*"),
            ));
        }
    }
    let name = group.unwrap_or(MAIN_GROUP);
    let Some(g) = groups.get(name).and_then(|v| v.as_table()) else {
        let have: Vec<&str> = groups.keys().map(String::as_str).collect();
        return Err(err(
            file,
            format!("no group {name:?} (it has {})", have.join(", ")),
        ));
    };
    let at = |message: String| err(file, format!("group {name}: {message}"));
    for key in g.keys() {
        if !GROUP_KEYS.contains(&key.as_str()) {
            return Err(at(format!("unknown key {key:?}")));
        }
    }
    let strings = |key: &str| -> io::Result<Vec<String>> {
        match g.get(key) {
            None => Ok(Vec::new()),
            Some(toml::Value::Array(items)) => items
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .ok_or_else(|| at(format!("`{key}` holds a value that is not a string")))
                })
                .collect(),
            Some(_) => Err(at(format!("`{key}` is not an array of strings"))),
        }
    };
    let classes = strings("plugins")?;
    if classes.is_empty() {
        return Err(at("no `plugins`".into()));
    }
    let sources = strings("sources")?;
    if !sources.is_empty() && !matches!(found, Found::SourceRoot(_)) {
        return Err(at(
            "`sources` is read only from a source root's libmobile-plugin.toml".into(),
        ));
    }
    let base = file.parent().unwrap_or(Path::new("."));
    let permissions = strings("permissions")?;
    let manifest = strings("manifest")?;
    let application = strings("application")?;
    let dependencies = strings("dependencies")?;
    for p in &permissions {
        if !valid_permission(p) {
            return Err(at(format!("invalid permission {p:?}")));
        }
    }
    for x in manifest.iter().chain(&application) {
        if !valid_element(x) {
            return Err(at(format!("{:?} is not an XML element", x.trim())));
        }
    }
    for d in &dependencies {
        if !valid_coordinate(d) {
            return Err(at(format!(
                "invalid dependency {d:?} (group:artifact:version)"
            )));
        }
    }
    let mut plugins = Vec::new();
    for class in &classes {
        codegen::check_app_plugin_class(class).map_err(&at)?;
        if plugins.iter().any(|p: &AppPlugin| p.class() == class) {
            return Err(at(format!("{class} is listed twice")));
        }
        let mut plugin = AppPlugin::new(class);
        for s in &sources {
            plugin = plugin.sources(base.join(s));
        }
        for p in &permissions {
            plugin = plugin.permission(p);
        }
        for x in &manifest {
            plugin = plugin.manifest(x);
        }
        for x in &application {
            plugin = plugin.application(x);
        }
        for d in &dependencies {
            plugin = plugin.dependency(d);
        }
        plugins.push(plugin);
    }
    Ok(plugins)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);
    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "libmobile-plugin-file-{name}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
        fn write(&self, rel: &str, text: &str) -> PathBuf {
            let path = self.0.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const ADSIM: &str = r#"
schema = 1

[group.main]
plugins = ["dev.tmzt.adsim.AdsimPlugin"]
sources = ["android/java"]
permissions = ["android.permission.INTERNET"]
manifest = ["<queries />"]
application = ['''<activity android:name="dev.tmzt.adsim.AdsimActivity" />''']
dependencies = ["g:a:1"]

[group.debug-tools]
plugins = ["dev.tmzt.adsim.InspectorPlugin", "dev.tmzt.adsim.OtherPlugin"]
"#;

    fn error(r: io::Result<(Found, Vec<AppPlugin>)>) -> String {
        r.expect_err("an error").to_string()
    }

    #[test]
    fn the_main_group_is_the_builder_calls_it_names() {
        let s = Scratch::new("main");
        let file = s.write(FILE_NAME, ADSIM);
        let (found, plugins) = read(&s.0, None).unwrap();
        assert_eq!(found, Found::SourceRoot(file));
        let expected = AppPlugin::new("dev.tmzt.adsim.AdsimPlugin")
            .sources(s.0.join("android/java"))
            .permission("android.permission.INTERNET")
            .manifest("<queries />")
            .application(r#"<activity android:name="dev.tmzt.adsim.AdsimActivity" />"#)
            .dependency("g:a:1");
        assert_eq!(plugins, [expected]);
    }

    #[test]
    fn a_named_group_gives_each_class_in_order() {
        let s = Scratch::new("named");
        s.write(FILE_NAME, ADSIM);
        let (_, plugins) = read(&s.0, Some("debug-tools")).unwrap();
        let classes: Vec<&str> = plugins.iter().map(|p| p.class()).collect();
        assert_eq!(
            classes,
            [
                "dev.tmzt.adsim.InspectorPlugin",
                "dev.tmzt.adsim.OtherPlugin"
            ]
        );
    }

    #[test]
    fn a_missing_group_lists_the_groups() {
        let s = Scratch::new("missing");
        s.write(FILE_NAME, ADSIM);
        let e = error(read(&s.0, Some("release")));
        assert!(
            e.contains("no group \"release\" (it has debug-tools, main)"),
            "{e}"
        );
        assert!(e.contains(FILE_NAME), "{e}");
    }

    #[test]
    fn a_folder_without_the_file_names_where_it_looked() {
        let s = Scratch::new("none");
        let e = error(read(&s.0, None));
        assert!(e.contains("no plugin file") && e.contains(FILE_NAME), "{e}");
    }

    fn refused(text: &str, needle: &str) {
        let s = Scratch::new("refused");
        s.write(FILE_NAME, text);
        let e = error(read(&s.0, None));
        assert!(e.contains(needle), "{needle:?} not in {e}");
        assert!(e.contains(FILE_NAME), "{e}");
    }

    #[test]
    fn bad_files_are_refused_with_the_file_named() {
        let main = |body: &str| format!("schema = 1\n[group.main]\n{body}\n");
        refused(
            "schema = 2\n[group.main]\nplugins = [\"a.B\"]\n",
            "schema 2",
        );
        refused("[group.main]\nplugins = [\"a.B\"]\n", "no `schema = 1`");
        refused("schema = 1\nextra = 1\n", "unknown key \"extra\"");
        refused(
            "schema = 1\n[group.Main]\nplugins = [\"a.B\"]\n",
            "group name \"Main\"",
        );
        refused(
            &main("plugins = [\"a.B\"]\npermision = []"),
            "group main: unknown key \"permision\"",
        );
        refused(&main("sources = [\"x\"]"), "group main: no `plugins`");
        refused(&main("plugins = [\"B\"]"), "group main:");
        refused(&main("plugins = [\"a.B\", \"a.B\"]"), "listed twice");
        refused(
            &main("plugins = [\"a.B\"]\npermissions = [\"no spaces\"]"),
            "invalid permission",
        );
        refused(
            &main("plugins = [\"a.B\"]\napplication = [\"meta\"]"),
            "not an XML element",
        );
        refused(
            &main("plugins = [\"a.B\"]\ndependencies = [\"g:a\"]"),
            "invalid dependency",
        );
        refused(&main("plugins = \"a.B\""), "not an array of strings");
        refused(&main("plugins = [1]"), "not a string");
        refused("schema = 1\n[group.main\n", "TOML parse error");
    }

    #[test]
    fn a_companion_file_has_no_sources() {
        let s = Scratch::new("companion");
        let ok = s.write("vendor.libmobile.toml", "schema = 1\n[group.main]\nplugins = [\"com.vendor.VendorPlugin\"]\ndependencies = [\"com.vendor:sdk:2.1\"]\n");
        let (found, plugins) = read(&ok, None).unwrap();
        assert_eq!(
            found,
            Found::Companion {
                file: ok,
                archive: None
            }
        );
        assert_eq!(
            plugins,
            [AppPlugin::new("com.vendor.VendorPlugin").dependency("com.vendor:sdk:2.1")]
        );
        let bad = s.write(
            "bad.libmobile.toml",
            "schema = 1\n[group.main]\nplugins = [\"a.B\"]\nsources = [\"x\"]\n",
        );
        assert!(error(read(&bad, None)).contains("`sources` is read only"));
    }

    #[test]
    fn archives_are_a_later_step() {
        let e = error(read(Path::new("/x/vendor.aar"), None));
        assert!(e.contains("not read yet"), "{e}");
    }
}
