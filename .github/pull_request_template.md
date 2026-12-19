## Summary

<!-- What does this change do, and why? -->

## Core architecture and UI style

Read `.cursor/rules/core-architecture-ui-style.mdc` first. Check every item that holds:

- [ ] Editors read only the unpacked plaintext workspace (`<route>/<name>/` + `_structure.json`) and names from `src/assets/fhm2d-name-map.generated.json`; no editor reads a `hash.fhm2d` archive directly and no second name table is added.
- [ ] Extraction stays an explicit action; nothing auto-extracts, chains "extract and open", or replaces an editor with an "extract it first" prompt.
- [ ] Packs are shown by plaintext name; no hash is used as a label, list identity, generated file name or main search key.
- [ ] 3D preview still uses `SsbhModelCanvas` with its existing materials, lights and the shared timeline.
- [ ] List clicks still open the row for editing; existing toolbar buttons stay in the header; shared shells (`WorkspaceNavigation` / `MainViewTabNav`, `workspace-pane-header`, `workspace-split`) are kept; no second tab repeats an editor's job, and browse / export-only tools live in MiscTools.
- [ ] Selection, active, button and link colours use theme tokens (`primary`, `muted`, `accent`, `border`, `secondary`), not fixed palette colours such as `sky-*`.

## Screenshots

<!-- Before / after screenshots for any layout, colour or interaction change. -->

## Checks

- [ ] `npx tsc --noEmit -p .`
- [ ] Tests that cover the change
- [ ] `cargo check --lib --bins` in `src-tauri/` with no warnings (Rust changes only)
