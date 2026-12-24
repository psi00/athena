#!/usr/bin/env python
"""Agent computer-use helper: screenshot, click, key, type, focus, window list.

Usage:
  python scripts/cu.py shot [out.png]        # full-screen screenshot (default: scripts/last-shot.png)
  python scripts/cu.py click <x> <y>         # move + left click
  python scripts/cu.py rclick <x> <y>
  python scripts/cu.py move <x> <y>
  python scripts/cu.py key <combo>           # e.g. "enter", "alt+f4", "ctrl+shift+esc"
  python scripts/cu.py type <text...>
  python scripts/cu.py focus <title-substr>  # bring top-level window containing title to front
  python scripts/cu.py wins                  # list visible top-level windows
"""
import ctypes, sys, time, os

if sys.platform == "win32":
    try:
        ctypes.windll.shcore.SetProcessDpiAwareness(2)
    except Exception:
        try:
            ctypes.windll.user32.SetProcessDPIAware()
        except Exception:
            pass

import pyautogui
pyautogui.FAILSAFE = False
pyautogui.PAUSE = 0.05

HERE = os.path.dirname(os.path.abspath(__file__))

user32 = ctypes.windll.user32
EnumProc = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)

class RECT(ctypes.Structure):
    _fields_ = [("left", ctypes.c_long), ("top", ctypes.c_long), ("right", ctypes.c_long), ("bottom", ctypes.c_long)]

def _text(h):
    n = user32.GetWindowTextLengthW(h)
    b = ctypes.create_unicode_buffer(n + 1)
    user32.GetWindowTextW(h, b, n + 1)
    return b.value

def _cls(h):
    b = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(h, b, 256)
    return b.value

def wins():
    out = []
    def cb(h, _):
        if user32.IsWindowVisible(h):
            t = _text(h)
            if t:
                r = RECT()
                user32.GetWindowRect(h, ctypes.byref(r))
                out.append((h, t, _cls(h), (r.left, r.top, r.right, r.bottom)))
        return True
    user32.EnumWindows(EnumProc(cb), 0)
    return out

def main():
    if len(sys.argv) < 2:
        print(__doc__); return 1
    a = sys.argv[1].lower()
    if a == "shot":
        out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, "last-shot.png")
        img = pyautogui.screenshot()
        img.save(out)
        print(f"saved {out} size={img.size}")
    elif a in ("click", "rclick", "move", "hover"):
        x, y = int(sys.argv[2]), int(sys.argv[3])
        if a == "move":
            pyautogui.moveTo(x, y, duration=0.15)
        elif a in ("click", "rclick"):
            pyautogui.moveTo(x, y, duration=0.15)
            time.sleep(0.2)
            btn = "left" if a == "click" else "right"
            pyautogui.mouseDown(button=btn)
            time.sleep(0.12)
            pyautogui.mouseUp(button=btn)
        else:
            pyautogui.moveTo(x, y, duration=0.15)
        print(f"{a} {x},{y} at {pyautogui.position()}")
    elif a == "key":
        combo = sys.argv[2]
        keys = combo.split("+")
        if len(keys) > 1:
            pyautogui.hotkey(*keys)
        else:
            pyautogui.keyDown(keys[0]); time.sleep(0.12); pyautogui.keyUp(keys[0])
        print(f"key {combo}")
    elif a == "hold":
        k = sys.argv[2]; secs = float(sys.argv[3])
        pyautogui.keyDown(k); time.sleep(secs); pyautogui.keyUp(k)
        print(f"hold {k} {secs}s")
    elif a == "rel":
        dx, dy = int(sys.argv[2]), int(sys.argv[3])
        pyautogui.moveRel(dx, dy, duration=0.2)
        print(f"rel {dx},{dy}")
    elif a == "run":
        secs = float(sys.argv[2])
        pyautogui.keyDown("shift"); pyautogui.keyDown("w")
        time.sleep(secs)
        pyautogui.keyUp("w"); pyautogui.keyUp("shift")
        print(f"run {secs}s")
    elif a == "type":
        pyautogui.write(" ".join(sys.argv[2:]), interval=0.02)
        print("typed")
    elif a == "fg":
        h = user32.GetForegroundWindow()
        print(f"foreground {h} {_cls(h)!r} {_text(h)!r}")
    elif a == "focus":
        sub = sys.argv[2].lower()
        for h, t, c, r in wins():
            if sub in t.lower() or sub in c.lower():
                user32.ShowWindow(h, 9)  # SW_RESTORE
                # alt-key trick so SetForegroundWindow is permitted
                user32.keybd_event(0x12, 0, 0, 0)
                user32.keybd_event(0x12, 0, 2, 0)
                user32.SetForegroundWindow(h)
                time.sleep(0.3)
                fg = user32.GetForegroundWindow()
                print(f"focused {h} {t!r} (fg={fg} {_text(fg)!r})")
                return 0
        print("no window matched"); return 1
    elif a == "wins":
        for h, t, c, r in wins():
            print(f"{h:>8} {c:<40.40} {r} {t[:70]!r}")
    else:
        print(__doc__); return 1
    return 0

if __name__ == "__main__":
    sys.exit(main())
