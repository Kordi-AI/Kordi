use crate::{AccountListing, Catalog, CatalogError, Limits, ListedModel};

fn listed(id: &str) -> ListedModel {
    ListedModel {
        id: id.to_string(),
        ..ListedModel::default()
    }
}

fn complete(ids: &[&str]) -> AccountListing {
    AccountListing {
        complete: true,
        models: ids.iter().copied().map(listed).collect(),
    }
}

fn curated(provider: &str) -> Vec<String> {
    Catalog::bundled()
        .provider(provider)
        .unwrap()
        .order
        .clone()
        .unwrap()
}

fn ids(merged: &crate::MergedModels) -> Vec<&str> {
    merged.models.iter().map(|row| row.id.as_str()).collect()
}

#[test]
fn every_curated_default_is_an_offered_curated_model() {
    let catalog = Catalog::bundled();
    for provider in catalog
        .providers
        .iter()
        .filter(|provider| provider.order.is_some())
    {
        let default = provider.default_model.as_deref().unwrap();
        let merged = catalog.merge(&provider.id, None);
        assert_eq!(
            merged.default_model.as_deref(),
            Some(default),
            "{}",
            provider.id
        );
        assert!(
            merged
                .models
                .iter()
                .any(|row| row.id == default && !row.new),
            "{}",
            provider.id
        );
    }
}

#[test]
fn a_model_the_provider_newly_lists_appears_after_the_curated_ones_without_code_changes() {
    let catalog = Catalog::bundled();
    let order = curated("openai-codex");
    let mut account: Vec<&str> = order.iter().map(String::as_str).collect();
    account.extend([
        "gpt-9.9-sol",
        "text-embedding-9",
        "gpt-daybreak-blue-latest",
        "gpt-6-sol-pro",
    ]);
    let merged = catalog.merge("openai-codex", Some(&complete(&account)));

    let mut expected: Vec<&str> = order.iter().map(String::as_str).collect();
    expected.push("gpt-9.9-sol");
    assert_eq!(ids(&merged), expected);
    let new_row = merged.models.last().unwrap();
    assert!(new_row.new);
    assert_eq!(new_row.name, None);
    assert_eq!(new_row.efforts, ["low", "medium", "high", "xhigh", "max"]);
    assert_eq!(
        merged.default_model.as_deref(),
        catalog.default_model("openai-codex")
    );
    assert!(
        merged
            .models
            .iter()
            .all(|row| account.contains(&row.id.as_str()))
    );
}

#[test]
fn claude_catalog_keeps_saved_models_and_orders_newer_discoveries_last() {
    let catalog = Catalog::bundled();
    let fallback = catalog.merge("anthropic", None);
    let order = [
        "claude-sonnet-5-5",
        "claude-sonnet-5-6",
        "claude-opus-5-6",
        "claude-opus-5-5",
        "claude-fable-5-2",
        "claude-haiku-5-5",
    ];
    assert_eq!(ids(&fallback), order);
    assert_eq!(fallback.default_model.as_deref(), Some(order[0]));
    for id in ["claude-sonnet-5-6", "claude-opus-5-6"] {
        let row = fallback.models.iter().find(|row| row.id == id).unwrap();
        assert!(!row.new);
        assert_eq!(row.efforts, ["low", "medium", "high", "xhigh", "max"]);
        assert_eq!(row.default_effort.as_deref(), Some("medium"));
        assert_eq!(
            catalog.route_limits("anthropic", id),
            Some(Limits {
                context: 1_000_000,
                max_output: 128_000,
            })
        );
    }
    let live = catalog.merge(
        "anthropic",
        Some(&complete(&[
            "claude-opus-5-7",
            "claude-opus-5-5",
            "claude-sonnet-5-6",
            "claude-opus-5-6",
            "claude-sonnet-5-6-preview",
        ])),
    );
    assert_eq!(
        ids(&live),
        [
            "claude-sonnet-5-6",
            "claude-opus-5-6",
            "claude-opus-5-5",
            "claude-opus-5-7"
        ]
    );
    assert!(live.models.last().unwrap().new);
    assert_eq!(live.default_model.as_deref(), Some("claude-sonnet-5-6"));
}

#[test]
fn a_new_model_is_never_the_default() {
    let merged = Catalog::bundled().merge(
        "openai-codex",
        Some(&complete(&["gpt-9.9-sol", "gpt-6-luna"])),
    );
    assert_eq!(merged.default_model.as_deref(), Some("gpt-6-luna"));
    let only_new = Catalog::bundled().merge("openai-codex", Some(&complete(&["gpt-9.9-sol"])));
    assert_eq!(only_new.default_model, None);
}

#[test]
fn a_complete_listing_hides_curated_models_it_omits_and_an_incomplete_one_hides_nothing() {
    let catalog = Catalog::bundled();
    let order = curated("openai-codex");
    let hidden = order.last().unwrap().as_str();
    let account: Vec<&str> = order
        .iter()
        .map(String::as_str)
        .filter(|id| *id != hidden)
        .collect();

    let merged = catalog.merge("openai-codex", Some(&complete(&account)));
    assert!(!ids(&merged).contains(&hidden));
    assert_eq!(merged.unavailable, [hidden]);

    let incomplete = AccountListing {
        complete: false,
        models: account.iter().copied().map(listed).collect(),
    };
    let kept = catalog.merge("openai-codex", Some(&incomplete));
    assert_eq!(
        ids(&kept),
        order.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(kept.unavailable.is_empty());
}

#[test]
fn without_a_listing_the_rows_are_the_bundled_curated_set_and_default() {
    let catalog = Catalog::bundled();
    for provider in ["openai", "openai-codex", "anthropic"] {
        let merged = catalog.merge(provider, None);
        assert_eq!(
            ids(&merged),
            curated(provider)
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            merged.default_model.as_deref(),
            catalog.default_model(provider)
        );
        assert!(
            merged
                .models
                .iter()
                .all(|row| !row.new && !row.efforts.is_empty())
        );
    }
}

#[test]
fn efforts_kordi_does_not_expose_are_dropped() {
    let listing = AccountListing {
        complete: true,
        models: vec![ListedModel {
            id: "gpt-9.9-sol".into(),
            efforts: Some(vec![
                "low".into(),
                "medium".into(),
                "ultra".into(),
                "persistent".into(),
            ]),
            default_effort: Some("ultra".into()),
        }],
    };
    let merged = Catalog::bundled().merge("openai-codex", Some(&listing));
    assert_eq!(merged.models[0].efforts, ["low", "medium"]);
    assert_eq!(merged.models[0].default_effort, None);
}

#[test]
fn an_open_provider_offers_every_listed_model() {
    let catalog = Catalog::bundled();
    let provider = catalog
        .providers
        .iter()
        .find(|provider| !provider.listing_is_closed() && !provider.models.is_empty())
        .unwrap();
    let merged = catalog.merge(&provider.id, Some(&complete(&["vendor/new-model-1"])));
    assert_eq!(ids(&merged), ["vendor/new-model-1"]);
    assert!(!merged.models[0].new);
}

#[test]
fn limits_follow_the_route_and_a_new_family_model_borrows_its_newest_curated_sibling() {
    let catalog = Catalog::bundled();
    let sibling = |provider: &str| catalog.route_limits(provider, "gpt-6.2-sol").unwrap();
    assert_eq!(
        catalog.route_limits("openai-codex", "gpt-9.9-sol"),
        Some(sibling("openai-codex"))
    );
    assert_eq!(
        catalog.route_limits("openai", "gpt-9.9-sol"),
        Some(sibling("openai"))
    );
    assert_ne!(sibling("openai-codex"), sibling("openai"));
    assert_eq!(
        catalog.route_limits("openai-codex", "text-embedding-9"),
        None
    );
    assert_eq!(catalog.route_limits("anthropic", "claude-opus-5"), None);
    assert!(matches!(
        catalog.route_limits("anthropic", "claude-opus-5-7"),
        Some(Limits { context, .. }) if context > 0
    ));
}

#[test]
fn an_unreadable_or_newer_catalog_is_refused() {
    assert!(matches!(Catalog::parse("{"), Err(CatalogError::Invalid(_))));
    let newer = Catalog::bundled_json().replacen("\"schema\": 2", "\"schema\": 3", 1);
    assert!(matches!(
        Catalog::parse(&newer),
        Err(CatalogError::UnsupportedSchema(3))
    ));
}

#[test]
fn discovery_and_generation_share_the_same_numeric_order_and_account_boundaries() {
    let catalog = Catalog::bundled();
    let listing = complete(&[
        "gpt-9.9-sol",
        "gpt-9.10-sol",
        "gpt-9.10-astra",
        "gpt-9.9-sol",
        "gpt-9.9-sol-preview",
    ]);
    for provider in ["openai", "openai-codex"] {
        let merged = catalog.merge(provider, Some(&listing));
        assert_eq!(
            ids(&merged),
            ["gpt-9.10-astra", "gpt-9.10-sol", "gpt-9.9-sol"]
        );
        assert!(merged.default_model.is_none());
        assert!(merged.models.iter().all(|row| row.new));
        let offline = catalog.merge(provider, None);
        assert!(!ids(&offline).contains(&"gpt-9.9-sol"));
        assert!(offline.unavailable.is_empty());
    }
    let google = catalog.merge("google", Some(&complete(&["gemini-99-pro"])));
    assert_eq!(ids(&google), ["gemini-99-pro"]);
    assert_eq!(google.default_model.as_deref(), Some("gemini-99-pro"));
}
