# B2 research — tree edits on a workspace package

Date: 2026-10-18. Package: B2. No product code in this note.

Surface: the GVS workspace package tree (`GvsPackagePanel` / `GvsInspector`), not the unit-model session. Commands are package-wide. New buttons are drawn only when the package directory has a `002chara` segment.

## Questions

### 1. Which manifest fields store the path, the folder name, `nameHash`, and `link`?

`gvs_package.json` is `GvsManifest` (`package.rs`).

| Meaning | Field the writer actually uses | Emitted into the archive? |
| --- | --- | --- |
| On-disk relative path of a member | `files[].path` (`GvsFileEntry.path`) | No. `package_draft` opens that path and streams the bytes. The archive has no path string. |
| Folder display name | `root` folder `name` (`GvsNode::Folder.name`) | No. `to_tree` drops `name`. `folder_dir` joins these names to build `files[].path`. |
| File display name | The last component of `files[].path`. An item has no separate name field. | No. |
| `nameHash` | `fields.nameHash` (`NodeFields.name_hash`) on that folder or item | Yes. `TreeNode::serialize_into` → `push_fields` writes it as word 0 (`archive.rs`). `extract` copies it back through `GvsNode::from_tree`. |
| `link` | `fields.link` (`NodeFields.link`) | Yes. Word 4 of the same node record. |
| `kind`, `reservedA`, `reservedB` | The other three `NodeFields` words | Yes, but this package does not edit them. |

`naming.rs` says names are recovered from nutexb footers, model references, and `{index}.{ext}`. It never reads `name_hash`. The comment on `NodeFields` (`archive.rs`) says the names "describe what the values look like, nothing more": `name_hash` is "a 32-bit hash or zero", and `link` is "0, 1 (link folder / item) or a hash". No polynomial, seed, or string normalization is stated.

Changing a display name without changing `name_hash`: this repo's reader does not look the node up by that word. Whether the PS4 game does is unknown. No eboot reader is cited in `package.rs`, `archive.rs`, or `naming.rs`. Rename must leave `name_hash` and `link` alone.

### 2. Why `remove_node` plus `add_file` is not a move

`remove_node` deletes the child, and when the file index is no longer listed it `files.remove`s that entry, deletes the on-disk bytes, remaps every higher item index down by one, and drops `type_order` when the type disappears. `add_file` then reads a source file, picks a new path, inserts a new logical index (`logical_insert_position`, which shifts later indices up), and pushes an item whose `fields` are `NodeFields::default()`.

Two-file fixture after extract:

```text
files: [0 "00/a.bin", 1 "00/b.bin"]
root
  [0] folder "00"
        [0] item file 0
        [1] item file 1
  [1] folder "01"
```

`remove_node([0, 0])` then `add_file([1], ...)` leaves file 1 at index 0, writes a new index, and replaces the item fields. A move is one `save_manifest`:

```text
files: [0 "01/a.bin", 1 "00/b.bin"]   indices unchanged
root
  [0] folder "00"
        [0] item file 1
  [1] folder "01"
        [0] item file 0          same file index, same NodeFields
```

The bytes move with `std::fs::rename`. They are not rewritten. A second listing of the same file index keeps `files[].path` and the bytes where they are; only that one child moves.

### 3. Sibling order

`children` order is the order `build_package_bytes` walks. `ArchiveDraft::plan` sets `packed_order` from `TreeNode::first_occurrence_files`, which is depth-first over `children`. Reorder is a permutation of one folder's `children` and nothing else.

The logical `files` vector is not that order. It stays grouped by `type_order` (`validate` requires it). A reorder must not permute `files`, paths, or type ids. The rebuilt archive's `packed_order` matches the new first-occurrence order.

### 4. Type id versus extension

`type_for_extension` / `extension_for_type` in `kinds.rs`:

| Extension | Legal type id |
| --- | --- |
| `numshb` | `0x0E` only. Any other id, including `0x00`, does not agree. |
| `bin`, `mscsb`, `efxbn`, and every other extension that `type_for_extension` maps to `0` | `0x00` only. A `.bin` MSC container stays type 0. A non-zero id does not agree. |
| `nutexb`, `nusktb`, `numatb`, `numdlb`, `nuanmb`, `nuhlpb`, `nus3bank`, `nudnbb`, `nufxlb`, `nurpdb`, `nushdb` | The one id in that table (`0x0B`, `0x0C`, `0x0D`, `0x0F`, `0x11`, `0x13`, `0x14`, `0x17`, `0x18`, `0x19`, `0x0A`). |

Agreement is the on-disk extension, not a content sniff. `extension_for` still forces `numshb` for type `0x0E` even when the bytes are not `HBSS`. A legal change that crosses type groups rewrites `files` order, item file indices, and `type_order` the way `add_file` already does. It does not rewrite member bytes or the relative path.

### 5. Effect and sound

A3 forbids effect and sound writes from the unit-model session. This package does not mount controls into `GvsUnitModelEditor.tsx`. The workspace panel is generic, so new buttons render only for a directory whose path contains `002chara`. `006effect` and `090sound` get no new buttons.

The Rust functions stay package-wide. They key off the manifest, not the route. Research does not open a separate effect or sound editor.

## Exit

- Decision: build rename, move, reorder, `set_folder_fields`, and `set_type_id`. Block deriving `nameHash` or `link` from a name.
- Blocked algorithm, named here and not guessed: the function that would turn a folder or file display name into `NodeFields.name_hash` or `NodeFields.link`. `archive.rs` does not name CRC32, FNV, or any other hash. `derive_folder_name_hash` returns `Error::unsupported`. Rename does not write those words.
- Field list, and only these fields:

| Function | Fields written | Disk |
| --- | --- | --- |
| `rename_node` | Item: `files[file].path`. Folder: `Folder.name` and the `files[].path` values under that directory. Extension stays. | `rename` of that file or that directory. No byte rewrite. |
| `move_node` | One `children` splice (same node value, so the same `file` index and `fields`). Single-listing item: that `files[file].path`. Folder: descendant `files[].path` prefixes. A shared listing changes no path. | `rename` only when the path changes. |
| `reorder_children` | One folder's `children`, permuted. | None. |
| `set_folder_fields` | That folder's `fields.name_hash` and `fields.link` only. | None. The writer already emits both words. |
| `set_type_id` | `files[file].type_id`. If the group changes: `files` order, item `file` indices, `type_order`. | None. Wrong extension is `Error::invalid`. |

- Refused: a relative path `safe_join` rejects (empty, absolute, `..`, or any non-normal component), a missing node, a move into itself, a reorder that is not a permutation, a type id whose extension does not agree.
- Untouched `build_package_bytes` stays equal to the input archive. A path-only rename also stays equal, because the archive does not store the path.
- Files to change: `package.rs`, `commands.rs` (commands only), `lib.rs` (register only), `api.ts` (wrappers only), `GvsPackagePanel.tsx`, `GvsInspector.tsx`, `GvsAddDialogs.tsx`, `en-US.json` and `zh-CN.json` (`treeEdit` only). This note. `B2-implementation.md` after the test passes.
- Files that stay untouched: `modelEditor/`, `GvsUnitModelEditor.tsx`, `gvsMode.test.tsx`, `gvs_tool.rs`, `schema.rs`, `model_bundle.rs`, `split_layout.rs`, `gvsEditorTabs.tsx`, and the `modelEditor` i18n object.
- First test: `b2_tree_edits_keep_bytes_and_block_unknown_hash` in `package.rs`. Synthetic four-member archive. Command, from `E:\TAURI_PROJECT\src-tauri`:

```text
cargo test -p exvs_gvs --offline b2_tree_edits_keep_bytes_and_block_unknown_hash
```

Do not run `cargo test -p app`. Do not build `app.exe`.
