"""Capture launcher pages with isolated child settings; never presses Play or launches the game."""
from pathlib import Path
import json
import os
import struct
import subprocess
import time
from common import digest, emit, parser, prepare, start_background, write_json


CASES = {
    "play": ["--page=play"],
    "session": ["--page=session"],
    "settings-display": ["--page=settings", "--tab=display"],
    "settings-runtime": ["--page=settings", "--tab=runtime"],
    "settings-advanced": ["--page=settings", "--tab=runtime", "--expand-advanced"],
    "settings-advanced-bottom": ["--page=settings", "--tab=runtime", "--expand-advanced", "--advanced-scroll-bottom"],
    "settings-features": ["--page=settings", "--tab=features"],
    "settings-options": ["--page=settings", "--tab=options"],
    "setup": ["--page=setup"],
    "welcome": ["--page=welcome", "--wizard=0"],
    "logs": ["--page=logs"],
    "verify": ["--page=verify"],
}
DEFAULT_CASES = "play,session,settings-display,settings-runtime,settings-features,setup,welcome,logs"


def png_info(path):
    with path.open("rb") as file:
        header = file.read(33)
    if len(header) < 33 or header[:8] != b"\x89PNG\r\n\x1a\n" or header[12:16] != b"IHDR":
        raise ValueError("Launcher did not produce a valid PNG header.")
    width, height = struct.unpack(">II", header[16:24])
    if not (200 <= width <= 16384 and 100 <= height <= 16384):
        raise ValueError(f"Unexpected screenshot size {width}x{height}.")
    return {"path": str(path), "width": width, "height": height,
            "bytes": path.stat().st_size, "sha256": digest(path)}


def main():
    p = parser(__doc__)
    p.add_argument("--background", action="store_true")
    p.add_argument("--exe", type=Path)
    p.add_argument("--cases", default=DEFAULT_CASES)
    p.add_argument("--case-timeout", type=int, default=45)
    p.add_argument("--language", choices=["en","ru"], default="en")
    args = prepare(p.parse_args(), "qa")
    if not 5 <= args.case_timeout <= 60:
        raise ValueError("Case timeout must be 5–60 seconds.")
    selected = args.cases.split(",")
    if not selected or any(name not in CASES for name in selected) or len(set(selected)) != len(selected):
        raise ValueError("Unknown or repeated screenshot case.")
    if start_background(args):
        return 0
    executable = (args.exe or args.repo / "launcher/target/release/PlayGTAVI.exe").resolve()
    if executable.name.casefold() != "playgtavi.exe" or not executable.is_file():
        raise ValueError("Select the launcher executable named PlayGTAVI.exe.")
    output = args.task_dir / "screenshots" / args.label
    output.mkdir(parents=True, exist_ok=False)
    profiles = args.task_dir / "profiles" / args.label
    profiles.mkdir(parents=True, exist_ok=False)
    report_path = args.task_dir / (args.label + ".json")
    if report_path.exists():
        raise RuntimeError("Use a fresh label; an existing QA report will not be overwritten.")
    report = {"ok": False, "state": "running", "pid": os.getpid(), "executable": str(executable),
              "sha256": digest(executable), "cases": [], "game_launch_requested": False,
              "settings_isolated": True, "native_framebuffer_pngs": True}
    write_json(report_path, report)
    try:
        update_dir = executable.parent / "update"
        update_entries = sorted(p.name for p in update_dir.iterdir()) if update_dir.is_dir() else []
        report["pending_update_check"] = {"path": str(update_dir), "exists": update_dir.exists(), "entries": update_entries}
        write_json(report_path, report)
        if update_dir.exists() and (not update_dir.is_dir() or update_entries):
            raise RuntimeError("Screenshot QA is paused because an update payload exists beside the candidate executable; preserve and review it first.")
        installed = args.game_dir / "PlayGTAVI.exe"
        installed_before = digest(installed) if installed.is_file() else None
        report["installed_launcher_before_sha256"] = installed_before
        write_json(report_path, report)
        for name in selected:
            profile = profiles / name
            settings = profile / "ScarlettPort"
            settings.mkdir(parents=True)
            cache = profile / "cache"
            cache.mkdir()
            config = {"game_path": str(args.game_dir), "cache_dir": str(cache),
                      "auto_menu": False, "auto_update": False, "discord": False,
                      "wizard_done": True, "engine_v2": True, "engine": "world",
                      "runtime_mode": "bundled", "console_s": True, "player_name": "Kayla",
                      "minimize_on_play": True, "tuning": {"overlay": True}}
            config["language"] = args.language
            write_json(settings / "launcher.json", config)
            env = os.environ.copy()
            env["LOCALAPPDATA"] = str(profile)
            env["SCARLETT_RUNTIME_DIR"] = str(args.game_dir / "runtime")
            env["XCL_DATA_ROOT"] = str(profile / "XCL")
            env["SCARLETT_AUTO_INPUT"] = "0"
            env["VICTORY_AUTO_INPUT"] = "0"
            image_path = output / (name + ".png")
            stdout_path = args.task_dir / "logs" / (args.label + "-" + name + "-stdout.log")
            stderr_path = args.task_dir / "logs" / (args.label + "-" + name + "-stderr.log")
            command = [str(executable), "--screenshot=" + str(image_path), *CASES[name]]
            case = {"name": name, "state": "running", "command": command,
                    "stdout": str(stdout_path), "stderr": str(stderr_path), "profile": str(profile)}
            report["cases"].append(case)
            write_json(report_path, report)
            started = time.monotonic()
            with stdout_path.open("xb") as stdout, stderr_path.open("xb") as stderr:
                child = subprocess.Popen(command, cwd=args.game_dir, env=env, stdout=stdout, stderr=stderr)
                case["pid"] = child.pid
                write_json(report_path, report)
                try:
                    code = child.wait(timeout=args.case_timeout)
                except subprocess.TimeoutExpired:
                    child.terminate()  # Only this isolated screenshot instance.
                    child.wait(timeout=10)
                    raise RuntimeError(f"Screenshot case {name} exceeded {args.case_timeout}s.")
            case["exit_code"] = code
            case["elapsed_seconds"] = round(time.monotonic() - started, 3)
            if code != 0:
                raise RuntimeError(f"Screenshot case {name} exited with code {code}.")
            case["png"] = png_info(image_path)
            case["state"] = "passed"
            write_json(report_path, report)
            if (digest(installed) if installed.is_file() else None) != installed_before:
                raise RuntimeError("The game-directory launcher changed during screenshot QA; preserve it and review the change before continuing.")
        if digest(executable) != report["sha256"]:
            raise RuntimeError("The launcher executable changed while screenshot QA was running.")
        report.update(ok=True, state="passed")
    except Exception as exc:
        report.update(state="failed", error=str(exc))
    write_json(report_path, report)
    emit(report)
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        emit({"ok": False, "error": str(exc)})
        raise SystemExit(1)
