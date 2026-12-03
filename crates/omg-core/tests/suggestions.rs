use omg_core::{catalog, cleanup};
use std::collections::BTreeSet;

/// Owner decision 2026-11-28 (`docs/safety.md`): every category a scan may add to OMG Trash is
/// named on purpose, and a new category stays listed only until someone decides otherwise.
#[test]
fn every_catalog_category_is_suggested_aged_or_listed_only_on_purpose() {
    let bundled = catalog::parse(include_str!("../../../catalog/bundled.toml")).unwrap();
    let suggested: BTreeSet<&str> = cleanup::SUGGESTED_CATEGORIES.into_iter().collect();
    let aged: BTreeSet<&str> = cleanup::AGED_CATEGORIES.into_iter().collect();
    let listed: BTreeSet<&str> = cleanup::LISTED_ONLY_CATEGORIES.into_iter().collect();
    assert!(suggested.is_disjoint(&aged));
    assert!(suggested.is_disjoint(&listed));
    assert!(aged.is_disjoint(&listed));
    assert_eq!(
        listed,
        BTreeSet::from([
            "agent_worktrees",
            "app_data",
            "app_leftovers",
            "container_storage",
            "duplicate_files",
            "growth",
            "large_files",
            "old_media",
            "unrecognized",
            "unused_apps",
        ])
    );
    let used: BTreeSet<&str> = bundled.rules.iter().map(|r| r.category.as_str()).collect();
    let known: BTreeSet<&str> = suggested.union(&aged).chain(&listed).copied().collect();
    assert_eq!(
        used, known,
        "a category was added without deciding whether a scan suggests it"
    );
    for discovery in cleanup::AGED_LISTED_ONLY {
        let rule = bundled
            .rules
            .iter()
            .find(|r| r.discovery == discovery)
            .unwrap_or_else(|| panic!("{discovery} has no rule"));
        assert!(aged.contains(rule.category.as_str()), "{discovery}");
    }
}
