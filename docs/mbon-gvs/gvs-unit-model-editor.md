# GVS character model editor

The GVS Unit Model Editor has its own route (`/GvsUnitModelEdit`) and an explicit `type: "gvs"` session. The EXVS2 Unit Model Editor (`/UnitModelEdit`) keeps its existing EXVS2 workflow. Shared SSBH, Param, and MSC components receive GVS data through typed adapters.

The related GVS Workspace starts without a selected editor. Its package/member trees and the model editor resource tree provide native context actions and keyboard navigation. The model editor uses the EXVS2 compact tree row presentation with virtualized GVS manifest members.

The current workflow comparison and redesign acceptance are recorded in [GVS Unit Model Editor workflow parity](gvs-unit-model-editor-workflow-parity.md). The current user workspace includes two real `weapon_icon/` NUTEXB members; the older package inventory below must not be used to infer that every GVS character package lacks icons.

A GVS character-id row (`800etcetera/characteridtable`, 12-byte records) is exactly three archives:

| Column | Archive | Editor |
| --- | --- | --- |
| 0 | `002chara` | The only workspace. Model, param, and motion live in this one package. |
| 1 | `006effect` | Shown, never written by model, param, or motion saves. |
| 2 | `090sound` | Shown, never written by model, param, or motion saves. |

Known row when the extracted workspace is present: unit `1001001`, chara `7C45E54C`, effect `871E708B`, sound `BC0158D5`.

## Editor workflow

Choose **GVS > GVS Unit Model Editor** in the sidebar. The shared editor opens immediately, with the resource hierarchy on the left, the Three.js viewport in the center, and Inspect/Motion properties on the right, using the same layout and toolbar components as EXVS2. There is no character-list landing page, workspace setup, or mod-folder setup.

Use **File > Open model folder** to open an extracted GVS package directly. The package's own GVS manifest supplies its archive identity; a character ID table and global workspace are not required. Use **File > Extract PS4 .bin to folder** to choose the original archive and an exact new/empty destination folder. The native GVS extractor checks canonical source/game boundaries and never overwrites an existing package. Repack asks for the destination `HASH.bin` in a save dialog when invoked, rather than requiring a configured mod folder.

Opening a package loads its complete NUMDLB collection. Selecting a model member changes the editing or active-instance target without replacing the scene; the shared models-shown controls manage visibility. The left navigation contains **Hierarchy**, **Textures**, and **Icons**. Hierarchy filters operate on original manifest rows and retain ancestor paths, while texture and icon pages list their actual GVS members separately.

The GVS viewport defaults to **EXVS2 deferred (reconstructed)**. Each loaded model initially selects its **Maya** material profile, including that profile's texture bindings. Models without Maya retain their available native profile, and later manual selections remain available. These are preview defaults; original model, material, and texture files are not rewritten, and EXVS2 keeps its existing profile selection policy.

## Model and texture modding

The Hierarchy page contains the same model manager as EXVS2 below its resource tree. Its GVS adapter supports adding a prepared SSBH folder, importing FBX/DAE with the shared import configuration, replacing a prepared model folder, replacing a complete FBX/DAE model, replacing mesh/mapping/materials while retaining the target skeleton, and removing a model. Folder and replacement dialogs display the native compatibility report before committing. The same rows provide selection, export, reveal, material-template creation and copy-info actions.

FBX/DAE conversion writes temporary artifacts first. The GVS backend re-encodes supported data to the package's GVS formats, checks dependencies, rebuilds joint mappings from verified skeleton names and original game hashes, and preserves independent helper members. Custom bones without a known game hash binding are reported rather than assigned invented hashes. Unsupported material attributes or incompatible required bones block the operation before package writes. No Over Boost empty helper or temporary identity joint table is copied into the package.

Conversion texture pickers use the open GVS package's model-texture inventory. Icons are excluded. The same GVS resolver checks references while editing and before conversion; EXVS2 keeps its existing resolver. Duplicate texture names require an explicit package path. Opening a picker shows the available textures independently of its current value, with search, selected-item highlighting and keyboard navigation. Closed pickers skip candidate-list work, and changing one fill row does not rerender every unchanged row.

A replaced RX-78 `body_normal` that crashed in `resourceSub` with `std::out_of_range` is written up in [the 2026-11-11 load-crash note](../agent-sessions/2026-11-11-gvs-rx78-body-load-crash.md). The run that stopped crashing had Nust `BaseColorMap` / `MetallicMap` / `UseMetallicMap` renamed to `DiffuseMap` / `SpecularMap` / `UseSpecularMap`. Do not apply an Over Boost or Smash character template onto this body. The same log line also happened with a one-entry `.numdlb` material list and with SARM meshes exported without an Armature modifier. An extra `colorSet0` was removed and the crash continued, so it is not that cause.

Material names such as `../../textures/<name>`, `../../../share/textures/<name>` and `/002chara/share/textures/<name>` identify GVS resources independently of their nested extraction folders. Static-mesh staging explicitly passes `modelType: "gvs"` and resolves those dependencies through the GVS manifest, including cubemaps; an omitted model type retains the EXVS2 staging path. This applies to full replacement, mesh/material replacement and adding a converted model.

GVS staging also selects its material serializer by model type. Original Maya/Nust MATL 1.5 profiles use the native GVS writer and retain version 1.5. Input-field validation and a complete decoded readback check reject unsupported or lost attributes. The EXVS2 and Scene serializers retain their existing version policy.

Material validation accepts the production import payload's four-component color and sampler-border tuples when serde represents the same components as an object. It compares explicit component values and retains strict checks for unknown fields, malformed arrays and native numeric overflow. Validation errors include the failing JSON field path. The real FBX regression consumes profiles produced by the frontend edit and import-config functions before testing native staging.

Textures uses the shared EXVS2 texture manager: multi-file NUTEXB/PNG/DDS/TGA add, duplicate analysis and explicit replacement, single replacement, format conversion, referenced-material navigation, guarded removal, orphan registration, preview and single/batch PNG export. A whole add selection is one transaction. Icons uses the shared icon manager for add/replace/remove and ordering of actual GVS `weapon_icon` nodes. These operations update the GVS manifest, not an EXVS2 structure document.

All unit-editor tree mutations also pass through the typed GVS staged transaction. A stale tree is rejected before its indices are reused. Native model/texture operations identify targets by stable manifest paths; preview fingerprints bind the request, source bytes and the live package. Apply rechecks those inputs, validates the staged package, commits payloads with rollback protection and writes the manifest last. Failures and cancelled dialogs preserve the live package. Model removal retains shared textures and unrelated/independent resources.

The current sample also contains an original SSBH TEX 1.0 member, `textures/26.nutexb`, which is not a supported NUTEXB footer texture. It remains listed with a reason and its verified original bytes, without automatic decode attempts. Preview/PNG export/replacement/re-encoding are disabled for that member; this does not block editing supported textures. Legal removal still obeys reference checks. Existing unsupported animation `motion/509.nuanmb` likewise remains visible and preserved.

The implementation plan and acceptance checklist are [GVS Unit Model Modding Parity](../superpowers/plans/2026-11-08-gvs-unit-model-modding-parity.md).

The expanded real-package, failure-injection, directory and FBX evidence is recorded in [the extreme testing report](gvs-unit-model-editor-extreme-testing-2026-11-08.md).

The Active clip catalogue contains every NUANMB member of the current package for each active model. Listing paths does not decode all animation tracks. An explicit motion-file click starts playback; switching categories or remounting the inspector does not replay an old request. Motion import and editing follow the actual selected manifest clip, and clip/model/clear changes pass GVS draft and I/O guards. GVS hides external motion-source pickers because this catalogue is owned by the open package; EXVS2 retains its existing source controls.

The character tree supports member selection, search, replacement, export, additions and removal. When opened from an older character session, effect/sound references remain read-only; direct package opens do not require those archives. The shared viewport provides model, mapping, material, skeleton, mesh, helper and joint editing; Param edits every row, Motion plays selected clips and offers member-scoped import/trim/retime, and MSC uses the existing script workbench with a GVS whole-archive repack callback. These editors live in the hierarchy/properties workflow; the central viewport remains present. Draft and in-flight I/O guards protect member changes, close, re-extraction and repacking.

GVS preview collections are local to this session. Its shared components receive explicit GVS adapters; EXVS2 keeps its default command, codec and collection paths. Motion conversion writes a unique temporary output and commits only the selected GVS manifest member, retaining the original animation version and v1.2 timebase.

Typed GVS parameters use `gvs_read_typed_param` / `gvs_write_typed_param`; shared field names do not override the native descriptor kinds. This matters for an empty GVS `effect_project` with 80 kind-1 columns. Its first row is created from native descriptors, while original row provenance preserves unknown bytes during ID changes and cloning. Save responses refresh sorted row order and source provenance in the editor.

Real-file native acceptance covers Mesh 1.8, MATL 1.5, MODL 1.7, HLPB 1.1 and SKEL 1.0. GVS mesh encoding retains channel usage/index and object/rigging subindices; MATL 1.5 uses its native layout without version promotion. Legacy extraction aliases, including `./nusubf/...`, resolve through the GVS manifest. The RX-78 preview loads both Maya/Nust profiles and eight textures without warnings.

## What the first archive contains

Inspected package `tmp/gvs-ws/ws/002chara/001gundam_001gundam_001` (`sourceName` `7C45E54C`). The raw sample dump `tmp/mbon_gvs/gvs/samples` is not mounted here. Counts from that extracted package:

| Group | Members | Count |
| --- | --- | --- |
| Model | `numshb`, `numdlb`, `numatb`, `nusktb`, `nutexb` | 15 / 15 / 30 / 15 / 29 |
| Param | Field tables (`A9 B8 AB CD`) in the same package | 10 |
| Motion | `nuanmb` | 406 |
| Other | `jnttbl`, `nuhlpb`, `hkt`, `nudnbb`, MSC (`.bscex` / `.cscex` / `.dscex`), `shl`, non-field `.bin` | the rest |

Other members stay in the package. They are not reclassified into model, param, or motion.

## EXVS2-specific panels and GVS resource ownership

Checked against that `002chara` member list before enabling any of these:

| EXVS2 editor | In this GVS package? | GVS mode |
| --- | --- | --- |
| EXVS2 `_structure.json` model groups | The GVS manifest describes archive members, not EXVS2 `models/<folder>` groups. A GVS sidecar is not an EXVS2 structure document. | Absent |
| SHL record editor | One `SHLL` file (version `0x64`, 18 records). GVS uses the shared record table through its native writer. `modelId`, `modelType`, and `unk1` are editable; folder/slot indices, record count, version, and opaque bytes remain locked because an EXVS2 folder mapping does not establish a GVS mapping. | Shared editor with GVS structure guards |
| Weapon-icon folders | Absent in the older inspected extraction. The current user workspace contains 27 model textures and 2 actual `weapon_icon/` NUTEXB members. | List actual GVS manifest members; never call the EXVS2 structure writer. |
| Separate motion pack or param pack | `nuanmb` and the field tables are inside the same `002chara` archive. | Absent |

An EXVS2 unit opened with the existing folder / extract path still uses the EXVS2 structure, texture, and icon panels.

GVS FBX export explicitly uses `modelType: "gvs"` to convert texture V to `1 - V`, matching the native FBX writer. Preview-only UV mirrors are removed from that calculation. Export works on independent geometry, materials, and texture references, so stripping export textures or disposing export resources does not change the loaded scene. EXVS2 retains its existing UV values. A batch shares one texture filename registry to avoid overwriting different source textures with the same basename.

With texture export enabled, GVS exports the selected models' original material dependencies from the native inventory, including maps disabled or simplified in the viewport. Normal, specular, roughness, metallic, AO, emissive and packed masks are included; rendered PBR texture slots also receive FBX references. Six-face cubemaps additionally export DDS with every face and mip, and FBX cube references use that DDS. Unsupported stock codecs preserve their original NUTEXB instead of producing a misleading PNG. Texture names and source paths are deduplicated for the entire export batch.

New extractions retain the archive's actual nested folders inside each resource category. The previous layout function discarded that hierarchy when choosing a member basename. The real sample contains 196 direct animation members and 210 animation members inside 86 child folders; both forms are retained. Ragdoll, HKT, and nested texture folders follow the same rule. Folder names without reliable semantic names remain stable native identifiers. Existing flat manifests remain readable and repackable; opening one does not silently move the user's files.

NUMATB saves commit the loaded Maya/Nust profiles together and refresh their native texture-link nodes in the same GVS transaction. A failed pair save retains both files and the manifest. MSC uses a GVS-specific compiler adapter that preserves the original entry-slot layout and checks the source identity; it does not use the default EXVS2 save command.

## Earlier extract layout

`E:\del\gundamv_All` split the same character-id row into separate folders after unpack:

| Archive | Old folder | Contents |
| --- | --- | --- |
| `7C45E54C` | `MODEL` | `numshb`, `numdlb`, `numatb`, `nusktb`, `nutexb`, plus helper and other bins |
| `7C45E54C` | `ANIME` | `nuanmb` from the motion folders |
| `7C45E54C` | `AMMO_HITBOX_INFO` | 9 param bins. `characterparam` is item index 3. Names stay numeric (`549.bin` …) |
| `871E708B` | `ALEO` | effect archive, not a model workspace |
| `BC0158D5` | `NUS3BANK` | sound archive, not a model workspace |

The editor keeps those three groups inside the first archive. It does not create MODEL, ANIME, or AMMO folders, and it does not write the effect or sound archive. Anim v1.2 end-frame edits patch the header (`unk2`, with the 60 fps timebase left in place) and leave track bytes unchanged, so a rotate-only clip does not gain Translate or Scale.

## Whole-archive repack contract

Model, Param, Motion, MSC, and Other are editor views of one character archive. They are not separate output packs. Repacking always serializes every manifest member, including helper, collision, and unknown data. It preserves the PS4 archive container and the original `HASH.bin` basename. The editor uses a save dialog for this file. Agent/CLI unit targets also support `<mod root>/archives/XX/HASH.bin`; a root already named `archives` does not gain a second `archives` component.

The checked GVS unit repack performs these stages:

1. Require the GVS manifest format and supported manifest version. Validate tree membership, file indices, type groups/order, safe member paths, and disk aliases.
2. Parse recognized model, material, skeleton, motion, Param, and MSC data. Check local model dependencies, finite animation frames, and supported resource structure. Shared texture references may be warnings when the original game resolves them outside the character package.
3. Reject output paths that overwrite the original game archive, a game folder, the extracted character package, its sidecar manifest, or related effect/sound packages.
4. Snapshot all intended member digests and serialize the entire archive into a temporary sibling of the destination.
5. Reopen the staged PS4 archive. Compare header, tree, type order, member count, and every payload against the current edited package. Detect changed inputs during the write.
6. Replace the destination only after all checks pass. A failed validation or staged verification preserves an existing destination.

An unchanged package can be compared byte-for-byte with its source archive. For an edited package, correctness means that all intended edits are present and every untouched member is preserved; it does not mean the edited archive equals the original digest. These checks validate file/container integrity, not gameplay behavior.

Full unit preflight requires the original archive recorded by the manifest, with its recorded SHA-256. If that source is missing or changed, validation blocks and explains how to restore the original or re-extract into a new workspace. Generic GVS structural repack remains independent of this stricter unit-editor contract.

The inspector presents validation as a compact status and resource counts. Verified original files are grouped in a disclosure; repeated missing-texture references are combined by resource with distinct material paths. Blocking errors remain visible, and a separate technical disclosure retains every original phase, path, and diagnostic message. This presentation does not change validation or repack decisions.

Some stock members use variants the current codecs cannot fully decode. They may pass only when their unchanged bytes and resource type are proven against the original source archive, independently of member reindexing after additions or removals. A modified or unverifiable unsupported member blocks repacking. Resource format identity comes from trusted original evidence as well as current bytes, so damaging a Param magic must not turn it into an unchecked Other member, and a valid animation of another format version must not silently replace the original GVS format.
