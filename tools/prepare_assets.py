#!/usr/bin/env python3
"""Extract the original Wedding Dash assets into web/ for the WASM remake.

Reads `Game Files/assets/assets.pfp` (PlayFirst PFPK packfile:
  magic "PFPK", u32 count, then per entry: u8 name_len, name, u32 offset, u32 size),
the sprite-sheet XMLs inside it (ZXML-wrapped: "ZXML" + u32 compressed len +
u32 plain len + zlib stream) and the Excel-XML strings tables.

Outputs:
  web/assets/**            png/jpg images (verbatim), audio transcoded ogg -> m4a
  web/assets/index.json    logical asset path -> web-relative file
  crates/wedding-dash-wasm/data/anims.json      sprite animation manifest

Usage: python3 tools/prepare_assets.py [--no-audio]
Requires ffmpeg for the audio transcode (Safari cannot play OGG Vorbis).
"""
import argparse
import pathlib
import re
import struct
import subprocess
import sys
import urllib.request
import xml.etree.ElementTree as ET
import zlib
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parent.parent
GAME = ROOT / "Game Files"
PFP = GAME / "assets" / "assets.pfp"
FR_XML = ROOT / "original-fr" / "strings.fr.xml"
WEB_ASSETS = ROOT / "web" / "assets"
DATA = ROOT / "crates" / "wedding-dash-wasm" / "data"

SKIP_EXT = {".lua", ".mvec", ".pal", ".scc", ".xls", ".xml"}


def read_pfpk(path: pathlib.Path):
    b = path.read_bytes()
    assert b[:4] == b"PFPK", "not a PFPK packfile"
    count = struct.unpack_from("<I", b, 4)[0]
    off = 8
    entries = []
    for _ in range(count):
        nl = b[off]
        off += 1
        name = b[off:off + nl].decode("utf-8")
        off += nl
        offset, size = struct.unpack_from("<II", b, off)
        off += 8
        entries.append((name, offset, size))
    return b, entries


def decode_zxml(b: bytes) -> str:
    assert b[:4] == b"ZXML", "not ZXML"
    _clen, _plen = struct.unpack_from("<II", b, 4)
    return zlib.decompress(b[12:]).decode("utf-8")


def parse_anim(xml_text: str, xml_rel: str):
    """ZXML sequence -> {sheet, frames:[{x,y,w,h,regx,regy}], delay, seq}"""
    root = ET.fromstring(xml_text)
    img = root.find("img")
    sheet_name = img.get("name") if img is not None else None
    frames = []
    fl = root.find("framelist")
    if fl is not None:
        for fr in fl.findall("frame"):
            frames.append({
                "x": int(fr.get("x", 0)), "y": int(fr.get("y", 0)),
                "w": int(fr.get("w", 0)), "h": int(fr.get("h", 0)),
                "regx": int(fr.get("regx", 0)), "regy": int(fr.get("regy", 0)),
            })
    script = root.find("script")
    delay, seq = 100, list(range(1, len(frames) + 1))
    if script is not None and script.get("luascript"):
        s = script.get("luascript")
        m = re.search(r"delay\((\d+)\)", s)
        if m:
            delay = int(m.group(1))
        m = re.search(r"frames\{([^}]*)\}", s)
        if m:
            seq = [int(v) for v in m.group(1).replace(",", " ").split()]
    sheet = None
    if sheet_name:
        sheet = str(pathlib.PurePosixPath(xml_rel).parent / sheet_name)
    return {"sheet": sheet, "frames": frames, "delay": delay, "seq": seq}


def load_strings(path: pathlib.Path):
    ns = "{urn:schemas-microsoft-com:office:spreadsheet}"
    tree = ET.parse(path)
    ws = tree.getroot().find(f"{ns}Worksheet")
    out = {}
    for r in ws.find(f"{ns}Table").findall(f"{ns}Row"):
        cells = []
        for c in r.findall(f"{ns}Cell"):
            d = c.find(f"{ns}Data")
            cells.append(d.text if d is not None and d.text is not None else "")
        if len(cells) >= 2 and cells[0]:
            out.setdefault(cells[0], cells[1])
    return out


def transcode(args):
    src, dst = args
    dst.parent.mkdir(parents=True, exist_ok=True)
    if dst.exists():
        return
    subprocess.run(
        ["ffmpeg", "-y", "-v", "quiet", "-i", str(src),
         "-c:a", "aac", "-b:a", "96k", "-movflags", "+faststart", str(dst)],
        check=True,
    )


def fetch(url: str, dst: pathlib.Path):
    if dst.exists():
        return
    dst.parent.mkdir(parents=True, exist_ok=True)
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    dst.write_bytes(urllib.request.urlopen(req).read())
    print(f"  font {dst.name}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--no-audio", action="store_true", help="keep .ogg instead of transcoding to .m4a")
    args = ap.parse_args()

    DATA.mkdir(parents=True, exist_ok=True)
    blob, entries = read_pfpk(PFP)
    print(f"PFPK: {len(entries)} entries")

    index = {}
    anims = {}
    audio_jobs = []
    for name, off, size in entries:
        data = blob[off:off + size]
        ext = pathlib.PurePosixPath(name).suffix.lower()
        if ext == ".xml":
            key = str(pathlib.PurePosixPath(name).with_suffix(""))
            anims[key] = parse_anim(decode_zxml(data), name)
            continue
        if ext in SKIP_EXT:
            index[name] = None  # known but intentionally not shipped
            continue
        if ext == ".ogg":
            if args.no_audio:
                dest = WEB_ASSETS / name
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(data)
                index[name] = name
            else:
                src = ROOT / ".asset-tmp" / name
                src.parent.mkdir(parents=True, exist_ok=True)
                src.write_bytes(data)
                dest = WEB_ASSETS / (name[:-4] + ".m4a")
                audio_jobs.append((src, dest))
                index[name] = name[:-4] + ".m4a"
            continue
        dest = WEB_ASSETS / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
        index[name] = name

    if audio_jobs:
        print(f"transcoding {len(audio_jobs)} audio files with ffmpeg...")
        with ThreadPoolExecutor(max_workers=8) as ex:
            list(ex.map(transcode, audio_jobs))

    # loose files next to the exe that the packfile does not contain
    for rel in ["Game Files/assets/splash/playfirst_animated_logo.swf"]:
        pass  # SWF splash is not reused; the jpg logos are in the packfile
    credits = GAME / "assets" / "credits" / "credits.txt"
    if credits.exists():
        d = WEB_ASSETS / "credits" / "credits.txt"
        d.parent.mkdir(parents=True, exist_ok=True)
        d.write_bytes(credits.read_bytes())
        index["credits/credits.txt"] = "credits/credits.txt"

    (WEB_ASSETS / "index.json").write_text(
        __import__("json").dumps(index, indent=0, sort_keys=True))
    (DATA / "anims.json").write_text(
        __import__("json").dumps(anims, separators=(",", ":")))
    print(f"anims: {len(anims)}")

    for src, dst_name in [(GAME / "assets" / "strings.xml", "strings.en.json"),
                          (FR_XML, "strings.fr.json")]:
        (DATA / dst_name).write_text(
            __import__("json").dumps(load_strings(src), ensure_ascii=False))
        print(f"strings -> {dst_name}")

    # OFL webfonts standing in for the .mvec originals (script / comic faces)
    fonts = ROOT / "web" / "fonts"
    fetch("https://fonts.gstatic.com/s/allura/v23/9oRPNYsQpS4zjuAPjA.ttf",
          fonts / "Allura.ttf")
    fetch("https://fonts.gstatic.com/s/comicneue/v9/4UaHrEJDsxBrF37olUeDx60.ttf",
          fonts / "ComicNeue.ttf")
    fetch("https://fonts.gstatic.com/s/comicneue/v9/4UaErEJDsxBrF37olUeD_xHMwps.ttf",
          fonts / "ComicNeue-Bold.ttf")
    print("done")


if __name__ == "__main__":
    main()
