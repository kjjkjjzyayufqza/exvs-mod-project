# Data mining project

Goal: find content the games ship but never present: cut or reserved units,
bosses and NPCs, moves that no script plays, test and debug leftovers, and
data that was registered before it was used. Research only; nothing here is
a mod.

| Title | Findings | Status |
|---|---|---|
| EXVS2 (VS2), Cross Boost (XB), Over Boost v27 (OB) | [exvs2-vs2-xb-ob.md](exvs2-vs2-xb-ob.md) | data and native passes done |
| Gundam Versus (PS4) | [gvs.md](gvs.md) | id table, debug strings, missions |
| Maxi Boost ON (PS4) | [mbon.md](mbon.md) | unit table, debug menu, motion usage |
| Maxi Boost (arcade) | [mb.md](mb.md) | test menu, movie table |
| EXVS Force (PS Vita) | [force.md](force.md) | debug / test inventory, dictionaries |

Native (IDA) pass: [PLAN.md](PLAN.md) (work packages, order, status).

Revisions later than OB are out of scope (project policy, `README.md`):
their local copies are not read and nothing sourced from them is recorded.

## Where the data lives

- **Game files.** Each title's install or dump location on this machine is
  listed in `D:\exvs_research\paths.json` (local, not committed). It was
  rebuilt from earlier agent sessions and the project memory.
- **Outputs.** Everything the tools extract or derive goes to
  `D:\exvs_research\` (local, not committed), one folder per title:
  `vs2\ xb\ ob\ gvs\ mbon\ mb\ force\` and `_shared\` for cross-title
  tables. `D:\exvs_research\README.md` describes each file. Only results
  worth keeping are written; analysis runs in memory and no pack is
  unpacked to disk.
- **This folder** holds the findings and method notes. Game material (packs,
  dumps, string tables, IDA listings) never enters the repository.

## Tools (`tools/datamine/`)

All tools read packs in memory, take every path as an argument and finish in
under a minute per version (8 processes).

| Tool | Reads | Writes |
|---|---|---|
| `fhm2d_reader.py` | one OB-family FHM2D pack: member table, authoring-path pool, tree (folder path + `unk1` hash per entry), member payloads on demand | — (library) |
| `pack_inventory.py` | every pack of a `dplcache_release` folder (metadata only) | `pack_inventory.json`; `--paths-tsv` also writes the authoring paths |
| `unit_registry.py` | each version's id table, roster, pack inventory, the VS2 authoring paths and `src/assets/fhm2d-name-map.generated.json` | `_shared/unit_registry.json`, `_shared/unit_registry_summary.json` |
| `motion_usage.py` | every motion pack used by an id-table row; every MSC, param and plain-data pack, extra folders (AI scripts) and the executable | `<ver>/motion_usage.json` |
| `id_references.py` | every plain-data pack, extra folders and the executable | `<ver>/id_references.json` |
| `ntxl_text.py` | NTXL localized-text tables (decrypts them as `Ntxl_DecryptInPlace` does) | key -> text JSON; decoded text stays under `D:\exvs_research\` |
| `mbon_motion_usage.py` | MBON: the unit asset table embedded in the decrypted eboot, every unit's motion, param and main-script archive (`CUSA15006/archives`) | `mbon/motion_usage.json` |

The id table and roster are inspected with the repo CLIs first:

```powershell
# per version: <ver> = vs2 | xb | ob, <dpl> = that version's dplcache_release
fhm2d_tool extract "<dpl>\0x036B9E67.fhm2d" -o D:\exvs_research\<ver>\lists\character_id_table -t list -l flat
fhm2d_tool extract "<dpl>\0xDFD38C70.fhm2d" -o D:\exvs_research\<ver>\lists\character_list -t list -l folder
exvs2_json inspect D:\exvs_research\<ver>\lists\character_id_table\0.bin --pretty > D:\exvs_research\<ver>\lists\character_id_table.json
exvs2_json inspect D:\exvs_research\<ver>\lists\character_list\0\0.bin --type param-table > D:\exvs_research\<ver>\lists\character_list.json

python tools\datamine\pack_inventory.py --dplcache <dpl> --output D:\exvs_research\<ver>\pack_inventory.json [--paths-tsv D:\exvs_research\vs2\authoring_paths.tsv]
python tools\datamine\unit_registry.py --root D:\exvs_research --name-map src\assets\fhm2d-name-map.generated.json
python tools\datamine\motion_usage.py --version <ver> --root D:\exvs_research --dplcache <dpl> --exe <exe> --extra-dir <game>\data\x64\050ai --output D:\exvs_research\<ver>\motion_usage.json
python tools\datamine\id_references.py --version <ver> --root D:\exvs_research --dplcache <dpl> --exe <exe> --name-map src\assets\fhm2d-name-map.generated.json --extra-dir <game>\data\x64\050ai --output D:\exvs_research\<ver>\id_references.json

# MBON (the eboot must be the decrypted ELF; its asset table sits at file offset 0xF10E60)
python tools\datamine\mbon_motion_usage.py --archives <CUSA15006>\archives --eboot <mbon_eboot.elf> --output D:\exvs_research\mbon\motion_usage.json
```

## Method notes

- **Ids.** A unit id is `series * 1_000_000 + unit * 1_000 + form`, the same
  digits as its codename (`001gundam_001gundam_001` = 1001001). Ranges:
  `5xx` assists and strikers, `6xx` bosses, `7xx` mobs, `999` test and
  placeholder slots. Navigator codenames reuse the digit pattern but are not
  unit ids, so GUI and navigator paths are not read as units.
- **Motion hashes.** A motion is addressed by the `unk1` of its FHM2D tree
  entry (an Item, or a hashed Folder for a clip with part tracks). MSC
  bytecode stores the hash big endian, param tables little endian
  (`motion_usage.py` docstring). The method was checked on RX-78-2: all 296
  hashes of its motion pack occur in its own MSC.
- **Authoring paths.** Original VS2 packs keep the build machine's source path
  of every member after the structure tree (`fhm2d.rs`, `parse_ob_fhm2d`).
  XB and OB packs do not, so OB codenames come from AI script file names and
  the name map.
- **Evidence.** Every finding is static (E1): presence, absence, or a literal
  match. "Not referenced" can miss a hash built at run time. Claims about what
  happens in game need an in-game check (E3) before they are written as
  behaviour.
- **Readings.** Unit names next to codenames are readings of the codename,
  not text from the game.

## Extending

Add a title by writing its findings page here and its outputs under
`D:\exvs_research\<title>\`; add a tool to `tools/datamine/` only when the
repo CLIs cannot already read the format (extend the CLI first if a reader
exists without a CLI).
