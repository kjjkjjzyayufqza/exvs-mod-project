# B7 implementation — unnamed table words

Date: 2026-10-18.

## Exit

No column was renamed. Every still-unknown word keeps the hash or offset the editor already shows. `schema.rs` gained one test and no label.

## Test

`still_unknown_columns_keep_hash_or_offset_labels` in `src-tauri/crates/gvs/src/schema.rs`.

It requires `stage_list` `+0x10` and `+0x14` to stay `in_select` and `in_select_alt`. For every still-unknown schema column in the B7 research exit, `column_name` is `None`. A name on one of those keys fails the test, because the editor would stop showing the hash or offset.

`sound_table_8.names` must stay empty, so each of its seven field hashes stays the label.

The four voice-resource words are not schema columns. They stay `VoiceResourceRecord.tail`. This test does not rename them, and `voice.rs` was not edited.

Command, from `E:\TAURI_PROJECT\src-tauri`:

```text
cargo test -p exvs_gvs --offline schema
```

Result: 1 passed, 0 failed (`schema::tests::still_unknown_columns_keep_hash_or_offset_labels`). The other suites were filtered out by the `schema` filter. `cargo test -p app` was not run. `app.exe` was not built.

## Files changed

- `src-tauri/crates/gvs/src/schema.rs` (test only)
- `docs/mbon-gvs/phases/B7-research.md`
- `docs/mbon-gvs/phases/B7-implementation.md`

Not changed: `archive_label.rs`, `naming.rs`, `voice.rs`, `gvs_tool.rs`, `package.rs`, the model editor, and i18n.

## Deviations

None. The research exit named no new column, so no label comment was added.
