---
title: Plugin files, an app plugin described by its own TOML and registered by its root
date: 2026-12-12
status: In implementation
covers:
  - "The plugin file: one TOML schema naming an app plugin's objects and contributions in groups, with a `main` group"
  - "Where it is found: `libmobile-plugin.toml` at a source root, `META-INF/dev.highbay.libmobile/plugin.toml` inside an AAR or JAR (or an unpacked one), and a companion `<name>.libmobile.toml` beside an AAR or JAR"
  - "`gradle::Project::plugin_root(path, group)`: one registration call that searches those locations and takes the named group, or `main`"
  - "Local AAR and JAR files as dependencies of the generated app module"
  - "Feature `plugin-files` and the `toml` and `zip` dependencies it adds"
sources:
  - "The owner, 2026-12-12, in Felt's session, after adsim (an AdMob interstitial workalike registered with `AppPlugin`) needed three constants in the app's build.rs: \"could we add a well-known path with a toml naming the plugin components as a group (or the main group)? then it would just need the root directory, it could even be adapted to an aar or as a companion file for a compiled aar\""
  - "The owner, 2026-12-12: \"is there a proper manifest like name/location that's valid inside an aar or jar?\" (answered: `META-INF/`, with a namespaced folder as R8's `META-INF/com.android.tools/` and AGP's `META-INF/com/android/build/gradle/aar-metadata.properties` in an AAR's root), then \"yes, draft the libmobile plan\" and \"registering a plugin should search the supported locations and match the group name (if given)\""
  - "libmobile 0.5.11: `gradle::AppPlugin` and `Project::plugin` (docs/design/20261120_01_APP_PLUGINS_PLAN.md), `AppPlugin::dependency` (Maven coordinates only), the checks of its section 3.6"
  - "adsim 0.1.0 (`~/src/adsim`): `adsim::build::{PLUGIN_CLASS, ACTIVITY_XML, sources}`, the first plugin shipped as a crate other than the app"
related:
  - "docs/design/20261120_01_APP_PLUGINS_PLAN.md (extends it; its API and checks are unchanged)"
  - "libmorph-build (re-exports `libmobile::gradle`; takes the feature in a patch release)"
  - "adsim docs/design/20261212_01_INTERSTITIAL_WORKALIKE_PLAN.md (the first plugin to ship a plugin file)"
depends_on: []
living_sections: []
---

# Plugin files

## 1. What it is

An app plugin that ships in a crate of its own (adsim, for example) is
registered today by spelling out its parts in the app's build.rs:

```rust
.plugin(
    AppPlugin::new(adsim::build::PLUGIN_CLASS)
        .sources(adsim::build::sources())
        .application(adsim::build::ACTIVITY_XML),
)
```

With this plan the plugin describes itself in a TOML file at a known
place, and the app names only where the plugin is:

```rust
.plugin_root(adsim::build::root(), None)            // group "main"
.plugin_root(adsim::build::root(), Some("debug"))   // another group
```

The same file, at a known place inside an AAR or JAR or beside it,
describes a compiled plugin, so `plugin_root` also takes an `.aar` or
`.jar` path. Registration stays explicit and happens at build time: the
generated `GeneratedAppPlugins` list is still fixed when the APK is built,
and nothing is discovered at run time.

## 2. The plugin file

```toml
# libmobile-plugin.toml
schema = 1

[group.main]
plugins = ["dev.tmzt.adsim.AdsimPlugin"]
sources = ["android/java"]
application = [
  '''<activity android:name="dev.tmzt.adsim.AdsimActivity" android:exported="false" />''',
]
permissions = []
manifest = []
dependencies = []

[group.debug]
plugins = ["dev.tmzt.adsim.AdsimInspectorPlugin"]
sources = ["android/debug"]
```

- **`schema`**, required, is `1`. A file with another value is refused,
  naming the file and the value, so a later schema cannot be misread.
- **`group.<name>`**: at least one group. Names are
  `[a-z][a-z0-9-]*`. `main` is the group taken when none is named; a file
  without `main` can still be registered by naming one of its groups.
- In a group, each key is optional except `plugins`:

  | Key | Type | Becomes |
  | --- | --- | --- |
  | `plugins` | array of class names, at least one | one `AppPlugin::new` each, in order |
  | `sources` | array of paths, relative to the file's folder | `AppPlugin::sources` on each |
  | `permissions` | array of strings | `AppPlugin::permission` |
  | `manifest` | array of XML strings | `AppPlugin::manifest` |
  | `application` | array of XML strings | `AppPlugin::application` |
  | `dependencies` | array of `group:artifact:version` | `AppPlugin::dependency` |

  Every value goes through the same checks as the builder call it
  becomes (app plugins plan, 3.6). Here they return an `io::Error` that
  names the file, the group and the value, and do not panic, because the
  file is data that is not the app's own. Unknown keys are refused, so a
  misspelt key is not silently ignored.
- **The group's contributions are given to each of its classes**;
  libmobile already lists each permission and element once.
- **Inside an AAR or JAR, and in a companion file** (section 3), `sources`
  is refused: the compiled classes are the AAR or JAR itself. In an AAR's
  file, `permissions`, `manifest` and `application` are refused too,
  because the AAR's own `AndroidManifest.xml` carries them and Gradle
  merges it. `dependencies` is allowed, because a local AAR or JAR file
  has no POM, so Gradle does not know what it depends on.

## 3. Where it is found: `plugin_root(path, group)`

`path` is relative to the app crate's root, or absolute (as `sources`
resolves it). `plugin_root` takes the first of these that exists, in this
order, and fails if there is none:

| `path` is | Looked for, in order |
| --- | --- |
| a folder | `<path>/libmobile-plugin.toml`, then `<path>/META-INF/dev.highbay.libmobile/plugin.toml` (an unpacked AAR or JAR) |
| a file ending `.aar` or `.jar` | the entry `META-INF/dev.highbay.libmobile/plugin.toml` inside it, then the companion `<path without extension>.libmobile.toml` beside it |

- **An AAR's entry** sits in the AAR's root, beside `AndroidManifest.xml`
  and `classes.jar`, as AGP's own
  `META-INF/com/android/build/gradle/aar-metadata.properties` does. It is
  read at build time and never packaged into the APK. A JAR's entry is in
  the JAR's `META-INF`; a plugin author who does not want it in the APK
  excludes it in the app's packaging options.
- **The companion file** is for an AAR or JAR that cannot be rebuilt (a
  vendor's): `vendor-sdk-2.1.aar` beside `vendor-sdk-2.1.libmobile.toml`.
- **The group**: `None` takes `main`; `Some(name)` takes that group. A
  missing group is an error that names the file and lists the groups it
  has.
- **An AAR or JAR registered by path** is also added to the app module as
  `implementation(files("<absolute path>"))`, once.
- A plugin compiled into an AAR that comes from Maven (a coordinate, not a
  file) cannot be read before Gradle resolves it. Its companion file is
  registered by path instead: a `.toml` file given to `plugin_root` is read
  as a companion file, and its `dependencies` name the AAR's coordinate.
- **When it is read**: `plugin_root` records the path and group;
  `Project::generate` reads the files, before writing anything, and
  returns an `io::Error` for any problem: no file found, a TOML syntax
  error (with its line), a refused key or value, a missing group, or a
  class registered twice, whether by `plugin` or `plugin_root`.
  `generate` prints `cargo:rerun-if-changed` for each file read and for
  each AAR or JAR.

## 4. Decisions

- **Feature `plugin-files`**, off by default, holds all of it, because it
  adds two dependencies to libmobile's build-time code: `toml` (0.8,
  `default-features = false`, features `parse` and `serde`) and `zip`
  (2, `default-features = false`, feature `deflate`). Neither is built for
  an app that does not turn the feature on, and neither is linked into
  the app's cdylib, since only build scripts call `gradle`.
- **The namespace is libmobile's Kotlin package**,
  `META-INF/dev.highbay.libmobile/`, as R8 uses
  `META-INF/com.android.tools/`. The file is `plugin.toml` there and
  `libmobile-plugin.toml` at a source root, where the folder name cannot
  carry the namespace.
- **Not `META-INF/services/`**: its format lists classes for
  `ServiceLoader`, which needs a public no-argument constructor, and a
  Kotlin `object` has none; it also cannot carry the contributions.
- **Not `<meta-data>` read at run time** (as AndroidX Startup does): the
  app plugins plan keeps the plugin list fixed at build time.
- **Version:** all additive (a new feature, new methods on a struct with
  private fields, a new module), so a **patch: 0.5.12**.

## 5. API

```rust
// libmobile::gradle, feature `plugin-files`
impl Project {
    /// The plugin described at `path` (section 3), its group `group`, or
    /// "main" when `None`. Read by `generate`.
    pub fn plugin_root(self, path: impl AsRef<Path>, group: Option<&str>) -> Self;
}

// libmobile::gradle::plugin_file, feature `plugin-files`
pub const SCHEMA: u32 = 1;
pub const FILE_NAME: &str = "libmobile-plugin.toml";
pub const ENTRY: &str = "META-INF/dev.highbay.libmobile/plugin.toml";
pub const COMPANION_SUFFIX: &str = ".libmobile.toml";
pub const MAIN_GROUP: &str = "main";

/// Where the file was found (section 3's table).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    SourceRoot(PathBuf),
    Unpacked(PathBuf),
    Entry { archive: PathBuf },
    Companion { file: PathBuf, archive: Option<PathBuf> },
}

/// Finds and reads the file for `path`, and returns the group's plugins,
/// checked, and where it was found. What `generate` calls; public so a
/// build script or a test can inspect a plugin without generating.
pub fn read(path: &Path, group: Option<&str>) -> io::Result<(Found, Vec<AppPlugin>)>;
```

## 6. Steps

1. **The schema and its reader.** `src/gradle/plugin_file.rs` (or the
   `plugin_file` module inside `gradle.rs`), the feature and its two
   dependencies, `read` for folders and companion files, and the
   conversion to `AppPlugin`s with section 2's checks returning errors.
   **Done when:** host tests read a source-root file with `main` and a
   named group, refuse a wrong `schema`, an unknown key, a missing group
   (listing the groups), `sources` in a companion file, and each value
   the builder would refuse, each error naming the file and the group.
2. **Inside an AAR or JAR.** `read` opens `.aar` and `.jar` files with
   `zip`, takes `ENTRY`, then falls back to the companion; an unpacked
   folder's `META-INF` entry. **Done when:** host tests, with AARs and
   JARs written by the test, find the entry, prefer it over a companion,
   fall back to the companion, refuse `application` in an AAR's file, and
   report "no plugin file" naming each place looked.
3. **Registration.** `Project::plugin_root`; `generate` reads each
   registered root, adds the AAR or JAR as `implementation(files(...))`,
   prints `rerun-if-changed`, and refuses a class registered twice.
   **Done when:** a host test generates a project from a source-root file
   and from an AAR, and the generated `GeneratedAppPlugins.kt`, manifest
   and `app/build.gradle.kts` are as `Project::plugin` would have written
   them, plus the `files(...)` line for the AAR.
4. **On a phone.** adsim ships `libmobile-plugin.toml` (in adsim's own
   plan and release), and an example app registers it with
   `plugin_root(adsim_root, None)`. **Done when:** the example's APK shows
   adsim's ad on the S23, as Felt's does with the constants.
5. **Release 0.5.12.** README (the feature, the file, the search order),
   the decision table row, `VERSIONS.md`, tag `v0.5.12`. **Done when:**
   the tag exists and libmorph-build can enable the feature.

Outside this plan, each in its own repository and plan: libmorph-build
turns `plugin-files` on in a patch release; adsim adds its file and
`adsim::build::root()`; Felt moves to that libmorph-build and replaces its
three adsim lines with `plugin_root`.

## 7. Open questions for the owner

- **The feature:** off by default as proposed, or always on (adding
  `toml` and `zip` to every app's build)?
- **Contributions in an AAR's file:** refused as proposed (the AAR's
  manifest has them), or allowed for an AAR whose manifest cannot be
  changed?
- **Step 4's example app:** a new `examples/plugin-root` in libmobile, or
  Felt's poker app once libmorph-build has the feature?

## Amendment — 2026-12-12 14:36 EST: catalogs, adapters in a crate of their own, and one file per built-in plugin

Agreed with the owner on 2026-12-12: "we should also support a naming
convention for companion files which also searches in libmobile (I don't
know if we want common libraries like AdMob to be built-in), we could
also read our toml during build when building libmobile if we do", then
"no, it would be one toml per plugin instead of all in one toml for the
built-in build, right a crate of plugin adapters and third-party
definitions, starting with common ones like AdMob". The plan stays Draft;
section 7's questions stay open.

**A. Companion files named by coordinate, found in catalogs.** Adds to
section 3.

- A *catalog* is a folder of companion files named after the Maven
  coordinate they describe: `<groupId>/<artifactId>.libmobile.toml`,
  or, for one version only, `<groupId>/<artifactId>-<version>.libmobile.toml`,
  which is taken first when it exists. Example:
  `com.google.android.gms/play-services-ads.libmobile.toml`.
- `Project::plugin_catalog(dir)` adds a catalog; catalogs are searched in
  the order they were added. `dir` resolves as `sources` does.
- `plugin_root` also takes a coordinate: a string of exactly three
  `:`-separated parts with no `/`, `\\` or whitespace
  (`com.google.android.gms:play-services-ads:25.5.0`) is a coordinate,
  never a path. It is looked up in the catalogs, and the coordinate
  itself is added as a dependency of the generated app module. A
  coordinate found in no catalog is an error that names each catalog
  searched.
- libmobile ships no catalog of its own.

**B. A group may have no `plugins`.** Replaces section 2's "each key is
optional except `plugins`" and the table's "at least one": `plugins` is
optional, so a group can only add dependencies or manifest elements (a
third-party library that needs no adapter). A group with no plugins and
no contributions is refused.

**C. A catalog entry may carry its adapter's sources.** Replaces, for
catalog entries only, section 2's "in a companion file, `sources` is
refused": a catalog entry's `sources` are relative to the entry's own
file, so a catalog can ship the Kotlin adapter that drives a third-party
SDK beside the definition that names the SDK. `sources` stays refused
in an AAR's or JAR's own file and in a companion file beside an AAR or JAR.

**D. Adapters and third-party definitions live in a crate of their own.**
Neither AdMob nor any other third-party SDK is built into libmobile. A
separate crate, in its own repository and under its own plan, holds the
adapters (`MobileActivityPlugin` objects driving the SDKs) and their
catalog entries, starting with common ones such as AdMob. It exposes its
catalog folder from Rust, and an app adds it with `plugin_catalog`:

```rust
.plugin_catalog(adapters::catalog())
.plugin_root("com.google.android.gms:play-services-ads:25.5.0", None)
```

**E. libmobile's own plugins: one file per plugin, read by libmobile's
build.** Each of libmobile's plugin folders under
`android/java/dev/highbay/libmobile/` gains its own
`libmobile-plugin.toml` (a `main` group: its object, permissions,
manifest elements and dependencies), and libmobile's `build.rs` reads
those files in place of the plugin entries in `codegen::PLUGINS`. Cargo
features still choose which plugins are staged. The generated
`GeneratedPlugins.kt` and `libmobile.gradle` stay byte for byte the same
for every feature set; this is checked by a test that compares them
before and after.

**F. Dependencies.** Replaces section 4's first point: `toml` becomes a
build-dependency of libmobile always (for E), and a normal dependency
under `plugin-files`; `zip` stays under `plugin-files`.

**G. API.** Adds to section 5:

```rust
impl Project {
    /// A folder of companion files named by coordinate (amendment A).
    pub fn plugin_catalog(self, dir: impl AsRef<Path>) -> Self;
}
// plugin_file
pub const CATALOG_SUFFIX: &str = ".libmobile.toml";
pub fn is_coordinate(s: &str) -> bool;
// Found gains:
//     Catalog { file: PathBuf, coordinate: String },
pub fn read_in(catalogs: &[PathBuf], path_or_coordinate: &str, group: Option<&str>)
    -> io::Result<(Found, Vec<AppPlugin>)>;
```

**H. Steps.** Adds to section 6, before step 4:

- **3a. Catalogs.** `plugin_catalog`, coordinates in `plugin_root`,
  groups without plugins, catalog sources. **Done when:** host tests find
  a version-specific entry before the general one, add the coordinate as
  a dependency, read a group with no plugins, take an entry's `sources`
  relative to the entry, and name every catalog searched when a
  coordinate is missing.

And after step 5 (release 0.5.12):

- **6. libmobile's own plugins from their files** (amendment E),
  released as 0.5.13, a patch since no public API changes. **Done
  when:** every plugin folder has its file, `codegen::PLUGINS` no longer
  lists their contributions, and the before-and-after test passes for
  every feature set.

## Amendment — 2026-12-12 14:36 EST: one backslash

Corrects amendment A's coordinate rule, which reads "no `/`, `\\\\` or
whitespace": the character meant is a single backslash (`\\`), as in a
Windows path.

## Amendment — 2026-12-12 14:36 EST: the backslash, again

The previous amendment's quotes came out doubled as well. Amendment A's
coordinate rule reads "no `/`, `\\` or whitespace"; the characters meant
are a slash and one backslash (`\`), as in a Windows path. This
replaces both earlier wordings.

## Amendment — 2026-12-12 14:42 EST: implementation started; the document is now immutable

The owner, 2026-12-12: "keep that as a draft plan, let's start with the
first-party plugins like adsim naming their own libmobile toml" (the
adapters crate of amendment D stays a draft, with no repository yet).
Implementation starts with this commit: step 1 for source-root files and
companion `.toml` files given by path, and step 3's `plugin_root` for
them. Section 7's first question is taken as proposed: `plugin-files` is
off by default. Its other two questions, AAR and JAR files (step 2),
catalogs (step 3a), the phone check, the release and the built-in plugins'
files are still to come. The document is now immutable: it changes only
on the owner's explicit instruction, and departures are recorded in
CHANGES.md.
