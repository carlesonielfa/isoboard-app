//! Persisted enum values that a newer release may have extended.

use serde::de::IntoDeserializer;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An enum value read from a persisted file. A string this build does not
/// recognise, usually a variant added by a newer release, is kept as written
/// so saving the file preserves it. Values that are not strings stay errors.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Recognized<T> {
    Known(T),
    Unknown(Box<str>),
}

impl<T> Recognized<T> {
    pub(crate) fn known(&self) -> Option<&T> {
        match self {
            Self::Known(value) => Some(value),
            Self::Unknown(_) => None,
        }
    }
}

impl<T: Copy + Default> Recognized<T> {
    /// The value this build acts on: the known variant, or the default.
    pub(crate) fn value(&self) -> T {
        self.known().copied().unwrap_or_default()
    }
}

impl<T: Default> Default for Recognized<T> {
    fn default() -> Self {
        Self::Known(T::default())
    }
}

impl<T> From<T> for Recognized<T> {
    fn from(value: T) -> Self {
        Self::Known(value)
    }
}

impl<T: PartialEq> PartialEq<T> for Recognized<T> {
    fn eq(&self, other: &T) -> bool {
        self.known() == Some(other)
    }
}

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for Recognized<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let known: Result<T, serde::de::value::Error> =
            T::deserialize(text.as_str().into_deserializer());
        Ok(match known {
            Ok(value) => Self::Known(value),
            Err(_) => Self::Unknown(text.into_boxed_str()),
        })
    }
}

impl<T: Serialize> Serialize for Recognized<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Known(value) => value.serialize(serializer),
            Self::Unknown(text) => serializer.serialize_str(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::types::OverlayPosition;

    #[derive(Debug, Deserialize, PartialEq, Serialize)]
    struct Holder {
        position: Recognized<OverlayPosition>,
    }

    #[test]
    fn unknown_strings_round_trip_and_other_types_fail() {
        let known: Holder = toml::from_str("position = 'top_left'").unwrap();
        assert_eq!(known.position, OverlayPosition::TopLeft);

        let unknown: Holder = toml::from_str("position = 'top_middle'").unwrap();
        assert!(unknown.position.known().is_none());
        assert_eq!(unknown.position.value(), OverlayPosition::default());
        assert_eq!(
            toml::to_string(&unknown).unwrap().trim(),
            "position = \"top_middle\""
        );

        assert!(toml::from_str::<Holder>("position = 3").is_err());
    }
}
