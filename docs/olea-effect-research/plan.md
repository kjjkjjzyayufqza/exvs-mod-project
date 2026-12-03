# ALE → EFXBN work plan

State on 2026-10-19 (after session 6): the ALEO byte layout is complete for MB and MBON,
every element word has a consumer, the OB `SEfxElementData` is fully named, the field map
exists (`aleo-to-efxbn.md` §5) and the converter converts every MB pack.

## Direction (set by kjjkjjzyayufqza, 2026-10-19)

The goal is a **port with minimal changes**, not a faithful recreation of the PS3 look:

- convert each MB effect file to EFXBN with the smallest change that works in OB;
- where needed, adapt into or bridge to OB's own effects; a mixed MB / OB result is accepted;
- wherever an MB effect uses MB **common** resources (the shared `common` effect pack), the
  converted effect uses the **OB common** equivalents instead of ported MB copies;
- MB resources without an OB common equivalent are listed and decided with kjjkjjzyayufqza.

Consequences: research is ranked by what the converter needs. Exact PS3 render state and
shader calibration become approximations or documented losses.

IDA databases (isolated copies, `local-note/olea-research/ida/`): MB `GAME_final.elf.i64`,
MBON `CUSA15006_mapped.elf.i64`, OB `ob/vsac27_Release.exe.i64`. Start them with
`ida.exe -S"ida_gui_startup.py" -L"<log>" "<i64>"`; the MCP plugin registers them.

## Order of work

Phase A and C1–C5 are done (2026-10-19, session 5). Phase B is built and passes its static
gates on the whole MB corpus (session 6); what remains is kjjkjjzyayufqza's in-game test (B7), C6,
then D.

## Phase A — MB common → OB common

MB common pack: `FABAA98C` (`EIDX` owner `common`, 133 effects, 87 NUT, 50 NUD). Unit and
stage effects name its files directly (`eff_common_grow_001.nut` in Zong's effects). OB
common pack: `000common_000common_001` (322 EFXBN, 164 nutexb, 93 models) plus
`000common_006effout_001`.

Results: `common-resources.md`.

- [x] A1 Usage census: 3,928 of 5,179 non-common effects use common files; 73 / 87 NUT and
      38 / 50 NUD are used; no unresolved names.
- [x] A2 OB cross-pack references: yes, by hash alone (297 OB unit packs do it); nothing is
      copied.
- [x] A3 Texture match: 10 same-art pairs (3,534 of 8,026 uses), 3 recoloured, 13 similar,
      the rest without an OB equivalent. Two swaps onto `ring_001` were withdrawn in session 6:
      the boot package `0x1587139A` has `ring_001` as a model only (`common-resources.md` §2).
- [x] A4 Model match: one geometric match (`hit_001` = `line_001` at × 0.4); MB common models
      have no OB equivalent.
- [x] A5 Effect-level reuse: MB common effects are system effects; OB uses its own, they are
      not converted. Script / depiction references map by role (C6).
- [x] A6 kjjkjjzyayufqza's review (2026-10-19): recoloured and similar textures swap to OB; everything
      without an OB match (textures, models, the MB common EFXBN) goes into one shared pack
      (`common-resources.md` §6).

## Phase B — converter (minimal mapping)

Code: `src-tauri/src/ale_port/` (`aleo`, `curve`, `efx`, `resources`, `convert`, `cli`), CLI
`ale_port inspect | port | import`, tests `src-tauri/tests/ale_port_test.rs`. State and gate
results: `converter-design.md` §8.

- [x] B1 Design: `converter-design.md` (module `ale_port`, CLI `ale_port`, staging folder +
      import into extracted OB packs; shared pack = a folder in the boot common effect package
      `0x1587139A`, global group 128).
- [x] B2 Reader with both profiles; rejects anything the layout walker does not claim. The
      pack reader applies the game's `EIDX` registrar rule (skipped stale records).
- [x] B3 Element tree, field conversion, curves, texture parameters (`aleo-to-efxbn.md` §5).
- [x] B4 Unit-own resources: NTP3 → nutexb, NUD → effect model folder; common resources →
      OB common swaps (26) or the shared pack.
- [x] B5 EFXBN writer and gates: parse → rebuild byte equality on every file, key-array rules,
      reference resolution against the staged files and `0x1587139A`.
- [x] B6 Import into an extracted OB pack (textures → models → EFXBN, hash collisions
      rejected); run on a copy of `0x1587139A` under `tmp/`, not on kjjkjjzyayufqza's workspace.
- [ ] B7 In-game test by kjjkjjzyayufqza. Test delivery 2026-10-19 (session 7): MB African Desert
      with its stage effects + `0x1587139A` with the shared pack (`converter-design.md` §9).
      The first delivery crashed at boot (rows out of the packer's type order); fixed and
      redelivered in session 8, every pack checked with `ale_port check`. Second test
      (2026-10-19): boots, effects play; kjjkjjzyayufqza rates the likeness about 10%, "looks random".
      Loading passes, appearance fails (`in-game-tests.md`).
      Session 9 (2026-10-19): stage objects fixed (object pack alias, `docs/mbon-gvs/stage-port.md`
      9.2c); all 63 MB stages delivered, 24 with effects, packed with `mbon_tool stage-port rehearse`.
      Test 3 (African Desert): ~80%, two tanks missing (open). Test 4 (all MB): placements and
      effects ~70% right, some still slightly off; open items listed in `in-game-tests.md`.
- [ ] B8 Visual fidelity. Get an MB reference of the test spots and kjjkjjzyayufqza's description of
      the differences; compare `EFF_STAGE05_EXP_004` element by element (directed ring and ring
      height first), then the field rules shared by every effect (curve resampling, velocity ÷
      scale, colour factors, size / pivot, billboard and blend modes); fix, approximate or
      accept each finding with kjjkjjzyayufqza.

## Phase C — remaining research, ranked by converter need

- [x] C1 Depth / culling: the corpus never sets `w76 & 2` or `& 4` → z test on, z write off;
      `w76 & 0x80` on 69 elements → `cullingType` 1 (approximation, front / back not traced).
- [x] C2 Addressing: ALE `+0x20` and EFX `addressing_mode` share 0 wrap, 1 clamp, 2 mirror,
      3 border (MB `byte_F71D60` via `sub_4A8F1C`; OB `sub_1401777A0` → `sub_140086C30`) → copy.
- [x] C3 Frame step: the effect manager step `+0x1070` is 1.0 (`sub_605A8`), changed only by
      game-speed code → 1 update = 1 frame, as in EFX.
- [x] C4 Strips: EFX keeps at most 32 segments → `stripSegmentInterval = ceil(w4 / 32)`;
      `actionFlags 0x8000 / 0x40000000` are tail / head alpha fades, `extraFlags 0x80` stops
      new segments on a parent state; ALE has no such fields → clear. Tubes (`w5 > 2`) lost.
- [x] C5 Shading: `softParticleRange = w79` (same formula); env map `reflectionPower = w18`
      (both percent); specular exponent has no OB equivalent (OB default); × 2 → colour keys
      × 2; alpha test covered by OB's alpha < 0.01 discard; screen refraction dropped.
- [ ] C6 Effect triggers (MB unit scripts, stage placements, bullet depiction → OB
      depiction rows / scripts); needed to place converted effects.
  - [x] Stage placements: MB `eff` lines (`sub_98E648`, scheduler `sub_98AB30`) → OB EFFECT
        rows + the stage pack's effect folder `0/1`; `int` repeats via a variant EFXBN
        (`aleo-runtime.md` §5a, `aleo-to-efxbn.md` §8a, `ale_port stage`).
  - [ ] MB stage `obj` program parameters (`pid` / `ppm`; whether they start effects, e.g. on
        breakables, is not traced), unit scripts, bullet depiction.

## Phase D — closure

- [ ] D1 Update `report.md`, README status board, `research-log.md`, memory.
