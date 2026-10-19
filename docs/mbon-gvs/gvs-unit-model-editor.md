# GVS character model editor

The Unit Model Editor (`/UnitModelEdit`) has a separate GVS session. It is not an EXVS2 unit-model session.

A GVS character-id row (`800etcetera/characteridtable`, 12-byte records) is exactly three archives:

| Column | Archive | Editor |
| --- | --- | --- |
| 0 | `002chara` | The only workspace. Model, param, and motion live in this one package. |
| 1 | `006effect` | Shown, never written by model, param, or motion saves. |
| 2 | `090sound` | Shown, never written by model, param, or motion saves. |

Known row when the extracted workspace is present: unit `1001001`, chara `7C45E54C`, effect `871E708B`, sound `BC0158D5`.

## What the first archive contains

Inspected package `tmp/gvs-ws/ws/002chara/001gundam_001gundam_001` (`sourceName` `7C45E54C`). The raw sample dump `tmp/mbon_gvs/gvs/samples` is not mounted here. Counts from that extracted package:

| Group | Members | Count |
| --- | --- | --- |
| Model | `numshb`, `numdlb`, `numatb`, `nusktb`, `nutexb` | 15 / 15 / 30 / 15 / 29 |
| Param | Field tables (`A9 B8 AB CD`) in the same package | 10 |
| Motion | `nuanmb` | 406 |
| Other | `jnttbl`, `nuhlpb`, `hkt`, `nudnbb`, MSC (`.bscex` / `.cscex` / `.dscex`), `shl`, non-field `.bin` | the rest |

Other members stay in the package. They are not reclassified into model, param, or motion.

## EXVS2 panels this session does not show

Checked against that `002chara` member list before enabling any of these:

| EXVS2 editor | In this GVS package? | GVS mode |
| --- | --- | --- |
| `_structure.json` model groups | No structure JSON. Models are archive members, not `models/<folder>` groups. | Absent |
| SHL `folder_index` editor | One `SHLL` file (`0526.shl`, version `0x64`, 18 records). The record layout matches EXVS2, but there is no structure-JSON folder order for `folder_index` to address. The file stays in the other group and is not rewritten by model, param, or motion saves. | Absent |
| Weapon-icon folders | No `weapon_icon` folder. Nutexb files are model textures. | Absent |
| Separate motion pack or param pack | `nuanmb` and the field tables are inside the same `002chara` archive. | Absent |

An EXVS2 unit opened with the existing folder / extract path still uses the EXVS2 structure, texture, and icon panels.

## Earlier extract layout

`E:\del\gundamv_All` split the same character-id row into separate folders after unpack:

| Archive | Old folder | Contents |
| --- | --- | --- |
| `7C45E54C` | `MODEL` | `numshb`, `numdlb`, `numatb`, `nusktb`, `nutexb`, plus helper and other bins |
| `7C45E54C` | `ANIME` | `nuanmb` from the motion folders |
| `7C45E54C` | `AMMO_HITBOX_INFO` | 9 param bins. `characterparam` is item index 3. Names stay numeric (`549.bin` …) |
| `871E708B` | `ALEO` | effect archive, not a model workspace |
| `BC0158D5` | `NUS3BANK` | sound archive, not a model workspace |

The editor keeps those three groups inside the first archive. It does not create MODEL, ANIME, or AMMO folders, and it does not write the effect or sound archive. Anim v1.2 end-frame edits patch the header (`unk2`, with the 60 fps timebase left in place) and leave track bytes unchanged, so a rotate-only clip does not gain Translate or Scale.
