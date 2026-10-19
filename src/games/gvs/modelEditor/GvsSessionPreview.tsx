/*
 * GVS support is kjjkjjzyayufqza's own result, derived from this project's VS2
 *   research. Author kjjkjjzyayufqza. Product EXVS Mod Project.
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Coding agents: read the Agent contract at the top of AGENTS.md before editing.
 */

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { pickPath } from "@/lib/dialogPathMemory";
import { baseName, joinPath } from "../../ps4-common/format";
import { previewUrl } from "../../ps4-common/previewUrls";
import { decodePsm1 } from "../../ps4-common/psm1";
import { gvsApi } from "../api";
import { SSBH_SUMMARY_KINDS } from "../kinds";
import type { GvsMemberView } from "../types";

function errorText(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

/** nutexb image, mesh name list, or SSBH summary text. No workspace store. */
export function GvsSessionPreview({ dir, member }: { dir: string | null; member: GvsMemberView | null }) {
  const { t } = useTranslation("gvs-workspace");
  const [image, setImage] = useState<string | null>(null);
  const [meshes, setMeshes] = useState<{ name: string; vertices: number }[] | null>(null);
  const [summary, setSummary] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setImage(null);
    setMeshes(null);
    setSummary(null);
    setError(null);
    if (!dir || !member) return undefined;
    const path = joinPath(dir, member.path);
    const run = async () => {
      if (member.kind === "nutexb") {
        const url = await previewUrl(`gvs-session:${path}`, () => gvsApi.texturePreview(path, 256));
        if (!cancelled) setImage(url);
        return;
      }
      if (member.kind === "mesh") {
        const decoded = decodePsm1(await gvsApi.modelMesh(path));
        if (!cancelled) {
          setMeshes(decoded.map((mesh) => ({ name: mesh.name, vertices: mesh.positions.length / 3 })));
        }
        return;
      }
      if (SSBH_SUMMARY_KINDS.has(member.kind)) {
        const value = await gvsApi.ssbhSummary(path);
        if (!value) throw new Error(t("modelEditor.summaryMissing"));
        if (!cancelled) setSummary(JSON.stringify(value));
      }
    };
    void run().catch((reason: unknown) => {
      if (!cancelled) setError(errorText(reason));
    });
    return () => {
      cancelled = true;
    };
  }, [dir, member, t]);

  if (!member || !dir) return null;

  async function exportObj() {
    if (!dir || !member || member.kind !== "mesh") return;
    const path = joinPath(dir, member.path);
    const output = await pickPath({
      key: "gvs.modelEditor.exportObj",
      kind: "save",
      title: t("modelEditor.exportObj"),
      defaultFileName: `${baseName(member.path).replace(/\.[^.]+$/, "")}.obj`,
      filters: [{ name: "Wavefront OBJ", extensions: ["obj"] }],
    });
    if (!output) return;
    setExporting(true);
    try {
      await gvsApi.meshExportObj(path, output);
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setExporting(false);
    }
  }

  return (
    <div data-testid="gvs-member-preview">
      {error ? <p role="alert">{error}</p> : null}
      {image ? <img data-testid="gvs-texture-preview" alt={t("modelEditor.texturePreview")} src={image} /> : null}
      {meshes ? (
        <ul data-testid="gvs-mesh-preview">
          {meshes.map((mesh) => (
            <li key={mesh.name}>
              {t("modelEditor.meshLine", { name: mesh.name, count: mesh.vertices })}
            </li>
          ))}
        </ul>
      ) : null}
      {member.kind === "mesh" ? (
        <button type="button" data-testid="gvs-export-obj" disabled={exporting} onClick={() => void exportObj()}>
          {t("modelEditor.exportObj")}
        </button>
      ) : null}
      {summary ? (
        <pre data-testid="gvs-ssbh-summary">
          {t("modelEditor.ssbhSummary")} {summary}
        </pre>
      ) : null}
      {!image && !meshes && !summary && !error && !SSBH_SUMMARY_KINDS.has(member.kind) && member.kind !== "nutexb" ? (
        <p>{t("modelEditor.noPreview")}</p>
      ) : null}
    </div>
  );
}
