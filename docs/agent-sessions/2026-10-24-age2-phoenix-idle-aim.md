# AGE-2 phoenix idle does not lock the head on the enemy

Date: 2026-10-24. Author test after the head-shell mount: 根本没用.
Grade: **E3-**. The structural checker can still pass. That pass is not this result.

## What was installed

`body_px` has no skinned vertices on `ATAMA` or `ATH_HEAD`. The head shell
`wep_head00` (`0x998168C8`, 881 vertices, all on `STICK`, mesh centered on the
origin) was parented to `ATAMA` jnttbl `0xE` at 100% scale from form-4
`func_892` and `func_896`. `func_1074` still mounts that shell on `CENTER_RT`
at 1% during one melee.

Neck Rotate payloads were not edited. Motion `0xF315CA20` stayed
`BEE66D5132A317D4E0811F602A1D4A11AC021F7251CD6DDE2C16F346630BC758`.
The MSC pack that contains this mount is `0x53B845B2`
`7262C2BC325F839735B7E229C09E642B05F2E2DC68CADD9E3090B12A3A05EE09`.
It also still has the earlier hover-entry clears and the `MUNE2` `-0x456`
offset. The author had already reported no idle lock before the shell mount.

## Why a child of ATAMA cannot be the missing piece

`docs/exvs-msc-syscall-4b-notes.md` only shows that a **child** of `ATAMA`
follows engine look-at. `KUBI` is the **parent** of `ATAMA`. The body neck
the author has been watching is the 20 `KUBI` vertices. Parenting
`wep_head00` to `ATAMA` does not rotate those vertices.

Form 0 uses the same fact: `body_normal` also has zero `ATAMA` / `ATH_HEAD`
skin, and the author says that form does lock. The two bodies share
`ATAMA` hash `0xE`, the same parent chain, and the same helper file.
So "phoenix had no mesh under `ATAMA`" does not explain why only form 4 fails.

## What is already falsified for this symptom

| Attempt | In game |
|---|---|
| Re-encode `KUBI`/`ATAMA`, or `MUNE2` only | No lock. Full recompress also slowed playback. |
| Splice AGE-2 `KUBI`/`ATAMA` Rotate buffers (registry N2) | Head bobbed while moving. Idle still did not lock. Restored. |
| Hover entry: `func_104`/`func_107`, `global152 = 0` | Movement bob gone. Idle still did not lock. Head still looked down. |
| Head shell on `ATAMA` | Author: 根本没用. |

Do not repeat these. Do not run `nuanmb_splice_neck_rotate` or
`patch_age2_phoenix_neck`.

## Publish form 0, keep script form 4 — E3-

Author: the body already faces the lock. Only the head does not.
`func_41` keeps script `global143 == 4` for clips, body and parts.
Field `0x17` is published as `0`. Field `0x26` is `1` while phoenix is active.
`0.c` `func_72` refuses flight on `global39 == 4` or field `0x26`.
`0.c` was compiled to `0.bscex` and `2.c` to `2.dscex`, then both were packed.
The installed `0x53B845B2.fhm2d` was extracted and those two files matched the
compiler output byte for byte (`0.bscex` SHA-256 prefix `1E79FA5E`,
`2.dscex` prefix `CDF8EA06`). `1.cscex` was unchanged.
Pack SHA-256
`F65033740D7C8B66873BC6C640C0DC94E9CA5F674A284977C90CAFDC685F51E8`.
Motion pack unchanged.

Author after that pack, 2026-10-24: 头是一样的. Idle still does not lock onto
the enemy. **E3-**. This was not a missed compile or a missed `fhm2d` pack.
Publishing field `0x17` as 0 does not turn the neck aim on. Do not repeat
this as the cure.
