"""Resolve the existing launcher lock, build/test, then run only isolated native tray checks."""
from pathlib import Path
import difflib
import ctypes
import json
import os
import shutil
import tomllib
from common import check_resources, digest, emit, msvc_environment, parser, prepare, run_to_log, start_background, write_json


NATIVE_TEST = "tray::platform::tests::native_tray_lifecycle_and_hidden_window_wake"
SOURCE_FILES = ["Cargo.toml", "build.rs", "src/main.rs", "src/view.rs", "src/theme.rs", "src/skin.rs",
                "src/tray.rs", "src/play_visibility.rs", "src/play_output.rs", "examples/tray_smoke.rs",
                "../assets/logo.png", "../assets/icon.ico"]


def test_window_gone(report):
    from ctypes import wintypes
    handle, process_id = report.get("window_handle"), report.get("process_id")
    if not isinstance(handle, int) or not handle or not isinstance(process_id, int) or process_id <= 0:
        return False
    user = ctypes.WinDLL("user32", use_last_error=True)
    user.IsWindow.argtypes, user.IsWindow.restype = [wintypes.HWND], wintypes.BOOL
    user.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user.GetWindowThreadProcessId.restype = wintypes.DWORD
    if not user.IsWindow(handle):
        return True
    owner = wintypes.DWORD()
    if not user.GetWindowThreadProcessId(handle, ctypes.byref(owner)):
        raise ctypes.WinError(ctypes.get_last_error())
    return owner.value != process_id


def source_hashes(launcher):
    return {name: digest(launcher / name) for name in SOURCE_FILES}


def inspect_lock_change(before, after):
    a, b = tomllib.loads(before.decode()), tomllib.loads(after.decode())
    key = lambda item: (item["name"], item["version"], item.get("source", ""))
    old = {key(item): item for item in a["package"]}
    new = {key(item): item for item in b["package"]}
    if set(old) != set(new):
        raise RuntimeError("Metadata added, removed or changed a package version; inspect the saved lock diff.")
    if {k: v for k, v in a.items() if k != "package"} != {k: v for k, v in b.items() if k != "package"}:
        raise RuntimeError("Metadata changed the lockfile format; inspect the saved lock diff.")
    added = set()
    for identity, previous in old.items():
        current = new[identity]
        if identity[0] != "scarlettport-launcher":
            if current != previous:
                raise RuntimeError(f"Metadata changed package {identity[0]} {identity[1]}; inspect the saved lock diff.")
            continue
        if {k: v for k, v in previous.items() if k != "dependencies"} != {k: v for k, v in current.items() if k != "dependencies"}:
            raise RuntimeError("Metadata changed launcher package identity.")
        old_deps, new_deps = set(previous.get("dependencies", [])), set(current.get("dependencies", []))
        added = new_deps - old_deps
        if old_deps - new_deps or added - {"raw-window-handle", "raw-window-handle 0.6.2"}:
            raise RuntimeError("Metadata changed dependencies other than the direct raw-window-handle entry.")
        if not new_deps.intersection({"raw-window-handle", "raw-window-handle 0.6.2"}):
            raise RuntimeError("The launcher's direct raw-window-handle dependency is missing.")
    if not any(name == "raw-window-handle" and version == "0.6.2" for name, version, _ in new):
        raise RuntimeError("The expected existing raw-window-handle 0.6.2 package is missing.")
    return {"package_versions_changed": False, "added_direct_dependencies": sorted(added), "changed": before != after}


def main():
    p = parser(__doc__)
    p.add_argument("--background", action="store_true")
    p.add_argument("--toolchain", default="1.98.1")
    args = prepare(p.parse_args(), "tray-validation")
    if start_background(args):
        return 0
    report_path = args.task_dir / (args.label + ".json")
    if report_path.exists():
        raise RuntimeError("Use a fresh label; reports will not be overwritten.")
    launcher = args.repo / "launcher"
    installed = args.game_dir / "PlayGTAVI.exe"
    candidate = launcher / "target/release/PlayGTAVI.exe"
    installed_before = digest(installed) if installed.is_file() else None
    report = {"ok": False, "state": "running", "pid": os.getpid(), "stages": [],
              "game_launched": False, "installed_launcher_before_sha256": installed_before,
              "source_sha256_before": source_hashes(launcher)}
    write_json(report_path, report)

    def stage(name, command, env, timeout=None):
        log_path = args.task_dir / "logs" / (args.label + "-" + name + ".log")
        entry = {"name": name, "state": "running", "log": str(log_path)}
        report["stages"].append(entry)
        write_json(report_path, report)
        try:
            run_to_log(command, launcher, env, log_path, timeout=timeout)
        except Exception as exc:
            entry.update(state="failed", error=str(exc))
            write_json(report_path, report)
            raise
        entry["state"] = "passed"
        write_json(report_path, report)

    try:
        if candidate.is_file() and installed.is_file() and os.path.samefile(candidate, installed):
            raise RuntimeError("Installed launcher and build output are hardlinks to the same file; preserve and separate them before building.")
        env = msvc_environment()
        env["CARGO_BUILD_JOBS"] = "4"
        env["CARGO_NET_OFFLINE"] = "true"
        cargo = shutil.which("cargo", path=env.get("PATH"))
        prefix = [cargo, "+" + args.toolchain]
        locked = ["--release", "--locked", "--offline"]
        lock = launcher / "Cargo.lock"
        before = lock.read_bytes()
        backup = args.task_dir / (args.label + "-Cargo.lock.before")
        with backup.open("xb") as file:
            file.write(before)
        report["lock_before_sha256"] = digest(backup)
        stage("metadata", [*prefix, "metadata", "--offline", "--format-version", "1"], env)
        after = lock.read_bytes()
        diff_path = args.task_dir / (args.label + "-Cargo.lock.diff")
        diff = "".join(difflib.unified_diff(before.decode().splitlines(keepends=True), after.decode().splitlines(keepends=True),
                                         fromfile="Cargo.lock.before", tofile="Cargo.lock.after"))
        with diff_path.open("x", encoding="utf-8") as file:
            file.write(diff)
        report["lock_diff"] = str(diff_path)
        report["lock_after_sha256"] = digest(lock)
        report["lock_resolution"] = inspect_lock_change(before, after)
        write_json(report_path, report)
        stage("build", [*prefix, "build", *locked], env)
        stage("test", [*prefix, "test", *locked], env)
        resource_report = args.task_dir / (args.label + "-resources.json")
        check_resources(args.repo, candidate, resource_report)
        report.update(executable=str(candidate), sha256=digest(candidate), bytes=candidate.stat().st_size,
                      resources_report=str(resource_report))
        write_json(report_path, report)
        stage("native-test", [*prefix, "test", *locked, "--bin", "ScarlettPort", NATIVE_TEST,
                              "--", "--ignored", "--nocapture", "--test-threads=1"], env, timeout=45)
        stage("example-build", [*prefix, "build", *locked, "--example", "tray_smoke"], env)
        example = launcher / "target/release/examples/tray_smoke.exe"
        smoke_report = args.task_dir / (args.label + "-eframe-smoke.json")
        report["eframe_smoke_report"] = str(smoke_report)
        try:
            stage("example-run", [str(example), "--report=" + str(smoke_report)], env, timeout=12)
        finally:
            if smoke_report.is_file():
                report["eframe_smoke"] = json.loads(smoke_report.read_text(encoding="utf-8"))
                report["test_window_gone_after_process_exit"] = test_window_gone(report["eframe_smoke"])
        if not report.get("eframe_smoke", {}).get("ok"):
            raise RuntimeError("The eframe tray integration check did not pass; inspect its JSON and log.")
        if not report.get("test_window_gone_after_process_exit"):
            raise RuntimeError("The test HWND is still owned by the exited harness process.")
        report.update(ok=True, state="passed")
    except Exception as exc:
        report.update(state="failed", error=str(exc))
    installed_after = digest(installed) if installed.is_file() else None
    report["installed_launcher_after_sha256"] = installed_after
    report["installed_launcher_unchanged"] = installed_after == installed_before
    report["source_sha256_after"] = source_hashes(launcher)
    report["source_unchanged"] = report["source_sha256_after"] == report["source_sha256_before"]
    if not report["installed_launcher_unchanged"] or not report["source_unchanged"]:
        report.update(ok=False, state="failed", error="The installed launcher or input source changed during validation; review the report before continuing.")
    write_json(report_path, report)
    emit(report)
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        emit({"ok": False, "error": str(exc)})
        raise SystemExit(1)
