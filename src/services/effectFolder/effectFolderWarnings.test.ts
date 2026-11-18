import { describe, expect, it } from "vitest";
import { partitionEffectFolderWarnings } from "./effectFolderWarnings";

describe("partitionEffectFolderWarnings", () => {
  it("keys off code instead of English wording", () => {
    const partitioned = partitionEffectFolderWarnings([
      {
        code: "shared-pack-hit",
        message: "Reworded summary that no longer mentions the shared pack by name.",
      },
      {
        code: "shared-pack-absent",
        message: "Any human sentence for absent sibling pack.",
      },
    ]);
    expect(partitioned.resolved).toHaveLength(1);
    expect(partitioned.unresolved).toHaveLength(1);
  });

  it("still accepts legacy plain strings for unresolved detection", () => {
    const partitioned = partitionEffectFolderWarnings([
      "EFXBN references modelId 0x12345678 that exists in neither this pack nor 000common_001.",
    ]);
    expect(partitioned.unresolved).toHaveLength(1);
  });
});
