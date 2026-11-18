import { EFFECT_FOLDER_COMMON_PACK_NAME } from "./effectFolderCommonPack";

export interface EffectFolderFinding {
  code: string;
  message: string;
}

/**
 * Inventory warnings grouped by what the reader has to do about them.
 */
export type EffectFolderWarningGroups = {
  resolved: string[];
  unresolved: string[];
  other: string[];
};

function messageOf(finding: EffectFolderFinding | string): string {
  return typeof finding === "string" ? finding : finding.message;
}

function codeOf(finding: EffectFolderFinding | string): string | null {
  return typeof finding === "string" ? null : finding.code;
}

export function partitionEffectFolderWarnings(
  warnings: readonly (EffectFolderFinding | string)[],
): EffectFolderWarningGroups {
  const groups: EffectFolderWarningGroups = { resolved: [], unresolved: [], other: [] };
  for (const warning of warnings) {
    const code = codeOf(warning);
    const message = messageOf(warning);
    if (
      code === "shared-pack-absent" ||
      code === "unresolved-model" ||
      code === "unresolved-texture" ||
      code === "unresolved-animation" ||
      code === "unresolved-delete-effect" ||
      code === "unresolved-material-texture" ||
      message.includes(`that exists in neither this pack nor`)
    ) {
      groups.unresolved.push(message);
    } else if (code === "shared-pack-hit" || message.includes(`from the shared pack ${EFFECT_FOLDER_COMMON_PACK_NAME}`)) {
      groups.resolved.push(message);
    } else {
      groups.other.push(message);
    }
  }
  return groups;
}
