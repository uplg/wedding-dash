#!/usr/bin/env python3
"""Summarize decompiled functions by address: strings, big constants, field offsets, calls."""
import pathlib, re, sys, collections

DEC = pathlib.Path(__file__).resolve().parent / "decompiled"
alltxt = ""
for f in sorted(DEC.glob("*.txt")):
    alltxt += f.read_text(errors="ignore") + "\n"
PARTS = {}
for p in re.split(r"\n===== ", alltxt):
    m = re.match(r"(\S+) @ ([0-9a-fA-F]+) ", p)
    if m: PARTS.setdefault(m.group(2).lower(), p)

def show(addr):
    key = f"{int(addr,16):08x}"
    p = PARTS.get(key)
    if not p: print(addr, "NOT FOUND"); return
    lines = p.splitlines()
    print(f"\n===== {lines[0][:160]}  ({len(lines)} lines)")
    strs = []
    for l in lines:
        for s in re.findall(r'"([^"]{1,80})"', l):
            if s not in strs: strs.append(s)
    if strs: print("STRINGS:", strs)
    calls = collections.Counter(re.findall(r"\b(?:FUN|thunk_FUN)_[0-9a-fA-F]+\b", p))
    print("CALLS:", dict(calls.most_common()))
    vslots = collections.Counter(re.findall(r"\(\*\*\(code \*\*\)\(\*[^)]*?\+ (0x[0-9a-f]+)\)\)", p))
    if vslots: print("VSLOTS(off/slot):", {k: (v, int(k,16)//4) for k,v in vslots.items()})
    # field writes: *(type*)((int)X + 0xOFFSET) =  and X[0xIDX] =
    writes = collections.Counter(); reads = collections.Counter()
    for l in lines:
        for m in re.finditer(r"\+ (0x[0-9a-f]+)\)\s*\)\s*=", l): writes[m.group(1)] += 1
        for m in re.finditer(r"\[0x([0-9a-f]+)\]\s*=", l): writes[hex(int(m.group(1),16)*4)] += 1
        for m in re.finditer(r"\+ (0x[0-9a-f]+)\)", l): reads[m.group(1)] += 1
    if writes: print("FIELD WRITES:", dict(sorted(writes.items(), key=lambda kv: int(kv[0],16))))
    # big/interesting constants
    consts = collections.Counter()
    for m in re.finditer(r"\b(0x[0-9a-f]{3,}|[0-9]{4,})\b", p):
        v = m.group(1)
        try:
            iv = int(v,16) if v.startswith("0x") else int(v)
        except: continue
        if iv < 256: continue
        consts[v] += 1
    print("CONSTS:", dict(consts.most_common(40)))

if __name__ == "__main__":
    for a in sys.argv[1:]: show(a)
