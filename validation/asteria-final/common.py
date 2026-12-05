"""Local-only helpers for building and reviewing the Sunward launcher."""
from pathlib import Path
import argparse
import ctypes
import datetime
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys


DEFAULT_REPO = Path(r"C:\Games\GTA6.Xbox.v1.0.2.1\sunward-pc")


def parser(description):
    p = argparse.ArgumentParser(description=description)
    p.add_argument("--repo", type=Path, default=DEFAULT_REPO)
    p.add_argument("--game-dir", type=Path)
    p.add_argument("--task-dir", type=Path, default=Path(__file__).resolve().parent)
    p.add_argument("--label", default=None)
    return p


def prepare(args, prefix):
    if os.name != "nt":
        raise RuntimeError("Run this helper on Windows.")
    args.repo = args.repo.resolve()
    args.game_dir = (args.game_dir or args.repo.parent).resolve()
    args.task_dir = args.task_dir.resolve()
    args.label = args.label or prefix + "-" + datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,80}", args.label):
        raise ValueError("Label must contain only letters, numbers, underscore or hyphen.")
    args.task_dir.mkdir(parents=True, exist_ok=True)
    (args.task_dir / "logs").mkdir(exist_ok=True)
    return args


def write_json(path, value):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(json.dumps(value, ensure_ascii=True, indent=2) + "\n", encoding="utf-8")
    os.replace(temporary, path)


def emit(value):
    print(json.dumps(value, ensure_ascii=True))


def digest(path):
    with Path(path).open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def start_background(args):
    if not args.background:
        return False
    command = [sys.executable, str(Path(sys.argv[0]).resolve())]
    command.extend(arg for arg in sys.argv[1:] if arg != "--background")
    if "--label" not in command:
        command.extend(["--label", args.label])
    log_path = args.task_dir / "logs" / (args.label + "-driver.log")
    with log_path.open("xb") as log:
        child = subprocess.Popen(command, cwd=args.task_dir, stdout=log, stderr=subprocess.STDOUT,
                                 creationflags=subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP)
    emit({"started": True, "pid": child.pid, "label": args.label, "driver_log": str(log_path),
          "report": str(args.task_dir / (args.label + ".json"))})
    return True


def msvc_environment():
    env = {key.upper(): value for key, value in os.environ.items()}
    vs = Path(r"C:\Program Files\Microsoft Visual Studio\2022\Community\Common7\Tools\VsDevCmd.bat")
    if vs.is_file():
        result = subprocess.run(f'call "{vs}" -no_logo -arch=x64 -host_arch=x64 >nul && set',
                                shell=True, capture_output=True, text=True, errors="replace", timeout=45)
        if result.returncode:
            raise RuntimeError("MSVC setup failed: " + result.stderr[-1500:])
        for line in result.stdout.splitlines():
            if "=" in line and not line.startswith("="):
                key, value = line.split("=", 1)
                env[key.upper()] = value
    if not shutil.which("cargo", path=env.get("PATH")):
        raise RuntimeError("Cargo is not available.")
    return env


def run_to_log(command, cwd, env, log_path, timeout=None):
    with Path(log_path).open("xb") as log:
        process = subprocess.Popen(command, cwd=cwd, env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            code = process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            process.terminate()  # Only the specific helper-owned child.
            process.wait(timeout=10)
            raise RuntimeError(f"Timed out: {command[0]}; see {log_path}")
    if code:
        raise RuntimeError(f"Exit {code}: {command[0]}; see {log_path}")


def check_resources(repo, executable, report_path):
    helper = Path(__file__).with_name("verify_launcher_resources.py")
    if not helper.is_file():
        raise RuntimeError("Place verify_launcher_resources.py beside these helpers.")
    result = subprocess.run([sys.executable, str(helper), "--repo", str(repo), "--exe", str(executable),
                             "--output", str(report_path)], capture_output=True, text=True, errors="replace", timeout=30)
    if not report_path.is_file():
        raise RuntimeError("Resource verifier made no report: " + result.stderr[-1500:])
    report = json.loads(report_path.read_text(encoding="utf-8"))
    if result.returncode or not report.get("ok"):
        raise RuntimeError(f"Executable resource verification failed; see {report_path}")
    return report


def running_executable(target):
    """Read-only check for a running copy of the exact deployment target."""
    from ctypes import wintypes
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)

    class Entry(ctypes.Structure):
        _fields_ = [("dwSize", wintypes.DWORD), ("cntUsage", wintypes.DWORD),
                    ("th32ProcessID", wintypes.DWORD), ("th32DefaultHeapID", ctypes.c_size_t),
                    ("th32ModuleID", wintypes.DWORD), ("cntThreads", wintypes.DWORD),
                    ("th32ParentProcessID", wintypes.DWORD), ("pcPriClassBase", wintypes.LONG),
                    ("dwFlags", wintypes.DWORD), ("szExeFile", wintypes.WCHAR * 260)]

    kernel.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
    kernel.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    kernel.Process32FirstW.argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
    kernel.Process32FirstW.restype = wintypes.BOOL
    kernel.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
    kernel.Process32NextW.restype = wintypes.BOOL
    kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.QueryFullProcessImageNameW.argtypes = [wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR, ctypes.POINTER(wintypes.DWORD)]
    kernel.QueryFullProcessImageNameW.restype = wintypes.BOOL
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    kernel.CloseHandle.restype = wintypes.BOOL
    snapshot = kernel.CreateToolhelp32Snapshot(2, 0)
    if snapshot == ctypes.c_void_p(-1).value:
        raise ctypes.WinError(ctypes.get_last_error())
    matches = []
    try:
        entry = Entry()
        entry.dwSize = ctypes.sizeof(entry)
        found = kernel.Process32FirstW(snapshot, ctypes.byref(entry))
        while found:
            if entry.szExeFile.casefold() == target.name.casefold():
                handle = kernel.OpenProcess(0x1000, False, entry.th32ProcessID)
                if not handle:
                    raise RuntimeError(f"Cannot identify running {target.name} PID {entry.th32ProcessID}; deployment paused.")
                try:
                    buffer = ctypes.create_unicode_buffer(32768)
                    length = wintypes.DWORD(len(buffer))
                    if not kernel.QueryFullProcessImageNameW(handle, 0, buffer, ctypes.byref(length)):
                        raise ctypes.WinError(ctypes.get_last_error())
                    if os.path.normcase(buffer.value) == os.path.normcase(str(target)):
                        matches.append(entry.th32ProcessID)
                finally:
                    kernel.CloseHandle(handle)
            found = kernel.Process32NextW(snapshot, ctypes.byref(entry))
    finally:
        kernel.CloseHandle(snapshot)
    return matches
