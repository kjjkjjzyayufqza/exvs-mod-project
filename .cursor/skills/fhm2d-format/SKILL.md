---
name: fhm2d-format
description: Inspect and repack OB FHM2D archives, validate character and motion trees, and handle stage extraction layouts and file-index remapping.
---

# FHM2D Binary Format — Pitfalls & Working Guide

## Overview

FHM2D bundles stage, character, motion and other OB resources. Stage naming rules
below apply to stages; character and motion root layouts have their own schemas.

## Start from the supplied asset workspace

When the user supplies unpacked assets and a structure sidecar, edit those assets.
Do not repeat extraction merely to inspect a tree or verify a new pack. Respect an
explicit request to keep the existing unpacked workspace. The checker below reads
packed metadata without extracting payloads; payload identity can be checked in
memory. Use an existing debug binary when its implementation has not changed.

**Agent unpack CLI (preferred for terminal work):**

- Binary: `fhm2d_tool extract` (`cargo build --bin fhm2d_tool`, debug only)
- Spec: `docs/fhm2d-extract-cli.md`
- Hub: `AGENTS.md` → CLI Tools → `fhm2d-extract`
- **Artifact isolation (mandatory):** all agent extract outputs under
  repository-root `tmp/` (prefer `tmp/fhm2d-extract/<task>/`). Rule:
  `.cursor/rules/fhm2d-extract-artifacts.mdc`, custom-rules §7c.
- Required flags: `--type` and `--layout folder|flat` (no silent defaults).
- Do not use legacy `fhm2d_tool folder` unless the user asks.

**Source files (under `src-tauri/`):**
- `src/format/fhm2d.rs` — extraction (binary → in-memory files) + layout
- `src/format/fhm2d_pack.rs` — repacking (structure JSON → binary)
- `src/format/fhm2d_stage.rs` — stage rename (numbered folders → semantic names)
- `src/fhm2d_extract_cli/` — agent CLI parse/run surface
- `src/bin/fhm2d_tool.rs` — CLI entry

## Binary Layout

```
┌─────────────────────────────────┐
│  Header (fixed size)            │
├─────────────────────────────────┤
│  Meta Blob (compressed)         │
│  ├── FileTypeData[]             │  ← per-type entry counts
│  ├── PerFileIndexEntries[]      │  ← per-file metadata
│  ├── SubEntryHeaders[]          │  ← per-file offset/size/packed_index
│  └── SubFileStructure (binary)  │  ← tree of Folder/Item/EndMark
├─────────────────────────────────┤
│  Body (file data, 16-byte aligned) │
└─────────────────────────────────┘
```

### SubFileStructure

A flat stream of tagged entries that encodes a tree:

| Tag | Meaning |
|-----|---------|
| `Folder { folderCount, ... }` | Open a directory; count its direct children |
| `Item { fileIndex, ... }` | A file reference inside the current folder |
| `EndMark { endMarkCount }` | Close that many directories, not always one |

`fileIndex` in Items corresponds to the **packed index** (position in the body), NOT the
logical/array index from the structure JSON.

## Motion-tree failure: check closure positions before resource guesses

`SubFileStructure` is the serialized flat tree. A correct-looking
`SubFileParseStructure` does not repair a misplaced close in that stream.
For OB motion, the root must contain three Folder groups. File-pool size,
direct child counts and recursive descendant counts are different quantities.

AGE-2's 2026-10-24 battle-entry crash put 28 copied motion Items after an
`EndMark(2)` had already closed their group. Actual root/group children were
31/390 while declarations said 3/418. Split the close around the new Items;
do not make the wrong tree appear consistent by changing counts to 31/390.
The native animation-load null dereference was evidence of this layout failure,
not proof that the copied clip bytes or motion IDs were invalid.

Use [tools/check_fhm2d_structure.py](../../../tools/check_fhm2d_structure.py):

```text
python tools/check_fhm2d_structure.py --motion <motion_structure.json> <candidate.fhm2d>
python tools/check_fhm2d_structure.py <chara_structure.json> <candidate.fhm2d>
```

It checks direct counts, balanced closures, pool references, nonempty source
files, flat/parsed agreement and the packed metadata. `--motion` also enforces
the three-group root; do not apply that layout check to character/MSC packs.
See [the checker guide](../../../docs/check-fhm2d-structure.md) and
[the observed crash](../../../docs/agent-sessions/2026-10-24-age2-motion-load-crash.md).

When verifying repacks, compare the ordered semantic tree with each Item's payload
hash after file-index remapping. Packers may merge adjacent EndMark(1), EndMark(1)
into EndMark(2); those adjacent forms are equivalent. A close moved across an Item
is not equivalent. A payload-hash multiset alone cannot prove correct placement.

Source logical `fileIndex` values may have gaps after editor imports. Resolve
Items through the actual `SubFileData.fileIndex` map, not array positions or
`range(len(pool))`. Allocate unused keys; don't renumber valid old references.
`tree(entries, indices, errors)` takes the actual pool-index set.

## Pitfall #1: FileIndex Corruption After Type-Sorting

### The Problem

When repacking, files are sorted by `type_id` to match the binary's expected grouping:

```
nutexb(0x0B) → nusktb(0x0C) → numatb(0x0D) → numshb(0x0E) → numdlb(0x0F) → bin(0x00 last)
```

After sorting, the packed index (position in the sorted body) differs from the original
`fileIndex` in the structure JSON. If the SubFileStructure Items and SubEntryHeaders still
reference the **old** indices, extraction will map files to wrong folders.

### The Fix

After building the sorted order, create a remap: `old_logical_index → new_packed_index`.
Apply it to:

1. **SubFileStructure Items** — remap every `Item.fileIndex`
2. **SubEntryHeaders** — write `packed_index` (not `file.file_index`) at offset 0x28

See: `build_file_index_remap()` and `remap_structure_file_indices()` in `fhm2d_pack.rs`.

### Verification

Verify every packed payload against its source by content hash and check the
semantic Item placement. Use in-memory reads when extraction is unnecessary or
the user requested the existing workspace. The test `repack_round_trip_data_integrity`
does this for its 47-file fixture.

## Pitfall #2: Position-Based Folder Naming

### The Problem

Stage extraction renames numbered folders to semantic names: `base`, `info`, `sky`, and
model names inferred from numdlb files. The **wrong** approach is position-based:

```
position 0 → "base"
position 1 → "info"
last position → "sky"
```

This fails because the SubFileStructure tree order is **alphabetical by original folder
name**, not by semantic role. A new model folder named `001stage001_object_box01` sorts
before `base` and `info`, shifting all positions.

### The Fix

Use **content-aware classification** (`classify_content_folders` in `fhm2d_stage.rs`):

| Role | Detection Rule |
|------|---------------|
| **Textures** | folder name matches `textures` (case-insensitive) |
| **Info** | subtree contains **no** `.numdlb` file |
| **Sky** | numdlb model name contains `sky` (fallback: last remaining model folder) |
| **Base** | first model folder after excluding textures/info/sky |
| **Model(name)** | remaining model folders, named by numdlb-inferred model name |

### Key Insight

The SubFileStructure tree order is NOT guaranteed to match any semantic ordering.
**Never** rely on position indices for role assignment. Always inspect file content.

## Pitfall #3: SubEntryHeader Packed Index

The SubEntryHeader at offset `0x28` must contain the **packed index** (position in the
type-sorted body), not the logical file index from the JSON. The extraction code uses
this value to locate file data in the body.

## Type ID Reference

| Extension | Type ID | Sort Priority |
|-----------|---------|---------------|
| .nushdb | 0x0A | ascending |
| .nutexb | 0x0B | ascending |
| .nusktb | 0x0C | ascending |
| .numatb | 0x0D | ascending |
| .numshb | 0x0E | ascending |
| .numdlb | 0x0F | ascending |
| .nuanmb | 0x11 | middle (descending slot) |
| .nuhlpb | 0x13 | ascending |
| .nus3bank | 0x14 | ascending |
| .nudnbb | 0x17 | ascending |
| .nufxlb | 0x18 | ascending |
| .nurpdb | 0x19 | ascending |
| .bin/.hkt/.csv/other | 0x00 | last |

## Pitfall #4: Wrong Numatb Shader for Color-Only Stage Props

### The Problem

New stage models exported from DAE/FBX often get a default nust material with
`shader_label = vsngCharaBasic` (character PBR). If the model only has a **single color
nutexb**, in-game rendering shows **severe overexposure / white blowout** on flat
surfaces — even after disabling `Use*` toggles or trimming PBR paths.

### The Fix

Use the **stage vertex-color shader** path:

| GVS origin | EXVS2 nust runtime |
|------------|-------------------|
| `FeRendererMovableVertexColor` | `vstgStandard_VertexColor` |

Keep only the color texture slot:

- nust: `BaseColorMap` + `UseBaseColorMap: true` + `DiffuseSampler`
- maya: `DiffuseMap` only, empty `shader_label`

Delete all unused PBR texture rows before repack. Saving editor JSON alone is not enough —
write `__nust__.numatb` / `__maya__.numatb` to disk.

**Read next:** `docs/exvs-stage-numatb-simple-color.md` and skill
`.cursor/skills/exvs-stage-numatb/SKILL.md`.

## Checklist: Adding New Model Files to a Stage

When adding a complete SSBH model (numatb + numshb + numdlb + nusktb + ...) to an
existing fhm2d:

- [ ] Add entries to `SubFileData[]` with unused logical `fileIndex` values
- [ ] Add corresponding `SubFileStructure` tree entries (Folder/Item/EndMark)
- [ ] Ensure Item `fileIndex` values resolve through `SubFileData.fileIndex`, including gaps
- [ ] For **color-only** props: nust uses `vstgStandard_VertexColor`, not
      `vsngCharaBasic`; strip unused PBR texture rows (see Pitfall #4)
- [ ] Repack with `repack_fhm2d_from_structure` — it handles type-sorting + remapping
- [ ] Verify packed payload identity and semantic tree after file-index remapping
- [ ] Verify stage rename: `base`, `info`, `sky` are correctly identified by content

## Checklist: Modifying Stage Rename Logic

When changing folder classification or rename behavior:

- [ ] Never use position/index for role assignment
- [ ] Identify info by absence of numdlb (it contains config files: CSV, HKT, SPBIN)
- [ ] Identify sky by numdlb model name pattern (contains "sky")
- [ ] Identify base as the first model folder (after excluding info/sky/textures)
- [ ] Run `repack_then_extract_folder_tree_is_correct` test
- [ ] Run the smallest affected semantic regression; use a full suite when requested.
      MSC-coupled changes still require the applicable MSC domain gates.
- [ ] Test with the real fhm2d binary at `E:\XB\解包\com\test\` if available

## Test Infrastructure

Key test constants:
- `TEST_DATA_ROOT = r"E:\XB\解包\com\test"` — real fhm2d test data
- `0x16F73C97_structure.json` — structure JSON for the test fhm2d
- `0x16F73C97.fhm2d` — original binary for comparison

Key tests:
- `repack_then_extract_folder_tree_is_correct` — repack from JSON, extract, verify tree names
- `repack_round_trip_data_integrity` — verify all files match by content after round-trip
