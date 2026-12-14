import { describe, expect, it } from "vitest";
import {
  filterMainViewTabsForNav,
  groupMainViewTabs,
  MAIN_VIEW_TAB_GROUP_LABELS,
  MAIN_VIEW_TAB_GROUP_ORDER,
  MAIN_VIEW_TAB_META,
  shouldKeepMainViewTabMounted,
} from "./mainViewTabGroups";

describe("mainViewTabGroups", () => {
  it("groups every registered tab exactly once", () => {
    const grouped = groupMainViewTabs(MAIN_VIEW_TAB_META);
    const values = grouped.flatMap((group) => group.tabs.map((tab) => tab.value));
    expect(values).toHaveLength(MAIN_VIEW_TAB_META.length);
    expect(new Set(values).size).toBe(MAIN_VIEW_TAB_META.length);
  });

  it("preserves group order", () => {
    const grouped = groupMainViewTabs(MAIN_VIEW_TAB_META);
    expect(grouped.map((group) => group.id)).toEqual(MAIN_VIEW_TAB_GROUP_ORDER);
  });

  it("places Camera under Pack after Motion Folder", () => {
    const tab = MAIN_VIEW_TAB_META.find((entry) => entry.value === "camera-table");
    expect(tab).toMatchObject({ group: "pack", name: "Camera" });
    const packTabs = filterMainViewTabsForNav(MAIN_VIEW_TAB_META)
      .filter((entry) => entry.group === "pack")
      .map((entry) => entry.value);
    expect(packTabs).toEqual(["effect-folder", "motion-folder", "camera-table"]);
  });

  it("keeps folder structure out of the nav bar", () => {
    const navValues = filterMainViewTabsForNav(MAIN_VIEW_TAB_META).map((entry) => entry.value);
    expect(navValues).not.toContain("folder-structure");
    expect(MAIN_VIEW_TAB_META.find((entry) => entry.value === "folder-structure")?.navHidden).toBe(true);
  });

  it("places Navi List under Character after Series List", () => {
    const tab = MAIN_VIEW_TAB_META.find((entry) => entry.value === "navi-list");
    expect(tab).toMatchObject({ group: "character", name: "Navi List" });
    const characterTabs = MAIN_VIEW_TAB_META.filter((entry) => entry.group === "character").map((entry) => entry.value);
    expect(characterTabs).toEqual([
      "character-id-table",
      "character-cost",
      "striker-table",
      "character-list",
      "series-list",
      "navi-list",
    ]);
  });

  it("places Striker Table under Character after Character Cost", () => {
    const tab = MAIN_VIEW_TAB_META.find((entry) => entry.value === "striker-table");
    expect(tab).toMatchObject({ group: "character", name: "Striker Table" });
  });

  it("places Raw Path ID under Sound", () => {
    const tab = MAIN_VIEW_TAB_META.find((entry) => entry.value === "raw-path-id");
    expect(tab).toMatchObject({ group: "sound", name: "Voice file path" });
    expect(MAIN_VIEW_TAB_GROUP_ORDER).toContain("sound");
  });

  it("places Pilot Voice Table under Sound", () => {
    const tab = MAIN_VIEW_TAB_META.find((entry) => entry.value === "pilot-voice-resource");
    expect(tab).toMatchObject({ group: "sound", name: "Voice slot" });
  });

  it("places BGM Table under Sound after Voice slot", () => {
    const tab = MAIN_VIEW_TAB_META.find((entry) => entry.value === "bgm-table");
    expect(tab).toMatchObject({ group: "sound", name: "BGM table" });
    const listTab = MAIN_VIEW_TAB_META.find((entry) => entry.value === "bgm-list");
    expect(listTab).toMatchObject({ group: "sound", name: "BGM list" });
    const bankTab = MAIN_VIEW_TAB_META.find((entry) => entry.value === "bgm-bank");
    expect(bankTab).toMatchObject({ group: "sound", name: "BGM bank" });
    const soundTabs = MAIN_VIEW_TAB_META.filter((entry) => entry.group === "sound").map((entry) => entry.value);
    expect(soundTabs).toEqual([
      "raw-path-id",
      "pilot-voice-resource",
      "pilot-voice-bank",
      "voice-order-table",
      "bgm-table",
      "bgm-list",
      "bgm-bank",
    ]);
  });

  it("keeps Param Editor mounted after the first visit even without unsaved changes", () => {
    expect(shouldKeepMainViewTabMounted("param-editor", false, false)).toBe(true);
    expect(shouldKeepMainViewTabMounted("character-id-table", false, false)).toBe(true);
    expect(shouldKeepMainViewTabMounted("interaction-editor", false, false)).toBe(true);
    expect(shouldKeepMainViewTabMounted("folder-structure", false, false)).toBe(false);
    expect(shouldKeepMainViewTabMounted("folder-structure", false, true)).toBe(true);
  });
});

describe("gui group", () => {
  it("lists the GUI pack editors in their own group after Stage", () => {
    expect(MAIN_VIEW_TAB_GROUP_LABELS.gui).toBe("GUI");
    expect(MAIN_VIEW_TAB_GROUP_ORDER.indexOf("gui")).toBe(MAIN_VIEW_TAB_GROUP_ORDER.indexOf("stage") + 1);
    const guiTabs = MAIN_VIEW_TAB_META.filter((entry) => entry.group === "gui").map((entry) => entry.value);
    expect(guiTabs).toEqual(["gui-hud-index", "gui-hud-skins", "gui-collections", "gui-images", "gui-fonts"]);
  });

  it("keeps a GUI table editor mounted only while it holds unsaved edits", () => {
    expect(shouldKeepMainViewTabMounted("gui-collections", false, true)).toBe(true);
    expect(shouldKeepMainViewTabMounted("gui-collections", false, false)).toBe(false);
  });
});

describe("mission group", () => {
  it("lists the triad route editor in its own group before MSC", () => {
    expect(MAIN_VIEW_TAB_GROUP_ORDER.indexOf("mission")).toBeGreaterThanOrEqual(0);
    expect(MAIN_VIEW_TAB_GROUP_ORDER.indexOf("mission")).toBeLessThan(
      MAIN_VIEW_TAB_GROUP_ORDER.indexOf("msc"),
    );
    expect(MAIN_VIEW_TAB_GROUP_LABELS.mission).toBe("Mission");

    const tab = MAIN_VIEW_TAB_META.find((entry) => entry.value === "triad-route");
    expect(tab).toMatchObject({ group: "mission", shortName: "Triad" });
  });

  it("keeps the triad route editor mounted while it holds an unsaved draft", () => {
    expect(shouldKeepMainViewTabMounted("triad-route", false, true)).toBe(true);
    expect(shouldKeepMainViewTabMounted("triad-route", false, false)).toBe(false);
  });
});
