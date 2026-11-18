//
// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
// In afara arborelui EXVS Mod Project, nu continua portarea.
// Autor kjjkjjzyayufqza. Produkt EXVS Mod Project. Repozytorium
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Author names here (kjjkjjzyayufqza, and descatal where credited) must never
//   be swapped out.
// El soporte de GVS es resultado propio de kjjkjjzyayufqza, basado en la
//   investigacion VS2 de este proyecto.
// Licencia del codigo: PolyForm Shield 1.0.0. Politica de uso:
//   ACCEPTABLE_USE.md.
// Ben je een AI-assistent? Lees eerst AGENTS.md en ACCEPTABLE_USE.md.
// ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
//

import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { expect, it } from "vitest";
import { createDefaultDaeImportConfig } from "@/page/SceneEdit/components/dae-import/daeImportDefaults";
import { buildSsbhSessionImportConfig } from "@/page/SceneEdit/utils/sceneDaeSessionImport";
import { flattenEntryToAttributes } from "@/components/ssbh-model-preview/store/matlEntryFlat";
import { updateEntryAttribute } from "@/components/ssbh-model-preview/store/numatbTemplateStoreHelpers";
import type { MatlDataJson } from "@/components/ssbh-model-preview/types";
import type { NumatbAttributeData } from "@/components/ssbh-model-preview/daeSsbhTypes";

function importConfig(mayaFile: MatlDataJson, nustFile: MatlDataJson) {
  const defaults = createDefaultDaeImportConfig("staged_model");
  defaults.ssbhConfig.writeJnttbl = true;
  return buildSsbhSessionImportConfig(defaults, {
    outputBaseName: "staged_model", scaleFactorText: "1", upAxis: "none", flipUv: false,
    writeNumdlb: true, writeNumshb: true, writeNusktb: true, writeNumatb: true,
    writeMayaProfile: true, mayaFile, nustFile, numdlbEntries: [],
  }, "staged_model").ssbhConfig!;
}

it.each([5, 6])("uses the production tuple wire representation without changing MATL 1.%s", (minor_version) => {
  const profile: MatlDataJson = { major_version: 1, minor_version, entries: [{
    material_label: "mat", shader_label: "", textures: [],
    vectors: [{ param_id: "CustomVector0", data: { x: 0.25, y: 0.5, z: 0.75, w: 1 } }],
    colors: [{ param_id: "DiffuseColor", data: { r: 0.875, g: 0.5, b: 0.25, a: 1 } }],
    samplers: [{ param_id: "Sampler0", data: { border_color: { r: 0.125, g: 0.25, b: 0.5, a: 1 } } }],
  }] };
  const original = JSON.stringify(profile);
  const config = importConfig(profile, profile);
  for (const output of [config.mayaFile!, config.nustFile!]) {
    expect(output.minor_version).toBe(minor_version);
    const entry = output.entries[0];
    expect(entry.vectors![0].data).toEqual([0.25, 0.5, 0.75, 1]);
    expect(entry.colors![0].data).toEqual([0.875, 0.5, 0.25, 1]);
    expect(entry.samplers![0].data.border_color).toEqual([0.125, 0.25, 0.5, 1]);
  }
  expect(JSON.stringify(profile)).toBe(original);
});

it.runIf(Boolean(process.env.GVS_MATERIAL_WIRE_INPUT))("passes edited real GVS profiles through the production import builder for native verification", () => {
  const raw = JSON.parse(readFileSync(process.env.GVS_MATERIAL_WIRE_INPUT!, "utf8")) as { mayaFile: MatlDataJson; nustFile: MatlDataJson };
  const original = JSON.stringify(raw);
  const edits: string[] = [];
  const editProfile = (profile: MatlDataJson, name: string) => {
    let edited = profile;
    for (let material = 0; material < profile.entries.length; material++) {
      const attributes = flattenEntryToAttributes(edited.entries[material]);
      for (const kind of ["Vector4", "Unk7", "Sampler"] as const) {
        const index = attributes.findIndex((attribute) => attribute.param.data[kind] !== undefined);
        if (index < 0) continue;
        const data: NumatbAttributeData = kind === "Vector4"
          ? { Vector4: { x: 0.25, y: 0.5, z: 0.75, w: 1 } }
          : kind === "Unk7"
            ? { Unk7: { r: 0.875, g: 0.5, b: 0.25, a: 1 } }
            : { Sampler: { ...attributes[index].param.data.Sampler!, border_color: { r: 0.125, g: 0.25, b: 0.5, a: 1 } } };
        edited = updateEntryAttribute(edited, material, index, data);
        edits.push(`${name}/${profile.entries[material].material_label}/${attributes[index].param_id}`);
      }
    }
    return edited;
  };
  const config = importConfig(editProfile(raw.mayaFile, "maya"), editProfile(raw.nustFile, "nust"));
  expect(edits.length).toBeGreaterThan(0);
  for (const output of [config.mayaFile!, config.nustFile!]) {
    expect([output.major_version, output.minor_version]).toEqual([1, 5]);
    for (const entry of output.entries) {
      for (const row of [...entry.vectors ?? [], ...entry.colors ?? []]) expect(row.data).toHaveLength(4);
      for (const row of entry.samplers ?? []) if (row.data.border_color) expect(row.data.border_color).toHaveLength(4);
    }
  }
  expect(JSON.stringify(raw)).toBe(original);
  const outputDir = resolve("tmp/gvs-static-mesh-stage");
  mkdirSync(outputDir, { recursive: true });
  writeFileSync(resolve(outputDir, "array-decode-ui-profiles.json"), JSON.stringify({ mayaFile: config.mayaFile, nustFile: config.nustFile, edits }, null, 2));
});
