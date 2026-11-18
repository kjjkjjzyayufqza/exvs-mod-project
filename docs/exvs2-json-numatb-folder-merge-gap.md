# exvs2-json gap: folder numatb merge

**Status:** recorded gap, not implemented (2026-10-24).

`exvs2-json` cannot take one JSON file and add the `.numatb` materials from a
source model folder into the `.numatb` files of a target model folder.

## Missing operation

The missing request is one JSON document that names both folders. The tool
would read the numatb files in the source folder and append those material
entries into the matching numatb files in the target folder. A unit model
folder normally carries two profiles, `__maya__.numatb` and `__nust__.numatb`.
Both profiles are part of the operation. The JSON is the whole instruction.
The caller does not open each numatb, edit entries by hand, or run a
unit-specific Rust example.

Shape the command must accept:

```json
{
  "targetFolder": "<model folder whose numatb files receive entries>",
  "sourceFolder": "<model folder whose numatb files supply entries>"
}
```

Duplicate material labels, texture path rewriting, shader parameter merging,
and which file names pair across the two folders are not decided here. Do not
invent those rules while the command is still missing.

## What the CLI does today

`InspectType` in `src-tauri/src/exvs2_json_cli/types.rs` has no `numatb` type.
`supports_lossless_edit` covers param tables, `jnttbl`, lists, and
`chrsysparam` only. `edit --request` therefore rejects a numatb merge JSON.

`inspect` can read `.nusktb`, `.numshb`, `.numdlb`, and `.nuanmb`. A
`.numdlb` inspect only reports the sibling `.numatb` file names. It does not
read or write material entries. See `docs/exvs2-json-cli.md`.

## Nearby code that is not this command

- `ssbh_data::matl_data::MatlData` can read and write one `.numatb` file from
  Rust. That is a library call, not a JSON folder merge.
- `src-tauri/examples/pack_body_px.rs` builds AGE-2 `body_px` materials from
  the hardcoded `body_normal` numatb paths. It is not a general target/source
  folder command.
- The MBON stage-port CLI can print one numatb as JSON (`MatlJson`). It does
  not merge two folders.

Do not route a "merge these two model folders' materials" request through
`edit`, through `numdlb` inspect, or through `pack_body_px`.
