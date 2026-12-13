#!/usr/bin/env python3
"""Merge the raw Lua-extraction dumps into crates/.../data/levels.json.

Inputs (produced by tools/extract/ harness under a patched Lua 5.0, see
tools/README.md):
  --levels-dir   per-script JSON dumps (game1.1.json ... arcade5.json)
  --basic        basicSetting.lua globals dump
  --selection    PreWeddingSelection dump for all 50 career levels
  --upgrades     upgrades.lua dump (items + per-venue priorities)
Output: crates/wedding-dash-wasm/data/levels.json  (committed; regenerate
only when re-extracting from the original packfile).
"""
import argparse
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "crates" / "wedding-dash-wasm" / "data" / "levels.json"


def load(p):
    return json.loads(pathlib.Path(p).read_bytes().decode("cp1252"))


def norm_triggers(t):
    if isinstance(t, dict) and not t:
        return []
    if isinstance(t, list):
        return t
    if isinstance(t, dict):
        return [t[k] for k in sorted(t, key=lambda x: int(x) if str(x).isdigit() else str(x))]
    return []


def norm_calls(calls):
    out = []
    for c in calls or []:
        a = c.get("args", [])
        if isinstance(a, dict):
            a = [a[k] for k in sorted(a, key=lambda x: int(x))]
        out.append({"name": c["name"], "args": a})
    return out


def clean_guest(g):
    g = dict(g)
    if "percentRequestCoffeee" in g:  # typo in one original level script
        g.setdefault("percentRequestCoffee", g.pop("percentRequestCoffeee"))
    return g


def level_entry(d):
    m = d["manager"]
    tut = None
    if d.get("tutorial_steps"):
        tut = {name: {"triggers": norm_triggers(node.get("triggers")),
                      "action_calls": norm_calls(node.get("action_calls"))}
               for name, node in d["tutorial_steps"].items()}
    reseat = m.get("reseating_list") or []
    if isinstance(reseat, dict):
        reseat = [reseat[k] for k in sorted(reseat, key=lambda x: int(x))]
    pairs = [[reseat[i], reseat[i + 1]] for i in range(0, len(reseat) - 1, 2)]
    return {
        "settings": d.get("levelSetting") or {},
        "tables": m.get("table_list") or [],
        "guests": [clean_guest(g) for g in m.get("guest_list") or []],
        "reseating": pairs,
        "quinn_events": m.get("quinnEventList") or [],
        "extra": d.get("extra") or {},
        "background": m.get("background_image"),
        "tutorial": tut,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--levels-dir", default="/tmp/levels")
    ap.add_argument("--basic", default="/tmp/basic.json")
    ap.add_argument("--selection", default="/tmp/selection_all.json")
    ap.add_argument("--upgrades", default="/tmp/upgrades.json")
    args = ap.parse_args()

    levels = []
    for v in range(1, 6):
        for lv in range(1, 11):
            d = load(f"{args.levels_dir}/game{v}.{lv}.json")
            assert d["ok"], f"game{v}.{lv} extraction failed: {d.get('error')}"
            e = level_entry(d)
            e["venue"], e["level"] = v, lv
            levels.append(e)
    arcade = []
    for v in range(1, 6):
        d = load(f"{args.levels_dir}/arcade{v}.json")
        assert d["ok"], f"arcade{v} extraction failed"
        e = level_entry(d)
        e["venue"] = v
        arcade.append(e)

    basic = load(args.basic)["allglobals"]
    basic_clean = {
        k: basic[k] for k in [
            "basicSetting", "StatusWidget", "charImg", "charImgFrameNum",
            "charImgClickArea", "headIcon", "guestHighlightImages", "headImage",
            "bodyImage", "bodyFrame", "headFrame", "guestRequestTablePercent",
            "female01", "female02", "female03", "female04", "male01", "male02",
            "male03", "male04", "uncle", "aunt", "gift", "appetizer", "dinner",
            "cake", "table1", "table2", "table3", "table4", "table5", "table6",
            "table7", "table8", "table9", "table10", "NOT_GUEST", "NOT_TABLE",
        ] if k in basic
    }

    sel = []
    for e in load(args.selection):
        cats = []
        for c in e["categories"] or []:
            opts = []
            for pos in ("1", "2", "3"):
                if pos in c:
                    o = c[pos]
                    opts.append({"serial": o[0], "icon": o[1], "key": o[3],
                                 "correct": bool(o[4])})
            cats.append({"type": c.get("type"), "options": opts})
        sel.append({"venue": e["venue"], "level": e["level"], "categories": cats})

    up = load(args.upgrades)
    upgrades = {
        "items": [{"description": it.get("description"), "icon": it.get("icon"),
                   "prereq": it.get("prereq", 0)} for it in up["UpgradeItem"]],
        "priority_career": {str(v): up.get(f"PV{v}") for v in range(1, 6)},
        "priority_arcade": up.get("APV1"),
    }

    out = {"basic": basic_clean, "levels": levels, "arcade": arcade,
           "selection": sel, "upgrades": upgrades}
    OUT.write_text(json.dumps(out, separators=(",", ":"), ensure_ascii=False))
    print(f"wrote {OUT} ({OUT.stat().st_size} bytes): "
          f"{len(levels)} career levels, {len(arcade)} arcade, {len(sel)} selections")


if __name__ == "__main__":
    main()
