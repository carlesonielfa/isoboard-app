//! Version-one TOML parsing and atomic persistence.
//!
//! The file on disk is the only record of what this build does not own:
//! unknown keys and Profiles it cannot load. Saving re-reads the file, finds
//! those parts and merges the new configuration around them with `toml_edit`,
//! which also keeps the user's comments and formatting.

use super::types::*;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug)]
pub(super) struct LoadedConfig {
    pub(super) config: AppConfig,
    pub(super) file: FileState,
}

/// What the file holds beyond the typed configuration.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FileState {
    /// Dotted paths of the settings and Profiles this build ignores and
    /// keeps on save.
    pub(crate) unknown: Vec<String>,
    /// The file's version when a newer release wrote a format this build
    /// can read but must not write.
    pub(crate) newer_version: Option<u32>,
}

/// One step into the TOML document. Array entries are addressed by their
/// position in the file.
#[derive(Clone, Debug, PartialEq)]
enum Segment {
    Key(String),
    Index(usize),
}

fn child(path: &[Segment], segment: Segment) -> Vec<Segment> {
    let mut path = path.to_vec();
    path.push(segment);
    path
}

fn display(path: &[Segment]) -> String {
    let mut text = String::new();
    for segment in path {
        match segment {
            Segment::Key(key) => {
                if !text.is_empty() {
                    text.push('.');
                }
                text.push_str(key);
            }
            Segment::Index(index) => text.push_str(&format!("[{index}]")),
        }
    }
    text
}

fn ignored_segments(path: &serde_ignored::Path) -> Vec<Segment> {
    match path {
        serde_ignored::Path::Root => Vec::new(),
        serde_ignored::Path::Seq { parent, index } => {
            child(&ignored_segments(parent), Segment::Index(*index))
        }
        serde_ignored::Path::Map { parent, key } => {
            child(&ignored_segments(parent), Segment::Key(key.clone()))
        }
        serde_ignored::Path::Some { parent }
        | serde_ignored::Path::NewtypeStruct { parent }
        | serde_ignored::Path::NewtypeVariant { parent } => ignored_segments(parent),
    }
}

/// A parsed file: the typed configuration plus the paths of everything in
/// the file that the configuration does not hold.
struct Scanned {
    config: AppConfig,
    foreign: Vec<Vec<Segment>>,
    newer_version: Option<u32>,
}

pub(super) fn parse_config(path: &Path, raw: &str) -> Result<LoadedConfig, ConfigError> {
    let scanned = scan(path, raw)?;
    let mut unknown: Vec<_> = scanned.foreign.iter().map(|path| display(path)).collect();
    unknown.sort();
    Ok(LoadedConfig {
        config: scanned.config,
        file: FileState {
            unknown,
            newer_version: scanned.newer_version,
        },
    })
}

fn scan(path: &Path, raw: &str) -> Result<Scanned, ConfigError> {
    let value: toml::Value = toml::from_str(raw).map_err(|error| {
        ConfigError::parse(
            path,
            format!("could not parse config {}: {error}", path.display()),
        )
    })?;
    let version = match value.get("version") {
        None => i64::from(CONFIG_VERSION),
        Some(value) => value
            .as_integer()
            .ok_or_else(|| ConfigError::parse(path, "config version must be an integer"))?,
    };
    let version = u32::try_from(version)
        .map_err(|_| ConfigError::parse(path, "config version must be a positive integer"))?;
    if version < CONFIG_VERSION {
        return Err(ConfigError::validation(
            path,
            format!("unsupported config version {version}; expected {CONFIG_VERSION}"),
            None,
        ));
    }
    let newer_version = (version > CONFIG_VERSION).then_some(version);
    // A newer format is read as far as this build understands it, and the
    // controller refuses to write it.
    let explain = |mut error: ConfigError| {
        if let Some(version) = newer_version {
            error.message = format!(
                "config version {version} was written by a newer isoboard and cannot be read: {}",
                error.message
            )
            .into_boxed_str();
        }
        error
    };

    let parse_error = |error: toml::de::Error| {
        explain(ConfigError::parse(
            path,
            format!("could not parse config {}: {error}", path.display()),
        ))
    };
    let mut foreign = Vec::new();
    let deserializer = toml::Deserializer::parse(raw).map_err(parse_error)?;
    let mut config: AppConfig = serde_ignored::deserialize(deserializer, |ignored| {
        foreign.push(ignored_segments(&ignored));
    })
    .map_err(parse_error)?;
    config.version = CONFIG_VERSION;
    foreign.extend(ignored_profile_keys(&config, &value));
    foreign.extend(config.processing.unavailable.keys().map(|id| {
        vec![
            Segment::Key("processing".into()),
            Segment::Key("profiles".into()),
            Segment::Key(id.clone()),
        ]
    }));
    config.validate(path).map_err(explain)?;
    Ok(Scanned {
        config,
        foreign,
        newer_version,
    })
}

/// Profiles are read from raw values so one bad profile cannot fail the file,
/// which hides their keys from the file-wide `serde_ignored` pass.
fn ignored_profile_keys(config: &AppConfig, document: &toml::Value) -> Vec<Vec<Segment>> {
    let Some(saved) = document
        .get("processing")
        .and_then(|processing| processing.get("profiles"))
    else {
        return Vec::new();
    };
    let mut ignored = Vec::new();
    for id in config.processing.profiles.keys() {
        let Some(raw) = saved.get(id) else {
            continue;
        };
        let profile = [
            Segment::Key("processing".into()),
            Segment::Key("profiles".into()),
            Segment::Key(id.clone()),
        ];
        let _ = serde_ignored::deserialize::<_, _, crate::profiles::ProcessingProfile>(
            raw.clone(),
            |path| {
                let mut segments = profile.to_vec();
                segments.extend(ignored_segments(&path));
                ignored.push(segments);
            },
        );
    }
    ignored
}

pub(super) fn write_config(path: &Path, config: &AppConfig) -> Result<(), ConfigError> {
    let parent = path.parent().ok_or_else(|| {
        ConfigError::io(
            path,
            format!("config path {} has no parent directory", path.display()),
        )
    })?;
    fs::create_dir_all(parent).map_err(|error| {
        ConfigError::io(
            path,
            format!(
                "could not create config directory {}: {error}",
                parent.display()
            ),
        )
    })?;

    let fresh = toml::to_string_pretty(config)
        .map_err(|error| ConfigError::io(path, format!("could not serialize config: {error}")))?;
    let content = match fs::read_to_string(path) {
        Ok(raw) => merge_into_file(path, &raw, &fresh)?,
        Err(_) => fresh,
    };
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config.toml");
    let temp_path = parent.join(format!(".{file_name}.{}.tmp", std::process::id()));

    fs::write(&temp_path, content).map_err(|error| {
        ConfigError::io(
            path,
            format!(
                "could not write temporary config {}: {error}",
                temp_path.display()
            ),
        )
    })?;
    if let Err(error) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(ConfigError::io(
            path,
            format!("could not replace config {}: {error}", path.display()),
        ));
    }
    Ok(())
}

/// Applies the freshly serialized configuration to the current file, keeping
/// what this build does not own along with comments, key order and value
/// formatting. A file with errors is never overwritten, so a hand edit that
/// went wrong is not lost.
fn merge_into_file(path: &Path, raw: &str, fresh: &str) -> Result<String, ConfigError> {
    let scanned = scan(path, raw)?;
    let mut base: toml_edit::DocumentMut = raw.parse().expect("scan accepted the TOML");
    let fresh_document: toml_edit::DocumentMut =
        fresh.parse().expect("the serializer writes valid TOML");
    let foreign = Foreign(scanned.foreign);
    merge_tables(
        base.as_table_mut(),
        fresh_document.as_table(),
        &[],
        &foreign,
    );
    let merged = base.to_string();
    // The merged file must hold exactly what is being saved. Comparing the
    // serialized forms ignores state the file does not store, such as the
    // active Profile chosen in place of an unavailable one.
    let reread = scan(path, &merged)
        .ok()
        .and_then(|reread| toml::to_string_pretty(&reread.config).ok());
    if reread.as_deref() == Some(fresh) {
        return Ok(merged);
    }
    Err(ConfigError::io(
        path,
        "could not save the settings without changing other content in the file",
    ))
}

/// Paths in the current file that the configuration does not hold.
struct Foreign(Vec<Vec<Segment>>);

impl Foreign {
    /// Whether everything at `path` is foreign, so the merge must keep it even
    /// though the configuration has no such key. A table the configuration
    /// dropped, such as a deleted Profile or a cleared `options` table, takes
    /// its foreign keys with it.
    fn only(&self, item: &toml_edit::Item, path: &[Segment]) -> bool {
        if self.0.iter().any(|foreign| foreign.as_slice() == path) {
            return true;
        }
        item.as_table_like().is_some_and(|table| {
            !table.is_empty()
                && table
                    .iter()
                    .all(|(key, item)| self.only(item, &child(path, Segment::Key(key.into()))))
        })
    }
}

/// Merges a table or an inline table into its counterpart in the file.
fn merge_tables(
    base: &mut dyn toml_edit::TableLike,
    fresh: &dyn toml_edit::TableLike,
    path: &[Segment],
    foreign: &Foreign,
) {
    let stale: Vec<String> = base
        .iter()
        .filter(|(key, item)| {
            !fresh.contains_key(key)
                && !foreign.only(item, &child(path, Segment::Key((*key).into())))
        })
        .map(|(key, _)| key.to_owned())
        .collect();
    for key in stale {
        base.remove(&key);
    }
    for (key, item) in fresh.iter() {
        match base.get_mut(key) {
            Some(existing) => merge_item(
                existing,
                item,
                &child(path, Segment::Key(key.into())),
                foreign,
            ),
            None => {
                base.insert(key, unpositioned(item));
            }
        }
    }
}

fn merge_item(
    base: &mut toml_edit::Item,
    fresh: &toml_edit::Item,
    path: &[Segment],
    foreign: &Foreign,
) {
    use toml_edit::{Item, Value};
    match (&mut *base, fresh) {
        (Item::Table(base), Item::Table(fresh)) => merge_tables(base, fresh, path, foreign),
        (Item::ArrayOfTables(base), Item::ArrayOfTables(fresh)) => {
            merge_array_of_tables(base, fresh, path, foreign)
        }
        (Item::Value(Value::InlineTable(base)), Item::Value(Value::InlineTable(fresh))) => {
            merge_tables(base, fresh, path, foreign)
        }
        (Item::Value(Value::InlineTable(base)), Item::Table(fresh)) => {
            merge_tables(base, &fresh.clone().into_inline_table(), path, foreign)
        }
        (Item::Value(base), Item::Value(fresh)) => {
            if !same_value(base, fresh) {
                let decor = base.decor().clone();
                *base = fresh.clone();
                *base.decor_mut() = decor;
            }
        }
        _ => *base = unpositioned(fresh),
    }
}

/// Entries such as capture bindings are matched by `id`, or by position when
/// they have none, so each keeps its own comments and foreign keys. Entries
/// the configuration dropped go with everything in them.
fn merge_array_of_tables(
    base: &mut toml_edit::ArrayOfTables,
    fresh: &toml_edit::ArrayOfTables,
    path: &[Segment],
    foreign: &Foreign,
) {
    fn id(table: &toml_edit::Table) -> Option<&str> {
        table.get("id").and_then(toml_edit::Item::as_str)
    }
    let previous: Vec<toml_edit::Table> = base.iter().cloned().collect();
    let mut merged = toml_edit::ArrayOfTables::new();
    for (index, entry) in fresh.iter().enumerate() {
        let matching = match id(entry) {
            Some(entry_id) => previous
                .iter()
                .position(|table| id(table) == Some(entry_id)),
            None => (index < previous.len()).then_some(index),
        };
        merged.push(match matching {
            Some(position) => {
                let mut table = previous[position].clone();
                merge_tables(
                    &mut table,
                    entry,
                    &child(path, Segment::Index(position)),
                    foreign,
                );
                table
            }
            None => {
                let mut table = entry.clone();
                clear_positions(&mut table);
                table
            }
        });
    }
    *base = merged;
}

fn same_value(left: &toml_edit::Value, right: &toml_edit::Value) -> bool {
    use toml_edit::Value;
    match (left, right) {
        (Value::String(left), Value::String(right)) => left.value() == right.value(),
        (Value::Integer(left), Value::Integer(right)) => left.value() == right.value(),
        (Value::Float(left), Value::Float(right)) => left.value() == right.value(),
        (Value::Boolean(left), Value::Boolean(right)) => left.value() == right.value(),
        (Value::Datetime(left), Value::Datetime(right)) => left.value() == right.value(),
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right.iter())
                    .all(|(left, right)| same_value(left, right))
        }
        (Value::InlineTable(left), Value::InlineTable(right)) => {
            left.len() == right.len()
                && left.iter().all(|(key, value)| {
                    right.get(key).is_some_and(|other| same_value(value, other))
                })
        }
        _ => false,
    }
}

/// New tables carry positions from the freshly serialized document. Without
/// them, each renders right after the table before it in the merged file.
fn unpositioned(item: &toml_edit::Item) -> toml_edit::Item {
    let mut item = item.clone();
    match &mut item {
        toml_edit::Item::Table(table) => clear_positions(table),
        toml_edit::Item::ArrayOfTables(tables) => tables.iter_mut().for_each(clear_positions),
        _ => {}
    }
    item
}

fn clear_positions(table: &mut toml_edit::Table) {
    table.set_position(None);
    for (_, item) in table.iter_mut() {
        match item {
            toml_edit::Item::Table(table) => clear_positions(table),
            toml_edit::Item::ArrayOfTables(tables) => tables.iter_mut().for_each(clear_positions),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::bindings::ShortcutBinding;
    use crate::config::types::OverlayPosition;
    use crate::inference_profiles::ReasoningLevel;
    use std::path::Path;

    #[test]
    fn overlay_settings_default_and_keep_unknown_presets() {
        let path = Path::new("config.toml");
        let default = parse_config(path, "version = 1\n").unwrap();
        assert!(default.config.capture.overlay_enabled);
        assert_eq!(
            default.config.capture.overlay_position,
            OverlayPosition::BottomCenter
        );

        let top_left = parse_config(
            path,
            "version = 1\n[capture]\noverlay_enabled = false\noverlay_position = 'top_left'\n",
        )
        .unwrap();
        assert!(!top_left.config.capture.overlay_enabled);
        assert_eq!(
            top_left.config.capture.overlay_position,
            OverlayPosition::TopLeft
        );

        let future = parse_config(
            path,
            "version = 1\n[capture]\noverlay_position = 'elsewhere'\n",
        )
        .unwrap();
        assert_eq!(
            future.config.capture.overlay_position.value(),
            OverlayPosition::BottomCenter
        );
        assert!(parse_config(path, "version = 1\n[capture]\noverlay_position = 4\n").is_err());
    }

    #[test]
    fn parse_config_normalizes_empty_inference_options() {
        let loaded = parse_config(
            Path::new("config.toml"),
            r#"
version = 1

[processing.profiles.default]
name = "OCR"
[processing.profiles.default.model_settings]
provider = "openai_api"
model = "vision-model"

[processing.profiles.default.model_settings.options]
"#,
        )
        .unwrap();
        assert!(loaded.config.processing.profiles["default"]
            .model_settings
            .as_ref()
            .unwrap()
            .options
            .is_none());
    }

    #[test]
    fn parse_config_keeps_typed_inference_options() {
        let loaded = parse_config(
            Path::new("config.toml"),
            r#"
version = 1

[processing.profiles.default]
name = "OCR"
[processing.profiles.default.model_settings]
provider = "openai_api"
model = "vision-model"

[processing.profiles.default.model_settings.options]
temperature = 0.5
max_output_tokens = 256
reasoning = "high"
request_timeout_seconds = 90
"#,
        )
        .unwrap();
        let options = loaded.config.processing.profiles["default"]
            .model_settings
            .as_ref()
            .unwrap()
            .options
            .as_ref()
            .unwrap();
        assert_eq!(options.temperature, Some(0.5));
        assert_eq!(options.max_output_tokens, Some(256));
        assert_eq!(options.reasoning, Some(ReasoningLevel::High));
        assert_eq!(options.request_timeout_seconds, Some(90));
    }

    #[test]
    fn parse_config_reports_unknown_inference_option() {
        let loaded = parse_config(
            Path::new("config.toml"),
            r#"
version = 1

[processing.profiles.default]
name = "OCR"
[processing.profiles.default.model_settings]
provider = "openai_api"
model = "vision-model"

[processing.profiles.default.model_settings.options]
temperature = 0.5
sampling = 0.5
"#,
        )
        .unwrap();
        assert_eq!(
            loaded.file.unknown,
            ["processing.profiles.default.model_settings.options.sampling"]
        );
    }

    #[test]
    fn unknown_inference_options_survive_an_otherwise_empty_options_table() {
        let raw = "version = 1\n[processing.profiles.default]\nname = \"OCR\"\n[processing.profiles.default.model_settings]\nprovider = \"openai_api\"\nmodel = \"vision-model\"\n[processing.profiles.default.model_settings.options]\nsampling = 0.5\n";
        let loaded = parse_config(Path::new("config.toml"), raw).unwrap();
        let directory = tempfile::tempdir().unwrap();
        let (reloaded, written) = save(&directory, raw, &loaded.config);
        assert_eq!(reloaded.file.unknown, loaded.file.unknown);
        assert!(written.contains("sampling = 0.5"), "{written}");
    }

    const NEWER_CONFIG: &str = r#"
version = 1
future_flag = true

[future_section]
level = 3

[capture]
overlay_enabled = false

[[capture.bindings]]
id = "default"
shortcut = "CommandOrControl+Shift+2"

[[capture.bindings]]
id = "second"
shortcut = "CommandOrControl+Shift+3"
profile_id = "other"
future_binding_option = "keep"

[processing]
active_profile = "default"

[processing.profiles.default]
name = "Default"
future_profile_option = ["a", "b"]

[processing.profiles.other]
name = "Other"
future_profile_option = 1
"#;

    /// Saves `config` over a file holding `original`, then reads it back.
    fn save(
        directory: &tempfile::TempDir,
        original: &str,
        config: &AppConfig,
    ) -> (LoadedConfig, String) {
        let path = directory.path().join("config.toml");
        fs::write(&path, original).unwrap();
        write_config(&path, config).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        (parse_config(&path, &raw).unwrap(), raw)
    }

    #[test]
    fn unknown_settings_survive_a_save_unchanged() {
        let loaded = parse_config(Path::new("config.toml"), NEWER_CONFIG).unwrap();
        assert_eq!(
            loaded.file.unknown,
            [
                "capture.bindings[1].future_binding_option",
                "future_flag",
                "future_section",
                "processing.profiles.default.future_profile_option",
                "processing.profiles.other.future_profile_option",
            ]
        );

        let directory = tempfile::tempdir().unwrap();
        let (reloaded, raw) = save(&directory, NEWER_CONFIG, &loaded.config);
        assert_eq!(reloaded.config, loaded.config);
        assert_eq!(reloaded.file.unknown, loaded.file.unknown);
        assert!(raw.contains("[future_section]\nlevel = 3"), "{raw}");
    }

    #[test]
    fn unknown_settings_follow_their_entry_and_drop_with_it() {
        let loaded = parse_config(Path::new("config.toml"), NEWER_CONFIG).unwrap();
        let mut config = loaded.config.clone();
        config.capture.bindings.insert(
            1,
            ShortcutBinding {
                id: "third".into(),
                shortcut: "CommandOrControl+Shift+4".into(),
                profile_id: Some("other".into()),
            },
        );
        config.processing.profiles.remove("default");
        config.processing.active_profile = "other".into();

        let directory = tempfile::tempdir().unwrap();
        let (reloaded, raw) = save(&directory, NEWER_CONFIG, &config);
        assert_eq!(
            reloaded.file.unknown,
            [
                "capture.bindings[2].future_binding_option",
                "future_flag",
                "future_section",
                "processing.profiles.other.future_profile_option",
            ]
        );
        assert!(!raw.contains("[\"a\", \"b\"]"), "{raw}");

        // A Profile created later under the deleted ID starts clean.
        let mut recreated = config.clone();
        let mut fresh = recreated.processing.profiles["other"].clone();
        fresh.name = "Fresh".into();
        recreated
            .processing
            .profiles
            .insert("default".into(), fresh);
        let (_, raw) = save(&directory, &raw, &recreated);
        assert_eq!(raw.matches("future_profile_option").count(), 1, "{raw}");
    }

    #[test]
    fn unavailable_profiles_stay_exactly_as_written() {
        let raw = r#"version = 1

[processing]
active_profile = "default"

[processing.profiles.default]
name = "Default"

# Written by a newer isoboard.
[processing.profiles.future]
name = "Future"
rules_model_mode = "adaptive"
created = 2026-01-01T00:00:00Z
"#;
        let loaded = parse_config(Path::new("config.toml"), raw).unwrap();
        assert!(loaded.config.processing.unavailable.contains_key("future"));
        assert_eq!(loaded.file.unknown, ["processing.profiles.future"]);

        let mut config = loaded.config.clone();
        config.processing.profiles.get_mut("default").unwrap().name = "Renamed".into();
        let directory = tempfile::tempdir().unwrap();
        let (reloaded, written) = save(&directory, raw, &config);
        assert_eq!(reloaded.config, config);
        let future = &raw[raw.find("# Written").unwrap()..];
        assert!(written.contains(future), "{written}");
    }

    #[test]
    fn a_new_profile_saves_while_the_saved_active_profile_is_unavailable() {
        // The active Profile here is derived, not stored: the first usable one.
        let raw = r#"version = 1

[processing]
active_profile = "future"

[processing.profiles.future]
name = "Future"
rules_model_mode = "adaptive"

[processing.profiles.zeta]
name = "Zeta"
"#;
        let loaded = parse_config(Path::new("config.toml"), raw).unwrap();
        let mut config = loaded.config.clone();
        let mut added = config.processing.profiles["zeta"].clone();
        added.name = "Added".into();
        config.processing.profiles.insert("profile-1".into(), added);

        let directory = tempfile::tempdir().unwrap();
        let (_, written) = save(&directory, raw, &config);
        assert!(written.contains("active_profile = \"future\""), "{written}");
        assert!(
            written.contains("[processing.profiles.profile-1]"),
            "{written}"
        );
    }

    #[test]
    fn a_file_with_errors_is_not_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.toml");
        let broken = "version = 1\n[ui]\nmode = \"basic\"\nsounds_enabled = \n";
        fs::write(&path, broken).unwrap();
        assert!(write_config(&path, &AppConfig::default()).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), broken);
    }

    const COMMENTED_CONFIG: &str = r#"# isoboard settings, edited by hand
version = 1

[ui]
mode = "advanced" # I like the extra options
sounds_enabled = true

[[capture.bindings]]
id = "default"
shortcut = "CommandOrControl+Shift+2"

# Tables go to the work profile.
[[capture.bindings]]
id = "work"
shortcut = "CommandOrControl+Shift+3"
profile_id = "work"

[processing]
active_profile = "default"

# The everyday profile.
[processing.profiles.default]
name = "Default"
model_settings = { provider = "openai_api", model = "gpt-small" }

[processing.profiles.work]
name = "Work"
"#;

    #[test]
    fn saving_keeps_comments_and_formatting() {
        let directory = tempfile::tempdir().unwrap();
        let loaded = parse_config(Path::new("config.toml"), COMMENTED_CONFIG).unwrap();

        let mut config = loaded.config.clone();
        config.ui.sounds_enabled = false;
        config.capture.bindings.insert(
            1,
            ShortcutBinding {
                id: "notes".into(),
                shortcut: "CommandOrControl+Shift+4".into(),
                profile_id: Some("work".into()),
            },
        );
        config
            .processing
            .profiles
            .get_mut("default")
            .unwrap()
            .model_settings
            .as_mut()
            .unwrap()
            .model = "gpt-large".into();
        let mut extra = config.processing.profiles["work"].clone();
        extra.name = "Extra".into();
        config.processing.profiles.insert("extra".into(), extra);

        let (reloaded, raw) = save(&directory, COMMENTED_CONFIG, &config);
        assert_eq!(reloaded.config, config);
        for kept in [
            "# isoboard settings, edited by hand",
            "mode = \"advanced\" # I like the extra options",
            "sounds_enabled = false",
            "# Tables go to the work profile.\n[[capture.bindings]]\nid = \"work\"",
            "# The everyday profile.\n[processing.profiles.default]",
            "model_settings = { provider = \"openai_api\", model = \"gpt-large\" }",
            "[processing.profiles.extra]\nname = \"Extra\"",
        ] {
            assert!(raw.contains(kept), "missing {kept:?} in\n{raw}");
        }
        let notes = raw.find("id = \"notes\"").unwrap();
        assert!(raw.find("id = \"default\"").unwrap() < notes);
        assert!(notes < raw.find("id = \"work\"").unwrap(), "{raw}");
    }
}
