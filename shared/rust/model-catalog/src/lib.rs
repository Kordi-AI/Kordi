//! Kordi's model catalog (`shared/model-catalog/catalog.json`) and the rules
//! that merge it with a live account listing into picker rows.
//!
//! The catalog is generated from OMP's model descriptors plus Kordi's curated
//! overlay (`shared/model-catalog/curated.json`). For a curated provider it
//! lists the offered models in picker order with Kordi's default, and family
//! rules that admit a newer model of a known line. A live listing, fetched
//! with the account's own credential, says which of them the account can use
//! now and may name models the catalog does not know yet.
//!
//! The cloud server merges listings for hosted accounts and serves the
//! catalog; the cloud runner reads per-route limits and defaults from it.
//! Clients only render the merged rows, falling back to the catalog's own
//! `models` and `defaultModel` when no listing is available.

mod catalog;
mod family;
mod merge;

pub use catalog::{Catalog, CatalogError, CatalogProvider, ModelInfo, SCHEMA, ThinkingProfile};
pub use merge::{AccountListing, Limits, ListedModel, MergedModels, ModelRow};

#[cfg(test)]
mod tests;
