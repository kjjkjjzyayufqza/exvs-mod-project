# MBON native classes (PS4 eboot RTTI dump)

Index of the C++ classes of the MBON (Maxi Boost ON, CUSA15006) eboot, recovered from its
Itanium RTTI: every typeinfo, base class, vtable and virtual slot, with the unit tasks
(`GAM::CUnitManipulator*`, OB's `CUnitTask*`), the command actions (`GAM::CCmdAction*`) and the
projectile classes. MBON is an earlier revision than Over Boost and inside the scope of
`ACCEPTABLE_USE.md`.

* Generator: `tools/mbon_native_dump.py` (IDA 9 headless script).
* Committed here: metadata only — `class-catalog.tsv` (one row per class) and this page.
  Written by `tools/mbon_native_catalog.py` (test `tools/mbon_native_catalog_test.py`).
* Local only (gitignored, `/local/mbon-native/`): the Hex-Rays listings. They are publisher
  code; `ACCEPTABLE_USE.md` forbids committing full executable listings.
* Consumers: the unit port (local guide `local-note/skills/mbon-unit-port/guide.md`; native unit tasks such as the Perfect
  Gundam mines are not portable by data) and the EXVS2-POC projectile hook research
  (`E:\research\EXVS2-POC\xDocs\MbMbonProjectile_research\`, a separate repository).

## Regenerate

Run on a **copy** of the rebased MBON IDB (`local-note/mbon-unit-port/ida/mbon_eboot_base0.i64`);
the script renames symbols and IDA saves the copy on exit. PowerShell with Windows paths (the
Git-Bash path conversion breaks `-S`):

```powershell
idat -A -L<log> "-SE:\TAURI_PROJECT\tools\mbon_native_dump.py E:\TAURI_PROJECT\local\mbon-native\GAM" <copy>.i64
python tools\mbon_native_catalog.py local\mbon-native\GAM\index.json docs\mbon-native\class-catalog.tsv
```

About 5 minutes (IDA load, naming, 20 000 decompilations). `--no-decompile` writes the index
only; `--namespace` selects another namespace; `--limit N` dumps the first N classes.

## Result (2026-10-25)

| Item | Count |
|---|---|
| typeinfo objects | 4 522 (single base 3 980, no base 445, multiple bases 97) |
| classes with a vtable | 3 937 |
| functions split out of IDA's merged functions (vtable slot starts) | 977 |
| slot functions named `Class::vf<slot>` | 18 950 |
| implementations shared by sibling classes, named `CommonBase::vf<slot>_shared` | 1 873 |
| constructors / destructors named `Class::vptr_write<k>` | 846 |
| `GAM` classes and their ancestors dumped | 3 176 |
| decompiled functions (class methods + 515 direct helpers), failures | 20 239, 0 |

Families of the dump: `CUnitManipulator` (unit tasks: projectiles, funnels, summons, assists;
1 876 classes incl. nested helpers), `CCmdAction` (432), `CInstanceHandle` (251), `CCamera` (23),
`CProjectile` (10), `CMessage` (7), the rest (571) under `misc`. Unit task classes are named
`CUnitManipulator<Weapon>_<series><abbr>_<unit><abbr>` (Perfect Gundam: `..._01gund_13pdam`);
the series and unit numbers equal OB's (`CUnitTaskAutomata_<series><NAME>_<unit><NAME>_...`).

Example chain (Perfect Gundam special-melee mines):
`CUnitManipulatorMineThrow_01gund_13pdam` → `CUnitManipulatorThrowMortar` →
`CUnitManipulatorThrowAbstract` → `CUnitManipulatorAutomataAbstract` →
`CUnitManipulatorProjectileIntersect` → `CUnitManipulatorProjectileAbstract` →
`CUnitManipulatorAbstract` → `CUnitAbstract` → `ENG::CTaskAbstract` → `DEV::CFiberTaskAbstract`.
The class itself implements 3 of its 144 slots (`vf1` deleting destructor, `vf38` forwarding to
`CUnitManipulatorThrowMortar::vf38_shared`, `vf60` returning the constant `0x683513C2`); the
behaviour lives in the bases and the data.

`vf60` of the automaton line (`CUnitManipulatorAutomataAbstract` and below; the base returns 0) is
the hash of the model the projectile draws, an entry of the unit's model slot table. OB keeps that
model in bulletparam field `0xD8F283FB`: over VSTG's 2 014 MBON / OB projectile pairs, a non-zero
unit model goes with an OB row that has a body model in 384 of 386 pairs. The Arms line reuses
slot 60 for something else (`CUnitManipulatorArmsAbstract::vf60_shared` returns a float member),
and `CUnitManipulatorThrowRadiconAbstract` reads the model from a member object at run time.

## How the RTTI is laid out in this eboot

Each finding below cost a wrong first pass; the script handles all of them.

* **Relocation table segment.** `SCE_DYNLIBDATA` holds the PS4 relocation entries
  (`offset, info, addend`); their addends point at the type-name strings too. Scan only the
  `DATA`-class segments (`SCE_RELRO`, `DATA`), or every class appears twice.
* **Unapplied typeinfo vptr.** A typeinfo's first word is a symbol relocation to a
  `__cxxabiv1` vtable that the rebased image leaves unapplied (raw `0` or `0x10`), so it does not
  tell the typeinfo kind. The kind comes from the layout: word 2 is another typeinfo
  (`__si_class_type_info`), or flags + base count followed by base entries
  (`__vmi_class_type_info`), or neither (`__class_type_info`).
* **Undefined name strings.** IDA's string list misses some type names (for example the one of
  `ENG::CTaskAbstract`); without them the hierarchies of 1 600 classes break. The script reads the
  C string at every pointer that sits where a typeinfo name field would.
* **Merged virtual functions.** IDA merges small adjacent virtual functions; a vtable slot then
  points into another function (`loc_...`). The script splits the container so every slot target
  is a function start.
* **Ownership.** A slot function belongs to the class that is an ancestor of every class whose
  vtable holds it; a function held by siblings only belongs to their deepest common ancestor
  (`_shared`); a function writing several vtables (a constructor with inlined bases / members)
  belongs to the most derived class it writes.

## Searching the local dump

`local/mbon-native/GAM/README.md` (generated) describes the layout: `index.json` (per class:
bases, vtables with slot count and own slots, vtable writers, owned functions, file),
`function_index.tsv` (address, short name, owner class, file, line), `classes/<family>/<class>.cpp`
(header with the full slot table and the owner of every slot, then the owned listings),
`shared/unowned.cpp`, `callees/0x<block>.cpp`. Start with
`rg -n "<class or address>" local/mbon-native/GAM/function_index.tsv`.

## Readable output without an LLM pass

Hex-Rays prints demangled C++ names when the IDB symbols are valid Itanium names, so naming every
typeinfo (`_ZTI`), vtable (`_ZTV`), slot function (`_ZN<class>vf<n>Ev`) and constructor before
decompiling turns calls into `GAM::CUnitManipulatorThrowMortar::vf38_shared(this, ...)`. Tools
surveyed on GitHub (2026-10-25): `P4nda0s/IDA-NO-MCP` (export the whole IDB as source files plus a
function index for AI IDEs — the same file layout idea), `mrexodia/ida-pro-mcp` (interactive, output
truncated for whole functions), `atredispartners/aidapal` and `0xdea/oneiromancer` (local LLM renaming
of variables), `albertan017/LLM4Decompile` (LLM decompiler). The RTTI naming pass gives class and
method names deterministically; LLM renaming of locals is optional and costs a model run per function.
