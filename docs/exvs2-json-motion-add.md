# exvs2-json: add NUANMB clips to a motion pack

Status: implemented (2026-10-24).

The requested feature is motion import, not NUMATB material merging. Given loose
`.nuanmb` source files and explicit IDs, `add-motion` copies the clips into an
already extracted motion pack and updates `SubFileData`, `SubFileStructure`,
`SubFileParseStructure`, folder child counts, and `Fhm2dTotalCount` together.
It does not merge animation tracks or change clip bytes.

## Single-file action

```json
{
  "targetFolder": "E:/path/to/motion",
  "parentFolder": "0/0",
  "source": "E:/path/to/new_motion.nuanmb",
  "name": "new_motion",
  "actionId": "0x12345678"
}
```

`target` is an alias for `targetFolder`; `sourcePath` is an alias for `source`.
The target is the extracted pack root, with `motion_structure.json` beside it.
Paths in the request resolve against the process working directory.
`parentFolder` defaults to `0/0` and must already exist in the structure tree.
`name` defaults to the source filename without `.nuanmb`; explicit names also
omit the extension. `modelId` defaults to zero for a single-file action.

IDs are unsigned runtime numbers (JSON integers or `0x`-prefixed strings), not
raw LE byte strings. For example, action `0x12345678` is stored as
`unk1: "78563412"`. A single-file action stores its action ID on the Item.
No ID is guessed from filenames or source skeletons.

## Multi-model action bundle

```json
{
  "targetFolder": "E:/path/to/motion",
  "parentFolder": "0/0",
  "folderName": "new_bundle",
  "actionId": "0x12345678",
  "groupKind": 2,
  "clips": [
    { "source": "E:/clips/body.nuanmb", "modelId": "0x11223344" },
    { "source": "E:/clips/wing.nuanmb", "modelId": "0xAABBCCDD" }
  ]
}
```

Use `clips` instead of top-level `source`, `name`, or `modelId`. Every clip
requires `source` and `modelId`; each may specify its own `name`.
The folder stores the action ID in `unk1`; child Items store zero in `unk1`
and their model channel in `unk2`. `folderName` defaults to the next numeric
sibling folder. `groupKind` defaults to 2. Kind-2 bundles require distinct,
nonzero model IDs; kind-1 directional groups may use zero/repeated channels.
Caller-supplied model bindings are not checked against game models.

## Output and conflicts

From `src-tauri/`, using a debug build:

```powershell
cargo run --bin exvs2_json -- add-motion --request "../tmp/exvs2-json/motion-add/request.json" --dry-run --pretty
cargo run --bin exvs2_json -- add-motion --request "../tmp/exvs2-json/motion-add/request.json" --output "../tmp/exvs2-json/motion-add/merged" --pretty
```

- `--dry-run` validates inputs and reports planned paths without creating files.
- `--output` requires a new pack folder and a new sibling structure JSON. It
  copies the existing indexed asset pool too, so the result can be repacked
  independently. File URLs are updated to the output folder name.
- `--in-place` explicitly enables adding clips and replacing the target's
  structure JSON. Existing clips are never overwritten. Without `--output`,
  `--in-place`, or `--dry-run`, the command refuses to write.
- Existing file indices, shared Item references, link flags, metadata, and clip
  bytes are preserved. New pool indices start after the current maximum.
- Duplicate sibling action IDs, existing output files/folders, duplicate new
  filenames, invalid IDs/NUANMB files, missing inputs, and path traversal are
  rejected. All inputs are validated before any output is created.
- Files are created without overwriting existing files. The structure JSON is
  replaced atomically after copying succeeds. On write failure, newly copied
  files are removed; empty directories may remain.

The JSON report includes `filesAdded`, `totalFiles`, `structurePath`, the planned
or written source/destination pairs, file indices, runtime IDs, and stored LE
fields. This command updates the extracted pack only. Repacking and in-game
playback validation are separate steps. It does not modify MSC scripts.

## Required structure gate around add-motion and repacking

Run `python tools/check_fhm2d_structure.py --motion <structure.json>` on the
target before adding clips and on the resulting structure before repacking.
After packing, run the same command on the staged `.fhm2d`. Require exit status
0 before deployment. Use `--json` for batch reports. This independent checker
verifies EndMark balance, actual folder counts, flat/parsed tree agreement,
file-pool references and the OB motion root's three Folder groups.

The AGE-2 failure on 2026-10-24 demonstrated why clip existence and a correct
`SubFileParseStructure` are insufficient: an `EndMark(2)` put 28 copied clips
outside their motion group while its count still included them. A count-only
repair would leave the motion root invalid. See
[the checker workflow and regression](check-fhm2d-structure.md).
