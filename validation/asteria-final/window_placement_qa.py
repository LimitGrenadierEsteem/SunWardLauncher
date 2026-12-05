"""Verify actual Win32 window position on a fresh isolated launcher screenshot run."""
import ctypes as c
from ctypes import wintypes as w
import os
from pathlib import Path
import subprocess
import time
from common import parser, prepare, emit, write_json

class MonitorInfo(c.Structure):
    _fields_ = [("cbSize", w.DWORD), ("rcMonitor", w.RECT), ("rcWork", w.RECT), ("dwFlags", w.DWORD)]

def main():
    args = prepare(parser(__doc__).parse_args(), "window-placement")
    exe = args.repo / "launcher/target/release/PlayGTAVI.exe"
    profile = args.task_dir / "profiles" / args.label
    (profile / "ScarlettPort").mkdir(parents=True, exist_ok=False)
    (profile / "cache").mkdir()
    write_json(profile / "ScarlettPort/launcher.json", {
        "game_path": str(args.game_dir), "cache_dir": str(profile / "cache"),
        "wizard_done": True, "auto_update": False, "discord": False,
        "auto_menu": False, "engine_v2": True, "engine": "world",
        "runtime_mode": "bundled"
    })
    env = os.environ.copy()
    env.update(LOCALAPPDATA=str(profile), SCARLETT_RUNTIME_DIR=str(args.game_dir / "runtime"),
               XCL_DATA_ROOT=str(profile / "XCL"), SCARLETT_AUTO_INPUT="0", VICTORY_AUTO_INPUT="0")
    u = c.WinDLL("user32", use_last_error=True)
    u.SetProcessDpiAwarenessContext.argtypes = [c.c_void_p]
    u.SetProcessDpiAwarenessContext.restype = w.BOOL
    u.SetProcessDpiAwarenessContext(c.c_void_p(-4))
    callback = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    u.EnumWindows.argtypes = [callback, w.LPARAM]
    u.GetWindowThreadProcessId.argtypes = [w.HWND, c.POINTER(w.DWORD)]
    u.IsWindowVisible.argtypes = [w.HWND]
    u.GetWindowRect.argtypes = [w.HWND, c.POINTER(w.RECT)]
    u.MonitorFromWindow.argtypes = [w.HWND, w.DWORD]
    u.MonitorFromWindow.restype = w.HMONITOR
    u.GetMonitorInfoW.argtypes = [w.HMONITOR, c.POINTER(MonitorInfo)]
    screenshot = args.task_dir / "screenshots" / (args.label + ".png")
    screenshot.parent.mkdir(exist_ok=True)
    report = {"ok": False, "exe": str(exe), "samples": []}
    child = subprocess.Popen([str(exe), "--page=play", "--screenshot=" + str(screenshot)],
                             cwd=args.game_dir, env=env)
    def coords(r):
        return [r.left, r.top, r.right, r.bottom]
    try:
        until = time.monotonic() + 18
        while child.poll() is None and time.monotonic() < until:
            handles = []
            @callback
            def each(hwnd, _):
                pid = w.DWORD()
                u.GetWindowThreadProcessId(hwnd, c.byref(pid))
                if pid.value == child.pid and u.IsWindowVisible(hwnd):
                    handles.append(hwnd)
                return True
            u.EnumWindows(each, 0)
            for hwnd in handles:
                rect, mi = w.RECT(), MonitorInfo()
                mi.cbSize = c.sizeof(mi)
                if not u.GetWindowRect(hwnd, c.byref(rect)) or not u.GetMonitorInfoW(u.MonitorFromWindow(hwnd, 2), c.byref(mi)):
                    continue
                x, y, r, b = coords(rect)
                l, t, rr, bb = coords(mi.rcWork)
                if r-x < 400 or b-y < 300:
                    continue
                error = [abs((x+r)-(l+rr)), abs((y+b)-(t+bb))]
                sample = {"window": coords(rect), "work_area": coords(mi.rcWork),
                          "double_center_error_px": error,
                          "fits": x >= l and y >= t and r <= rr and b <= bb}
                if not report["samples"] or report["samples"][-1] != sample:
                    report["samples"].append(sample)
            time.sleep(0.03)
        if child.poll() is None:
            child.terminate()
        report["exit_code"] = child.wait(timeout=5)
        report["ok"] = report["exit_code"] == 0 and bool(report["samples"]) and all(
            s["fits"] and max(s["double_center_error_px"]) <= 2 for s in report["samples"])
    finally:
        if child.poll() is None:
            child.terminate()
            child.wait(timeout=5)
        write_json(args.task_dir / (args.label + ".json"), report)
        emit(report)
    return 0 if report["ok"] else 1

if __name__ == "__main__":
    raise SystemExit(main())
