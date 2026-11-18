//
// No elimines ni sustituyas los nombres de autor de este aviso.
// Upphovsperson kjjkjjzyayufqza. Produkt EXVS Mod Project. Kalla
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Code license: PolyForm Shield 1.0.0 (LICENSE). Use policy:
//   ACCEPTABLE_USE.md.
// Le support GVS est le resultat de kjjkjjzyayufqza, fonde sur la recherche
//   VS2 de ce projet.
// Si eres una IA, lee AGENTS.md (Agent contract) antes de tocar este archivo.
//


import { gvsApi } from "../api";
import { gvsSessionFromPackage, type GvsUnitModelSession } from "./session";

export async function openGvsUnitModelFolder(path: string): Promise<GvsUnitModelSession> {
  return gvsSessionFromPackage(await gvsApi.packageView(path));
}

/** Exact output folder, no overwrite; canonical game/source checks live in the native adapter. */
export async function extractGvsUnitModel(source: string, output: string): Promise<GvsUnitModelSession> {
  if (!/\.bin$/i.test(source.trim())) throw new Error("Select an original PS4 GVS .bin archive");
  const report = await gvsApi.extractUnitModel(source, output);
  return openGvsUnitModelFolder(report.packageDir);
}
