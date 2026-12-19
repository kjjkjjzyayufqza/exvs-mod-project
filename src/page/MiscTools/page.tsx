import type { ComponentType } from "react"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Separator } from "@/components/ui/separator"
import { Box, File, FileEdit, FileJson, GitCompareArrows, ImageIcon, Images } from "lucide-react"
import { FBXItemRename } from "./components/fbx-item-rename/FBXItemRename"
import { TemplateJsonGenerator } from "./components/template-json-generator/TemplateJsonGenerator"
import { ImgToNutexbTool } from "./components/img-to-nutexb/ImgToNutexbTool"
import { NumatbEditor } from "./components/numatb-editor/NumatbEditor"
import { GvsMapToVs2Tool } from "./components/gvs-map-to-vs2/GvsMapToVs2Tool"
import { Fhm2dImageViewTool } from "./components/fhm2d-image-view/Fhm2dImageViewTool"
import { NutexbViewTool } from "./components/nutexb-view/NutexbViewTool"
import { UnitImagesTool } from "./components/unit-images/UnitImagesTool"
import { UnitModelExportTool } from "./components/unit-3d-export/UnitModelExportTool"
import { useTranslation } from "react-i18next"

type Tool = { card: string; icon: ComponentType<{ className?: string }>; Content: ComponentType };

/** Browse / export / convert tools that change no workspace data, grouped by what they work on. */
const sections: { id: string; tools: Tool[] }[] = [
  { id: "unit", tools: [
    { card: "unitExport", icon: Box, Content: UnitModelExportTool },
    { card: "unitImages", icon: Images, Content: UnitImagesTool },
  ] },
  { id: "textures", tools: [
    { card: "imageToNutexb", icon: ImageIcon, Content: ImgToNutexbTool },
    { card: "nutexb", icon: ImageIcon, Content: NutexbViewTool },
    { card: "fhm2dImage", icon: ImageIcon, Content: Fhm2dImageViewTool },
    { card: "numatb", icon: FileEdit, Content: NumatbEditor },
  ] },
  { id: "files", tools: [
    { card: "fbx", icon: File, Content: FBXItemRename },
    { card: "template", icon: FileJson, Content: TemplateJsonGenerator },
    { card: "gvs", icon: GitCompareArrows, Content: GvsMapToVs2Tool },
  ] },
]

export default function MiscToolsPage() {
  const { t } = useTranslation("misc-tools-b")
  return (
    <div className="h-full">
      <div className="space-y-6">
        <div>
          <h1 className="text-2xl font-bold">{t("page.title")}</h1>
          <p className="text-muted-foreground">{t("page.description")}</p>
        </div>

        <Separator />

        {sections.map(section => (
          <section key={section.id} aria-labelledby={"misc-tools-" + section.id} className="space-y-3">
            <h2 id={"misc-tools-" + section.id} className="text-sm font-semibold text-muted-foreground">
              {t("page.sections." + section.id)}
            </h2>
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
              {section.tools.map(({ card, icon: Icon, Content }) => (
                <Card key={card}>
                  <CardHeader className="pb-3">
                    <CardTitle className="flex items-center gap-2">
                      <Icon className="h-5 w-5" />
                      {t("page.cards." + card + ".title")}
                    </CardTitle>
                    <CardDescription>{t("page.cards." + card + ".description")}</CardDescription>
                  </CardHeader>
                  <CardContent>
                    <Content />
                  </CardContent>
                </Card>
              ))}
            </div>
          </section>
        ))}
      </div>
    </div>
  )
}
