#!/usr/bin/env python3
"""Flow Launcher plugin for Akko Deck (calls `akko-deck` CLI)."""

import json
import os
import shutil
import subprocess
import sys


def find_akko_bin() -> str:
    found = shutil.which("akko-deck")
    if found:
        return found
    candidates = [
        os.path.expandvars(r"%LOCALAPPDATA%\AkkoDeck\bin\akko-deck.exe"),
        r"D:\projects\akko-deck\target\release\akko-deck.exe",
        r"D:\projects\akko-deck\target\debug\akko-deck.exe",
    ]
    for c in candidates:
        if os.path.isfile(c):
            return c
    return "akko-deck"


def run_query(query: str) -> list:
    exe = find_akko_bin()
    q = query.strip()

    # Special live hardware keyword: "akko hw" or "akko status"
    if q.lower() in ("hw", "hid", "status", "hardware", "live"):
        proc = subprocess.run([exe, "hardware", "--json"], capture_output=True, text=True, timeout=6)
        data = json.loads(proc.stdout or "{}")
        items = []
        if data.get("connected"):
            ti = data.get("target_interface") or {}
            bat = data.get("battery_percent")
            led = data.get("main_led") or {}
            items.append({
                "Title": f"LIVE: {ti.get('guessed_model', 'Akko')} [{ti.get('vid_pid', '')}]"
                         + (f" | Battery {bat}%" if bat is not None else ""),
                "SubTitle": f"FW: {data.get('firmware_version', '?')} | LED: {led.get('mode_name', '?')} "
                            f"(Bri {led.get('brightness', '?')}, {led.get('hex_color', '')}) | Click to open Akko Deck GUI",
                "IcoPath": "icon.png",
                "JsonRPCAction": {"method": "open_gui", "parameters": []},
            })
        else:
            items.append({
                "Title": "Akko Hardware Offline",
                "SubTitle": "Plug in USB-C or 2.4GHz dongle (VID 0x3151) for live telemetry",
                "IcoPath": "icon.png",
                "JsonRPCAction": {"method": "open_gui", "parameters": []},
            })
        return items

    args = [exe, "query", "--all", "--format", "flow"]
    if q:
        args.extend(q.split())
    proc = subprocess.run(args, capture_output=True, text=True, timeout=5)
    payload = json.loads(proc.stdout or '{"result": []}')
    out = []
    for r in payload.get("result", [])[:40]:
        out.append({
            "Title": r.get("Title", ""),
            "SubTitle": r.get("SubTitle", ""),
            "IcoPath": "icon.png",
            "JsonRPCAction": {
                "method": "copy_text",
                "parameters": [r.get("CopyText", r.get("Title", ""))],
            },
        })
    return out


def main():
    req = json.loads(sys.argv[1]) if len(sys.argv) > 1 else {"method": "query", "parameters": [""]}
    method = req.get("method", "query")
    params = req.get("parameters", [])

    if method == "query":
        q = params[0] if params else ""
        try:
            results = run_query(q)
        except Exception as e:
            results = [{"Title": "Akko Deck Error", "SubTitle": str(e), "IcoPath": "icon.png"}]
        print(json.dumps({"result": results}))
    elif method == "copy_text" and params:
        subprocess.run(["clip"], input=params[0], text=True)
    elif method == "open_gui":
        win_exe = find_akko_bin().replace("akko-deck.exe", "akko-deck-win.exe")
        if os.path.isfile(win_exe):
            subprocess.Popen([win_exe])


if __name__ == "__main__":
    main()
