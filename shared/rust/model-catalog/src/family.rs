//! Family rules: an anchored pattern with `line` and `version` groups, such as
//! `gpt-6.3-astra` (line `astra`, version 6.3) or `claude-opus-5-6` (line
//! `opus`, version 5.6). The generator in `experiments/omp-provider-routing/
//! catalog-overlay.ts` applies the same rules; keep the two in step.

use std::cmp::Ordering;

use regex::Regex;

use crate::catalog::CatalogProvider;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FamilyMatch {
    pub(crate) rule: usize,
    pub(crate) line: String,
    pub(crate) version: Vec<u64>,
}

fn family_match(rule: usize, pattern: &Regex, id: &str) -> Option<FamilyMatch> {
    let captures = pattern.captures(id)?;
    let line = captures.name("line")?.as_str().to_string();
    let version = captures
        .name("version")?
        .as_str()
        .split(['.', '-'])
        .map(|part| part.parse().ok())
        .collect::<Option<Vec<u64>>>()?;
    Some(FamilyMatch {
        rule,
        line,
        version,
    })
}

/// Compares numeric versions part by part; a missing part counts as 0.
pub(crate) fn compare_versions(left: &[u64], right: &[u64]) -> Ordering {
    let len = left.len().max(right.len());
    (0..len)
        .map(|index| {
            let left = left.get(index).copied().unwrap_or(0);
            let right = right.get(index).copied().unwrap_or(0);
            left.cmp(&right)
        })
        .find(|ordering| ordering.is_ne())
        .unwrap_or(Ordering::Equal)
}

fn curated_order(provider: &CatalogProvider) -> &[String] {
    provider.order.as_deref().unwrap_or(&[])
}

/// The curated models a family rule matches in the same line, newest first.
pub(crate) fn curated_siblings(
    provider: &CatalogProvider,
    matched: &FamilyMatch,
) -> Vec<(String, FamilyMatch)> {
    let pattern = &provider.family_patterns[matched.rule];
    let mut siblings: Vec<(String, FamilyMatch)> = curated_order(provider)
        .iter()
        .filter_map(|id| {
            family_match(matched.rule, pattern, id)
                .filter(|sibling| sibling.line == matched.line)
                .map(|sibling| (id.clone(), sibling))
        })
        .collect();
    siblings.sort_by(|left, right| compare_versions(&right.1.version, &left.1.version));
    siblings
}

/// A model outside the curated order is offered only when a family rule
/// matches it and it is newer than every curated model of the same line, so
/// older, dated, preview and variant ids stay hidden.
pub(crate) fn new_family_model(provider: &CatalogProvider, id: &str) -> Option<FamilyMatch> {
    provider
        .family_patterns
        .iter()
        .enumerate()
        .filter_map(|(rule, pattern)| family_match(rule, pattern, id))
        .find(|matched| {
            curated_siblings(provider, matched)
                .iter()
                .all(|(_, sibling)| compare_versions(&matched.version, &sibling.version).is_gt())
        })
}

/// The first family rule that matches `id`, newer or not.
pub(crate) fn matching_family(provider: &CatalogProvider, id: &str) -> Option<FamilyMatch> {
    provider
        .family_patterns
        .iter()
        .enumerate()
        .find_map(|(rule, pattern)| family_match(rule, pattern, id))
}
