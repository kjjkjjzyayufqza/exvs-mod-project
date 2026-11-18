//! Owned effect-definition identities for EXVS Mod Project by kjjkjjzyayufqza.
//! These tests cover a pure mapping plan, not file migration or native playback.

use app_lib::format::force_effect_resources::{
    namespace_force_effect_definitions, qualified_resource_target_stem,
    ForceEffectDefinitionIdentity, ForceEffectDefinitionSource,
};
use std::collections::{BTreeMap, BTreeSet};

fn source(lookup_key: u32, namespace: &str, stem: &str) -> ForceEffectDefinitionSource {
    ForceEffectDefinitionSource {
        lookup_key,
        namespace: namespace.into(),
        filename: format!("{stem}.bmb"),
        stem: stem.into(),
    }
}

fn keyed(rows: Vec<ForceEffectDefinitionIdentity>) -> BTreeMap<u32, (String, u32)> {
    rows.into_iter()
        .map(|row| (row.source.lookup_key, (row.target_stem, row.target_key)))
        .collect()
}

#[test]
fn owned_definition_ids_are_lowercase_fresh_and_independent_of_source_order() {
    let sources = vec![source(1, "local", "Beam"), source(2, "common", "Muzzle")];
    let mapped = namespace_force_effect_definitions(&sources, "Unit_Effect", &BTreeSet::new())
        .unwrap();
    for (input, output) in sources.iter().zip(&mapped) {
        assert_eq!(&output.source, input);
        assert_eq!(output.target_stem, output.target_stem.to_ascii_lowercase());
        assert!(output.target_stem.starts_with("unit_effect_"));
        assert_eq!(output.target_key, crc32fast::hash(output.target_stem.as_bytes()));
        assert!(![0, 1, 2].contains(&output.target_key));
    }
    let mut reversed = sources.clone();
    reversed.reverse();
    assert_eq!(
        keyed(mapped),
        keyed(namespace_force_effect_definitions(&reversed, "UNIT_EFFECT", &BTreeSet::new())
            .unwrap()),
    );
}

#[test]
fn qualified_namespace_and_legacy_case_and_readable_budget_are_preserved() {
    let legacy = qualified_resource_target_stem("Pack", "Spark.gxt", "Spark", "Legacy").unwrap();
    assert!(legacy.starts_with("Legacy_"));
    assert!(legacy.ends_with("_Spark"));
    assert_eq!(legacy.len(), "Legacy".len() + 18 + "Spark".len());
    let long_prefix = "P".repeat(44);
    let long = qualified_resource_target_stem("Pack", "Spark.gxt", "Spark", &long_prefix).unwrap();
    assert_eq!(long.len(), 63);
    assert!(long.ends_with("_S"));
    assert!(qualified_resource_target_stem("Pack", "Spark.gxt", "Spark", &"P".repeat(45))
        .is_err());

    let sources = vec![source(1, "local", "same"), source(2, "common", "same")];
    let mapped = namespace_force_effect_definitions(&sources, "unit_fx", &BTreeSet::new()).unwrap();
    assert_ne!(mapped[0].target_stem, mapped[1].target_stem);
    assert_ne!(mapped[0].target_key, mapped[1].target_key);
}

#[test]
fn duplicate_source_identity_or_lookup_is_rejected_without_a_partial_plan() {
    let first = source(1, "local", "beam");
    let duplicate_identity = source(2, "LOCAL", "BEAM");
    assert!(namespace_force_effect_definitions(
        &[first.clone(), duplicate_identity], "unit_fx", &BTreeSet::new()
    ).is_err());
    let ambiguous_lookup = source(1, "common", "different");
    assert!(namespace_force_effect_definitions(
        &[first.clone(), ambiguous_lookup], "unit_fx", &BTreeSet::new()
    ).is_err());
    assert!(namespace_force_effect_definitions(
        &[source(0, "local", "beam")], "unit_fx", &BTreeSet::new()
    ).is_err());
}

#[test]
fn occupied_target_and_other_source_lookup_keys_cannot_be_reused() {
    let first = source(1, "local", "beam");
    let planned = namespace_force_effect_definitions(&[first.clone()], "unit_fx", &BTreeSet::new())
        .unwrap();
    let occupied = BTreeSet::from([planned[0].target_key]);
    assert!(namespace_force_effect_definitions(&[first.clone()], "unit_fx", &occupied).is_err());
    let second = source(planned[0].target_key, "common", "muzzle");
    assert!(namespace_force_effect_definitions(&[first, second], "unit_fx", &BTreeSet::new())
        .is_err());
}

#[test]
fn invalid_names_paths_and_filename_stem_disagreement_are_rejected() {
    for bad in ["../beam", "beam/path", "beam\\path", "", "beam.name", "beam:drive", "光"] {
        assert!(namespace_force_effect_definitions(
            &[source(1, "local", bad)], "unit_fx", &BTreeSet::new()
        ).is_err(), "{bad}");
    }
    let mut inconsistent = source(1, "local", "beam");
    inconsistent.filename = "other.bmb".into();
    assert!(namespace_force_effect_definitions(&[inconsistent], "unit_fx", &BTreeSet::new())
        .is_err());
    for filename in ["../beam.bmb", "C:beam.bmb", "beam.bmb/", "beam."] {
        let mut unsafe_source = source(1, "local", "beam");
        unsafe_source.filename = filename.into();
        assert!(namespace_force_effect_definitions(&[unsafe_source], "unit_fx", &BTreeSet::new())
            .is_err(), "{filename}");
    }
}
