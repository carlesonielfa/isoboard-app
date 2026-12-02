//! Replacement models offered to Profiles that still use an older model.
//!
//! Every model change is a move to a different model ID, such as isOCR1 to
//! isOCR1.1 or one OpenAI model to its successor. Profiles change only when the
//! user accepts the offer.

use crate::inference_profiles::InferenceBackend;
use serde::{Deserialize, Serialize};

/// One declared replacement from `config/model-defaults.jsonc`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelUpdate {
    pub provider: InferenceBackend,
    pub from: String,
    pub to: String,
}

pub fn declared() -> &'static [ModelUpdate] {
    &crate::application_config::MODEL_DEFAULTS.model_updates
}

/// The newest replacement for a model, following chains such as A → B → C.
pub fn replacement<'a>(
    updates: &'a [ModelUpdate],
    provider: InferenceBackend,
    model: &str,
) -> Option<&'a str> {
    let mut newest = None;
    let mut current = model;
    // A valid list has no cycles, so a chain is at most one step per entry.
    for _ in 0..=updates.len() {
        match updates
            .iter()
            .find(|update| update.provider == provider && update.from == current)
        {
            Some(update) => {
                newest = Some(update.to.as_str());
                current = &update.to;
            }
            None => return newest,
        }
    }
    None
}

/// A model's title: the catalog name when there is one, otherwise its ID.
pub fn title(
    provider: InferenceBackend,
    model: &str,
    catalog: Option<&crate::model_catalog::ModelCatalogService>,
) -> String {
    let name = if provider == InferenceBackend::Local {
        crate::local_models::definition(model).map(|definition| definition.name.clone())
    } else {
        provider
            .catalog_provider()
            .zip(catalog)
            .and_then(|(id, catalog)| catalog.model_name(id, model))
    };
    name.unwrap_or_else(|| model.to_owned())
}

#[cfg(test)]
pub fn validate(updates: &[ModelUpdate]) -> Result<(), String> {
    let mut sources = std::collections::HashSet::new();
    for update in updates {
        if update.from.trim().is_empty() || update.to.trim().is_empty() || update.from == update.to
        {
            return Err(format!(
                "invalid model update {} → {}",
                update.from, update.to
            ));
        }
        if !sources.insert((update.provider, update.from.as_str())) {
            return Err(format!("model {} has more than one update", update.from));
        }
        if update.provider == InferenceBackend::Local {
            for model in [&update.from, &update.to] {
                if crate::local_models::definition(model).is_none() {
                    return Err(format!("local model {model} is not in the catalog"));
                }
            }
        }
        if replacement(updates, update.provider, &update.from).is_none() {
            return Err(format!("model updates from {} form a cycle", update.from));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(from: &str, to: &str) -> ModelUpdate {
        ModelUpdate {
            provider: InferenceBackend::OpenaiApi,
            from: from.into(),
            to: to.into(),
        }
    }

    #[test]
    fn declared_updates_are_valid() {
        validate(declared()).unwrap();
    }

    #[test]
    fn chains_resolve_to_the_newest_model_and_cycles_are_rejected() {
        let updates = [update("a", "b"), update("b", "c")];
        validate(&updates).unwrap();
        assert_eq!(
            replacement(&updates, InferenceBackend::OpenaiApi, "a"),
            Some("c")
        );
        assert_eq!(
            replacement(&updates, InferenceBackend::OpenaiApi, "c"),
            None
        );
        assert_eq!(
            replacement(&updates, InferenceBackend::GeminiApi, "a"),
            None
        );

        assert!(validate(&[update("a", "b"), update("b", "a")]).is_err());
        assert!(validate(&[update("a", "b"), update("a", "c")]).is_err());
        assert!(validate(&[update("a", "a")]).is_err());
        assert!(validate(&[ModelUpdate {
            provider: InferenceBackend::Local,
            from: "isocr1-0.8b".into(),
            to: "missing".into(),
        }])
        .is_err());
    }
}
