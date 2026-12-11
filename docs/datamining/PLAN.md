# Data-mining plan: native (IDA) pass

Written 2026-12-11, after the static data pass ([README.md](README.md)).
The data pass answered "what ships"; this pass asks the executables "what
reads it, and can it be reached". Every lead below already has a data-side
anchor in the findings pages.

## 1. Scope and rules

- Titles: OB v27 (primary), XB, VS2, MBON, MB, Force, GVS.
- **Excluded:** every revision later than OB, including its IDBs that sit
  next to the OB ones in the local research folders. They are not opened,
  searched or cited.
- Game text decoded on the way (move names, unit names, voice cue names)
  stays under `D:\exvs_research\`; the repository records ids, hashes,
  counts and conclusions only. No IDA listings or decompiler output in the
  repository.
- Content of the hook-DLL research workspace may be read to save time but is
  never copied into the repository.
- Evidence grades: **E1** static data (the first pass), **E2** native static
  (IDA: the code reads it / the branch exists), **E3** in game. A finding is
  written at the grade it reached; "reachable" needs E2 at least, "appears in
  game" needs E3.

## 2. Tooling

| Server | Use |
|---|---|
| `ida-pro-headless` (idalib supervisor, `ida-pro-mcp headless --stdio`) | default: `idb_open(<i64>, mode="prefer_headless")` returns a session id; every call passes `database=<id>`. `mode="prefer_gui"` adopts an IDA window that already has the file. |
| `ida-pro-mcp` (GUI proxy) | only when an IDA window is already open on the file |

- At most **2 databases open at once** (32 GB RAM; large IDBs take 1.5-3 GB
  per worker). `idb_close` each one when its work package ends.
- Before opening, `idb_list`: if another session has the IDB open in IDA,
  adopt it (`prefer_gui`) instead of opening a second copy.
- IDB edits: comments prefixed `dm:` and renames only for functions whose
  role is proven, prefixed `dm_`. `idb_save` at the end of each work
  package. No patches.
- Per work package: outputs to `D:\exvs_research\<title>\ida\`, findings
  into the title's page in this folder, then one commit of the docs (never
  push).

## 3. Databases

| Title | IDB | Binary |
|---|---|---|
| OB v27 | `E:\OBHK0.3_v27\vsac27_Release.exe.i64` | `vsac27_Release.exe` |
| XB | `E:\XB\XB\vsac25_Release.exe.i64` | `vsac25_Release.exe` |
| VS2 | `E:\XB\GX210JPN_27\vsac27_Release.exe.i64` | VS2 executable (byte-identical to `E:\XB\XB\exvs2_exe_Release.exe`) |
| MBON | `local-note\mbon-unit-port\ida\mbon_eboot_base0.i64` | PS4 eboot |
| MB | `E:\research\mb_research\work\GAME_final.elf.i64` | PS3 `GAME_final.elf` |
| Force | `E:\research\gvg_force_research\work\20261018-force-stage\ida\force_origin.i64` | Vita eboot |
| GVS | `E:\shadps4\PKG\GundamV\eboot.elf.i64` | PS4 eboot |

## 4. Work packages

Order is the execution order. Each package lists the question, the method,
the output and when it is done.

### Phase A: OB v27 (primary)

**A1 Move and unit names (lead L5).**
Question: what moves were planned for the data-less units and the
striker-only units?
Method: find the NTXL reader (pack `0x2FBC5CED` is requested at boot by
`SeqBootFirst_RequestLocalizedText`), recover its decryption and key lookup,
decode every language file; join command-list rows (`800etcetera/commandlist`)
to their name keys. Also decode `010localizedtext/system` for unit names.
Output: `ob\ida\ntxl\` decoded tables (local), `ob\ida\movelist_hidden.json`.
Done: names for all rows of the 8 data-less and 12 striker-only units, and a
list of name keys no command row uses (orphan move names).

**A2 Executable references to hidden ids.**
Question: which code or tables in the executable name the 32 data-less ids,
the `999` range and the test strikers?
Method: `find` immediates for each id; follow xrefs to the owning tables and
functions; classify (unlock / roster / boss / cost / special-case).
Output: `ob\ida\exe_id_refs.json`. Done: every exe hit of every hidden id is
attributed to a named table or function.

**A3 Striker load path (lead L1).**
Question: does calling a striker ever load the main-series row of the 14
striker-only units?
Method: from the striker table reader, trace the id used for the summoned
unit's resource lookup (character id table access) and the 5xx → main id
mapping, if any. Output: note in the findings page. Done: the id the
resource lookup receives is proven for one striker-only unit (E2).

**A4 AI scripts (lead L2).**
Question: what do the AI scripts of the data-less units contain?
Method: find the `.aimsexcd` loader (magic `B2 AC BC BA`), its decryption and
format; check whether it is MSC bytecode; decode the scripts of the
data-less units and list the action / motion / weapon hashes they use.
Output: `ob\ida\ai_format.md` (local), `ob\ida\ai_hidden_units.json`.
Done: format proven by round-tripping one shipped unit's AI file.

**A5 Voice tables (lead L3).**
Question: which voice records key on absent units, and do the cues exist?
Method: find the `090sound/voicetable` reader and record layout (condition
kinds, target id field); list records whose target is a data-less unit;
resolve each cue to a voice bank. Output: `ob\ida\voice_hidden.json`.
Done: every voicetable hit of the 8 bosses and 5 main units explained.

**A6 Executable-only motions.**
Question: what plays the 497 motions found only in the executable, and are
the 130 unreferenced motions really unreachable?
Method: xref the exe hits to their functions (common motions, native
CmdActions); search the executable for hash construction near motion
playback calls. Output: `ob\ida\exe_motion_refs.json`. Done: the 497 hits
are grouped by owning function, and the playback path has no computed-hash
branch that could reach the 130.

**A7 Test and debug features.**
Question: can the developer test missions (`900developloca_test_1..5`), the
test stage `805vatest5`, the test GUI movies (`flash/test/...`), `pvtest_stand`
and any debug menu be reached?
Method: strings and hash immediates for each item; xrefs to mode / scene
selection; read the conditions guarding them. Output: `ob\ida\debug_features.json`.
Done: each item is marked reachable (with the condition) or dead (no xref).

**A8 Native classes without data.**
Question: does the executable implement boss or unit task classes whose data
never shipped?
Method: start from `docs/exvs2-unit-rtti-hierarchy.csv`; map each boss / unit
task class to the units that instantiate it (factory switch cases by id);
list classes with no shipped instantiating unit. Output:
`ob\ida\class_without_data.json`. Done: every factory case id is classified.

**A9 Unused weapon behaviours.**
Question: which CmdAction / projectile classes does no shipped param row use?
Method: join the projectile class catalog (`docs/projectile-class-research/`)
with every bullet / arms param row of the corpus; unreferenced class ids are
candidates; confirm in the factory. Output: `ob\ida\unused_cmdaction.json`.

### Phase B: XB and VS2

**B1 Version deltas.** For A2, A7 and A8 results, check the same items in the
XB and VS2 executables: which test features, factory cases and id references
were added or removed per version.
**B2 XB `999029001`-`999036001`.** Find the code that reads these eight SEED
rows in XB (mode, event or boss use) and why OB dropped them.
**B3 PLAN slots.** References to `999022001`, `999027001` and the
`PLANnn` AI names in each version.

### Phase C: MBON

**C1 Unit table versus data (lead B2).** Unit table reader; ids without data.
**C2 Debug and test features.** As A7.
**C3 Motion usage (lead B1).** Confirm the motion-hash byte order in MBON
MSC, then run the corpus pass (data side, `tools/datamine`).

### Phase D: MB

**D1 List tables (leads M1, M2).** Consumers of `SStageList`,
`SCharacterEnemyList`, `msedit_list`, `skill_id_list`, `dummy_ghost_*`;
which modes read them.
**D2 Movies (lead M3).** Callers of the PAMF opener; movies no caller names.

### Phase E: Force

**E1 Debug dictionaries (lead F1).** Who reads the `*DebugIdName` tables;
names with no release record.
**E2 Test stages (lead F2).** Stage selection path; can `99test` / `90test`
packs be selected.
**E3 Psycho Gundam Mk-II form 1 (lead F3).** References to the missing form.

### Phase F: GVS

**F1 Roster and NPC lists (leads G1, G3).** Roster reader, mission spawn
lists, boss lists; ids registered without assets.
**F2 Debug and test features.** As A7.

## 5. Progress

Executed 2026-12-11 in one run through a headless idalib supervisor started
over HTTP (`ida-pro-mcp headless --host 127.0.0.1 --port 8745 --unsafe
--max-workers 2`, `py_eval` per query; results written straight to
`D:\exvs_research\`). Findings: [exvs2-vs2-xb-ob.md](exvs2-vs2-xb-ob.md)
sections 5-6, [mbon.md](mbon.md), [mb.md](mb.md), [force.md](force.md),
[gvs.md](gvs.md).

| Package | Status |
|---|---|
| A1 | done: NTXL decoded, move guides of hidden units, 77 orphan keys |
| A2 | done: id dispatch tables, 527 AI paths vs 480 files |
| A3 | done: no striker -> main id conversion |
| A4 | done: AI = MSC bytecode, template similarity |
| A5 | done: 43 dialogue rows on absent units |
| A6 | done: exe-only motions attributed; 73 orphan clips |
| A7 | done; `debugParam` readers (L8) done in the second run |
| A8 | done: 139 data-less codenames with classes, PLAN classes |
| A9 | done: 155 unselected weapon classes |
| B1-B3 | done |
| C1-C3 | done (C3: `mbon_motion_usage.py`, no unreferenced motion); debug LAN screens traced to their HUD creators |
| D1 | tables decoded (M1, M2); boot-pack registration traced; per-table consumers blocked by PPC TOC addressing |
| D2 | done at executable level: all 60 movies in the movie table |
| E1-E3 | eboot strings; E3 done (form 1 listed, never shipped) |
| F1 | roster and mission lists done (G1, G3); cross-title: OB's data-less rows are mostly GVS units; F2 done |

Second run (2026-12-11, after the session restart): L4, L8, L9, C3, B3, D2,
E3, L7 and the OB-GVS comparison by the main session; data-only leads (Force
F1/F4, GVS G1/G3, L6, MB M1/M2) delegated to Haiku subagents with outputs under
`D:\exvs_research\`, each result spot-checked before it entered these pages.
