# B2 implementation — tree edits on a workspace package

Status: implementation exit. Audit is a later package and was not run.

Date: 2026-10-18.

## Exit

- Shipped:
  - `rename_node` / `gvs_rename_node` — file `files[].path`, or folder `name` plus descendant paths. Extension stays. `name_hash` and `link` stay. Disk `rename` only.
  - `move_node` / `gvs_move_node` — one `children` splice. File index and `NodeFields` stay. A single listing also changes that `files[].path`.
  - `reorder_children` / `gvs_reorder_children` — permutation of one folder's `children`. Logical `files` order stays type-grouped. Rebuilt `packed_order` follows the new first-occurrence order.
  - `set_folder_fields` / `gvs_set_folder_fields` — that folder's `name_hash` and `link` only. The writer already emits both words. Nothing is hashed.
  - `set_type_id` / `gvs_set_type_id` — `type_id` only when `type_for_extension` agrees. `numshb` accepts `0x0E` only. A `.bin` accepts `0x00` only. A group change remaps item indices and does not rewrite member bytes.
- Blocked: `derive_folder_name_hash` returns `Error::unsupported`. The `name_hash` / `link` algorithm is not named in `archive.rs` or `naming.rs`. Rename does not write those words. There is no Tauri command for it.
- UI: rename, move, and reorder on the workspace tree, plus folder fields and type id in the inspector, only when the package path contains `002chara`. Effect and sound get no new buttons. Nothing was mounted in `GvsUnitModelEditor.tsx`.
- Test: `b2_tree_edits_keep_bytes_and_block_unknown_hash` in `package.rs`. Synthetic four-member archive (`00/0000.bin`, `00/0001.bin`, `00/0002.numshb`, `00/0003.nuanmb`).
- Command, from `E:\TAURI_PROJECT\src-tauri`:

```text
cargo test -p exvs_gvs --offline b2_tree_edits_keep_bytes_and_block_unknown_hash
```

- Result: 1 passed, 53 filtered out, 8 suites, 0 failed.
- Behavior the test locks:
  - Untouched `build_package_bytes` equals the input archive.
  - Rename changes the relative path, leaves `name_hash` unchanged, and the rebuilt archive stays equal to the input. `../outside` returns `Err` and does not move the file.
  - Folder rename rewrites descendant paths and renames the directory. Member bytes stay. The rebuilt archive stays equal to the input.
  - Move keeps file indices, `type_order`, and the other paths. The moved payload is the same bytes at `01/0001.bin`.
  - Reorder `[3, 1, 0, 2]` leaves disk bytes in place. Rebuilt `packed_order` is `[3, 1, 0, 2]`.
  - Type id `0x0B` on the `numshb` returns `Error::invalid`. Type id `0x0E` on a `.bin` returns `Error::invalid`. Repairing a stored `0x00` on that `numshb` back to `0x0E` keeps the bytes and stays canonical.
  - `set_folder_fields` writes `0xAABBCCDD` and `0x10` into the rebuilt node and does not change member bytes. An item path returns `Err`.
  - `derive_folder_name_hash` is `Error::Unsupported`.
- Files changed:
  - `docs/mbon-gvs/phases/B2-research.md`
  - `docs/mbon-gvs/phases/B2-implementation.md`
  - `src-tauri/crates/gvs/src/package.rs`
  - `src-tauri/src/gvs/commands.rs`
  - `src-tauri/src/lib.rs`
  - `src/games/gvs/api.ts`
  - `src/games/gvs/components/GvsPackagePanel.tsx`
  - `src/games/gvs/components/GvsInspector.tsx`
  - `src/games/gvs/components/GvsAddDialogs.tsx`
  - `src/games/gvs/i18n/en-US.json`
  - `src/games/gvs/i18n/zh-CN.json`
- Untouched, as required: `modelEditor/`, `GvsUnitModelEditor.tsx`, `gvsMode.test.tsx`, `gvs_tool.rs`, `schema.rs`, `model_bundle.rs`, `split_layout.rs`, `gvsEditorTabs.tsx`, and the `modelEditor` i18n object.
- `cargo test -p app` was not run. `app.exe` was not built.
