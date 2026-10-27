# MBON mod folder (eboot loader patch)

PS4 MBON (CUSA15006) gets the same priority mod folder as GVS
([`mission-scripts.md`](mission-scripts.md) sections 7-9): a patched eboot opens
`/app0/mod/XX/HASH.bin` first and the stock `/app0/archives/XX/HASH.bin` only when
the mod file is absent. A repacked archive is dropped into `mod\` with its stock
name; the stock archives stay untouched.

Tool: `tools/mbon_eboot_mod_loader.py`. Evidence grade: E2 (IDA + disassembly of
the built block); confirmed in game (section 5). The same eboot also fills the
HUD lip-sync column of the unit asset table for NPCs and battleships (section 6).

## 1. Binaries and address mapping

| File | Size | SHA-256 |
| --- | ---: | --- |
| `eboot.bin` (stock) | 28 876 316 | `43076693e51fe992afd04b866d30ff02379463aea974ba33f8350134d19dc945` |
| `eboot.bin` (loader patch only, 2026-10-27) | 28 876 316 | `1830041271c55e4ecc8dde12ed6c475887300f1cfff4242324cc6355b1a41e72` |
| `eboot.bin` (loader patch + HUD lip-sync fill, section 6) | 28 876 316 | `2faf0aca5e71c99fb1a7dda5922d02e7e2dd0134dd9ef30a77d8c5ec6915b6a9` |

SELF entry 1 carries program header 0 (the RX text, vaddr 0, unencrypted,
uncompressed) at SELF offset `0x91F0`, so text address `V` is at `eboot.bin`
offset `0x91F0 + V` (ELF offset `0x4000 + V`). The IDB of the local unit-port
research (`mbon_eboot_named.i64`, ELF from `self_to_elf.py`) uses the same text
addresses.

## 2. The loader

`VDK::DEV::DplLoaderCommon::CFhm2BinderImpl` at text `0x3374F0` (IDA names it
`vptr_write0` after the RTTI pass) is the only code that forms an archive path,
exactly like GVS `sub_515A70`:

1. `eax = *(u32 *)(base + 0x70 * index + 0x1A0)` is the archive hash, kept at
   `[rsp+0x110]`.
2. The 32-byte template `/app0/archives/__/________.bin` (`0xBCC1A0`, its only
   reference) is copied to `[rsp+0x180]` with one `vmovups ymm0`.
3. Bucket and digits come from `"0123456789ABCDEF"` (`0xC3A650`): template bytes
   15-16 the top byte, 18-25 the eight digits, upper case.
4. The open attribute `[rsp+0xC0..0xF0]` is zeroed, `[rsp+0xD8] = 0x48100`, the
   handle `[rsp+0x100] = 0`, then `sceFiosFHOpenSync(attr, &handle, path, NULL)`
   (PLT `0xB90920`) at `0x33772F`. The return value is not checked; the next
   instruction (`0x337734`) reads the handle.
5. The 32-byte header is read into the same path buffer, then the table of
   contents and every member. No size or digest table exists outside the archive,
   so a modded archive of any size loads.

## 3. Patch

Replaced block: `0x33761A`-`0x337734` (282 bytes), from the hash load to the end
of the open call. The new code (220 bytes + `nop`):

1. `ebx = 0` (first attempt: mod path).
2. Attempt: zero the attribute, set the flags word and the handle to 0, then
   build the path in `[rsp+0x180]`:
   * mod attempt: `"/app0/mo"` + `"d/"`, then `XX/HASHHASH.bin\0`;
   * stock attempt: copy the template and fill the same slots.
   Digits: a loop over the eight nibbles of `[rsp+0x110]` through the hex table;
   the bucket is the first two digits.
3. `sceFiosFHOpenSync(rsp+0xC0, rsp+0x100, rsp+0x180, NULL)`.
4. Mod attempt: when the call returns 0 and the handle is non-zero, continue at
   `0x337734`; otherwise `ebx = 1` and repeat step 2 with the stock path.

Audit (checked by the tool before it writes anything):

* No branch of the function (`0x3374F0`-`0x33852A`) lands strictly inside the
  block; the block starts at the join label `loc_33761A`.
* The stock block holds exactly one call (`0xB90920`) and the RIP load of the
  template.
* The stock block clobbers `eax`, `ecx`, `edx`, `esi`, `edi`, `r8`-`r11`, `bl` and
  `ymm0`. The new block uses only these plus `rbx` (callee-saved across the call,
  dead after the block because the stock code already overwrote `bl`). `r13`
  (the binder) and the frame are untouched.
* The path buffer is only read again as the header buffer after the open.

## 4. Use

```powershell
python tools\mbon_eboot_mod_loader.py E:\shadps4\PKG\CUSA15006 tmp\mbon-eboot-mod            # build only
python tools\mbon_eboot_mod_loader.py E:\shadps4\PKG\CUSA15006 tmp\mbon-eboot-mod --install  # also install
```

`--install` keeps the stock eboot as `eboot.stock.bin` (later runs patch from that
copy), writes the patched `eboot.bin` and creates `mod\`. The patched eboot is a
modified game binary and never goes into git.

Host layout:

```text
E:\shadps4\PKG\CUSA15006\archives\XX\HASH.bin   stock, untouched
E:\shadps4\PKG\CUSA15006\mod\XX\HASH.bin        mod files, loaded first
```

The MBON workspace writes this layout directly: `mbon_tool repack <package>
--mod-root E:\shadps4\PKG\CUSA15006\mod` (and the workspace page's mod folder)
now produce `<mod>\XX\HASH.bin`, as GVS does (`crates/mbon/src/package.rs`
`repack_targets`, `ps4_common::workspace::mod_bucket_path`). Restore the stock
game by copying `eboot.stock.bin` over `eboot.bin` or by emptying `mod\`.

## 5. In-game test plan (pre-registered)

| # | Change | Prediction | Falsifier |
| --- | --- | --- | --- |
| 0 | Patched eboot, `mod\` empty or renamed | Boots and plays as stock | Crash, missing assets, or a load stall |
| 1 | The roster mod archives in `mod\` ([`mbon-roster-mod.md`](mbon-roster-mod.md)) | The added units appear in Free Battle | Stock roster shown (mod file not opened) |
| 2 | Remove the files again | Stock roster returns | Load failure |

Results: test 1 passed in the roster mod's runs (the log opens the four mod files
from `mod\` and every other archive from `archives\`).

## 6. Second change: HUD lip-sync column of the unit asset table

The same tool also edits data, not code: in the unit asset table (`0xF0CE60`,
356 rows of `{id, 14 archive hashes}`) every c12 (`row + 0x30`) that is
`0xFFFFFFFF` becomes `E21416F4`, the empty `KPKP` lip-sync table of the playable
unit 30011 (checked by the tool: one-file FHM, `KPKP`, 0 rows). 106 rows change:
the 97 NPCs and the battleships 60011-60091. The battle HUD
(`GAM::CInstanceHandle_FrameworkHud::vf4`) loads c12 of every battle participant
without testing for `0xFFFFFFFF`; for such a unit the archive size lookup fails,
`memalign(16, 0xFFFFFFFF)` never succeeds and the battle load waits forever. Stock
battles never contain these units, so the change only matters for units the
roster mod makes selectable. Research and trace:
[`mbon-roster-mod.md`](mbon-roster-mod.md) section 11.

```text
block: 220 code bytes + nop padding, one open call site
HUD lip-sync: c12 of 106 units set to E21416F4 (unit 30011)
```

The installed eboot differs from the stock one in 693 bytes (the loader block and
424 bytes of table cells).
