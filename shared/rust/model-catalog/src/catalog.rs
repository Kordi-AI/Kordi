use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

use regex::Regex;
use serde::Deserialize;

/// The catalog schema this crate reads. A newer schema is refused so callers
/// fall back to the bundled copy instead of misreading it.
pub const SCHEMA: u32 = 2;

const BUNDLED_JSON: &str = include_str!("../../../model-catalog/catalog.json");

#[derive(Debug)]
pub enum CatalogError {
    Invalid(String),
    UnsupportedSchema(u32),
    InvalidFamilyRule(String),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(formatter, "model catalog is invalid: {reason}"),
            Self::UnsupportedSchema(schema) => {
                write!(formatter, "model catalog schema {schema} is not supported")
            }
            Self::InvalidFamilyRule(rule) => {
                write!(formatter, "model catalog family rule `{rule}` is invalid")
            }
        }
    }
}

impl std::error::Error for CatalogError {}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ThinkingProfile {
    /// Supported efforts, least to most intensive.
    pub efforts: Vec<String>,
    #[serde(default)]
    pub default_level: Option<String>,
}

/// Limits and inputs of one model on one provider route.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub name: String,
    pub context: u64,
    pub max_output: u64,
    #[serde(default)]
    pub input: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct FamilyRule {
    #[serde(rename = "match")]
    pub(crate) pattern: String,
    /// A `thinkingProfiles` key.
    pub(crate) thinking: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub(crate) struct ListingPolicy {
    /// An account listing hides models it omits, and ids no rule admits are never offered.
    pub(crate) closed: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogProvider {
    pub id: String,
    #[serde(default)]
    pub default_model: Option<String>,
    /// Text-model ids; for a curated provider, only the offered ones in picker order.
    #[serde(default)]
    pub models: Vec<String>,
    /// Thinking profile id by model id.
    #[serde(default)]
    pub(crate) model_thinking: HashMap<String, String>,
    /// Kordi's curated order; a curated provider's model outside it is new.
    #[serde(default)]
    pub order: Option<Vec<String>>,
    #[serde(default)]
    pub(crate) families: Vec<FamilyRule>,
    #[serde(default)]
    pub(crate) listing: ListingPolicy,
    #[serde(default)]
    pub model_info: HashMap<String, ModelInfo>,
    #[serde(skip)]
    pub(crate) family_patterns: Vec<Regex>,
}

impl CatalogProvider {
    /// Whether a live listing decides which of this provider's models are offered.
    pub fn listing_is_closed(&self) -> bool {
        self.listing.closed
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub schema: u32,
    /// Content hash of the catalog; the served ETag.
    pub version: String,
    /// Efforts Kordi offers; an effort outside this list is never shown.
    #[serde(default)]
    pub expose_efforts: Vec<String>,
    #[serde(default)]
    pub(crate) thinking_profiles: HashMap<String, ThinkingProfile>,
    pub providers: Vec<CatalogProvider>,
}

impl Catalog {
    /// Parses a catalog, refusing an unknown schema and invalid family rules.
    pub fn parse(json: &str) -> Result<Self, CatalogError> {
        let mut catalog: Catalog =
            serde_json::from_str(json).map_err(|error| CatalogError::Invalid(error.to_string()))?;
        if catalog.schema != SCHEMA {
            return Err(CatalogError::UnsupportedSchema(catalog.schema));
        }
        for provider in &mut catalog.providers {
            provider.family_patterns = provider
                .families
                .iter()
                .map(|family| {
                    Regex::new(&family.pattern)
                        .map_err(|_| CatalogError::InvalidFamilyRule(family.pattern.clone()))
                })
                .collect::<Result<_, _>>()?;
        }
        Ok(catalog)
    }

    /// The catalog built into this binary.
    pub fn bundled() -> &'static Catalog {
        static BUNDLED: OnceLock<Catalog> = OnceLock::new();
        BUNDLED.get_or_init(|| {
            Catalog::parse(BUNDLED_JSON).expect("the bundled model catalog is valid")
        })
    }

    /// The bundled catalog exactly as checked in, for serving.
    pub fn bundled_json() -> &'static str {
        BUNDLED_JSON
    }

    pub fn provider(&self, provider: &str) -> Option<&CatalogProvider> {
        self.providers.iter().find(|entry| entry.id == provider)
    }

    /// Kordi's default model for a provider, when the catalog names one.
    pub fn default_model(&self, provider: &str) -> Option<&str> {
        self.provider(provider)?.default_model.as_deref()
    }

    pub(crate) fn profile(&self, id: &str) -> Option<&ThinkingProfile> {
        self.thinking_profiles.get(id)
    }
}
