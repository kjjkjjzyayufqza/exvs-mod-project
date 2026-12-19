import { lazy } from "react"
import { Box, Clapperboard, Database, FileArchive, FileBox, FolderTree, GitBranch, Info, Map, PackageOpen, Rocket, Settings, Swords, Wrench } from "lucide-react"
import { SIDEBAR_ROUTE_URLS } from "./sidebarRouteUrls"

// Pages are code-split via React.lazy so the initial app shell loads without
// pulling every page (and heavy deps like three.js) into the first bundle.
// KeepAliveOutlet renders each element inside a Suspense boundary.
const Exvs2WorkspacePage = lazy(() => import("../page/TestEditor/page"))
const SingleFhm2dPage = lazy(() => import("../page/Extract/page"))
const ConfigPage = lazy(() => import("../page/Config/page"))
const AboutPage = lazy(() => import("../page/About/page"))
const SceneEdit = lazy(() => import("../page/SceneEdit/page"))
const UnitModelEdit = lazy(() => import("../page/UnitModelEdit/page"))
const MiscToolsPage = lazy(() => import("../page/MiscTools/page"))
const ResourceRegistryPage = lazy(() => import("../page/ResourceRegistry/page"))
const MissionNodeEditorPage = lazy(() => import("../page/MissionNodeEditor/page"))
const StoryEditorPage = lazy(() => import("../page/StoryEditor/page"))
// PS4 workspaces live in src/games and never import Over Boost pages.
const MbonWorkspacePage = lazy(() => import("../games/mbon/MbonWorkspacePage"))
const MbonSinglePage = lazy(() => import("../games/mbon/pages/MbonSinglePage"))
const MbonModdingPage = lazy(() => import("../games/mbon/MbonModdingPage"))
const GvsWorkspacePage = lazy(() => import("../games/gvs/GvsWorkspacePage"))
const GvsSinglePage = lazy(() => import("../games/gvs/pages/GvsSinglePage"))
const GvsModdingPage = lazy(() => import("../games/gvs/GvsModdingPage"))
const GvsUnitModelPage = lazy(() => import("../games/gvs/pages/GvsUnitModelPage"))

// Menu items.
export const RouterItems = [
    {
        title: "EXVS2 Workspace",
        url: "/",
        icon: FolderTree,
        element: <Exvs2WorkspacePage />
    },
    {
        title: "Single FHM2D",
        url: "/SingleFhm2d",
        icon: FileArchive,
        element: <SingleFhm2dPage />
    },
    {
        title: "Scene Edit",
        url: "/SceneEdit",
        icon: Map,
        element: <SceneEdit />
    },
    {
        title: "Story Editor",
        url: "/StoryEditor",
        icon: Clapperboard,
        element: <StoryEditorPage />
    },
    {
        title: "Unit Model Editor",
        url: "/UnitModelEdit",
        icon: Box,
        element: <UnitModelEdit />
    },
    {
        title: "Resource Registry",
        url: "/ResourceRegistry",
        icon: Database,
        element: <ResourceRegistryPage />
    },
    {
        title: "Misc Tools",
        url: "/MiscTools",
        icon: Wrench,
        element: <MiscToolsPage />
    },
    {
        title: "MBON Workspace",
        url: "/MbonWorkspace",
        icon: Rocket,
        element: <MbonWorkspacePage />,
        game: "mbon" as const,
    },
    {
        title: "MBON Single FHM",
        url: "/MbonSingleFhm",
        icon: PackageOpen,
        element: <MbonSinglePage />,
        game: "mbon" as const,
    },
    {
        title: "MBON Modding",
        url: "/MbonModding",
        icon: Box,
        element: <MbonModdingPage />,
        game: "mbon" as const,
    },
    {
        title: "GVS Workspace",
        url: "/GvsWorkspace",
        icon: Swords,
        element: <GvsWorkspacePage />,
        game: "gvs" as const,
    },
    {
        title: "GVS Single FHM2D",
        url: "/GvsSingleFhm2d",
        icon: FileBox,
        element: <GvsSinglePage />,
        game: "gvs" as const,
    },
    {
        title: "GVS Modding",
        url: "/GvsModding",
        icon: Map,
        element: <GvsModdingPage />,
        game: "gvs" as const,
    },
    {
        title: "GVS Unit Model Editor",
        url: "/GvsUnitModelEdit",
        icon: Box,
        element: <GvsUnitModelPage />,
        game: "gvs" as const,
    },
    {
        title: "Config",
        url: "/Config",
        icon: Settings,
        element: <ConfigPage />,
        app: true,
    },
    {
        title: "About",
        url: "/About",
        icon: Info,
        element: <AboutPage />,
        app: true,
    },
    {
        title: "Mission Node Editor",
        url: "/MissionNodeEditor",
        icon: GitBranch,
        element: <MissionNodeEditorPage />,
        sidebarFooter: true,
    }
]

if (RouterItems.length !== SIDEBAR_ROUTE_URLS.length) {
  throw new Error(
    `RouterItems length (${RouterItems.length}) must match SIDEBAR_ROUTE_URLS (${SIDEBAR_ROUTE_URLS.length}).`,
  )
}
RouterItems.forEach((item, i) => {
  if (item.url !== SIDEBAR_ROUTE_URLS[i]) {
    throw new Error(
      `Route URL mismatch at index ${i}: RouterItems has "${item.url}", SIDEBAR_ROUTE_URLS has "${SIDEBAR_ROUTE_URLS[i]}".`,
    )
  }
})
