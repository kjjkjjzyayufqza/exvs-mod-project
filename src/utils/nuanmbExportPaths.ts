import { joinPreviewPath } from "@/components/fhm2d-metadata/pathPreview";

// The directory is the marker: a loose export must not contain a manifest
// (or any other non-NUANMB file) that a packer could mistake for a project.
export const FOLDER_LAYOUT = "FOLDER LAYOUT";
export const EXPORT_ONLY_ERROR =
  "FOLDER LAYOUT is for viewing only. Use the default Motion export for editing or repacking.";

export function nuanmbExportRoot(parent: string, name: string): string {
  return joinPreviewPath(parent, name + " [" + FOLDER_LAYOUT + "]");
}

export function isNuanmbExportPath(path: string): boolean {
  return path.split(/[\\/]/).some((part) =>
    / \[FOLDER LAYOUT\](?:_structure\.json|\.json)?[. ]*$/i.test(part),
  );
}

export function assertNotNuanmbExport(...paths: string[]): void {
  if (paths.some(isNuanmbExportPath)) throw new Error(EXPORT_ONLY_ERROR);
}
