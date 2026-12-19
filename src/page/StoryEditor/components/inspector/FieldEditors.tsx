import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ArrowDown, ArrowUp, Copy, Plus, X } from "lucide-react";
import {
  defaultFor,
  MOVE_PRESETS,
  newUnionItem,
  PERFORM_KEYS,
  requireFields,
  requireItem,
  requireOptions,
  requireUnion,
  SCENE_EFFECT_PREFIX,
  TEAMS,
  TRACK_ONLY_OPS,
  TRACK_OPS,
  UNIONS,
  type FieldSpec,
  type SchemaContext,
  type UnionName,
} from "../../schema/storySchema";
import { useStoryEditorStore } from "../../store/storyEditorStore";
import { deleteIn, getIn, setIn, type Location } from "../../utils/storyEditing";
import { languagesOf, textOf, textPath } from "../../utils/storyDocument";

// Form editors built from the story schema (src/page/StoryEditor/schema/storySchema.ts): one editor per field type.
// Value edits coalesce per field in the undo history; structural edits (add, remove, reorder, a union's tag) are one
// step each.

export interface FieldEnv {
  file: string;
  location: Location;
  ctx: SchemaContext;
}

const at = (env: FieldEnv, step: string | number): FieldEnv => ({ ...env, location: [...env.location, step] });
const fieldKey = (env: FieldEnv) => env.location.join(".");

function setValue(env: FieldEnv, value: unknown) {
  useStoryEditorStore.getState().edit(env.file, fieldKey(env), (draft) => setIn(draft, env.location, value));
}

function mutate(env: FieldEnv, change: (target: unknown, root: unknown) => void) {
  useStoryEditorStore.getState().edit(env.file, null, (draft) => change(getIn(draft, env.location), draft));
}

const inputClass = "se-input";
const EFFECT_PATTERN = new RegExp(`^${SCENE_EFFECT_PREFIX}[a-z0-9_]+$`);

/** The tags a union editor offers: a trigger action never offers the ops only cutscene tracks run. */
function offeredTags(unionName: UnionName): string[] {
  const tags = Object.keys(UNIONS[unionName].variants);
  return unionName === "action" ? tags.filter((tag) => !TRACK_ONLY_OPS.has(tag)) : tags;
}

function NumberInput({ value, spec, env }: { value: number; spec: FieldSpec; env: FieldEnv }) {
  const [text, setText] = useState(String(value));
  const [focused, setFocused] = useState(false);
  useEffect(() => {
    if (!focused) setText(String(value));
  }, [value, focused]);
  const parsed = Number(text);
  const valid = text.trim() !== "" && Number.isInteger(parsed)
    && (spec.min === undefined || parsed >= spec.min) && (spec.max === undefined || parsed <= spec.max);
  return (
    <input
      type="number" step={1} min={spec.min} max={spec.max} value={text}
      className={`${inputClass} se-number ${valid ? "" : "se-invalid"}`}
      onFocus={() => setFocused(true)}
      onBlur={() => setFocused(false)}
      onChange={(event) => {
        setText(event.target.value);
        const next = Number(event.target.value);
        const ok = event.target.value.trim() !== "" && Number.isInteger(next)
          && (spec.min === undefined || next >= spec.min) && (spec.max === undefined || next <= spec.max);
        if (ok) setValue(env, next);
      }}
    />
  );
}

function TextInput({ value, env, pattern, list }: { value: string; env: FieldEnv; pattern?: RegExp; list?: string }) {
  const valid = pattern ? pattern.test(value) : true;
  return (
    <input
      type="text" value={value} list={list} spellCheck={false}
      className={`${inputClass} ${valid ? "" : "se-invalid"}`}
      onChange={(event) => setValue(env, event.target.value)}
    />
  );
}

function Choice({ value, options, env, structural }: { value: string; options: string[]; env: FieldEnv; structural?: boolean }) {
  const known = options.includes(value);
  return (
    <select
      className={`${inputClass} ${known ? "" : "se-invalid"}`} value={value}
      onChange={(event) => (structural ? mutate(env, (_t, root) => setIn(root, env.location, event.target.value)) : setValue(env, event.target.value))}
    >
      {!known && <option value={value}>{value}</option>}
      {options.map((option) => <option key={option} value={option}>{option}</option>)}
    </select>
  );
}

function Vec3Editor({ value, env }: { value: number[]; env: FieldEnv }) {
  return (
    <span className="se-vec3">
      {["x", "y", "z"].map((axis, index) => (
        <label key={axis} className="se-axis">
          <span className={`se-axis-${axis}`}>{axis.toUpperCase()}</span>
          <NumberInput value={value[index] ?? 0} spec={{ t: "int" }} env={at(env, index)} />
        </label>
      ))}
    </span>
  );
}

function TextKeyEditor({ value, env }: { value: string; env: FieldEnv }) {
  const { t } = useTranslation("story-editor");
  const files = useStoryEditorStore((s) => s.files);
  const language = useStoryEditorStore((s) => s.captionLanguage) ?? languagesOf(files)[0];
  const languages = languagesOf(files);
  const missing = languages.filter((lang) => textOf(files, lang, value) === undefined);
  const text = textOf(files, language, value);
  return (
    <span className="se-text-key">
      <TextInput value={value} env={env} list="story-text-keys" />
      {value && missing.length === 0 && (
        <input
          type="text" className={`${inputClass} se-text-value`} value={text ?? ""} aria-label={t("inspector.textIn", { language })}
          onChange={(event) => useStoryEditorStore.getState().edit(textPath(language), `text:${value}`, (draft: { strings: Record<string, string> }) => {
            draft.strings[value] = event.target.value;
          })}
        />
      )}
      {value && missing.length > 0 && (
        <button
          type="button" className="se-link-button"
          onClick={() => useStoryEditorStore.getState().editFiles(missing.map(textPath), (drafts) => {
            for (const path of missing.map(textPath)) (drafts[path] as { strings: Record<string, string> }).strings[value] = "";
          })}
        >
          {t("inspector.addTextKey", { count: missing.length })}
        </button>
      )}
    </span>
  );
}

function UnitEditor({ value, env }: { value: unknown; env: FieldEnv }) {
  const kind = value === "player" || value === "partner" ? value : "id";
  return (
    <span className="se-row-inline">
      <select
        className={inputClass} value={kind}
        onChange={(event) => setValue(env, event.target.value === "id" ? 1001001 : event.target.value)}
      >
        <option value="player">player</option>
        <option value="partner">partner</option>
        <option value="id">id</option>
      </select>
      {kind === "id" && <NumberInput value={Number(value)} spec={{ t: "int", min: 1, max: 4294967295 }} env={env} />}
    </span>
  );
}

/** Exactly one of several keys (`{ permille }` / `{ value }`, `{ actor }` / `{ team }`, a place). */
function OneOfEditor({ kinds, value, env, fresh }: { kinds: string[]; value: Record<string, unknown>; env: FieldEnv; fresh: (kind: string) => unknown }) {
  const kind = kinds.find((candidate) => value[candidate] !== undefined) ?? kinds[0];
  const spec = specForPart(kind);
  return (
    <span className="se-row-inline">
      <select className={inputClass} value={kind} onChange={(event) => mutate(env, (_t, root) => setIn(root, env.location, { [event.target.value]: fresh(event.target.value) }))}>
        {kinds.map((option) => <option key={option} value={option}>{option}</option>)}
      </select>
      <ValueEditor spec={spec} value={value[kind]} env={at(env, kind)} />
    </span>
  );
}

function specForPart(kind: string): FieldSpec {
  switch (kind) {
    case "pos": return { t: "vec3" };
    case "permille": return { t: "int", min: 1, max: 1000 };
    case "value": return { t: "int", min: 1 };
    case "team": return { t: "enum", options: TEAMS };
    case "actor": return { t: "actor" };
    case "area": return { t: "area" };
    default: throw new Error(`no editor for ${kind}`);
  }
}

function StepEditor({ value, env }: { value: { keys: string[]; frames: number }; env: FieldEnv }) {
  return (
    <span className="se-step">
      {PERFORM_KEYS.map((key) => {
        const on = value.keys.includes(key);
        return (
          <button
            key={key} type="button" className={`se-key ${on ? "se-key-on" : ""}`} aria-pressed={on}
            onClick={() => mutate(env, (target) => {
              const step = target as { keys: string[] };
              step.keys = on ? step.keys.filter((k) => k !== key) : [...step.keys, key];
            })}
          >
            {key}
          </button>
        );
      })}
      <NumberInput value={value.frames} spec={{ t: "int", min: 1, max: 300 }} env={at(env, "frames")} />
    </span>
  );
}

function ListEditor({ spec, value, env }: { spec: FieldSpec; value: unknown[]; env: FieldEnv }) {
  const { t } = useTranslation("story-editor");
  const item = requireItem(spec);
  const full = spec.max !== undefined && value.length >= spec.max;
  const move = (index: number, delta: number) => mutate(env, (target) => {
    const list = target as unknown[];
    const [moved] = list.splice(index, 1);
    list.splice(index + delta, 0, moved);
  });
  const addAction = (op: string) => mutate(env, (target) => (target as unknown[]).push(newUnionItem("action", op, env.ctx)));
  // A new track starts where the last one does (the cutscene's tracks stay in frame order).
  const addTrack = (op: string) => mutate(env, (target) => {
    const list = target as Array<{ frame: number }>;
    list.push({ ...newUnionItem("track", op, env.ctx), frame: list.at(-1)?.frame ?? 0 } as { frame: number });
  });
  return (
    <div className="se-list">
      {value.map((entry, index) => (
        <div key={index} className={`se-list-item se-list-${item.t}`}>
          <span className="se-item-tools">
            <button type="button" aria-label={t("inspector.moveUp")} disabled={index === 0} onClick={() => move(index, -1)}><ArrowUp /></button>
            <button type="button" aria-label={t("inspector.moveDown")} disabled={index === value.length - 1} onClick={() => move(index, 1)}><ArrowDown /></button>
            <button type="button" aria-label={t("inspector.duplicate")} onClick={() => mutate(env, (target) => (target as unknown[]).splice(index + 1, 0, structuredClone(entry)))}><Copy /></button>
            <button type="button" aria-label={t("inspector.remove")} onClick={() => mutate(env, (target) => (target as unknown[]).splice(index, 1))}><X /></button>
          </span>
          <ValueEditor spec={item} value={entry} env={at(env, index)} />
        </div>
      ))}
      <div className="se-list-add">
        {spec.actions && (
          <select className={inputClass} value="" aria-label={t("inspector.addAction")} onChange={(event) => event.target.value && addAction(event.target.value)}>
            <option value="">{t("inspector.addAction")}</option>
            {offeredTags("action").map((op) => <option key={op} value={op}>{op}</option>)}
          </select>
        )}
        {spec.tracks && (
          <select className={inputClass} value="" aria-label={t("inspector.addTrack")} onChange={(event) => event.target.value && addTrack(event.target.value)}>
            <option value="">{t("inspector.addTrack")}</option>
            {TRACK_OPS.map((op) => <option key={op} value={op}>{op}</option>)}
          </select>
        )}
        {!spec.actions && !spec.tracks && (
          <button type="button" className="se-add" disabled={full} onClick={() => mutate(env, (target) => (target as unknown[]).push(defaultFor(item, env.ctx)))}>
            <Plus /> {t("inspector.add")}
          </button>
        )}
        {item.t === "step" && (
          <select
            className={inputClass} value="" aria-label={t("inspector.addMove")}
            onChange={(event) => {
              const steps = MOVE_PRESETS[event.target.value];
              if (steps) mutate(env, (target) => (target as unknown[]).push(...structuredClone(steps)));
            }}
          >
            <option value="">{t("inspector.addMove")}</option>
            {Object.keys(MOVE_PRESETS).map((name) => <option key={name} value={name}>{name}</option>)}
          </select>
        )}
      </div>
    </div>
  );
}

function UnionEditor({ spec, value, env }: { spec: FieldSpec; value: Record<string, unknown>; env: FieldEnv }) {
  const unionName = requireUnion(spec);
  const union = UNIONS[unionName];
  const tag = String(value[union.tag]);
  const fields = union.variants[tag];
  const change = (next: string) => mutate(env, (_target, root) => {
    const fresh = newUnionItem(unionName, next, env.ctx);
    // Fields both shapes share keep their value (an actor stays the actor when the op changes).
    for (const field of union.variants[next]) {
      if (field.k && value[field.k] !== undefined) fresh[field.k] = structuredClone(value[field.k]);
    }
    setIn(root, env.location, fresh);
  });
  return (
    <div className="se-union">
      <select className={`${inputClass} se-union-tag`} value={tag} onChange={(event) => change(event.target.value)}>
        {(!fields || !offeredTags(unionName).includes(tag)) && <option value={tag}>{tag}</option>}
        {offeredTags(unionName).map((name) => <option key={name} value={name}>{name}</option>)}
      </select>
      {fields && <FieldList fields={fields} value={value} env={env} />}
    </div>
  );
}

function RefSelect({ options, value, env }: { options: string[]; value: string; env: FieldEnv }) {
  return <Choice value={value} options={options} env={env} />;
}

export function ValueEditor({ spec, value, env }: { spec: FieldSpec; value: unknown; env: FieldEnv }): ReactNode {
  const { ctx } = env;
  switch (spec.t) {
    case "int": return <NumberInput value={Number(value)} spec={spec} env={env} />;
    case "hex": return <TextInput value={String(value)} env={env} pattern={/^0x[0-9A-Fa-f]{8}$/} />;
    case "bool":
      return <input type="checkbox" className="se-check" checked={Boolean(value)} onChange={(event) => setValue(env, event.target.checked)} />;
    case "enum": return <Choice value={String(value)} options={requireOptions(spec)} env={env} />;
    case "key": return <TextInput value={String(value)} env={env} pattern={/^[a-z0-9_]+$/} />;
    case "str": return <TextInput value={String(value)} env={env} />;
    case "flag": return <TextInput value={String(value)} env={env} list="story-flags" />;
    case "timer": return <TextInput value={String(value)} env={env} list="story-timers" />;
    case "pool": return <TextInput value={String(value)} env={env} list="story-pools" />;
    case "text": return <TextKeyEditor value={String(value)} env={env} />;
    case "actor": return <RefSelect options={ctx.actors ?? []} value={String(value)} env={env} />;
    case "area": return <RefSelect options={ctx.areas ?? []} value={String(value)} env={env} />;
    case "path": return <RefSelect options={ctx.paths ?? []} value={String(value)} env={env} />;
    case "objective": return <RefSelect options={ctx.objectives ?? []} value={String(value)} env={env} />;
    case "phase": return <RefSelect options={ctx.phases ?? []} value={String(value)} env={env} />;
    case "speaker": return <RefSelect options={ctx.speakers ?? []} value={String(value)} env={env} />;
    case "line": return <RefSelect options={ctx.lines ?? []} value={String(value)} env={env} />;
    case "sfx": return <RefSelect options={ctx.sfx ?? []} value={String(value)} env={env} />;
    case "cutscene": return <RefSelect options={ctx.cutscenes ?? []} value={String(value)} env={env} />;
    case "media": return <RefSelect options={ctx.media ?? []} value={String(value)} env={env} />;
    case "effect": return <TextInput value={String(value)} env={env} pattern={EFFECT_PATTERN} />;
    case "vec3": return <Vec3Editor value={value as number[]} env={env} />;
    case "list": return <ListEditor spec={spec} value={value as unknown[]} env={env} />;
    case "object": return <FieldList fields={requireFields(spec)} value={value as Record<string, unknown>} env={env} />;
    case "union": return <UnionEditor spec={spec} value={value as Record<string, unknown>} env={env} />;
    case "unit": return <UnitEditor value={value} env={env} />;
    case "machine": {
      const machine = value as { rule: string; unit?: number };
      return (
        <span className="se-row-inline">
          <select className={inputClass} value={machine.rule} onChange={(event) => setValue(env, event.target.value === "fixed" ? { rule: "fixed", unit: 1001001 } : { rule: "free" })}>
            <option value="free">free</option>
            <option value="fixed">fixed</option>
          </select>
          {machine.rule === "fixed" && <NumberInput value={machine.unit ?? 0} spec={{ t: "int", min: 1 }} env={at(env, "unit")} />}
        </span>
      );
    }
    case "amount":
      return <OneOfEditor kinds={["permille", "value"]} value={value as Record<string, unknown>} env={env} fresh={(kind) => (kind === "permille" ? 1000 : 100)} />;
    case "occupant":
      return <OneOfEditor kinds={["actor", "team"]} value={value as Record<string, unknown>} env={env} fresh={(kind) => (kind === "actor" ? ctx.actors?.[0] ?? "" : "player")} />;
    case "place":
      return (
        <OneOfEditor
          kinds={spec.kinds ?? ["pos"]} value={value as Record<string, unknown>} env={env}
          fresh={(kind) => (kind === "pos" ? [0, 0, 0] : kind === "actor" ? ctx.actors?.[0] ?? "" : ctx.areas?.[0] ?? "")}
        />
      );
    case "step": return <StepEditor value={value as { keys: string[]; frames: number }} env={env} />;
  }
}

/** The fields of one object: present ones with their editor (optional ones removable), absent optional ones as chips. */
export function FieldList({ fields, value, env }: { fields: FieldSpec[]; value: Record<string, unknown>; env: FieldEnv }) {
  const { t } = useTranslation("story-editor");
  const absent = fields.filter((field) => field.k && field.opt && value[field.k] === undefined);
  return (
    <div className="se-fields">
      {fields.map((field) => {
        const key = field.k;
        if (!key) return null;
        if (value[key] === undefined) {
          if (field.opt) return null;
          return (
            <div key={key} className="se-field se-field-missing">
              <label>{key}</label>
              <button type="button" className="se-link-button" onClick={() => mutate(env, (target) => { (target as Record<string, unknown>)[key] = defaultFor(field, env.ctx); })}>
                {t("inspector.missingAdd")}
              </button>
            </div>
          );
        }
        const block = field.t === "object" || field.t === "list" || field.t === "union";
        return (
          <div key={key} className={`se-field ${block ? "se-field-block" : ""}`}>
            <label title={key}>{key}</label>
            <div className="se-field-editor"><ValueEditor spec={field} value={value[key]} env={at(env, key)} /></div>
            {field.opt && (
              <button type="button" className="se-remove-field" aria-label={t("inspector.removeField", { field: key })} onClick={() => mutate(env, (_t, root) => deleteIn(root, [...env.location, key]))}>
                <X />
              </button>
            )}
          </div>
        );
      })}
      {absent.length > 0 && (
        <div className="se-optional">
          {absent.map((field) => (
            <button key={field.k} type="button" className="se-chip" onClick={() => mutate(env, (target) => { (target as Record<string, unknown>)[field.k as string] = defaultFor(field, env.ctx); })}>
              + {field.k}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
