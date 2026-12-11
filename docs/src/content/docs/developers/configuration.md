---
title: Configuration system
description: "How isoboard configuration works: the runtime config.toml schema, validation, last-valid behavior, file watcher, and build-time JSONC files."
sidebar:
  label: Configuration
  order: 4
---

isoboard has two configuration layers. The runtime layer is a user-editable `config.toml` that the Rust `config/` module validates, saves atomically, and watches for external edits. The build-time layer is four JSONC files under `config/` that are embedded in the binary and shared with the frontend. Neither layer holds secrets.

## Runtime configuration: `config.toml`

### Location

Release builds read `config.toml` from the Tauri app config directory for the `app.isoboard` identifier.

<!-- os:macos -->
- On macOS: `~/Library/Application Support/app.isoboard/config.toml`.

<!-- os:windows -->
- On Windows: `%APPDATA%\app.isoboard\config.toml`. The disposable models.dev catalog cache sits in `%LOCALAPPDATA%\app.isoboard\`.

Debug builds read `ISOBOARD_CONFIG_PATH` when it is set and `.dev/config.toml` otherwise. See [Development setup](../setup/). Data that is not configuration sits in files beside it, such as `history.sqlite3`, `licensing.json`, and the `models/` folder. On Windows, a `tray-notice-shown` marker records that the one-time system tray notification was sent.

### Schema version policy

Configuration files written by earlier releases must keep loading. The schema is **version 1**, and additive changes keep it there. `CONFIG_VERSION` in `src-tauri/src/config/types.rs` is the single constant.

- An empty file, a file with only `version = 1`, and files with omitted sections or fields load the documented defaults.
- A value of the wrong type, invalid TOML, a version below 1, and cross-Profile problems such as duplicate names are errors. The app keeps the last valid configuration.
- Persisted structs must not use `deny_unknown_fields`. Whatever a newer build may write loads in an older one, as described in [Forward compatibility](#forward-compatibility).
- A change that existing files cannot load needs a migration, with a test that upgrades a file written in the previous format. Never discard user data the app cannot interpret.
- The defaults are version 1, the standard default capture binding (`default`), the `default` Profile, and empty provider and provisioning records.

The models.dev catalog cache is disposable data, not a configuration format. An unsupported cache is discarded and refreshed, with no migration. Refresh uses conditional `ETag` and `Last-Modified` requests and a body hash, and a valid current cache survives network failure.

### Forward compatibility

An older build must load a file a newer build wrote, and must not lose what it does not understand when it saves.

| What the file holds | How this build handles it |
|---|---|
| An unknown field | Stays in the file. `serde_ignored` finds it for the snapshot, and each save re-reads the file and leaves it in place (see [Saving](#saving-keeps-formatting)). It goes away with its parent, such as a deleted Profile or capture binding. |
| An unknown enum string outside Profiles (`ui.mode`, `capture.overlay_position`, `inference.provisioned_providers`) | The field is a `Recognized<T>` (`config/recognized.rs`). It keeps the written string, which is saved back unchanged, while the app acts on the default. A value that is not a string is still an error. |
| An unknown provider ID under `inference.providers` | Skipped by validation and the snapshot, and kept in the map. Its credential reference still counts as in use. |
| A Profile that fails to load or fails its own checks | Stays in the file untouched. `ProcessingConfig.unavailable` holds only its name and models. It is hidden from the snapshot along with its shortcuts, which are not registered. Its name and shortcuts stay reserved, and the errors for a clash say that a Profile from a newer isoboard uses them. If it was the active Profile, the first usable Profile is used and the saved `active_profile` is kept until the user selects another. A file with no usable Profile is an error. |
| A higher `version` | Loaded as far as this build understands it, and read-only: `apply_candidate` refuses every save, and startup provisioning is not written. `newerConfigVersion` in the snapshot drives a notice in **Settings**. |

`ConfigSnapshot.unknownSettings` lists ignored keys and unavailable Profiles by path, and **Settings** shows them under **Configuration file**. Unknown enum strings are not listed; the app shows the default it acts on.

### Saving keeps formatting

The file on disk is the only record of what this build does not own. `write_config` serializes the typed configuration, re-reads the file to find its foreign paths (ignored keys and unavailable Profiles), and merges the serialized text into it with `toml_edit`:

- Unchanged values keep their formatting and comments. Changed values keep the comments around them, and new tables are placed after their siblings.
- A key the configuration no longer has is removed, unless everything under it is foreign. So a deleted Profile takes its unknown keys with it, while an `options` table holding only a newer release's option stays. Clearing every known option removes the `options` table, together with any unknown option in it.
- Capture bindings are matched by `id`, so each keeps its own comments and unknown keys.

The merged file must read back and serialize to the same text as the configuration being saved, or the save fails with an error instead of writing. Comparing serialized text ignores state the file does not store, such as the Profile used in place of an unavailable active one. A missing file gets the fresh serialization. A file with errors is never overwritten: the save fails with the file's own error. Comments attached to a removed key or Profile go with it.

### Top-level sections

`AppConfig` has these sections. `types.rs` is authoritative for fields.

| Section | Contents |
|---|---|
| `version` | Schema version, `1` |
| `capture` | Capture bindings (an extensible list of shortcut bindings, each referencing a Profile by ID, with one `default` binding that uses the active Profile) and the overlay position |
| `shortcuts` | The shortcut that opens the settings window. It must not collide with a capture shortcut |
| `ui` | Mode (`basic`, `advanced`, `debug`) and the sounds setting |
| `processing` | The active Profile ID and the map of Profiles. Each Profile owns its conversion flags, application mode, Additional Rules, prompt template overrides, and model settings for one or two stages |
| `inference` | Fixed provider records (optional endpoint and an opaque credential reference) and `provisioned_providers`, the provisioning ledger |

Profiles own their model settings. Provider credentials and endpoints live in the shared provider records and are never copied into Profiles. See [Inference](../inference/) for the model settings, and [Secrets and Keychain](../secrets/) for credential references.

### Validation

`AppConfig::validate` runs after parsing and after every mutation. It rejects:

- An unsupported version.
- No Profiles, or an active Profile that does not exist.
- Invalid Profile IDs, invalid or duplicate names (compared trimmed and case-insensitively), and Additional Rules above the configured byte limit or with unsupported control characters.
- Invalid capture bindings or open shortcut, and an open shortcut that matches a capture shortcut.
- Invalid provider or model settings, including out-of-range options.

Prompt template overrides are normalized and validated during parsing. Validation bounds such as name length and byte limits come from `config/application.jsonc` so the frontend and Rust agree.

### Errors and the last valid configuration

`ConfigError` carries a kind (I/O, parse, validation, conflict, or runtime), the path, a message, an optional offending value, a revision number, and the current registered bindings. The frontend receives it as the `ConfigError` event.

| Situation | Behavior |
|---|---|
| File missing at startup | Defaults are created and written |
| File invalid at startup | Defaults are used in memory, the file is left untouched, and an error is emitted. The file is not overwritten |
| Valid external edit while running | The new configuration is applied, shortcuts are re-registered, and a `ConfigSnapshot` event is emitted |
| Invalid external edit while running | The previous valid configuration stays active, and an error is emitted. Fixing the file clears the error |
| Mutation fails (for example a shortcut cannot register) | The controller rolls back to the previous state and returns the error |

The controller also applies provisioning on load. Built-in Profiles are created once per provider, and the ledger in the `inference` section stops them from reappearing after you delete them. When provisioning or model normalization changes the file, the app writes it back.

### Writes

`storage::write_config` serializes with `toml::to_string_pretty` to a temporary file named `.config.toml.<pid>.tmp` in the same directory, then renames it over the target. A failed rename removes the temporary file. Readers never see a partial file.

### File watcher

`watcher.rs` watches the config **directory** (non-recursive) rather than the file alone, so atomic replacement and editor save strategies still trigger reloads. It filters events to the config path and sends them to a worker thread. The worker waits 150 ms, drains queued events, locks the controller, and calls `reload_from_disk`. A result that equals the current state is ignored.

### Module responsibilities

| File | Responsibility |
|---|---|
| `config/types.rs` | Version-one schema, validation, snapshots, `ConfigError` |
| `config/storage.rs` | TOML parsing, version check, and atomic writes |
| `config/controller.rs` | Transactional state, Profile and binding changes, shortcut registration, rollback, reloads |
| `config/watcher.rs` | Debounced directory watching and event emission |
| `config/tauri.rs` | Native startup, path resolution, the global shortcut plugin, shortcut runtime adapter |
| `config/commands.rs`, `config/inference_commands.rs` | Tauri IPC handlers for configuration, Profiles, and provider access |
| `config/provider_auth.rs` | Provider credential helpers used by the commands |
| `config/bindings.rs` | Shortcut parsing and native shortcut IDs |
| `config/mod.rs` | Small facade used by `lib.rs` |

Keep validation and state transitions in `controller.rs` and `types.rs`. Platform or IPC integrations stay in their adapter modules. `inference_profiles.rs` owns the persisted `InferenceOptions` and `ReasoningLevel` types.

## Build-time configuration: JSONC

Four files under `config/` hold public settings that ship inside the app. Rust embeds each file with `include_str!`, and a shared parser (`config_jsonc.rs`, built on `jsonc-parser`) reads comments and trailing commas. It rejects every other JSON extension, such as unquoted keys, single quotes, hexadecimal numbers, and missing commas.

| File | Owns | Rust schema |
|---|---|---|
| `config/product.jsonc` | Support address, checkout URL, documentation URL, bundled legal and third-party document paths, evaluation days, support months, covered major version, license-key prefix, Polar identifiers, validation URL and timeouts, validation and polling intervals | `product_config.rs` (`PRODUCT`) |
| `config/application.jsonc` | Shared validation limits (Additional Rules and prompt template bytes, Profile name length, temperature range, output tokens, request timeouts), History retention defaults, UI and native feedback timings | `application_config.rs` (`APPLICATION`) |
| `config/services.jsonc` | Endpoints and timeouts per integration: models.dev and Hugging Face | `application_config.rs` (`SERVICES`) |
| `config/model-defaults.jsonc` | The setup local model ID, provider display labels, the built-in Profile definitions, and the model updates offered to existing Profiles | `application_config.rs` (`MODEL_DEFAULTS`) |

Every schema uses `deny_unknown_fields`, so a typo fails instead of being ignored.

### How the values are parsed and shared

1. Each value is a `LazyLock` static. The first access parses the embedded file and panics with `invalid <file>.jsonc` if it is invalid. The `application_config.rs` tests read each of its three files, so an invalid file fails `cargo test` instead of a user's launch.
2. `contracts::export_typescript` parses the same files and writes them into `src/lib/generated/bindings.ts` as `PRODUCT_CONFIG`, `APPLICATION_CONFIG`, and `MODEL_DEFAULTS`. `services.jsonc` stays Rust-side.
3. The frontend imports them through `$lib/product-config` and `$lib/application-config`, so both sides use the same limits and policies.
4. Edit the JSONC and rebuild. `bun run dev`, `build`, `check`, and `test` regenerate bindings first. Restart a running development session. `make bindings-check` fails when the committed bindings are stale.

Existing user data is never rewritten by a configuration change. Changing the default models does not touch saved Profiles. Changing trial days does not reset a stored evaluation start. Support deadlines come only from license validation responses.

The Polar product ID is reference metadata. Validation checks the organization and benefit that grant the license.

### What belongs here and what does not

Put a value here when it is public, shared between Rust and the frontend or between several modules, and not a user preference. Examples are limits, URLs, timeouts, intervals, retention defaults, and default model identifiers.

Never put any of these in the JSONC files, which ship in every build and appear in the committed bindings:

- API keys, license keys, or client secrets.
- An administrative Polar token. Validation uses the public customer-portal endpoint and needs none.
- User preferences. Those go in `config.toml`.
- Model file lists and hashes. Those stay in `src-tauri/src/local_models/catalog.json`.

Provider capabilities remain Rust-owned. `make bindings` generates fallback provider metadata from them.

Tauri capability scopes in `src-tauri/capabilities/` are explicit security allowlists. When you change a bundled document path in `product.jsonc`, review the capability files and the resource mapping in `tauri.conf.json` too.

### Model updates

A changed model is always a new model ID, for example isOCR1 0.8B to isOCR1.1 0.8B, or one OpenAI model to its successor. Changing a built-in Profile's `model` only affects new users. To move existing Profiles, add an entry to `modelUpdates` in `config/model-defaults.jsonc`:

```jsonc
"modelUpdates": [
  { "provider": "local", "from": "isocr1-0.8b", "to": "isocr1.1-0.8b" }
]
```

`model_updates.rs` follows chains (A → B → C) to the newest model. Its test rejects cycles, a `from` listed twice, and local models missing from the catalog. Keep the old local model in the catalog, so Profiles that keep it still work.

- **Offer.** Every Profile setting that uses `from` gets `update` in its `ModelSettingsSnapshot`. The model picker shows an update button with an "Update to …" tooltip, and the line below says "A new version is available, use [icon] to update". The **Profiles** tab and the Profile's row also show the `!` badge (see [Attention badges](#attention-badges)). Nothing changes until the user accepts.
- **Names.** Messages, the tooltip and the kept copy name a model by its catalog title: the models.dev name for provider models, the catalog name for local ones, or the ID when there is none.
- **Prompt.** `update_profile_model` shows a native dialog with **Update**, **Keep both** and **Not now**. It names the download size for a local model that is not downloaded, and says when Update removes the old local model.
- **Apply.** Update moves the Profile to the new model in place, so its ID, shortcuts and active state stay. Keep both first saves a copy named `<Profile> (<old model title>)` on the old model. The copy lists the new model in `declined_model_updates`, so it is never offered the update again.
- **Local downloads.** A local model that is not downloaded starts downloading on accept. The controller queues the Profile until the download finishes, then applies the update and sends a "Profile updated" notification. The queue is in memory. After a restart, the offer is still shown and accepting resumes the partial download.
- **Old model.** After Update, the old local model is deleted when no Profile uses it, including Profiles this build cannot read. A capture in progress leaves it in place.

### Attention badges

A `!` badge (`AttentionBadge.svelte`) marks something that waits for the user. `src/lib/attention.ts` derives the navigation badges from snapshots the frontend already has. Each badge has a tooltip that says what it flags, and screen readers hear the same reason with the tab name. Clicking a badge opens the place that resolves it: `openAttention` in `+page.svelte` switches section, selects the Profile when needed, then `revealAttention` scrolls to the element marked `data-attention-target` and focuses it.

| Source | Badge | Clicking it opens |
|---|---|---|
| A Profile with a model update | **Profiles** tab, the Profile's row, and the update line under the model | The Profile's update button. The tab badge prefers the open Profile, so it does not switch the capture Profile when that one has an update |
| An app update ready to install (`UpdateStatus::Ready`) | **Settings** tab and the version status in **About** | **Update & relaunch** |
| A configuration file saved by a newer isoboard | **Settings** tab | The read-only notice under **Configuration file** |

Badges inside a tab or a Profile row cannot be buttons, so they take pointer clicks only. Keyboard users reach the same place through the tab or row. Badges already at their destination, such as the update line and the version status, only show a tooltip.

The menu bar shows the ready app update natively. The **Update & relaunch** row uses the `attention` icon (Lucide `circle-alert`, exported by `bun run menu-icons`). `tray_activity.rs` swaps the idle icon for a copy with a dot in the top-right corner, separated from the logo by a clear ring. A capture in progress keeps its own icon and shows the dot when it ends. `updates.rs` sets the dot whenever it publishes a status, and `capture_feedback.rs` names the ready version in the menu bar tooltip between captures. Ignored settings do not badge, because the warning under **Configuration file** already covers them.

To review the update UI in a development build, start it with a version marked ready: `ISOBOARD_DEV_UPDATE_READY=1.3.0 make dev`. Nothing is downloaded, so **Update & relaunch** reports that no update is ready.

## Intentionally local constants

Not every number belongs in configuration. These stay with their owning code because moving them would create indirection or risk saved data and system identity:

| Constant | Where it lives |
|---|---|
| Tauri bundle identifier, window labels, and window geometry | `src-tauri/tauri.conf.json` |
| Keychain namespaces and secret slot names | `secret_store.rs` |
| Persisted schema identifiers and the `default` capture binding ID | `config/types.rs`, `config/bindings.rs` |
| Image input limits (20 MiB, 100 megapixels, 10,000 px per side) and thumbnail limits | `capture.rs`, `history.rs` |
| Local model idle timeout (five minutes) | `inference/local_worker.rs` |
| Component sizes, breakpoints, icon strokes, and transition times, for example the 180 px default secondary height of `ResizableSplitPane.svelte` | The component |
| Shared design values such as colors and radii | Theme tokens in `src/app.css`. See [UI](../ui/) |

Changing an identifier can affect saved data, permissions, or OS identity, so treat each as a migration, not a setting.
