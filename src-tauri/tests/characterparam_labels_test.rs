//! characterparam kind-7 labels (`actionLabel` / `resourceLabel`): decoded on parse,
//! published next to the raw offsets, and a changed label rebuilds the string pool.
//! Real samples from the unpacked com/file tree (the same files the format module tests use).

use app_lib::exvs2_json_cli::{edit_bytes, EditBytesOptions, InspectType};
use app_lib::format::characterparam::{
    build_characterparam, characterparam_entry_from_json_value, characterparam_entry_to_json_value,
    parse_characterparam, CharacterParamEntry,
};
use serde_json::json;

/// Shipped layout: the pool holds exactly each entry's labels, in entry order.
const SHIPPED: [&str; 2] = [
    "E:\\XB\\\u{89e3}\u{5305}\\com\\file\\041cpm\\gundam_005gyan00_35b195cc\\characterparam.bin",
    "E:\\XB\\\u{89e3}\u{5305}\\com\\file\\041cpm\\zgundm_002hyaksk\\characterparam.bin",
];
/// A label-patched mod file: new labels were appended and the old ones left in the pool.
const PATCHED: &str = "E:\\XB\\\u{89e3}\u{5305}\\com\\file\\0x08248A8D\\characterparam.bin";
const SAMPLES: [&str; 3] = [SHIPPED[0], SHIPPED[1], PATCHED];
const ACTION_LABEL: u32 = 0xE6213731;
const RESOURCE_LABEL: u32 = 0xF3C4CAE9;
const NEW_LABEL: &str = "CHR_001GUNDAM_013PGUNDM_001_TEST";

fn non_label_fields(entry: &CharacterParamEntry) -> Vec<(u32, u32)> {
    let mut fields: Vec<_> = entry
        .commands
        .iter()
        .filter(|(hash, _)| **hash != ACTION_LABEL && **hash != RESOURCE_LABEL)
        .map(|(hash, value)| (*hash, *value))
        .collect();
    fields.sort_unstable();
    fields
}

#[test]
fn shipped_labels_are_published_next_to_their_offsets() {
    for path in SAMPLES {
        let parsed = parse_characterparam(&std::fs::read(path).expect(path)).expect(path);
        for (index, entry) in parsed.entries.iter().enumerate() {
            let value = characterparam_entry_to_json_value(entry);
            assert_eq!(value["actionLabel"], json!(format!("ORDER_{index}")), "{path}");
            assert!(value["resourceLabel"].as_str().is_some_and(|s| s.starts_with("CHR_")));
            assert!(value["resourceLabelOffset"].is_u64(), "{path}");
        }
    }
}

#[test]
fn changed_label_keeps_every_other_field_and_label() {
    for path in SAMPLES {
        let parsed = parse_characterparam(&std::fs::read(path).expect(path)).expect(path);
        let mut edited = parsed.clone();
        edited.entries[0].strings.insert(RESOURCE_LABEL, NEW_LABEL.to_string());
        let changed = parse_characterparam(&build_characterparam(&edited).expect(path)).expect(path);
        assert_eq!(changed.entries[0].strings[&RESOURCE_LABEL], NEW_LABEL, "{path}");
        for (before, after) in parsed.entries.iter().zip(&changed.entries) {
            assert_eq!(non_label_fields(before), non_label_fields(after), "{path}");
        }
        for (before, after) in parsed.entries.iter().zip(&changed.entries).skip(1) {
            assert_eq!(before.strings, after.strings, "{path}");
        }
    }
}

#[test]
fn changing_a_label_and_back_reproduces_the_shipped_file() {
    for path in SHIPPED {
        let source = std::fs::read(path).expect(path);
        let parsed = parse_characterparam(&source).expect(path);
        let original = parsed.entries[0].strings[&RESOURCE_LABEL].clone();

        let mut edited = parsed.clone();
        edited.entries[0].strings.insert(RESOURCE_LABEL, NEW_LABEL.to_string());
        let changed = parse_characterparam(&build_characterparam(&edited).expect(path)).expect(path);

        let mut restored = changed.clone();
        restored.entries[0].strings.insert(RESOURCE_LABEL, original);
        assert_eq!(build_characterparam(&restored).expect(path), source, "{path}");
    }
}

#[test]
fn edit_request_sets_a_label_through_the_offset_field() {
    let source = std::fs::read(SAMPLES[0]).expect(SAMPLES[0]);
    let entry_id = parse_characterparam(&source).expect("parse").entries[0].entry_id;
    let outcome = edit_bytes(
        SAMPLES[0],
        &source,
        &json!({
            "type": "characterparam",
            "operations": [{
                "op": "setParamField",
                "entryId": entry_id,
                "field": "resourceLabelOffset",
                "value": NEW_LABEL
            }]
        }),
        EditBytesOptions {
            inspect_type: Some(InspectType::CharacterParam),
            output_path: None,
            dry_run: true,
        },
    )
    .expect("edit characterparam label");
    let edited = parse_characterparam(&outcome.bytes).expect("parse edited");
    assert_eq!(edited.entries[0].strings[&RESOURCE_LABEL], NEW_LABEL);
}

#[test]
fn json_labels_are_read_from_either_key_and_must_agree() {
    let entry = characterparam_entry_from_json_value(&json!({
        "entryId": 1, "resourceLabelOffset": "CHR_A", "actionLabel": "ORDER_0"
    }))
    .expect("labels");
    assert_eq!(entry.strings[&RESOURCE_LABEL], "CHR_A");
    assert_eq!(entry.strings[&ACTION_LABEL], "ORDER_0");
    assert!(characterparam_entry_from_json_value(&json!({
        "entryId": 1, "resourceLabel": "CHR_A", "resourceLabelOffset": "CHR_B"
    }))
    .is_err());
}
