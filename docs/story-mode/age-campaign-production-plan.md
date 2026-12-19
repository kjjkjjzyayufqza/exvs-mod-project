# AGE Campaign Production Plan

**Gundam AGE × EXVS2 Over Boost · 16 关主线 + 3 关支线 · 2026-12-19 修订**

本文件是 Tauri 项目内的正式战役计划。后续在这里维护关卡顺序、剧情、地图分配和验收状态。2026 年 12 月 6 日确认的设计 ZIP 保留为历史记录。

本机高清地图位于 `E:/research/age-map`。下表的地图目录名对应这一目录下的同名文件夹，唯一的 Blender 工程位于各地图文件夹顶层。原始 ZIP 的参考图、贴图和 Blender 工程仍在本地资源库。

## 1. 战役范围与诺拉转场

- **AGE-1 弗利特篇** — M01 → M04 → M05。
- **AGE-2 阿瑟姆篇** — M06 → M07 → M08 → M09。
- **AGE-3 奇奥篇** — M10 → M11 → M12 → M13 → M14 → M15。
- **三世代终盘** — M16 → M17 → M18 → 非交互尾声。

**M02、M03 退出主线，原编号保留。** M01 沿用已部署的诺拉地面战斗。结算后用非交互式转场表现布鲁扎留守切离殖民地核心、歌姬号接应撤离，以及弗利特救出尤琳并脱离。M04 从法丁市街开场，用伊瓦克父女与地上两派的冲突引出新的战斗。诺拉外侧的黑色 Zedas 遭遇作为 S01 支线。跳过支线的玩家照样能从转场理解撤离经过。 [电视版第 2 话](https://www.mbs.jp/age/sp/archive/02.shtml) · [第 3 话](https://www.mbs.jp/age/sp/archive/03.shtml) · [第 6 话](https://www.mbs.jp/age/sp/archive/06.shtml)

**支线窗口。** S01 在 M01 后开启，S02 在进入 M04 前开启，S03 在 M07 后开启。主线简报负责交代必要剧情，支线始终可以跳过。

**制作规则。** 每关从进场到结算只使用一张地图。所有必经目标、出生点和撤退路径由连续可走、可落地的实体地面连接。M17 使用 PSP 终章的 `b1801sky.xc` 作为 EXA-DB 代理背景。M18 使用 `b2203sky.xc` 和原版要塞景物。两关各自使用一个连续平面，阶段转换通过目标、敌人和演出来表现。

**当前状态。** 2026 年 12 月 19 日的本机 OB 日志记录了 `age.flit.ch01` 载入 NORA 并通关。诺拉撤离转场属于本次设计。其余 18 张地图已有本机 Blender 工程，对应的 PSP 高清版 OB 场景与故事关卡仍待实现和验证。

- **Player rhythm** — State the goal at entry, make pressure changes readable, and give each stage an unambiguous end condition. Vary route defense, escort, interception, timed recovery, duels and set pieces. The initial playtest target is 3–5 active minutes for ordinary missions and 5–7 for signature fights.

## 2. First playable slice and rollout

| Order | Mission | Build before polishing | Pass question |
|---|---|---|---|
| 1 | **M01 Nora: Burning Base** | Use the deployed NORA map and existing opening battle. Add the evacuation transition after results. | Does the existing battle still clear and retry normally? Does the new transition lead into M04 even when both Flit side missions are skipped? |
| 2 | **M14 Second Moon: Evacuation** | New outer concourse, service lane and protected hold bay. Prototype the escort with no high-detail interiors. | Can the player leave to intercept and return on foot? Can the ally recover from obstruction without trapping the campaign? |
| 3 | **M17 EXA-DB: one flat arena** | Reuse the PSP finale space sky as atmosphere only; implement one uninterrupted level floor. | Can a ground-first duel and Sid phase trigger work without terrain gimmicks, and can the player see the outer boundary against the sky? |
| 4 | **M18 La Gramis: Final Deck** | One exterior deck and three gameplay phases, without changing the collision space. | Does every phase keep a valid respawn and refuge route, and does retry restore the right phase? |

Relative layout sketches—not target units or measured geometry:

    M01  START ─ street fork ─ crossing ─ exit      M14  BREACH ─ concourse ═ bays ─ exit
                 └── western service loop ──┘                    └── safe return lane ───┘
    M17  START ── single plane ── retreat           M18  ENTRY ─ one plane ─ rescue
                   └── all goals on this floor ──┘                └── phase cues only ───┘

Use M01 as the existing target reference. Validate the new Nora transition, then prototype M14, M17 and M18. Build the remaining main missions in era order and schedule the optional stages last. Reuse tested objective templates where possible and keep the ground routes readable.

## 3. Shared production rules

### Layout and play

1. **One stage = one persistent map.** A phase may alter objectives, cues, spawns or props, but never uses another scene. Every mandatory goal and respawn connects via continuous, visible collision. Jumps and boost can save time, never act as required bridges. Usual aerial combat is fine; grounded approach, recovery and landing must remain viable.
2. **Ground style per environment.** Streets need ramps/curbs; enclosed halls need camera escapes; space structures get plausible exterior decks; rock fields get visually continuous rock floors. All voids and floating scenery remain beyond the visible play boundary. Decorative horizon art is not a collision floor.
3. **Make movement legible.** Provide at least one retreat route and readable approach when practical; place mandatory triggers outside occluded corners. Put landmarks high enough for orientation but do not let foreground FX hide the ground. Communicate danger by shape and motion as well as colour.
4. **Mission logic.** Each stage must cover entry, objective changes, victory, failure and retry. Test early defeat/kill, duplicated triggers, blocked escort, respawn, phase failure and checkpoint rollback. Clear prior FX and timers on reload. Check whether both ground approaches still work with the camera, enemies and mission presentation enabled.
5. **Source fidelity.** Track PSP-observed, TV-observed, interpreted and new-ground geometry separately. Inferred backfaces, textures, measurements and terrain conversions are not canon. Preserve silhouettes and ground readability; add meaningful detail, not an indiscriminate texture sharpen or polygon count increase.

### Asset and acceptance contract

| Gate | Required evidence |
|---|---|
| Source lock | TV episode, exact PSP archive and mission IDs, recognizable form and observability. Scope of inferred/new material marked. |
| Greybox | Connected set of mandatory walkable routes, edge/landing tests, agreed unit and camera calibration, collision overlay. Art shapes and collision are separately delivered. |
| Native project | Editable Blender source, separate textures with relative paths, verified UVs, purposeful topology, distinct art/collision/bounds/FX/markers, moved-folder texture reopen. |
| Neutral interchange | Visual + collision GLB, stable origin and named starts/respawns/objectives, coordinate conversion documented once, GLB round trip preserving landmark and collision positions. Exact format, limits and import route in the target are not implied. |
| Runtime | Authorized OVERBOOST workflow only. Actual stage load, control, progression, retry, collision/contact and camera proof. Development goal is stable 60 Hz simulation and predictable presentation, with lower/higher refresh checks where supported. Report measured frame timing, do not infer it from assets or screenshots. |
| Shipping | Independent original-vs-adapted review and 360° coverage from reachable viewpoints. No missing/magenta textures, no new invisible mandatory ground. If the authorized target gate is missing, label ENGINE_NEUTRAL / NOT_TARGET_TESTED. |

The historical review plates are Blender renders of static PSP terrain, original textures and available sky assets. Use the current local Blender project for layout review. Use OB runtime tests for actual collision, mission progression and retry.

## 4. Campaign index
| Stage | Battlefield | Source | Local Blender folder | Production |
|---|---|---|---|
| [M01](#m01) | 諾拉・燃燒基地 | b0101 · TV 1–3 | `M01-Nora` | OB battle confirmed / transition planned |
| [M04](#m04) | 法丁・阿爾塔魯卡市街 | b0203 · TV 6–8 | `M04-Altarca` | Flit / medium |
| [M05](#m05) | 安巴特・要塞外部甲板 | b0501 · TV 13–15 | `M05-Ambat` | Flit / high |
| [M06](#m06) | 托爾迪亞・明日野家馬廄 | b0602 · TV 16 | `M06-Tordia` | Asemu / medium |
| [M07](#m07) | 大圓環・外側防衛線 | b8301 · TV 19–22 | `M07-Big-Ring` | Asemu / high |
| [M08](#m08) | 諾特拉姆・殖民地外圍 | b8302 · TV 26–27 | `M08-Notram` | Asemu / high |
| [M09](#m09) | 達烏涅斯・反應爐區 | b1001 · TV 27 | `M09-Downes` | Asemu / high |
| [M10](#m10) | 奧利巴諾茲・市街 | b1301 · TV 29–30 | `M10-Olivernotes` | Kio / medium |
| [M11](#m11) | 沙漠・Phantom Three 伏擊 | b1501 · TV 31 | `M11-Desert-Ambush` | Kio / medium |
| [M12](#m12) | 失落羅蘭・基地防衛 | b8501 · TV 32–33 | `M12-Lost-Loulan` | Kio / medium-high |
| [M13](#m13) | 薩爾加索・比西迪安遭遇 | b1601 · TV 34 | `M13-Sargasso` | Kio / high |
| [M14](#m14) | 第二月球・奇奧撤離 | b1202 · TV 37–39 | `M14-Second-Moon` | Slice 2 / high |
| [M15](#m15) | 第二月球外圍・Legilis 追擊 | b1201 · TV 39 | `M15-Second-Moon-Exterior` | Kio / high |
| [M16](#m16) | 露娜基地・月面奪回 | b8401 · TV 40–43 | `M16-Luna-Base` | Three Generations / high |
| [M17](#m17) | EXA-DB・宇宙＋平面 | b1801sky proxy · TV 44–45 | `M17-EXA-DB-Proxy` | Slice 3 / flat arena |
| [M18](#m18) | 拉・格拉米斯・終局甲板 | b2203 · TV 46–49 | `M18-La-Gramis` | Slice 4 / high |
| [S01](#s01) | 諾拉・黑色 Zedas 來襲 | b0104 · TV 3 | `S01-Nora-Zedas` | Optional / high |
| [S02](#s02) | 法丁・地下居民區 | b8101 · TV 6 | `S02-Fardain-Underground` | Optional / medium |
| [S03](#s03) | 索隆調查・工廠園區 | b0803 · TV 23 | `S03-Galvardia-Factory` | Optional / medium |

## 5. Main mission design sheets

<a id="m01"></a>

### M01 · Nora — Burning Base / 諾拉・燃燒基地

- **Source** — [MBS TV episode 01](https://www.mbs.jp/age/sp/archive/01.shtml); original PSP archive **b0101.xc**; registered mission(s): 101 救世主ガンダム.
- **Build** — Keep the deployed `age.flit.ch01` battle on NORA. Add the evacuation transition after results.
- **Ground and landmark** — Keep the scorched paving, orange skyline and the registered OB arena. The bent overpass serves as a navigation landmark.
- **Mission flow** — Keep the existing UE battle and its victory condition. After clear, convey Bruzar separating the colony core, the Diva supporting the evacuation, and Flit helping Yurin escape. Advance from the transition to M04 with S01 available from the story menu.
- **Detail to design** — Use radio, captions and the existing Nora scene as needed. Establish the core separation and the escape clearly enough for a player who skips S01.
- **Acceptance** — Check M01 clear and retry after adding the transition. Check the M04 handoff with S01 completed and skipped.

<a id="m04"></a>

### M04 · Fardain — Altarca Streets / 法丁・阿爾塔魯卡市街

- **Source** — [MBS TV episode 06](https://www.mbs.jp/age/sp/archive/06.shtml); original PSP archive **b0203.xc**; registered mission(s): 204 ザラムとエウバの抗争, 206 アルタルカ市街地の攻防.
- **Build** — Flit / medium.
- **Ground and landmark** — Use the street walls, corners and square. Decorative props must not prevent access.
- **Mission flow** — Establish Iwark and Lilia in the opening as the local factions clash. Protect civilians, take the junction after UE intervenes, then use the Titus push to close at the far exit. Restart on the safe side of the junction.
- **Detail to design** — Place a short recovery route behind a corner. Torn awnings can point toward the square, not overlap lock-on silhouettes.
- **Acceptance** — Test curb collision, both ground approaches and the Titus event after retry.

<a id="m05"></a>

### M05 · Ambat — Exterior Stronghold Deck / 安巴特・要塞外部甲板

- **Source** — [MBS TV episode 13](https://www.mbs.jp/age/sp/archive/13.shtml); original PSP archive **b0501.xc**; registered mission(s): 303 フォトンブラスターを撃て！, 304 望まぬ戦い, 305 アンバット突入作戦.
- **Build** — Flit / high.
- **Ground and landmark** — Preserve the outer Ambat silhouette, but author a clearly separate working deck with solid edges. The interior is not a second map.
- **Mission flow** — Repel first pressure → Diva's opening attack → Yurin/Decil finale on the same deck. Command-room revelation is a cutscene.
- **Detail to design** — Break long lanes with maintenance blocks; keep diagonal exits on the deck and safe spots on both sides.
- **Acceptance** — Walk both long edges; verify visible/collision agreement and that spawns never appear in the backdrop.

<a id="m06"></a>

### M06 · Tordia — Asuno Farm / 托爾迪亞・明日野家馬廄

- **Source** — [MBS TV episode 16](https://www.mbs.jp/age/sp/archive/16.shtml); original PSP archive **b0602.xc**; registered mission(s): 501 馬小屋のガンダム, 506 引き裂かれる絆.
- **Build** — Asemu / medium.
- **Ground and landmark** — Keep open relief, low ridges and the farm approach; label any added building geometry as inferred.
- **Mission flow** — Start outside the barn → protect the farm from Dorado → recover access to the second route. Decorative fence damage does not fail the mission.
- **Detail to design** — Use a shallow swale as a covered flank and the road as a direct return. Clearly distinguish cover fences from decoration.
- **Acceptance** — Reach both fronts without boost, recover camera after a fence turn, and retake a checkpoint during the second attack.

<a id="m07"></a>

### M07 · Big Ring — Outer Defense / 大圓環・外側防衛線

- **Source** — [MBS TV episode 19](https://www.mbs.jp/age/sp/archive/19.shtml); original PSP archive **b8301.xc**; registered mission(s): 606 ビッグリング防衛戦, 705 スーパーパイロット.
- **Build** — Asemu / high.
- **Ground and landmark** — Retain the ring silhouette, build a continuous transfer deck around the near segment, and keep distant geometry outside collision.
- **Mission flow** — Protect the supply end → recover a defense node → repel the elite attack. AGE-2 maiden flight is an intro beat.
- **Detail to design** — Use a unique rim landmark and a gently climbing side branch; give the far node a distinct pulse pattern and icon.
- **Acceptance** — Walk both directions, sight reacquisition after knockback, and no rivals clipped into ring scenery.

<a id="m08"></a>

### M08 · Notram — Colony Perimeter / 諾特拉姆・殖民地外圍

- **Source** — [MBS TV episode 26](https://www.mbs.jp/age/sp/archive/26.shtml); original PSP archive **b8302.xc**; registered mission(s): 704 ノートラム防衛戦.
- **Build** — Asemu / high.
- **Ground and landmark** — Preserve colony curvature and the fleet/planet skyline. Build the battle on a colony repair landing, not the backdrop shell.
- **Mission flow** — Defend approach nodes → stop breakthrough → regroup after Woolf's event → renewed hold. Solon intelligence is included in the briefing for players who skipped S03.
- **Detail to design** — Stagger cover around objective nodes; give each end a distinct structural landmark.
- **Acceptance** — Reach nodes from a retreat route, and verify the Woolf event never freezes mission timers or respawns.

<a id="m09"></a>

### M09 · Downes — Reactor Run / 達烏涅斯・反應爐區

- **Source** — [MBS TV episode 27](https://www.mbs.jp/age/sp/archive/27.shtml); original PSP archive **b1001.xc**; registered mission(s): 709 重力に引き寄せられて.
- **Build** — Asemu / high.
- **Ground and landmark** — Use the fortress and reactor silhouette; add an exposed machinery concourse with ramps, not disconnected platforms.
- **Mission flow** — Carry the Notram battle into Downes. Stage Asemu and Zeheart's temporary cooperation as the fortress falls. Clear the guard sector and reach the reactor before the countdown expires. Restart before any closing mechanism.
- **Detail to design** — Use a short sheltered bypass off the lit main alarm path; explain why the route is safe with signage and floor markings.
- **Acceptance** — Start the timer only after control is live; test fail/retry and landing at reactor edges.

<a id="m10"></a>

### M10 · Oliver Notes — City and Launch / 奧利巴諾茲・市街

- **Source** — [MBS TV episode 29](https://www.mbs.jp/age/sp/archive/29.shtml); original PSP archive **b1301.xc**; registered mission(s): 801 じいちゃんのガンダム, 802 ディーヴァとアビス隊, 803 シャナルアの教え.
- **Build** — Kio / medium.
- **Ground and landmark** — Keep street grid, roofs and skyline. Join launch plaza to the city street; Diva moves as scenery/event, not a new arena.
- **Mission flow** — Evacuate street → reopen side access → defend Diva until launch. The arrival wave must not freeze when the camera announces the launch.
- **Detail to design** — Place low street cover; sequence engine and smoke FX so the ground remains visible at the last wave.
- **Acceptance** — Check route obstruction resets, the final fight remains on the map, and launch FX do not mask rivals.

<a id="m11"></a>

### M11 · Desert — Phantom Three Ambush / 沙漠・Phantom Three 伏擊

- **Source** — [MBS TV episode 31](https://www.mbs.jp/age/sp/archive/31.shtml); original PSP archive **b1501.xc**; registered mission(s): 804 砂漠の亡霊.
- **Build** — Kio / medium.
- **Ground and landmark** — Retain dune forms; shape the central valley as continuous ground with two low flank passes.
- **Mission flow** — Follow valley → identify flank ambushes → hold the new sightline as Fortress arrives.
- **Detail to design** — Dune crests conceal approach until a fair signal, never support point-blank pop-in. Use low saddles instead of snagging terrain cuts.
- **Acceptance** — Traverse both passes, test shallow landings and verify the sand FX do not hide ambush cues.

<a id="m12"></a>

### M12 · Lost Loulan — Base Defense / 失落羅蘭・基地防衛

- **Source** — [MBS TV episode 32](https://www.mbs.jp/age/sp/archive/32.shtml); original PSP archive **b8501.xc**; registered mission(s): 805 裏切り者, 807 ロスト・ロウラン防衛戦.
- **Build** — Kio / medium-high.
- **Ground and landmark** — Preserve valley, cascade and basin. Use dry service roads; never require an unverified water crossing.
- **Mission flow** — Defend entry → recover marked devices via the basin road → stop the final assault. Restore device states together on retry.
- **Detail to design** — Separate device markers from decoy sparks; use a visible bridge/ramp or dry bypass rather than an invisible water floor.
- **Acceptance** — Test grounded timer routes and objective access after knockback; verify all markers clear correctly on reset.

<a id="m13"></a>

### M13 · Sargasso — Bisidian Encounter / 薩爾加索・比西迪安遭遇

- **Source** — [MBS TV episode 34](https://www.mbs.jp/age/sp/archive/34.shtml); original PSP archive **b1601.xc**; registered mission(s): 901 宇宙海賊ビシディアン.
- **Build** — Kio / high.
- **Ground and landmark** — Keep the purple debris backdrop; build the fight on a connected rock shelf. Distant floating fragments stay decorative.
- **Mission flow** — Identify Bisidian → defend the approach → address Vagan arrival in the same arena. Three-sided staging is a design adaptation, not the exact PSP objective.
- **Detail to design** — Differentiate the stable shelf and floating rocks with surface edges and markings; prevent near debris from filling the screen.
- **Acceptance** — No mandatory isolated rock; verify fair group targeting after an early opponent defeat.

<a id="m14"></a>

### M14 · Second Moon — Kio's Evacuation / 第二月球・奇奧撤離

- **Source** — [MBS TV episode 37](https://www.mbs.jp/age/sp/archive/37.shtml); original PSP archive **b1202.xc**; registered mission(s): 906 お宝はキオ・アスノ, 907 セカンドムーン脱出.
- **Build** — Slice 2 / high.
- **Ground and landmark** — Do not rely on the broad pale central surface visible in the static render: no independent original ground collider was found. Original city imagery stays behind a new connected concourse, service lane and sheltered hold bay. Do not assume the PSP archive includes the TV residences.
- **Mission flow** — Open with Kio's experiences among Second Moon's residents. Escort through the breach, hold off pursuers while the route opens, then reach the exit. The Legilis encounter starts in M15.
- **Detail to design** — Place cover at escort pauses, not over cues. If the ally stalls, recover to the last cleared bay rather than teleporting it into threats.
- **Acceptance** — Test near/far escort, blocked path, full no-boost traversal and retry after losing the hold.

<a id="m15"></a>

### M15 · Second Moon Exterior — Legilis Pursuit / 第二月球外圍・Legilis 追擊

- **Source** — [MBS TV episode 39](https://www.mbs.jp/age/sp/archive/39.shtml); original PSP archive **b1201.xc**; registered mission(s): 908 ヴェイガンのガンダム.
- **Build** — Kio / high.
- **Ground and landmark** — Keep the red planet skyline; design a distinct exterior duel deck separate from M14's concourse.
- **Mission flow** — Ezelcant intercepts Kio in Legilis. Stage the duel on the broad deck, then hold the exit until the escape opens.
- **Detail to design** — Two asymmetric, broken low cover lines and one tower orient the camera against the red background.
- **Acceptance** — Verify attack contrast, fair respawn and victory if the rival falls near the boundary.

<a id="m16"></a>

### M16 · Luna Base — Lunar Reclamation / 露娜基地・月面奪回

- **Source** — [MBS TV episode 40](https://www.mbs.jp/age/sp/archive/40.shtml); original PSP archive **b8401.xc**; registered mission(s): 1001 ルナベース奪還作戦.
- **Build** — Three Generations / high.
- **Ground and landmark** — Keep the disk-like moon base. Add a physical plain and gentle ramps; the PSP original is not proof of a dedicated moon-floor collider.
- **Mission flow** — Advance from landing lane → secure outer access → face staged rivals. Ceric's interior beat is a cutscene.
- **Detail to design** — Use shallow crater rims as optional cover, never as mandatory jumps. Keep dust away from dark unit silhouettes along base shadow.
- **Acceptance** — Test crest landings, outer wall camera and AI access to both ground approaches.

<a id="m17"></a>

### M17 · EXA-DB / 宇宙平面

- **Source** — [MBS episode 45](https://www.mbs.jp/age/sp/archive/45.shtml) for story; Japanese Cosmic Drive PSP finale sky asset **b1801sky.xc** for this adaptation's atmosphere, not a confirmed TV or PSP EXA-DB map.
- **Build** — Slice 3, one flat uninterrupted ground polygon with visible floor, side edge and one continuous ground collider specification. No rock island, slopes, separate ledges, asteroid shortcuts or mandatory flight.
- **Mission flow** — Open with Zeheart in Legilis facing Sid. Bring Dark Hound in when Sid presses the attack and resolve the encounter on the same floor.
- **Detail to design** — preserve the sky identity. Mild matte floor, edge treatment and phase cues must stay readable. Use the background only as vista; no background collision.
- **Acceptance** — prove clear starts/respawns on the plane, a visible arena boundary, the whole mission via grounded movement, and proper reinstatement on retry. Prototype measurements are not target scale.

<a id="m18"></a>

### M18 · La Gramis — Final Deck / 拉・格拉米斯・終局甲板

- **Source** — [MBS TV episode 46](https://www.mbs.jp/age/sp/archive/46.shtml); original PSP archive **b2203.xc**; registered mission(s): 1105 ラ・グラミス最終決戦.
- **Build** — Slice 4 / high.
- **Ground and landmark** — reuse the original b2203 space sky and selected original scenic fortress/moon geometry as a non-colliding backdrop. Place a single large level floor beneath the entire fight. No structure, deck step, pit, ramp or mandatory run between platforms.
- **Mission flow** — Hold the first approach, react to the main-gun warning, then resolve the final enemy and rescue objective. Stage the three-generation epilogue after clear. All combat phases share the same plane and spawn system.
- **Detail to design** — make the danger zone and safe zone obvious on the floor without blocking movement. Retain La Gramis silhouette via the sky and backdrop rather than new geometry in the playfield.
- **Acceptance** — test all phases, retry with phase state reset, confirm all objective positions are on the same continuous floor and overdrive/knockback do not push the player into invisible hazards.

## 6. Optional mission design sheets

<a id="s01"></a>

### S01 · Nora Exterior — Zedas Duel / 諾拉・黑色 Zedas 來襲

- **Source** — [MBS TV episode 03](https://www.mbs.jp/age/sp/archive/03.shtml); original PSP archive **b0104.xc**; registered mission(s): 103 ゼダス襲来.
- **Build** — Optional / high.
- **Ground and landmark** — Keep the damaged colony silhouette in open space. Add one continuous exterior work pad for the duel.
- **Mission flow** — Make S01 available after M01. Flit faces the black Zedas outside Nora and escapes. The evacuation transition carries the essential events into the main story.
- **Detail to design** — Use a compact open face with asymmetric maintenance cover and a marked exit pad.
- **Acceptance** — Grounded win and escape, no dependency on a stat reward or a mandatory unlock.

<a id="s02"></a>

### S02 · Fardain — Underground Residents / 法丁・地下居民區

- **Source** — [MBS TV episode 06](https://www.mbs.jp/age/sp/archive/06.shtml); original PSP archive **b8101.xc**; registered mission(s): 203 立ち向かうイワーク.
- **Build** — Optional / medium.
- **Ground and landmark** — Keep ground lanes, conduit silhouettes and enclosed roof. Widen the civilian combat area without reviving the removed Nora bulkhead-corridor design.
- **Mission flow** — Make S02 available before M04. Clear a safe path, intercept pressure around the bend and defend the civilians as they move. The playable escort adapts the PSP framing.
- **Detail to design** — Protected alcoves and softened ceilings keep the camera usable. Do not hide enemy starts behind opaque rooms.
- **Acceptance** — Walk every escort turn and verify checkpoint cannot strand civilians behind a blocked doorway.

<a id="s03"></a>

### S03 · Solon Investigation — Factory Grounds / 索隆調查・工廠園區

- **Source** — [MBS TV episode 23](https://www.mbs.jp/age/sp/archive/23.shtml); original PSP archive **b0803.xc**; registered mission(s): 701 ガルバーディア工場の真実.
- **Build** — Optional / medium.
- **Ground and landmark** — Galvardia PSP factory is a terrain reference, not exact TV Technosolon. Preserve terraces, gantries and industrial skyline.
- **Mission flow** — Make S03 available after M07. Scout the yard, reveal hidden opponents, and extract with the intelligence. Include the necessary information in the main campaign briefing.
- **Detail to design** — Use two visible ramps and marked machinery gaps. Preserve open ground between gantry rows and do not add a separate inner map.
- **Acceptance** — Both ramps and retreat points work with factory effects enabled and the TV/PSP source discrepancy stays explicit.

## 7. Setup for the next design review

Start with three decisions that most affect the feel and workload:

1. **Nora — evacuation transition.** Review the new end-of-battle sequence on the existing NORA map. Confirm the handoff to Fardain for players who skip the optional duel.
2. **Second Moon — escort behavior.** Decide whether the ally always follows or waits in sheltered bays during interception. Prefer waiting and recoverable regrouping: it makes player choices clearer and reduces path failures.
3. **EXA-DB and La Gramis.** Reuse the flat floor approach in two distinct arenas. Their backgrounds and encounter flow establish each location.

This plan records design and acceptance work. Implementation and deployment are tracked with their own runtime evidence.

## 8. Decision record

- **2026-12-06 baseline** — Remove M02 and keep the Nora evacuation as a transition. Use a continuous flat floor on each of the two late space arenas. EXA-DB uses the PSP finale sky as a visual proxy, while La Gramis uses its own backdrop and selected fortress scenery.
- **2026-12-19 revision** — Retire M03 and keep both removed IDs reserved. Move the core separation and escape into the transition after M01. Use M04 as the second playable main mission. Keep S01 optional. This repository document is the maintenance copy of the plan.

## Sources

- [MBS Gundam AGE official TV episode archive](https://www.mbs.jp/age/sp/archive/), linked per stage.
- [MBS episode 45 scene selection](https://www.mbs.jp/age/sp/select/45.shtml), for Sid and EXA-DB event evidence, not gameplay geometry.
- [Bandai Namco PSP AGE release](https://www.bandainamcoent.co.jp/corporate/press/release/58/pdf/20120828.pdf), for the two PSP editions and adaptations.
- [Bandai Namco OVERBOOST official site](https://gundam-vs.jp/extreme/ac2ob/), for the target title; does not establish format support.
- [Khronos glTF 2.0 specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html), for proposed neutral interchange, not target support.
- Original visual references use the Japanese Cosmic Drive PSP archive. Read the local map README for source IDs and reconstruction notes.
