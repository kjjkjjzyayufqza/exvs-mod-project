import type { MatlPreviewProfileCatalog, TextureRefResolve } from "@/components/ssbh-model-preview/types";

type Reference = { reference: string; parameter: string; textureId?: string | null; enabled?: boolean };
export function buildMaterialBindings(
  catalog: { profiles: MatlPreviewProfileCatalog; warnings: string[]; fbxMaterialNames: Record<string,string> },
  requestedProfile?: string,
): {
  profileId: string; warnings: string[]; textureResolve: TextureRefResolve[];
  materials: { label: string; fbxName: string; references: Reference[]; maps: Record<string, Reference> }[];
};
