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

## Known signatures (Over Boost `vsac27_Release.exe`)

| Report | Cause | Fix |
|---|---|---|
| `read 0xA0` at `0x140646b52` (`sub_140646AD0`) | A camera clip hash is not in the compiled clip tree; the move installs a clip nobody registered | Clips live in the loose camera tables the game compiles at every battle start (`E:\XB\mod\002chara\000common_000common_001\camera\parameters`). Install the unit's clips there or use clips that exist |
| `read 0xD4` at `0x1405bcf0c` (`sub_1405BCF00`) | The script fires an arm slot with no armsparam row bound | Give the slot a row (armsparam battle-start slot field `0xEF3F41B3`, 9 = unbound) or bind it with `sys_4F(0xB, slot, row)` before the shot |
| `write 0xA4` at `0x14069b6a9` from `0x140de10f1` (`sub_140DE1070`) | A SummonRush task has a motion but no motion controller: param block `+0` picks the model object (`sub_140674D40`), only kind 2 owns one | A class that plays motions needs param `+0 = 2` |
| `read 0x2F68` at `0x14063c8eb` (`sub_14063C450`) | A summon's parent is not a unit: `sub_14066E6B0` returns null | Spawn summons from the unit, `sub_1406101B0` with its position argument, not from a task (`sub_14066EE90`) |
| `std::_Xout_of_range("invalid unordered_map<K, T> key")` at `0x1405e8138` (`sub_1405E8090`, caller `0x14068b2e7`) | A hook class runs on a carrier class whose vtable overrides more than slot 79. AssistDomShot 10170104 slot 83 `sub_140F40600` = `sub_140674D00` + `sub_140FA1D90`, which attaches the Dom shell models `0xBE3658E4` / `0xDDF1B0C5` / `0xEA105756`; a ported unit's shell has none of them, so the model lookup throws (2026-10-30, every move that summons an assist) | Put the carrier's extra overrides back to the slot majority of its sibling classes (same parent): 10170104 slot 83 → `sub_140674D00`, 84 → `sub_140DE1820`, 88 → `sub_140DE0F50`, 71 → `sub_140F6E870`. Compare the carrier vtable with that majority before using a new carrier |

## Unit and task facts that help

| Fact | Where |
|---|---|
| Task position vec4 | task `+0x4C0`, forward `+0x4B0` |
| Task's parent id, root unit id | task `+0x524`, `+0x528` (spawn record `+4`, `+8`, `sub_14066E890`) |
| Unit task from an entity id | `sub_1405E4800(battle manager + 0x2BF08, &id)`; `sub_1403B36B0` returns a state block, not the task |
| Param block | task `+0x34A0` |
| Model pointer of a unit | unit `+0x2F68` |
