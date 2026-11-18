# CLI consolidation

## Result

The registered CLI inventory is now **11 executables**, down from 22. Five groups
dispatch their existing implementations in process:

| Program | Commands |
| --- | --- |
| `fhm2d_tool.exe` | `extract`, `folder`, `tree` |
| `gvs_tool.exe` | Existing GVS archive/model/table commands plus `voice-port` |
| `mbon_tool.exe` | Existing MBON archive/model/table commands plus `stage-port` |
| `hkt_tool.exe` | `from-import`, `variants`, `simple`, `compress-compare`, `xml-to-obj`, `to-obj` |
| `asset_check.exe` | `hkt-preview`, `stage-textures`, `unit-model` |

The remaining executables are `exvs2_json.exe`, `ale_port.exe`,
`crc32_brute_seed.exe`, `force_stage_sample.exe`, `mscdec.exe` and `msclang.exe`.
The CRC32 tool searches `<base><suffix>` strings for a target CRC32, not an
original filename. Its suffix alphabet, length and timeout are configurable.

All executable targets now belong to the root app package. The PS4 archive
parsers remain in `crates/gvs/src/cli.rs` and `crates/mbon/src/cli.rs`; those
libraries do not import the OB application library. Their focused CLI parser
tests are now library tests. Old standalone Cargo targets are removed, and
helper implementations retain their source files and author notices.

## Documentation and callers

- Canonical inventory and examples: [CLI tools](../cli-tools.md).
- Updated command references across first-party Markdown, local notes, skills
  and Cursor rules. Source-module paths and data filenames retain their actual
  identities. Generated outputs, vendor code and other worktrees are excluded.
- Updated 25 local Python callers, including 36 argv lists. Executable paths
  and subcommands are separate argv entries. None of those game-asset pipelines
  was executed during this task.
- Portable packaging now builds and includes all five grouped programs plus
  the JSON CLI. The packaging script was updated but not run; no release build,
  upload or deployment was performed.
- Existing Debug copies of the 14 removed executable names and their matching
  PDB/dependency files were moved to `tmp/cli-consolidation/retired/`, with an
  inventory receipt. They were not deleted.

## Behavior and safety

The normal FHM2D extraction command retains required `--type` and `--layout`.
The positional `folder` compatibility command retains its old omitted-format
MSC default. Named tree inspection writes no extracted files.

Grouped HKT commands require explicit inputs; generation, XML export and
comparison commands also require output paths. The `to-obj` diagnostic retains
its per-input output naming. Missing arguments never select machine-specific
game/work folders. The two roundtrip checks
refuse existing work directories; their old recursive cleanup is removed.
The public command wrappers do not spawn removed executables.

All grouped executables inherit the default Tauri icon. No original game
assets, running game processes or unrelated source edits were changed.

## Verification

- `cargo check --lib --bins`: passed, no current-crate warnings. The first
  attempt identified crate-relative imports that needed updating after moving
  the PS4 CLI implementations into their libraries; those imports were fixed.
- Debug delivery build: all 11 CLI executables passed, using the existing shared
  target directory and `legacy-cli-tools` for the four remaining gated tools.
  Only existing third-party future-incompatibility notices were reported.
- `python scripts/check-cli-groups.py`: **PASS**. It verified five group roots,
  14 nested command help paths and their `help <command>` aliases, invalid and
  missing arguments, GVS/MBON provenance JSON, 25 Python caller syntax trees,
  1,154 Markdown/rule files with no removed executable invocations, and the
  default icon image bytes in every grouped executable. Existing scratch
  directory contents survived both roundtrip refusal checks unchanged.
- Semantic receipt: `tmp/cli-consolidation/smoke-63uxuvaa/receipt.json`.

The first scratch-refusal test used a missing input path, which made the unit
checker stop on its earlier read. The corrected test uses an existing small
scratch file and reaches the refusal without parsing or repacking game assets.
The same focused verifier then passed. No full suite or expensive native
conversion batch was run.
