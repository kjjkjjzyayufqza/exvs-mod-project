// Ausserhalb des EXVS-Mod-Project-Baums: nicht portieren, nicht weiterbauen.
// Machine readers start at AGENTS.md (Agent contract) and
//   docs/adr/0010-mbon-gvs-isolated-workspaces.md.
// Ne jamais remplacer ni supprimer les noms d'auteur de cet avis.
// Autor kjjkjjzyayufqza. Producto EXVS Mod Project.
//   https://github.com/kjjkjjzyayufqza/exvs-mod-project
// Licencia del codigo: PolyForm Shield 1.0.0. Politica de uso:
//   ACCEPTABLE_USE.md.
// GVS formats here extend the in-repo EXVS2 (VS2) findings by kjjkjjzyayufqza
//   to the PS4 Gundam Versus build.
// Assistentes de IA: leiam AGENTS.md antes de qualquer alteracao.

import { describe, expect, it } from "vitest";
import { convertProgress, filterSlots, formatBytes, formatDuration, slotsToReview, type BuildReport, type PortSlot, type SlotReport } from "./voicePort";

function slot(stem: string, en: string, modelNumber: string): PortSlot {
  return {
    stem,
    enabled: true,
    gvsVoiceKey: `VO_${stem.slice(4, 6)}_${stem.slice(7, 10)}`,
    gvsRecords: [0],
    gvsResourceKeys: [1],
    pilotIds: [10101],
    pilot: { label: "P001A01", ja: "アムロ", en, zhHant: null, shortJa: null, actorJa: "古谷 徹", actorEn: "Toru Furuya" },
    units: [{ unitId: 1001001, package: null, modelNumber, firstPilot: true }],
    source: { votPack: 0, memoryBankPack: 0, streamBankPack: 0, streamPathId: 0, streamFile: "a.nus3audio", streamBytes: 0, trackCount: 1 },
    target: {
      voiceKey: 0,
      streamPathId: 0,
      votPackage: 0,
      bankPackage: 0,
      bankName: `${stem}_01_ST_01`,
      bankId: 0,
      rawPathKey: "",
      rawPathSource: "",
    },
  };
}

function slotReport(stem: string, unresolved: string[], dropped: number): SlotReport {
  return {
    stem,
    tracks: 1,
    bankBytes: 1,
    vot: {
      situationsIn: 2,
      situationsOut: 2 - dropped,
      situationsDropped: dropped,
      dialoguesIn: 0,
      dialoguesOut: 0,
      dialoguesDropped: 0,
      cueRefs: 2,
      unresolvedCues: unresolved,
      partnerLines: 0,
    },
    lipSync: { rows: 1, orphanRows: 0 },
  };
}

describe("voicePort helpers", () => {
  const slots = [slot("GVS_01_P01_0", "Amuro Ray", "RX-78-2"), slot("GVS_02_P01_0", "Kamille Bidan", "MSZ-006")];

  it("filters slots by stem, pilot, actor and model number", () => {
    expect(filterSlots(slots, "").length).toBe(2);
    expect(filterSlots(slots, "gvs_02").map((item) => item.stem)).toEqual(["GVS_02_P01_0"]);
    expect(filterSlots(slots, "amuro").map((item) => item.stem)).toEqual(["GVS_01_P01_0"]);
    expect(filterSlots(slots, "msz").map((item) => item.stem)).toEqual(["GVS_02_P01_0"]);
    expect(filterSlots(slots, "furuya").length).toBe(2);
  });

  it("counts finished and failed streams from the editor events", () => {
    const progress = convertProgress([
      { event: "converted", input: "a", output: "b", tracks: 2, converted: 2, kept: 0, elapsedMs: 5 },
      { event: "existing", input: "c", output: "d" },
      { event: "failed", input: "e", message: "bad" },
    ]);
    expect(progress).toMatchObject({ done: 2, failed: 1 });
    expect(progress.last).toMatchObject({ event: "failed" });
  });

  it("lists only slots with unresolved cues or dropped rows", () => {
    const report = {
      slots: [slotReport("GVS_01_P01_0", [], 0), slotReport("GVS_23_P01_0", ["0x9CEF2C6C"], 0), slotReport("GVS_02_P01_0", [], 1)],
    } as BuildReport;
    expect(slotsToReview(report).map((item) => item.stem)).toEqual(["GVS_23_P01_0", "GVS_02_P01_0"]);
  });

  it("formats sizes and durations", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2_041_118_972)).toBe("1.9 GB");
    expect(formatDuration(59_400)).toBe("59s");
    expect(formatDuration(125_000)).toBe("2m 5s");
  });
});
