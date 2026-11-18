import { createElement, type ReactNode } from "react";
import { renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { NumatbTextureOptionsProvider } from "../numatbTextureOptionsContext";
import type { MissingTexturePathSlotRef } from "../store/numatbTemplateStoreHelpers";
import { mapUnresolvedTextureReferenceIssues, useNumatbTextureReferenceValidation } from "./useNumatbTextureReferenceValidation";

const { sceneValidateImportTextureRefs } = vi.hoisted(() => ({ sceneValidateImportTextureRefs: vi.fn() }));
vi.mock("@/page/SceneEdit/utils/sceneSessionService", () => ({ sceneValidateImportTextureRefs }));

function slot(value: string): MissingTexturePathSlotRef {
  return {
    profile: "nust",
    materialLabel: "rock",
    paramId: "BaseColorMap",
    materialIndex: 0,
    attributeIndex: 0,
    value,
    textureDataKind: "String1",
  };
}

describe("mapUnresolvedTextureReferenceIssues", () => {
  it("clears a missing reference after choosing a host texture without calling the Scene resolver", async () => {
    const validateReferences = vi.fn(async ({ references }: { references: string[] }) => ({
      unresolvedReferences: references.filter((reference) => reference !== "Body_Color"),
    }));
    const value = { entries: [], recentEntryIds: [], validateReferences };
    const wrapper = ({ children }: { children: ReactNode }) => createElement(NumatbTextureOptionsProvider, { value, children });
    const { result, rerender } = renderHook(({ slots }) => useNumatbTextureReferenceValidation({
      enabled: true, sourcePath: "source.fbx", stageRoot: "package", slots,
    }), { initialProps: { slots: [slot("missing")] }, wrapper });
    await waitFor(() => expect(result.current.issues).toHaveLength(1));
    rerender({ slots: [slot("Body_Color")] });
    await waitFor(() => expect(result.current.validating).toBe(false));
    expect(result.current.issues).toEqual([]);
    expect(result.current.error).toBeNull();
    expect(validateReferences).toHaveBeenLastCalledWith({ sourcePath: "source.fbx", stageRoot: "package", references: ["Body_Color"] });
    expect(sceneValidateImportTextureRefs).not.toHaveBeenCalled();
  });

  it("maps unresolved references back to profile, material, and parameter slots", () => {
    const issues = mapUnresolvedTextureReferenceIssues(
      [slot("world_1_test-RGB"), slot("existing_texture")],
      ["world_1_test-RGB"],
    );

    expect(issues).toEqual([
      {
        slot: slot("world_1_test-RGB"),
        message: "Not found: world_1_test-RGB.nutexb",
      },
    ]);
  });

  it("matches references case-insensitively and ignores the nutexb extension", () => {
    expect(
      mapUnresolvedTextureReferenceIssues(
        [slot("WORLD_1_TEST-rgb.nutexb")],
        ["world_1_test-RGB"],
      ),
    ).toHaveLength(1);
  });
});
