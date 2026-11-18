# B8 research — stage placement and stage port

Status: exit checked. Stop. The GVS stage layout was not shown to match MBON.

Date: 2026-10-18.

Read: `docs/mbon-gvs/stage-port.md` and `schema::SCHEMAS` entry `stage_list` (`schema.rs`, archive `0xCE74091E`, columns in `STAGE_LIST`). The shipped port is `mbon_tool stage-port` (`src-tauri/src/mbon/stage_port/`). It reads MBON archives. `exvs_gvs` does not call it.

## Questions

### 1. Archive hash and container magics

The extracted list is `tmp/gvs-ws/ws/012list/stage_list/0000.bin`, 7809 bytes. `table.rs` defines the record-table header `magic, 0, file_size, 0, row_count, record_size, 0, 0` for magic `0xCEABB8A9`. This file matches that header: size word 7809, 70 rows, record size `0x34` at offset `0x14`.

`STAGE_LIST` names offset `0x04` `stage_archive`. Row bytes start after the `0x20` header and the `70 * 4` id table (`0x138`). The first row id is `0x023B1E7B` and the u32 at record offset `0x04` is `0xB143BBBA`. The 70 rows hold 69 distinct archive hashes. None of those hashes is a row in `src-tauri/crates/gvs/data/gvs_names.tsv`. `tmp/gvs-ws/ws` has no extracted stage archive (no `BA/` folder for `0xB143BBBA`, and no stage package directory).

Container magics inside a GVS stage (models, collision, spawn) were not read. No stage file was opened.

### 2. What `mbon_tool stage-port` accepts

`stage-port.md` sections 2.2 and 4: MBON `FHM `, NUD / `NDP3`, `NTP3`, `VCL `, `STGP`, `STPP`, `vssd`, plus object and placement text. The port writes Over Boost SSBH, nutexb, and Havok. Those MBON magics were not found in a GVS stage, because the GVS stage archive is not in the workspace. The shared `stage_list` hash `0xCE74091E` and the `0x34` row do not show that the stage package itself is NUD / NTP3.

### 3. Placement file

No GVS stage archive was opened, so no placement file was found. Placement editing does not start.

## Exit

- Decision: stop, layout differs. Do not build a port and do not move GVS bytes through NUD / NTP3. This is the section C style stop for a layout that was not present to compare. No composition-root command is added.
- Reuse: none. `mbon_tool stage-port` stays on the MBON side. `schema::stage_list` is not edited.
- Files to change: this note and `B8-implementation.md` only.
- Files that stay untouched: `exvs_gvs`, `exvs_mbon`, `src-tauri/src/mbon/stage_port/`, `schema.rs`.
- Invariants: `exvs_gvs` gains no MBON dependency. `exvs_mbon` gains no GVS dependency. GVS stage bytes are not passed to the NUD / NTP3 path.
- First test: none. There is no fixture stage in the workspace, and a test that expected an MBON magic would invent one.
