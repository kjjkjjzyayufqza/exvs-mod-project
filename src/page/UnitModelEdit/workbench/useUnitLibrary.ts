import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useConfigStore } from "@/store/configStore";
import { loadLibrary, lookup, prepare, readClips, type Library, type Motion, type Selection, type Unit } from "./library";
import { int32ToHashHex } from "@/page/TestEditor/components/character-id-table/assetRef";

const key = (path?: string | null) => path?.replaceAll("/", "\\").toLowerCase();
export type UnitLink = { root: string; name: string; characterId: number; workspaceRoot?: string };

export function useUnitLibrary(active: boolean, root: string | null, link: UnitLink | undefined,
  load: (path: string) => Promise<void>, blocked: boolean) {
  const { t, i18n } = useTranslation("ob-workspace");
  const store = useConfigStore(s => s.store);
  const cache = useConfigStore(s => s.obDplCachePath);
  const workspace = useConfigStore(s => s.testEditorFolder);
  const mod = useConfigStore(s => s.obModPath);
  const [library, setLibrary] = useState<Library>();
  const [version, setVersion] = useState(0);
  const [selection, setSelection] = useState<Selection>();
  const [loaded, setLoaded] = useState<{ root: string; workspaceRoot: string; unit: Unit; clips: Motion[]; structure?: string }>();
  const [loading, setLoading] = useState(false);
  const [problem, setProblem] = useState("");
  const token = useRef(0);
  const zh = i18n.language.startsWith("zh");
  const describe = useCallback((error: unknown) => {
    const code = error instanceof Error ? error.message : String(error);
    return t("studio." + code, { defaultValue: t(code, { defaultValue: code }) });
  }, [t]);

  useEffect(() => {
    if (!active || !store) return;
    const id = ++token.current;
    setLoading(true);
    setProblem("");
    setSelection(undefined);
    void loadLibrary(zh, link?.workspaceRoot).then(next => {
      if (id !== token.current) return;
      setLibrary(next);
      setLoaded(prev => {
        const unit = prev && next.units.find(u => u.id === prev.unit.id &&
          u.model === prev.unit.model && u.motion === prev.unit.motion);
        return prev && unit && key(next.workspaceRoot) === key(prev.workspaceRoot) ? { ...prev, unit } : undefined;
      });
    }).catch(error => {
      if (id === token.current) { setLibrary(undefined); setLoaded(undefined); setProblem(describe(error)); }
    }).finally(() => { if (id === token.current) setLoading(false); });
    return () => { ++token.current; };
  }, [active, version, store, cache, workspace, mod, link?.workspaceRoot, zh, describe]);

  const select = useCallback(async (unit: Unit, extract = false, linkedRoot?: string) => {
    if (!library || blocked) return;
    const id = ++token.current;
    setLoading(true);
    setProblem("");
    setSelection(undefined);
    try {
      const next = await lookup(library, unit);
      if (id !== token.current) return;
      if (linkedRoot && key(next.model.workspacePack.existing?.folderPath) !== key(linkedRoot)) return;
      const model = await prepare(next.model, extract);
      if (id !== token.current) return;
      if (!model) {
        if (!next.model.sourceExists) throw new Error("sourceMissing");
        setSelection(next);
        return;
      }
      if (key(root) !== key(model.folderPath)) await load(model.folderPath);
      if (id !== token.current) return;
      const current = { root: model.folderPath, workspaceRoot: library.workspaceRoot, unit, clips: [] as Motion[] };
      setLoaded(current);
      if (!next.motion) return;
      const motion = await prepare(next.motion, extract);
      if (id !== token.current) return;
      if (!motion) {
        if (next.motion.sourceExists) setSelection(next);
        else setProblem(t("studio.noMotionSource") + " · " + int32ToHashHex(unit.motion));
        return;
      }
      const clips = await readClips(motion.structureJsonPath);
      if (id === token.current) setLoaded({ ...current, clips, structure: motion.structureJsonPath });
    } catch (error) {
      if (id === token.current) setProblem(describe(error));
    } finally {
      if (id === token.current) setLoading(false);
    }
  }, [library, blocked, root, load, describe, t]);

  // The workspace already opened the model. Resolve only that exact row's motion pack.
  const associated = useRef<{ link: UnitLink; library: Library } | null>(null);
  useEffect(() => {
    if (!active || !link || key(root) !== key(link.root) || !library || loading || blocked) return;
    if (associated.current?.link === link && associated.current.library === library) return;
    const unit = library.units.find(u => u.id === link.characterId);
    if (unit) {
      associated.current = { link, library };
      void select(unit, false, link.root);
    }
  }, [active, link, root, library, select, loading, blocked]);

  return { library, loaded: loaded && key(loaded.root) === key(root) ? loaded : undefined,
    loading, problem, selection, select, refresh: () => setVersion(v => v + 1),
    cancel: () => setSelection(undefined) };
}
export type LibraryState = ReturnType<typeof useUnitLibrary>;
