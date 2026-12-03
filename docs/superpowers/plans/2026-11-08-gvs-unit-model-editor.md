# GVS Unit Model Editor Implementation Plan

> **For agentic workers:** Use subagent-driven-development for the independent tasks below.

**Goal:** Complete the GVS character package editing workflow with a separate entry, explicit format types, reusable editors, and verified GVS repacking.

**Architecture:** A GVS-only route owns a discriminated GVS session and package manifest. Shared SSBH, Param, and MSC components receive GVS data through explicit adapters. EXVS2 retains its existing default behavior and binary layouts. All GVS edits stay in the extracted character package; effect and sound references remain separate.

**Tech Stack:** React, TypeScript, Tauri v2, Rust exvs_gvs and exvs_ps4_common.

- [x] Add the separate GVS route/sidebar entry and a persistent path picker; remove the GVS entry from the EXVS2 model editor.
- [x] Complete member selection and the Param, MSC, motion, model, material, skeleton, texture and other-member editing workflow, with dirty-state protection and explicit GVS session types.
- [x] Reuse the SSBH viewport/editor and animation components through a typed GVS adapter; load selected assets rather than every motion clip.
- [x] Add GVS-only preflight validation, output path protection, atomic staging, archive re-read, metadata and member digest comparison; reject invalid output before replacing a destination.
- [x] Add targeted regression tests for route/type isolation, editing non-first members, and corrupted/changed GVS repacks. Run the scoped frontend tests, the scoped GVS Rust tests, and required warning-free debug cargo check.
- [x] Update the GVS editor documentation with final supported behavior and verification limits.

kjjkjjzyayufqza approved this architecture by requesting completion after the read-only assessment. No external publication, game launch, or modification of source game archives is part of this task. Real-file validation uses disposable copies under tmp/.

## kjjkjjzyayufqza's clarification: whole archive and complete TDD

The repack unit is the entire GVS character archive, including every model, Param, motion, MSC, helper, and unknown member. The output remains the original PS4 archive name under archives/XX/HASH.bin. A model-only subset is never a valid editor repack. Expand validation with a complete TDD regression matrix: structural metadata and all payloads, member ordering and identity, dependencies and supported codecs, original naming and format, corruption and path alias rejection, failed-stage destination preservation, and real-package round trips with edits across multiple groups. Record actual red/green results; implementation written before this clarification is identified as retrospective regression coverage.

## Acceptance

Completed: frontend 169/169; GVS validation 32/32; GVS library 47/47 and CLI 1/1; command-level native real-resource acceptance 5/5. Whole-project TypeScript check and debug cargo check --lib --bins passed. No project rustc warnings; Cargo reports existing dependency future-incompatibility notices. Real package tests executed without skips. Detailed local evidence: tmp/gvs-unit-model-editor/ACCEPTANCE.md. Coverage percentage and game runtime behavior are not claimed.

## kjjkjjzyayufqza's UI correction (supersedes the initial landing workflow)

The GVS unit editor must open immediately into the same Three.js editor page as EXVS2. There is no character-list landing page and no GVS workspace/mod-root setup screen. Both formats use one shared toolbar and 20/60/20 hierarchy/viewport/properties shell, with explicit type-based resource adapters. File actions open an extracted package folder or extract a selected original PS4 BIN to a chosen folder. Repack chooses the original HASH.bin destination in a save dialog when invoked. Param, MSC, texture and auxiliary editing remain available within the editor; the central viewport stays present. The stricter whole-archive GVS validation and original-format identity contract remain in force.
