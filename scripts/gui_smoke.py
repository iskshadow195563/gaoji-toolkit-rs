# -*- coding: utf-8 -*-
"""Smoke test: launch the release GUI, wait for the main window, capture it via PrintWindow, then close."""
import ctypes, ctypes.wintypes as w, subprocess, time, os, sys
from PIL import Image

sys.stdout.reconfigure(encoding="utf-8", errors="replace")
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
exe = os.path.join(ROOT, "target", "release", "gaoji-toolkit.exe")
out_dir = os.path.join(ROOT, "target")
u = ctypes.windll.user32
gdi = ctypes.windll.gdi32
u.SetProcessDPIAware()

class BIH(ctypes.Structure):
    _fields_ = [("biSize", w.DWORD), ("biWidth", w.LONG), ("biHeight", w.LONG), ("biPlanes", w.WORD), ("biBitCount", w.WORD), ("biCompression", w.DWORD), ("biSizeImage", w.DWORD), ("biXPelsPerMeter", w.LONG), ("biYPelsPerMeter", w.LONG), ("biClrUsed", w.DWORD), ("biClrImportant", w.DWORD)]

def windows_of(pid):
    out = []
    CB = ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)
    def cb(h, l):
        p = w.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid and u.IsWindowVisible(h):
            buf = ctypes.create_unicode_buffer(300); u.GetWindowTextW(h, buf, 300)
            r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r))
            out.append((h, buf.value, (r.left, r.top, r.right - r.left, r.bottom - r.top)))
        return True
    u.EnumWindows(CB(cb), 0)
    return out

def grab(hwnd, path):
    r = w.RECT(); u.GetWindowRect(hwnd, ctypes.byref(r)); W, H = r.right - r.left, r.bottom - r.top
    hdc = u.GetWindowDC(hwnd); mdc = gdi.CreateCompatibleDC(hdc); bmp = gdi.CreateCompatibleBitmap(hdc, W, H); gdi.SelectObject(mdc, bmp)
    ok = u.PrintWindow(hwnd, mdc, 2)
    bmi = BIH(); bmi.biSize = ctypes.sizeof(BIH); bmi.biWidth = W; bmi.biHeight = -H; bmi.biPlanes = 1; bmi.biBitCount = 32
    buf = ctypes.create_string_buffer(W * H * 4); gdi.GetDIBits(mdc, bmp, 0, H, buf, ctypes.byref(bmi), 0)
    img = Image.frombuffer("RGBA", (W, H), buf, "raw", "BGRA", 0, 1).convert("RGB")
    img.save(path)
    gdi.DeleteObject(bmp); gdi.DeleteObject(mdc); u.ReleaseDC(hwnd, hdc)
    return ok, (W, H)

p = subprocess.Popen([exe], cwd=os.path.dirname(exe))
t0 = time.perf_counter(); win = None; title = None
while time.perf_counter() - t0 < 15:
    if p.poll() is not None:
        print("exited early", p.returncode); sys.exit(1)
    ws = [x for x in windows_of(p.pid) if x[2][2] > 300 and x[2][3] > 200]
    if ws:
        win, title, dims = ws[0]; break
    time.sleep(0.05)
print("first window", round(time.perf_counter() - t0, 2), "s", title, dims)
time.sleep(3.0)
out = os.path.join(out_dir, "gui_smoke.png")
ok, sz = grab(win, out)
print("PrintWindow ok", ok, "size", sz, "->", out)
subprocess.run(["taskkill", "/PID", str(p.pid), "/T", "/F"], capture_output=True)
