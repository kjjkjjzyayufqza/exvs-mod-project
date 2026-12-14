import labelsDocument from "@/assets/ob-character-labels.json";
import { findFhm2dNameMapping, listFhm2dNameMappingEntries } from "@/utils/fhm2dNameMapping";
import { int32ToHashHex } from "./assetRef";

const labels: Record<string, string[]> = labelsDocument.labels;
const byId: Record<string, string> = labelsDocument.byId;

function normalize(value: string) {
  return value.normalize("NFKC").toLowerCase().replace(/\s+/g, "");
}

function buildEntry(id: number, original = "", pilot = "") {
  const [translated, ...aliases] = labels[original] ?? [];
  const chinese = byId[id] || translated || original;
  const english = aliases.find(name => /^[\x20-\x7e]+$/.test(name)) || original || chinese;
  return {
    original, pilot, chinese, english,
    terms: [original, pilot, chinese, ...aliases].filter(Boolean).map(normalize),
  };
}

// Use the recorded character ID, never a shared asset hash, as the identity.
const catalog = new Map<number, ReturnType<typeof buildEntry>>();
for (const { character } of listFhm2dNameMappingEntries()) {
  if (!character?.characterName) continue;
  const { characterId, characterName, pilotName } = character;
  if (!catalog.has(characterId)) catalog.set(characterId, buildEntry(characterId, characterName, pilotName ?? ""));
}
for (const key of Object.keys(byId)) {
  const id = Number(key);
  if (!catalog.has(id)) catalog.set(id, buildEntry(id));
}

export function characterLabel(id: number, zh: boolean) {
  const entry = catalog.get(id);
  if (!entry) return undefined;
  return { name: zh ? entry.chinese : entry.english, original: entry.original, pilot: entry.pilot };
}

export function matchesCharacterName(id: number, query: string) {
  const term = normalize(query);
  return !!term && !!catalog.get(id)?.terms.some(name => name.includes(term));
}

// A model can be shared by multiple entries. Show its file name as a hint only.
export function modelResourceName(model: number) {
  if (!model) return undefined;
  const entry = findFhm2dNameMapping(int32ToHashHex(model), { routeId: "unit.model" });
  return entry?.routeId === "unit.model" ? entry.name : undefined;
}
