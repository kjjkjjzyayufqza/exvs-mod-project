# B4 research — motion authoring

Status: exit checked. Key edits are blocked. `write_motion_clip` is not modified.

Date: 2026-10-18.

Surface: `model_bundle::write_motion_clip`. Clip opened: `tmp/gvs-ws/ws/002chara/001gundam_001gundam_001/02/00/001hito_001gundam_001gundam_001_landlong_stk_gnd_fr.nuanmb`.

## What the shipped path already does

`write_motion_clip` reads with `read_anim`. When `major_version == 1` and `minor_version == 2` it calls `patch_v12_end_frame` and does not call `AnimData::to_anim`. `write_anim` is the other branch. It calls `to_anim`, then `omit_overridden_v12_channels` and `drop_unreferenced_v12_buffers` only when building a new v1.2 buffer. Existing v1.2 files never enter that branch.

`patch_v12_end_frame` copies twelve bytes: `unk1`, `final_frame_index`, `unk2`. When the on-disk `final_frame_index` is within `1.0e-3` of 60, it writes `unk1 = end_frame / 60`, leaves `final_frame_index` at 60, and writes `unk2 = end_frame`. Track buffers are not read.

Landlong parses as Anim v1.2 with `unk1 = 0.65`, `final_frame_index = 60`, `unk2 = 39`, 24 tracks, 76 buffers, 10846 bytes.

## Questions

### 1. Channel counts

On-disk property names from `Anim::V12` tracks, not the decoded `TransformFlags`:

| Fact | Count of 24 |
| --- | ---: |
| Omit `Translate` | 21 |
| Omit `Scale` | 23 |
| Omit `Rotate` | 0 |
| Include `CompensateScale` | 24 |
| Include `Visibility` | 24 |

Three tracks:

| Track | Name | Properties |
| --- | --- | --- |
| 0 | `ASHI_L` | `CompensateScale`, `Rotate`, `Visibility` |
| 3 | `BASE` | `CompensateScale`, `Rotate`, `Translate`, `Visibility` |
| 5 | `GBL_RT` | `CompensateScale`, `Rotate`, `Scale`, `Translate`, `Visibility` |

`ASHI_L` is rotate-only for the transform channels. `BASE` has Translate and no Scale. `GBL_RT` is the only Scale track.

### 2. Where `0x3409` and `0x4409` sit

They are the first u32 of a property buffer (`ssbh_data` `V12BufferData` magic), not a field of `TrackV1`. `TrackV1` stores a name, a `TrackTypeV1`, and properties (`name` + `buffer_index`).

- Track 0 `ASHI_L`, property `Rotate`: buffer length 288, magic `0x4409`, file offset 9488. The first 32 bytes of that buffer occur once.
- Track 3 `BASE`, property `Translate`: buffer length 244, magic `0x3409`, file offset 4696. That buffer occurs once.

Rotate magics in this clip: `0x4409` on 19 tracks, `0x4003` on 5 tracks. Translate: `0x3409` once, `0x3003` twice. Scale: `0x3003` once (`GBL_RT`). `CompensateScale` and `Visibility` use `0x1013` (6 bytes). Those short buffers are repeated, so a byte search is not a unique track.

### 3. Can one key be patched without `to_anim`?

No safe single-track patch was found.

`0x4409` and `0x3409` are residual buffers. Changing one key means decoding and re-encoding that residual stream. That is the `to_anim` encoder. This package does not call it for an existing v1.2 file.

`0x4003` is a constant `Vector4` after the magic (20 bytes total). `BASE`'s Rotate buffer is that form, but the same 20 bytes occur at file offsets 4560, 4616, and 4672. A content replace would touch more than one track. No relocation walker is added to pick one buffer index.

Visibility, `CompensateScale`, and compression-flag edits use the same buffers. They stay blocked with the key edit.

### 4. End frame shorter than the keys

Leave the keys. `patch_v12_end_frame` does not resample, clamp, or reject keys past `unk2`. A shorter end frame still uses that header-only path when the file is existing v1.2. This package does not change that choice.

### 5. v2 clips in this package

Every one of the 406 `.nuanmb` files is `MINA` 1.2. None is v2. The v2 branch of `write_motion_clip` is out of this package and is not edited.

## Exit

- Decision: key edits blocked. Do not build a key, visibility, CompensateScale, or compression edit. The header-only end-frame path stays. This is not a section C layout; the bytes are Anim v1.2 and the end-frame write already exists.
- Reuse: `model_bundle::write_motion_clip` and `patch_v12_end_frame`. Do not call `AnimData::to_anim` for an existing v1.2 file.
- Files to change: none under `src-tauri`. This note and `B4-implementation.md` only.
- Files that stay untouched: `model_bundle.rs` (including `patch_v12_end_frame` and `write_motion_clip`), `edit.rs`, Over Boost, MBON.
- Invariants: landlong identity at frame 39 stays 10846 bytes and does not gain Translate or Scale. `write_motion_clip` for existing v1.2 still does not call `to_anim`.
- First test: none. The existing `landlong_identity_rewrite_keeps_rotate_only_channels` and `v12_rotate_only_write_omits_overridden_translate_and_scale` stay the proof, and this package does not weaken them. No new test can edit a key, because that edit is blocked.
