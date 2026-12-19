"""Windows only. Measure a verified Phoenix --benchmark artifact, never build it.
Requires psutil, pywin32 and Pillow. Keep output in an ignored directory.
"""
import ctypes
import json
import re
import statistics
import subprocess
import sys
import time
from pathlib import Path

import psutil
import win32gui
import win32pdh as pdh
import win32process
import win32ui
from PIL import Image

user = ctypes.windll.user32
user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
cores = psutil.cpu_count()
mib = 1024**2


def window(pid):
    matches = []
    def inspect(hwnd, _):
        if (win32process.GetWindowThreadProcessId(hwnd)[1] == pid
                and win32gui.GetWindowText(hwnd) == "Phoenix"
                and win32gui.IsWindowVisible(hwnd)):
            matches.append(hwnd)
    win32gui.EnumWindows(inspect, None)
    return matches[0] if matches else None


def capture(hwnd, dest):
    # Print only our client area. Never read other applications or the desktop.
    _, _, w, h = win32gui.GetClientRect(hwnd)
    dc = win32gui.GetDC(hwnd)
    source = win32ui.CreateDCFromHandle(dc)
    target = source.CreateCompatibleDC()
    bitmap = win32ui.CreateBitmap()
    bitmap.CreateCompatibleBitmap(source, w, h)
    old = target.SelectObject(bitmap)
    try:
        if user.PrintWindow(hwnd, target.GetSafeHdc(), 3):
            Image.frombytes("RGB", (w, h), bitmap.GetBitmapBits(True), "raw", "BGRX").save(dest)
    finally:
        target.SelectObject(old)
        win32gui.DeleteObject(bitmap.GetHandle())
        target.DeleteDC()
        source.DeleteDC()
        win32gui.ReleaseDC(hwnd, dc)
    return [w,h]


def sample_gpu(counter, pids):
    engines = {}
    values = pdh.GetFormattedCounterArray(counter, pdh.PDH_FMT_DOUBLE)
    for name, value in values.items():
        match = re.match(r"pid_(\d+)_(.+)", name)
        if match and int(match[1]) in pids:
            engine = match[2]
            engines[engine] = engines.get(engine, 0) + value
    return max(engines.values(), default=0)


def run(binary, dest):
    dest.mkdir(parents=True, exist_ok=False)
    events = dest / "phoenix-bench.tsv"
    query = pdh.OpenQuery()
    counter = pdh.AddEnglishCounter(query, r"\GPU Engine(*)\Utilization Percentage")
    pdh.CollectQueryData(query)
    start = time.time()
    process = subprocess.Popen([str(binary), "--benchmark"], cwd=dest)
    root = psutil.Process(process.pid)
    known = {root.pid: root}
    last = {}
    samples = []
    ready = None
    seen = set()
    elapsed = time.monotonic()
    size = None
    try:
        while process.poll() is None:
            if time.time() - start > 110 or (not ready and time.time() - start > 18):
                raise TimeoutError("No completion marker")
            marks = events.read_text().splitlines() if events.exists() else []
            if not marks:
                time.sleep(.025)
                continue
            if ready is None:
                ready = int(marks[0].split()[0]) - round(start*1000)
                print(binary.name, "ready ms", ready, flush=True)
            phase = marks[-1].split()[-1]
            hwnd = window(root.pid)
            if phase in ("wave","idle","navigation") and (not hwnd or win32gui.IsIconic(hwnd)):
                raise RuntimeError("Window hidden during " + phase)
            if phase not in seen:
                seen.add(phase)
                print(phase, "window", "hidden" if not hwnd else
                      "minimized" if win32gui.IsIconic(hwnd) else "visible", flush=True)
                if phase == "ready" and hwnd:
                    time.sleep(.4)
                    size = capture(hwnd, dest / "home.png")
            now = time.monotonic()
            dt = now - elapsed
            elapsed = now
            known.update((p.pid, p) for p in root.children(recursive=True))
            rss = uss = private = used = 0
            current = {}
            names = []
            for pid, p in list(known.items()):
                try:
                    if not p.is_running():
                        del known[pid]
                        continue
                    cpu = p.cpu_times()
                    mem = p.memory_full_info()
                    names.append(p.name())
                    current[pid] = cpu.user + cpu.system
                    used += current[pid] - last.get(pid, current[pid])
                    rss += mem.rss
                    uss += mem.uss
                    private += mem.private
                except psutil.NoSuchProcess:
                    known.pop(pid, None)
            last = current
            pdh.CollectQueryData(query)
            gpu = sample_gpu(counter, current)
            samples.append(dict(phase=phase, t=time.time(), dt=dt, cpu=100*used/(cores*dt),
                                private_ws=uss/mib, rss=rss/mib, commit=private/mib,
                                gpu=gpu, names=names, n=len(names)))
            time.sleep(max(.01, elapsed + 1 - time.monotonic()))
        if process.returncode:
            raise RuntimeError(process.returncode)
    finally:
        pdh.CloseQuery(query)
        if process.poll() is None:
            process.terminate()  # only the benchmark instance started here
        (dest/"samples.json").write_text(json.dumps(samples, indent=1))
    summary = dict(launch_ms=ready, size=size)
    phases = ["idle","navigation","minimized","tray"]
    if "wave" in seen:
        phases.insert(0,"wave")
    for phase in phases:
        rows = [r for r in samples if r["phase"] == phase][1:]
        if len(rows) < (4 if phase == "wave" else 10):
            raise RuntimeError("Incomplete " + phase)
        summary[phase] = {k: round(statistics.mean(r[k] for r in rows), 4)
                          for k in ("cpu","private_ws","rss","commit","gpu","n")}
    (dest/"summary.json").write_text(json.dumps(summary,indent=2))
    print(summary,flush=True)


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
