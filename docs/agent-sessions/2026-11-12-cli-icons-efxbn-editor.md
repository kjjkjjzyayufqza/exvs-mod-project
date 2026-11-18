# CLI icons and EFXBN editor semantics

Scope: in-repository CLI branding and OB EFXBN editing/preview. No game resources,
original archives or running game processes were changed. Existing unrelated edits remain.

## Research applied

The local-note inventory contained 464 Markdown notes across `local-note/` and
`local/notes/`. Content matching selected the effect-related notes for this task;
unrelated motion, MSC and unit-port work was not treated as EFXBN evidence.

- `local-note/force-nz999-port/119-target-effect-json-roundtrip.md`: the actual
  production codec is `effect_binary.rs`; imported definitions use its existing
  eighteen named control lanes and native writer. Do not substitute a new schema.
- `local-note/force-nz999-port/evidence/effect-validator-native-semantics-20261102.md`:
  model payload metadata and registered resource IDs are different. Do not rewrite
  zero payload fields to filename CRCs. This task changes no archive registrations.
- `local-note/force-nz999-port/31-force-ob-shader-equivalence.md` and
  `common-projectile-effects-closure.md`: distinguish source conversion evidence
  from actual OB shader behavior. Source Force color scales, programmable blend
  programs, lifecycle and UV adaptations are not proof of OB rendering parity.
- `local-note/force-nz999-port/124-saber-effect-ob-conversion-gap.md` and
  `125-saber-candidate-semantic-closure.md`: a reopened, structurally valid target
  definition does not close material, attachment or stop-lifecycle behavior.
- `docs/agent-sessions/2026-11-04-unit-effect-spawn-regression.md`: calibrated
  authored spawn lengths must not be replaced from a source converter. The editor
  improvements leave every existing game EFXBN untouched.
- `docs/superpowers/plans/2026-08-16-efxbn-preview-fidelity-continuation.md`:
  model scroll uses its own U/V channels without the face/strip limit; face/strip
  scroll subtracts the limit once per native tick with a strict comparison.
- The existing OB-only shader extracts in `tmp/efxbn-preview/` provide the current
  expression evidence: `efxKineticParticleBillboard3rd.yyadorigi.hlsl` around
  lines 954–978 and `efxKineticParticleModel3rd.yyadorigi.hlsl` around 926–936.
  `efxSpawnParticleCommon3rd.yyadorigi.hlsl` around 373–448, 635–702 and 751–790
  separates form 7's position angles from its independently authored direction
  matrix. These local publisher shader extracts were not copied into tracked files.

## Delivered

- One shared MBON/GVS build script reads the default ICO from `tauri.conf.json`
  and links it into every binary in those packages. Main-package CLI binaries
  already receive the Tauri resource through `rustc-link-arg-bins`; their build
  now explicitly watches the icon. All 22 CLI Debug executables were rebuilt,
  including feature-gated legacy tools, in `src-tauri/target/debug/`.
- The texture picker now expands into a typed editor for the decoded native
  sampler, UV corners, scrolling, atlas, distortion and randomization fields.
  Preview and writer arrays update together with undo/redo. Shared parameter
  users remain visible before editing; reserved dwords stay intact. New labels
  are localized in English and Chinese.
- Face/strip scroll matches the one-subtraction recurrence, including exact
  endpoints, negative travel and steps larger than the threshold. Model scroll
  uses independent channels without that threshold or a face's authored quad.
  Closed-form evaluation avoids replaying all UV ticks per particle.
- Billboard and strip color/distortion maps retain four authored UV corners.
  Sheared or reversed quads and collapsed axes are no longer replaced by the
  UV bounding rectangle. Billboard attributes keep the two-triangle interpolation.
- Spawn form 7 now has a spherical-sector position and independent direction
  controls instead of the generic fallback. Its full direction basis survives
  negative pitch; existing seeded preview RNG behavior remains unchanged.
- Model rebinding keeps unsigned `nudHandle`, signed `modelId` and `modelHash`
  synchronized. Raw model/animation edits update all resource views and summary
  IDs. Invalid native integer/hash/f32 values are rejected.
- Disabled controls ignore their unused lookup word. Adding their first key
  appends a new owned range; other controls retain their keys and references.
  Existing exclusive-range guards now also run before curve replacement.
- The property schema matches the existing native writer's offsets for the
  texture handle, enable flag, delete ID/scale, animation fields, depth emission,
  highlight and field-effect tail. The animation blend-delete value is integral.
  Proven camera-fade and emission-delay flag bits have descriptive controls.
- The parser no longer reports already named control lanes, declared padding,
  declared reserves, or an absent trailing region as unresolved fields. Their
  native bytes remain represented by the existing codec. An empty unknown-field
  list is not a claim that every runtime rendering feature is implemented.

## Verification

- `cargo check --lib --bins`: passed, no current-crate rustc warnings on the
  required default surface. Cargo reported existing future-incompatibility notices
  in third-party dependencies.
- Debug CLI delivery build: passed for all 22 binaries with
  `app/legacy-cli-tools`, using the single shared target directory. The legacy
  `hkt_tool to-obj` target emitted its two existing unused import/variable warnings.
- Windows resource readback: passed for all 22 executables. Resource group 32512
  contained all six original ICO images, compared byte for byte with
  `src-tauri/icons/icon.ico`. The resource compiler normalizes ICO planes from
  zero to one; image bytes, dimensions and depth match. An initial verifier
  incorrectly compared that normalized directory field and was corrected.
- One scoped Vitest command: **5 files / 168 tests passed**. Files:
  `efxbnEditorSemantics.test.tsx`, `efxbnDocument.test.ts`,
  `effectFolderPreviewPlan.test.ts`, `efxbnSimulation.test.ts`,
  `efxbnStripGeometry.test.ts`. The initial form-7 test exposed the distinction
  between the matrix's Y emission axis and its Z axis; the implementation now
  retains the full basis, and the same command passed after correction.

## Remaining boundaries

No visual GUI comparison, GPU shader compilation run or in-game acceptance was
performed. Lighting, scene-color/depth-dependent variants, normal/highlight maps,
full MultiUV/pass-2 behavior, 3D texture animation and conversion-specific lifecycle
equivalence remain separate fidelity work. The existing box-form and strip-axis
ambiguities are not certified by these changes. The tests prove the selected
decoded expressions and document behavior, not complete game visual parity.

No release build, deployment, commit or push was performed.
