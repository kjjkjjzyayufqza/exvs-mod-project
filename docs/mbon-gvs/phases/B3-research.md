# B3 research — model and texture authoring

Status: exit checked. Implementation may add only the new footer nutexb named below.

Date: 2026-10-18.

Surface: `exvs_gvs`. Package opened: `tmp/gvs-ws/ws/002chara/001gundam_001gundam_001` (source `7C45E54C`). `tmp/mbon_gvs/gvs/samples` is absent. No Over Boost or MBON crate is imported.

SSBH version words are the u16 pair `ssbh_view::version_of` reads at file offsets `0x14` and `0x16`. Every file of a given extension in this package had one version.

## Writer table

| Format | Example | Magic and version | Writer inside `exvs_gvs` | This package |
| --- | --- | --- | --- | --- |
| `nutexb` footer | `00/00/00/001gundam_001gundam_001_emi_diffuse.nutexb` | footer `46XT` / ` XET`, v1.2, format `0x04E5`, `unk2` 4 | `Nutexb::to_bytes`, `Nutexb::replace_from_rgba`, `Nutexb::replace_from_dds` | Build a new file. Identity holds on the files opened below. |
| `numshb` | `00/00/nusubf_001gundam_001gundam_001_body_normal__maya__.numshb` | `HSEM` 1.8 (15 files) | `edit::write_mesh` calls `MeshData::write` | View-only for new authoring. Identity failed. No OBJ import. |
| `numdlb` | `00/00/_001gundam_001gundam_001_body_normal.numdlb` | `LDOM` 1.7 (15 files) | Reader only: `ssbh_view::summarize` → `ModlData::read` | View-only. |
| `numatb` | `00/00/_nusubf_001gundam_001gundam_001_body_normal__nust__.numatb` | `LTAM` 1.5 (30 files) | Reader only: `MatlData::read` | View-only. |
| `nusktb` | `00/00/nusubf_001gundam_001gundam_001_body_normal__maya__.nusktb` | `LEKS` 1.0 (15 files) | Reader only: `SkelData::read` | View-only. |
| `nuhlpb` | `04/0510.nuhlpb` | `BPLH` 1.1 (15 files) | No `HlpbData` call. `summarize` returns `SsbhSummary::Other` plus `version_of` | View-only. |
| `nudnbb` | `05/0525.nudnbb` | `ANYD` 1.1 (72 bytes) | No reader. `SsbhFile::read` rejects magic `ANYD` | View-only. |

Over Boost modules under `src-tauri/src` also write meshes. They are not imported. A writer that existed only there would stop the format. `numshb` does not depend on that import: `edit.rs` already calls `ssbh_data`.

## Questions

### 1. Versions in `7C45E54C`

Counted from the extracted package, one version word per extension:

| Extension | Count | Version word |
| --- | ---: | --- |
| `numshb` | 15 | 1.8 |
| `numdlb` | 15 | 1.7 |
| `numatb` | 30 | 1.5 |
| `nusktb` | 15 | 1.0 |
| `nuhlpb` | 15 | 1.1 |
| `nudnbb` | 1 | 1.1 |

Footer nutexb, from `Nutexb::parse` and the footer words:

- 27 files are v1.2 with `unk2` 4 and swizzle 0. Formats present: `0x0180` BC4 (8), `0x0400` RGBA8 (2), `0x04A0` BC3 (4), `0x04E0` BC7 (4), `0x04E5` BC7 sRGB (9). Example: `emi_diffuse`, 87584 bytes. `Nutexb::to_bytes` returned the same bytes.
- 1 file is v1.1: `00/00/00/barispecular00_cubemap.nutexb`, 2099468 bytes, 6 layers, swizzle 0, format `0x04E5`. `to_bytes` returned the same bytes.
- `00/13/01/0026.nutexb` (1048776 bytes) is not a footer nutexb. It starts `HBSS` and the type word at `0x10` is ` XET` with version 1.0. `kinds::classify` returns `GvsKind::Ssbh`. `Nutexb::parse` returns `missing nutexb 46XT / XET footer`. No writer is added for it.

### 2 and 3. Writer versus Over Boost

Named in the table. Formats with no call to a write function in this crate stay view-only. Adding `ModlData::write`, `MatlData::write`, `SkelData::write`, or `HlpbData::write` would be a new writer. A throwaway read of `HlpbData` on `04/0510.nuhlpb` round-tripped that one 2360-byte file; the other 14 helpers are 88 bytes and were not written back. That probe is not a crate writer, and this package does not add the call.

`MeshData::write` on `00/07/nusubf_001gundam_001gundam_001_wep_napalm00__maya__.numshb` stayed 9752 bytes and was not equal to the input. The body mesh stayed 2380240 bytes and was not equal. Identity is not proven, so no mesh writer is added.

### 4. Attributes the viewer keeps

`ssbh_view::viewer_meshes` copies the first `positions` stream as xyz, the first `normals` stream as xyz, the first `texture_coordinates` stream as uv, and `vertex_indices`. It also keeps the material label and one texture name. It does not copy binormals, tangents, color sets, further UV sets, or `bone_influences`. `meshes_to_obj` writes `v`, optional `vt` / `vn`, and `f` only.

Opened objects:

- Napalm, one object `SHAPE_ROOT`: `Position0`, `Normal0`, `Binormal0`, `Binormal1`, `Tangent0`, `Tangent1`, `TextureCoordinate0`, `HalfFloat2_0`, `colorSet1`, one bone influence.
- Body, three objects, all skinned. One attribute set matches napalm. The other drops `HalfFloat2_0` and still has `colorSet1` plus both binormal and tangent streams.

Those objects are not legal as position-only meshes. OBJ import stays blocked. This note does not claim the two files are every mesh in the package.

### 5. New nutexb

`nutexb::format_for` encodes `Rgba8` (`0x0400` / `0x0405`), `Bgra8` (`0x0450` / `0x0455`), `Bc1` (`0x0480` / `0x0485`), `Bc2` (`0x0490` / `0x0495`), `Bc3` (`0x04A0` / `0x04A5`), `Bc4` (`0x0180`), `Bc5` (`0x0280`), `Bc6h` (`0x04D7`), and `Bc7` (`0x04E0` / `0x04E5`). `PixelLayout::Argb8` is not encoded. `replace_from_rgba` returns that error. It does not pick another layout.

`package::add_file` takes `type_id: Option<u32>`. `kinds::type_for_extension("nutexb")` is `0x0B`, and `extension_for_type(0x0B)` is `nutexb`. Passing `Some(0x0B)` is enough to store the bytes. No command file is edited here; another agent owns `commands.rs` and the frontend.

## Exit

- Decision: build `Nutexb::new_from_rgba` only. Mesh, model, material, skeleton, helper, and dynamics stay view-only. `0026.nutexb` stays unparsed. OBJ import is not in this package.
- Reuse: `Nutexb::replace_from_rgba`, `Nutexb::to_bytes`, `kinds::classify`, `package::add_file` with type id `0x0B`, `package::build_package_bytes`. No new parser.
- Files to change: `src-tauri/crates/gvs/src/nutexb.rs`, this note, `B3-implementation.md`.
- Files that stay untouched: `model_bundle.rs`, `edit.rs`, `ssbh_view.rs`, `package.rs`, `lib.rs`, `commands.rs`, `gvs_tool.rs`, `schema.rs`, the frontend, Over Boost, and MBON.
- Invariants: no Over Boost or MBON import in `exvs_gvs`. An existing footer nutexb still round-trips through `to_bytes`. `new_from_rgba` does not emit the `HBSS` / ` XET` container. No numshb writer is added.
- First test: `new_rgba8_classifies_as_nutexb_and_survives_a_package` in `nutexb.rs`. Command: `cargo test -p exvs_gvs --offline --lib` from `src-tauri`.
