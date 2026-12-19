# Crash triage

`gametest.py crash` lists the run's failures as IDA addresses (`0x140000000` + RVA). `gametest.py ida`
brings up the database. Every ida-pro-mcp call needs the `instance_id` from `instance_list`.

## Reading a report

```
read at=0xA0: at 0x140646b52, called from 0x140682fb8 <- 0x14030ed6c <- ...
```

- `at` is the faulting instruction, `called from` the return addresses, innermost first.
- A small `read at` / `write at` value is a field offset on a null pointer: the offset tells which
  object. `0x2F68` is a task's model pointer read through a null task.
- A fault whose `at` lies outside the image (`0x7...`) right before a second report is a side effect
  of the crash reporter's stack walk: read the **second** line.
- `C++ throw ... bad_alloc` on the Training Setting page is normal and is filtered out.
- `std::_Xout_of_range` is the engine's own range check on a table lookup: read the caller to learn
  which table lacks which key.

The cumulative fault log is `E:\OBHK0.3_v27\EXVS2-fault.log`; `code=0xE06D7363` lines there are C++
exceptions, most of them handled, so `crash` shows only `0xC0000005`.

Since 2026-12-01 every build writes it (no logToken needed, so a public player's file reads the same) and every record
starts `YYYYMMDD-HHMMSS pid=N tid=N`. Besides the `code=` faults it holds: `session start` / `session ready` /
`session end` (a session with no end record died: fast fail, kill, power loss), `unhandled exception` (the fault that
ended the process), `fatal:` / `startup failed`, CRT reports and `abort() called`, `freeze:` (no frame for 20 s, with
the stuck thread's stack as image+offset), `gpu…` / `swap chain` / `gpu device lost`, `net-error <code>`, and
`desync` blocks. A fault outside the game module shows `site: <image>+0x<offset>` instead of `rva=`.
`first-chance breakpoint` and `execute-av` detail records appear only in sessions with the debug log on (logToken).

## Known signatures (Over Boost `vsac27_Release.exe`)

| Report | Cause | Fix |
|---|---|---|
| `read 0xA0` at `0x140646b52` (`sub_140646AD0`) | A camera clip hash is not in the compiled clip tree; the move installs a clip nobody registered | Clips live in the loose camera tables the game compiles at every battle start (`E:\XB\mod\002chara\000common_000common_001\camera\parameters`). Install the unit's clips there or use clips that exist |
| `read 0xD4` at `0x1405bcf0c` (`sub_1405BCF00`) | The script fires an arm slot with no armsparam row bound | Give the slot a row (armsparam battle-start slot field `0xEF3F41B3`, 9 = unbound) or bind it with `sys_4F(0xB, slot, row)` before the shot |
| `write 0xA4` at `0x14069b6a9` from `0x140de10f1` (`sub_140DE1070`) | A SummonRush task has a motion but no motion controller: param block `+0` picks the model object (`sub_140674D40`), only kind 2 owns one | A class that plays motions needs param `+0 = 2` |
| `read 0x2F68` at `0x14063c8eb` (`sub_14063C450`) | A summon's parent is not a unit: `sub_14066E6B0` returns null | Spawn summons from the unit, `sub_1406101B0` with its position argument, not from a task (`sub_14066EE90`) |
| `write` at a page boundary (e.g. `0x1CDBE400000`) at `0x14024cea2`, callers through `0x14023365b` and `0x1402eea93`, right after the stage pack hash in the log (2026-11-15, `mbon_capital_territory` `0xA3CFFA1C`) | `Anim_ConvertSsbhV12` (`0x14024C680`) loads a model's anim v1.2: it copies every property buffer into a 0x4000-byte buffer that it doubles only once per property, with no bound check. One curve longer than the doubled buffer (a 7,000-frame clip keyed every frame: 126 KB of rotation) writes past it | Keep every curve buffer within 0x4000 bytes (reduce the keys). The stage packer and `stage-port audit-stage` replay the growth (`format::ob_anim_converter`) and reject a clip that would overflow |
| `read` at a wild heap address at `0x14011f9e7` (`DplLoader_ThreadLoad`, `mov ecx, [r13+rdx*4]`, `rdx` = 3 x file index), shown "called from" `0x14011dd10 <- 0x14011dd50` (stale frames), on the DplRead1 worker right after the pack hashes in the log (2026-11-16, original AGE-FX 33004001) | A mod pack's sub-entry table desyncs. The mod folder's encrypted `0xEE39E2DD.vgsht2` (AGE-FX model pack, 2026-07-11) wins over the vanilla `.fhm2d` (the hook prefers `.vgsht2`); its record for file 215 has destination count 0 and chunk count 0, so the loader walks the rest of the table out of step and reads a garbage index into its 12-byte file table | Rebuild the pack with the project packer (or remove the override). Check a pack before deploying: `node data\x64\fhm2d_encrypt.js <pack>.vgsht2 <out>.fhm2d --decrypt`, then `ale_port check <out>.fhm2d`; the vanilla pack passes |
| `write 0x28` at `0x1401200be` (`DplLoader_ThreadLoad`, `mov byte ptr [r11+28h], 0`, `r11` = 0), callers `0x14011dd10 <- 0x14011dd50`, on the DplRead1 worker right after the pack hash in the log (2026-12-05, story pack `0x7B3CCED0`) | The meta header's folder depth (`UnkCount`, meta `+0x20`) is below the tree's real nesting: the loader sizes its folder stack from it, so the first item of the deeper folder is written through a null stack slot. Every shipped pack (1526 structures under `E:\XB\mod`) has `UnkCount` = deepest folder nesting; the story layout wrote 1 for a 2-level tree | Write `UnkCount` = deepest folder nesting (TAURI `story_pack::layout::folder_depth`); check a structure's depth against it before packing |
| `read 0x0` at `0x1409f97f7` (`sub_1409F9630`, the course result's `/ResultScoreWindow_mc/RNK01_mc/Rank_Null_mc`), callers `0x140317422 <- 0x1409f73cf <- 0x1401cf3cf`, on the result screen of a story chapter after `[Home] battle result: course scene, no win` and `[RESULT_SCORE_EVEN]` (2026-12-06, `test.lab.ch00`) | The story battle ended as a draw / time-up (result 3: the template's func_20 found every cost team out while only the player's team had a cost) or as a win the course did not take; the course's score window looks a rank record up (`sub_1409F7D80`), gets null for a story battle and reads it | A chapter has no draw: `story::kernel` NoCostLeft needs two cost teams, a chapter's time-up is a loss unless it survives, and an end decided in the frame of a down marks that down (`sys_0(0x33b)` + `0x342(c, 1)`) as func_19 does. Check the `[Story] end request` line: result, team, deciding down, mode override |
| `std::_Xout_of_range("invalid unordered_map<K, T> key")` at `0x1405e8138` (`sub_1405E8090`, caller `0x14068b2e7`) | A hook class runs on a carrier class whose vtable overrides more than slot 79. AssistDomShot 10170104 slot 83 `sub_140F40600` = `sub_140674D00` + `sub_140FA1D90`, which attaches the Dom shell models `0xBE3658E4` / `0xDDF1B0C5` / `0xEA105756`; a ported unit's shell has none of them, so the model lookup throws (2026-10-30, every move that summons an assist) | Put the carrier's extra overrides back to the slot majority of its sibling classes (same parent): 10170104 slot 83 → `sub_140674D00`, 84 → `sub_140DE1820`, 88 → `sub_140DE0F50`, 71 → `sub_140F6E870`. Compare the carrier vtable with that majority before using a new carrier |

## Unit and task facts that help

| Fact | Where |
|---|---|
| Task position vec4 | task `+0x4C0`, forward `+0x4B0` |
| Task's parent id, root unit id | task `+0x524`, `+0x528` (spawn record `+4`, `+8`, `sub_14066E890`) |
| Unit task from an entity id | `sub_1405E4800(battle manager + 0x2BF08, &id)`; `sub_1403B36B0` returns a state block, not the task |
| Param block | task `+0x34A0` |
| Model pointer of a unit | unit `+0x2F68` |
