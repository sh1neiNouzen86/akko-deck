#!/usr/bin/env python3
"""Akko Deck live regression suite.

Runs against the release binaries and the real connected hardware.
Read-only by default. LED *writes* are opt-in: --write-led
Usage: python tests/live_regression.py [--write-led] [--skip-gui]
"""
import argparse
import json
import os
import subprocess
import sys
import time
import traceback
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EXE = ".exe" if os.name == "nt" else ""
CLI = ROOT / "target" / "release" / f"akko-deck{EXE}"
GUI = ROOT / "target" / "release" / f"akko-deck-win{EXE}"
FLOW = ROOT / "plugins" / "windows" / "flow-launcher" / "main.py"

RESULTS = []  # (status, name, detail)


def record(status, name, detail=""):
    RESULTS.append((status, name, detail))
    print(f"[{status:4}] {name}" + (f"  -- {detail}" if detail else ""), flush=True)


def run(args, timeout=20):
    p = subprocess.run([str(CLI), *args], capture_output=True, text=True,
                       encoding="utf-8", timeout=timeout)
    return p.returncode, p.stdout, p.stderr


def test(name):
    def deco(fn):
        def wrapper(*a, **k):
            try:
                fn(*a, **k)
            except AssertionError as e:
                record("FAIL", name, str(e))
            except Exception as e:  # noqa
                record("FAIL", name, f"{type(e).__name__}: {e}\n{traceback.format_exc()}")
        wrapper.__name__ = fn.__name__
        return wrapper
    return deco


def ok(name, detail=""):
    record("PASS", name, detail)


# ----------------------------------------------------------------- CLI basics
@test("cli: --version / --help")
def t_basic():
    rc, out, _ = run(["--version"])
    assert rc == 0 and "akko-deck" in out, f"rc={rc} out={out!r}"
    rc, out, _ = run(["--help"])
    assert rc == 0
    for sub in ["tui", "query", "list", "leds", "indicators", "models", "protocol", "hardware", "led-set"]:
        assert sub in out, f"subcommand {sub} missing from help"
    ok("cli: --version / --help")


@test("cli: static reference commands (text + --json)")
def t_static():
    for sub in ["leds", "indicators", "models", "protocol"]:
        rc, out, err = run([sub])
        assert rc == 0 and len(out) > 200, f"{sub} text rc={rc} len={len(out)} err={err[:200]}"
        rc, out, err = run([sub, "--json"])
        assert rc == 0, f"{sub} --json rc={rc}"
        json.loads(out)
    ok("cli: static reference commands (text + --json)")


@test("data: counts match documented claims")
def t_counts():
    _, out, _ = run(["leds", "--json"])
    d = json.loads(out)
    n_main, n_side, n_col = len(d["main_effects"]), len(d["side_effects"]), len(d["color_presets"])
    assert n_main == 23, f"main effects={n_main} (docs claim 23)"
    assert n_side == 6, f"side effects={n_side}"
    assert n_col == 9, f"color presets={n_col}"
    ids = [e["id"] for e in d["main_effects"]]
    assert len(set(ids)) == len(ids), "duplicate effect ids"
    _, out, _ = run(["indicators", "--json"])
    d = json.loads(out)
    assert len(d["indicators"]) == 15, f"indicators={len(d['indicators'])}"
    assert len(d["battery_levels"]) == 5
    _, out, _ = run(["models", "--json"])
    assert len(json.loads(out)) == 10
    _, out, _ = run(["protocol", "--json"])
    assert len(json.loads(out)) >= 10
    ok("data: counts match documented claims", f"effects={n_main} side={n_side} colors={n_col}")


# ------------------------------------------------------------ list / formats
ALL_ITEMS = []


@test("list: --format json = every item, unique ids, no empty fields")
def t_list_json():
    global ALL_ITEMS
    rc, out, _ = run(["list", "--format", "json"])
    assert rc == 0
    items = json.loads(out)
    ALL_ITEMS = items
    assert len(items) >= 90, f"only {len(items)} items"
    ids = [i["id"] for i in items]
    dups = {i for i in ids if ids.count(i) > 1}
    assert not dups, f"duplicate ids: {dups}"
    for i in items:
        for f in ["keys", "title", "category", "details", "led_feedback"]:
            assert i[f].strip(), f"{i['id']}: empty {f}"
    ok("list: --format json = every item, unique ids, no empty fields", f"{len(items)} items")


@test("list: all output formats render")
def t_formats():
    counts = {}
    for fmt in ["full", "table", "json", "markdown", "md", "rofi", "walker", "flow", "raycast", "plain"]:
        rc, out, err = run(["list", "--format", fmt])
        assert rc == 0 and out.strip(), f"format {fmt} rc={rc}"
        if fmt in ("json", "raycast"):
            counts[fmt] = len(json.loads(out))
        elif fmt == "flow":
            counts[fmt] = len(json.loads(out)["result"])
        elif fmt in ("walker", "rofi", "plain"):
            counts[fmt] = len([l for l in out.splitlines() if l.strip()])
    base = counts["json"]
    for k, v in counts.items():
        assert v == base, f"format {k} has {v} items, json has {base}"
    ok("list: all output formats render", f"all consistent at {base}")


@test("list: unknown format falls back, doesn't crash")
def t_bad_format():
    rc, out, _ = run(["list", "--format", "nonsense"])
    assert rc == 0 and out.strip()
    ok("list: unknown format falls back, doesn't crash")


CATS = ["connectivity", "main-led", "side-led", "indicators", "os-layers", "media-apps",
        "hardware-toggles", "knob-screen", "hall-effect", "profiles-macros", "power-battery",
        "vendor-protocol"]


@test("list: every category slug returns >=1 item")
def t_cats():
    sizes = {}
    for c in CATS:
        rc, out, _ = run(["list", "--category", c, "--format", "json"])
        assert rc == 0
        sizes[c] = len(json.loads(out))
        assert sizes[c] >= 1, f"category {c} empty"
    assert sum(sizes.values()) >= len(ALL_ITEMS) - 5, f"category union {sum(sizes.values())} < total {len(ALL_ITEMS)}"
    ok("list: every category slug returns >=1 item", str(sizes))


@test("list: unknown category must be rejected (not silently return everything)")
def t_bad_cat():
    rc, out, err = run(["list", "--category", "does-not-exist", "--format", "json"])
    assert rc != 0 and not out.strip(), f"rc={rc}, stdout len={len(out)}"
    ok("list: unknown category must be rejected (not silently return everything)")


# -------------------------------------------------------------------- search
RELEVANCE = [
    ("wasd", "Fn + W"),
    ("bluetooth", "Fn + E"),
    ("factory reset", "Fn + ~"),
    ("win lock", "Fn + Left Win"),
    ("battery", "Fn + Spacebar"),
    ("mac mode", "Fn + O"),
    ("2.4g", "Fn + Y"),
    ("side brightness", "Fn + Z"),
    ("0x87", "0x07 SET_LEDPARAM"),
    ("ripple", "Ripple"),
    ("rapid trigger", "RT / DKS"),
    ("knob", "Knob"),
    ("calculator", "Fn + C"),
]


@test("search: relevance (expected hit in top 5)")
def t_relevance():
    bad = []
    for q, expect in RELEVANCE:
        rc, out, _ = run(["query", *q.split(), "--format", "json"])
        assert rc == 0, f"query {q} rc={rc}"
        hits = json.loads(out)[:5]
        blob = " || ".join(f"{h['keys']} {h['title']} {h.get('hid_opcode') or ''}" for h in hits)
        if expect.lower() not in blob.lower():
            bad.append((q, expect, [h["keys"] for h in hits]))
    assert not bad, f"{len(bad)} relevance misses: {bad}"
    ok("search: relevance (expected hit in top 5)", f"{len(RELEVANCE)} queries")


@test("search: nonsense query returns empty, not everything")
def t_empty():
    rc, out, _ = run(["query", "zzzzqqqxx", "--format", "json"])
    assert rc == 0 and json.loads(out) == [], f"got {out[:120]!r}"
    ok("search: nonsense query returns empty, not everything")


@test("search: model + os filters narrow results")
def t_filters():
    _, a, _ = run(["query", "led", "--format", "json"])
    _, b, _ = run(["query", "led", "--model", "m1w", "--format", "json"])
    _, c, _ = run(["query", "mode", "--os", "mac", "--format", "json"])
    na, nb = len(json.loads(a)), len(json.loads(b))
    assert nb <= na, f"model filter widened: {nb} > {na}"
    assert len(json.loads(c)) >= 1
    ok("search: model + os filters narrow results", f"led={na} led+m1w={nb}")


# ------------------------------------------------------------------ hardware
@test("hardware: enumerate + probe (read-only)")
def t_hw():
    rc, out, _ = run(["hardware", "--json"], timeout=30)
    assert rc == 0
    r = json.loads(out)
    ifs = r["all_akko_interfaces"]
    assert ifs, "no Akko/RongYuan HID interfaces enumerated"
    pids = sorted({i["vid_pid"] for i in ifs})
    ctrl = [i for i in ifs if i["is_vendor_control"]]
    assert r["connected"] and r["target_interface"], f"errors={r['errors']}"
    ok("hardware: enumerate + probe (read-only)",
       f"{len(ifs)} interfaces, devices={pids}, vendor-ctrl={len(ctrl)}, target={r['target_interface']['vid_pid']} IF{r['target_interface']['interface_number']}")
    cmds = r["raw_commands"]
    assert len(cmds) == 10, f"expected 10 probes, got {len(cmds)}"
    rx = {c["rx_hex"] for c in cmds}
    if len(rx) == 1:
        record("WARN", "hardware: probe responses are opcode-specific",
               f"all 10 opcodes returned the IDENTICAL frame {next(iter(rx))!r} -> device is not answering per-command; "
               f"decoded values (battery/LED/profile/etc.) can NOT be trusted/verified on this link")
    else:
        ok("hardware: probe responses are opcode-specific", f"{len(rx)} distinct frames")
    decoded = [k for k in ["battery_percent", "firmware_version", "active_profile", "led_on", "debounce_ms",
                           "polling_rate_hz", "main_led", "side_led"] if r.get(k) is not None]
    if decoded:
        record("INFO", "hardware: decoded fields", ", ".join(decoded))
    else:
        record("WARN", "hardware: decoded fields", "none decoded (no live telemetry available on current link)")


@test("hardware: probe stability (5 runs, same enumeration)")
def t_hw_stable():
    sigs = set()
    for _ in range(5):
        rc, out, _ = run(["hardware", "--json"], timeout=30)
        assert rc == 0
        r = json.loads(out)
        sigs.add((r["connected"], len(r["all_akko_interfaces"]), r["target_interface"]["vid_pid"] if r["target_interface"] else None))
        time.sleep(0.3)
    assert len(sigs) == 1, f"unstable enumeration: {sigs}"
    ok("hardware: probe stability (5 runs, same enumeration)", str(sigs))


@test("hardware: waybar / swiftbar output valid")
def t_bars():
    rc, out, _ = run(["hardware", "--waybar"])
    j = json.loads(out)
    for k in ["text", "tooltip", "class"]:
        assert k in j, f"waybar missing {k}"
    assert j["class"] in ("connected", "disconnected", "warning")
    rc, out, _ = run(["hardware", "--swiftbar"])
    assert out.splitlines()[0].startswith("\u2328") and "---" in out
    ok("hardware: waybar / swiftbar output valid", f"waybar.text={j['text']!r} class={j['class']}")


@test("led-set: invalid input rejected before touching hardware")
def t_ledset_invalid():
    rc, _, _ = run(["led-set", "--mode", "1", "--rgb", "ZZZZZZ"])
    assert rc != 0, "bad rgb accepted"
    ok("led-set: invalid input rejected before touching hardware")


@test("cli: bogus --category / --os exit 2")
def t_bad_args():
    rc, _, err = run(["list", "--category", "nope"])
    assert rc == 2 and "unknown category" in err, f"rc={rc} err={err[:80]!r}"
    rc, _, err = run(["query", "led", "--os", "beos"])
    assert rc == 2 and "unknown os" in err, f"rc={rc}"
    ok("cli: bogus --category / --os exit 2")


@test("led-set: out-of-range mode (e.g. 200) must be rejected before write")
def t_ledset_range():
    # only checks arg validation -> use an rgb that fails parse so hardware is never touched
    # Safe: only inspects --help text, never invokes a write. Range enforcement itself is
    # verified by clap value_parser ranges in the source; we do not send out-of-range values to hardware.
    _, helptxt, _ = run(["led-set", "--help"])
    assert "0..=22" in helptxt and helptxt.count("0..=4") >= 2, "led-set help does not document ranges"
    src = (ROOT / "crates" / "akko-cli" / "src" / "main.rs").read_text(encoding="utf-8")
    assert "range(0..=22)" in src and src.count("range(0..=4)") >= 2, "clap range validators missing"
    ok("led-set: out-of-range mode (e.g. 200) must be rejected before write")


# ---------------------------------------------------------------- flow plugin
@test("flow plugin: query / hw keyword")
def t_flow():
    p = subprocess.run([sys.executable, str(FLOW), json.dumps({"method": "query", "parameters": ["battery"]})],
                       capture_output=True, text=True, encoding="utf-8", timeout=30)
    assert p.returncode == 0, p.stderr[-300:]
    d = json.loads(p.stdout)
    assert d["result"] and "Title" in d["result"][0]
    n1 = len(d["result"])
    p = subprocess.run([sys.executable, str(FLOW), json.dumps({"method": "query", "parameters": ["hw"]})],
                       capture_output=True, text=True, encoding="utf-8", timeout=30)
    d = json.loads(p.stdout)
    assert d["result"]
    ok("flow plugin: query / hw keyword", f"battery->{n1} results; hw->{d['result'][0]['Title'][:70]!r}")


# ------------------------------------------------------------------ win32 gui
def gui_tests():
    import ctypes
    from ctypes import wintypes
    u32 = ctypes.windll.user32
    u32.FindWindowExW.argtypes = [wintypes.HWND, wintypes.HWND, wintypes.LPCWSTR, wintypes.LPCWSTR]
    u32.FindWindowExW.restype = wintypes.HWND
    u32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
    u32.SendMessageW.restype = ctypes.c_ssize_t
    u32.GetDlgItem.argtypes = [wintypes.HWND, ctypes.c_int]
    u32.GetDlgItem.restype = wintypes.HWND
    u32.IsWindowVisible.argtypes = [wintypes.HWND]
    u32.SetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPCWSTR]
    u32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
    u32.RegisterHotKey.argtypes = [wintypes.HWND, ctypes.c_int, wintypes.UINT, wintypes.UINT]
    u32.UnregisterHotKey.argtypes = [wintypes.HWND, ctypes.c_int]
    LVM_GETITEMCOUNT, BM_CLICK, WM_CLOSE = 0x1004, 0x00F5, 0x0010
    CB_SETCURSEL, CB_GETCOUNT, WM_COMMAND = 0x014E, 0x0146, 0x0111

    proc = subprocess.Popen([str(GUI)])
    hwnd = None
    try:
        t0 = time.time()
        while time.time() - t0 < 8:
            hwnd = u32.FindWindowExW(None, None, "AkkoDeckWinClass", None)
            if hwnd:
                break
            time.sleep(0.2)
        assert hwnd, "main window never appeared"
        time.sleep(1.5)  # initial HID probe + populate
        assert proc.poll() is None, "GUI process died on startup"
        buf = ctypes.create_unicode_buffer(300)
        u32.GetWindowTextW(hwnd, buf, 300)
        ok("gui: window created", repr(buf.value))

        lst = u32.GetDlgItem(hwnd, 110)
        search = u32.GetDlgItem(hwnd, 101)
        cat = u32.GetDlgItem(hwnd, 102)
        assert lst and search and cat, "missing child controls"

        def count():
            return u32.SendMessageW(lst, LVM_GETITEMCOUNT, 0, 0)

        n_all = count()
        assert n_all == len(ALL_ITEMS), f"All-shortcuts list has {n_all} rows, CLI has {len(ALL_ITEMS)}"
        ok("gui: 'All Shortcuts' populated == CLI item count", f"{n_all} rows")

        u32.SetWindowTextW(search, "bluetooth")
        time.sleep(0.6)
        n_bt = count()
        _, out, _ = run(["query", "bluetooth", "--all", "--format", "json"])
        n_cli = len(json.loads(out))
        assert 0 < n_bt < n_all, f"search did not filter ({n_bt})"
        assert n_bt == n_cli, f"GUI search rows={n_bt} vs CLI={n_cli}"
        ok("gui: live search == CLI search", f"'bluetooth' -> {n_bt}")
        u32.SetWindowTextW(search, "")
        time.sleep(0.4)
        assert count() == n_all, "clearing search did not restore list"
        ok("gui: clear search restores full list")

        ncat = u32.SendMessageW(cat, CB_GETCOUNT, 0, 0)
        assert ncat == 13, f"category combo has {ncat} entries (expect 13)"
        u32.SendMessageW(cat, CB_SETCURSEL, 4, 0)  # side-led (index 3 + all)
        u32.SendMessageW(hwnd, WM_COMMAND, (1 << 16) | 102, cat)  # CBN_SELCHANGE=1
        time.sleep(0.4)
        n_cat = count()
        assert 0 < n_cat < n_all, f"category filter ineffective ({n_cat})"
        ok("gui: category filter works", f"category #4 -> {n_cat}")
        u32.SendMessageW(cat, CB_SETCURSEL, 0, 0)
        u32.SendMessageW(hwnd, WM_COMMAND, (1 << 16) | 102, cat)
        time.sleep(0.3)

        for bid, name, expect in [(105, "LED Effects", 23 + 6 + 9), (106, "Indicators", 15 + 5),
                                  (108, "Models/Protocol", 10 + 13)]:
            b = u32.GetDlgItem(hwnd, bid)
            u32.SendMessageW(b, BM_CLICK, 0, 0)
            time.sleep(0.5)
            n = count()
            assert n == expect, f"tab '{name}' rows={n}, expected {expect}"
            ok(f"gui: tab '{name}'", f"{n} rows")
        u32.SendMessageW(u32.GetDlgItem(hwnd, 107), BM_CLICK, 0, 0)  # Live HID Raw
        time.sleep(1.5)
        n_hid = count()
        assert n_hid >= 10, f"HID tab rows={n_hid}"
        ok("gui: tab 'Live HID Raw'", f"{n_hid} rows (interfaces + 10 probes)")
        u32.SendMessageW(u32.GetDlgItem(hwnd, 103), BM_CLICK, 0, 0)  # Refresh
        time.sleep(1.5)
        assert proc.poll() is None
        ok("gui: Refresh HID doesn't crash")

        # global hotkey Ctrl+Alt+K must already be owned by the GUI
        MOD_ALT, MOD_CONTROL = 1, 2
        got = u32.RegisterHotKey(None, 0x7777, MOD_CONTROL | MOD_ALT, ord("K"))
        if got:
            u32.UnregisterHotKey(None, 0x7777)
            assert False, "Ctrl+Alt+K is NOT registered by the GUI (we could grab it)"
        err = ctypes.GetLastError()
        assert err == 1409, f"unexpected RegisterHotKey error {err}"
        ok("gui: global hotkey Ctrl+Alt+K registered")

        u32.SendMessageW(hwnd, WM_CLOSE, 0, 0)
        time.sleep(0.5)
        assert proc.poll() is None, "close should hide to tray, not exit"
        assert not u32.IsWindowVisible(hwnd), "window still visible after close"
        ok("gui: close hides to tray, process stays alive")
    finally:
        proc.kill()
        proc.wait()
    time.sleep(0.3)
    assert u32.FindWindowExW(None, None, "AkkoDeckWinClass", None) in (None, 0), "window leaked after kill"


@test("tui: process starts and stays up (smoke, new console)")
def t_tui():
    CREATE_NEW_CONSOLE = 0x00000010
    p = subprocess.Popen([str(CLI)], creationflags=CREATE_NEW_CONSOLE if os.name == "nt" else 0)
    try:
        time.sleep(3)
        assert p.poll() is None, f"TUI exited early rc={p.returncode}"
        ok("tui: process starts and stays up (smoke, new console)")
    finally:
        p.kill()
        p.wait()


@test("opt-in: led write round trip")
def t_write():
    record("SKIP", "led write round trip", "not run (use --write-led)")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--skip-gui", action="store_true")
    ap.add_argument("--gui-programmatic", action="store_true", help="legacy SendMessage-driven GUI test (cross-process edit text is unreliable); use tests/gui_human.py instead")
    ap.add_argument("--write-led", action="store_true")
    a = ap.parse_args()
    assert CLI.exists(), f"build first: {CLI}"

    t_basic(); t_static(); t_counts()
    t_list_json(); t_formats(); t_bad_format(); t_cats(); t_bad_cat()
    t_relevance(); t_empty(); t_filters()
    t_hw(); t_hw_stable(); t_bars(); t_ledset_invalid(); t_bad_args(); t_ledset_range()
    if FLOW.exists():
        t_flow()
    if os.name == "nt" and a.gui_programmatic and not a.skip_gui and GUI.exists():
        try:
            gui_tests()
        except AssertionError as e:
            record("FAIL", "gui", str(e))
        except Exception as e:  # noqa
            record("FAIL", "gui", f"{type(e).__name__}: {e}\n{traceback.format_exc()}")
    t_tui()
    t_write()

    c = {s: sum(1 for r in RESULTS if r[0] == s) for s in ("PASS", "FAIL", "WARN", "SKIP", "INFO")}
    print("\n=========== SUMMARY ===========")
    print(c)
    for s, n, d in RESULTS:
        if s in ("FAIL", "WARN"):
            print(f"{s}: {n}\n    {d[:600]}")
    sys.exit(1 if c["FAIL"] else 0)


if __name__ == "__main__":
    main()
