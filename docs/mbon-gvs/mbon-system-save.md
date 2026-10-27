# MBON system save (`memory.dat`): format, decryption and repair

PS4 MBON (CUSA15006) keeps its whole system save in one 2 MiB "save data
memory" file. This page records how the format was worked out (IDA on the MBON
eboot, checked against three real saves), the exact layout, the encryption and
digest, how the game reads and writes it, the blocks the unit select uses, the
tool `tools/mbon_save.py`, and the repair of a save whose remembered unit
crashed the battle load after the roster mod's first run
([`mbon-roster-mod.md`](mbon-roster-mod.md) section 10).

Evidence grade: E2 for the layout and codec (writer, reader and HMAC code read in
IDA; decode + digest + byte-exact re-encode on three saves); E1 for the meaning
of the selection record words (data only). Addresses are MBON eboot text
addresses (IDB `local-note/mbon-unit-port/ida/mbon_eboot_named.i64`; the RTTI
naming pass gives some functions misleading names such as
`nu::DateTime::vptr_write0` for the save writer).

## 1. Where the file is

shadPS4 (the build used for these tests) mounts `/savedata0` from:

```text
E:\shadps4\user\home\1000\savedata\CUSA15006\sce_sdmemory\memory.dat              2 097 152 bytes
E:\shadps4\user\home\1000\savedata\CUSA15006\sce_sdmemory\sce_backup\memory.dat   copy made by shadPS4
E:\shadps4\user\home\1000\savedata\CUSA15006\REPLAY\info.dat                       replay index (not covered)
```

Log lines that show it (boot run of 2026-10-27 23:31):

```text
[Kernel.Fs] (sdRead) fs.cpp:160 Mount: Mounted '/savedata0' -> 'E:\shadps4\user\home\1000\savedata\CUSA15006\sce_sdmemory'
[Kernel.Fs] (sdRead) open: opened /savedata0/memory.dat ... size = 2097152
[Lib.SaveData] (shadPS4:SaveData:BackupThread) save_backup.cpp:149 BackupThreadBody: Backing up the following directory: E:\shadps4\user\home\1000\savedata\CUSA15006\sce_sdmemory
```

* `E:\shadps4\user\savedata\1\CUSA15006\...` also exists but is a stale copy of
  an older shadPS4 build (last written 2026-02-08). The first search for the unit
  id looked there and found nothing; always take the path from the `Mount:` log
  line.
* `sce_backup\memory.dat` is written by the emulator's backup thread, not by the
  game. It holds the same payload encrypted with an older seed (section 4), so
  every byte differs from `memory.dat` (455 181 of 2 097 152 bytes did).

## 2. How the format was found

1. **Plain search fails.** Searching for unit 80035 as `A3 38 01 00` (LE) and
   `00 01 38 A3` (BE) found nothing, first in the stale copy, then in the real
   `memory.dat` and its `sce_backup`.
2. **The file is encrypted.** The used part is `0x6F91C` bytes (the rest is zero
   padding). Its byte entropy is 7.9996 bits per byte, so the payload is
   encrypted or compressed. The first 64 bytes of `memory.dat`:

   ```text
   56734e67 00000200 d8f80600 83d30d7f 00000000 a328ba3b 16a2a9f3 63a36cc1
   6e263df0 06dde2b8 44d81ab0 7f30129e badf034c 101c9aad bfb66047 ac0943b3
   ```

   Read as LE words: `0x674E7356` ("VsNg"), `0x00020000`, `0x0006F8D8` (456 920),
   `0x7F0DD383`, then 48 random-looking bytes from `0x14`. `0x44 + 456 920 =
   0x6F91C`, the used length, so `0x6F8D8` is the payload size and the payload
   starts at `0x44`.
3. **Find the writer by the magic.** IDA `find` for the immediate `0x674E7356`
   has one hit, `0xB1D63` (`mov rax, 20000674E7356h`), inside
   `nu::DateTime::vptr_write0` (`0xB1C30`, size `0x609`). It builds the file and
   starts the `SaveThread`; it is the save writer.
4. **Read the writer** (section 5): header words, a 48-byte digest at `0x14`
   from `sub_E0`, a copy of the 456 920-byte live save image from `0x1B5D8D0` to
   `+0x44`, then an XOR loop with an xorshift128 generator seeded from the
   header word at `0x0C`.
5. **Identify the digest.** `sub_E0` is `lea r9, 0x1200258; jmp sub_110`, so
   `sub_110` is a generic HMAC and `0x1200258` a hash descriptor (section 6). Its
   init function loads the SHA-384 initial hash value and its length function
   returns 48: HMAC-SHA384 keyed with the 4 seed bytes.
6. **Find the readers.** `xrefs_to(0xE0)`: `0xB1DC2` (writer), `0xA37A7` in
   `sub_A3530` (boot loader) and `0xA462C` in `sub_A44B0` (second reader). Both
   readers use the same keystream and digest (section 7).
7. **Verify on real files.** A Python port decodes `memory.dat`,
   `sce_backup\memory.dat` and the stale copy; for each one the HMAC-SHA384 of the
   decoded payload equals the stored 48 bytes (HMAC-SHA256 / SHA-512 / SHA-1 /
   MD5 do not), and re-encrypting the decoded payload with the stored seed gives
   the input file back byte for byte.
8. **Find the unit id.** In the decoded payload 80035 (`A3 38 01 00`) occurs once,
   at payload offset `0x630`, the start of block `948563D4` (section 8).

## 3. File layout

All words little-endian.

| Offset | Size | Content |
| --- | ---: | --- |
| `0x00` | 4 | magic `0x674E7356` (bytes `56 73 4E 67`, "VsNg") |
| `0x04` | 4 | version `0x00020000`; the boot reader refuses values above `0x20000` |
| `0x08` | 4 | payload size, `0x6F8D8` = 456 920 |
| `0x0C` | 4 | seed (new for every save, section 4) |
| `0x10` | 4 | 0 |
| `0x14` | 48 | HMAC-SHA384 of the **plain** payload, key = the 4 seed bytes (LE) |
| `0x44` | 456 920 | payload, encrypted (section 4) |
| `0x6F91C` | rest | zero padding up to 2 097 152 bytes |

The writer allocates `0x6F91C` bytes (`operator new[](0x6F91Cu)` at `0xB1C7E`),
zeroes `0x10..0x44` with two `vmovdqu` stores, writes the magic and version with
one 64-bit store at `0xB1D6E`, the seed at `0xB1D72`, the size at `0xB1D99`, and
copies the live save image with `memcpy(buffer + 0x44, 0x1B5D8D0, 0x6F8D8)` at
`0xB1D91`.

## 4. Seed and keystream

The cipher is a word-wise XOR with Marsaglia's xorshift128. The state comes from
the seed with three "x ^= x >> 7" steps and four constants:

```python
MASK = 0xFFFFFFFF

def keystream_state(seed):
    a = seed ^ (seed >> 7)
    b = a ^ (a >> 7)
    c = b ^ (b >> 7)
    x = (a ^ 0x1CD9E3F0) & MASK
    y = (b ^ 0x8187AB18) & MASK
    z = (c ^ 0xD0CF11E0) & MASK
    w = (c ^ (c >> 7) ^ 0x2FD) & MASK
    return x, y, z, w

def xor_payload(payload, seed):          # encrypts and decrypts
    x, y, z, w = keystream_state(seed)
    out = []
    for word in u32_le_words(payload):
        t = (x ^ (x << 11)) & MASK
        x, y, z = y, z, w
        w = (w ^ (w >> 19) ^ t ^ (t >> 8)) & MASK
        out.append(word ^ w)
    return out
```

Code that matches it:

* Writer `0xB1DC7`-`0xB1E4B`: derives the state from `[buffer+0xC]`, then the
  loop `0xB1E25`-`0xB1E4B` XORs dwords 17 to 114 246 of the buffer (the index
  runs from `0x3FFFFFFFFFFE41CA` to -1 against base `114247`, that is
  `-114 230` dwords = `-456 920` bytes, so exactly the payload). The XOR runs
  **after** the HMAC call, so the digest covers the plain payload.
* Boot reader `0xA3706`-`0xA377A` and second reader `0xA458E`-`0xA45FA`: the same
  derivation and loop over the payload they just read.

The seed itself comes from a global xorshift128 generator (state dwords at
`0x271C5A0`, `0x271C5A8`, `0x271C5B0`, `0x271C5B8`; IDA types them as
`Elf64_Rela` fields of `stru_271C590` / `stru_271C5A8`) and the last seed is kept
in `dword_1BCD1DC`:

* first save of a boot (`dword_1BCD1DC == 0`, `0xB1C86`): the state is derived
  with the same formula from a 64-bit date-time value returned by
  `nu::DateTimePlatform::vptr_write0` (`0x2EAB70`);
* later saves: the stored state is used;
* then one xorshift128 step (`0xB1D25`-`0xB1D84`); its output is the new seed,
  written to the header, to `dword_1BCD1DC` and back into the state.

So each save has a different seed, and the emulator's backup copy (made from an
earlier save) has a different one again. Seeds seen: `7F0DD383` (`memory.dat`),
`48A8F765` (`sce_backup`), `01B2B591` (stale 2026-02 copy). A repaired file can
keep its old seed: the reader only checks the digest.

## 5. The writer (`0xB1C30`)

1. Return at once when the save manager `qword_1DCE970` is null.
2. Allocate and zero the `0x6F91C`-byte buffer.
3. Draw the seed (section 4); write magic, version, seed; copy the live image.
4. `sub_E0(&seed, 4, buffer + 0x44, 0x6F8D8, buffer + 0x14)`: HMAC-SHA384 of the
   plain payload into the header.
5. XOR the payload with the keystream.
6. Pick the title text (`TXTID_SAVEDATA_TITLE` or `TXTID_SAVEDATA_TITLE_LITE`,
   chosen by a virtual call on `qword_1DCE7F0`) and the subtitle
   `TXTID_SAVEDATA_SYSTEM` (fallback literal "SYSTEM DATA").
7. Create a thread object named `SaveThread` (entry `sub_B2240`), hand it a copy
   of the buffer (`operator new[](0x6F91C)` + `memcpy`), start it
   (`sub_B3D860`) and free the local buffer.

The log shows these threads: `RunThread: Running thread SaveThread` at 23:31:55.83
in the boot run, right before the select loaded its assets.

## 6. The HMAC (`sub_E0` / `sub_110`, descriptor `0x1200258`)

`sub_110(key, key_len, data, data_len, out, descriptor)` is RFC 2104 HMAC over a
descriptor of function offsets:

| Descriptor word | Value | Function |
| --- | --- | --- |
| `+0x00` | `0x100` | identifier |
| `+0x08` | `0xF0` | block size: `mov eax, 80h; ret` (128) |
| `+0x10` | `0x100` | digest size: `mov eax, 30h; ret` (48) |
| `+0x18` | `0x380` | one-shot hash (used for keys longer than a block) |
| `+0x20` | `0x430` | init: loads the 64-byte IV from `0xB92F40` |
| `+0x28` | `0x470` | update |
| `+0x30` | `0x930` | final |

The IV at `0xB92F40` starts `D8 9E 05 C1 5D 9D BB CB 07 D5 7C 36 2A 29 9A 62`, that
is `0xCBBB9D5DC1059ED8`, `0x629A292A367CD507`, ...: the SHA-384 initial hash
value. Inner pad: the key block is XOR-ed with `0x36` (`0x240`, 32-byte AVX path
with the constant at `0xB92F00`); outer pad: the same block is XOR-ed again with
`0x6A` (`0x300`, constant `0xB92F20`), and `0x36 ^ 0x6A = 0x5C`, the standard
outer pad. Python: `hmac.new(seed.to_bytes(4, "little"), plain, hashlib.sha384)`.

## 7. The readers

### Boot loader `sub_A3530`

Runs during boot while the save manager state is 2 or -1.

1. `sceSaveDataGetSaveDataMemory2` reads the 68-byte header (offset 0, size
   `0x44`).
2. Byte 0 is not `'V'`:
   * all four magic bytes are 0 (empty save memory): write a fresh save with the
     writer (`0xA362F`), status 0;
   * anything else: status 3.
3. Byte 0 is `'V'` but bytes 1-3 are not `"sNg"` (`0xA3660`): status 3 (the
   status is preset to 3 at `0xA35F3`).
4. Otherwise allocate the payload size from the header, read it from offset
   `0x44`, decrypt it in place, compute HMAC-SHA384 with the header seed
   (`0xA37A7`) and `memcmp` 48 bytes with header `+0x14` (`0xA37C8`):
   * digest mismatch: status 3;
   * version word above `0x20000` (`0xA37E0`): status 2;
   * else `sub_B0580(payload)` imports the blocks into the live image at
     `0x1B5D8D0`; a negative result gives status 2, otherwise status 0 or 1
     (non-zero import result).
5. Status 0 / 1: `sub_A15C0`, `sub_B2250`, then the boot continues with
   `SEQ::CSeqBootSetupReplayData::vptr_write0` (`0xA5360`).
   Status 2: a save-data dialog with the text `TXT_DIALOG_SAVE_DATA_VERSION`.
   Status 3: `sceSaveDataDialogOpen` with system message type 11 (broken data).
   Both dialogs continue in `sub_A57C0`.

Consequences for edits: the payload may change freely as long as the digest is
recomputed with the header seed; the version must stay `<= 0x20000`; the size
word must describe the payload the importer reads. `sub_B0580` (the block
importer) was not analysed beyond its return value.

### Second reader `sub_A44B0`

Reads a header at `0x1BCD1E0` (version `0x1BCD1E4`, size `0x1BCD1E8`, seed
`0x1BCD1EC`, digest `0x1BCD1F4`) and payload at `0x1BCD224` (= header + `0x44`)
that another path filled. It first writes the current save (calls the writer at
`0xA4566`), then decrypts and checks the second copy the same way (`0xA462C`,
`memcmp` 48 at `0xA4657`, version `<= 0x20000`). On success it imports it with
`sub_B0580`, resets two blocks of the live image (block `63601234` gets 0x60
bytes from `sub_A4CD0`, block `DA168BDA` gets a 0 word) and opens a message
dialog `TXTID_CONFRIM_UPDATE_SAVEDATA` (fallback "Update SaveData."); on failure
it calls `sub_A49B0`. Which flow fills the second copy was not traced.

## 8. Payload: block registry and the blocks the select uses

The payload is the live save image at `0x1B5D8D0`. It starts with a registry:

* `+0x00` u32: 15 in both the current and the 2026-02 save (meaning unknown).
* `+0x04` u32: 23, the number of used entries; in both saves exactly the first 23
  of the 64 slots are non-zero.
* From `+0x08`: 64 slots of 24 bytes `{u32 hash, u32 size, u32, u32, u64
  offset}`; the offset is relative to the payload start.

`sub_D7790` is the lookup for one block (hash `0x26ADCC2E`): 64 unrolled compares
of the hash word of each slot from `0x1B5D8D8` to `0x1B5DEC0` (`(0x1B5DEC0 -
0x1B5D8D8) / 24 + 1 = 64`); it returns `0x1B5D8D0 + slot.offset`. Other blocks
have their own copies of the same lookup (for example `sub_A44B0` for `63601234`
/ `DA168BDA`). `mbon_save.py` scans the slots counted by `+0x04`.

Registry of the user's save (2026-10-27):

| Entry | Hash | Size | Words | Offset |
| --- | --- | ---: | --- | ---: |
| `0x008` | `DF2DD65A` | `0x28` | 1, 1 | `0x608` |
| `0x020` | `948563D4` | `0xD8` | 1, 1 | `0x630` |
| `0x038` | `2C4E3691` | `0x34` | 1, 0 | `0x708` |
| `0x050` | `7CEC25BA` | `0x1` | 64, 0 | `0x73C` |
| `0x068` | `9A0C9D62` | `0x440` | 1, 1 | `0x77C` |
| `0x080` | `B6A2406D` | `0x390` | 1, 1 | `0xBBC` |
| `0x098` | `637AFB44` | `0x56000` | 1, 1 | `0xF4C` |
| `0x0B0` | `BC8A323B` | `0x3000` | 1, 0 | `0x56F4C` |
| `0x0C8` | `1E329A05` | `0x8` | 10, 0 | `0x59F4C` |
| `0x0E0` | `26ADCC2E` | `0x78` | 1, 1 | `0x59F9C` |
| `0x0F8` | `5F145472` | `0xF2E8` | 1, 1 | `0x5A018` |
| `0x110` | `B9B826A1` | `0x4E8` | 1, 0 | `0x69300` |
| `0x128` | `55947839` | `0x3618` | 1, 1 | `0x697E8` |
| `0x140` | `D8572DD7` | `0x2D0` | 1, 1 | `0x6CE00` |
| `0x158` | `B1E34B5D` | `0x8` | 1, 0 | `0x6D0D0` |
| `0x170` | `2066DE23` | `0x1800` | 1, 1 | `0x6D0D8` |
| `0x188` | `273B21DB` | `0x200` | 1, 0 | `0x6E8D8` |
| `0x1A0` | `E02F4451` | `0x2BC` | 1, 1 | `0x6EAD8` |
| `0x1B8` | `B9B10AC9` | `0x50` | 1, 1 | `0x6ED94` |
| `0x1D0` | `01D04140` | `0x820` | 1, 1 | `0x6EDE4` |
| `0x1E8` | `0E000C43` | `0x25C` | 1, 1 | `0x6F604` |
| `0x200` | `DA168BDA` | `0x4` | 1, 1 | `0x6F860` |
| `0x218` | `63601234` | `0x74` | 1, 1 | `0x6F864` |

The size column is the per-element size and the first word looks like an element
count (`7CEC25BA`: 64 x 1 byte; `1E329A05`: 10 x 8 bytes); the meaning of the
second word is not known.

### Block `948563D4`: free battle selection

Size `0xD8`. It starts with four 16-byte records, one per player slot:
`{u32 unit id, u32, u32, u32}`.

| Copy | Records |
| --- | --- |
| `memory.dat` (after run 1) | `(80035, 0, 101, 1)`, `(1011, 2, 101, 0)`, `(1011, 3, 101, 0)`, `(1011, 4, 101, 0)` |
| `sce_backup\memory.dat` (after run 1) | same |
| stale 2026-02 copy (never picked a unit) | `(1011, 0, 101, 0)` four times |
| `memory.dat` after the repair and run 2 (boss 80311 picked, seed `68708432`) | `(80311, 0, 101, 1)`, `(1011, 2, 101, 0)`, `(1011, 3, 101, 0)`, `(1011, 4, 101, 0)` |
| `memory.dat` after run 3 (battleship 60011 picked, seed `C339FA33`) | `(60011, 0, 101, 2)`, `(1011, 2, 101, 0)`, `(1011, 3, 101, 0)`, `(1011, 4, 101, 0)` |
| `memory.dat` after run 4 (battleships 60011 and 60041 played) | `(60041, 0, 101, 1)`, `(1011, 2, 101, 0)`, `(1011, 3, 101, 0)`, `(1011, 4, 101, 0)` |

The rest of the block (seen: `0, 2, 1, 2, 0, 2, 2, 2, 2, 4, 0, 4, 3148416367, 5,
12, 12, 1, 1, 0, 1, 1, 2, 0 ...`) was not decoded. Word 3 is 101 in every record,
the pilot id of unit 1011 (`character_list` field `AD37A40B`) and of the template
row the roster mod copied; words 2 and 4 are unknown (word 2 looks like a slot or
CPU index; word 4 was 1 for the boss picks 80035 and 80311 and for the
battleship 60041, 2 for the battleship 60011 and 0 for 1011). The select opens
with the cursor on record 0's unit. The game writes the save when a battle starts:
in runs 1 and 3 the save thread (23:31:55.83) or the file's modification time
(00:01:05.27) comes right before the VS / loading screen archive `DB00706C` and
the units' data, and in run 2 the save (23:54:10) came 10 seconds before
`CBattleApp` was created. Hovering a unit
loads no unit data ([`mbon-roster-mod.md`](mbon-roster-mod.md) sections 10-11).

### Block `26ADCC2E`: recently used units

Size `0x78` = 10 records `{u32 unit id, u32, u32 count}`. Read by
`sub_D7790` + `sub_11DE90` and shown by the first loop of `sub_4E2400` as an
extra select row (only when its third argument is set). `sub_11DE90` copies the
120 bytes and clears every record whose unit has a non-zero DLC id (field
`0x0643B30A`, `sub_42BB50(id, 105100042)`) that the DLC check (`qword_1DCD220`
`+9104` tree, value 1 or 2 = owned) does not pass; nothing checks that the unit is
in `character_list`. `sub_4E2400` skips records with count 0. The user's save
held `(27051, 1, 1)` and nine empty records after runs 1, 3 and 4, even after the
completed free battle with 60011 in run 4; which mode or event writes the history
is not known.

Consequence: a unit that ever reaches this history is shown in the select even
after it leaves `character_list`; excluding a unit from the mod does not remove it
from a save. Remove it with the tool before excluding a unit that was played.

### Block `DF2DD65A`

Size `0x28`; the user's save held `(20081, 0, 4902, 1, 1011, 0, 101, 0,
3221993621, 739433114)`. Not decoded.

## 9. Tool: `tools/mbon_save.py`

```powershell
python tools\mbon_save.py check  <memory.dat>
python tools\mbon_save.py decode <memory.dat> <plain.bin>
python tools\mbon_save.py replace-unit <memory.dat> <out memory.dat> <old unit id> <new unit id>
```

Every command first decodes the file, verifies the HMAC, re-encodes the unchanged
payload and requires the exact input bytes back, then prints the seed and the
four selection records. `replace-unit` sets every selection record whose unit is
`<old>` to `{<new>, word 2, word 3, 0}` (word 4 back to the value of the default
records), re-encrypts with the same seed and a new HMAC, decodes the result once
more and prints its records. It refuses a save without such a record. Errors
(wrong magic or version, size past the file, digest mismatch, missing block)
stop the tool; nothing is written then.

Checks run 2026-10-27: `check` on `memory.dat`, `sce_backup\memory.dat` and the
stale copy: digest ok and round trip ok for all three.

## 10. The repair of 2026-10-27

Situation: after the roster mod's first in-game run the save's selection record
0 held 80035 (Extreme Gundam, Dystopia Phase), whose battle load crashes the game.
The select opened with the cursor on it, and confirming it after a reboot crashed
again. The repair moves the remembered unit back to 1011.

1. Back up the whole folder (outside `CUSA15006` so the emulator does not see it):
   `E:\shadps4\user\home\1000\savedata\CUSA15006_backup_20261027\sce_sdmemory`
   (both `memory.dat` files, `sce_sys`). Only `shadPS4QtLauncher.exe` was
   running, not the game.
2. Repair both copies:

   ```powershell
   $S = "E:\shadps4\user\home\1000\savedata\CUSA15006\sce_sdmemory"
   python tools\mbon_save.py replace-unit $S\memory.dat $S\memory.dat 80035 1011
   python tools\mbon_save.py replace-unit $S\sce_backup\memory.dat $S\sce_backup\memory.dat 80035 1011
   ```

   Output: records before `(80035, 0, 101, 1), (1011, 2, 101, 0), ...`, after
   `(1011, 0, 101, 0), (1011, 2, 101, 0), (1011, 3, 101, 0), (1011, 4, 101, 0)`.
3. Compare the decoded payloads of the backup and the repaired file: only bytes
   `0x630`-`0x632` (unit id) and `0x63C` (word 4) differ.

Undo: copy `CUSA15006_backup_20261027\sce_sdmemory` back over
`CUSA15006\sce_sdmemory` (that puts the cursor back on 80035, which the current
mod no longer lists). Progress made after 2026-10-27 23:49 would be lost.

Result (run 2, shadPS4 log of 23:53:27): the game boots with the repaired save
without a crash, the user picks boss 80311 and a battle starts; the game then
writes its own save (seed `68708432`, 23:54:10), which `check` decodes with a
valid digest.

## 11. Open points

* Meaning of selection words 2 and 4, the rest of block `948563D4`, the second
  word of the registry entries, block `DF2DD65A`.
* `sub_B0580` (block import, version migration) and the flow that fills the
  second reader's copy at `0x1BCD1E0`.
* `REPLAY\info.dat` (140 080 bytes, read at boot) was not examined.
