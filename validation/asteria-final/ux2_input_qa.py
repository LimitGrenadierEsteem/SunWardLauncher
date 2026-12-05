"""Isolated native window input QA; sends messages only to the spawned launcher."""
import ctypes as c, ctypes.wintypes as w, json, os, pathlib, subprocess, time
root = pathlib.Path(__file__).resolve().parents[3]
base = pathlib.Path(__file__).resolve().parent
out = base / "screenshots" / "ux2-input-20261128"
out.mkdir(parents=True, exist_ok=True)
exe = root / "launcher" / "target" / "release" / "PlayGTAVI.exe"
ref = base / "profiles" / "ux2-20261128" / "play" / "ScarlettPort" / "launcher.json"
u = c.windll.user32
u.GetWindowThreadProcessId.argtypes = [w.HWND, c.POINTER(w.DWORD)]
u.GetClientRect.argtypes = [w.HWND, c.POINTER(w.RECT)]
u.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
callback = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
def find(pid):
    matches=[]
    @callback
    def enum(hwnd, _):
        p=w.DWORD()
        u.GetWindowThreadProcessId(hwnd,c.byref(p))
        rect=w.RECT()
        if p.value==pid and u.IsWindowVisible(hwnd) and u.GetClientRect(hwnd,c.byref(rect)) and rect.right>600:
            matches.append((hwnd,rect.right,rect.bottom))
        return True
    u.EnumWindows(enum,0)
    return matches[0] if matches else None
def click(hwnd,width,height):
    x,y=int(width*1052/1240),int(height*45/800)
    pos=(y<<16)|x
    for msg,flags in [(0x200,0),(0x201,1),(0x202,0)]:
        if not u.PostMessageW(hwnd,msg,flags,pos):
            raise RuntimeError("PostMessage failed")
        time.sleep(.035)
def run(name,initial,delays):
    profile=out/name
    config_dir=profile/"ScarlettPort"
    config_dir.mkdir(parents=True,exist_ok=True)
    cache=profile/"cache"; cache.mkdir(exist_ok=True)
    cfg=json.loads(ref.read_text(encoding="utf-8-sig"))
    cfg["cache_dir"]=str(cache); cfg["auto_update"]=False; cfg["discord"]=False
    (config_dir/"launcher.json").write_text(json.dumps(cfg),encoding="utf-8")
    png=out/(name+".png")
    if png.exists(): png.unlink()
    env=dict(os.environ,LOCALAPPDATA=str(profile))
    cmd=[str(exe),"--page="+initial,"--tab=display","--screenshot="+str(png)]
    proc=subprocess.Popen(cmd,env=env,cwd=root,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        stop=time.monotonic()+4
        while not (window:=find(proc.pid)):
            if proc.poll() is not None or time.monotonic()>stop: raise RuntimeError("window not found")
            time.sleep(.025)
        time.sleep(.2)
        for delay in delays:
            time.sleep(delay)
            click(*window)
        code=proc.wait(timeout=12)
        return {"name":name,"exit":code,"png":str(png),"exists":png.exists(),"clicks":len(delays)}
    finally:
        if proc.poll() is None: proc.terminate(); proc.wait(timeout=3)
cases=[run("open","play",[0]),run("close","settings",[.25]),run("reverse","play",[0,.025,.025])]
print(json.dumps(cases))
