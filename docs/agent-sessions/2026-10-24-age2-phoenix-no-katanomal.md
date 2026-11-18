# AGE-2 phoenix excludes the original normal shoulder model

Status: source/resource audit, compilation and deployment complete; runtime
presentation pending. OB27 only.
The user requests `033gndage_002gnage2_001_wep_katanomal` to stay unmounted in
phoenix (internal form 4). Use the existing `E:/XB/mod` resources; no archive
extraction or character/motion asset edits.

## Resource and call-path evidence

- The model is structure model folder 5. Its shell records are part IDs
  `0x65e49167` and `0xfcedc0dd` (type 3), with type-1 aliases `0x8beaf04b`
  and `0x158e65e8`. The aliases have no explicit references in current `2.c`.
- Current source has 53 references to the two active IDs: 16 attach calls,
  32 attached effects, two part-animation calls and three detach calls.
- Mount sites include shared equipment `func_892/893/896/897/898/899/900`
  and the direct attack path `func_1173`. Removing only the entry assembly
  would allow an attack to mount the shoulder again.
- Associated effect/playback calls span `func_877/901/956/976/977/1012/1013/
  1096/1097/1144/1145/1173` and the shared equipment functions above. Suppress
  those model-specific operations in form 4 too; retain existing detach calls.

## Lifecycle / ownership

| Phase | Policy |
|---|---|
| ENTER | Existing phoenix entry clears prior parts before selecting px and setting form 4. Shared equipment skips the normal shoulder mounts and their effects |
| ACTIVE | Every explicit mount site, including `func_1173`, obeys `global143 != 4`. Form 4 also skips effects/animation targeting the excluded parts |
| EXIT | Existing body/form restore owners set form 0/1/2/3; the same original assembly calls run again with their original arguments |
| INTERRUPT | `func_887`/`func_890` equipment refresh inherits the same form gate; no new latch or per-frame cleanup |
| RESPAWN/REINITIALIZE | `func_880` -> `func_1182` restores form 0 before ordinary equipment is rebuilt |

No shell record or model file is deleted. The same resource continues to serve
all original forms. No ammo, timing, phase-driver, body or motion-table writes
are changed. The single changed variable is shoulder participation in form 4.

## Pre-registered test

H: guarding every operation that mounts or addresses the normal shoulder
parts prevents them appearing anywhere in phoenix, without changing other forms.

2026-10-24 follow-up, in-game: the author still sees both hand `wep_katanomal`
parts in phoenix. The mount sites were already skipped when `global143 == 4`.
Field `0x17` is published as 0, so the engine can attach those shells itself.
`phoenix_detach_katanomal` now runs every frame and after equipment rebuild.
It detaches `0x65e49167`, `0xfcedc0dd`, `0x8beaf04b`, and `0x158e65e8`.
That detach alone did not remove them. Field `0x17` was still published as 0,
so the engine could equip the mode-1 hand parts after the script ran.
`func_41` now publishes `global143` again. While form 4, the same helper also
scales each shell's `STICK` (`0x1`) to 0. Other forms restore that scale to
100 percent. Installed MSC `0x53B845B2` SHA-256
`C2E323A1214FB0C542C34D854A428757AF121E568AB788F80D1FE20CEAF6FE56`.
Not yet reconfirmed in game.

P: enter phoenix, stand, shoot, switch weapon stance, melee and recover from a
hit: no normal shoulders appear. Return to normal forms and respawn: shoulders
are restored by the existing equipment functions.

F: an unguarded mount/effect/part-playback call remains, a non-shoulder statement
changes, an original-form assembly is lost, or runtime reassembly shows shoulders
on px after an action or interrupt.

## Verification / rollback

Task artifacts and before-backups:
`tmp/fhm2d-extract/2026-10-24-age2-phoenix-no-katanomal/`.
Require legacy compilation, the three MSC static gates, source comparison and
guard dominance checks on the compiled script before repacking/deploying MSC.
Character/motion packages and the 0/1 scripts must keep their fingerprints.
Runtime presentation remains untested until the user runs the scoped matrix.

## Completed change and evidence

- Added `global143 != 4` guards to 50 shoulder-only calls in 23 contiguous
  blocks across 19 functions: all 16 mounts, 32 dependent effects and two
  part-animation calls. Retained the three original detach calls.
- Verification removes only the new guard/comment wrappers and reproduces
  the entire previous source exactly. Original forms therefore retain every
  original command and argument; no unrelated statement was edited.
- The three required MSC static gates pass without warnings/errors. Compiled
  with legacy `msclang.py -i`, then inspected that compiled script directly:
  every targeted call is dominated by the non-phoenix condition.
- Repacked `53B845B2` with the existing debug packer, checked staged JSON and
  archive metadata, and installed the compiled workspace script and game MSC
  archive. Backups are preserved in the task directory above.
- Character `DDD3E2A3`, motion `F315CA20`, `0.bscex` and `1.cscex` retain
  their fingerprints. Existing px body selection and hover idle remain in
  place. No archive extraction was run for this task.

Installed game MSC archive SHA-256:
`2991c04f7f5726d419e24acd467e3a65eec005653fc4e1b3c59253bfc5e31460`.
Compiled `2.dscex` SHA-256:
`adf09fb5d88ee5858a073c9f0b0a1777ffc26fbb8c3fed203ed027049a602012`.

In-game checks pending: enter from both original modes, attack/recover and
switch stance, hit/down recovery, leave phoenix and respawn. The static checks
confirm script exclusion and preservation, not E3 visible presentation.
