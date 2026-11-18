# FHM2D structure checks before packing and deployment

`tools/check_fhm2d_structure.py` checks an extracted structure JSON or a packed
OB `.fhm2d` without changing either input. Python standard library only.
Exit status is 0 when all inputs pass, 1 when any input fails. `--json` returns
a machine-readable report with error codes and flat entry indices.

## Motion workflow

From the repository root, check the extracted target before `exvs2-json
add-motion`, its output after the command, and the actual archive after packing:

```powershell
rtk python tools/check_fhm2d_structure.py --motion "E:/XB/mod/003motion/001hito_033gndage_002gnage2_001_structure.json"
if ($LASTEXITCODE -ne 0) { throw "Motion structure check failed" }

# Run add-motion and the repository packer only after the preceding check passes.
# Check their output structure JSON too, before packing it.

rtk python tools/check_fhm2d_structure.py --motion "E:/OBHK0.3_v27/data/x64/mod/0xF315CA20.fhm2d"
if ($LASTEXITCODE -ne 0) { throw "Packed motion structure check failed" }
```

Prefer checking a staged packed archive before replacing a game mod file. The
same command can check the installed file again. Multiple paths are accepted.
For a saved structure JSON whose payloads live elsewhere, pass
`--asset-base <original JSON parent directory>`.

## Checks

| Error | Rejected condition |
|---|---|
| `FOLDER_COUNT` | Declared direct-child count differs from the hierarchy decoded from EndMarks |
| `ENDMARK_UNDERFLOW`, `UNCLOSED_FOLDER`, `INPUT` | Excess, missing, zero or invalid EndMark counts; malformed/truncated input |
| `ROOT`, `ENTRY_TYPE` | Missing/extra archive roots or unknown entry kinds |
| `MOTION_LAYOUT` | With `--motion`, the OB motion root has anything other than three Folder groups; a copied Item escaped to the root |
| `FILE_COUNT`, `DUPLICATE_FILE_INDEX` | JSON pool total or pool index identity is inconsistent |
| `FILE_INDEX` | An Item refers to a file absent from the pool |
| `PARSED_TREE` | The JSON flat and parsed trees differ in hierarchy, action/model IDs, kind or file reference |
| `MISSING_FILE`, `EMPTY_FILE` | A JSON payload path is missing or empty |

Shared Item references and sparse JSON file indices are supported. Packed input
checks the OB header, metadata DEFLATE stream, declared sizes, table bounds,
file-type totals, tree tags and references. It reads metadata only, with a
256 MiB metadata limit; it does not extract or rewrite the archive body.

After repacking changed assets, also extract to repository `tmp/` with
`fhm2d_tool extract --type motion --layout folder` and compare payload hashes **and
their tree references** with the source. The hierarchy check does not replace
this content check, skeleton/model compatibility checks, or an in-game run.

## AGE-2 regression, 2026-10-24

The failing `F315CA20` archive declared root/group counts of 3/418 but its
EndMarks put 28 copied Harute clips at the root, giving actual counts 31/390.
The UI-facing parsed tree still looked correct, so checking only that tree or
only the clip count missed the error. The game crashed while loading
animations before the player could enter phoenix mode.

Split the final original `EndMark(2)` into one close before the new Items and
one close after them. Do not merely change the counts to 31/390. The fixed
archive has counts 3/418 and retains every payload and hash. The checker rejects
the saved bad archive and passes the fixed source and installed archive.
Runtime recovery awaits an in-game retest.

Evidence, deployed fingerprint and rollback location:
[AGE-2 loading-crash session](agent-sessions/2026-10-24-age2-motion-load-crash.md).

Focused regression command:

```powershell
rtk python -m unittest discover -s tools -p check_fhm2d_structure_test.py
```
