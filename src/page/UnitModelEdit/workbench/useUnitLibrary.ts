import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useConfigStore } from "@/store/configStore";
import { loadLibrary, lookup, prepare, readClips, type Library, type Motion, type Selection, type Unit } from "./library";
import { assetPlainName } from "@/page/TestEditor/components/character-id-table/assetName";

const key = (path?: string | null) => path?.replaceAll("/", "\\").toLowerCase();
export type UnitLink = { root: string; name: string; characterId: number; workspaceRoot?: string };

function useDescribeError() {
  const { t } = useTranslation("ob-workspace");
  return useCallback((error: unknown) => {
    const code = error instanceof Error ? error.message : String(error);
    return t("studio." + code, { defaultValue: t(code, { defaultValue: code }) });
  }, [t]);
}

/** Reads the workspace's unit library (character ID table, list, series, cost) and reloads it when the configured paths change. */
export function useLibrary(active: boolean, workspaceRoot?: string) {
  const store = useConfigStore(s => s.store);
  const cache = useConfigStore(s => s.obDplCachePath);
  const workspace = useConfigStore(s => s.testEditorFolder);
  const mod = useConfigStore(s => s.obModPath);
  const describe = useDescribeError();
  const [library, setLibrary] = useState<Library>();
  const [version, setVersion] = useState(0);
  const [loading, setLoading] = useState(false);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    if (!active || !store) return;
    let live = true;
    setLoading(true);
    setProblem("");
    void loadLibrary(workspaceRoot).then(next => { if (live) setLibrary(next); }).catch(error => {
      if (live) { setLibrary(undefined); setProblem(describe(error)); }
    }).finally(() => { if (live) setLoading(false); });
    return () => { live = false; };
  }, [active, version, store, cache, workspace, mod, workspaceRoot, describe]);
  const refresh = useCallback(() => setVersion(v => v + 1), []);
  return { library, loading, problem, refresh };
}
export type LibraryData = ReturnType<typeof useLibrary>;

/**
 * The unit library plus opening a unit's unpacked model folder through `load`. With `motions` (the default) the
 * unit's motion pack is resolved and its clips read too; the unit model editor only needs the model.
 */
export function useUnitLibrary(active: boolean, root: string | null, link: UnitLink | undefined,
  load: (path: string) => Promise<void>, blocked: boolean, { motions = true }: { motions?: boolean } = {}) {
  const { t } = useTranslation("ob-workspace");
  const describe = useDescribeError();
  const data = useLibrary(active, link?.workspaceRoot);
  const { library } = data;
  const [selection, setSelection] = useState<Selection>();
  const [loaded, setLoaded] = useState<{ root: string; workspaceRoot: string; unit: Unit; clips: Motion[]; structure?: string }>();
  const [selecting, setSelecting] = useState(false);
  const [problem, setProblem] = useState("");
  const token = useRef(0);

  // A reloaded library cancels pending lookups and keeps the opened unit only while its row is unchanged.
  useEffect(() => {
    ++token.current;
    setSelecting(false);
    setSelection(undefined);
    setProblem("");
    setLoaded(prev => {
      const unit = prev && library?.units.find(u => u.id === prev.unit.id &&
        u.model === prev.unit.model && u.motion === prev.unit.motion);
      return prev && library && unit && key(library.workspaceRoot) === key(prev.workspaceRoot) ? { ...prev, unit } : undefined;
    });
  }, [library]);

  const select = useCallback(async (unit: Unit, extract = false, linkedRoot?: string) => {
    if (!library || blocked) return;
    const id = ++token.current;
    setSelecting(true);
    setProblem("");
    setSelection(undefined);
    try {
      const next = await lookup(library, unit, motions);
      if (id !== token.current) return;
      if (linkedRoot && key(next.model.workspacePack.existing?.folderPath) !== key(linkedRoot)) return;
      const model = await prepare(library, next.model, extract);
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
      const motion = await prepare(library, next.motion, extract);
      if (id !== token.current) return;
      if (!motion) {
        if (next.motion.sourceExists) setSelection(next);
        else setProblem(t("studio.noMotionSource") + " · " + assetPlainName(next.motion));
        return;
      }
      const clips = await readClips(motion.structureJsonPath);
      if (id === token.current) setLoaded({ ...current, clips, structure: motion.structureJsonPath });
    } catch (error) {
      if (id === token.current) setProblem(describe(error));
    } finally {
      if (id === token.current) setSelecting(false);
    }
  }, [library, blocked, root, load, describe, t, motions]);

  // The workspace already opened the model. Resolve only that exact row's motion pack.
  const loading = data.loading || selecting;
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
    loading, problem: problem || data.problem, selection, select, refresh: data.refresh,
    cancel: () => setSelection(undefined) };
}
export type LibraryState = ReturnType<typeof useUnitLibrary>;
