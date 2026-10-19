# B6 research — structured editors for other members

Status: exit checked. Every row is blocked and replace-only. No field struct is added.

Date: 2026-10-18.

Package opened: `tmp/gvs-ws/ws/002chara/001gundam_001gundam_001` (`7C45E54C`). Effect unit `871E708B` and sound unit `BC0158D5` are not extracted. `006effect/chara_000common_000common_000common_001` and `090sound/090sound` are present and are not those units. `kinds::classify` is the only reader cited unless a row names another symbol.

Whole-file replace is already `model_bundle::replace_other_member`. It rejects model, param, and motion indexes. That function is not changed.

## B6a `SHLL` — blocked, replace-only

File: `0526.shl`, 592 bytes. `classify` is `GvsKind::Shell` (`SHLL`). Header u32s: magic `SHLL`, version `0x64`, word `0`, count `0x12` (18). `0x10 + 18 * 0x20 = 592`, which matches the file length and the header documented in Over Boost `src/format/shl.rs`. That writer is not in `exvs_gvs`.

The package has no `_structure.json`. Section C already lists an SHL `folder_index` editor tied to structure-JSON order as absent on purpose. No field is safe to edit. No struct is added.

## B6b `jnttbl` — blocked, replace-only

Fifteen files, magic `JNTT` (`GvsKind::JointTable`). On every file the u32 at offset 4 is 1, and the u32 at offset 8 satisfies `(file_len - 16) / that_u32 = 8`. Example: `00/00/0527.jnttbl`, 480 bytes, count word `0x3A` (58), `(480 - 16) / 58 = 8`.

`exvs_gvs` has no joint-table reader or writer. The 8-byte payload is not named by any function in this crate. A field struct would invent those names. Replace-only.

## B6c `nuhlpb` — view-only, blocked

B3 marked helper view-only. All 15 files are `BPLH` 1.1. Example: `04/0510.nuhlpb`, 2360 bytes. The other 14 are 88 bytes. `summarize` does not read `HlpbData`. No writer is added.

## B6d `nudnbb` — blocked, replace-only

`05/0525.nudnbb`, 72 bytes, type id `0x17`. Header is `HBSS`, type `ANYD`, version 1.1 (`01 00 01 00` at `0x14`). `SsbhFile::read` has no `ANYD` variant. No record size is declared. No struct.

## B6e Havok `.hkt` — blocked

`01/00/0542.hkt` (146876 bytes) and `01/01/0544.hkt` (24752 bytes). Bytes 4..8 are `TAG0`, which is all `kinds::classify` checks before it returns `GvsKind::Havok`. Both files then have an `SDKV` chunk whose ASCII is `20160100`.

`docs/havok-hkt-xml-conversion-analysis.md` section 3 names the chunk header. `exvs_gvs` does not parse those chunks. A record view is allowed only when that parser already exists. It does not. The writer stays blocked. No struct.

## B6f `RGDL` — blocked

`tmp/gvs-ws` is present. Two files, both magic `RGDL` at offset 0:

| File | Length | u32 at +4 | u32 at +8 | u32 at +0x0C | u32 at +0x10 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `01/00/0543.bin` | 4624 | `0x65` | 0 | `0x10` | 3 |
| `01/01/0545.bin` | 304 | `0x65` | 0 | 1 | 1 |

`classify` returns `Binary` (no `RGDL` arm). The count words do not yield one record size that fits both files without a guess. No writer, no struct.

## B6g `AF AC AC B4` — blocked

`0558.bin`, 68 bytes. First u32 is `0xB4ACACAF`. B5 owns this row. The Over Boost reader is `src/format/chrsysparam.rs`. It is not imported. No writer.

## B6h effect timeline — blocked, replace-only

`exvs_gvs` has no timeline struct. `classify` maps `EFXB` to `GvsKind::Effect`, and `extension_for` maps that to `efxbn`. The timeline parser is Over Boost `src/format/effect_folder.rs`. Unit `871E708B` is not in the workspace. The common effect package does contain `.efxbn` files (`00/0403.efxbn` starts with `EFXB`). They stay whole-file replace.

## B6i `nus3bank` — blocked

`BC0158D5` is not extracted. Clip count and codec were not read. They are not invented. `naming::nus3_name` reads one C string at offset `0x7D` and does not decode a clip. No codec writer exists in `exvs_gvs`. The internal clip editor stays blocked.

## Exit

- Decision: do not build a field editor. B6a is the section C case (no `_structure.json`). The other rows are blocked, replace-only, because the crate has no writer and the missing sizes or codecs were not read from a real parser.
- Reuse: `kinds::classify` and the existing `replace_other_member`. No new parser.
- Files to change: this note and `B6-implementation.md` only.
- Files that stay untouched: every Rust file, the frontend, Over Boost, and MBON.
- Invariants: no new struct, no guessed record layout, no Over Boost import, `replace_other_member` still rejects model, param, and motion.
- First test: none. A test that round-trips invented fields would fail the exit.
