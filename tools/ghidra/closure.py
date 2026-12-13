#!/usr/bin/env python3
"""Iterative closure decompilation.
Usage: closure.py MAXADDR_HEX  (e.g. 0x470000)
Reads all tools/ghidra/decompiled/closure*.txt already done, finds FUN_ calls,
decompiles missing ones with entry < MAX (and >=0x401000) into next closureN.txt,
repeats until no new.
"""
import re, pathlib, subprocess, sys, os

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
DEC = ROOT/"tools/ghidra/decompiled"
MAXA = int(sys.argv[1],16) if len(sys.argv)>1 else 0x470000
GHIDRA = "/opt/homebrew/Cellar/ghidra/12.2/libexec/support/analyzeHeadless"

funcs={}
for l in open(ROOT/"tools/ghidra/functions.tsv"):
    p=l.rstrip("\n").split("\t")
    if len(p)>=3: funcs[int(p[0],16)]=(p[1],int(p[2]))

def done_set():
    done=set()
    for f in DEC.glob("*.txt"):
        try: txt=f.read_text(errors="ignore")
        except: continue
        for m in re.finditer(r"===== .*? @ ([0-9a-fA-F]+) ",txt):
            done.add(int(m.group(1),16))
    return done

def called_set():
    called=set()
    for f in DEC.glob("*.txt"):
        txt=f.read_text(errors="ignore")
        for m in re.finditer(r"\bFUN_([0-9a-fA-F]{6,8})\b",txt): called.add(int(m.group(1),16))
        for m in re.finditer(r"\bthunk_FUN_([0-9a-fA-F]{6,8})\b",txt): called.add(int(m.group(1),16))
        for m in re.finditer(r"\bLAB_([0-9a-fA-F]{6,8})\b",txt): called.add(int(m.group(1),16))
    return called

import re as _re
existing=sorted([int(m.group(1)) for f in DEC.glob("closure*.txt") for m in [_re.match(r"closure(\d+)\.txt",f.name)] if m])
round_n = (max(existing) if existing else 0)
while True:
    round_n+=1
    done=done_set(); called=called_set()
    missing=sorted(c for c in called if c not in done and c in funcs and 0x401000 <= c < MAXA)
    print(f"round {round_n}: done={len(done)} called={len(called)} missing<{hex(MAXA)}={len(missing)}")
    if not missing: break
    addrfile=pathlib.Path(f"/tmp/closure-addr.txt")
    addrfile.write_text("\n".join(f"{hex(m)} closure {funcs[m][0]}" for m in missing))
    outfile=DEC/f"closure{round_n}.txt"
    cmd=[GHIDRA,"/tmp/ghidra-proj","WeddingDash","-process","Wedding Dash.exe","-noanalysis",
         "-scriptPath",str(ROOT/"tools/ghidra/scripts"),
         "-postScript","DecompileBatch.java",str(addrfile),str(outfile)]
    print("running ghidra", " ".join(cmd))
    r=subprocess.run(cmd,capture_output=True,text=True,timeout=1800)
    pathlib.Path(f"/tmp/ghidra-closure{round_n}.log").write_text(r.stdout+r.stderr)
    if not outfile.exists() or outfile.stat().st_size==0:
        print("FAILED round",round_n); break
    print("wrote",outfile, outfile.stat().st_size)
    if round_n>10: break
print("final done", len(done_set()))
