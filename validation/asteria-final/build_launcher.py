"""Build/test only the launcher; never builds or launches the game runtime."""
from pathlib import Path
import json
import os
import shutil
import sys
from common import check_resources, digest, emit, msvc_environment, parser, prepare, run_to_log, start_background, write_json
from validate_tray import source_hashes


def main():
    p = parser(__doc__)
    p.add_argument("--background", action="store_true")
    p.add_argument("--online", action="store_true", help="Allow Cargo to fetch a missing locked dependency")
    p.add_argument("--toolchain", default="1.98.1")
    args = prepare(p.parse_args(), "build")
    if start_background(args):
        return 0
    report_path = args.task_dir / (args.label + ".json")
    if report_path.exists():
        raise RuntimeError("Use a fresh label; an existing report will not be overwritten.")
    launcher = args.repo / "launcher"
    installed = args.game_dir / "PlayGTAVI.exe"
    executable = launcher / "target/release/PlayGTAVI.exe"
    installed_before = digest(installed) if installed.is_file() else None
    report = {"ok": False, "state": "running", "pid": os.getpid(), "stages": [],
              "game_launched": False, "installed_launcher_before_sha256": installed_before,
              "source_sha256_before": source_hashes(launcher), "lock_before_sha256": digest(launcher / "Cargo.lock")}
    write_json(report_path, report)
    try:
        if executable.is_file() and installed.is_file() and executable.samefile(installed):
            raise RuntimeError("Installed launcher and build output are the same file; preserve and separate them before building.")
        env = msvc_environment()
        env["CARGO_BUILD_JOBS"] = "4"
        env["CARGO_NET_OFFLINE"] = "false" if args.online else "true"
        cargo = shutil.which("cargo", path=env.get("PATH"))
        shared = ["--release", "--locked"] + ([] if args.online else ["--offline"])
        for operation in ["build", "test"]:
            log = args.task_dir / "logs" / (args.label + "-" + operation + ".log")
            stage = {"name": operation, "state": "running", "log": str(log)}
            report["stages"].append(stage)
            write_json(report_path, report)
            run_to_log([cargo, "+" + args.toolchain, operation, *shared], args.repo / "launcher", env, log)
            stage["state"] = "passed"
            write_json(report_path, report)
        resources_path = args.task_dir / (args.label + "-resources.json")
        check_resources(args.repo, executable, resources_path)
        report.update(ok=True, state="passed", executable=str(executable), sha256=digest(executable),
                      bytes=executable.stat().st_size, resources_report=str(resources_path))
    except Exception as exc:
        report.update(state="failed", error=str(exc))
    report["source_sha256_after"] = source_hashes(launcher)
    report["lock_after_sha256"] = digest(launcher / "Cargo.lock")
    report["installed_launcher_after_sha256"] = digest(installed) if installed.is_file() else None
    report["source_unchanged"] = report["source_sha256_before"] == report["source_sha256_after"]
    report["installed_launcher_unchanged"] = installed_before == report["installed_launcher_after_sha256"]
    report["lock_unchanged"] = report["lock_before_sha256"] == report["lock_after_sha256"]
    if not all(report[key] for key in ["source_unchanged", "installed_launcher_unchanged", "lock_unchanged"]):
        report.update(ok=False, state="failed", error="Input sources, lockfile or installed launcher changed during the build.")
    write_json(report_path, report)
    emit(report)
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        emit({"ok": False, "error": str(exc)})
        raise SystemExit(1)
