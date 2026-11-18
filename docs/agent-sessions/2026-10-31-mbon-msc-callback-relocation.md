# MBON player-input callback relocation repair

Scope: PS4 MBON CUSA15006 only. Shared MSC compiler/decompiler behavior and
GVS, EXVS2, and Over Boost assets are outside this change.

## Observed failure

**Status: E3- user-observed failure; repair pending in-game confirmation.**
The user reports that White Base (60011), previously airborne, falls to the
ground and cannot move after the player-input build. No runtime result is
available for the other warships yet.

The previous artifact-membership check established installation identity only;
it did not check relocation of callback addresses embedded as integer data.

## Proven structural cause

White Base's added input block grows `func_104` by `0x16c`. Every later
function moves by that amount. The compiled file retains 65 raw callback
arguments to `sys_2D`, plus three raw function-return values in `func_934`.
These constants do not relocate like function symbols.

Examples, all relative to the MSC `0x30` code base:

| Owner | Original pointer | Current required pointer |
|---|---:|---:|
| `func_775` | `0x364d8` | `0x36644` |
| `func_410` | `0x16cb0` | `0x16e1c` |
| `func_354` | `0x118b9` | `0x11a25` |
| `func_855` | `0x3ac12` | `0x3ad7e` |

The failure chain is `func_95 -> func_70(0x20,1) -> sys_2C(3,0,0x20)
-> sys_11(0,callback)`. The registered old `0x364d8` lands inside another
function rather than entering `func_775`. That owner initializes movement
state and hands control to the original `func_408/409` and `func_410/411`
flight loop. Exit, interrupt, and reinitialization also use the same registry.

With no input, the added aliases do not write `global25`. No evidence supports
adding an altitude lock or replacing the original flight motor.

## Repair hypothesis and test

- H: Symbolizing only values proven to be callbacks will restore the original
  movement-state owners while preserving the new player-input aliases.
- P: On a fresh match, White Base remains airborne and can move before any
  attack input; its original shots and forward+special-melee alias still enter
  and finish their native actions. Hit interruption and respawn retain flight.
- F: Falling, immobility, missing attacks, or failure to recover after an attack
  or respawn falsifies this repair's gameplay sufficiency.

The original binary's entry table establishes each function's old address.
Callback typing must follow registration arguments, indirect calls, assignments,
helper parameters, and return values. Numeric equality with an entry is not
enough: angle/ID constants can equal function addresses by coincidence.

The first repair build changes callback reference representation only. It does
not change flight settings, add a forced hover state, or change shared tooling.

## Delivery state

Repair compiled and deployed to the existing MBON game Mod folder. The ten
repaired scripts are 60011, 60021, 60031, 60051, 60061, 60071, 60081, 60091,
60101, and 80201. Argama 60041 was not rebuilt by the original input patch and
does not need this relocation repair.

The MBON-only analyzer identifies 1,214 typed function references. Its complete
set of source coordinates matches an independently constructed inventory;
51 ordinary-data collisions remain unchanged. Of those references, 857 had
stale addresses in the broken build.

All ten sources passed the AI-block and opaque-thinker guards. Each legacy
compile was checked against an independently patched copy of the broken
binary: byte-for-byte equality permits changes only to the audited callback
immediates. Function addresses, headers, input aliases, flight logic, and all
other bytes match the previous build. This establishes relocation integrity,
not runtime recovery.

All six protected shared-tooling hashes remain unchanged. No GVS, EXVS2, or
Over Boost asset was written. Future builds through `mbon_hidden_moves.py`
also apply the MBON-only symbolization before compiling.

Inventory and delivery reports are under
`E:\XB\mbon_mod\player_moves\pointer_fix\`. The prior broken source, script,
and game archives are backed up in that folder's `before` directory. The
original pre-mod backups remain in `player_moves\backup`.

The user must confirm the runtime predicates above on the repaired build;
no E3 success is claimed from source or bytecode checks.

## Follow-up: physical chord labels and input predicate

**Status: E3- user observed forward+special-melee producing no apparent action.**
The installed White Base script matches its workspace and the repaired callback
build. A separate error remains in the input adapter: it tests raw `0x50` for
special melee. Original `func_76/77/79` establish physical A=shot `0x10`,
B=melee `0x20`, C=jump `0x40`. Therefore AB `0x30` is sub shot, AC `0x50`
is special shot, and BC `0x60` is special melee. Their logical command numbers
are respectively 7, 8, and 9, not the earlier shifted labels.

The executable source-level reproducer feeds physical forward+B+C (`0x68`)
into the actual installed `func_104` AST. Before correction it returns held
`0x68`, instead of expected command `0x118`. The old alias actually responds
to forward+A+C (`0x58`). This failure does not require a resource or part gate.

Native gating was separately traced: `global699=global159&0x170` excludes
direction bits. Request `0x110` requires its original part to exist and its own
phase to be idle, with the sibling idle or inactive. The original death,
input-suppression and part-destruction guards remain necessary. The action
also has a native preparation phase; it is not an immediate same-tick shot.

- H: Correcting only physical chord mapping makes forward+special-melee reach
  the same existing request `0x110` without changing flight or native gates.
- P: Fresh forward+B+C produces held `0x118` and pressed `0x110`; holding does
  not retrigger and releasing generates the original release edge. The native
  action can then progress when its part/state conditions permit it.
- F: Correct physical B+C still fails to reach the alias, or reaches it but
  the original action cannot progress with valid parts/state.

The chord change applies only to the nine modified MBON warship scripts.
Original and new player-guide labels are corrected from their actual command
numbers. Existing boss action rows and the Mystic virtual-page bytecode are
retained; their previously wrong labels must describe their actual inputs.

The corrected nine warship scripts have been compiled and repacked. The physical-input verifier first reproduced the old White Base failure, then passed all 57 corrected aliases, hold/release edges, native command priority, installed-script identity and callback immediates. Gameplay remains pending a user retest.

The complete 146-unit guide and 1,212 binding records were regenerated. Original command 7/8/9 and Mystic virtual 14/15/16 labels now describe the actual physical inputs. Existing boss rows and Mystic page bytecode were not changed.

## Follow-up: complete input and selection-list audit

**Status: E1/E2 source and compiled-artifact verification; gameplay pending.**
The complete 146-unit audit found two further allocation errors. Native B4AC
direction zero is a default with no lever gate, so treating it as only neutral
allowed new directional bindings to shadow existing attacks. The allocator now
reserves all five directions for each original default. Units 80281 and 80321
therefore need one hidden page; 80201 retains three. One-page units intercept
only Forward/Right+Awakening for page 1/0. Original-order submission now converts
virtual checker commands 14/15/16 back to physical types 9/7/8 before the
original action chain. The three scripts and nine input tables were rebuilt
and repacked. Non-input table cells and original action implementations remain
unchanged; rebinds can still change runtime flags derived from input columns.

Compiling the two newly paged scripts exposed a false-positive type merge in
the MBON-only reference pass: a local containing a scalar hash was overwritten
with the resolver's callback return, and a reverse parameter edge typed all
resolver inputs as callbacks. Callback requirements now flow from formals to
actuals, while assignment/return aliases remain bidirectional. This preserves
hashes and scalar thresholds without suppressing real callback sinks.

The guide now extracts nested selector directions, previous-branch exclusions,
and native conditions. Command 300 is a special charge entry, not normal shot;
311/312 have an extra native charge requirement and remain unconfirmed inputs.
Conditional 0x800000 special-melee companion flags are retained as native
conditions, not advertised as separate buttons. The regenerated guide contains
146 units, 1,306 input records and 110 added entries. Added entry numbers do not
claim distinct new skills or prove that every original condition was AI-only.

Selection uses one new series, `SERIES_EXVS_MOD_NONPLAYER` / `0x588D63A9`:
39 Bosses, then 10 warships, then 97 NPCs. Each category starts a new row;
30 rows occupy six pages. All seven selection tables, boss/NPC display lists,
the series table and six language texts are updated. Original 186 player rows
and 37 series remain intact. Workspace/effective installed package verification
is recorded under `E:\XB\mbon_mod\player_moves\input_audit\final.json`.
No fresh E3 claim is made; 80034/80035 still have incomplete action resources.
