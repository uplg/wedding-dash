#!/usr/bin/env python3
"""Generate seed address list for Ghidra DecompileBatch:
- every vtable method of game/window classes (vftable VA 0x530000..0x539000, 0x54b000..0x54d000 window engine)
- addresses in .text referencing (imm32) any game-class vftable (constructors)
- addresses in .text referencing lua-host-name strings / event strings (registration + tutorial dispatch)
- entry point area
Output: tools/ghidra/seeds.txt  (hexaddr label)
"""
import json, pathlib, struct, re

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
EXE = ROOT / "Game Files" / "Wedding Dash.exe"
data = EXE.read_bytes()
pe_off, = struct.unpack_from("<I", data, 0x3c)
machine, nsec, _, _, _, optsz, _ = struct.unpack_from("<HHIIIHH", data, pe_off+4)
optional = pe_off+24
imagebase, = struct.unpack_from("<I", data, optional+28)
entry_rva, = struct.unpack_from("<I", data, optional+16)
sec_off = optional+optsz
sections=[]
for i in range(nsec):
    o=sec_off+i*40
    name=data[o:o+8].rstrip(b"\0").decode(errors="replace")
    vsize, va, rawsize, rawptr = struct.unpack_from("<IIII", data, o+8)
    sections.append((name,va,vsize,rawptr,rawsize))
text=[s for s in sections if s[0]==".text"][0]
_,tsva,tsize,traw,trawsize=text
text_bytes=data[traw:traw+trawsize]
text_base=imagebase+tsva

def find_imm32_occurrences(target_va):
    pat=struct.pack("<I",target_va)
    out=[]; i=0
    while True:
        j=text_bytes.find(pat,i)
        if j<0: break
        out.append(text_base+j)
        i=j+1
    return out

seeds={}  # addr -> label (first)
def add(addr,label):
    if addr not in seeds: seeds[addr]=label

rtti=json.loads((ROOT/"tools/ghidra/rtti.json").read_text())
GAME_VT_LO, GAME_VT_HI = 0x530000, 0x539000
for cls,info in rtti.items():
    for e in info["vtables"]:
        vt=int(e["vftable"],16)
        if not (GAME_VT_LO <= vt <= GAME_VT_HI): continue
        for idx,m in enumerate(e["methods"]):
            add(int(m,16), f"{cls} vslot{idx}")
        # constructors / sites referencing the vftable
        for occ in find_imm32_occurrences(vt):
            add(occ, f"{cls} vftable-ref vt={hex(vt)}")

# strings of interest from Ghidra strings.tsv
strpath=pathlib.Path("/tmp/ghidra-out12/strings.tsv")
interesting=re.compile(r"^(Pause|Unpause|Restrict|TurnOff|TextBox|HideTextBox|PlaceArrow|HideArrows|StartBridesMaids|ITEM_|REQUEST_|IS_|QUINN_|WANT_|BONUS_|CLOSE_|SHOW_|HIDE_|START_|END_|RESTART|server|Server|Waitress|Cook|Seating|DishBin|Requests|Tutorial|tutorial|Hint|ShowTheHint|RestartLevel|PauseAction|PauseAnims|PauseMenu|PauseComic|OpenArcadeUpgrade|UpgradeDialog|UpgradeIt|SaveUpgrade|MetaMap|ToLevel|SetPlayerChoices|CloseWindow|QuitGame)")
if strpath.exists():
    for line in strpath.read_text(errors="ignore").splitlines():
        parts=line.split("\t",1)
        if len(parts)<2: continue
        va=int(parts[0],16); s=parts[1]
        if interesting.match(s):
            for occ in find_imm32_occurrences(va):
                add(occ, f"str:{s} @{hex(va)}")

add(imagebase+entry_rva, "PE entry")

out=ROOT/"tools/ghidra/seeds.txt"
with out.open("w") as f:
    for addr in sorted(seeds):
        f.write(f"{hex(addr)} {seeds[addr]}\n")
print(f"seeds: {len(seeds)} -> {out}")
