"""AI-driven in-game testing of EXVS2 Over Boost: one command per test step.

Every command prints what happened and stops with an error on anything unexpected. Workflow, screen
map and traps: ../SKILL.md. Run `python gametest.py <command> --help` for a command's options.
"""
from __future__ import annotations

import argparse
import math
import re
import struct
import subprocess
import sys
import time
from collections.abc import Iterable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import gt_deploy
import gt_ida
import gt_lab
import gt_walks
import gt_logs
import gt_mode
import gt_moves
import gt_session
import gt_window
from gt_paths import CLIENT_LAUNCHER, GAME_EXE, LM_EXE, LM_LAUNCHER, SHOTS
from gt_remote import GameMemory, RemoteInput, connect, find_pid

DEFAULT_TILE = 480
# Windows audio session peak meter of one process (Core Audio); prints "measuring", then the result.
AUDIO_METER = Path(__file__).resolve().parent / "audio_meter.ps1"
LARGE_TILE = 960
# Task fields shared by every battle object: forward and position vec4.
TASK_FORWARD_OFFSET = 0x4B0
TASK_POSITION_OFFSET = 0x4C0
# Hook tasks to follow: MBON generated classes ("CUnitManipulator<name> fill: ...") and any plugin class that logs
# "[TraceTask] <name> row 0x... task=<hex>" when its task starts.
TRACE_TASK = re.compile(r"(?:CUnitManipulator(\w+?) fill|\[TraceTask\] (\w+)): row (0x[0-9A-F]+) task=([0-9A-F]+)")
# Battle unit depot (EXVS2-POC game/gizmo/GizmoNativeLayout.h): the battle manager global holds the
# depot pointer at +0x2BF10; character slots {task, generation} start at depot + 8 + 216, 16 bytes apart.
IMAGE_BASE = 0x140000000
BATTLE_MANAGER_GLOBAL = 0x1421158A0
UNIT_DEPOT_OFFSET = 0x2BF10
CHARACTER_SLOTS_OFFSET = 8 + 216
CHARACTER_SLOT_STRIDE = 16


def shot_path(name: str | None) -> Path:
    return Path(name) if name else SHOTS / f"{time.strftime('%Y%m%d-%H%M%S')}.jpg"


def game_alive() -> str:
    return "running" if find_pid() is not None else "GONE (crashed or closed: run `crash`)"


def print_lines(lines: Iterable[str]) -> None:
    for line in lines:
        print(line)


def require_battle(menu: bool) -> None:
    """Battle keys pressed on a menu confirm things nobody chose; `--menu` is the explicit way."""
    if not menu and not gt_logs.in_battle():
        raise SystemExit("no battle in this run: start one with `battle`, or pass --menu to press on a menu")


def report_events(cursor: gt_logs.LogCursor, grep: str | None) -> None:
    time.sleep(0.5)
    print_lines(gt_logs.events(cursor.new_lines(), grep))
    print("game:", game_alive())


def cmd_status(_: argparse.Namespace) -> None:
    for name in (GAME_EXE, LM_EXE, CLIENT_LAUNCHER, LM_LAUNCHER):
        print(f"{name}: {find_pid(name) or 'not running'}")
    log = gt_logs.newest_log()
    text = gt_logs.read_text(log)
    print(f"log: {log.name} ({len(text.splitlines())} lines)")
    print("machine select seen:", gt_logs.MACHINE_SELECT_MARK in text)
    placed = gt_logs.PLAYER_PLACED.findall(text)
    print("battle unit:", placed[-1] if placed else "none")
    print("crashes in this run:", len(gt_logs.run_crashes()))
    print("mode:", gt_mode.current_mode())
    for slot, (name, task) in sorted(gt_logs.unit_tasks().items()):
        print(f"slot {slot}: {name} task {task:#x}")


def cmd_up(args: argparse.Namespace) -> None:
    print_lines(gt_session.boot(card=args.card, mode_select=args.mode_select))


def cmd_down(args: argparse.Namespace) -> None:
    names = [GAME_EXE, CLIENT_LAUNCHER] + ([LM_EXE, LM_LAUNCHER] if args.all else [])
    print("stopped:", gt_session.kill(*names) or "nothing")


def cmd_battle(args: argparse.Namespace) -> None:
    if args.restart:
        print_lines(gt_session.boot())
    expect_stage = args.expect_stage
    if expect_stage is None and args.stage == gt_session.STAGE_GVS_TUTORIAL:
        expect_stage = gt_session.STAGE_GVS_TUTORIAL_NAME
    plan = gt_session.BattlePlan(ring=args.ring, burst=args.burst, stage=args.stage, settings=args.settings,
                                 expect_unit=args.expect_unit, expect_stage=expect_stage)
    print(gt_session.enter_battle(plan))


def stage_id(value: str) -> str:
    """--stage of auto-battle: a name of gt_session.STAGE_IDS, or a native stage id (decimal or 0x hex)."""
    if value in gt_session.STAGE_IDS:
        return str(gt_session.STAGE_IDS[value])
    try:
        int(value, 0)
    except ValueError as error:
        names = ", ".join(gt_session.STAGE_IDS)
        raise argparse.ArgumentTypeError(f"{value!r} is no stage id and none of: {names}") from error
    return value


# auto-battle options -> the hook DLL's [training] Auto* keys.
AUTO_OPTIONS = {
    "unit": "AutoUnitId", "burst": "AutoBurstId", "stage": "AutoStageId", "cpu_unit": "AutoCpuUnitId",
    "cpu_burst": "AutoCpuBurstId", "cpu_level": "AutoCpuLevel", "guard": "AutoGuard", "ex_gauge": "AutoExGauge",
    "damage": "AutoDamageDisplay", "guide": "AutoCommandGuide",
}


def cmd_auto_battle(args: argparse.Namespace) -> None:
    keys = {key: str(getattr(args, option)) for option, key in AUTO_OPTIONS.items() if getattr(args, option) is not None}
    expect_unit = args.unit if args.expect_unit is None else args.expect_unit
    print_lines(gt_session.auto_battle(keys, expect_unit, args.expect_stage))


def cmd_reload(args: argparse.Namespace) -> None:
    require_battle(False)
    settings = gt_session.EX_GAUGE_FULL if args.ex_full else args.settings
    if args.ex_full and args.settings:
        raise SystemExit("--ex-full and --settings both edit the page; give one")
    print(gt_session.reload_battle(settings))


def cmd_end_training(_: argparse.Namespace) -> None:
    require_battle(False)
    print(gt_session.end_training())


def cmd_press(args: argparse.Namespace) -> None:
    require_battle(args.menu)
    cursor = gt_logs.LogCursor()
    RemoteInput(connect()).play(args.keys, hold_ms=args.hold)
    report_events(cursor, args.grep)


def is_background() -> bool:
    return gt_mode.current_mode() == gt_mode.BACKGROUND


def cmd_shot(args: argparse.Namespace) -> None:
    memory = connect()
    with gt_window.frame_source(gt_window.game_window(memory.pid), is_background()) as grab:
        image = grab()
    path = shot_path(args.out)
    print("saved", path, gt_window.save_sheet([image], path, args.tile))


def cmd_burst(args: argparse.Namespace) -> None:
    """Press keys, grab a burst of frames into one contact sheet, report the log."""
    require_battle(args.menu or not args.keys)
    memory = connect()
    cursor = gt_logs.LogCursor()
    remote = RemoteInput(memory)
    with gt_window.frame_source(gt_window.game_window(memory.pid), is_background()) as grab:
        if args.keys and args.concurrent:
            with ThreadPoolExecutor(max_workers=1) as executor:
                input_run = executor.submit(remote.play, args.keys, hold_ms=args.hold)
                shots = gt_window.grab_burst(grab, args.frames, args.gap)
                input_run.result()
        elif args.keys:
            remote.play(args.keys, hold_ms=args.hold)
            shots = gt_window.grab_burst(grab, args.frames, args.gap)
        else:
            shots = gt_window.grab_burst(grab, args.frames, args.gap)
    path = shot_path(args.out)
    print("saved", path, gt_window.save_sheet(shots, path, args.tile))
    report_events(cursor, args.grep)


def sweep_move(memory: GameMemory, remote: RemoteInput, name: str, keys: str, args: argparse.Namespace) -> bool:
    """One move: contact sheet plus events. False when the game died on it."""
    cursor = gt_logs.LogCursor()
    path = SHOTS / "sweep" / f"{name}.jpg"
    try:
        with gt_window.frame_source(gt_window.game_window(memory.pid), is_background()) as grab:
            remote.play(keys, hold_ms=args.hold)
            shots = gt_window.grab_burst(grab, args.frames, args.gap)
        gt_window.save_sheet(shots, path, args.tile)
    except (TimeoutError, OSError):
        if find_pid() is not None:
            raise
    time.sleep(args.settle)
    alive = find_pid() is not None
    print(f"{name:22} {keys:40} {'ok' if alive else 'GAME DIED'} {path.name}")
    print_lines("    " + line for line in gt_logs.events(cursor.new_lines(), args.grep))
    return alive


def cmd_sweep(args: argparse.Namespace) -> None:
    """Run the standard moves in order; stop at the first one that kills the game."""
    require_battle(False)
    moves = gt_moves.STANDARD_MOVES
    names = args.only.split(",") if args.only else list(moves)
    unknown = [name for name in names if name not in moves]
    if unknown:
        raise SystemExit(f"unknown moves {unknown}; known: {list(moves)}")
    memory = connect()
    remote = RemoteInput(memory)
    for name in names:
        if not sweep_move(memory, remote, name, moves[name], args):
            print("crash of this move, newest last:")
            print_lines(gt_logs.fault_log(2))
            raise SystemExit(1)
    print("sweep finished, game running")


def follow_tasks(memory: GameMemory, cursor: gt_logs.LogCursor, seconds: float, sample_ms: int) -> int:
    tasks: dict[int, tuple[str, str]] = {}
    last: dict[int, tuple[float, ...]] = {}
    started = time.perf_counter()
    while time.perf_counter() - started < seconds:
        for line in cursor.new_lines():
            if match := TRACE_TASK.search(line):
                tasks[int(match[4], 16)] = (match[1] or match[2], match[3])
        for task, (name, row) in tasks.items():
            raw = memory.read(task + TASK_FORWARD_OFFSET, 32)
            if raw is None:
                continue
            forward_x, forward_y, forward_z, _, *position = struct.unpack("<8f", raw)
            place = tuple(round(value, 1) for value in position[:3])
            # Yaw as the game measures it: atan2(forward x, forward z), degrees; pitch of the forward row above level.
            yaw = round(math.degrees(math.atan2(forward_x, forward_z)))
            pitch = round(math.degrees(math.atan2(forward_y, math.hypot(forward_x, forward_z))))
            if last.get(task) != (*place, yaw, pitch):
                last[task] = (*place, yaw, pitch)
                print(f"{time.perf_counter() - started:5.2f}s {name:40} {row} {task:#x} pos {place} yaw {yaw} "
                      f"pitch {pitch}")
        time.sleep(sample_ms / 1000)
    return len(tasks)


def cmd_trace(args: argparse.Namespace) -> None:
    """Press keys, then print the position of every hook task the log reports while it changes."""
    require_battle(args.menu)
    memory = connect()
    cursor = gt_logs.LogCursor()
    RemoteInput(memory).play(args.keys, hold_ms=args.hold)
    print("tasks followed:", follow_tasks(memory, cursor, args.seconds, args.sample))
    print("game:", game_alive())


def read_qword(memory: GameMemory, address: int) -> int:
    raw = memory.read(address, 8)
    if raw is None or len(raw) != 8:
        raise SystemExit(f"cannot read the game's memory at {address:#x}")
    return struct.unpack("<Q", raw)[0]


def unit_task(memory: GameMemory, slot: int) -> int:
    manager = read_qword(memory, memory.module_base(GAME_EXE) + BATTLE_MANAGER_GLOBAL - IMAGE_BASE)
    depot = read_qword(memory, manager + UNIT_DEPOT_OFFSET)
    task = read_qword(memory, depot + CHARACTER_SLOTS_OFFSET + slot * CHARACTER_SLOT_STRIDE)
    if not task:
        raise SystemExit(f"battle slot {slot} holds no unit")
    return task


def unit_pose(memory: GameMemory, task: int) -> tuple[float, float, float, float]:
    """x, y, z and yaw (degrees, atan2 of forward x, z) of a battle task."""
    forward_x, _, forward_z, _, x, y, z, _ = struct.unpack("<8f", memory.read(task + TASK_FORWARD_OFFSET, 32))
    return x, y, z, math.degrees(math.atan2(forward_x, forward_z))


def pose_line(memory: GameMemory, unit: int, target: int) -> str:
    x0, y0, z0, yaw = unit_pose(memory, unit)
    x1, y1, z1, _ = unit_pose(memory, target)
    flat = math.hypot(x1 - x0, z1 - z0)
    off = (math.degrees(math.atan2(x1 - x0, z1 - z0)) - yaw + 180) % 360 - 180
    return (f"dist {math.hypot(flat, y1 - y0):7.1f} height {y1 - y0:6.1f} facing {yaw:7.1f} "
            f"target off {off:7.1f}")


def cmd_pose(args: argparse.Namespace) -> None:
    """Press keys, then print where a battle unit faces relative to another while it changes."""
    require_battle(args.menu)
    memory = connect()
    unit, target = unit_task(memory, args.slot), unit_task(memory, args.target)
    print(f"slot {args.slot} task {unit:#x}, target slot {args.target} task {target:#x}")
    print("   before", pose_line(memory, unit, target))
    if args.keys:
        RemoteInput(memory).play(args.keys, hold_ms=args.hold)
    started, last = time.perf_counter(), ""
    while time.perf_counter() - started < args.seconds:
        line = pose_line(memory, unit, target)
        if line != last:
            print(f"{time.perf_counter() - started:8.2f}s", line)
            last = line
        time.sleep(args.sample / 1000)
    print("game:", game_alive())


def cmd_log(args: argparse.Namespace) -> None:
    lines = gt_logs.read_text(gt_logs.newest_log()).splitlines()
    print_lines(gt_logs.events(lines[args.skip:], args.grep)[-args.last:])
    print(f"log lines: {len(lines)} (pass --skip {len(lines)} to see only newer ones)")


def cmd_crash(args: argparse.Namespace) -> None:
    print("this run:")
    print_lines(gt_logs.run_crashes())
    print("fault log, newest last:")
    print_lines(gt_logs.fault_log(args.last))
    print("game:", game_alive())


def cmd_peek(args: argparse.Namespace) -> None:
    memory = connect()
    base = int(args.address, 16)
    for spec in args.fields:
        offset_text, _, size_text = spec.partition(":")
        offset, size = int(offset_text, 16), int(size_text or "8")
        raw = memory.read(base + offset, size)
        print(f"+{offset:#x}: " + (raw.hex() if raw else "unreadable"))


def cmd_audio(args: argparse.Namespace) -> None:
    """Peak level of the game's own audio session (Windows audio meter, after every in-game volume),
    optionally while a key script plays."""
    pid = find_pid()
    if pid is None:
        raise SystemExit("the game is not running")
    meter = subprocess.Popen(
        ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(AUDIO_METER),
         "-ProcessId", str(pid), "-Seconds", str(args.seconds)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    started = meter.stdout.readline().strip()
    if started != "measuring":
        meter.wait()
        raise SystemExit(f"audio meter did not start: {started} {meter.stderr.read().strip()}")
    if args.keys:
        RemoteInput(connect()).play(args.keys)
    result, errors = meter.communicate()
    if meter.returncode != 0:
        raise SystemExit(f"audio meter failed: {errors.strip()}")
    print(result.strip())


def cmd_config_set(args: argparse.Namespace) -> None:
    print_lines(gt_deploy.set_config(args.items))


# Named views of `camera`, as AzimuthDeg of the plugin's [follow_camera]: degrees around the unit
# from its facing, 0 = in front of the unit looking at it, 180 = behind it, +90 = its left side
# (the free camera's left key moves along (cos yaw, 0, -sin yaw); AI run 2026-11-06: walking
# forward under +90 carries the unit to the screen's left).
CAMERA_VIEWS = {"front": 0.0, "back": 180.0, "left": 90.0, "right": -90.0}


def cmd_camera(args: argparse.Namespace) -> None:
    """[follow_camera] of the EXVS2-POC plugin: a view fixed around one unit, reloaded live on save."""
    if args.view == "off":
        values = {"Enabled": "false"}
    else:
        missing = [name for name in ("distance", "height", "elevation") if getattr(args, name) is None]
        if missing:
            raise SystemExit(f"camera {args.view}: give --{' --'.join(missing)} (the view has no built-in numbers)")
        azimuth = CAMERA_VIEWS.get(args.view)
        if azimuth is None:
            try:
                azimuth = float(args.view)
            except ValueError:
                raise SystemExit(f"camera view {args.view!r}: one of off, {', '.join(CAMERA_VIEWS)} or degrees") from None
        values = {"Enabled": "true", "UnitSlot": str(args.slot), "AzimuthDeg": f"{azimuth:g}",
                  "ElevationDeg": f"{args.elevation:g}", "Distance": f"{args.distance:g}",
                  "TargetHeight": f"{args.height:g}", "FovDeg": f"{args.fov:g}",
                  "FollowFacing": "false" if args.world else "true"}
    cursor = gt_logs.LogCursor()
    print_lines(gt_deploy.set_section("follow_camera", values))
    # The plugin's config monitor republishes the section and logs what it applied or rejected.
    print(gt_logs.wait_for_regex(cursor, re.compile(r"\[FollowCamera\][^\r\n]*"), 3.0)[0])


def cmd_deploy_packs(args: argparse.Namespace) -> None:
    print_lines(gt_deploy.deploy_packs(Path(args.folder), args.dry_run) or ["game already has these packs"])


def cmd_deploy_plugin(args: argparse.Namespace) -> None:
    print(gt_deploy.deploy_plugin(Path(args.dll)))


def cmd_mode(args: argparse.Namespace) -> None:
    """Show or switch the mode; a running game follows at once."""
    pid = find_pid()
    if args.mode == gt_mode.FOREGROUND and pid is not None:
        gt_mode.enter_foreground(gt_window.game_window(pid))
    elif args.mode == gt_mode.BACKGROUND:
        gt_mode.enter_background(gt_window.process_windows(gt_session.game_pids()))
    elif args.mode:
        gt_mode.store_mode(args.mode)
    print("mode:", gt_mode.current_mode())


def cmd_hotkey(args: argparse.Namespace) -> None:
    cursor = gt_logs.LogCursor()
    gt_mode.press_hotkey(gt_window.game_window(connect().pid), args.name)
    report_events(cursor, r"GamePause|SlowMotion|CameraDebug|BattleGuiHider")


def cmd_lab_setup(args: argparse.Namespace) -> None:
    print_lines(gt_lab.setup(args.clients, args.reset, args.controller, args.render_scale))


def cmd_lab_server(args: argparse.Namespace) -> None:
    if args.action == "run":
        sys.exit(gt_lab.server_run())
    print_lines([gt_lab.server_up()] if args.action == "start" else gt_lab.server_down() or ["HomeHost not running"])


def cmd_lab_up(args: argparse.Namespace) -> None:
    print_lines(gt_lab.up(gt_lab.parse_clients(args.clients), args.card, not args.no_server))


def cmd_lab_down(args: argparse.Namespace) -> None:
    print_lines(gt_lab.down(args.keep_server))


def cmd_lab_status(_: argparse.Namespace) -> None:
    print_lines(gt_lab.status())


def cmd_lab_press(args: argparse.Namespace) -> None:
    print_lines(gt_lab.press(args.client, args.keys, args.hold, args.grep))


def cmd_lab_shot(args: argparse.Namespace) -> None:
    print(gt_lab.shot(args.client, shot_path(args.out), args.tile))


def cmd_lab_log(args: argparse.Namespace) -> None:
    print_lines(gt_lab.log_lines(args.client, args.last, args.grep))


def cmd_lab_walk(args: argparse.Namespace) -> None:
    gt_walks.run(args.walk, gt_lab.parse_clients(args.clients) if args.clients else None)


def cmd_ida(_: argparse.Namespace) -> None:
    print_lines(gt_ida.bring_up())


def add_key_options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--hold", type=int, default=120, help="default hold of a key step, ms")
    parser.add_argument("--menu", action="store_true", help="allow this outside a battle")
    parser.add_argument("--grep", help="extra regex of log lines to report")


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)

    def command(name: str, handler, help_text: str) -> argparse.ArgumentParser:
        sub = commands.add_parser(name, help=help_text)
        sub.set_defaults(handler=handler)
        return sub

    command("status", cmd_status, "processes, current log, battle unit, crash count")
    up = command("up", cmd_up, "start the LM if needed, restart the client, pick training, wait for machine select")
    up.add_argument("--card", action="store_true", help="enter with the card reader key (card.ini) instead of as a guest")
    up.add_argument("--mode-select", action="store_true",
                    help="stop on the mode select once it takes input (for menu and page tests)")
    command("down", cmd_down, "stop the client").add_argument("--all", action="store_true", help="also stop the LM")

    battle = command("battle", cmd_battle, "walk from machine select into a training battle")
    battle.add_argument("--restart", action="store_true", help="run `up` first")
    battle.add_argument("--ring", default="", help="key script on the unit ring, e.g. left,left,down")
    battle.add_argument("--burst", default="", help="key script on the burst screen")
    battle.add_argument("--stage", default=gt_session.STAGE_GVS_TUTORIAL,
                        help="key script on the stage grid Training Setting's STAGE box opens on Side 7 (default: to "
                             "GVS tutorial; empty: stay on Side 7)")
    battle.add_argument("--settings", default="",
                        help="key script on Training Setting, from the PLAYER card (from the STAGE box after --stage)")
    battle.add_argument("--expect-unit", type=int, help="stop with an error if the battle runs another unit id")
    battle.add_argument("--expect-stage",
                        help="stop with an error if the stage walk sets another stage (log name); the default --stage checks GVSチュートリアル")

    auto = command("auto-battle", cmd_auto_battle,
                   "restart the client and let the hook DLL walk itself into a training battle with these settings "
                   "([training] AutoStartBattle + Auto* keys; no key presses)")
    auto.add_argument("--unit", type=int, help="the player's machine (unit id); left out: the machine grid's first")
    auto.add_argument("--burst", type=int, choices=range(5), help="its burst: 0 F, 1 S, 2 C, 3 V, 4 R (default F)")
    auto.add_argument("--stage", type=stage_id,
                      help=f"stage id (decimal or 0x hex) or one of {', '.join(gt_session.STAGE_IDS)}")
    auto.add_argument("--cpu-unit", type=int, help="CPU 3 (the training menu's CPU): its machine")
    auto.add_argument("--cpu-burst", type=int, choices=range(5), help="CPU 3's burst (default F)")
    auto.add_argument("--cpu-level", type=int, choices=range(8),
                      help="CPU 3's level: 0 STOP, 1 EASY, 2 NORMAL, 3 HARD, 4 EXTREME, 5 WALK, 6 AVOID, 7 RECOVER")
    auto.add_argument("--guard", type=int, choices=(0, 1), help="CPU auto guard 0 OFF / 1 ON")
    auto.add_argument("--ex-gauge", type=int, choices=range(5), help="EX burst gauge row: the value's index")
    auto.add_argument("--damage", type=int, choices=(0, 1), help="damage display 0 OFF / 1 ON")
    auto.add_argument("--guide", type=int, choices=(0, 1), help="command guide 0 OFF / 1 ON")
    auto.add_argument("--expect-unit", type=int, help="stop with an error if the battle runs another unit (default --unit)")
    auto.add_argument("--expect-stage", help="stop with an error if the battle's stage has another name (log name)")

    reload = command("reload", cmd_reload, "rebuild the running battle, which re-reads the packs; no client restart")
    reload.add_argument("--settings", default="", help="key script on the pause Training Setting, from the 1P unit row")
    reload.add_argument("--ex-full", action="store_true",
                        help="set the EX burst gauge to 100 %% (from 0 %%; the page keeps the value across reloads)")

    command("end-training", cmd_end_training, "end the running training battle and wait for the play-over line")

    press = command("press", cmd_press, "press a key script, report the log")
    press.add_argument("keys", help="`a+b` together, `,` next step, `key:300` hold, `wait:500` pause")
    add_key_options(press)

    shot = command("shot", cmd_shot, "one screenshot")
    shot.add_argument("--out")
    shot.add_argument("--tile", type=int, default=LARGE_TILE)

    burst = command("burst", cmd_burst, "press keys, contact sheet of frames, report the log")
    burst.add_argument("--keys", default="")
    burst.add_argument("--concurrent", action="store_true", help="capture while the key script is running")
    burst.add_argument("--frames", type=int, default=6)
    burst.add_argument("--gap", type=int, default=300, help="ms between frames (one grab takes about 100 ms)")
    burst.add_argument("--tile", type=int, default=DEFAULT_TILE)
    burst.add_argument("--out")
    add_key_options(burst)

    sweep = command("sweep", cmd_sweep, "run the standard moves, one contact sheet each, stop at a crash")
    sweep.add_argument("--only", help="comma-joined move names")
    sweep.add_argument("--frames", type=int, default=6)
    sweep.add_argument("--gap", type=int, default=260)
    sweep.add_argument("--tile", type=int, default=DEFAULT_TILE)
    sweep.add_argument("--settle", type=float, default=2.5, help="seconds after each move, for recovery")
    add_key_options(sweep)

    trace = command("trace", cmd_trace, "press keys, print positions of the hook tasks in the log")
    trace.add_argument("keys")
    trace.add_argument("--seconds", type=float, default=5.0)
    trace.add_argument("--sample", type=int, default=200, help="ms between samples")
    add_key_options(trace)

    pose = command("pose", cmd_pose, "press keys, print a battle unit's distance and facing to another unit")
    pose.add_argument("keys", nargs="?", default="")
    pose.add_argument("--slot", type=int, default=0, help="battle slot of the unit (0 = 1P in training)")
    pose.add_argument("--target", type=int, default=1, help="battle slot it is measured against")
    pose.add_argument("--seconds", type=float, default=2.0, help="sampling time after the keys")
    pose.add_argument("--sample", type=int, default=100, help="ms between samples")
    add_key_options(pose)

    log = command("log", cmd_log, "event lines of the current run")
    log.add_argument("--last", type=int, default=30)
    log.add_argument("--skip", type=int, default=0, help="ignore this many first lines")
    log.add_argument("--grep", help="extra regex of log lines to report")

    command("crash", cmd_crash, "access violations as IDA addresses").add_argument("--last", type=int, default=3)

    peek = command("peek", cmd_peek, "read fields of a live object")
    peek.add_argument("address", help="hex address")
    peek.add_argument("fields", nargs="+", help="hex offset[:size], e.g. 4C0:16")

    audio = command("audio", cmd_audio, "peak level of the game's audio session, optionally while keys play")
    audio.add_argument("--seconds", type=float, default=5.0, help="how long to sample (longer than --keys)")
    audio.add_argument("--keys", default="", help="key script played once sampling started")

    config = command("config-set", cmd_config_set, "set config.ini keys directly (the user's file is backed up once)")
    config.add_argument("items", nargs="+", help="section.key=value")

    camera = command("camera", cmd_camera, "plugin follow camera around a unit: off, front, back, left, right "
                                           "or an azimuth in degrees (live, no focus, input untouched)")
    camera.add_argument("view", help="off | front | back | left | right | degrees from the unit's facing (0 = front)")
    camera.add_argument("--distance", type=float, help="camera to look-at point, world units")
    camera.add_argument("--height", type=float, help="look-at point above the unit's position")
    camera.add_argument("--elevation", type=float, help="camera height angle in degrees (-89..89)")
    camera.add_argument("--fov", type=float, default=0.0, help="vertical FOV 10..120, 0 = the game's (default)")
    camera.add_argument("--slot", type=int, default=0, help="character depot slot (0 = 1P in training, the trace's slot 0)")
    camera.add_argument("--world", action="store_true", help="azimuth from world +Z instead of the unit's facing")

    packs = command("deploy-packs", cmd_deploy_packs, "copy changed packs into mod as plain .fhm2d, with backup")
    packs.add_argument("folder")
    packs.add_argument("--dry-run", action="store_true")

    command("deploy-plugin", cmd_deploy_plugin, "copy a plugin build next to the game, with backup").add_argument("dll")
    command("ida", cmd_ida, "start the IDA broker, open the OB database, connect the plugin")

    # Local multi-client lab (gt_lab.py, references/lab.md): lab clients p1..p4 + the local HomeHost server.
    lab_setup = command("lab-setup", cmd_lab_setup, "write the lab instance folders from the user's config.ini")
    lab_setup.add_argument("--clients", type=int, default=gt_lab.MAX_CLIENTS, help="how many (1..4)")
    lab_setup.add_argument("--reset", action="store_true", help="delete the folders first (new cards, empty saves)")
    lab_setup.add_argument("--controller", type=int, help="the one lab client that reads the controllers")
    lab_setup.add_argument("--render-scale", type=int, choices=range(25, 101), default=gt_lab.DEFAULT_RENDER_SCALE,
                           metavar="25..100", help="3D render size in percent (UI stays 1080p); 100 = full quality")
    command("lab-server", cmd_lab_server,
            "start or stop the local HomeHost server (`run` = in this console, newest build)").add_argument(
        "action", choices=["start", "stop", "run"])
    lab_up = command("lab-up", cmd_lab_up, "start HomeHost and lab clients, press each to the mode select")
    lab_up.add_argument("--clients", default="2", help="`4` = p1..p4, `1,3` = p1 and p3")
    lab_up.add_argument("--card", action="store_true", help="enter with each client's card.ini instead of as guests")
    lab_up.add_argument("--no-server", action="store_true",
                        help="leave HomeHost stopped (LAN play without a game server)")
    command("lab-down", cmd_lab_down, "stop every lab client and HomeHost").add_argument(
        "--keep-server", action="store_true")
    command("lab-status", cmd_lab_status, "lab clients, their logs, HomeHost")
    lab_press = command("lab-press", cmd_lab_press, "press a key script on one lab client, report its log")
    lab_press.add_argument("client", type=int)
    lab_press.add_argument("keys")
    lab_press.add_argument("--hold", type=int, default=120, help="default hold of a key step, ms")
    lab_press.add_argument("--grep", help="extra regex of log lines to report")
    lab_shot = command("lab-shot", cmd_lab_shot, "one screenshot of one lab client")
    lab_shot.add_argument("client", type=int)
    lab_shot.add_argument("--out")
    lab_shot.add_argument("--tile", type=int, default=LARGE_TILE)
    lab_log = command("lab-log", cmd_lab_log, "event lines of one lab client's run")
    lab_log.add_argument("client", type=int)
    lab_log.add_argument("--last", type=int, default=30)
    lab_log.add_argument("--grep", help="extra regex of log lines to report")
    lab_walk = command("lab-walk", cmd_lab_walk, "run a scripted home flow on lab clients that sit on HOME")
    lab_walk.add_argument("walk", choices=sorted(gt_walks.WALKS))
    lab_walk.add_argument("--clients", help="the lab clients to use, in the walk's order (default p1..pN)")

    mode = command("mode", cmd_mode, "show or switch background / foreground operation")
    mode.add_argument("mode", nargs="?", choices=[gt_mode.BACKGROUND, gt_mode.FOREGROUND])
    hotkey = command("hotkey", cmd_hotkey, "foreground only: press a debug hotkey on the keyboard")
    hotkey.add_argument("name", choices=sorted(gt_mode.HOTKEYS))
    return parser


def main() -> None:
    args = build_parser().parse_args()
    args.handler(args)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    main()
