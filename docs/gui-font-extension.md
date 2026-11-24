# GUI font packs and glyph extension

Over Boost draws UI text with three bitmap font packs under `009gui/font`.
The two text fonts only cover JIS X 0208. Simplified Chinese therefore draws
about a quarter of its characters as `*`, and Traditional Chinese draws a few.
This project can inspect those packs and draw missing characters into them
from an outline font, in each pack's own style. It does not change the game
executable.

| Pack | Name | em | Line | Glyphs (OB) | Atlas (OB) |
| --- | --- | --- | --- | --- | --- |
| `0x8A1C3423` | `ac_common` | 24 | 30 | 7084 | 4096 x 1288 BC7 |
| `0xA2BA960C` | `ac_tag` | 48 | 70 | 7084 | 4096 x 5328 BC7 |
| `0x4299E057` | `eu_head` | 100 | 121 | 229 (Latin) | 512 x 1496 BC7 |

`ac_common` and `ac_tag` hold the same code points. `eu_head` is Latin only
and is not extended.

## Pack format

A font pack has FHM2D structure type (`Magic`) 40 and three members:

- **BC7 atlas** (`.nutexb`, unswizzled, one mip, one layer). RGB is the fill
  grey (R = G = B); alpha is the outline, plus a soft drop shadow in `ac_tag`.
  The 0xB0-byte trailer stores:
  - `+0x00` the mip size;
  - `+0x84` width, `+0x88` height, `+0x90` format `0xE0`;
  - `+0xA4` data size, `+0xA8` `" XET"`.
- **Glyph table**, magic `NUF\0`.
  - **Header** (0x50 bytes):
    - `+0x04` i32 line height
    - `+0x08` u32 glyph count
    - `+0x0C` u8 ascent, `+0x0D` descent, `+0x0E` their sum, `+0x0F` em
    - `+0x10` 32-byte name, `+0x30` 28-byte style
    - `+0x4C` u32 name CRC32
  - **Page table** (`+0x50`): 256 i32 entries, one per high byte. Each entry
    is the page's first glyph index minus that glyph's low byte, or
    `0xF8000001` when no glyph has that high byte.
  - **Records** (from `+0x450`): 32 bytes each, sorted by code unit:

| Offset | Field |
| --- | --- |
| `0x00` | u32 atlas page (always 0) |
| `0x04` / `0x06` | u16 atlas x / y |
| `0x08` / `0x0A` | i16 bearing x / bearing y (baseline to top, up positive), 26.6 fixed point |
| `0x0C` | i16 advance, 26.6 fixed point |
| `0x0E` | 2 bytes, zero |
| `0x10` / `0x12` | i16 0 / i16 em x 64 (two OB glyphs differ) |
| `0x14` / `0x15` | u8 tile width / height |
| `0x16` | big-endian u16 code unit |
| `0x18` / `0x19` | u8 position in its page / page glyphs after it |
| `0x1A` | 6 bytes, identical in every record of a font |

- **Kerning table**, magic `KERN`: u32 count, then `{u16 left, u16 right, i32 value}`.

Each tile includes its own outline, its shadow and a one-texel empty border.
Tiles are packed with no gap. Only UTF-16 single code units can be indexed.

`format::nuf_font` parses and writes the glyph table. Rewriting all three OB
glyph tables, and the three atlases, gives byte-identical files
(`tests/gui_font_test.rs`, `ob_font_packs_round_trip_byte_for_byte`).

## Extension

`gui_font::extend_font_packs` (CLI `fhm2d_tool font-extend`, workspace tab
**GUI → Fonts**) reads a spec, then:

1. **Choose the code points.** The spec's sources are taken in order. A code
   point belongs to the first source whose charsets or text files list it.
   Characters in the spec's `exclude` string are dropped. Code points that a
   pack already has are never redrawn: an existing Japanese glyph stays as it
   is.
2. **Render each glyph.** Each missing glyph is drawn on a 4x supersampled
   grid with the source font's `wght` axis set:
   - **Fill:** the coverage itself, or, with `embolden`, the shape grown by
     that many texels.
   - **Outline:** the shape grown by `embolden + outlineRadius` texels, using
     a Euclidean distance transform.
   - **Shadow:** the outline coverage moved down by `offsetY`, blurred with
     `sigma` and scaled by `strength`. Alpha is the larger of outline and
     shadow.
   - **Grey:** the fill grey follows a per-baseline-row gradient. The tool
     measures it from the interior texels of the pack's own ideographs, so
     the `ac_tag` metallic band carries over and `ac_common` stays white.
   - **Metrics:** the advance is the source advance at the pack's em, and the
     outline is centred in it.
3. **Pack the new tiles.** New tiles go on shelves appended below the atlas,
   tallest first. The new block rows are encoded to BC7. Only the trailer's
   height and size fields change, so every original atlas byte stays in
   place.
4. **Merge the records.** New records go into the glyph table. Unread record
   fields are copied from the pack's most common record. The page table, page
   positions and count are recomputed, and kerning is not touched.
5. **Check before writing.** The rebuilt table is parsed again. Every new
   code point must be found, and its tile must lie inside the atlas.

The first run keeps the pack's atlas and glyph table as `<file>.orig`. Every
later run starts from those copies, so editing the spec and running again
replaces the earlier result instead of adding to it. A glyph the source font
lacks, an ideograph-free pack, or an atlas taller than 16384 stops the run
with an error.

### Spec

```json
{
  "version": 1,
  "fonts": [
    { "structure": "ac_common_structure.json",
      "style": { "pixelSize": 24.0, "baselineShift": -0.5, "weight": 840.0, "embolden": 0.0,
                 "outlineRadius": 1.2, "shadow": null } },
    { "structure": "ac_tag_structure.json",
      "style": { "pixelSize": 48.0, "baselineShift": 0.0, "weight": 900.0, "embolden": 0.5,
                 "outlineRadius": 2.0, "shadow": { "offsetY": 2.0, "sigma": 2.1, "strength": 0.69 } } }
  ],
  "exclude": "ˍ",
  "sources": [
    { "font": "source_fonts/SourceHanSansSC-VF.otf", "charsets": ["gb2312", "cjk-punctuation"],
      "textFiles": ["<simplified UI texts>.json"] },
    { "font": "source_fonts/SourceHanSansHC-VF.otf", "charsets": ["big5-common"],
      "textFiles": ["<traditional UI texts>.json"] }
  ]
}
```

- Relative paths resolve against the spec's folder.
- `textFiles` contribute every character of a text file. For a `.json` file,
  that means every character of every string value.
- Charsets:
  - `gb2312`: symbol rows 0xA1–0xA9 and both hanzi levels.
  - `big5-common`: symbols 0xA140–0xA3BF and the frequent hanzi 0xA440–0xC67E.
  - `cjk-punctuation`: Chinese running-text punctuation.
- Unassigned cells that decode to the Private Use Area are not characters, so
  they are skipped.

**Where the style values come from.** The values above were fitted against
each pack's own ideographs, using GB2312 level-1 characters that the OB fonts
already contain:

- `pixelSize`, `baselineShift`, `weight` and `embolden` make the median ink
  box and ink mass match.
- `outlineRadius` and `shadow` minimise the alpha error of a model fitted to
  the pack's own alpha.

`ac_tag` is heavier than Source Han Sans Heavy, hence `weight: 900` plus
`embolden: 0.5`.

With this spec, both text fonts go from 7084 to 11336 glyphs:

- `ac_common` atlas: 1288 to 2060 rows.
- `ac_tag` atlas: 5328 to 9480 rows.
- Debug build: about 20 s for both.

## Workspace layout

`FHM2D Init` extracts the three packs (route `gui.font`, prefix `009gui/font`)
into `<workspace>/009gui/font/<name>`, next to `<name>_structure.json`. The
atlas member takes its internal texture name, for example
`ac_common_merge.nutexb`. The spec and the source fonts sit in the same
folder (`font_extension.json`, `source_fonts/`).

Source Han Sans is under the SIL Open Font License. Source fonts and packs are
workspace files and never go into this repository.

The **GUI → Fonts** tab shows:

- each pack's metrics, glyph count (original → current), atlas size, and
  charset coverage;
- **Extend fonts**, which runs a spec whose path is remembered;
- **Repack table**, which writes one pack to the OB mod folder with the
  project packer.

## Commands

```powershell
.\target\debug\fhm2d_tool.exe font-inspect "<workspace>\009gui\font\ac_common_structure.json"
.\target\debug\fhm2d_tool.exe font-extend "<workspace>\009gui\font\font_extension.json"
.\target\debug\fhm2d_tool.exe pack "<workspace>\009gui\font\ac_common_structure.json" --output "<workspace>\009gui\font\ac_common.fhm2d"
```

Tests: `cargo test --test gui_font_test`. The synthetic tests always run.
With `EXVS2_OB_FONT_PACKS` (a folder of unextended extracts) and
`EXVS2_FONT_SOURCE` (an outline font) set, `-- --include-ignored` also runs:

- the OB byte round trips;
- an extension run on a temporary copy, which checks that every OB record
  and every original atlas byte survive two runs.
