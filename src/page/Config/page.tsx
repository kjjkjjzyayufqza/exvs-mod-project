import { useCallback, useEffect, useState } from "react";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { toast } from "sonner";
import { Save } from "lucide-react";

import { Button } from "@/components/ui/button";
import {
  Form,
  FormControl,
  FormDescription,
  FormField,
  FormItem,
  FormLabel,
  FormMessage,
} from "@/components/ui/form";
import { FilePathInput } from "@/components/ui/filePathInput";
import { Separator } from "@/components/ui/separator";
import {
  CHARACTER_ID_DEBUG_MSC_OUTPUT_PATH_SETTING_KEY,
  TEST_EDITOR_FOLDER_STORE_KEY,
  useConfigStore,
} from "@/store/configStore";
import { writeSetting } from "@/games/ps4-common/settings";
import { useGvsStore } from "@/games/gvs/store";
import { useMbonStore } from "@/games/mbon/store";
import { RawSettingsEditor } from "./components/RawSettingsEditor";
import { useTranslation } from "react-i18next";

const formSchema = z.object({
  testEditorFolder: z.string(),
  obDplCachePath: z.string(),
  obModPath: z.string(),
  extractOutputPath: z.string(),
  characterIdDebugMscOutputPath: z.string(),
  gvsWorkspace: z.string(),
  gvsSourceRoot: z.string(),
  gvsModRoot: z.string(),
  mbonWorkspace: z.string(),
  mbonSourceRoot: z.string(),
  mbonModRoot: z.string(),
});

type ConfigFormValues = z.infer<typeof formSchema>;

type Ps4PathStore = {
  getState: () => { workspace: string };
  setState: (partial: {
    workspace: string;
    sourceRoot: string;
    modRoot: string;
    packageDir?: string | null;
    selection?: null;
    verify?: null;
  }) => void;
};

/** Keep the open GVS / MBON workspace in step with the settings these fields write. */
async function savePs4Paths(
  game: "gvs" | "mbon",
  paths: { workspace: string; sourceRoot: string; modRoot: string },
) {
  await writeSetting(`${game}.workspace`, paths.workspace);
  await writeSetting(`${game}.sourceRoot`, paths.sourceRoot);
  await writeSetting(`${game}.modRoot`, paths.modRoot);
  const target: Ps4PathStore = game === "gvs" ? useGvsStore : useMbonStore;
  const workspaceChanged = target.getState().workspace !== paths.workspace;
  target.setState({
    workspace: paths.workspace,
    sourceRoot: paths.sourceRoot,
    modRoot: paths.modRoot,
    ...(workspaceChanged ? { packageDir: null, selection: null, verify: null } : {}),
  });
  if (workspaceChanged) await writeSetting(`${game}.packageDir`, "");
}

type PathField = {
  name: keyof ConfigFormValues;
  storeKey: string;
  labelKey: string;
  placeholderKey: string;
  descriptionKey: string;
};

type PathGroup = {
  id: "vs2" | "gvs" | "mbon";
  titleKey: string;
  descriptionKey: string;
  fields: PathField[];
};

const VS2_FIELDS: PathField[] = [
  {
    name: "testEditorFolder",
    storeKey: TEST_EDITOR_FOLDER_STORE_KEY,
    labelKey: "paths.workspace.label",
    placeholderKey: "paths.workspace.placeholder",
    descriptionKey: "paths.workspace.descriptionVs2",
  },
  {
    name: "obDplCachePath",
    storeKey: "obDplCachePath",
    labelKey: "paths.dpl.label",
    placeholderKey: "paths.dpl.placeholder",
    descriptionKey: "paths.dpl.description",
  },
  {
    name: "obModPath",
    storeKey: "obModPath",
    labelKey: "paths.mod.label",
    placeholderKey: "paths.mod.placeholder",
    descriptionKey: "paths.mod.description",
  },
  {
    name: "extractOutputPath",
    storeKey: "extractOutputPath",
    labelKey: "paths.extract.label",
    placeholderKey: "paths.extract.placeholder",
    descriptionKey: "paths.extract.description",
  },
  {
    name: "characterIdDebugMscOutputPath",
    storeKey: CHARACTER_ID_DEBUG_MSC_OUTPUT_PATH_SETTING_KEY,
    labelKey: "paths.debug.label",
    placeholderKey: "paths.debug.placeholder",
    descriptionKey: "paths.debug.description",
  },
];

function ps4Fields(game: "gvs" | "mbon"): PathField[] {
  const modPlaceholder = game === "gvs" ? "paths.ps4Mod.placeholderGvs" : "paths.ps4Mod.placeholderMbon";
  const modDescription = game === "gvs" ? "paths.ps4Mod.descriptionGvs" : "paths.ps4Mod.descriptionMbon";
  return [
    {
      name: `${game}Workspace` as PathField["name"],
      storeKey: `${game}.workspace`,
      labelKey: "paths.workspace.label",
      placeholderKey: "paths.workspace.placeholder",
      descriptionKey: "paths.workspace.descriptionPs4",
    },
    {
      name: `${game}SourceRoot` as PathField["name"],
      storeKey: `${game}.sourceRoot`,
      labelKey: "paths.game.label",
      placeholderKey: "paths.game.placeholder",
      descriptionKey: "paths.game.description",
    },
    {
      name: `${game}ModRoot` as PathField["name"],
      storeKey: `${game}.modRoot`,
      labelKey: "paths.ps4Mod.label",
      placeholderKey: modPlaceholder,
      descriptionKey: modDescription,
    },
  ];
}

const PATH_GROUPS: PathGroup[] = [
  {
    id: "vs2",
    titleKey: "paths.groups.vs2.title",
    descriptionKey: "paths.groups.vs2.description",
    fields: VS2_FIELDS,
  },
  {
    id: "gvs",
    titleKey: "paths.groups.gvs.title",
    descriptionKey: "paths.groups.gvs.description",
    fields: ps4Fields("gvs"),
  },
  {
    id: "mbon",
    titleKey: "paths.groups.mbon.title",
    descriptionKey: "paths.groups.mbon.description",
    fields: ps4Fields("mbon"),
  },
];

/** Store keys backed by a typed field below; surfaced in the raw list as "has a field above". */
const MANAGED_SETTING_KEYS = PATH_GROUPS.flatMap((group) => group.fields.map((field) => field.storeKey));

export default function ConfigPage() {
  const { t } = useTranslation("config-full");
  const store = useConfigStore((s) => s.store);
  const setSetting = useConfigStore((s) => s.setSetting);
  const initStore = useConfigStore((s) => s.initStore);
  const [rawReloadToken, setRawReloadToken] = useState(0);

  const form = useForm<ConfigFormValues>({
    resolver: zodResolver(formSchema),
    defaultValues: {
      testEditorFolder: "",
      obDplCachePath: "",
      obModPath: "",
      extractOutputPath: "",
      characterIdDebugMscOutputPath: "",
      gvsWorkspace: "",
      gvsSourceRoot: "",
      gvsModRoot: "",
      mbonWorkspace: "",
      mbonSourceRoot: "",
      mbonModRoot: "",
    },
  });

  const { reset } = form;

  const loadFormFromStore = useCallback(async () => {
    if (!store) return;
    const fields = PATH_GROUPS.flatMap((group) => group.fields);
    const stored = await Promise.all(fields.map((field) => store.get<string>(field.storeKey)));
    reset(
      Object.fromEntries(fields.map((field, index) => [field.name, stored[index] ?? ""])) as ConfigFormValues,
    );
  }, [store, reset]);

  useEffect(() => {
    void loadFormFromStore();
  }, [loadFormFromStore]);

  /**
   * Raw writes go through `setSetting` so the Zustand mirror other pages read
   * stays in sync with the on-disk store, then the typed form above reloads.
   */
  const writeRawSetting = useCallback(
    async (key: string, value: unknown) => {
      await setSetting(key, value);
      await loadFormFromStore();
    },
    [setSetting, loadFormFromStore],
  );

  /** No typed delete exists, so the whole store is re-read to drop stale mirrored fields. */
  const deleteRawSetting = useCallback(
    async (key: string) => {
      if (!store) throw new Error(t("errors.storeNotReady"));
      await store.delete(key);
      await store.save();
      await initStore();
      await loadFormFromStore();
    },
    [store, initStore, loadFormFromStore],
  );

  const onSubmit = async (data: ConfigFormValues) => {
    if (!store) {
      toast.error(t("errors.storeNotReady"));
      return;
    }
    for (const field of VS2_FIELDS) {
      await setSetting(field.storeKey, data[field.name]);
    }
    await savePs4Paths("gvs", {
      workspace: data.gvsWorkspace,
      sourceRoot: data.gvsSourceRoot,
      modRoot: data.gvsModRoot,
    });
    await savePs4Paths("mbon", {
      workspace: data.mbonWorkspace,
      sourceRoot: data.mbonSourceRoot,
      modRoot: data.mbonModRoot,
    });
    setRawReloadToken((token) => token + 1);
    toast.success(t("saved"));
  };

  return (
    <div className="h-full min-h-0 overflow-auto">
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-8 pb-16">
        <header className="space-y-1">
          <h1 className="text-2xl font-semibold tracking-tight">{t("title")}</h1>
          <p className="max-w-2xl text-sm text-muted-foreground">
            {t("intro")}
          </p>
        </header>

        <section className="space-y-4">
          <div className="space-y-1">
            <h2 className="text-base font-semibold tracking-tight">{t("paths.title")}</h2>
            <p className="text-sm text-muted-foreground">
              {t("paths.savedTo")} <code className="font-mono text-xs">settings.json</code> {t("paths.onSave")}
            </p>
          </div>

          <Form {...form}>
            <form onSubmit={form.handleSubmit(onSubmit)} className="space-y-5">
              {PATH_GROUPS.map((group) => (
                <fieldset key={group.id} className="space-y-4 rounded-md border p-4">
                  <legend className="px-1 text-sm font-semibold">{t(group.titleKey)}</legend>
                  <p className="text-sm text-muted-foreground">{t(group.descriptionKey)}</p>
                  {group.fields.map((field) => (
                    <FormField
                      key={field.name}
                      control={form.control}
                      name={field.name}
                      render={({ field: controllerField }) => (
                        <FormItem className="max-w-3xl">
                          <FormLabel>{t(field.labelKey)}</FormLabel>
                          <FormControl>
                            <FilePathInput
                              placeholder={t(field.placeholderKey)}
                              {...controllerField}
                              storeKey={field.storeKey}
                              picker={{ kind: "folder", multiple: false }}
                            />
                          </FormControl>
                          <FormDescription>{t(field.descriptionKey)}</FormDescription>
                          <FormMessage />
                        </FormItem>
                      )}
                    />
                  ))}
                </fieldset>
              ))}

              <Button type="submit" disabled={form.formState.isSubmitting}>
                <Save className="h-4 w-4" />
                {t("paths.save")}
              </Button>
            </form>
          </Form>
        </section>

        <Separator />

        <RawSettingsEditor
          key={rawReloadToken}
          store={store}
          managedKeys={MANAGED_SETTING_KEYS}
          onWriteSetting={writeRawSetting}
          onDeleteSetting={deleteRawSetting}
        />
      </div>
    </div>
  );
}
