# Command-line tools

All executable targets belong to `src-tauri/Cargo.toml`. The five grouped tools
dispatch in process; their old standalone executable targets are removed.
The GVS and MBON archive command implementations remain in their isolated libraries.
No PS4 format library imports the Over Boost application library.

Normal builds use Debug and the shared `src-tauri/target/` directory.

| Executable | Commands / purpose | Feature |
| --- | --- | --- |
| `fhm2d_tool.exe` | `extract`, `folder`, `tree`, `pack`, `texture-png`, `texture-from-png` (PNG -> `.nutexb` in a template texture's format and mip layout), `font-inspect`, `font-extend`, `story` (story pack: `validate` (with `--units <character_id_table.bin> --pack-dir <dir>...`: every unit's six packs exist), `lint`, `new`, `timeline`, `voice-build`, `pack`, `unpack`, `ids`, `pack-id`; `docs/story-mode/story-pack-format.md`; editor: the app's Story Editor page) | Default |
| `gvs_tool.exe` | GVS archive/model/table commands; `voice-port plan\|stage\|convert\|build\|deploy` | Default |
| `mbon_tool.exe` | MBON archive/model/table commands; `stage-port` inspection/conversion/registration commands (`stage-list-set-icon` points a stage list row at a stage select picture) | Default |
| `hkt_tool.exe` | `from-import`, `variants`, `simple`, `compress-compare`, `xml-to-obj`, `to-obj` | Default |
| `asset_check.exe` | `hkt-preview`, `stage-textures`, `unit-model` | Default |
| `exvs2_json.exe` | Structured asset inspection and supported JSON edits | Default |
| `ale_port.exe` | ALE effect conversion | Default |
| `crc32_brute_seed.exe` | Search suffix strings whose CRC32 matches an explicit target | `legacy-cli-tools` |
| `force_stage_sample.exe` | Force stage research sampling; `pure` also builds the AGE (PSP) map ports (PNG images, looping material animations) | `legacy-cli-tools` |
| `mscdec.exe` | MSC decompilation | `legacy-cli-tools` |
| `msclang.exe` | MSC compilation | `legacy-cli-tools` |

`app.exe` is the desktop application and is not a CLI.

## Build and examples

From `src-tauri/`:

```powershell
cargo build --bin fhm2d_tool --bin gvs_tool --bin mbon_tool --bin hkt_tool --bin asset_check

.\target\debug\fhm2d_tool.exe --help
.\target\debug\fhm2d_tool.exe extract "<source.fhm2d>" --output "..\tmp\extract\pack" --type motion --layout folder
.\target\debug\fhm2d_tool.exe folder "<source.fhm2d>" "..\tmp\extract\legacy" fhm2d_motion
.\target\debug\fhm2d_tool.exe tree "<source.fhm2d>"
.\target\debug\fhm2d_tool.exe pack "..\tmp\extract\pack_structure.json" --output "..\tmp\extract\repacked\out.fhm2d"
.\target\debug\fhm2d_tool.exe font-inspect "<workspace>\009gui\font\ac_common_structure.json"
.\target\debug\fhm2d_tool.exe font-extend "<workspace>\009gui\font\font_extension.json"

.\target\debug\gvs_tool.exe inspect "<archive.bin>"
.\target\debug\gvs_tool.exe voice-port --help
.\target\debug\mbon_tool.exe inspect "<archive.bin>"
.\target\debug\mbon_tool.exe stage-port --help

.\target\debug\hkt_tool.exe from-import "<input.fbx>" "..\tmp\collision\output.hkt"
.\target\debug\hkt_tool.exe variants "<input.numshb>" "..\tmp\collision\variants"
.\target\debug\hkt_tool.exe simple "<input.numshb>" "<template.xml>" "..\tmp\collision\simple"
.\target\debug\hkt_tool.exe compress-compare "<input.fbx>" "..\tmp\collision\compare"
.\target\debug\hkt_tool.exe xml-to-obj "<input.xml>" "..\tmp\collision\output.obj"
.\target\debug\hkt_tool.exe to-obj "<input.fbx>"

.\target\debug\asset_check.exe hkt-preview "<input.fbx>" 80
.\target\debug\asset_check.exe stage-textures "<source.fhm2d>" "..\tmp\checks\new-stage"
.\target\debug\asset_check.exe unit-model "<source.fhm2d>" "..\tmp\checks\new-unit"
```

No command with missing required arguments falls back to a hardcoded game path.
HKT generation and roundtrip checks require explicit output paths. The two
roundtrip checks refuse an existing work directory rather than recursively
clearing it. `hkt-preview` measures model-to-collision preview generation; its
input is a model file and its optional number is the hull face target.

`font-inspect` prints a font pack's glyph table, atlas size and charset coverage.
`font-extend` draws the characters a spec asks for into the GUI font packs.
See [GUI font packs and glyph extension](gui-font-extension.md).

`fhm2d_tool extract` is the normal agent unpack path and still requires explicit
`--type` and `--layout`. All persisted agent artifacts remain under repository
`tmp/`; see [FHM2D command details](fhm2d-extract-cli.md). The `folder` command
preserves the old positional format interface and its omitted-format MSC default.

Unit param tables are told by content, not by name or slot
(`format/unit_param_table.rs`): a param-bin table by its column hashes (each is
the CRC32 of the column name, so the typed tables' column pools name them; a
table is the one whose known columns cover at least 80 % of its columns), the
action table by its magic. `extract --type character_param` names each member
of a param pack that way (a member that is none of the nine unit tables becomes
`unknown_<slot>.bin`; two members holding the same table is an error), because
GVS units' packs hold the tables in another slot order than OB's (the GVS
Gafran's bulletparam came out as `chrsysparam.csyspm` by slot). `exvs2_json
inspect` detects a unit table by its columns before its path, refuses an
explicit `--type` its content contradicts (and names the right type), and shows
a GVS layout (columns that declare another value kind than OB's table, which
the typed OB reader refuses) with `--type param-table`: every column (hash,
OB's name where known, row offset, flags, kind) and every row read by the kind
the file declares. Any other param-bin table (for example the sound table
`charaseparamtable`, one row per unit id, one sound cue per column) also opens
as `param-table`.

## CRC32 suffix search

`crc32_brute_seed.exe` searches strings of the form `<base><suffix>`. Its suffix
alphabet is `0-9`, `a-z`, `A-Z` and `_`; `--length` fixes the suffix length and
`--target` supplies the unsigned decimal CRC32 value. `--timeout` limits elapsed
time, while zero means unlimited. It uses parallel search and reports matching
candidates. A matching string is a CRC32 preimage/collision candidate, not proof
of a resource's original name. Long suffixes create very large search spaces.

```powershell
cargo build --features legacy-cli-tools --bin crc32_brute_seed
.\target\debug\crc32_brute_seed.exe --help
```

Every grouped executable inherits the default Tauri app icon. Portable release
packaging includes all five groups plus the JSON CLI; normal development does
not run release packaging.
