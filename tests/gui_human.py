#!/usr/bin/env python3
"""Human-imitating GUI/TUI test for Akko Deck (Windows).

Drives the real apps with real mouse movement / clicks / typed keystrokes (SendInput),
takes screenshots, and reads results back. NEVER writes to the keyboard hardware:
it does not click 'Apply LED', tray LED items, or press Enter/'a' on the TUI LED tab.
Aborts any step if the target window is not the foreground window.
"""
import ctypes
import json
import os
import random
import subprocess
import sys
import time
from ctypes import wintypes
from pathlib import Path

from PIL import ImageGrab

ROOT = Path(__file__).resolve().parents[1]
GUI = ROOT / "target" / "release" / "akko-deck-win.exe"
CLI = ROOT / "target" / "release" / "akko-deck.exe"
SHOTS = Path(os.environ.get("SHOT_DIR", ROOT / "tests" / "shots"))
SHOTS.mkdir(parents=True, exist_ok=True)

u32 = ctypes.windll.user32
k32 = ctypes.windll.kernel32
ULONG_PTR = ctypes.c_size_t

u32.FindWindowExW.argtypes = [wintypes.HWND, wintypes.HWND, wintypes.LPCWSTR, wintypes.LPCWSTR]
u32.FindWindowExW.restype = wintypes.HWND
u32.GetDlgItem.argtypes = [wintypes.HWND, ctypes.c_int]
u32.GetDlgItem.restype = wintypes.HWND
u32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
u32.SendMessageW.restype = ctypes.c_ssize_t
u32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
u32.GetForegroundWindow.restype = wintypes.HWND
u32.SetForegroundWindow.argtypes = [wintypes.HWND]
u32.IsWindowVisible.argtypes = [wintypes.HWND]
u32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
u32.GetWindowTextLengthW.argtypes = [wintypes.HWND]
u32.ShowWindow.argtypes = [wintypes.HWND, ctypes.c_int]
u32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [("dx", wintypes.LONG), ("dy", wintypes.LONG), ("mouseData", wintypes.DWORD),
                ("dwFlags", wintypes.DWORD), ("time", wintypes.DWORD), ("dwExtraInfo", ULONG_PTR)]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [("wVk", wintypes.WORD), ("wScan", wintypes.WORD), ("dwFlags", wintypes.DWORD),
                ("time", wintypes.DWORD), ("dwExtraInfo", ULONG_PTR)]


class HARDWAREINPUT(ctypes.Structure):
    _fields_ = [("uMsg", wintypes.DWORD), ("wParamL", wintypes.WORD), ("wParamH", wintypes.WORD)]


class _U(ctypes.Union):
    _fields_ = [("mi", MOUSEINPUT), ("ki", KEYBDINPUT), ("hi", HARDWAREINPUT)]


class INPUT(ctypes.Structure):
    _fields_ = [("type", wintypes.DWORD), ("u", _U)]


u32.SendInput.argtypes = [wintypes.UINT, ctypes.POINTER(INPUT), ctypes.c_int]
u32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, ctypes.c_void_p]

KEYEVENTF_KEYUP, KEYEVENTF_UNICODE = 0x2, 0x4
MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP = 0x2, 0x4
VK = {"ctrl": 0x11, "alt": 0x12, "shift": 0x10, "enter": 0x0D, "tab": 0x09, "down": 0x28, "up": 0x26,
      "bksp": 0x08, "esc": 0x1B, "a": 0x41, "k": 0x4B, "q": 0x51, "x": 0x58}

RESULTS = []
ALLOWED_PIDS = set()


class Abort(Exception):
    pass


def _pid_of(h):
    p = wintypes.DWORD()
    u32.GetWindowThreadProcessId(h, ctypes.byref(p))
    return p.value


def guard():
    """Refuse to emit ANY synthetic input unless the foreground window belongs to the app under test."""
    fg = u32.GetForegroundWindow()
    if BYPASS["on"]:
        return
    if not fg or _pid_of(fg) not in ALLOWED_PIDS:
        raise Abort(f"foreground window is not the app under test (title={text_of(fg)!r}); input blocked")


def rec(status, name, detail=""):
    RESULTS.append((status, name, detail))
    print(f"[{status:4}] {name}" + (f"  -- {detail}" if detail else ""), flush=True)


def _send(inp):
    guard()
    n = u32.SendInput(1, ctypes.byref(inp), ctypes.sizeof(INPUT))
    if n != 1:
        raise RuntimeError("SendInput blocked (UIPI / secure desktop?)")


def key(vk, up=False):
    i = INPUT(type=1)
    i.u.ki = KEYBDINPUT(wVk=vk, wScan=0, dwFlags=KEYEVENTF_KEYUP if up else 0, time=0, dwExtraInfo=0)
    _send(i)


def press(*names, hold=0.05):
    vks = [VK[n] for n in names]
    for v in vks:
        key(v)
        time.sleep(0.02)
    time.sleep(hold)
    for v in reversed(vks):
        key(v, up=True)
        time.sleep(0.02)
    time.sleep(0.12)


def type_text(text, require_fg=None):
    for ch in text:
        if require_fg is not None:
            assert u32.GetForegroundWindow() == require_fg, "lost focus while typing -> abort"
        for up in (False, True):
            i = INPUT(type=1)
            i.u.ki = KEYBDINPUT(wVk=0, wScan=ord(ch), dwFlags=KEYEVENTF_UNICODE | (KEYEVENTF_KEYUP if up else 0),
                                time=0, dwExtraInfo=0)
            _send(i)
        time.sleep(random.uniform(0.06, 0.14))  # human typing cadence


def rect(h):
    r = wintypes.RECT()
    u32.GetWindowRect(h, ctypes.byref(r))
    return r.left, r.top, r.right, r.bottom


def center(h):
    l, t, r, b = rect(h)
    return (l + r) // 2, (t + b) // 2


def move_mouse(x, y):
    cx, cy = wintypes.POINT(), None
    u32.GetCursorPos(ctypes.byref(cx))
    steps = 12
    for s in range(1, steps + 1):  # smooth human-like glide
        u32.SetCursorPos(int(cx.x + (x - cx.x) * s / steps), int(cx.y + (y - cx.y) * s / steps))
        time.sleep(0.01)


def click(x, y):
    guard()
    move_mouse(x, y)
    time.sleep(0.15)
    guard()
    for flag in (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP):
        i = INPUT(type=0)
        i.u.mi = MOUSEINPUT(dx=0, dy=0, mouseData=0, dwFlags=flag, time=0, dwExtraInfo=0)
        _send(i)
        time.sleep(0.07)
    time.sleep(0.25)


u32.WindowFromPoint.argtypes = [wintypes.POINT]
u32.WindowFromPoint.restype = wintypes.HWND
u32.GetDlgCtrlID.argtypes = [wintypes.HWND]
u32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
FORBIDDEN = set()   # controls that must never be clicked (anything that writes to the keyboard)
TARGET = {"hwnd": None}
BYPASS = {"on": False}


def describe(h):
    if not h:
        return "<nothing>"
    b = ctypes.create_unicode_buffer(64)
    u32.GetClassNameW(h, b, 64)
    return f"{b.value}#{u32.GetDlgCtrlID(h)} pid={_pid_of(h)}"


def ensure_focus():
    t = TARGET["hwnd"]
    if t and u32.GetForegroundWindow() != t:
        u32.keybd_event(0x12, 0, 0, 0); u32.keybd_event(0x12, 0, 2, 0)
        u32.SetForegroundWindow(t)
        time.sleep(0.35)


def click_ctrl(h, dx=None, dy=None, label=""):
    """Human click on a control; verifies the pointer is really over that control first."""
    if h in FORBIDDEN:
        raise Abort(f"refusing to click forbidden control {describe(h)} ({label})")
    ensure_focus()
    l, t, r, b = rect(h)
    x = l + dx if dx is not None else (l + r) // 2
    y = t + dy if dy is not None else (t + b) // 2
    move_mouse(x, y)
    time.sleep(0.1)
    under = u32.WindowFromPoint(wintypes.POINT(x, y))
    if under != h:
        raise Abort(f"pointer at ({x},{y}) is over {describe(under)}, expected {label or describe(h)}")
    click(x, y)


def text_of(h):
    # WM_GETTEXTLENGTH / WM_GETTEXT marshal correctly across processes (GetWindowText does NOT for edit controls)
    n = u32.SendMessageW(h, 0x000E, 0, 0)
    buf = ctypes.create_unicode_buffer(n + 2)
    u32.SendMessageW(h, 0x000D, n + 1, ctypes.cast(buf, ctypes.c_void_p).value)
    return buf.value


def shot(name):
    p = SHOTS / f"{name}.png"
    ImageGrab.grab().save(p)
    return p


def focus(hwnd):
    ALLOWED_PIDS.add(_pid_of(hwnd))
    u32.ShowWindow(hwnd, 9)
    u32.keybd_event(0x12, 0, 0, 0); u32.keybd_event(0x12, 0, 2, 0)  # Alt tap lets SetForegroundWindow succeed
    u32.SetForegroundWindow(hwnd)
    time.sleep(0.4)
    return u32.GetForegroundWindow() == hwnd


def cli_count(*args):
    p = subprocess.run([str(CLI), *args], capture_output=True, text=True, encoding="utf-8")
    return len(json.loads(p.stdout))


def gui_human():
    proc = subprocess.Popen([str(GUI)])
    try:
        hwnd = None
        t0 = time.time()
        while time.time() - t0 < 8 and not hwnd:
            hwnd = u32.FindWindowExW(None, None, "AkkoDeckWinClass", None)
            time.sleep(0.2)
        assert hwnd, "window never appeared"
        time.sleep(1.5)
        if not focus(hwnd):
            rec("SKIP", "gui-human", "could not obtain foreground focus (refusing to send input blind)")
            return
        lst, search, cat = u32.GetDlgItem(hwnd, 110), u32.GetDlgItem(hwnd, 101), u32.GetDlgItem(hwnd, 102)
        FORBIDDEN.update({u32.GetDlgItem(hwnd, 109)})  # 'Apply LED Live' writes to hardware: never click
        TARGET["hwnd"] = hwnd
        detail, banner = u32.GetDlgItem(hwnd, 111), u32.GetDlgItem(hwnd, 112)
        rows = lambda: u32.SendMessageW(lst, 0x1004, 0, 0)
        shot("01_start")
        total = rows()
        rec("PASS" if total >= 90 else "FAIL", "human: window up, list populated", f"{total} rows | banner: {text_of(banner)[:110]!r}")

        # --- click the search box and TYPE like a person
        click_ctrl(search, label="search box")
        assert u32.GetForegroundWindow() == hwnd
        type_text("bluetooth", require_fg=hwnd)
        time.sleep(0.6)
        n_bt = rows()
        exp = cli_count("query", "bluetooth", "--all", "--format", "json")
        shot("02_typed_bluetooth")
        got_txt = text_of(search)
        rec("PASS" if (got_txt == "bluetooth" and n_bt == exp and 0 < n_bt < total) else "FAIL",
            "human: type 'bluetooth' in search box",
            f"edit={got_txt!r} rows={n_bt} (CLI={exp}, all={total})")

        # --- click first row, then arrow down: detail pane must follow
        l, t, r, b = rect(lst)
        click_ctrl(lst, 80, 30, label="first list row")  # first data row under the header
        d1 = text_of(detail)
        press("down")
        d2 = text_of(detail)
        shot("03_row_select")
        rec("PASS" if d1 and d2 and d1 != d2 and "KEYS" in d1 else "FAIL",
            "human: click row then Down arrow changes detail pane",
            f"first={d1.splitlines()[0][:60] if d1 else ''!r} -> next={d2.splitlines()[0][:60] if d2 else ''!r}")

        # --- clear search the human way: click box, Ctrl+A, Backspace
        click_ctrl(search, label="search box")
        press("ctrl", "a")
        press("bksp")
        time.sleep(0.5)
        rec("PASS" if rows() == total else "FAIL", "human: Ctrl+A, Backspace restores full list", f"{rows()} rows")

        # --- category drop-down via mouse + keyboard
        click_ctrl(cat, label="category combo")          # open dropdown
        press("down"); press("down"); press("down")
        press("enter")
        time.sleep(0.5)
        n_cat = rows()
        shot("04_category")
        rec("PASS" if 0 < n_cat < total else "FAIL", "human: open category drop-down, arrow down x3, Enter", f"{n_cat} rows")
        click_ctrl(cat, label="category combo"); press("up"); press("up"); press("up"); press("enter")
        time.sleep(0.4)
        rec("PASS" if rows() == total else "FAIL", "human: reset category to ALL", f"{rows()} rows")

        # --- click each tab button (NOT the Apply LED button)
        for bid, label, expect in [(105, "23 LED Effects", 38), (106, "Indicators & Battery", 20),
                                   (107, "Live HID Raw", None), (108, "Models & Protocol", 23), (104, "All Shortcuts", total)]:
            btn = u32.GetDlgItem(hwnd, bid)
            click_ctrl(btn, label=f"tab button {label}")
            time.sleep(1.2 if bid == 107 else 0.6)
            n = rows()
            shot(f"05_tab_{bid}")
            good = (n == expect) if expect is not None else n >= 10
            rec("PASS" if good else "FAIL", f"human: click tab '{label}'", f"{n} rows (expect {expect if expect is not None else '>=10'})")
            if bid == 105:  # select an LED row for viewing only; do NOT press Apply
                click_ctrl(lst, 80, 30 + 17 * 4, label="LED list row")
                rec("INFO", "human: selected an LED row (view only, Apply LED never clicked)", (text_of(detail).splitlines() or [""])[0][:80])

        # --- close with the real X button -> hides to tray; revive with the real global hotkey
        l, t, r, b = rect(hwnd)
        click_ctrl(hwnd, (r - l) - 22, 14, label="window X button")  # caption close button
        time.sleep(0.6)
        hidden = proc.poll() is None and not u32.IsWindowVisible(hwnd)
        rec("PASS" if hidden else "FAIL", "human: click X -> hides to tray, process alive")
        # The hotkey is global: only send it if the OS confirms the GUI owns Ctrl+Alt+K (then the OS swallows it
        # and no foreground app ever sees it).
        owned = not u32.RegisterHotKey(None, 0x7778, 3, ord("K"))
        if not owned:
            u32.UnregisterHotKey(None, 0x7778)
            raise Abort("Ctrl+Alt+K is not registered by the GUI; not sending it")
        BYPASS["on"] = True
        press("ctrl", "alt", "k")
        BYPASS["on"] = False
        time.sleep(1.0)
        back = bool(u32.IsWindowVisible(hwnd)) and u32.GetForegroundWindow() == hwnd
        shot("06_after_hotkey")
        rec("PASS" if back else "FAIL", "human: press Ctrl+Alt+K -> window returns and takes focus")
    except (AssertionError, Abort) as e:
        rec("FAIL", "gui-human", str(e))
    finally:
        proc.kill(); proc.wait()


def find_top_window_for_pid(pid, timeout=8):
    found = []
    EnumProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def cb(h, _):
        p = wintypes.DWORD()
        u32.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid and u32.IsWindowVisible(h):
            found.append(h)
        return True
    t0 = time.time()
    while time.time() - t0 < timeout:
        u32.EnumWindows(EnumProc(cb), 0)
        if found:
            return found[0]
        time.sleep(0.3)
    return None


def find_console_window(timeout=8):
    """Classic conhost console window whose title contains akko-deck (not hosted by Windows Terminal)."""
    EnumProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    found = []

    def cb(h, _):
        if u32.IsWindowVisible(h):
            b = ctypes.create_unicode_buffer(64)
            u32.GetClassNameW(h, b, 64)
            if b.value == "ConsoleWindowClass" and "akko-deck" in text_of_title(h).lower():
                found.append(h)
        return True
    t0 = time.time()
    while time.time() - t0 < timeout:
        u32.EnumWindows(EnumProc(cb), 0)
        if found:
            return found[0]
        time.sleep(0.3)
    return None


def text_of_title(h):
    n = u32.GetWindowTextLengthW(h)
    buf = ctypes.create_unicode_buffer(n + 2)
    u32.GetWindowTextW(h, buf, n + 1)
    return buf.value


def tui_human():
    # conhost.exe gives a classic console window we can identify and focus reliably
    proc = subprocess.Popen(["conhost.exe", str(CLI)], creationflags=0x10)  # CREATE_NEW_CONSOLE
    try:
        win = find_console_window()
        if not win:
            rec("SKIP", "tui-human", "console window not identifiable; not sending keys blind")
            return
        time.sleep(1.5)
        TARGET["hwnd"] = win
        if not focus(win):
            rec("SKIP", "tui-human", "could not focus TUI window; not sending keys blind")
            return
        shot("07_tui_start")
        # tabs 2,3,4,5 ; search; quit. Never Enter/'a' on the LED tab (that would write to keyboard).
        for k in ("2", "3", "4", "5", "1"):
            assert u32.GetForegroundWindow() == win
            type_text(k, require_fg=win); time.sleep(0.6)
            shot(f"08_tui_tab_{k}")
        type_text("/", require_fg=win); type_text("wasd", require_fg=win); time.sleep(0.4)
        shot("09_tui_search_wasd")
        press("enter")           # leaves search mode (we are on the Shortcuts tab)
        type_text("x", require_fg=win); time.sleep(0.3)
        type_text("q", require_fg=win)
        t0 = time.time()
        while proc.poll() is None and time.time() - t0 < 5:
            time.sleep(0.2)
        rec("PASS" if proc.poll() is not None else "FAIL", "human: TUI tabs 2-5,1, search 'wasd', clear, 'q' quits cleanly",
            f"exit={proc.poll()}")
    except (AssertionError, Abort) as e:
        rec("FAIL", "tui-human", str(e))
    finally:
        if proc.poll() is None:
            proc.kill()


if __name__ == "__main__":
    gui_human()
    tui_human()
    c = {s: sum(1 for r in RESULTS if r[0] == s) for s in ("PASS", "FAIL", "SKIP", "INFO")}
    print("\nSUMMARY", c, "| screenshots:", SHOTS)
    sys.exit(1 if c["FAIL"] else 0)
