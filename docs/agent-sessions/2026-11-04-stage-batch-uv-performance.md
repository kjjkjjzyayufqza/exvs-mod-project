# Stage batch UV animation performance

## Problem and evidence

kjjkjjzyayufqza's `stage_batch.py build --all --jobs 8` completed 155 stages successfully, but took
2763.4 seconds wall time and 20809.7 cumulative stage seconds. Existing logs at
`local-note/stage-batch/work/full-build-20261104.log` and per-stage `result.json` files showed
18098.26 seconds in MB/MBON `port`. File timestamp gaps between material output and UV animation
output accounted for 16343.19 seconds across 111 animations. All stage effects together took
8.92 seconds. FORCE cumulative work remained close to the October baseline.

`uv_scroll::reduce` tested every successively longer segment by rescanning all intervening
frames. A straight 36001-frame track therefore needed approximately 648 million frame checks.
The same UvScroll was also recomputed for multiple materials.

## Change

- Check the full segment first with the exact existing f32 interpolation/error predicate.
  If it fits the existing 1/1024 UV tolerance, keep its two endpoints in one pass.
- Retain the previous greedy reducer for curves that do not fit a single segment.
- Reuse encoded track bytes for identical UvScroll values within one model animation.
  Material order, one-buffer-per-material indexing, duration and tolerance remain unchanged.
- Rebuilt `src-tauri/target/debug/mbon_tool.exe stage-port`, already used by the original command.
  No batch flags or game deployment were changed.

The required compilation check also exposed two existing warnings. Removed unused production
imports from `effect_folder.rs` (the three constants needed by tests are imported in its test
module), and removed the unused NativeToneRecord.tail_offset field and assignments.

## Validation

`cargo check --lib --bins`: passed with zero crate rustc warnings. Dependency future-compatibility
notices remain unchanged. `cargo build --bin mbon_tool`: passed.

The library test target was blocked by existing effect-folder tests referencing the removed
`EfxbnEffectSummary.meta_parsed` API. No unrelated effect schema rewrite was attempted. Compiled
the actual `uv_scroll.rs` as an isolated Rust test target using the existing ssbh_lib dependency:
both the 36001-frame linear test and nonlinear turn/step test passed.

`tmp/stage-build-performance-20261104/benchmark.py` ran three complete source pipelines in an
isolated temporary work root, including their existing semantic gates. Original work directories
and delivered packages were preserved. All 353 files and all three package byte streams matched
the original successful build.

| Case | Previous full-batch stage seconds | New isolated stage seconds | Package bytes |
|---|---:|---:|---|
| MB Angel Halo | 1005.0 | 11.718 | identical |
| MBON Guiana Highlands | 1112.5 | 11.187 | identical |
| FORCE Megallanica | 31.6 | 10.125 | identical |

The old measurements came from eight concurrent workers; the new measurements were sequential.
FORCE does not use the changed UV reducer, so its timing difference is not attributed to this
optimization. No new 155-stage full-batch duration is claimed.

Machine-readable evidence: `tmp/stage-build-performance-20261104/report.json`.
