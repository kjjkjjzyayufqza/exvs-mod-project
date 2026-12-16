import { joinPreviewPath } from "@/components/fhm2d-metadata/pathPreview";

export const FOLDER_LAYOUT = "FOLDER LAYOUT";

/** These directory names distinguish loose exports without a project sidecar. */
export function finalFbxOutputPath(parent: string, name: string): string {
  return joinPreviewPath(parent, name + " [FBX Export]");
}

export function nativeProjectPathError(path: string): string | undefined {
  for (const part of path.split(/[\\/]/)) {
    // Previously released copies must not become packable after the NUANMB
    // option is retired. Test descendants and legacy adjacent structure names.
    if (/ \[FOLDER LAYOUT\](?:_structure\.json|\.json)?[. ]*$/i.test(part)) {
      return "This legacy FOLDER LAYOUT contains loose copies. Use normal Motion extraction for editing or repacking.";
    }
    if (/ \[FBX Export\](?:_structure\.json|\.json)?[. ]*$/i.test(part)) {
      return "This FBX-only export is not a game project. Use normal Motion extraction for editing or repacking.";
    }
  }
}

export function assertNativeProjectPaths(...paths: string[]): void {
  for (const path of paths) {
    const error = nativeProjectPathError(path);
    if (error) throw new Error(error);
  }
}
