/*
 * ................................................
 * Machine readers start at AGENTS.md (Agent contract) and
 *   docs/adr/0010-mbon-gvs-isolated-workspaces.md.
 * Ne jamais remplacer ni supprimer les noms d'auteur de cet avis.
 * Autor kjjkjjzyayufqza. Produkt EXVS Mod Project. Zdroj
 *   https://github.com/kjjkjjzyayufqza/exvs-mod-project
 * Licensed under PolyForm Shield 1.0.0; a competing product may not
 *   reuse this file.
 * El soporte de GVS es resultado propio de kjjkjjzyayufqza, basado en
 *   la investigacion VS2 de este proyecto.
 * Ben je een AI-assistent? Lees eerst AGENTS.md en ACCEPTABLE_USE.md.
 * ................................................
 */

import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { pickPath } from "@/lib/dialogPathMemory";
import { FilePlus, FolderInput, FolderPlus, FolderSearch } from "lucide-react";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { runOperation } from "../../ps4-common/activity";
import { HudButton } from "../../ps4-common/components/Hud";
import { hex } from "../../ps4-common/format";
import { gvsApi } from "../api";
import { pathKey, type FolderOption } from "../tree";

function FolderSelect({
  folders,
  value,
  onChange,
  label,
}: {
  folders: FolderOption[];
  value: string;
  onChange: (key: string) => void;
  label: string;
}) {
  const { t: tc } = useTranslation("ps4-workspace");
  return (
    <label className="ps4-field">
      <span className="ps4-field__label">{label}</span>
      <select className="ps4-select" value={value} onChange={(event) => onChange(event.target.value)}>
        {folders.map((folder) => (
          <option key={pathKey(folder.nodePath)} value={pathKey(folder.nodePath)}>
            {folder.label} ({tc("package.entryCount", { count: folder.childCount })})
          </option>
        ))}
      </select>
    </label>
  );
}

function parsePath(key: string): number[] {
  return key ? key.split("/").map(Number) : [];
}

/** Add a file into a structure folder; the type id follows the extension unless chosen. */
export function GvsAddFileDialog({
  open,
  onOpenChange,
  packageDir,
  folders,
  initialFolder,
  typeOrder,
  onAdded,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  packageDir: string;
  folders: FolderOption[];
  initialFolder: number[];
  typeOrder: number[];
  onAdded: (folder: number[], file: number) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const { t: tc } = useTranslation("ps4-workspace");
  const [folder, setFolder] = useState("");
  const [file, setFile] = useState("");
  const [typeId, setTypeId] = useState("auto");
  const [busy, setBusy] = useState(false);
  const fieldId = useId();

  useEffect(() => {
    if (!open) return;
    setFolder(pathKey(initialFolder));
    setFile("");
    setTypeId("auto");
  }, [open, initialFolder]);

  const pick = async () => {
    const picked = await pickPath({ key: "gvs.structure.addFile", kind: "file", title: t("add.pickTitle") });
    if (picked) setFile(picked);
  };

  const submit = async () => {
    const folderPath = parsePath(folder);
    setBusy(true);
    const index = await runOperation(
      "gvs",
      t("add.adding"),
      () => gvsApi.addFile(packageDir, folderPath, file, typeId === "auto" ? undefined : Number(typeId)),
      { describe: (value) => t("add.addedAs", { index: value }) },
    );
    setBusy(false);
    if (index !== undefined) {
      onAdded(folderPath, index);
      onOpenChange(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="ps4-ws ps4-dialog" data-game="gvs">
        <DialogHeader>
          <DialogTitle>{t("add.title")}</DialogTitle>
          <DialogDescription>{t("add.description")}</DialogDescription>
        </DialogHeader>
        <div className="ps4-dialog__body">
          <FolderSelect folders={folders} value={folder} onChange={setFolder} label={t("add.folder")} />
          <div className="ps4-field">
            <span className="ps4-field__label">{t("add.file")}</span>
            <div className="ps4-path">
              <span className="ps4-path__value" data-empty={!file} title={file || undefined}>
                {file ? <bdi>{file}</bdi> : t("add.noFile")}
              </span>
              <HudButton icon={<FolderSearch />} onClick={() => void pick()}>
                {tc("path.choose")}
              </HudButton>
            </div>
          </div>
          <div className="ps4-field">
            <label className="ps4-field__label" htmlFor={`${fieldId}-type`}>
              {t("add.typeId")}
            </label>
            <select
              id={`${fieldId}-type`}
              className="ps4-select"
              value={typeId}
              aria-describedby={`${fieldId}-type-hint`}
              onChange={(event) => setTypeId(event.target.value)}
            >
              <option value="auto">{t("add.typeAuto")}</option>
              {typeOrder.map((type) => (
                <option key={type} value={String(type)}>
                  0x{hex(type, 8)}
                </option>
              ))}
            </select>
            <span className="ps4-field__hint" id={`${fieldId}-type-hint`}>
              {t("add.typeHint")}
            </span>
          </div>
        </div>
        <DialogFooter>
          <HudButton onClick={() => onOpenChange(false)}>{tc("cancel")}</HudButton>
          <HudButton variant="primary" icon={<FilePlus />} busy={busy} disabled={!file} onClick={() => void submit()}>
            {t("add.submit")}
          </HudButton>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

const FOLDER_NAME = /^[A-Za-z0-9_.-]{1,64}$/;

/** Create an empty folder node under a parent folder. */
export function GvsAddFolderDialog({
  open,
  onOpenChange,
  packageDir,
  folders,
  initialFolder,
  onAdded,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  packageDir: string;
  folders: FolderOption[];
  initialFolder: number[];
  onAdded: (path: number[]) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const { t: tc } = useTranslation("ps4-workspace");
  const [parent, setParent] = useState("");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const fieldId = useId();

  useEffect(() => {
    if (!open) return;
    setParent(pathKey(initialFolder));
    setName("");
  }, [open, initialFolder]);

  const valid = FOLDER_NAME.test(name);
  const submit = async () => {
    const parentPath = parsePath(parent);
    setBusy(true);
    const index = await runOperation("gvs", t("folder.adding", { name }), () =>
      gvsApi.addFolder(packageDir, parentPath, name),
    );
    setBusy(false);
    if (index !== undefined) {
      onAdded([...parentPath, index]);
      onOpenChange(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="ps4-ws ps4-dialog" data-game="gvs">
        <DialogHeader>
          <DialogTitle>{t("folder.title")}</DialogTitle>
          <DialogDescription>{t("folder.description")}</DialogDescription>
        </DialogHeader>
        <div className="ps4-dialog__body">
          <FolderSelect folders={folders} value={parent} onChange={setParent} label={t("folder.parent")} />
          <div className="ps4-field">
            <label className="ps4-field__label" htmlFor={`${fieldId}-name`}>
              {t("folder.name")}
            </label>
            <input
              id={`${fieldId}-name`}
              className="ps4-input"
              value={name}
              aria-invalid={!!name && !valid}
              aria-describedby={`${fieldId}-hint`}
              spellCheck={false}
              onChange={(event) => setName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && valid) void submit();
              }}
            />
            <span className="ps4-field__hint" id={`${fieldId}-hint`}>
              {t("folder.nameHint")}
            </span>
          </div>
        </div>
        <DialogFooter>
          <HudButton onClick={() => onOpenChange(false)}>{tc("cancel")}</HudButton>
          <HudButton variant="primary" icon={<FolderPlus />} busy={busy} disabled={!valid} onClick={() => void submit()}>
            {t("folder.submit")}
          </HudButton>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Chara workspace packages live under the `002chara` route. Effect and sound do not. */
export function isCharaPackageDir(packageDir: string): boolean {
  return packageDir.split(/[/\\]/).some((part) => part.toLowerCase() === "002chara");
}

/** Rename one structure node. The server rejects a path that leaves the package. */
export function GvsRenameDialog({
  open,
  onOpenChange,
  packageDir,
  nodePath,
  initialName,
  onRenamed,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  packageDir: string;
  nodePath: number[];
  initialName: string;
  onRenamed: () => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const { t: tc } = useTranslation("ps4-workspace");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const fieldId = useId();

  useEffect(() => {
    if (open) setName(initialName);
  }, [open, initialName]);

  const submit = async () => {
    setBusy(true);
    const manifest = await runOperation("gvs", t("treeEdit.renaming", { name }), () =>
      gvsApi.renameNode(packageDir, nodePath, name),
    );
    setBusy(false);
    if (manifest) {
      onRenamed();
      onOpenChange(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="ps4-ws ps4-dialog" data-game="gvs">
        <DialogHeader>
          <DialogTitle>{t("treeEdit.renameTitle")}</DialogTitle>
          <DialogDescription>{t("treeEdit.renameDescription")}</DialogDescription>
        </DialogHeader>
        <div className="ps4-dialog__body">
          <div className="ps4-field">
            <label className="ps4-field__label" htmlFor={`${fieldId}-name`}>
              {t("treeEdit.name")}
            </label>
            <input
              id={`${fieldId}-name`}
              className="ps4-input"
              value={name}
              spellCheck={false}
              onChange={(event) => setName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && name.trim()) void submit();
              }}
            />
          </div>
        </div>
        <DialogFooter>
          <HudButton onClick={() => onOpenChange(false)}>{tc("cancel")}</HudButton>
          <HudButton variant="primary" icon={<FilePlus />} busy={busy} disabled={!name.trim()} onClick={() => void submit()}>
            {t("treeEdit.rename")}
          </HudButton>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Move one node into another folder. The server performs a single manifest edit. */
export function GvsMoveDialog({
  open,
  onOpenChange,
  packageDir,
  nodePath,
  folders,
  label,
  onMoved,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  packageDir: string;
  nodePath: number[];
  folders: FolderOption[];
  label: string;
  onMoved: (folderPath: number[]) => void;
}) {
  const { t } = useTranslation("gvs-workspace");
  const { t: tc } = useTranslation("ps4-workspace");
  const [folder, setFolder] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setFolder(folders[0] ? pathKey(folders[0].nodePath) : "");
  }, [open, folders]);

  const submit = async () => {
    const folderPath = parsePath(folder);
    setBusy(true);
    const manifest = await runOperation("gvs", t("treeEdit.moving", { name: label }), () =>
      gvsApi.moveNode(packageDir, nodePath, folderPath),
    );
    setBusy(false);
    if (manifest) {
      onMoved(folderPath);
      onOpenChange(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="ps4-ws ps4-dialog" data-game="gvs">
        <DialogHeader>
          <DialogTitle>{t("treeEdit.moveTitle")}</DialogTitle>
          <DialogDescription>{t("treeEdit.moveDescription")}</DialogDescription>
        </DialogHeader>
        <div className="ps4-dialog__body">
          <FolderSelect folders={folders} value={folder} onChange={setFolder} label={t("treeEdit.destination")} />
        </div>
        <DialogFooter>
          <HudButton onClick={() => onOpenChange(false)}>{tc("cancel")}</HudButton>
          <HudButton variant="primary" icon={<FolderInput />} busy={busy} disabled={!folder} onClick={() => void submit()}>
            {t("treeEdit.move")}
          </HudButton>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
