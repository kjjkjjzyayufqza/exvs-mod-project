import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { EfxbnModelControlSummary, EfxbnSummary } from "@/services/effectFolder/effectFolderService";
import {
  EFXBN_CONTROL_NAMES, createEfxbnDocument, insertEfxbnCurveKey, prepareEfxbnDocumentForWrite,
  readEfxbnCurve, setEfxbnBlockModel, setEfxbnField, setEfxbnTextureParameterField, undoEfxbn,
} from "./efxbnDocument";
import { EFXBN_FIELD_SCHEMA } from "./efxbnFieldSchema";
import { EFXBN_TEXTURE_FIELDS } from "./efxbnTextureSchema";
import { makeEfxbnEffectBlock, ZERO_HASH } from "./efxbnTestFactory";
import { deriveEfxbnRuntimeForAll } from "./efxbnRuntimeDerive";
import { evaluateEfxbnUvTransform, efxbnUvQuad, sampleEfxbnUv } from "./effectFolderPreviewPlan";
import { EfxbnTextureParameterEditor } from "./EfxbnTextureParameterEditor";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string, options?: { defaultValue?: string }) => options?.defaultValue ?? key }),
}));

function parameter(overrides: Partial<EfxbnModelControlSummary> = {}): EfxbnModelControlSummary {
  return {
    index: 0, inputSourceType: 0, colorMapId: 0, colorMapHash: ZERO_HASH, addressingMode: 0,
    reverseU: 0, reverseV: 0, textureWidth: 100, textureHeight: 100, uvPatternType: 0,
    uvU: [0, 100, 100, 0], uvV: [0, 0, 100, 100], uvScrollSpeed: 0, uvScrollLimit: 0,
    uvScrollDirection: 0, uvAnimationRandom: 0, uvAnimationFrameNum: 1, uvAnimationFrameWidth: 100,
    uvAnimationFrameHeight: 100, uvAnimationFrameNumByLine: 1, uvAnimationFrameTime: 1,
    uvAnimation3dTexture: 0, uvScrollModelSpeedU: 0, uvScrollModelSpeedV: 0,
    uvDistortionPowerU: 0, uvDistortionPowerV: 0, textureSettingFlags: 0, uvAnimationStartFrame: 1,
    uvRandomOffsetU: 0, uvRandomOffsetV: 0, reserveArea: Array(12).fill(0), ...overrides,
  };
}

function document() {
  const modelControls = [parameter()];
  const effects = deriveEfxbnRuntimeForAll([makeEfxbnEffectBlock({
    controlReferences: EFXBN_CONTROL_NAMES.map((name, index) => ({
      index, name, selector: 0, lookupIndex: 0xffff_ffff,
      rawOffset: index < 16 ? 0x58 + index * 8 : 0x1cc + (index - 16) * 8,
      runtimeOffset: index < 16 ? 0x58 + index * 8 : 0x1cc + (index - 16) * 8,
    })),
  })], modelControls);
  const summary: EfxbnSummary = {
    path: "E:/pack/test.efxbn", magic: "EFXB", versionOrFlags: 0x10000,
    fileSize: 1088, actualSize: 1088, effectCount: 1, curveKeyCount: 0,
    controlLookupRegionOffset: 904, controlLookupRegionSize: 0, controlLookupRegionEnd: 904,
    modelControlConfigCount: 1, modelControlRegionOffset: 904, modelControlRegionSize: 184,
    trailingOffset: 1088, modelIds: [ZERO_HASH], animationIds: [ZERO_HASH],
    modelControlTextureIds: [ZERO_HASH], controlLookupEntries: [], effects,
    modelControls, textureParameters: modelControls, todo: { unknowns: [] },
  };
  return createEfxbnDocument(summary, summary.path, "E:/pack");
}

function blockField(key: string) {
  return EFXBN_FIELD_SCHEMA.find((field) => field.key === key && field.component === undefined)!;
}

describe("EFXBN editor native semantics", () => {
  it("keeps signed resource identities and unsigned native handles coherent through edits and undo", () => {
    const original = document();
    const rebound = setEfxbnBlockModel(original, 0, 0xf1234567 | 0);
    expect(rebound.summary.effects[0]).toMatchObject({
      nudHandle: 0xf1234567, modelId: 0xf1234567 | 0,
      modelHash: { signed: 0xf1234567 | 0, unsigned: 0xf1234567, hex: "0xF1234567" },
    });
    expect(rebound.summary.modelIds[0]?.unsigned).toBe(0xf1234567);
    const changed = setEfxbnField(rebound, 0, blockField("nudHandle"), 0x81234567);
    expect(changed.summary.effects[0]?.modelHash.unsigned).toBe(0x81234567);
    const animated = setEfxbnField(changed, 0, blockField("animationId"), 0x92345678);
    expect(animated.summary.animationIds[0]?.hex).toBe("0x92345678");
    expect(animated.summary.effects[0]?.animationId).toBe(0x92345678 | 0);
    expect(prepareEfxbnDocumentForWrite(animated).effects[0]?.nudHandle).toBeGreaterThan(0);
    expect(undoEfxbn(changed).summary).toEqual(rebound.summary);
    expect(original.summary.effects[0]?.nudHandle).toBe(0);
  });

  it("activates an absent control without dereferencing its ignored sentinel or moving another lane", () => {
    const original = document();
    expect(readEfxbnCurve(original.summary, 0, "colorR").keys).toEqual([]);
    const red = insertEfxbnCurveKey(original, 0, "colorR", 0, 0.25);
    const green = insertEfxbnCurveKey(red, 0, "colorG", 0, 0.75);
    expect(readEfxbnCurve(green.summary, 0, "colorR").keys).toEqual([{ key: 0, value: 0.25 }]);
    expect(readEfxbnCurve(green.summary, 0, "colorG").lookupIndex).toBe(1);
    expect(green.summary.effects[0]?.controlReferences[0]?.lookupIndex).toBe(0xffff_ffff);
    const saved = prepareEfxbnDocumentForWrite(green);
    expect(saved.curveKeyCount).toBe(2);
    expect(saved.controlLookupEntries.map((key) => key.valueF32Bits)).toEqual([0x3e800000, 0x3f400000]);
  });

  it("edits a shared texture record once for both preview and native serialization, preserving reserves", () => {
    const original = document();
    const speed = EFXBN_TEXTURE_FIELDS.find((field) => field.key === "uvScrollSpeed")!;
    const next = setEfxbnTextureParameterField(original, 0, speed, 12);
    expect(next.summary.modelControls[0]).toBe(next.summary.textureParameters[0]);
    expect(prepareEfxbnDocumentForWrite(next).modelControls[0]?.uvScrollSpeed).toBe(12);
    expect(original.summary.modelControls[0]?.uvScrollSpeed).toBe(0);
    expect(next.summary.modelControls[0]?.reserveArea).toEqual(Array(12).fill(0));
    expect(undoEfxbn(next).summary).toEqual(original.summary);
    expect(setEfxbnTextureParameterField(next, 0, speed, 12)).toBe(next);
    expect(() => setEfxbnTextureParameterField(next, 0, speed, 1e100)).toThrow(/finite/);
    expect(() => setEfxbnField(next, 0, blockField("animationId"), 2 ** 32)).toThrow(/32-bit/);
  });

  it("wires the new texture controls to the live document and reports invalid native values", () => {
    const onChange = vi.fn();
    const onError = vi.fn();
    render(<EfxbnTextureParameterEditor document={document()} parameterIndex={0}
      onChange={onChange} onError={onError} />);
    const speed = screen.getByLabelText("Face / strip scroll speed");
    fireEvent.change(speed, { target: { value: "16" } });
    fireEvent.blur(speed);
    expect(onChange.mock.calls[0]?.[0].summary.modelControls[0].uvScrollSpeed).toBe(16);
    const width = screen.getByLabelText("Texture width");
    fireEvent.change(width, { target: { value: "0" } });
    fireEvent.blur(width);
    expect(onError).toHaveBeenCalledWith(expect.stringContaining("at least 1"));
    expect(onChange).toHaveBeenCalledTimes(1);
  });

  it.each([
    ["textureHandle", 0x144, "hash"], ["enableDataFlag", 0xdc, "int"],
    ["deleteEffectId", 0x1ac, "int"], ["animationSpeedRate", 0x28c, "float"],
    ["animationBlendDeleteFrame", 0x294, "int"], ["emitterLodType", 0x298, "int"],
    ["animationStartFrame", 0x29c, "float"], ["depthEmissionRange", 0x2bc, "float"],
    ["depthEmissionPower", 0x2c0, "float"], ["highlightPower", 0x2c4, "float"],
    ["fieldEffectOffset", 0x2e4, "float"], ["fieldEffectRecieveRate", 0x2e8, "float"],
    ["fieldEffectExtraValue1", 0x2ec, "float"],
  ])("matches the reflected native address and kind for %s", (key, offset, kind) => {
    expect(blockField(key)).toMatchObject({ offset, kind });
  });

  it.each([[8, 64], [-8, 64], [64, 64], [96, 64], [8, 0], [8, -4], [-8, -4]])(
    "matches the native one-subtraction recurrence for speed %s and limit %s", (speed, limit) => {
      const control = parameter({ uvPatternType: 1, uvScrollSpeed: speed, uvScrollLimit: limit });
      let native = 0;
      for (let age = 0; age < 100; age += 1) {
        expect(evaluateEfxbnUvTransform(control, age).offset[0]).toBeCloseTo(native / 100, 9);
        native += speed;
        if (limit < native) native -= limit;
      }
    },
  );

  it("uses model scroll channels without applying the face limit or authored face quad", () => {
    const control = parameter({ uvPatternType: 1, uvScrollLimit: 4, uvScrollModelSpeedU: 8,
      uvScrollModelSpeedV: -8, uvU: [25, 75, 60, 40] });
    expect(evaluateEfxbnUvTransform(control, 10, { modelParticle: true })).toEqual({
      scale: [1, 1], offset: [0.8, -0.8],
    });
  });

  it("preserves authored four-corner UVs, including shears, collapsed quads and reversals", () => {
    const control = parameter({ uvU: [0, 100, 75, 25] });
    const transform = evaluateEfxbnUvTransform(control, 0);
    expect(efxbnUvQuad(transform)).toEqual([0, 0, 1, 0, 0.75, 1, 0.25, 1]);
    expect(sampleEfxbnUv(transform, 0.75, 0.25)).toEqual([0.6875, 0.25]);
    expect(efxbnUvQuad(evaluateEfxbnUvTransform({ ...control, reverseU: 1 }, 0)))
      .toEqual([1, 0, 0, 0, 0.25, 1, 0.75, 1]);
    expect(evaluateEfxbnUvTransform(parameter({ uvU: [0, 0, 0, 0] }), 0).scale[0]).toBe(0);
  });
});
