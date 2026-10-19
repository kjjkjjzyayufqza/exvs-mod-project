# B6 implementation — structured editors for other members

Status: implementation exit. Every row is blocked. No product code changed.

Date: 2026-10-18.

## Exit

- Tests added: none. The research exit forbids a field struct and an identity write of invented fields.
- Command: no B6 test was added. `cargo test -p exvs_gvs --offline --lib` is recorded on the B3 note for the nutexb test only.
- Behavior shipped, one line per row:
  - B6a SHLL: blocked, replace-only. No `_structure.json`, no field writer in `exvs_gvs`.
  - B6b jnttbl: blocked, replace-only. No field writer.
  - B6c nuhlpb: view-only, same as B3. No writer added.
  - B6d nudnbb: blocked, replace-only. No reader and no record size.
  - B6e hkt: blocked. No TAG0 record view and no writer.
  - B6f RGDL: blocked. Magic was read; record size and count were not.
  - B6g `AF AC AC B4`: blocked. No writer. B5 owns the reader.
  - B6h effect timeline: blocked, replace-only. The only timeline parser is Over Boost.
  - B6i nus3bank: blocked. `BC0158D5` was not opened and no codec writer exists.
- Files changed:
  - `docs/mbon-gvs/phases/B6-research.md`
  - `docs/mbon-gvs/phases/B6-implementation.md`
- Deviations: none. `replace_other_member` was not modified.
