import {
  useDeferredValue,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { Check, ChevronsUpDown } from "lucide-react";
import { useShallow } from "zustand/react/shallow";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import { useSceneTextureManagerStore } from "../store/sceneTextureManagerStore";
import { useNumatbTextureOptionsOverride } from "@/components/ssbh-model-preview/numatbTextureOptionsContext";
import { useTranslation } from "react-i18next";

const MAX_OPTIONS_WITHOUT_QUERY = 80;
const MAX_OPTIONS_FILTERED = 200;
const MENU_GAP_PX = 4;
const MENU_MAX_HEIGHT_PX = 240;

interface MenuPosition {
  top: number;
  left: number;
  width: number;
  maxHeight: number;
}

interface SceneTextureSelectPickerProps {
  value: string;
  paramId: string;
  onChange: (basename: string) => void;
  disabled?: boolean;
  className?: string;
}

function stripNutexbExtension(value: string): string {
  return value.replace(/\.nutexb$/i, "");
}

function normalizeTextureBasename(value: string): string {
  const trimmed = value.trim();
  if (!trimmed) return "";
  const filename = trimmed.replace(/\\/g, "/").split("/").pop() ?? trimmed;
  return stripNutexbExtension(filename);
}

function normalizeTextureReference(value: string, preservePaths: boolean): string {
  return preservePaths
    ? stripNutexbExtension(value.trim().replace(/\\/g, "/"))
    : normalizeTextureBasename(value);
}

function findCurrentTextureOption(options: string[], value: string, preservePaths: boolean): string | undefined {
  const normalized = normalizeTextureReference(value, preservePaths).toLowerCase();
  const exact = options.find((option) => option.toLowerCase() === normalized);
  if (exact || !preservePaths) return exact;
  const stockAlias = /^(?:(?:\.\.\/)*(?:share\/)?|\/002chara\/(?:[a-z0-9_-]+\/)*)textures(?:_\d+)?\/([^/]+)$/i.exec(normalized);
  if (!stockAlias) return undefined;
  return options.find((option) => !option.includes("/") && option.toLowerCase() === stockAlias[1]);
}

function buildOrderedTextureOptions(
  entries: Array<{ id: string; filename: string; referencedBy?: string[]; scope?: string }>,
  recentEntryIds: string[],
  currentValue: string,
  preservePaths: boolean,
): string[] {
  const modelEntries = entries.filter((entry) => entry.scope !== "info");
  const entryNameById = new Map(
    modelEntries.map((entry) => [entry.id, stripNutexbExtension(entry.filename)]),
  );
  const currentEntryName = findCurrentTextureOption(
    modelEntries.map((entry) => stripNutexbExtension(entry.filename)),
    currentValue,
    preservePaths,
  );
  const ordered: string[] = [];
  const seen = new Set<string>();

  const pushOption = (option: string | null | undefined) => {
    const trimmed = option?.trim();
    if (!trimmed) return;
    const key = trimmed.toLowerCase();
    if (seen.has(key)) return;
    seen.add(key);
    ordered.push(trimmed);
  };

  pushOption(currentEntryName ? stripNutexbExtension(currentEntryName) : null);
  for (const id of recentEntryIds) {
    pushOption(entryNameById.get(id));
  }
  for (const entry of modelEntries) {
    if ((entry.referencedBy?.length ?? 0) !== 0) continue;
    pushOption(stripNutexbExtension(entry.filename));
  }
  for (const entry of modelEntries) {
    if ((entry.referencedBy?.length ?? 0) === 0) continue;
    pushOption(stripNutexbExtension(entry.filename));
  }

  return ordered;
}

function measureMenuPosition(anchor: HTMLElement): MenuPosition {
  const rect = anchor.getBoundingClientRect();
  const viewportPadding = 12;
  const spaceBelow = window.innerHeight - rect.bottom - viewportPadding;
  const spaceAbove = rect.top - viewportPadding;
  const openUpward = spaceBelow < 160 && spaceAbove > spaceBelow;
  const maxHeight = Math.min(
    MENU_MAX_HEIGHT_PX,
    Math.max(120, openUpward ? spaceAbove - MENU_GAP_PX : spaceBelow - MENU_GAP_PX),
  );

  return {
    left: rect.left,
    width: rect.width,
    top: openUpward
      ? rect.top - MENU_GAP_PX - maxHeight
      : rect.bottom + MENU_GAP_PX,
    maxHeight,
  };
}

export function SceneTextureSelectPicker({
  value,
  paramId: _paramId,
  onChange,
  disabled,
  className,
}: SceneTextureSelectPickerProps) {
  const instanceId = useId();
  const { t } = useTranslation("scene-texture");
  const listboxId = `${instanceId}-texture-listbox`;
  const inputId = `${instanceId}-texture-input`;
  const anchorRef = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const override = useNumatbTextureOptionsOverride();

  const sceneStore = useSceneTextureManagerStore(
    useShallow((state) => override ?? {
      entries: state.entries,
      recentEntryIds: state.recentEntryIds,
    }),
  );
  // Hosts other than the Scene Editor (e.g. the Unit Model Editor's DAE→SSBH flow)
  // inject their own package texture pool; fall back to the shared scene store.
  const { entries, recentEntryIds } = sceneStore;
  const preservePaths = override?.preserveTexturePaths ?? false;
  const [open, setOpen] = useState(false);
  const [inputValue, setInputValue] = useState(value);
  const [query, setQuery] = useState("");
  const [activeValue, setActiveValue] = useState<string | null>(null);
  const [menuPosition, setMenuPosition] = useState<MenuPosition | null>(null);
  const deferredQuery = useDeferredValue(query);

  useEffect(() => {
    setInputValue(value);
  }, [value]);

  useLayoutEffect(() => {
    if (!open || !anchorRef.current) {
      setMenuPosition(null);
      return;
    }

    const updatePosition = (event?: Event) => {
      if (!anchorRef.current) return;
      if (event?.target instanceof Node && menuRef.current?.contains(event.target)) return;
      const next = measureMenuPosition(anchorRef.current);
      setMenuPosition((current) =>
        current && current.top === next.top && current.left === next.left &&
        current.width === next.width && current.maxHeight === next.maxHeight
          ? current
          : next,
      );
    };

    updatePosition();
    window.addEventListener("resize", updatePosition);
    window.addEventListener("scroll", updatePosition, true);
    return () => {
      window.removeEventListener("resize", updatePosition);
      window.removeEventListener("scroll", updatePosition, true);
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const dismissOutside = (event: MouseEvent | TouchEvent) => {
      if (!(event.target instanceof Node)) return;
      if (anchorRef.current?.contains(event.target) || menuRef.current?.contains(event.target)) return;
      setOpen(false);
    };
    document.addEventListener("mousedown", dismissOutside, true);
    document.addEventListener("touchstart", dismissOutside, true);
    return () => {
      document.removeEventListener("mousedown", dismissOutside, true);
      document.removeEventListener("touchstart", dismissOutside, true);
    };
  }, [open]);

  const textureOptions = useMemo(
    () => open ? buildOrderedTextureOptions(entries, recentEntryIds, value, preservePaths) : [],
    [open, entries, recentEntryIds, value, preservePaths],
  );

  const normalizedQuery = useMemo(
    () => normalizeTextureReference(deferredQuery, preservePaths),
    [deferredQuery, preservePaths],
  );

  const queryTrim = normalizedQuery.toLowerCase();
  const { filteredOptions, filteredTruncated, exactMatch } = useMemo(() => {
    const limit = queryTrim ? MAX_OPTIONS_FILTERED : MAX_OPTIONS_WITHOUT_QUERY;
    const matches: string[] = [];
    let total = 0;
    let exact: string | null = null;
    for (const filename of textureOptions) {
      const key = filename.toLowerCase();
      if (queryTrim && !key.includes(queryTrim)) continue;
      total += 1;
      if (matches.length < limit) matches.push(filename);
      if (key === queryTrim) exact = filename;
    }
    return { filteredOptions: matches, filteredTruncated: total > limit, exactMatch: exact };
  }, [textureOptions, queryTrim]);
  const selectedValue = findCurrentTextureOption(textureOptions, value, preservePaths)?.toLowerCase() ?? "";
  const navigableOptions = useMemo(
    () => queryTrim && !exactMatch ? [...filteredOptions, inputValue.trim()] : filteredOptions,
    [filteredOptions, queryTrim, exactMatch, inputValue],
  );
  const activeIndex = Math.max(0,
    activeValue && navigableOptions.includes(activeValue)
      ? navigableOptions.indexOf(activeValue)
      : navigableOptions.findIndex((filename) => filename.toLowerCase() === selectedValue),
  );
  const activeId = open && navigableOptions.length ? `${listboxId}-option-${activeIndex}` : undefined;

  useEffect(() => {
    if (activeId) document.getElementById(activeId)?.scrollIntoView?.({ block: "nearest" });
  }, [activeId]);

  const openSuggestions = () => {
    setQuery("");
    setActiveValue(null);
    setOpen(true);
  };

  const commitValue = (next: string) => {
    const stripped = normalizeTextureReference(next, preservePaths);
    setInputValue(stripped);
    onChange(stripped);
  };

  const setInputOnly = (next: string) => {
    setInputValue(next);
    setQuery(next);
    setActiveValue(null);
    setOpen(true);
  };

  const selectOption = (filename: string) => {
    commitValue(filename);
    setOpen(false);
  };

  const menu =
    open && menuPosition
      ? createPortal(
            <div
              ref={menuRef}
              className="fixed z-[var(--z-popover-elevated)] overflow-y-auto overscroll-contain rounded-md border bg-popover text-popover-foreground shadow-md"
              style={{
                top: menuPosition.top,
                left: menuPosition.left,
                width: menuPosition.width,
                maxHeight: menuPosition.maxHeight,
              }}
              onWheel={(event) => event.stopPropagation()}
            >
              <div
                id={listboxId}
                role="listbox"
                aria-label={t("picker.sceneTextures")}
                className="p-1"
              >
                  {textureOptions.length > MAX_OPTIONS_WITHOUT_QUERY && !queryTrim && (
                    <p className="px-2 py-1 text-[10px] text-muted-foreground">
                      {t("picker.showingFirst", { shown: MAX_OPTIONS_WITHOUT_QUERY, total: textureOptions.length })}
                    </p>
                  )}
                  {filteredTruncated && (
                    <p className="px-2 py-1 text-[10px] text-muted-foreground">
                      {t("picker.listCapped")}
                    </p>
                  )}

                  {filteredOptions.map((filename, index) => {
                    const selected = filename.toLowerCase() === selectedValue;
                    const highlighted = index === activeIndex;
                    return (
                      <button
                        key={filename}
                        id={`${listboxId}-option-${index}`}
                        type="button"
                        role="option"
                        tabIndex={-1}
                        aria-selected={selected}
                        data-highlighted={highlighted ? "" : undefined}
                        className={cn(
                          "flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left text-[11px] hover:bg-accent",
                          (selected || highlighted) && "bg-accent text-accent-foreground",
                        )}
                        onMouseDown={(event) => event.preventDefault()}
                        onMouseMove={() => setActiveValue(filename)}
                        onClick={() => selectOption(filename)}
                      >
                        <Check
                          className={cn(
                            "h-3.5 w-3.5 shrink-0",
                            selected ? "opacity-100" : "opacity-0",
                          )}
                        />
                        <span className="truncate font-mono">{filename}</span>
                      </button>
                    );
                  })}

                  {queryTrim && !exactMatch && (
                    <button
                      type="button"
                      id={`${listboxId}-option-${filteredOptions.length}`}
                      role="option"
                      tabIndex={-1}
                      aria-selected={false}
                      data-highlighted={activeIndex === filteredOptions.length ? "" : undefined}
                      className={cn(
                        "flex w-full items-center gap-2 rounded-sm border-t px-2 py-1.5 text-left text-[11px] hover:bg-accent",
                        activeIndex === filteredOptions.length && "bg-accent text-accent-foreground",
                      )}
                      onMouseDown={(event) => event.preventDefault()}
                      onMouseMove={() => setActiveValue(inputValue.trim())}
                      onClick={() => selectOption(inputValue.trim())}
                    >
                      <span className="text-muted-foreground">{t("picker.useCustom")}:</span>
                      <span className="truncate font-mono">{inputValue.trim()}</span>
                    </button>
                  )}

                  {filteredOptions.length === 0 && !queryTrim && (
                    <p className="px-2 py-4 text-center text-[11px] text-muted-foreground">
                      {t("picker.noTextures")}
                    </p>
                  )}

                  {filteredOptions.length === 0 && queryTrim && exactMatch && (
                    <p className="px-2 py-4 text-center text-[11px] text-muted-foreground">
                      {t("picker.noAdditionalMatches")}
                    </p>
                  )}
              </div>
            </div>,
          document.body,
        )
      : null;

  return (
    <>
      <div ref={anchorRef} className={cn("relative w-full", className)}>
        <Input
          ref={inputRef}
          id={inputId}
          name={`${instanceId}-texture`}
          role="combobox"
          aria-expanded={open}
          aria-controls={open ? listboxId : undefined}
          aria-autocomplete="list"
          aria-activedescendant={activeId}
          value={inputValue}
          disabled={disabled}
          autoComplete="off"
          placeholder={t("picker.placeholder")}
          className="h-7 pr-7 text-xs"
          onFocus={() => { if (!open) openSuggestions(); }}
          onChange={(event) => setInputOnly(event.target.value)}
          onBlur={(event) => {
            if (event.relatedTarget instanceof Node && (anchorRef.current?.contains(event.relatedTarget) || menuRef.current?.contains(event.relatedTarget))) return;
            setOpen(false);
            const trimmed = inputValue.trim();
            if (normalizeTextureReference(trimmed, preservePaths) !== normalizeTextureReference(value, preservePaths)) {
              commitValue(trimmed);
            }
          }}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              setInputValue(value);
              setOpen(false);
            } else if (event.key === "Enter") {
              event.preventDefault();
              event.stopPropagation();
              selectOption(open ? navigableOptions[activeIndex] ?? inputValue.trim() : inputValue.trim());
            } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              event.preventDefault();
              event.stopPropagation();
              if (!open) {
                openSuggestions();
              } else if (navigableOptions.length) {
                const direction = event.key === "ArrowDown" ? 1 : -1;
                const next = (activeIndex + direction + navigableOptions.length) % navigableOptions.length;
                setActiveValue(navigableOptions[next]);
              }
            }
          }}
        />
        <Button
          type="button"
          variant="ghost"
          size="icon"
          disabled={disabled}
          aria-label={t("picker.showSuggestions")}
          className="absolute right-0 top-0 h-7 w-7 shrink-0 text-muted-foreground"
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => {
            if (open) setOpen(false);
            else {
              openSuggestions();
              inputRef.current?.focus();
            }
          }}
        >
          <ChevronsUpDown className="h-3.5 w-3.5 opacity-60" />
        </Button>
      </div>
      {menu}
    </>
  );
}
