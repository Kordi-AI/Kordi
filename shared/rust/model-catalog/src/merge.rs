//! Merges the catalog with a live account listing into picker rows:
//!
//! - Catalog rows keep the catalog's order: Kordi's curated models first.
//! - A complete listing hides the catalog rows it omits; an incomplete,
//!   failed or missing listing keeps the catalog set.
//! - On a closed provider, a listed id the catalog lacks is offered only
//!   when a family rule admits it as a newer model of a curated line. It goes
//!   after the curated rows, newest first, tagged new. Any other id is
//!   dropped. On an open provider every listed id is offered.
//! - A new model is never the default.
//! - An id is never resolved to a different model.
//! - Efforts come from the catalog, then the listing, then the family rule,
//!   and only those Kordi exposes are kept.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, CatalogProvider};
use crate::family::{
    FamilyMatch, compare_versions, curated_siblings, matching_family, new_family_model,
};

/// One model an account listing names, with any efforts the provider reported.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ListedModel {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efforts: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_effort: Option<String>,
}

/// The models one account can use now. `complete` is false when the provider
/// has no listing endpoint; such a listing never hides anything.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountListing {
    pub complete: bool,
    #[serde(default)]
    pub models: Vec<ListedModel>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelRow {
    pub id: String,
    /// The catalog's display name; clients format the id when it is absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub efforts: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_effort: Option<String>,
    /// Offered although Kordi has not curated it yet.
    pub new: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MergedModels {
    pub provider: String,
    pub default_model: Option<String>,
    pub models: Vec<ModelRow>,
    /// Catalog models a complete listing omitted.
    pub unavailable: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub context: u64,
    pub max_output: u64,
}

impl Catalog {
    /// Picker rows for one provider account; see the module docs for the rules.
    pub fn merge(&self, provider: &str, listing: Option<&AccountListing>) -> MergedModels {
        let Some(entry) = self.provider(provider) else {
            return MergedModels {
                provider: provider.to_string(),
                default_model: None,
                models: Vec::new(),
                unavailable: Vec::new(),
            };
        };
        let listing = listing.filter(|listing| listing.complete);
        let listed: HashMap<&str, &ListedModel> = listing
            .map(|listing| {
                listing
                    .models
                    .iter()
                    .map(|model| (model.id.as_str(), model))
                    .collect()
            })
            .unwrap_or_default();
        let order: HashSet<&str> = entry.order.iter().flatten().map(String::as_str).collect();
        let curated = entry.order.is_some();

        let mut models = Vec::new();
        let mut unavailable = Vec::new();
        for id in &entry.models {
            if listing.is_some() && !listed.contains_key(id.as_str()) {
                unavailable.push(id.clone());
                continue;
            }
            let new = curated && !order.contains(id.as_str());
            models.push(self.row(entry, id, listed.get(id.as_str()).copied(), new));
        }

        let in_catalog: HashSet<&str> = entry.models.iter().map(String::as_str).collect();
        let mut seen = HashSet::new();
        let mut extras: Vec<(Option<FamilyMatch>, &ListedModel)> = listing
            .into_iter()
            .flat_map(|listing| listing.models.iter())
            .filter(|model| {
                !in_catalog.contains(model.id.as_str()) && seen.insert(model.id.as_str())
            })
            .filter_map(|model| {
                if entry.listing_is_closed() {
                    new_family_model(entry, &model.id).map(|matched| (Some(matched), model))
                } else {
                    Some((None, model))
                }
            })
            .collect();
        if entry.listing_is_closed() {
            extras.sort_by(|left, right| {
                let version = |item: &(Option<FamilyMatch>, &ListedModel)| {
                    item.0
                        .as_ref()
                        .map(|matched| matched.version.clone())
                        .unwrap_or_default()
                };
                compare_versions(&version(right), &version(left))
                    .then_with(|| left.1.id.cmp(&right.1.id))
            });
        }
        for (_, model) in extras {
            models.push(self.row(entry, &model.id, Some(model), entry.listing_is_closed()));
        }

        let default_model = entry
            .default_model
            .as_ref()
            .filter(|default| models.iter().any(|row| &row.id == *default && !row.new))
            .or_else(|| models.iter().find(|row| !row.new).map(|row| &row.id))
            .cloned();
        MergedModels {
            provider: provider.to_string(),
            default_model,
            models,
            unavailable,
        }
    }

    /// Context and output limits for a model on a provider route: the
    /// catalog's own, else, for a newer family model, those of its newest
    /// curated sibling on the same route. None when the catalog cannot say.
    pub fn route_limits(&self, provider: &str, model: &str) -> Option<Limits> {
        let entry = self.provider(provider)?;
        let limits = |id: &str| {
            entry.model_info.get(id).map(|info| Limits {
                context: info.context,
                max_output: info.max_output,
            })
        };
        if let Some(own) = limits(model) {
            return Some(own);
        }
        let matched = new_family_model(entry, model)?;
        curated_siblings(entry, &matched)
            .iter()
            .find_map(|(id, _)| limits(id))
    }

    fn row(
        &self,
        entry: &CatalogProvider,
        id: &str,
        listed: Option<&ListedModel>,
        new: bool,
    ) -> ModelRow {
        let catalog = entry
            .model_thinking
            .get(id)
            .and_then(|profile| self.profile(profile))
            .map(|profile| (profile.efforts.clone(), profile.default_level.clone()));
        let reported = listed.and_then(|model| {
            model
                .efforts
                .clone()
                .map(|efforts| (efforts, model.default_effort.clone()))
        });
        let family = || {
            let matched = matching_family(entry, id)?;
            let rule = entry.families.get(matched.rule)?;
            let profile = self.profile(&rule.thinking)?;
            Some((profile.efforts.clone(), profile.default_level.clone()))
        };
        let (efforts, default_effort) = catalog.or(reported).or_else(family).unwrap_or_default();
        let efforts: Vec<String> = efforts
            .into_iter()
            .filter(|effort| self.expose_efforts.is_empty() || self.expose_efforts.contains(effort))
            .collect();
        let default_effort = default_effort.filter(|effort| efforts.contains(effort));
        ModelRow {
            id: id.to_string(),
            name: entry.model_info.get(id).map(|info| info.name.clone()),
            efforts,
            default_effort,
            new,
        }
    }
}
