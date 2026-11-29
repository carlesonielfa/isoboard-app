//! Native prompt and follow-through for model updates offered to Profiles.

use super::commands::emit_profile_result;
use super::controller::{ModelUpdateOffer, SharedConfig};
use super::types::{ConfigError, ConfigSnapshot};
use crate::inference_profiles::InferenceBackend;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

const UPDATE: &str = "Update";
const KEEP_BOTH: &str = "Keep both";

/// Ask how to apply a Profile's model update, then apply it. A local model
/// that is not downloaded yet downloads first, and the Profile switches when
/// it finishes.
#[tauri::command(rename_all = "camelCase")]
#[specta::specta]
pub async fn update_profile_model(
    app: AppHandle,
    profile_id: String,
    expected_revision: u64,
) -> Result<ConfigSnapshot, ConfigError> {
    let shared = app.state::<SharedConfig>().inner().clone();
    let (offer, removes_previous, path) = {
        let controller = shared.lock().expect("config lock poisoned");
        let Some(offer) = controller.model_update_offer(&profile_id) else {
            return Ok(controller.snapshot());
        };
        let removes_previous = offer.provider == InferenceBackend::Local
            && !controller.model_in_use(offer.provider, &offer.from, Some(&profile_id));
        (offer, removes_previous, controller.config_path().to_owned())
    };
    let download_bytes = if offer.provider == InferenceBackend::Local {
        let models = local_models(&app).ok_or_else(|| {
            ConfigError::runtime(&path, "Local inference is unavailable in this build.", None)
        })?;
        models
            .store
            .resolve(&offer.to)
            .is_none()
            .then(|| crate::local_models::definition(&offer.to))
            .flatten()
            .map(|model| {
                model
                    .download
                    .files
                    .iter()
                    .map(|file| file.bytes)
                    .sum::<u64>()
            })
    } else {
        None
    };

    let Some(keep_previous) = ask(&app, &offer, download_bytes, removes_previous).await else {
        return Ok(shared.lock().expect("config lock poisoned").snapshot());
    };

    if download_bytes.is_some() {
        let models = local_models(&app).expect("checked above");
        models
            .start_download(&offer.to)
            .map_err(|message| ConfigError::runtime(&path, message, None))?;
        let mut controller = shared.lock().expect("config lock poisoned");
        controller.queue_model_update(profile_id, keep_previous);
        return Ok(controller.snapshot());
    }

    let result = shared
        .lock()
        .expect("config lock poisoned")
        .update_profile_model(
            profile_id,
            keep_previous.then(|| title(&app, offer.provider, &offer.from)),
            expected_revision,
        );
    let snapshot = emit_profile_result(&app, result)?;
    if removes_previous && !keep_previous {
        remove_unused(app, offer);
    }
    Ok(snapshot)
}

/// Apply updates that were waiting for `model` to download. Returns whether
/// any Profile changed, in which case the caller skips the generic
/// download notification.
pub(crate) fn finish_downloaded_updates(app: &AppHandle, model: &str) -> bool {
    let Some(shared) = app.try_state::<SharedConfig>() else {
        return false;
    };
    let mut controller = shared.lock().expect("config lock poisoned");
    let ready = controller.take_ready_model_updates(model);
    let mut updated = false;
    for (profile_id, keep_previous) in ready {
        let Some(offer) = controller.model_update_offer(&profile_id) else {
            continue;
        };
        let revision = controller.snapshot().revision;
        let keep_previous_as = keep_previous.then(|| title(app, offer.provider, &offer.from));
        let result =
            controller.update_profile_model(profile_id.clone(), keep_previous_as, revision);
        if emit_profile_result(app, result).is_err() {
            continue;
        }
        updated = true;
        crate::notifications::profile_model_updated(
            &offer.profile_name,
            &title(app, offer.provider, &offer.to),
        );
        if !keep_previous && !controller.model_in_use(offer.provider, &offer.from, None) {
            remove_unused(app.clone(), offer);
        }
    }
    updated
}

async fn ask(
    app: &AppHandle,
    offer: &ModelUpdateOffer,
    download_bytes: Option<u64>,
    removes_previous: bool,
) -> Option<bool> {
    let from = title(app, offer.provider, &offer.from);
    let to = title(app, offer.provider, &offer.to);
    let mut message = format!("{to} replaces {from}.");
    if let Some(bytes) = download_bytes {
        message.push_str(&format!(
            " It needs a {} download, and captures keep using {from} until it finishes.",
            size(bytes)
        ));
    }
    message.push_str(&format!(
        " Keep both also saves a copy of this Profile that stays on {from}."
    ));
    if removes_previous {
        message.push_str(&format!(" Update removes {from} from this Mac."));
    }
    let (send, receive) = tokio::sync::oneshot::channel();
    let mut dialog = app
        .dialog()
        .message(message)
        .title(format!("Update “{}” to {to}?", offer.profile_name))
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::YesNoCancelCustom(
            UPDATE.into(),
            KEEP_BOTH.into(),
            "Not now".into(),
        ));
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.parent(&window);
    }
    dialog.show_with_result(move |result| {
        let _ = send.send(result);
    });
    match receive.await.ok()? {
        MessageDialogResult::Yes => Some(false),
        MessageDialogResult::No => Some(true),
        MessageDialogResult::Custom(label) if label == UPDATE => Some(false),
        MessageDialogResult::Custom(label) if label == KEEP_BOTH => Some(true),
        _ => None,
    }
}

/// Delete a replaced local model in the background. A capture in progress
/// leaves it in place; the user can remove it from the model controls.
fn remove_unused(app: AppHandle, offer: ModelUpdateOffer) {
    if offer.provider != InferenceBackend::Local {
        return;
    }
    tauri::async_runtime::spawn(async move {
        if let Err(error) = crate::local_models::commands::remove_files(&app, &offer.from).await {
            eprintln!(
                "isoboard: kept {} after the model update: {error}",
                offer.from
            );
        }
    });
}

/// A model's catalog title, or its ID when the catalog has none.
fn title(app: &AppHandle, provider: InferenceBackend, model: &str) -> String {
    let catalog = app.try_state::<std::sync::Arc<crate::model_catalog::ModelCatalogService>>();
    crate::model_updates::title(
        provider,
        model,
        catalog.as_deref().map(|catalog| &**catalog),
    )
}

fn local_models(app: &AppHandle) -> Option<std::sync::Arc<crate::local_models::LocalModels>> {
    app.try_state::<std::sync::Arc<crate::local_models::LocalModels>>()
        .map(|state| state.inner().clone())
}

/// Decimal units, as the model controls show them.
fn size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.2} GB", bytes as f64 / 1_000_000_000.0)
    } else {
        format!("{} MB", (bytes as f64 / 1_000_000.0).round())
    }
}
