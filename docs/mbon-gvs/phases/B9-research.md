# B9 research — arbitrary `gvs_` filename prefix

Date: 2026-10-18. Package: B9. No product code in this note.

The shipped renamer accepts `gvs_chara`, `gvs_effect`, `gvs_sound`, `gvs_motion`, and `gvs_character_param`, and rewrites `gvs_chate` to `gvs_chara`. `E:\del\gundamv_All\rename_gvs_prefix.bat` prefixes every top-level file whose first four characters are not `gvs_`.

## Questions

### 1. Which callers use `suggest_gvs_name`?

`suggest_gvs_name` (`src-tauri/crates/gvs/src/archive_label.rs`) has one production caller:

| Caller | Path | What it does |
| --- | --- | --- |
| `suggest_from_source` | `archive_label.rs` | Passes the GVS name book into `suggest_gvs_name`. |
| `gvs_suggest_name` | `src-tauri/src/gvs/commands.rs` | Tauri command. The single-unpack page calls it through `gvsApi.suggestName` (`src/games/gvs/api.ts`, `src/games/gvs/adapter.ts`, `UnpackPanel`). |
| `known_chara_hash_uses_the_name_table` | `archive_label.rs` test | Calls `suggest_from_source` on `gvs_chate_7C45E54C.bin`. |

`suggest_gvs_name` parses `gvs_chara`, `gvs_effect`, and `gvs_sound` (plus `chara` / `effect` / `sound` and the `002chara` / `006effect` / `090sound` routes). Any other stem falls through to `exvs_ps4_common::packages::suggest_name`.

These are not callers of `suggest_gvs_name`:

- Extract. `package::extract_into_workspace` and `gvs_tool` extract take an optional relative folder. When it is omitted they call `NameBook::default_relative_dir` on the file stem. They do not call `suggest_gvs_name`.
- Auto-rename. `naming.rs` calls `correct_gvs_name`, which rewrites the substring `gvs_chate` to `gvs_chara` and leaves every other name unchanged. `auto_rename_rewrites_the_chate_misspelling` expects `gvs_chara7C45E54C.nutexb`.
- The fhm2d type parser. `Fhm2dFormat::parse_cli` (`src-tauri/src/format/fhm2d.rs`) strips one leading `gvs_` from a type token, then accepts `chara`, `effect`, `sound`, `motion`, and `character_param`. That is a CLI type argument, not a filename prefix applied to archive members.

### 2. If every file became `gvs_<name>`, which caller would treat it as an unknown archive?

`gvs_suggest_name` is the only production caller.

- A stem that is already `gvs_chara`, `gvs_effect`, or `gvs_sound` (optional 8-digit hash) still parses and keeps its route.
- Any other prefixed stem fails `parse_gvs_archive_label` and falls through to `suggest_name`.
- `parse_hash` keeps only a stem whose first eight characters are hex. `gvs_7C45E54C` stops at `s`, so the hash is lost. `default_relative_dir` then uses the sanitized stem as the folder. It does not use the name-table route and it does not use the hash folder. The hash folder is what `default_relative_dir` returns when the stem itself is eight hex digits and the book has no name for that hash (`package.rs`: "or its hash when the archive is not named").

So the prefix does not select the hash folder. It hides the hash from the only caller of `suggest_gvs_name`.

### 3. Is the bat file a requirement?

No. `rename_gvs_prefix.bat` is a drag-and-drop script. Nothing in `exvs_gvs`, the Tauri adapter, or `gvs_tool` invokes it. The fhm2d type list already accepts the five tokens with or without a `gvs_` prefix. Hash-named game archives (`7C45E54C.bin`) resolve through `parse_hash` and the name table without a prefix. No caller fails when the arbitrary prefix is absent.

## Exit

Will not implement. Do not prefix arbitrary names. Do not change `correct_gvs_name`, `suggest_gvs_name`, or `naming.rs`. Do not emit `chate`.
