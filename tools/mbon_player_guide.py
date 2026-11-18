# Licensed under PolyForm Shield 1.0.0 (LICENSE). Use policy: ACCEPTABLE_USE.md.
# Author kjjkjjzyayufqza. Product EXVS Mod Project.
"""Generate a Chinese player guide from the audited local MBON binding report."""
from __future__ import annotations

import argparse
from collections import Counter
import html
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_RECORD = Path(r"E:\XB\mbon_mod\player_moves")
DEFAULT_MARKDOWN = ROOT / "local-note/mbon-npc-boss-moves/PLAYER_GUIDE.md"

UNIT_NAMES = {
    "White Base": "白色基地", "Salamis": "萨拉米斯", "Musai": "姆塞",
    "Argama": "亚伽玛", "Ra Cailum": "拉·凯拉姆", "Adrastea": "阿德拉斯蒂亚",
    "Archangel": "大天使号", "Eternal": "永恒号", "Ptolemaios 2": "托勒密Ⅱ",
    "Big-Rang": "大朗格", "GM": "吉姆", "Ball": "铁球", "Gelgoog": "勇士",
    "Elmeth": "艾尔美斯", "Zaku II": "扎古Ⅱ", "Dom": "大魔", "Hizack": "高扎古",
    "Gundam Mk-II": "高达 Mk-Ⅱ", "Rick Dias": "力克·迪亚斯", "Asshimar": "亚希玛",
    "Byarlant": "拜亚兰", "Palace Athene": "帕拉斯·雅典娜", "Bolinoak Sammahn": "波里诺克·萨曼",
    "Qubeley Mass Production Type": "量产型卡碧尼", "Gaza C": "加萨C", "Jegan": "杰刚",
    "Geara Doga": "基拉·多加", "Heavygun": "重炮", "Den'an-Zon": "迪南·佐恩",
    "Bug": "杀人蜂", "Vigna-Ghina": "维娜·基娜", "Gun Blaster": "钢布拉斯达",
    "Javelin": "标枪", "Rig Contio": "利格·康蒂奥", "Gedlav": "盖德拉夫",
    "Dark Army": "死亡军团", "Serpent": "大蛇", "Daughtress Neo": "新多特雷斯",
    "G-bit (D.O.M.E)": "G-Bit（D.O.M.E）", "Gundam Ashtaron Hermit Crab": "寄居蟹阿斯塔隆高达",
    "Mahiroo": "马希洛", "Silver SUMO": "银色苏摩", "GINN": "吉恩", "BuCUE": "巴库",
    "Raider Gundam": "强夺高达", "Calamity Gundam": "灾厄高达", "Nuclear Missile": "核导弹",
    "Legend Gundam": "传说高达", "Akatsuki": "晓", "GN-X": "GN-X", "Gaga": "加格",
    "Over Flag": "超限旗帜式", "Ahead": "先驱式", "Stark Jegan": "重装杰刚",
    "Geara Zulu": "基拉·祖鲁", "ReZEL": "里歇尔", "ReZEL Commander Type": "里歇尔队长机",
    "Xamel": "扎梅尔", "GM Cannon II": "吉姆加农Ⅱ", "Gundam Ground Type": "陆战型高达",
    "Oggo": "奥格", "M1 Astray": "M1异端", "Gundam Throne Zwei": "座天使高达二型",
    "Guncannon": "钢加农", "Flat": "弗拉特", "GM Sniper II": "吉姆狙击型Ⅱ",
    "Gelgoog Marine": "海军陆战队型勇士", "Gundam Throne Eins": "座天使高达一型",
    "Abyss Gundam": "深渊高达", "Chaos Gundam": "混沌高达", "Windam": "温达姆",
    "Verde Buster": "翠绿暴风高达", "Blu Duel": "蔚蓝决斗高达", "Desperado": "迪斯帕拉多",
    "Clanche": "克兰雪", "Clanche Custom": "克兰雪特装型", "Dreissen": "德莱森",
    "Mack Knife": "麦克刀", "Mack Knife Mass Production Type": "量产型麦克刀",
    "G-Arcane": "G-奥秘", "Z'Gok": "魔蟹", "Barzam": "巴扎姆", "Zolo": "佐罗",
    "Maganac": "马格纳克", "Jagd Doga": "亚克特·多加", "Buster Gundam": "暴风高达",
    "Slash ZAKU Phantom": "斩击型扎古幻影", "Khronos": "克洛诺斯", "Zedas": "杰达斯",
    "Regnant": "统御式", "Divinidad": "迪比尼达德", "Zakrello": "扎克雷罗",
    "Psycho Gundam Mk-II": "精神感应高达 Mk-Ⅱ", "Quin Mantha": "昆曼莎",
    "Destroy Gundam": "毁灭高达", "GN-Arms (Type-D)": "GN-ARMS D型", "Rafflesia": "拉芙蕾西亚",
    "Apsaras II": "阿普萨拉斯Ⅱ", "Zeong (Completed)": "完成型吉翁号", "Big-Zam": "毕格·扎姆",
    "Shamblo": "尚布罗", "Gundam GP03 Dendrobium": "高达 GP03 石斛兰",
    "Strike Freedom Gundam METEOR": "强袭自由高达·流星", "Infinite Justice Gundam METEOR": "无限正义高达·流星",
    "Vagan Gear Sid": "维根之齿·希德", "Strike Freedom Gundam": "强袭自由高达",
    "Infinite Justice Gundam": "无限正义高达", "Extreme Gundam Mk-II": "极限高达 Mk-Ⅱ",
    "Gundam": "高达", "Zeta Gundam": "Z高达", "Victory Two Gundam": "V2高达",
    "Gundam Double X": "高达 Double X", "∀ Gundam": "倒A高达", "Destiny Gundam": "命运高达",
    "Extreme Gundam type-Leos II Vs.": "极限高达 雷欧斯Ⅱ Vs.型",
}
PHASE_NAMES = {"Carnage": "屠杀", "Ignis": "伊格尼斯", "Tachyon": "光速", "Mystic": "神秘", "Dystopia": "绝望"}
CATEGORIES = ("Boss／MA", "战舰", "NPC／杂兵")


def unit_title(name: str) -> str:
    if name in UNIT_NAMES:
        return UNIT_NAMES[name]
    phase = re.fullmatch(r"Extreme Gundam \((\w+) Phase\)", name)
    if phase:
        return "极限高达·" + PHASE_NAMES.get(phase[1], phase[1]) + "阶段"
    phase = re.fullmatch(r"Extreme Gundam Rephaser (\w+)", name)
    if phase:
        return "极限高达 Rephaser·" + PHASE_NAMES.get(phase[1], phase[1])
    return name


def translated_button(value: str) -> str:
    phrases = {
        "Melee (all directions) / Boost Dash Melee": "全方向格斗／BD格斗",
        "Shoot / Sub Shot / Special Shot / Special Melee": "射击／副射／特射／特格（任一）",
        "Shot charge": "射击蓄力（CS）", "Melee charge": "格斗蓄力（CS）",
        "0x17 + Shot": "方向条件未确认＋射击",
    }
    if value in phrases:
        return phrases[value]
    replacements = (
        ("Default", "任意方向（默认）"),
        ("Any direction", "任意方向"), ("all directions", "全方向"),
        ("Special charge", "特殊蓄力（条件未确认）"),
        ("Special-melee", "特格"), ("Special melee", "特格"),
        ("Special-shot", "特射"), ("Special shot", "特射"),
        ("Sub-shot", "副射"), ("Sub shot", "副射"),
        ("Awakening", "觉醒键"), ("Burst", "觉醒键"),
        ("Forward", "前"), ("Back", "后"), ("Left", "左"), ("Right", "右"),
        ("BD melee", "BD格斗"), ("Melee", "格斗"), ("Shot", "射击"),
        (" / ", "／"), ("/", "／"), (" + ", "＋"),
    )
    for old, new in replacements:
        value = value.replace(old, new)
    return value


def is_added(binding: dict) -> bool:
    return bool(binding.get("hidden", binding.get("added", False)))


def category(uid: int) -> str:
    return "战舰" if uid < 70000 else "NPC／杂兵" if uid < 80000 else "Boss／MA"


def unrestricted_direction(binding: dict) -> bool:
    if int(binding.get("page", 0)) > 0:
        return False
    directions = binding.get("directions")
    if isinstance(directions, list):
        return set(directions) == {0, 1, 2, 4, 8}
    if "lever" in binding:
        return binding["lever"] == 0
    return (binding.get("direction") == 0
            and binding.get("command") not in (2, 3, 4, 5, 31))


def binding_input(binding: dict) -> str:
    if binding.get("input_uncertain") and binding.get("native_command", binding.get("command")) == 300:
        return "特殊蓄力入口（输入条件待确认）"
    value = str(binding["button"])
    directions = binding.get("directions")
    if isinstance(directions, list) and directions:
        base = re.sub(r"^(?:(?:N|Forward|Back|Left|Right|Any direction)/?)+ \+ ", "", value)
        names = {0: "N", 8: "前", 4: "后", 2: "左", 1: "右"}
        direction = "任意方向" if unrestricted_direction(binding) else "／".join(names.get(x, f"未确认方向{x}") for x in directions)
        value = direction + "＋" + translated_button(base)
    elif unrestricted_direction(binding):
        value = "任意方向＋" + translated_button(re.sub(r"^(?:N|Default) \+ ", "", value))
    else:
        value = translated_button(value)
    if binding.get("native_charge_level") == 4:
        value += "（特殊蓄力判定4）"
    return value


def player_condition(binding: dict, uid: int) -> str:
    if binding.get("input_uncertain") and binding.get("native_command", binding.get("command")) == 300:
        return "特殊蓄力入口，输入条件待确认；暂不按普通射击测试。"
    notes = []
    if binding.get("native_charge_level") == 4:
        notes.append("原生记录要求特殊蓄力判定4；输入／释放条件未确认，暂不按普通CS测试。")
    elif binding.get("input_uncertain"):
        notes.append("原生输入条件尚未确认；暂不作为普通按键测试。")
    if uid == 60011 and is_added(binding) and binding.get("request") in (0x110, 0x140):
        return "对应部件完好且武装闲置时使用；动作有原生准备阶段。"
    if str(binding.get("button", "")).startswith("0x"):
        return "原有方向条件尚未确认；暂不作为测试按法。"
    reason = str(binding.get("reason", ""))
    target = str(binding.get("target", ""))
    if uid < 70000 and not is_added(binding):
        if "切换" in target:
            return "原有状态切换／恢复；受当前模式限制。"
        if "部件不可用" in reason:
            return "对应部件可用时才能触发。"
        if "跳跃" in str(binding.get("button", "")):
            return "这是推进输入对应的原有动作，不是独立射击键。"
    if binding.get("enabled_at_init") is False:
        return "初始化时不可用，仍需原有状态条件。"
    if binding.get("other_conditions") or "global" in str(binding.get("condition", "")):
        notes.append("需满足原生状态、弹药及动作时机判定；未确认的条件见技术编号。")
    if unrestricted_direction(binding):
        notes.append("默认不限方向，推荐回中；定向入口优先。")
    return "".join(notes)


def model(report: dict, supplement: list[dict], series_group: dict | None = None) -> list[dict]:
    extra = {int(item["uid"]): item["bindings"] for item in supplement}
    positions = {int(item["uid"]): item for item in (series_group or {}).get("units", [])}
    prepared = []
    for raw in report["units"]:
        uid = int(raw["uid"])
        merged = list(extra.get(uid, [])) + list(raw["bindings"])
        slots = {int(b["slot"]): b for b in merged if "slot" in b}

        def input_text(binding: dict, seen: frozenset[int] = frozenset()) -> str:
            match = re.fullmatch(r"Melee follow-up from slot (\d+)", binding["button"])
            if not match:
                return binding_input(binding)
            parent = int(match[1])
            if parent in slots and parent not in seen:
                return input_text(slots[parent], seen | {parent}) + " → 格斗（原派生时机）"
            return "前一格斗动作 → 格斗（原派生时机）"

        hidden_index = 0
        continuation_index = 0
        used_names: Counter[str] = Counter()
        bindings = []
        for raw_binding in merged:
            added = is_added(raw_binding)
            button = input_text(raw_binding)
            if added:
                hidden_index += 1
                name = f"新增入口{hidden_index:02d}"
            elif raw_binding["button"].startswith("Melee follow-up"):
                continuation_index += 1
                name = f"格斗后续{continuation_index:02d}"
            elif "切换" in str(raw_binding.get("target", "")) and uid < 70000:
                name = "原有状态切换／恢复"
            else:
                name = button.replace("射击", "主射") if "CS" not in button and "蓄力" not in button else button
            used_names[name] += 1
            bindings.append(dict(name=name, button=button, added=added,
                                 page=int(raw_binding.get("page", 0)),
                                 condition=player_condition(raw_binding, uid), raw=raw_binding))
        totals = Counter(b["name"] for b in bindings if not b["added"])
        ordinal: Counter[str] = Counter()
        for binding in bindings:
            if not binding["added"] and totals[binding["name"]] > 1:
                original = binding["name"]
                ordinal[original] += 1
                binding["name"] += f"（入口{ordinal[original]}）"
        pages = sorted({b["page"] for b in bindings if b["page"] > 0})
        position = positions.get(uid)
        selection = (f"第{position['page']}页／第{position['row']}行／第{position['column']}列"
                     if position else "选人位置未载入")
        prepared.append(dict(uid=uid, name=raw["name"], title=unit_title(raw["name"]),
                             category=category(uid), added=hidden_index, bindings=bindings,
                             blocked=uid in (80034, 80035), pages=pages,
                             position=position, selection=selection, series_group=series_group))
    return sorted(prepared, key=lambda u: (u["position"]["page"], u["position"]["row"], u["position"]["column"])
                  if u["position"] else (CATEGORIES.index(u["category"]), u["uid"], 0))


INTRO = """# MBON Boss／战舰／NPC 玩家键位教程

本教程覆盖 **__UNIT_COUNT__ 台单位、__ADDED_COUNT__ 个新增按键入口**。按游戏中的功能键操作，不依赖具体手柄按键；射击、格斗、副射、特射、特格、觉醒都可以在游戏中自行重映射。

当前 CUSA15006 已具备 Mod 优先加载和 NPC／战舰 HUD 所需修复。启动该游戏即可读取游戏目录 `mod` 中已部署的内容，无需再手动安装 eboot；**若游戏已经打开，请退出后重新启动 CUSA15006，确保读取新包。** 本次招式的实机表现尚未验证，请先在单人离线练习／自由对战中测试。

## 在哪里选人

__SELECTION_GUIDE__

## 先学会读键位

| 写法 | 操作 |
|---|---|
| N | 松开方向，让方向回中，再按功能键；这是推荐的中立按法。 |
| 前／后／左／右＋功能键 | 先按住该方向，再按对应功能键；以游戏当前的方向判定为准。 |
| 任意方向 | 该入口不限定方向，包含 N；不能把“任意方向”理解为“只限 N”。 |
| 射击 CS／格斗 CS | 使用原版的射击／格斗蓄力输入。 |
| BD格斗 | 使用原版冲刺格斗输入；与副射不同。 |
| A → 格斗 | 先使出 A，再按原有派生时机继续按格斗。 |
| 技能页0 | 原有输入页。标有新增技能页的单位需先按下方说明选页。选人界面的页码与技能页码不同。 |

| 功能键 | 没有设置独立快捷键时的组合 |
|---|---|
| 副射 | 射击＋格斗。 |
| 特射 | 射击＋跳跃。 |
| 特格 | 格斗＋跳跃。 |
| 觉醒键 | 本教程指同时按射击＋格斗＋跳跃（A+B+C）；快捷键只有实际映射成这三个输入时才可替代。 |

也可以直接按游戏设置中的独立快捷键。“任意方向”表示默认不限方向，定向入口优先，推荐回中输入以避免分流；新增技能页明确写 N 的格子需回中。

**“觉醒键”指玩家输入，“进入觉醒”是机体状态，两者不是一回事。** 翻页时请先按住前方向，再同时按一下射击＋格斗＋跳跃，然后松开这三个键。这是本 Mod 借用 A+B+C 输入的翻页操作，源码设计不要求先掉到半血，也不要求 Boss 已进入觉醒。Boss 原有的血量／阶段触发条件仍由原机制处理。为避免快捷键映射差异，首次测试请直接按这三个功能键；仅当觉醒快捷键实际映射成 A+B+C 时才可替代。动作中的原生输入限制仍可能拦截翻页，实机效果待确认。

原有弹药、冷却、形态、部件、地空、觉醒和动作时机限制继续生效。每次松开功能键后再试下一次；按一次无反应时，先回到空闲状态再试，不要把仍在冷却或不满足形态条件误认成按键失效。

“新增入口01”等只是本教程的按键入口编号，对应原生动作，不代表全是新技能。部分原有条件是否能由原版硬件输入触发仍未证实。尚未实测确认具体效果，因此不编造武器名称、弹数或伤害。相同按键的多个入口会逐条保留，实际还受原生状态、弹药和动作时机限制。表中覆盖本次已枚举的输入入口和已记录的格斗后续；原版派生继续保留，**不代表已穷尽每一段格斗或每一种效果**。

## 第一次怎么测试

1. 先选 **60011 白色基地**：方向回中按射击，确认原有输入；随后试 **前＋特格**，观察新增入口；松开按键后再回到 N 射击。
2. 再选 **80141 毕格·扎姆（Big-Zam）**：先试 N 主射，再试 __BIG_ZAM_INPUTS__ 两个新增入口。
3. 最后选 **80201 极限高达·神秘阶段**：用下方翻页方式，逐页先试该页列出的第一项；最后切回第0页测试原有格斗，记录 N 觉醒的实际效果。

反馈时记录：单位 ID、教程招式编号、技能页、按法、是否有动作／弹丸、松键后能否恢复正常。页面中的“反馈用技术编号”可在需要定位时展开，不用理解源码。

## 新增技能页：先翻页，再出招

__PAGING_GUIDE__

先按一次翻页组合并松开，再输入该页招式。**新增技能页只接收副射／特射／特格；主射、格斗、BD格斗和 CS 必须先回第0页。** 只使用表中列出的格子。方向回中时，觉醒键不用于翻页，仍按原生条件处理，不保证手动进入觉醒。初始化源码已将页码置0；复活后的页码待实测。切页不主动中断正在执行的招式。

## 暂不测试的两个保留槽

**80034、80035** 的现存槽位缺少完整招式／阶段资源，当前没有为它们生成可测试键位。请分别选择同名完整单位 **80201 神秘阶段**、**80311 绝望阶段**。它们仍列在下方目录，避免把“没有入口表”误解成已完成解锁。

## 全部单位目录
"""


def md_cell(value: object) -> str:
    return str(value).replace("|", "\\|").replace("\n", " ")


def first_added_inputs(units: list[dict], uid: int, count: int = 2) -> list[str]:
    unit = next(unit for unit in units if unit["uid"] == uid)
    inputs = [binding["button"] for binding in unit["bindings"] if binding["added"]][:count]
    if len(inputs) != count:
        raise ValueError(f"Expected {count} added input examples for unit {uid}")
    return inputs


def selection_guide(units: list[dict]) -> str:
    group = units[0].get("series_group") if units else None
    if not group:
        return "请在新系列 **Boss／战舰／NPC** 中选择；本次未载入选人位置报告。"
    layout = group["layout"]
    names = group["series"]["names"]
    labels = {"0000.bin": "日语", "0001.bin": "英语", "0002.bin": "韩语",
              "0003.bin": "中文1", "0004.bin": "中文2", "0005.bin": "法语"}
    localized = "；".join(f"{labels.get(member, member)}「{item['name']}」" for member, item in names.items())
    counts = Counter(unit["category"] for unit in units)
    return (f"在选人界面切换到新系列 **Boss／战舰／NPC**。顺序为 **Boss {counts['Boss／MA']} 台 → 战舰 {counts['战舰']} 台 → NPC {counts['NPC／杂兵']} 台**，各类别从新行开始。"
            f"共 {layout['rows']} 行、{layout['pages']} 个选人页，每行 {layout['units_per_row']} 列、每页 {layout['rows_per_page']} 行。每台单位标题下标出选人页／行／列，行列均从1开始。\n\n"
            f"游戏内各语言显示名：{localized}。")


def page_instructions(unit: dict) -> str:
    pages = unit["pages"]
    if not pages:
        return "无需新增技能页，使用第0页。"
    choices = [(1, "前"), (2, "后"), (3, "左")]
    text = "；".join(f"按住{direction}方向，再同时按射击＋格斗＋跳跃，切到第{page}页" for page, direction in choices if page in pages)
    text += "；按住右方向，再同时按射击＋格斗＋跳跃，回第0页。"
    if pages == [1]:
        text += "此机只有前／右能翻页，后／左没有翻页功能。"
    counts = Counter(b["page"] for b in unit["bindings"] if b["added"] and b["page"] > 0)
    text += " " + "，".join(f"第{page}页有{counts[page]}个新增入口" for page in pages) + "。"
    return text


def paging_guide(units: list[dict]) -> str:
    paged = [unit for unit in units if unit["pages"]]
    return "\n\n".join(f"**{unit['uid']} {unit['title']}**：{page_instructions(unit)}" for unit in paged) or "本次没有需要新增技能页的单位。"


def technical_condition(binding: dict) -> str:
    condition = str(binding.get("condition", ""))
    if not condition and binding.get("other_conditions"):
        condition = " && ".join(binding["other_conditions"])
    if binding.get("input_uncertainty"):
        condition += ("; " if condition else "") + str(binding["input_uncertainty"])
    return condition or "—"


def markdown(units: list[dict]) -> str:
    examples = " 和 ".join(f"**{button}**" for button in first_added_inputs(units, 80141))
    intro = (INTRO.replace("__BIG_ZAM_INPUTS__", examples)
             .replace("__UNIT_COUNT__", str(len(units)))
             .replace("__ADDED_COUNT__", str(sum(unit["added"] for unit in units)))
             .replace("__SELECTION_GUIDE__", selection_guide(units))
             .replace("__PAGING_GUIDE__", paging_guide(units)))
    out = [intro]
    for group in CATEGORIES:
        members = [u for u in units if u["category"] == group]
        out.append(f"\n### {group}（{len(members)} 台）\n")
        for unit in members:
            suffix = " · 暂不测试" if unit["blocked"] else f" · 新增{unit['added']}" if unit["added"] else ""
            out.append(f"- [{unit['uid']} {unit['title']}](#unit-{unit['uid']}){suffix}")
        out.append("")
    for unit in units:
        out += [f"\n<a id=\"unit-{unit['uid']}\"></a>\n", f"## {unit['uid']} · {unit['title']}\n",
                f"**选人位置：Boss／战舰／NPC · {unit['selection']}**\n",
                f"{unit['name']} · {unit['category']} · 原有入口 {len(unit['bindings']) - unit['added']} · 新增 {unit['added']}\n"]
        if unit["blocked"]:
            replacement = 80201 if unit["uid"] == 80034 else 80311
            out.append(f"**缺少完整招式／阶段资源，暂不测试。请选择同名完整单位 [{replacement}](#unit-{replacement})。**\n")
            continue
        if not unit["added"]:
            out.append("本次未新增按键入口；下表为已枚举的原有入口。\n")
        if unit["pages"]:
            out.append(page_instructions(unit) + " 新增页只接收副射／特射／特格；主射、格斗、BD格斗和CS请先回第0页。\n")
        out += ["| 入口 | 玩家按法 | 技能页 | 备注 |", "|---|---|---:|---|"]
        for binding in unit["bindings"]:
            mark = "【新增】" if binding["added"] else ""
            out.append("| " + " | ".join(md_cell(x) for x in
                       (mark + binding["name"], binding["button"], binding["page"], binding["condition"] or "—")) + " |")
        out += ["", "<details>", "<summary>反馈用技术编号（可忽略）</summary>", "",
                "| 教程入口 | 原始定位 | 原始条件（若有） |", "|---|---|---|"]
        for binding in unit["bindings"]:
            out.append("| " + " | ".join(md_cell(x) for x in
                       (binding["name"], binding["raw"].get("target", ""), technical_condition(binding["raw"]))) + " |")
        out += ["", "</details>", "", "[返回全部单位目录](#全部单位目录)"]
    return "\n".join(out) + "\n"


def esc(value: object) -> str:
    return html.escape(str(value), quote=True)


def html_paragraphs(value: str) -> str:
    return "".join("<p>" + re.sub(r"\*\*(.*?)\*\*", r"<strong>\1</strong>", esc(part)) + "</p>"
                   for part in value.split("\n\n"))


CSS = """
:root{font-family:system-ui,-apple-system,'Microsoft YaHei',sans-serif;color:#202622;background:#f5f5f0;line-height:1.65;font-size:16px}*{box-sizing:border-box}body{margin:0}main{max-width:1180px;margin:auto;padding:40px 24px 80px}h1{font-size:clamp(26px,4vw,42px);line-height:1.25;letter-spacing:-.03em;margin:8px 0 20px}h2{font-size:24px;margin:32px 0 12px}h3{margin:0;font-size:20px}p{margin:12px 0}a{color:#185e46;text-underline-offset:3px}.eyebrow{font-size:13px;font-weight:700;letter-spacing:.16em;color:#52735e}.lede{font-size:18px;max-width:850px}.callout{background:#fff8dc;border-left:4px solid #b48022;padding:14px 18px;border-radius:4px}.muted{color:#687267}.guide-block{background:#fff;border:1px solid #dce1d6;border-radius:8px;padding:20px 24px;margin:16px 0}.stats{display:flex;gap:12px;flex-wrap:wrap;margin:22px 0}.stats span{background:#e9efe6;padding:6px 12px;border-radius:5px}.toolbar{position:sticky;top:0;z-index:3;background:#f5f5f0f5;border-block:1px solid #d7dece;padding:12px 0;margin:28px 0 14px;display:flex;gap:9px;align-items:center;flex-wrap:wrap;backdrop-filter:blur(8px)}input[type=search]{min-width:220px;flex:1}input[type=search],select,button{font:inherit;padding:9px 11px;border:1px solid #bfcbb8;background:#fff;border-radius:5px;color:inherit}button{cursor:pointer}button:hover{background:#e9efe6}label.check{white-space:nowrap;font-size:14px}#results{font-size:14px;color:#56634f}nav{max-height:230px;overflow:auto;display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:5px 16px;font-size:14px;margin:16px 0 26px;padding:12px 0}nav a{display:block}.unit{background:#fff;border:1px solid #dbe2d3;border-radius:7px;margin:11px 0;scroll-margin-top:125px}.unit>summary{padding:16px 18px;cursor:pointer;display:flex;align-items:center;gap:12px;justify-content:space-between;list-style:none}.unit>summary:before{content:'＋';font-size:21px;color:#5f7754}.unit[open]>summary:before{content:'−'}.unit>summary .title{flex:1}.unit .en{display:block;font-size:13px;color:#687267}.badges{display:flex;gap:6px;flex-wrap:wrap;justify-content:flex-end;font-size:12px}.badge{background:#eef1ea;padding:3px 8px;border-radius:4px;white-space:nowrap}.badge.new{background:#dcebdc;color:#24512e}.badge.blocked{background:#fff0d8;color:#8a5616}.unit-body{padding:0 18px 18px}.table-wrap{overflow:auto}table{width:100%;border-collapse:collapse;font-size:14px;margin:14px 0}th,td{text-align:left;vertical-align:top;border-bottom:1px solid #e4e9dd;padding:10px 12px}th{font-weight:650;background:#f0f3ec;white-space:nowrap}tbody tr.new-row td:first-child{border-left:3px solid #54895a}td.key{font-weight:650;white-space:nowrap}td.page{text-align:center}.row-tag{font-size:11px;color:#2e6439;margin-right:6px}.tech{font-size:13px;color:#66735f;margin-top:16px}.tech summary{cursor:pointer}.tech code{overflow-wrap:anywhere;white-space:normal}.empty{padding:18px;color:#65705d}[hidden]{display:none!important}footer{margin-top:40px;color:#66735f;font-size:13px}ol{padding-left:24px}li{margin:7px 0}@media(max-width:650px){main{padding:24px 14px 50px}.guide-block{padding:14px}.badges .category{display:none}.unit>summary{padding:13px 11px}.unit-body{padding:0 10px 12px}.toolbar{gap:7px}input[type=search]{min-width:100%;width:100%}th,td{padding:8px}h3{font-size:17px}}@media print{body,:root{background:#fff;font-size:11px}.toolbar,nav,.tech,button,.no-print{display:none!important}main{max-width:none;padding:0}.unit{break-inside:auto;border:0;margin:14px 0}.unit>summary{padding:6px 0}.unit>summary:before{display:none}.unit-body{padding:0}.guide-block{padding:8px;border:1px solid #ccc}.unit-body table{font-size:10px}h1{font-size:24px}h2{font-size:18px}.stats span{padding:3px 8px}thead{display:table-header-group}tr{break-inside:avoid}a{color:inherit;text-decoration:none}}
"""


JS = """
const search=document.querySelector('#search');
const category=document.querySelector('#category');
const addedOnly=document.querySelector('#added-only');
const units=[...document.querySelectorAll('.unit')];
const links=[...document.querySelectorAll('nav a')];
function filter(){
 const term=search.value.trim().toLocaleLowerCase();
 let unitCount=0,rowCount=0;
 for(const unit of units){
  const categoryMatch=!category.value||unit.dataset.category===category.value;
  const titleMatch=unit.dataset.search.includes(term);
  let visibleRows=0;
  for(const row of unit.querySelectorAll('tr.binding')){
   const visible=(!addedOnly.checked||row.dataset.added==='true')&&(!term||titleMatch||row.dataset.search.includes(term));
   row.hidden=!visible;
   if(visible)visibleRows++;
  }
  const hasRows=visibleRows>0||(!addedOnly.checked&&unit.dataset.blocked==='true'&&titleMatch);
  unit.hidden=!(categoryMatch&&hasRows);
  if(!unit.hidden){unitCount++;rowCount+=visibleRows;if(term)unit.open=true;}
 }
 for(const link of links){const unit=document.getElementById(link.dataset.unit);link.hidden=unit.hidden;}
 document.querySelector('#results').textContent=`显示 ${unitCount} / ${units.length} 台 · ${rowCount} 个入口`;
 document.querySelector('#none').hidden=unitCount!==0;
}
search.addEventListener('input',filter);category.addEventListener('change',filter);addedOnly.addEventListener('change',filter);
document.querySelector('#expand').addEventListener('click',()=>units.forEach(unit=>{if(!unit.hidden)unit.open=true}));
document.querySelector('#collapse').addEventListener('click',()=>units.forEach(unit=>unit.open=false));
document.querySelector('#print').addEventListener('click',()=>window.print());
let printState=[];
window.addEventListener('beforeprint',()=>{printState=units.map(unit=>unit.open);units.forEach(unit=>{if(!unit.hidden)unit.open=true})});
window.addEventListener('afterprint',()=>units.forEach((unit,index)=>unit.open=printState[index]));
function openHash(){const unit=document.querySelector(location.hash||'#no-unit');if(unit?.classList.contains('unit')){unit.hidden=false;unit.open=true;}}
window.addEventListener('hashchange',openHash);filter();openHash();
"""


def html_guide(units: list[dict], stats: dict) -> str:
    examples = esc("、".join(first_added_inputs(units, 80141)))
    out = ["<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">",
           "<title>MBON 146 台单位 · 玩家键位教程</title><style>", CSS, "</style></head><body><main>",
           '<div class="eyebrow">MBON · CUSA15006 · PLAYER GUIDE</div><h1>Boss／战舰／NPC<br>玩家键位教程</h1>',
           '<p class="lede">用游戏功能键调用原有招式和新增按键入口。先找到单位，再照表输入；无需了解 MSC 或源码。</p>',
           f'<div class="stats"><span>{len(units)} 台单位</span><span>{sum(unit["added"] for unit in units)} 个新增入口</span><span>{stats["bindings"]} 条键位记录</span><span>39 Boss · 10 战舰 · 97 NPC</span></div>',
           '<div class="callout"><strong>可以开始单人离线测试。</strong>当前 CUSA15006 已具备 Mod 优先加载和 NPC／战舰 HUD 修复，启动游戏即可读取游戏目录 mod 内的已部署内容，无需重新安装 eboot。若游戏已经打开，请退出后重新启动 CUSA15006，确保读取新包。<strong>本次招式的实机表现尚未验证。</strong></div>',
           '<section class="guide-block"><h2>在哪里选人</h2>' + html_paragraphs(selection_guide(units)) + '</section>',
           '<section class="guide-block"><h2>按法先看这里</h2><p>以下均指游戏功能键。你可以自行重映射射击、格斗、副射、特射、特格和觉醒，无需固定使用某个手柄图标键。</p>',
           '<div class="table-wrap"><table><thead><tr><th>写法</th><th>怎么操作</th></tr></thead><tbody>',
           '<tr><td>N</td><td>松开方向，回中后再按功能键；这是推荐的中立按法。</td></tr><tr><td>方向＋功能键</td><td>先按住前／后／左／右，再按功能键；以游戏当前的方向判定为准。</td></tr>',
           '<tr><td>任意方向</td><td>不限定方向，包含 N；不能理解成“只限 N”。</td></tr><tr><td>CS／BD格斗</td><td>CS 是原版蓄力输入；BD格斗是原版冲刺格斗，与副射不同。</td></tr>',
           '<tr><td>A → 格斗</td><td>先使出 A，再按原有派生时机继续按格斗。</td></tr></tbody></table></div>',
           '<p><strong>组合键：</strong>副射＝射击＋格斗；特射＝射击＋跳跃；特格＝格斗＋跳跃；觉醒键＝射击＋格斗＋跳跃。也可直接按游戏设置中的独立快捷键，不固定手柄图标。</p>',
           '<p><strong>“觉醒键”指玩家输入，“进入觉醒”是机体状态，两者不是一回事。</strong>翻页时先按住前方向，再同时按一下射击＋格斗＋跳跃，然后松开这三个键。本 Mod 借用 A+B+C 输入翻页，源码设计不要求先掉到半血，也不要求 Boss 已进入觉醒。Boss 原有血量／阶段条件仍由原机制处理。首次测试请直接按这三个功能键；觉醒快捷键只有实际映射成 A+B+C 时才可替代。动作中的原生输入限制仍可能拦截翻页，实机效果待确认。</p>',
           '<p>“任意方向”表示默认不限方向，定向入口优先，推荐回中以避免分流；新增技能页明确写 N 的格子需回中。选人页码与下表技能页码不同。</p>',
           '<p>弹药、冷却、形态、部件、地空和觉醒条件继续生效。每次松开功能键再试下一次；无反应时先回到空闲状态。</p>',
           '<p class="muted">“新增入口01”等只是按键入口编号，对应原生动作，不代表全是新技能。部分原有条件是否能由原版硬件输入触发仍未证实。效果、武器名称、弹数和伤害尚未实测，不作推测。同一按键的不同入口逐条保留，实际还受原生状态、弹药和动作时机限制。本表列出本次已枚举的输入入口和已记录的格斗后续；原派生保留，不代表已穷尽每一段格斗或每种效果。</p></section>',
           f'<section class="guide-block"><h2>第一次按这个顺序测试</h2><ol><li><a href="#unit-60011">60011 白色基地</a>：先 N 射击，再前＋特格；松键后确认能回到原有输入。</li><li><a href="#unit-80141">80141 毕格·扎姆</a>：先 N 主射，再{examples}。</li><li><a href="#unit-80201">80201 神秘阶段</a>：按下方方法翻页，逐页先试该页列出的第一项；最后返回第0页。</li></ol>',
           '<p>反馈请记：单位 ID、教程招式编号、页码、按法、看到什么、松键后能否恢复。需要定位时可展开每台的“反馈用技术编号”。</p></section>',
           '<section class="guide-block" id="paging"><h2>新增技能页：先翻页，再出招</h2>' + html_paragraphs(paging_guide(units)) + '<p>按一次翻页组合并松开，再输入该页招式。<strong>新增技能页只接收副射／特射／特格；主射、格斗、BD格斗和 CS 必须先回第0页。</strong>只使用表中列出的格子。方向回中时，觉醒键不用于翻页，仍按原生条件处理，不保证手动进入觉醒。初始化源码已将页码置0；复活后的页码待实测。切页不主动中断正在执行的招式。</p></section>',
           '<div class="callout"><strong>暂不测试 80034、80035。</strong>这两个保留槽缺少完整招式／阶段资源。请分别选择 <a href="#unit-80201">80201 神秘阶段</a>、<a href="#unit-80311">80311 绝望阶段</a>。</div>',
           '<section class="toolbar" aria-label="教程筛选"><input id="search" type="search" placeholder="搜索 ID、中文／英文机体名、按法…" aria-label="搜索单位与键位"><select id="category" aria-label="单位分类"><option value="">全部分类</option>',
           *[f'<option>{esc(group)}</option>' for group in CATEGORIES],
           '</select><label class="check"><input id="added-only" type="checkbox"> 只看新增</label><button id="expand">展开结果</button><button id="collapse">收起</button><button id="print">打印</button><span id="results" role="status" aria-live="polite"></span></section>',
           '<nav aria-label="全部单位目录">']
    for unit in units:
        suffix = " · 暂不测试" if unit["blocked"] else f" · ＋{unit['added']}" if unit["added"] else ""
        out.append(f'<a data-unit="unit-{unit["uid"]}" href="#unit-{unit["uid"]}">{unit["uid"]} {esc(unit["title"])}{suffix}</a>')
    out += ['</nav><p class="empty" id="none" hidden>没有匹配项。试试单位 ID 或清除筛选。</p><section id="units">']
    for unit in units:
        search = f'{unit["uid"]} {unit["title"]} {unit["name"]}'.lower()
        out += [f'<details class="unit" id="unit-{unit["uid"]}" data-uid="{unit["uid"]}" data-category="{esc(unit["category"])}" data-search="{esc(search)}" data-blocked="{str(unit["blocked"]).lower()}">',
                f'<summary><div class="title"><h3>{unit["uid"]} · {esc(unit["title"])}</h3><span class="en">{esc(unit["name"])}</span><span class="en">选人位置：Boss／战舰／NPC · {esc(unit["selection"])}</span></div><div class="badges"><span class="badge category">{esc(unit["category"])}</span>']
        if unit["blocked"]:
            out.append('<span class="badge blocked">暂不测试</span>')
        else:
            out.append(f'<span class="badge">原有 {len(unit["bindings"]) - unit["added"]}</span>')
            if unit["added"]:
                out.append(f'<span class="badge new">新增 {unit["added"]}</span>')
        out.append('</div></summary><div class="unit-body">')
        if unit["blocked"]:
            replacement = 80201 if unit["uid"] == 80034 else 80311
            out.append(f'<p>缺少完整招式／阶段资源，暂不测试。请选择同名完整单位 <a href="#unit-{replacement}">{replacement}</a>。</p></div></details>')
            continue
        if not unit["added"]:
            out.append('<p class="muted">本次未新增按键入口；以下为已枚举的原有入口。</p>')
        if unit["pages"]:
            out.append('<p>' + esc(page_instructions(unit)) + ' 新增页只接收副射／特射／特格；主射、格斗、BD格斗和 CS 请先回第0页。<a href="#paging">完整翻页说明</a></p>')
        out.append('<div class="table-wrap"><table><thead><tr><th>入口</th><th>玩家按法</th><th>页</th><th>备注</th></tr></thead><tbody>')
        for binding in unit["bindings"]:
            row_search = f'{binding["name"]} {binding["button"]} {binding["condition"]}'.lower()
            row_class = "binding new-row" if binding["added"] else "binding"
            tag = '<span class="row-tag">新增</span>' if binding["added"] else ""
            out.append(f'<tr class="{row_class}" data-added="{str(binding["added"]).lower()}" data-search="{esc(row_search)}"><td>{tag}{esc(binding["name"])}</td><td class="key">{esc(binding["button"])}</td><td class="page">{binding["page"]}</td><td>{esc(binding["condition"] or "—")}</td></tr>')
        out.append('</tbody></table></div><details class="tech"><summary>反馈用技术编号（无需理解源码）</summary><div class="table-wrap"><table><thead><tr><th>教程入口</th><th>原始定位</th><th>原始条件</th></tr></thead><tbody>')
        for binding in unit["bindings"]:
            out.append(f'<tr><td>{esc(binding["name"])}</td><td><code>{esc(binding["raw"].get("target", ""))}</code></td><td><code>{esc(technical_condition(binding["raw"]))}</code></td></tr>')
        out.append('</tbody></table></div></details></div></details>')
    out += ['</section><footer>EXVS Mod Project · kjjkjjzyayufqza · 本地教程，由本次输入入口盘点生成。按键覆盖范围以页面说明为准，效果等待实机反馈。</footer></main><script>', JS, '</script></body></html>']
    return "\n".join(out)


def generate(record: Path, markdown_path: Path, html_path: Path) -> dict:
    report = json.loads((record / "report.json").read_text(encoding="utf-8"))
    supplement = json.loads((record / "warship-existing-bindings.json").read_text(encoding="utf-8"))
    series_group = json.loads((record / "series_group/report.json").read_text(encoding="utf-8"))
    if {int(unit["uid"]) for unit in series_group["units"]} != {int(unit["uid"]) for unit in report["units"]}:
        raise ValueError("Selection-position inventory differs from the player-input inventory")
    prepared = model(report, supplement, series_group)
    stats = {"units": len(prepared), "new_bindings": sum(u["added"] for u in prepared),
             "bindings": sum(len(u["bindings"]) for u in prepared),
             "warship_existing_bindings": sum(len(u["bindings"]) for u in supplement)}
    if stats["units"] != 146 or stats["new_bindings"] != report["new_bindings"]:
        raise ValueError(f"Guide inventory differs from the report: {stats}")
    if len(supplement) != 10 or stats["warship_existing_bindings"] != 38:
        raise ValueError("Expected the audited 10-warship, 38-entry supplement")
    markdown_path.parent.mkdir(parents=True, exist_ok=True)
    html_path.parent.mkdir(parents=True, exist_ok=True)
    markdown_path.write_text(markdown(prepared), encoding="utf-8")
    html_path.write_text(html_guide(prepared, stats), encoding="utf-8")
    stats.update(markdown=str(markdown_path), html=str(html_path))
    return stats


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--record", type=Path, default=DEFAULT_RECORD)
    parser.add_argument("--markdown", type=Path, default=DEFAULT_MARKDOWN)
    parser.add_argument("--html", type=Path)
    args = parser.parse_args()
    result = generate(args.record, args.markdown, args.html or args.record / "guide/index.html")
    print(json.dumps(result, ensure_ascii=True, indent=2))


if __name__ == "__main__":
    main()
