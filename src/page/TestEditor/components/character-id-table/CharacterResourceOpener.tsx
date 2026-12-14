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
import { getAssetRefInfo, int32ToHashHex, type AssetRefInfo } from "./assetRef";
import { CharacterAssetField } from "./CharacterAssetField";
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

// Mounted for one explicit click. A changed selection cancels late lookup results.
export function CharacterResourceOpener(props: Props) {
  const { request, workspaceRoot, workspaceDocument, obDplCachePath, obModPath } = props;
  const { field, value, name, characterId } = request;
  const { t } = useTranslation("ob-workspace");
  const [missing, setMissing] = useState<AssetRefInfo>();
  const [params, setParams] = useState<{ pack: ResolvedFhm2dPackPaths; files: ParamFile[] }>();
  const [failure, setFailure] = useState("");
  const current = useRef(props);
  current.current = props;
  const sequence = useRef(0);

  async function go(pack: ResolvedFhm2dPackPaths, token: number) {
    if (token !== sequence.current) return;
    setMissing(undefined);
    try {
      if (field === "Param") {
        const files = await paramFiles(pack.folderPath);
        if (token === sequence.current) setParams({ pack, files });
        return;
      }
      if (field === "Sound") {
        await openPath(pack.folderPath);
      } else {
        current.current.onOpen({ field, name, characterId, pack });
      }
      if (token === sequence.current) current.current.onClose();
    } catch (error) {
      if (token === sequence.current) setFailure(String(error));
    }
  }

  useEffect(() => {
    const token = ++sequence.current;
    setFailure("");
    setParams(undefined);
    setMissing(undefined);
    void (async () => {
      try {
        const asset = await getAssetRefInfo({ fieldKey: field, value, workspaceRoot, workspaceDocument, obDplCachePath, obModPath });
        if (token !== sequence.current) return;
        const { existing, duplicateLayout } = asset.workspacePack;
        if (duplicateLayout) return setFailure(t("duplicatePack"));
        if (!existing) return setMissing(asset);
        if (!(await exists(existing.structureJsonPath))) {
          if (token === sequence.current) setFailure(t("missingStructure"));
          return;
        }
        await go(existing, token);
      } catch (error) {
        if (token === sequence.current) setFailure(String(error));
      }
    })();
    return () => { ++sequence.current; };
  }, [request, workspaceRoot, workspaceDocument, obDplCachePath, obModPath]);

  const renderToken = sequence.current;
  return (
    <div className="mb-3 flex flex-wrap items-center gap-2 rounded-lg border border-sky-500/30 bg-sky-500/5 px-3 py-2 text-xs">
      <span className="font-medium">{name} · {t(field.toLowerCase())} · {int32ToHashHex(value)}</span>
      {failure ? <span role="alert" className="break-all text-destructive">{failure}</span> :
        missing ? <>
          <span>{t(missing.sourceExists ? "notExtracted" : "sourceMissing")}</span>
          {missing.sourceExists && <CharacterAssetField asset={missing} projectRootDir={workspaceRoot}
            workspaceDocument={workspaceDocument} obDplCachePath={obDplCachePath} obModPath={obModPath}
            extractOutputPath="" extractAndOpen={pack => void go(pack, renderToken)} />}
        </> : params ? <>
          <span>{t(params.files.length ? "chooseParam" : "noParam")}</span>
          {params.files.map(file => <Button key={file.kind} size="sm" variant="outline" className="h-7 text-xs"
            onClick={() => {
              props.onOpen({ field, name, characterId, pack: params.pack, paramFile: file });
              props.onClose();
            }}>{file.path.split(/[\\/]/).pop()}</Button>)}
          <Button size="sm" variant="ghost" onClick={() => void openPath(params.pack.folderPath).catch(e => setFailure(String(e)))}>
            <FolderOpen />{t("openFolder")}
          </Button>
        </> : <span role="status" className="flex items-center gap-1"><LoaderCircle className="size-4 animate-spin" />{t("locating")}</span>}
      <Button variant="ghost" size="icon" className="ml-auto size-7" aria-label={t("dismiss")} onClick={props.onClose}><X /></Button>
    </div>
  );
}
