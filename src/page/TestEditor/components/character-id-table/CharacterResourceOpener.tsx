import { useEffect, useRef, useState } from "react";
import { readDir, exists } from "@tauri-apps/plugin-fs";
import { join } from "@tauri-apps/api/path";
import { openPath } from "@tauri-apps/plugin-opener";
import { X, LoaderCircle, FolderOpen } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import type { ResolvedFhm2dPackPaths } from "@/services/testEditorWorkspace/paths";
import type { TestEditorWorkspaceDocument } from "@/services/testEditorWorkspace/types";
import { characterParamFileNameForKind } from "@/services/testEditorWorkspace/workspaceContentExtract";
import { PARAM_KINDS } from "../param-editor/paramKinds";
import { getAssetRefInfo } from "./assetRef";
import { packFolderName } from "./assetName";
import type { OpenResource, ResourceField, ResourceTarget } from "./characterResourceNavigation";

export interface ResourceRequest {
  field: ResourceField;
  value: number;
  characterId: number;
  name: string;
}

interface Props {
  request: ResourceRequest;
  workspaceRoot: string;
  workspaceDocument: TestEditorWorkspaceDocument;
  obDplCachePath: string;
  obModPath: string;
  onOpen: OpenResource;
  onClose: () => void;
}

type ParamFile = NonNullable<ResourceTarget["paramFile"]>;

async function paramFiles(folder: string): Promise<ParamFile[]> {
  const files = (await readDir(folder)).filter(entry => entry.isFile && !entry.isSymlink);
  const result: ParamFile[] = [];
  for (const kind of PARAM_KINDS) {
    const expected = characterParamFileNameForKind(kind.id);
    const file = files.find(f => f.name.toLowerCase() === expected);
    if (file) result.push({ kind: kind.id, path: await join(folder, file.name) });
  }
  return result;
}

/**
 * Opens an already unpacked workspace pack in its editor for one explicit click.
 * It never extracts: unpacking stays with the field's own extract action.
 * A changed selection cancels late lookup results.
 */
export function CharacterResourceOpener(props: Props) {
  const { request, workspaceRoot, workspaceDocument, obDplCachePath, obModPath } = props;
  const { field, value, name, characterId } = request;
  const { t } = useTranslation("ob-workspace");
  const [pack, setPack] = useState<ResolvedFhm2dPackPaths>();
  const [params, setParams] = useState<ParamFile[]>();
  const [failure, setFailure] = useState("");
  const current = useRef(props);
  current.current = props;

  useEffect(() => {
    let live = true;
    setFailure("");
    setParams(undefined);
    setPack(undefined);
    void (async () => {
      try {
        const asset = await getAssetRefInfo({ fieldKey: field, value, workspaceRoot, workspaceDocument, obDplCachePath, obModPath });
        if (!live) return;
        const { existing, duplicateLayout } = asset.workspacePack;
        if (duplicateLayout) return setFailure(t("duplicatePack"));
        if (!existing) return setFailure(t("notInWorkspace"));
        setPack(existing);
        if (!(await exists(existing.structureJsonPath))) {
          if (live) setFailure(t("missingStructure"));
          return;
        }
        if (field === "Param") {
          const files = await paramFiles(existing.folderPath);
          if (live) setParams(files);
          return;
        }
        if (field === "Sound") await openPath(existing.folderPath);
        else current.current.onOpen({ field, name, characterId, pack: existing });
        if (live) current.current.onClose();
      } catch (error) {
        if (live) setFailure(String(error));
      }
    })();
    return () => { live = false; };
  }, [request, workspaceRoot, workspaceDocument, obDplCachePath, obModPath]);

  return (
    <div className="mb-3 flex flex-wrap items-center gap-2 rounded-lg border bg-muted/40 px-3 py-2 text-xs">
      <span className="font-medium">
        {name} · {t(field.toLowerCase())}
        {pack && <span className="ml-1 font-mono font-normal text-muted-foreground">{packFolderName(pack.folderPath)}</span>}
      </span>
      {failure ? <span role="alert" className="break-all text-destructive">{failure}</span> :
        pack && params ? <>
          <span>{t(params.length ? "chooseParam" : "noParam")}</span>
          {params.map(file => <Button key={file.kind} size="sm" variant="outline" className="h-7 text-xs"
            onClick={() => {
              props.onOpen({ field, name, characterId, pack, paramFile: file });
              props.onClose();
            }}>{file.path.split(/[\\/]/).pop()}</Button>)}
          <Button size="sm" variant="ghost" onClick={() => void openPath(pack.folderPath).catch(e => setFailure(String(e)))}>
            <FolderOpen />{t("openFolder")}
          </Button>
        </> : <span role="status" className="flex items-center gap-1 text-muted-foreground">
          <LoaderCircle className="size-4 animate-spin" />{t("locating")}
        </span>}
      <Button variant="ghost" size="icon" className="ml-auto size-7" aria-label={t("dismiss")} onClick={props.onClose}><X /></Button>
    </div>
  );
}
