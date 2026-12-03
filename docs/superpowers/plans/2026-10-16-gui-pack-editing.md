# GUI pack editing in the EXVS2 workspace

> For people changing the EXVS2 workspace (Test Editor, route `/`,
> `src/page/TestEditor/`) in this repository. Work phase by phase. Every phase
> starts with a failing test, then the implementation. Do not wire a Save button
> to disk before the bytes it writes pass their tests. This is not an MSC task.

**Goal:** let modders change the GUI the game shows by editing data the
workspace can already pack: which pack a screen or a table row uses, and the
textures inside GUI packs. Five features, in this order:

1. HUD index (`hudidtable`) editor with GUI pack clone and repoint.
2. Custom battle HUD skin table (`hud_list`) editor.
3. Collection table editor (titles, tags, stamps, skills, rewards).
4. GUI image pack editor (PNG ↔ nutexb).
5. Texture replacement inside LMB screen packs, layout untouched.

**Inputs:** [boot and GUI pack inventory](../../agent-sessions/2026-10-16-boot-packs-and-gui-inventory.md)
(formats, slots, readers, column roles) and `HUD_PACKAGE_INDEX.md` (HUD type →
pack lookup).

**Status:** Phases 0–5 implemented on 2026-10-16 (uncommitted). Every
phase still needs its in-game check (H / P / F below) before it counts as
done. Phase 2b is not built (gated). See [Implementation record](#implementation-record-2026-10-16).

---

## Decided (2026-10-16)

- **Scope is the five features above.** Everything else from the 2026-10-16
  review is out of scope (see [Not doing](#not-doing)).
- **HUD screens get pack repointing and texture swaps only.** Changing what an
  LMB screen lays out or animates needs the EXE to cooperate (a runtime hook),
  so the workspace cannot deliver it as data edits. What data alone can change
  on a HUD screen is limited: which pack a HUD type or skin number loads, and
  the pixels of its existing textures.
- **LMB members are opaque.** No feature in this plan parses, edits, previews or
  reorders an LMB member. They are copied byte for byte. The word "LMB" may
  appear as a file-type name; no LMB format analysis goes into this repository.
- **No external research content.** Strings, notes and teardown results from
  research projects outside this repository are not copied into code, tests,
  docs or comments for this work.
- **Packs are addressed by DPLID only.** The game opens
  `dplcache_release/0x%08X.fhm2d` (upper-case hex stem). A pack's id is not a
  hash of its path. New packs get a new id from the existing clone allocator.
- **Clone first, replace in place only on request.** The default flow clones a
  donor pack to a new DPLID and repoints the row that uses it, so the vanilla
  pack stays intact. "Replace in place" is an explicit, separate action.
- **Keep the FHM2D type field.** The structure JSON `Magic` is copied from the
  source pack and never rewritten (LMB screen packs are `1000`, fonts `40`,
  text `50`, white `31`, tables `0`).
- **Row keys and item numbers are opaque.** Table row ids are build-assigned
  `u32` keys, not CRC-32 of a name. The shared column `0x1111D441` is the item
  number; `0xFE2E83D0` is the enabled flag.
- **Existing rows only, until proven.** Phases 2 and 3 edit existing rows.
  Adding rows (new skin numbers, new titles) is gated on an in-game check of how
  the game offers and stores the player's choice (Phase 2b).
- **Same texture shape.** A replaced texture keeps its width, height, format and
  mip count. A PNG of another size is rejected with an error; there is no
  automatic resize.
- **No new packer.** Save writes the extracted workspace files and the structure
  JSON. Packing uses the workspace's existing Repack flow. Each phase's in-game
  check uses a pack built by the same pipeline kjjkjjzyayufqza ships with.
- **OB and earlier only.** No anchor, sample or test from a later revision.

## Not doing

Recorded so the decision is not re-opened by accident.

| Item | Reason |
|---|---|
| LMB layout / animation editing and preview | Needs EXE cooperation (runtime hook); not a data edit. Out of scope for the workspace. |
| Localized text (`NTXL`) editing | Deferred. The index section is not fully decoded and no encrypt path exists. |
| Font editing (glyphs, kerning, atlas) | Deferred. Requires rebuilding the glyph table, kerning table and atlas together. |
| `pilot_list`, `echelon_list`, `titleplatetable`, `foroutgamearmsparam_striker`, `0x1A21B525`, `0x89407144` file 2 | The OB EXE never reads them; edits have no in-game effect. |
| `hudidtable` rows `780087680`, `1388991587`, `-1494567113` | Their packs do not exist in OB; shown read-only. |
| Adding or removing `hudidtable` rows | The EXE's HUD factory only builds known HUD types. |
| Shader, sound config, effect library, LED / mastery / familiarity tables | Not GUI, or no known in-game effect. |

---

## Shared foundation (Phase 0)

### F1. Field table codec (Rust)

Reuse `src-tauri/src/format/param_bin_format.rs` (`read_param_binary`,
`build_param_binary`) for the container. Add
`src-tauri/src/format/gui_field_table.rs`:

- Decode a row into typed cells using the field descriptor kind (`1` u32, `2`
  i32, `5` f32, `7` text). Text cells are decoded with
  `format::obf_string` and are **read-only** in this plan; their offsets and the
  string pool are written back unchanged.
- Edit u32 / i32 cells in place. Reject an edit to a column the table schema
  (F5) marks read-only.
- Optional row append (Phase 2b only): keep row ids sorted ascending, reject a
  duplicate id, grow the entry block, keep the string pool after it.
- Fail on any structural mismatch (magic, counts, sizes); never guess.

### F2. Id table codec (Rust)

Add `src-tauri/src/format/gui_id_table.rs` for `A9 B8 AB CE` tables with a
`u32` key array and fixed-size records:

- Parse and rebuild byte-identically.
- Validate before write: magic, `count × (4 + recordSize) + 0x20 ≤ fileSize`,
  keys strictly ascending, no duplicates.
- Edit a record word by key. Key add / remove is not offered.

`character_id_table` keeps its own reader; it is not migrated in this plan.

### F3. GUI pack resolver

One function the five features share: DPLID → `{ name, packagePath, source,
magic, folderPath? }`, where `source` is `workspace` (extracted folder),
`obMod` (`data/x64/mod`), `dplcache`, or `missing`.

- Names come from `src/assets/fhm2d-name-map.generated.json` via
  `findFhm2dNameMapping`.
- Workspace packs come from a new listing that covers all of `009gui`. The
  existing `list_workspace_gui_packs` + `isPilotOrNaviExtract` filter stays as
  it is for the character-list pickers.
- `resolve_dplcache_pack` from `format/gui_pack_clone.rs` finds dplcache packs.

### F4. Generic clone

- Backend: reuse `clone_fhm2d_pack` / `gui_pack_clone::clone_gui_pack_extract`
  (source pack, new DPLID, extract folder, structure name).
- New id allocation for non-character consumers:
  `CRC32-IEEE("GUI_CLONE|{consumerKey}|{structureName}")`, then `#1`, `#2`, …
  until the id is non-zero and absent from the workspace, the OB mod folder and
  `dplcache_release`. `consumerKey` is the table and row, e.g.
  `hudidtable|1850781301` or `hud_list|0x437D0FBF`.
- Frontend: a new `GuiPackCloneDialog` in
  `src/page/TestEditor/components/gui-packs/`, built from the existing
  `Fhm2dNameField` and `Fhm2dMetadataSummary`. `CloneGuiFieldDialog` (character
  list) is not changed.

### F5. Routes, catalog, init list, i18n

- Content catalog (`src/services/testEditorWorkspace/contentCatalog.ts`) and
  route defaults (`defaults.ts`):

  | Content id | Route | Hash | Files |
  |---|---|---|---|
  | `hud-id-table` | `gui.hud-index` (`009gui`) | `0x1BC41B9E` | single file |
  | `hud-list` | `list.hud` (`012list`) | `0x54440854` | single file |
  | `shougou-list` | `list.gui-collections` (`012list`) | `0x0C948B3A` | 4 files |
  | `tag-list` | `list.gui-collections` | `0xE49263F1` | 3 files |
  | `stamp-list` | `list.gui-collections` | `0xED5C1B36` | single file |
  | `skill-list` | `list.gui-collections` | `0xB338D64D` | single file |
  | `reward-image-list` | `list.gui-collections` | `0x89407144` | files 0–1 (2 is unused) |
  | `number-image-list` | `list.gui-collections` | `0x1E21646B` | single file |

- `Fhm2dInitModal` init list: add the same eight packs, following the
  `stage_list` entry pattern.
- `MainView` tabs: one tab per feature, following the `card-icon-list` /
  `stage-list` pattern (`isActive`, `onUnsavedChanges`, `workspaceDocument`).
- New i18n namespace `test-gui-packs.json` in `en-US` and `zh-CN` (`ja-JP` is
  deferred by `src/i18n/TRANSLATION_STYLE.md`). No UI string is hard-coded.
- Every file / folder picker remembers its last path in `settings.json` under
  its own key.

### Phase 0 tests

- Rust `src-tauri/tests/gui_table_codecs_test.rs`: synthetic field and id tables built
  in the test (no game files committed). Round trip is byte-identical; a u32
  edit changes exactly 4 bytes; text cells survive unchanged; unsorted keys,
  duplicate keys and short files are rejected.
- TS: resolver mapping (name map hit, workspace hit, missing), clone id
  allocation (collision bump, zero skipped).

---

## Phase 1 — HUD index editor (`hudidtable`)

**User flow**

1. Open GUI → HUD Index. The view lists 64 rows in file order: HUD type id
   (signed decimal and hex), DPLID, pack name, source (F3), LMB/nutexb member
   counts of the extracted pack when present.
2. Pick a row. Actions: **Repoint** (choose a pack from the F3 list, filtered to
   `Magic 1000`), **Clone and repoint** (F4 with the current pack as donor),
   **Reveal pack folder**.
3. Save writes `0.bin` of the workspace `0x1BC41B9E` pack. Repack is the
   existing flow.

**Validation (before Save, error and block on failure)**

- Keys unchanged and ascending; count unchanged.
- New DPLID non-zero, resolvable by F3, and its structure `Magic` is `1000`.
- The three rows whose packs are absent in OB are read-only.

**Tests**

- Rust: edit one record of a synthetic 64-row table → only that record's bytes
  change; reject a target whose structure `Magic` is not `1000`.
- TS: view model (signed/hex id formatting, source badges, read-only rows).

**In-game check (kjjkjjzyayufqza)**

- H: repointing HUD type `1850781301` (machine select) to a byte-identical clone
  of `0xB13A12EF` loads the same screen.
- P: the screen opens and the game log shows the clone's DPLID.
- F: the screen fails to open, or the log still shows `b13a12ef`.

---

## Phase 2 — Custom battle HUD skins (`hud_list`)

Facts (from the inventory): 323 rows × 3 columns; `0x1111D441` number (0–371),
`dpl_id` (`0x338558B9`) → `009gui/flash/ingamehud/custom/hud_NNN`, `0xFE2E83D0`
enabled. Default row `0x437D0FBF` (number 0, `hud_000`). Number 255 points at
`hud_000`.

### 2a — Edit existing rows

1. GUI → Battle HUD Skins lists rows sorted by number: number, row key, pack
   name, source, enabled, thumbnail (first nutexb of the pack, lazy).
2. Actions per row: toggle enabled; **Repoint** to another `Magic 1000` pack;
   **Clone and repoint** (F4, donor = current pack); open the pack in the
   Phase 5 texture view.
3. Save writes the table; Repack is the existing flow.

Validation: numbers unique; the default row stays enabled and points at a
resolvable `Magic 1000` pack; every target pack resolves.

In-game check: H: repoint number 0 to a clone whose one texture is recoloured
(Phase 5); P: the training battle HUD shows the recoloured texture; F: vanilla
texture, missing HUD, or crash.

### 2b — Add a skin number (gated)

Not built until an in-game check answers open question 5 of the inventory:
where the player's skin choice is stored and how the game lists choices. Write
H / P / F before that build, change one thing per build. If the game cannot
offer a new number, 2b is dropped and recorded here.

---

## Phase 3 — Collection tables

Tables and files (pack columns from the inventory, "GUI pack references in
boot tables"):

| Table | File | Pack columns | Editable |
|---|---|---|---|
| `shougou_list` | 0 (4074 rows) | `0x5E34905E` image, `0xF7F96DC3` LMB | pack columns, enabled |
| `shougou_list` | 1–3 | `dplid` | pack column, enabled |
| `tag_list` | 0–2 | `dplid` | pack column |
| `stamp_list` | 0 | `dplid_l`, `dplid_r` | pack columns, enabled |
| `skill_list` | 0 | `0x43715A34` icon | pack column |
| `0x89407144` | 0–1 | `dplid` | pack column |
| `0x1E21646B` | 0 | `dplid` | pack column |

Read-only everywhere: number, `debug_name` and other text cells, all other
columns.

**User flow:** GUI → Collections. Pick table and file; the grid shows number,
text label, pack columns with name and thumbnail, enabled. Repoint or clone a
pack column (F4). Save writes the file; Repack is the existing flow.

**Performance:** `shougou_list` file 0 has 4074 rows. Use a virtualized grid;
load thumbnails only for visible rows and cache PNGs in the pack's `__convert`
folder; search and filter in a `startTransition`.

**In-game check:** replace the image of one owned title through clone +
repoint; it shows in the title display. F: old image, blank, or crash.

---

## Phase 4 — GUI image pack editor (PNG ↔ nutexb)

**Entry points:** from any pack column of Phases 1–3, from the existing
character-list GUI fields, and from a GUI → Images view that lists packs
referenced by `character_list`, `zako_list`, `boss_list`, `navi_list` and
`stage_list` (column roles in the inventory).

**User flow**

1. Open a pack. If it is not in the workspace, extract it with
   `extract_workspace_gui_pack`.
2. The view lists nutexb members with PNG previews (`nutexb_batch_export_png`
   into `__convert`), size and format.
3. **Replace from PNG** for one member. Reuse `card_icon_detect_dds_format` and
   `card_icon_replace_from_png_with_dds_format` (keeps the nutexb name, format
   and mip count).
4. **Export PNG** for one member or all.
5. Save writes the replaced nutexb file only; the structure JSON is not
   changed. Repack is the existing flow.

**Rules (error on violation):** same width and height as the member it
replaces; member count, order and structure tree unchanged; `Magic` unchanged.

**Backend addition:** a replace command that checks the source nutexb's
dimensions against the PNG before writing, and returns the old and new
dimensions in the error. The existing card-icon commands keep their current
behaviour.

**Performance:** some packs are large (`ms_s_l` is 28 MiB). Conversion runs in
`spawn_blocking`; previews are cached; the member grid is virtualized.

**In-game check:** replace one machine-select portrait of a unit in its
`ms_ms_l_*` pack; it shows in machine select.

---

## Phase 5 — Textures inside LMB screen packs

Applies to packs with `Magic 1000`: the `hudidtable` packs, the in-battle HUD
packs, and the `hud_list` skins.

**User flow:** open from Phase 1 / 2 rows or by DPLID. The view is the Phase 4
member grid limited to nutexb members; LMB members are listed by name and size
only. Clone first (default) or replace in place.

**Rules (error on violation)**

- Replace existing nutexb members only; no add, remove or reorder.
- Same width, height, format and mip count.
- LMB members are never opened for parsing and are written back byte for byte.

**Tests**

- Rust: in a synthetic pack folder with one LMB-magic file and two nutexb
  files, replacing one nutexb leaves the LMB file and the other nutexb
  byte-identical; a PNG of another size is rejected; the structure JSON is
  unchanged.

**In-game check:** recolour one texture of the training battle HUD skin
(`hud_000` clone, through Phase 2a); P: the new colour shows in battle at the
same position and size.

---

## Files

New:

- `src-tauri/src/format/gui_field_table.rs` (F1, on top of `param_bin_format`),
  `gui_id_table.rs` (F2), `gui_pack_lookup.rs` (F3), `gui_tables.rs` (table
  specs, validation, read / write), `gui_pack_textures.rs` (Phases 4–5)
- `src-tauri/tests/gui_table_codecs_test.rs` (codecs; the OB corpus test is
  `#[ignore]` and reads `EXVS2_GUI_CORPUS_DIR`),
  `src-tauri/tests/gui_pack_tables_test.rs` (pack index, table validation,
  consumer clone, texture replacement),
  `src-tauri/tests/gui_pack_ob_disk_test.rs` (`#[ignore]`, real OB packs from
  `EXVS2_OB_DPLCACHE`, writes only to a temp workspace)
- `src/page/TestEditor/components/gui-packs/` (views, dialogs, view model,
  hooks and their tests)
- `src/services/guiPacks/` (types, Tauri invoke wrappers, table model)
- `src/i18n/resources/{en-US,zh-CN}/test-gui-packs.json`

Changed:

- `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` (new commands only),
  `src-tauri/src/format/mod.rs`, `src-tauri/src/format/fhm2d.rs`
  (`read_ob_fhm2d_type_field`), `src-tauri/src/format/gui_pack_clone.rs`
  (consumer clone), `src-tauri/Cargo.toml` (test targets)
- `src/services/testEditorWorkspace/contentCatalog.ts`, `defaults.ts`,
  `workspaceContentExtract.ts`
- `src/components/Fhm2dInitModal.tsx`, `src/i18n/resources/*/fhm2d-init.json`
- `src/page/TestEditor/components/MainView.tsx`,
  `main-view/mainViewTabGroups.ts`

New `.rs` files follow the repository's SourceNoticeCanary rule
(`docs/adr/0008-rs-source-notice-canaries.md`). The checker it names,
`tools/stamp_rs_ai_notices.py`, is not in `tools/`, so the five new format
files are not stamped yet; run the stamper when it is restored.

## Verification per phase

- Rust: `cargo check --lib --bins` from `src-tauri/` with zero warnings, plus
  `cargo test --test gui_table_codecs_test --test gui_pack_tables_test`
  (debug). On a machine with OB data also
  `EXVS2_OB_DPLCACHE=<dplcache_release> cargo test --test gui_pack_ob_disk_test -- --ignored`.
- TS: the phase's own `vitest` files only.
- No dev server. No release build.
- kjjkjjzyayufqza packs and runs the in-game check; the phase is not done before P is
  observed.

---

## Implementation record (2026-10-16)

**Workspace surface.** A new **GUI** tab group (after Stage) holds four tabs:

| Tab value | Phase | Content id / route | Editable |
|---|---|---|---|
| `gui-hud-index` | 1 | `hud-id-table` / `gui.hud-index` | `dplid` per HUD type (type 1000 only); rows whose pack is absent in OB are read-only |
| `gui-hud-skins` | 2a | `hud-list` / `list.hud` | `dpl_id` (type 1000), `enabled`; row `0x437D0FBF` (number 0) cannot be disabled |
| `gui-collections` | 3 | `shougou-list`, `tag-list`, `stamp-list`, `skill-list`, `reward-image-list`, `number-image-list` / `list.gui-collections` | pack columns and `enabled` of the 12 tables in `GUI_TABLE_SPECS` other than `hud-list` |
| `gui-images` | 4–5 | any `009gui` pack (workspace listing + name map, or a typed hex id) | nutexb members, PNG in / out |

All eight table packs are in the Init list (`Fhm2dInitModal`) and extract as
plain folders; the editors find each payload through the structure JSON by
`fileIndex`, so no `relativeFilePath` is pinned in the catalog.

**Shared parts.** Every pack column shows thumbnail, name, id, source
(workspace / OB mod / dplcache / missing) and type, with three actions:
Repoint (picker filtered by required type, any hex id accepted), Clone and
repoint (consumer key `<table>|0x<ROWID>`, new id from the
`GUI_CLONE|…` allocator), and Edit textures. Pack statuses resolve only for
rows on screen and are cached per id. The textures dialog extracts a
non-workspace pack in place (explicit, with a notice) and keeps LMB files
byte for byte.

**Backend validation (authoritative).** Every write re-checks: field is a pack
column or the enabled flag; enabled is 0 or 1; the default `hud_list` row stays
enabled; the new pack exists (workspace → OB mod → dplcache) and has the
column's type; `hudidtable` rows of absent packs are read-only; a replaced
texture keeps width, height, format, mips and layers. The first write of a
file keeps a `.orig` copy.

**Changed from the plan text.**

- Workspace packs come from the existing `list_workspace_gui_packs` (it already
  walks all of `009gui`); the character-list filter is applied by its callers
  only.
- Member counts of `hudidtable` packs show for packs already extracted to the
  workspace; dplcache packs show none until extracted.
- The GUI → Images list covers every `009gui` pack, not only the packs that
  `character_list`, `zako_list`, `boss_list`, `navi_list` and `stage_list`
  reference.

**Thumbnails (kjjkjjzyayufqza's choice, 2026-10-16).** Battle HUD Skins (and its repoint
picker) preview a skin pack by fileIndex 49, or fileIndex 0 when the pack has
no 49; no other fallback (`GUI_TABLE_PREVIEW_FILE_INDEXES`,
`resolve_gui_packs(previewFileIndexes)`). Other views keep the workspace
listing's default preview. The Name column only shows for tables whose rows
carry a name (`hud_list` has none). One "Thumbnail size" slider (40-192 px,
default 96) sizes the rows of every GUI pack list (tables, HUD index, Images,
repoint picker, textures dialog); it is saved in `settings.json` as
`guiPackThumbSize` when the slider is released.

**Real OB data check (`gui_pack_ob_disk_test`).** Packs extracted with the
same call the Init button makes, from OB `dplcache_release`:

- `hudidtable` has 64 rows; exactly the three HUD types listed under
  [Not doing](#not-doing) point at absent packs and refuse edits. Repointing HUD
  type `1850781301` to a clone of `0xB13A12EF` changes 4 bytes.
- `hud_list` has 323 rows; row `0x437D0FBF` is number 0, `hud_000`, enabled.
  Repointing it to a clone changes 4 bytes; disabling it is refused.
- Texture swap round trips (export PNG, replace) keep width, height, format,
  mips and layers on `hud_000` (LMB pack), `ms_ms_l_001_001_001` (1920×1080)
  and stamp `un_l_0001`; LMB files and the structure JSON stay byte-identical.
  Every texture in these packs is `R8G8B8A8Unorm` with one mip.
- The 12 collection tables (about 6,800 rows) all reference packs of the
  column's type, except 8 cells that point at packs absent from OB:
  4 `shougou_list` file 0 `image` cells and 4 `shougou_list` file 1 `dplid`
  cells (listed in the test). The editor shows them as Missing; repointing
  them is allowed.

**UI review (2026-10-16).** Loading uses skeleton rows (static under reduced
motion); not-initialized tables show an Init call to action instead of an
error; read errors, empty filters and empty packs have their own states;
badge and notice text meet WCAG AA contrast; header and rows of the field
table scroll together horizontally in a narrow pane; a picker row can be used
by double-click. Flow tests cover repoint → save (HUD index), the default
skin lock, enabled → save and the empty filter (HUD skins).

**Still open.** In-game checks H / P / F for Phases 1–5; a visual check in the
running app (not done: no dev server is started by agents); Phase 2b (add a
skin number) stays gated on inventory open question 5.
