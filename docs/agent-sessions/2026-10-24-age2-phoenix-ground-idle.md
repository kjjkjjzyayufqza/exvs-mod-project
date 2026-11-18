# AGE-2 phoenix grounded idle uses Harute's hover clip

Status: six grounded-idle bindings updated, compiled, packed, verified and
installed. Runtime behaviour remains untested. Scope: OB27, AGE-2 `33002001`,
phoenix form 4 only.

## Evidence and ownership

The user's third mode is phoenix, whose internal form is `global143 == 4`.
The Harute `27006001` source table assigns its ground slots 0/8/0x50 **and**
air slot 1 to `0xc70d4747`. Its structure resolves this to fileIndex 257,
`001hito_027gn00aw_006harute_001_kamae_sht_air_fr.nuanmb`. No separate Harute
`kamae_sht_gnd_fr` is needed.

The target's existing `phoenix_kamae_sht_air_fr.nuanmb` is byte-identical:
SHA-256 `86b70d1644aac0a60e0c84e57a7ee7719239569f3efa801e5b51cf6cb0c82e19`.
It is already a direct Item in the installed `F315CA20` archive under target
runtime ID `0xf2f0118e`. The omitted wiring is six ground slots, not an omitted
payload. The current phoenix branch still assigns them AGE-2 `0x743eab00`.

| Phase | Owner and policy |
|---|---|
| ENTER | Phoenix entry sets `global143 = 4`, then calls `func_1212`; install Harute idle in slots 0/8/0x50 of groups 3 and 4 |
| ACTIVE | Retain the form-4 table; no new timer, movement, model, HUD or ammo writer |
| EXIT | `func_1182` and `func_1183` set target form then reinstall its table; `func_1184` remembers phoenix before its restore; `func_1185` installs mode 1 before flight overrides |
| INTERRUPT | Preserve the current form's table; `func_41` publishes form without changing it. Existing form changes remain owned by the same setup/exit functions |
| RESPAWN/REINITIALIZE | `func_880` invokes `func_1182`, restoring mode 1 and its table |

Only `func_1212` owns the ground slots. Mode-1 and mode-2 branches keep their
existing hashes. Existing phoenix form/model, input and attack behaviour stay as-is.
Resource evidence is source/packed-data evidence, not in-game confirmation.

## Pre-registered single-variable test

H: the visible grounded standing pose in phoenix comes from its six remaining
AGE-2 idle bindings. Matching Harute's ground/air idle mapping selects hover.

P: after entering phoenix and landing/releasing input, the body uses Harute's
hover idle. Grounded idle in normal modes remains unchanged. Leaving phoenix
or respawning restores the ordinary mode's table.

F: a phoenix idle slot still resolves to `0x743eab00`, any non-phoenix mapping
changes, the packed reference is absent, or the installed package fails the
grounded idle/exit/respawn game test.

## Verification and rollback

Artifacts and before-backups:
`tmp/fhm2d-extract/2026-10-24-age2-ground-idle/`.

Completed verification:

- The pre-edit source compiled with legacy `tools/msclang.py -i` matches the
  installed baseline byte-for-byte. The new bytecode has the same size and
  differs only in six four-byte idle-ID operands (24 bytes total). MSC operands
  are big-endian; motion structure `unk1` stores the corresponding ID little-endian.
- `check_msc_ai_blocks.py`, `check_msc_opaque_func_ptrs.py` and
  `check_msc_action_shape.py` all passed with no warnings/errors.
- Repacked `53B845B2` with the existing debug packer. Its structure passes the
  independent checker, and all three roundtrip script payloads match staging.
- Decompiled the packed `2.dscex`: form 4 binds ground slots 0/8/0x50 and
  existing air slot 1 to `0xf2f0118e` in both groups 3 and 4. The remaining
  source tables are unchanged, and the referenced direct motion Item exists
  in the installed `F315CA20` archive.
- Installed the new workspace `2.dscex` and game mod archive atomically per
  file, with before-backups. `0.bscex`, `1.cscex` and the motion archive retain
  their original fingerprints.

Installed `53B845B2` SHA-256:
`1ff4f1180c55c097f43ff9cc6765755ffb7ad6f31212e0ddbc8c09c793961c07`.
Compiled `2.dscex` SHA-256:
`cb7a0e67b2f938e9aa30bc4dc76d8ec4e3f8cf850d8049c198d91df30ca6da06`.

In-game matrix still pending: enter phoenix, land and release input; return to
idle after an attack; leave phoenix for each normal mode; interrupt/hit/down
while retaining phoenix; respawn and confirm restoration. No E3 playback or
height claim is made from the static checks.
