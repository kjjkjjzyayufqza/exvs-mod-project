import { findFhm2dNameMapping, listFhm2dNameMappingEntries } from "@/utils/fhm2dNameMapping";
import { int32ToHashHex } from "./assetRef";

function normalize(value: string) {
  return value.normalize("NFKC").toLowerCase().replace(/\s+/g, "");
}

type CatalogEntry = { name: string; pilot: string; terms: string[] };

// Names come only from the FHM2D name map (fhm2d-name-map.generated.json), keyed by the
// recorded character ID, never by a shared asset hash.
const catalog = new Map<number, CatalogEntry>();
for (const { character } of listFhm2dNameMappingEntries()) {
  if (!character?.characterName || catalog.has(character.characterId)) continue;
  const pilot = character.pilotName ?? "";
  catalog.set(character.characterId, {
    name: character.characterName,
    pilot,
    terms: [character.characterName, pilot].filter(Boolean).map(normalize),
  });
}

export function characterLabel(id: number): { name: string; pilot: string } | undefined {
  const entry = catalog.get(id);
  return entry && { name: entry.name, pilot: entry.pilot };
}

export function matchesCharacterName(id: number, query: string) {
  const term = normalize(query);
  return !!term && !!catalog.get(id)?.terms.some(name => name.includes(term));
}

/** Plaintext pack name the name map gives a referenced hash on its route. */
export function resourceName(value: number, routeId: string) {
  if (!value) return undefined;
  const entry = findFhm2dNameMapping(int32ToHashHex(value), { routeId });
  return entry?.routeId === routeId ? entry.name : undefined;
}

// A model can be shared by multiple entries. Show its pack name as a hint only.
export function modelResourceName(model: number) {
  return resourceName(model, "unit.model");
}
