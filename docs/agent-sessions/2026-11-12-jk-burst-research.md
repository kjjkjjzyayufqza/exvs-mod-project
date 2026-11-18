# Captain Jegan OB Burst research

**Date:** 2026-11-12 (Asia/Shanghai)  
**Status:** E1 current source/binary analysis; E2-supported static diagnosis; no E3 gameplay validation.

## Requested result

Analyze the friend's NPC-derived Captain Jegan resources under `E:/XB/jk` against OB RX-78-2, use project MSC/local-note research and OB Wiki, and write a comprehensive English implementation report. This task does not request resource edits, repack/deployment, or game operation.

Primary deliverable: [full_burst_implementation_report.md](E:/XB/jk/full_burst_implementation_report.md). It links the five technical/gameplay evidence notes in the same directory and links back to this session. Original-input manifest and decoding outputs are under `E:/TAURI_PROJECT/tmp/jk-burst-research`.

## Material findings

- Target `2.c func_879` unconditionally calls `func_295(0x6)` before its separate `func_907` maintenance callback. The helper selects `0x2710` and calls `sys_52(4, argument)`.
- Recorded OB handler `local-note/mbon-unit-port/P4-msc/ob_handlers/sys_52.c:30–34` queues negative `argument/100.0`; this is a recurring minus-100-percentage-point request. Fresh stock OB NPC contains the same suppression. Working RX's corresponding update hook is empty.
- Target characterparam has all 197 fields. Event-delta values `18` and `0.5` match verified OB RX. Other nonzero event buckets exist, but their dealt/taken labels are unresolved.
- Target common activation, reverse transition, recovery, and reinitialization source remains present. Decompiled `1.c` texts match; target/RX `1.cscex` binary global-count headers differ.
- Target Burst Attack input selects `0xF5F21169`, the common air-idle fallback. A real target-specific finisher remains separate work.
- Two referenced common recovery motion Runtime IDs resolve to actual nonempty files in the supplied composite motion package. This is resource-presence proof only.
- Same-name GX27 Param is a different revision payload; use fresh `E:/OBHK0.3_v27` RX reference. All three named RX MSC payloads match fresh OB extraction.

## Scope and evidence

Surveyed 41 MSC catalog clusters; focused documentation screen covered 606 docs and 460 local-note Markdown files. Owner notes, not every document line, were read. Recorded OB native evidence was used; no fresh live IDA or game run was claimed. Public OB Wiki supplies gameplay requirements, not native ABI identities.

Input boundary: 333 original files, 46,771,963 bytes. All original assets remain research inputs. A final documentation/link/source-assertion and original-hash check is recorded below when complete. No existing source code, game resource, Param or archive is intentionally changed by this task.

## Next implementation experiment

If implementation is requested, first remove only the recurring `func_295(0x6)` call in target `func_879`, preserving `func_907`. Preserve all native event accounting and common Burst logic. Use mandated AI blocks and the runnable legacy MSC toolchain, then verify packed readback and the actually loaded resource before testing.

H: inherited per-frame subtraction blocks normal gain. P: its removal permits durable native resource growth after isolated eligible damage events. F: verified suppression-free bytecode still shows no retained native gauge movement in repeated dealt-only and taken-only trials. Follow remaining writers/controller ownership if falsified; do not compensate with arbitrary positive gauge or copied donor coefficients.

Full acceptance includes all selected types, half/full and escape, weapon refresh, team/C/Cross behavior, delayed exit, interruption, destruction/respawn, repeat activation, and the separately designed finisher. No part of that matrix has been battle-tested in this session.

## Final verification

PASS: 7 report/session documents checked; 61 local links resolved; evidence-grade headers and balanced fences checked. All 333 original asset files (46,771,963 bytes) retain their recorded SHA-256. The target negative-writer/native-handler relationship and two recovery motion payload references passed scoped assertions. Verification record: [report_verification.json](E:/TAURI_PROJECT/tmp/jk-burst-research/report_verification.json). No game run, asset edit, repack or deployment occurred.
