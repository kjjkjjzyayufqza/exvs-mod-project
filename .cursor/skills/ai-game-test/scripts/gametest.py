"""AI-driven in-game testing of EXVS2 Over Boost: one command per test step.

Every command prints what happened and stops with an error on anything unexpected. Workflow, screen
map and traps: ../SKILL.md. Run `python gametest.py <command> --help` for a command's options.
"""
from __future__ import annotations

import argparse
import math
import re
import struct
import sys
import time
from collections.abc import Iterable
from pathlib import Path

import gt_deploy
import gt_ida
import gt_logs
import gt_mode
import gt_moves
import gt_session
import gt_window
from gt_paths import CLIENT_LAUNCHER, GAME_EXE, LM_EXE, LM_LAUNCHER, SHOTS
from gt_remote import GameMemory, RemoteInput, connect, find_pid

DEFAULT_TILE = 480
LARGE_TILE = 960
# Task fields shared by every battle object: forward and position vec4.
TASK_FORWARD_OFFSET = 0x4B0
TASK_POSITION_OFFSET = 0x4C0
TRACE_TASK = re.compile(r"CUnitManipulator(\w+?) fill: row (0x[0-9A-F]+) task=([0-9A-F]+)")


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


def cmd_up(_: argparse.Namespace) -> None:
    print_lines(gt_session.boot())


def cmd_down(args: argparse.Namespace) -> None:
    names = [GAME_EXE, CLIENT_LAUNCHER] + ([LM_EXE, LM_LAUNCHER] if args.all else [])
    print("stopped:", gt_session.kill(*names) or "nothing")


def cmd_battle(args: argparse.Namespace) -> None:
    if args.restart:
        print_lines(gt_session.boot())
    plan = gt_session.BattlePlan(ring=args.ring, burst=args.burst, stage=args.stage, settings=args.settings,
                                 expect_unit=args.expect_unit)
    print(gt_session.enter_battle(plan))


def cmd_reload(args: argparse.Namespace) -> None:
    require_battle(False)
    settings = gt_session.EX_GAUGE_FULL if args.ex_full else args.settings
    if args.ex_full and args.settings:
        raise SystemExit("--ex-full and --settings both edit the page; give one")
    print(gt_session.reload_battle(settings))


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
        if args.keys:
            remote.play(args.keys, hold_ms=args.hold)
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
                tasks[int(match[3], 16)] = (match[1], match[2])
        for task, (name, row) in tasks.items():
            raw = memory.read(task + TASK_FORWARD_OFFSET, 32)
            if raw is None:
                continue
            forward_x, _, forward_z, _, *position = struct.unpack("<8f", raw)
            place = tuple(round(value, 1) for value in position[:3])
            # Yaw as the game measures it: atan2(forward x, forward z), degrees.
            yaw = round(math.degrees(math.atan2(forward_x, forward_z)))
            if last.get(task) != (*place, yaw):
                last[task] = (*place, yaw)
                print(f"{time.perf_counter() - started:5.2f}s {name:40} {row} {task:#x} pos {place} yaw {yaw}")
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


def cmd_config_set(args: argparse.Namespace) -> None:
    print_lines(gt_deploy.set_config(args.items))


def cmd_config_restore(_: argparse.Namespace) -> None:
    print(gt_deploy.restore_config())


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
    command("up", cmd_up, "start the LM if needed, restart the client, wait for machine select")
    command("down", cmd_down, "stop the client").add_argument("--all", action="store_true", help="also stop the LM")

    battle = command("battle", cmd_battle, "walk from machine select into a training battle")
    battle.add_argument("--restart", action="store_true", help="run `up` first")
    battle.add_argument("--ring", default="", help="key script on the unit ring, e.g. left,left,down")
    battle.add_argument("--burst", default="", help="key script on the burst screen")
    battle.add_argument("--stage", default=gt_session.STAGE_GVS_TUTORIAL,
                        help="key script on the stage grid, which opens on Side 7 (default: to GVS tutorial)")
    battle.add_argument("--settings", default="", help="key script on Training Setting, from the CPU machine row")
    battle.add_argument("--expect-unit", type=int, help="stop with an error if the battle runs another unit id")

    reload = command("reload", cmd_reload, "rebuild the running battle, which re-reads the packs; no client restart")
    reload.add_argument("--settings", default="", help="key script on the pause Training Setting, from the 1P unit row")
    reload.add_argument("--ex-full", action="store_true",
                        help="set the EX burst gauge to 100 %% (from 0 %%; the page keeps the value across reloads)")

    press = command("press", cmd_press, "press a key script, report the log")
    press.add_argument("keys", help="`a+b` together, `,` next step, `key:300` hold, `wait:500` pause")
    add_key_options(press)

    shot = command("shot", cmd_shot, "one screenshot")
    shot.add_argument("--out")
    shot.add_argument("--tile", type=int, default=LARGE_TILE)

    burst = command("burst", cmd_burst, "press keys, contact sheet of frames, report the log")
    burst.add_argument("--keys", default="")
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

    log = command("log", cmd_log, "event lines of the current run")
    log.add_argument("--last", type=int, default=30)
    log.add_argument("--skip", type=int, default=0, help="ignore this many first lines")
    log.add_argument("--grep", help="extra regex of log lines to report")

    command("crash", cmd_crash, "access violations as IDA addresses").add_argument("--last", type=int, default=3)

    peek = command("peek", cmd_peek, "read fields of a live object")
    peek.add_argument("address", help="hex address")
    peek.add_argument("fields", nargs="+", help="hex offset[:size], e.g. 4C0:16")

    config = command("config-set", cmd_config_set, "set config.ini keys, the first call snapshots the file")
    config.add_argument("items", nargs="+", help="section.key=value")
    command("config-restore", cmd_config_restore, "put the snapshotted config.ini back")

    packs = command("deploy-packs", cmd_deploy_packs, "copy changed packs into the game mod folder, with backup")
    packs.add_argument("folder")
    packs.add_argument("--dry-run", action="store_true")

    command("deploy-plugin", cmd_deploy_plugin, "copy a plugin build next to the game, with backup").add_argument("dll")
    command("ida", cmd_ida, "start the IDA broker, open the OB database, connect the plugin")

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
