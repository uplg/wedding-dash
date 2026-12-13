#!/usr/bin/env python3
"""Parse MSVC RTTI from Wedding Dash.exe (PE32, imagebase 0x400000).

TypeDescriptor layout (32-bit):
  +0x00 vftable ptr
  +0x04 spare
  +0x08 char name[]   (".?AVClass@@")
CompleteObjectLocator (COL):
  +0x00 signature (0)
  +0x04 offset
  +0x08 cdOffset
  +0x0C pTypeDescriptor (VA)
  +0x10 pClassDescriptor (VA)
vftable: *(vftable-4) == VA of COL, entries are function VAs until next COL/vftable/run of non-code.
Output: tools/ghidra/rtti.json  {class_name: {td, col, vftable, methods:[va...]}}
Also tools/ghidra/classes.txt human readable.
"""
import json, pathlib, struct, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
EXE = ROOT / "Game Files" / "Wedding Dash.exe"
OUT_JSON = ROOT / "tools/ghidra/rtti.json"
OUT_TXT = ROOT / "tools/ghidra/classes.txt"

data = EXE.read_bytes()
assert data[:2] == b"MZ"
(pe_off,) = struct.unpack_from("<I", data, 0x3c)
assert data[pe_off:pe_off+4] == b"PE\0\0"
machine, nsec, _, _, _, optsz, _ = struct.unpack_from("<HHIIIHH", data, pe_off+4)
optional = pe_off+24
imagebase, = struct.unpack_from("<I", data, optional+28)
sec_off = optional+optsz
sections=[]
for i in range(nsec):
    o=sec_off+i*40
    name=data[o:o+8].rstrip(b"\0").decode()
    vsize, va, rawsize, rawptr = struct.unpack_from("<IIII", data, o+8)
    sections.append((name, va, vsize, rawptr, rawsize))
    print(name, hex(imagebase+va), hex(vsize), hex(rawptr), hex(rawsize))

def va_to_off(va):
    rva=va-imagebase
    for name,sva,vsize,rawptr,rawsize in sections:
        if sva <= rva < sva+max(vsize,rawsize):
            return rawptr+(rva-sva)
    return None

def off_to_va(off):
    for name,sva,vsize,rawptr,rawsize in sections:
        if rawptr <= off < rawptr+rawsize:
            return imagebase+sva+(off-rawptr)
    return None

def read_cstr_at_va(va):
    off=va_to_off(va)
    if off is None: return None
    end=data.find(b"\0",off)
    try: return data[off:end].decode()
    except: return None

def u32_at_va(va):
    off=va_to_off(va)
    if off is None or off+4>len(data): return None
    return struct.unpack_from("<I",data,off)[0]

# text section range for code ptr validation
code_secs=[s for s in sections if s[0] in (".text","CODE")]
def is_code(va):
    if va is None: return False
    rva=va-imagebase
    for name,sva,vsize,rawptr,rawsize in code_secs:
        if sva <= rva < sva+vsize: return True
    return False

# 1. find type descriptors: scan .rdata for ".?AV" / ".?AU" names, TD = nameVA-8
tds={}  # va -> name
for name,sva,vsize,rawptr,rawsize in sections:
    if name not in (".rdata",".data"): continue
    chunk=data[rawptr:rawptr+rawsize]
    i=0
    while True:
        j=chunk.find(b".?A",i)
        if j<0: break
        # name must start at a plausible boundary: preceding 8 bytes are TD header (vftable ptr in .rdata/code, spare small)
        va=imagebase+sva+j
        td=va-8
        # validate td's first dword points into image (type_info vftable) or 0
        p=u32_at_va(td)
        s=read_cstr_at_va(va)
        if s and p is not None and (p==0 or imagebase <= p < imagebase+0x300000):
            tds[td]=s
        i=j+1
print(f"type descriptors: {len(tds)}")

# 2. scan for COLs: dword at +0xC == a TD va, signature==0
col_by_td={}
for name,sva,vsize,rawptr,rawsize in sections:
    if name not in (".rdata",".data"): continue
    for off in range(rawptr, rawptr+rawsize-20, 4):
        sig,=struct.unpack_from("<I",data,off)
        if sig!=0: continue
        ptd,=struct.unpack_from("<I",data,off+12)
        if ptd in tds:
            col_va=off_to_va(off)
            col_by_td.setdefault(PTD if False else ptd, []).append(col_va)
print(f"COLs: {sum(len(v) for v in col_by_td.values())} covering {len(col_by_td)} TDs")

# 3. vftables: scan dwords in .rdata; a dword == COL va means vftable = ptr+4 (if preceding entries look like code)
vt_by_col={}
for name,sva,vsize,rawptr,rawsize in sections:
    if name not in (".rdata",".data"): continue
    cols=dict((c,td) for td,lst in col_by_td.items() for c in lst)
    for off in range(rawptr, rawptr+rawsize-4, 4):
        val,=struct.unpack_from("<I",data,off)
        if val in cols:
            vt=off_to_va(off)+4
            # methods: consecutive code ptrs
            methods=[]
            moff=off+4
            while moff+4 <= len(data):
                m,=struct.unpack_from("<I",data,moff)
                if not is_code(m): break
                methods.append(m); moff+=4
                if len(methods)>200: break
            vt_by_col.setdefault(val,[]).append((vt,methods))

out={}
for td,cname in sorted(tds.items(), key=lambda kv: kv[1]):
    cols=col_by_td.get(td,[])
    entries=[]
    for col in cols:
        for vt,methods in vt_by_col.get(col,[]):
            entries.append({"col":hex(col),"vftable":hex(vt),"methods":[hex(m) for m in methods]})
    if entries:
        # short class name: .?AVTWeddingGuest@@ -> TWeddingGuest ; .?AV?$... keep raw
        short=cname
        if cname.startswith(".?AV") or cname.startswith(".?AU"):
            short=cname[4:].rstrip("@")
            if "@" in short: short=short.split("@")[0]
        out.setdefault(short, {"td":hex(td),"rtti":cname,"vtables":entries})

OUT_JSON.write_text(json.dumps(out,indent=1))
lines=[]
for cls in sorted(out):
    for e in out[cls]["vtables"]:
        lines.append(f"{cls}  vftable={e['vftable']} col={e['col']} nmethods={len(e['methods'])}")
        for idx,m in enumerate(e["methods"]):
            lines.append(f"  [{idx:2d}] {m}")
OUT_TXT.write_text("\n".join(lines)+"\n")
print(f"classes with vftables: {len(out)}")
for cls in sorted(out):
    print(cls, [(e['vftable'], len(e['methods'])) for e in out[cls]['vtables']])
