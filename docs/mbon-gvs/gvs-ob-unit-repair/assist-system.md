# GVS free assist system and Over Boost (P7, research only)

Date: 2026-12-07. No implementation.

## GVS

- A GVS player picks a unit and, separately, an assist from the assist roster.
  The assist units are the `5xx` ids of the GVS data (`OUT\5xx.....`, e.g.
  `502009001` for the Mk-II Titans assist, 135+ assist ids are ported).
- The unit script calls its assist through a library function (GVS Throne
  Eins `func_50`):

  ```text
  var0 = global173;                       // assist slot
  sys_51(0x20000, 0, global67, var0);     // spawn
  sys_4F(0x7, 0x7 + var0, 0x1);           // consume the assist ammo slot
  ```

  `global67 = sys_0(0x10000, 0, 0x7)`: controller slot 7, published by 0.c
  (`sys_1(0x10000, 0, 0x7, ...)`), and the availability tests
  `sys_0(0xd0001)` / `sys_0(0xd000b)` guard the input.
- VSTG removed this function in its OB conversions (it is one of the 7 GVS
  library functions without an OB partner in Throne Eins). The repaired port
  scripts keep it as an extra function, so the GVS call path still exists.

## Over Boost

- OB has independent strikers: full characters (`5xxxxxxxx`) spawned only by
  MSC `sys_51(0x20000, 0, 0x2, slot, action)`; the character comes from
  `strikertable` (`0xFEEB79F0`) row of the **host character id**, slot 1 / 2
  (`docs/msc-research/sys51-independent-striker-vs-automata.md`).
- The ports' host ids (`1000000000 + GVS id`) have no `strikertable` row, so a
  GVS assist call has nothing to spawn.

## What a free assist needs in OB

1. Selection: a per-player assist choice on the machine select (the home UI
   already owns that screen in EXVS2-POC), saved with the player's machine.
2. Binding at battle start: write the chosen assist id into the host's
   `strikertable` view for that player (a hook on the table lookup, keyed by
   player slot, not by host id, so two players with the same unit can carry
   different assists).
3. Script: map the GVS family argument (`global67`) and slot to OB's
   `sys_51(0x20000, 0, 0x2, slot, action)` shape, and give the assist ammo
   slots (`7 + slot`) armsparam rows.
4. Network: every client must build the same striker for a player, so the
   assist id has to travel with the match setup (the same place the unit id and
   burst type travel: room / matching data of the home netplay layer and the
   P2P relay). A client without the assist's packs must refuse the match
   rather than desync (`docs` netplay rules: online desync came from client-side
   config differences before).
5. Assist packs: the `5xx` GVS ports must load (the material census found
   corrupt values in `502009001`, `510005001`, `514705001`, `515005001`,
   `515010001`, `518003001`, `542001001`, `546701001`, `548001001`; repaired
   2026-12-07).
