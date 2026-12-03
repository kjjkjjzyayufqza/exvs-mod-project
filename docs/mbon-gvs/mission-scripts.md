# GVS mission scripts and additive archive loading

**Date:** 2026-10-19
**Scope:** PS4 Gundam Versus (CUSA08379), game folder `E:\shadps4\PKG\GundamV`,
IDA database `E:\shadps4\PKG\GundamV\eboot.elf.i64` (load base 0).
**Status:** research only. Nothing in this note has been tested in game.
Evidence grades follow
[`msc-evidence-grade-and-ingame-audit-protocol`](../msc-research/msc-evidence-grade-and-ingame-audit-protocol.md):
**E1** one source (data statistics or one file read), **E2** two sources
(native code read in IDA, or two independent data sources), **E3** in game.

Related: [README](README.md) (GVS workspace),
[OB Triad mission architecture](../mission-research/exvs2-ob-triad-mission-architecture.md)
(the OB mission script profile, the CRC prefix-state model, the round-trip
guard), [MSC binary format](../msc-binary-format-spec.md).

---

## 1. Summary

1. **Every GVS mission script can be extracted and repacked today.**
   `051mission/sceneidtable` (`A073DA71`) maps 351 scene keys to script
   package hashes. 296 rows point at an archive that exists (295 distinct
   packages). Each package holds exactly one MSC file, and `gvs_tool
   extract` / `verify` handle it with the generic GVS package codec (E1).
2. **GVS mission scripts use the OB mission script profile.** The header
   word at `0x08` is `0x000002FD` in all 295 files, the value OB `.mismsexc`
   files carry (E1).
3. **270 of the 295 scripts survive decompile -> compile byte for byte** with
   the in-process MSC toolchain (`ScriptProfile::Mission`). The other 25 are
   refused by `mission_round_trip_status` (E1, corpus test
   `gvs_mission_scripts_round_trip_byte_for_byte`).
4. **The GVS Triad tab has a Mission scripts view.** An MSC member whose
   header word at `0x08` is `0x2FD` is extracted as `.mismsexc`. `compile_msc`
   refuses to overwrite a `.mismsexc` that does not round-trip. Re-extract a
   package that was unpacked before this change; the old member is still
   named `.mscsb`.
5. **The game builds one fixed path per archive and has no mod lookup.**
   `sub_515A70` is the only code that forms `/app0/archives/XX/HASH.bin` and
   the only code that opens it, with one `sceFiosFHOpenSync` call. The eboot
   registers no Fios2 overlay (E2).
6. **The eboot can be patched for additive modding.** `eboot.bin` is a SELF
   whose segments are neither encrypted nor compressed. The 280-byte path
   building block in `sub_515A70` can be rewritten in place so the loader
   opens `/app0/mod/XX/HASH.bin` first and falls back to the stock
   path (`GundamV\mod\XX\HASH.bin` on the host). Design in
   section 9. Not built or tested yet (E0 for the behaviour).

---

## 2. `sceneidtable` (`A073DA71`)

Record table (`A9 B8 AB CE`), 351 rows, 16-byte records, string pool at
`0x1B8C`, file size `0x4766` (E1).

| Offset | Meaning | Evidence |
| --- | --- | --- |
| row id | scene key | |
| `+00` | copy of the row id | 351/351 (E1) |
| `+04` | mission script package hash (`archives/XX/HASH.bin`) | 296/351 point at an existing archive; no other word does (E1) |
| `+08` | offset of the obfuscated scene text id, e.g. `TXTID_MIS_001TRIALBATTLE_R010_005` | decodes with `obf.rs` for every row (E1) |
| `+0C` | always 0 | 351/351 (E1) |

The GVS table schema `scene_id_table` already declares `+08` as text.

### 2.1 Scene families

Grouped by the text id prefix. "Present" means the script archive exists in
the game folder.

| Text id prefix | Rows | Present |
| --- | ---: | ---: |
| `000ULTIMATEBATTLE` | 54 | 54 |
| `001MM` | 9 | 9 |
| `200STANDBY_BATTLE` | 1 | 1 |
| `300STANDARD_BATTLE` | 1 | 1 |
| `400BATTLE_ROYAL_BATTLE` | 1 | 1 |
| `500BOSS_HUNTER_BATTLE` | 17 | 17 |
| `501BOSS_HUNTER_PLAYABLE` | 1 | 1 |
| `600STANDARD` | 8 | 8 |
| `601HOLD` | 6 | 6 |
| `700ATTACKBONUS_BATTLE` | 5 | 5 |
| `701DESTROYCOUNTER_BATTLE` | 5 | 5 |
| `702BOSSRUSHMODE` | 7 | 7 |
| `703EXHIBITION` | 26 | 26 |
| `800OG` | 2 | 2 |
| `MIS_001TRIALBATTLE` (routes `R001`..`R012`) | 167 | 136 |
| `MIS_002TUTORIAL` | 17 | 17 |
| `900DEVELOP1ON` | 3 | 0 |
| `900DEVELOPSIMPLE` | 1 | 0 |
| `900DEVELOPWAVE_TEST` | 20 | 0 |
| **Total** | **351** | **296** |

The 55 missing archives are the trial routes `R011` (13 rows) and `R012`
(18 rows) and the 24 development scenes. The installed DLC
(`E:\shadps4\PKG_DLC\CUSA08379`, 29 packages) holds only 1 MiB entitlement
packages (`.pkg`, `.dat`, `.info`, `.sfo`, `.png`) and no archives, so these
scripts are not on this machine (E1).

Two scene keys share one package: `51D2B904` and `B9F4A800` both point at
`425BFF0C` (`TXTID_000ULTIMATEBATTLE_0`).

### 2.2 Package names

The script package hash follows the OB script package rule
(CRC-32 register preloaded with state `0xAA71E366`, upper-case name, final
`XOR 0xFFFFFFFF`; see the OB note, section 5.2). The name is the text id
without `TXTID_` and without a following `MIS_`:

| Text id | Package name | Hash |
| --- | --- | --- |
| `TXTID_MIS_001TRIALBATTLE_R010_005` | `001trialbattle_r010_005` | `DF7FA4EE` |
| `TXTID_500BOSS_HUNTER_BATTLE_16` | `500boss_hunter_battle_16` | `01A07E73` |

340 of 351 rows match (165 after removing `TXTID_`, 175 after removing
`TXTID_MIS_`) (E1). The 11 that do not match are the 9 present scripts of
trial route `R002` (`R002_001` .. `R002_009`) and the missing
`900DEVELOP1ON2` / `900DEVELOP1ON3`; their package names are unknown.

Scene keys are not in the OB scene-key family (`0x7B60F97C`): 0 of 351 match
with these names.

The GVS name table (`gvs_names.tsv`) names only one script package,
`051mission/300standard_battle_00` (`7B74A7BE`). A name derived from the text
id should be used only when its hash matches the package hash.

---

## 3. Script files

| Property | Value | Evidence |
| --- | --- | --- |
| Members per package | 1, type id 0, MSC magic `B2 AC BC BA E6 90 32 01` | 296/296 (E1) |
| Header `0x08` | `0x000002FD` (OB mission profile) | 295/295 distinct files (E1) |
| Header `0x1C` (`globalCount`) | 7, 12, 13, 17, 18, 19, 20, 21, 22, 25 (21 in 143 files, 17 in 91) | E1 |
| File size | 2816 .. 38096 bytes | E1 |
| Package rebuild | `gvs_tool verify` on `DF7FA4EE`: rebuilt SHA-256 equals the source | E1 (one package) |

`gvs_tool extract` names the member `0000.mscsb` because
`kinds::extension_for` names every MSC file `mscsb` (unit packs get
`0.bscex` / `1.cscex` / `2.dscex` from `naming.rs` instead).

---

## 4. Decompile / compile round trip

`src-tauri/tests/msc_mission_profile_test.rs`,
`gvs_mission_scripts_round_trip_byte_for_byte`, over the corpus in
`tmp/gvs-mission/missionscript/` (gitignored):

* **270 / 295** byte-identical (`MissionRoundTripStatus::Identical`).
* **25** refused (`Diverged`). The divergence offset is header `0x10`
  (`entriesOffset`, i.e. the rebuilt bytecode has a different length) in 23
  files, header `0x14` (`entryPoint`) in `800og_002playgo`, and byte `0x27F`
  inside the bytecode in `800og_001select`.

| Family | Refused |
| --- | --- |
| `001mm_*` | all 9 (`uc0079_001s_01..04`, `uc0079_011s_01`, `uc0080_001s_01..04`) |
| `500boss_hunter_battle_*` | `06`, `07`, `08`, `09`, `10`, `14`, `15`, `16` |
| `000ultimatebattle_*` | `0`, `1`, `2`, `3`, `4` |
| `800og_*` | `001select`, `002playgo` |
| `001trialbattle_*` | `r010_002` |

The cause was not diagnosed. It is the same kind of C reconstruction gap as
OB `000triad_battle_f013_001`. Until it is fixed, edits to these 25 scripts
must be refused, which is what the guard does.

---

## 5. What the toolchain already provides

| Step | Status |
| --- | --- |
| Find the script of a scene | `sceneidtable` `+04` (table editor shows it today) |
| Extract / repack the package | `gvs_tool extract` / `repack --mod-root`, GVS workspace "Repack changes" |
| Decompile | `decompile_msc` (in-process; the profile is read from the header) |
| Compile | `compile_msc`, profile chosen from the **output extension** |
| Guard | `msc_toolchain::mission_round_trip_status` |
| Briefings | GVS Triad tab, `outmission` BSFO editor |

## 6. Workspace wiring

1. **Member extension.** `extension_for` in `src-tauri/crates/gvs/src/kinds.rs`
   names an MSC member `.mismsexc` when header `0x08` is `0x2FD`, and
   `.mscsb` otherwise. The manifest type id, not the name, drives the
   rebuild. `mscWorkspaceUtils.ts` treats a folder as mission mode only when
   it contains `.mismsexc`.
2. **Compile profile.** `compile_msc` still picks the profile from the output
   extension, so a `.mismsexc` output uses `ScriptProfile::Mission`.
3. **Entry point.** The Triad tab (`GvsTriadTab.tsx`) has a Mission scripts
   view (`GvsMissionScripts.tsx`). It lists `sceneidtable` rows, extracts the
   package on open, and shows `MscWorkspaceView`. Repack writes
   `<mod>/archives/XX/HASH.bin`. The unit MSC tab is unchanged.
4. **Names.** Folder names still come from `gvs_names.tsv`. Do not regenerate
   that table (`tools/build_ps4_name_tables.py` depends on archive catalogs
   that are not kept). The row label in the script list is the decoded text
   id from `sceneidtable`.
5. **Write gate.** `compile_msc` reads an existing `.mismsexc` output and
   refuses the overwrite unless `mission_round_trip_status` is `Identical`.
   A path that does not exist yet is compiled normally.

---

## 7. How the eboot loads archives

### 7.1 Binaries

| File | Size | SHA-256 prefix | Kind |
| --- | ---: | --- | --- |
| `eboot.bin` | 80389050 | `80a13b8bf88df697` | SELF, magic `0x1D3D154F`, 10 entries |
| `eboot.elf` | 80265594 | `4fa7fc1b21630e25` | ELF `ET_SCE_DYNEXEC` (`0xFE10`), x86-64, 11 program headers |

All 10 SELF entries have `encrypted = 0` and `compressed = 0`. Entry 1 holds
program header 0 (the RX segment: code and read-only data, vaddr `0`, size
`0x445B0B4`) at SELF offset `0x22BD0`, byte-identical to `eboot.elf` file
offset `0x4000` (E1). A text address `V` is therefore at:

* `eboot.elf` file offset `0x4000 + V`;
* `eboot.bin` file offset `0x22BD0 + V`.

### 7.2 The loader `sub_515A70` (E2, IDA + disassembly)

1. Reads the archive hash from the request record
   (`*(u32 *)(base + 0x70 * index + 0x1A0)`).
2. Copies the 32-byte template `/app0/archives/__/________.bin` from
   `0x40F3150` to `rsp+0x2E0` with one `vmovups ymm0`.
3. Fills the hex digits from `"0123456789ABCDEF"` at `0x40F3100`: template
   bytes 15–16 get the top byte of the hash (the bucket folder), bytes
   18–25 the eight digits of the hash. Upper case, as the workspace writes.
4. `sceFiosFHOpenSync(&attr /* rsp+0xC0 */, &fh /* rsp+0xBC, preset 0 */,
   path /* rsp+0x2E0 */, NULL)` at `0x515CC1`. The return value is not
   checked.
5. `sceFiosFHReadSync` of the 0x20-byte archive header; the u64 at header
   `+0x10` gives the table-of-contents end. The table is read, then each
   member with `sceFiosFHSeek(fh, tocEnd + offset)` + `sceFiosFHReadSync`.
   `sceFiosFHCloseSync` at the end.

There is no external size or digest table: an archive of any size is read
from its own header, so a modded archive does not need a matching entry
anywhere else (E2).

The template (`0x40F3150`) and the hex table (`0x40F3100`) each have exactly
one reference, both in `sub_515A70` (`0x515BCC`, `0x515BBF`). No other code
builds an archive path (E2).

`sceFiosFHOpenSync` has four other callers, all generic file helpers that
receive a path: `sub_50E600`, `sub_53B590`, `sub_B18BC0` (read stream) and
`sub_B18E50` (open flags `8 * (a5 & 2) + 10`, i.e. a writable stream). They
do not touch `archives/`.

### 7.3 Fios2 and module imports

`libSceFios2.prx`, `libc.prx` and `libSceNpToolkit2.prx` ship in
`sce_module`, so Fios2 runs as the game's own module. Imported Fios2 calls:
FH open / read / pread / pwrite / seek / tell / close / get size, DH open /
read / close, file and directory exists / create / delete / stat,
`sceFiosIOFilterAdd` (called in `sub_515400`), `sceFiosIOFilterCache`,
`sceFiosInitialize` (called in `sub_50E6C0`), `sceFiosTerminate`, op wait /
delete. **No `sceFiosOverlay*` and no archive / dearchiver mount** is
imported (E1, PLT relocations resolved through shadPS4's NID table).

`sceKernelDlsym` and `sceKernelLoadStartModule` are imported but have no
callers.

---

## 8. Ways to get a priority mod folder

| Option | What changes | Additive? | Assessment |
| --- | --- | --- | --- |
| A. Patch the loader in place (section 9) | 280 bytes inside `sub_515A70` | Yes: mod file first, stock file when absent | Recommended. No new imports, no layout change, stock behaviour when `mod\` is empty |
| B. Fios2 overlay | Call `sceFiosOverlayAdd(lower=/app0/archives, upper=/app0/mod/archives)` after `sceFiosInitialize`, obtained through `sceKernelLoadStartModule` + `sceKernelDlsym` | Yes, for every Fios op | Not chosen: needs a code cave, depends on how an already loaded module and `Dlsym` resolve, and the overlay structure layout is unverified |
| C. Edit the template string | One string | No: every archive would load from the new folder | Rejected |
| D. Emulator overlay | None in the game | Yes | shadPS4 already maps a sibling `<game>-mods` folder over `/app0`. Not pursued here: kjjkjjzyayufqza wants the game itself to do it |

## 9. Loader patch design (option A)

**Replace** `0x515BAE`–`0x515CC6` (280 bytes: hash load, template copy, 10
byte stores, attribute setup, the open call) with code that has the same
effects plus a fallback:

1. `eax = [rsp+0x270]`; copy the template to `rsp+0x2E0`; `[rsp+0xBC] = 0`.
2. Write the eight digits with a loop over the hex table, then copy the
   first two digits to template bytes 15–16.
3. Build `/app0/mod/XX/HASH.bin` at `rsp+0x180`: the immediate
   `"/app0/mo"`, the word `"d/"`, then the stock path from byte 15
   (`XX/HASH.bin`).
4. Zero `rsp+0xC0`..`0xF0` and set the dword at `rsp+0xD8` to `0x48100`
   (the stock open attribute).
5. `sceFiosFHOpenSync(rsp+0xC0, rsp+0xBC, rsp+0x180, NULL)`; if it returns 0,
   continue at `0x515CC6`.
6. Otherwise reset `[rsp+0xBC] = 0` and call it again with `rsp+0x2E0`.

Estimated size: about 244 bytes, the rest NOP padding.

Audit of the replaced block (E2):

* No branch inside the function targets an address strictly between
  `0x515BAE` and `0x515CC6`; the block starts where three paths join.
* The only other uses of `rsp+0x170..0x1C0` in the function are at
  `0x516C53` / `0x516C5C` / `0x516C65`, which zero `rsp+0x180..0x1B0` and
  pass it as a later operation attribute. The scratch path is dead by then.
* The stock block clobbers `eax`, `ecx`, `edx`, `esi`, `edi`, `r8`–`r11`,
  `bl` and `ymm0`; `rbx` is reloaded at `0x515D2B` before it is read. The
  replacement uses only these registers, so callee-saved state and the frame
  (`and rsp, -0x20`, no pushes in the block) are unchanged.
* The two calls go to the existing PLT stub `0x2718570`.

Built, not loaded in game (E2 for the bytes, no E3):

* `tmp/gvs-mission/eboot-mod/build_patch.py` rewrites the 280 bytes and
  checks the disassembly: two calls to `0x2718570`, the RIP loads resolve to
  `0x40F3100` and `0x40F3150`, and the template store is
  `vmovups [rsp+0x2E0]`. The block is 261 bytes plus `nop` padding.
* Outputs, local only: `tmp/gvs-mission/eboot-mod/eboot.mod.bin` (SHA-256
  `3da30f510aa766d268b6a18f36ba2dd0310a3874287891b83e9ccd103a42cb34`) and
  `eboot.mod.elf` (SHA-256
  `401ec4e67ee502a8fc659fc27b905d7c9cb2915f53da2350087fbf611933450a`).
  The script does not write the game folder. Replace `eboot.bin` with
  `eboot.mod.bin` after backing it up. The first build looked under
  `mod\archives`; this build looks under `mod\XX`.
* shadPS4's `Elf::LoadSegment` copies SELF segment bytes from the entry's
  file offset; no digest check was found on that path. A real console would
  need a re-signed SELF, which is out of scope.
* The patched eboot is a modified game binary: keep it out of git.

Host layout after the patch:

```text
E:\shadps4\PKG\GundamV\archives\XX\HASH.bin        stock, untouched
E:\shadps4\PKG\GundamV\mod\XX\HASH.bin             mod files, loaded first
```

The GVS workspace mod output already mirrors `archives\XX\HASH.bin`, so its
root can be set to `GundamV\mod`.

### 9.1 In-game test plan (pre-registered)

| # | Change | Prediction | Falsifier |
| --- | --- | --- | --- |
| 0 | Patched eboot, empty or absent `mod\` | Boots and plays as stock | Crash, missing assets, or a load stall |
| 1 | One edited table archive (for example `character_list`) under `mod\XX\` | The edit is visible; the stock file is unchanged | Stock data shown |
| 2 | Remove that file again | Stock data returns | Load failure |
| 3 | One mission script package rebuilt from an `Identical` script | The mission plays with the edit | Stock behaviour or a crash at mission start |

---

## 10. Open questions

1. Why the 25 refused scripts rebuild with a different bytecode length.
2. Package names of trial route `R002` and of `900DEVELOP1ON2` / `3`.
3. Whether Fios2's `sceFiosIOFilterCache` (set up in `sub_515400`) caches by
   path in a way that affects a second path to the same archive.
4. Whether the root-level voice banks and movies (`<sha1>.nus3audio`,
   `.mp4`, opened through the generic helpers in section 7.2) should get the
   same fallback.

## 11. Reproduction (local, gitignored)

| Artifact | Path |
| --- | --- |
| `sceneidtable` dump | `tmp/gvs-mission/sceneidtable_dump.txt` (`scene_table.py`) |
| Name rule probe | `tmp/gvs-mission/name_probe.py` |
| Extracted packages / corpus | `tmp/gvs-mission/pkgs/`, `tmp/gvs-mission/missionscript/` (`extract_all.ps1`) |
| Round-trip log | `tmp/gvs-mission/roundtrip_test.log` |
| eboot scans | `tmp/gvs-mission/eboot_scan.py`, `eboot_xref.py`, `eboot_xref2.py`, `eboot_disasm.py`, `eboot_imports.py`, `loader_audit.py` |
| loader patch | `tmp/gvs-mission/eboot-mod/build_patch.py` writes `eboot.mod.bin` and `eboot.mod.elf` |
