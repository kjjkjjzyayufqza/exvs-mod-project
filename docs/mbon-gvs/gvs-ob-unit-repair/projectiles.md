# GVS port projectiles in Over Boost (P6)

Date: 2026-12-07. Scope: the 123 playable GVS ports (`1000000000 + GVS id`).
Tools: `E:\del\gundamv_All\msc_fix\tools\projectile_inventory.py`,
`projectile_semantics.py`; data `msc_fix\work\projectiles\`.

## How OB picks a projectile class

bulletparam field `0x0D6A5CD5` is the class id. OB builds a class only for the
ids its dispatcher `sub_14097E740` knows (1407 ids,
`docs/projectile-class-research/projectile-classes.json`). Generic ids are small
(1 beam rifle, 3 bazooka, 40 laser, 60 blast, 100-118 common automata); unit
ids are `series*10^7 + unit*10^4 + variant*100 + index`.

## Inventory

| Group | Rows / ids |
| --- | --- |
| bulletparam rows of the 123 ports | 3824 |
| class ids OB's dispatcher does not know | 42 rows, 10 ids, 15 units |
| generic `101` (no OB class between 100 FreeFall and 102 DelayExplosion) | 9 rows: F91 1004001, Turn X 10002001, GP03 13004001, Throne Zwei 14020001 (3 rows), Unicorn 15001001, Master 18003001, G-Self PP 42003001 |
| unit ids OB lacks | V2 10050103, Rick Dias 20110102 / 20110103, Methuss 20120101, Hizack 20150101, Alvaaron 140240101, ReZEL 150110101, FA Gundam 460010103, Zaku I Gerald 480020101 |

A row with an unknown id spawns nothing in OB. These rows are the projectiles
that cannot work today.

## The VSTG conversions keep the class ids

For the 13 GVS units OB ships as VSTG conversions, every bulletparam row
(256 rows) keeps its GVS class id in VSTG's OB table. OB's exe therefore carries
the classes VSTG built for those GVS units under the GVS ids.

## Ports of units OB ships in its own version (99)

`projectile_semantics.py` compares each class id of the port with the OB unit
of the same id: 389 class uses are generic, 233 are classes the OB unit fires
too (same class, very likely the same weapon), 9 are classes the exe has but
the OB unit does not use (Qubeley funnels 30030101 / 30030102 / 30030105 /
30030107, Sazabi funnels 170020103 / 170020104, Providence 200030104 /
200030106, ...), 2 are missing ids.

So most special weapons reach a class; what the class does with the GVS row and
the GVS unit code is the open question. Before this work the GVS library
script drove them; the ports now run the OB library (P3), which is the script
side VSTG paired with these classes.

## AI in-game check (2026-12-07)

Sazabi port 1017002001: loads, the full input sweep runs without a crash, beam
shots and an effect at the target show on the special-shot sheet; whether the
funnel automata fly could not be told apart at the 7 fps background frame rate
(no `[ProjectileHook]` line: these classes are native, not hooked).

## What a full port of the GVS classes needs

1. GVS eboot: map class id -> class factory and vtable (the GVS dispatcher
   equivalent of `sub_14097E740`), dump the step code of the 10 missing ids and
   of generic 101.
2. Pair each with the OB class of the same archetype (the MBON pairing tools in
   EXVS2-POC `xDocs/MbMbonProjectile_research` do this for MBON) and generate
   an EXVS2-POC hook class that extends the OB base class, registered under
   the GVS id (the ProjectileHook already registers custom ids, e.g.
   `900500001`, `15010101`).
3. Data: rows keep their ids; the hook supplies the class.

Not done in this session (needs the GVS eboot IDB and a generated hook build).
Bosses (e.g. Alvatore funnels) are out of scope here.

## Second pass (2026-12-07 06:00-07:40)

| GVS class id (GVS class, eboot RTTI) | Rows | Now |
| --- | --- | --- |
| 101 | 11 | unchanged: the OB units of the same id use 101 on the same rows |
| 10050103 Gyan | 1 | 10050102, the OB Gyan's class for the same row |
| 460010103 FA Gundam | 3 | 100 FreeFall, the OB unit's class for the same rows |
| 20150101 Hizack `AssistSp` | 1 | 725182805 `502ZGUNDM_015HIZACK_001_AssistSp` (same class in OB) |
| 140240101 Alvaaron `FangLaser` | 6 | 1845052806 `614GNDM00_002ALVTRE_001_FangLaser` (same class in OB) |
| 150110101 ReZEL `DummyBalloon` | 10 | 170070103 `017GYAKCH_007NGLRFF_001_DummyBalloon` |
| 480020101 Zaku I Gerald `ThrowSmoke` | 1 | 180060104 `018GGUNDM_006SHINIG_001_ThrowSmokeGrenade` |
| 20120101 Methuss `NotifyRepair` | 6 | unchanged: VSTG's OB Methuss keeps this id too (OB exe lacks it) |
| 20110102 / 20110103 Rick Dias `BinderThrow` / `BinderThrowShot` | 3 | open: GVS-only, no OB class |

Tools: `missing_class_rows.py` (OB partner rows), `remap_bullet_classes.py` (class field
only, read-back of every row). Runtime check: EXVS2-POC now logs `class id N has no OB class`
once per id when the dispatcher returns its default registration.
