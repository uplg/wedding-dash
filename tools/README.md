# tools/ — asset & data extraction pipeline

Everything in `crates/wedding-dash-wasm/data/` and `web/assets/` was
recovered from the original game files in `Game Files/` (see the top-level
README for the big picture). This directory holds the scripts that did it;
they are kept for reproducibility and are **not** needed to build or play
the game (the generated data is committed).

## `prepare_assets.py`

Unpacks `Game Files/assets/assets.pfp` (PlayFirst **PFPK** packfile:
magic, count, then name/offset/size per entry) into `web/assets/`, decodes
the **ZXML** sprite-sheet XMLs (zlib-wrapped) into
`crates/wedding-dash-wasm/data/anims.json`, converts both string tables
(`Game Files/assets/strings.xml` and `original-fr/strings.fr.xml`) to JSON,
and transcodes OGG Vorbis audio to AAC/M4A for Safari (`ffmpeg` required).
It also downloads the OFL webfonts that stand in for the original `.mvec`
fonts.

```sh
python3 tools/prepare_assets.py [--no-audio]
```

## `extract/` — Lua 5.0 script extraction

The level, planning and upgrade scripts inside the packfile are **Lua 5.0
bytecode** (the Windows build's opcode enum differs from stock 5.0.3 by
four removed opcodes). `lua50-weddingdash.patch` is the small patch that
teaches a stock Lua 5.0.3 interpreter to load them (32-bit `size_t` /
instruction loading + opcode remapping to the 5.0.0 numbering).

`harness.lua` then *executes* each script against a recording stub of the
engine's host functions: level tables, guests, scores and timers are read
back from the resulting globals, and tutorial state machines are captured
by running their action functions against the same stubs.

## `build_data.py`

Merges the per-script JSON dumps from the harness into the single
`crates/wedding-dash-wasm/data/levels.json` the game embeds (50 career
levels, 5 Endless Reception levels, wedding-planning selections, upgrades).

```sh
python3 tools/build_data.py \
  --levels-dir /tmp/levels --basic /tmp/basic.json \
  --selection /tmp/selection_all.json --upgrades /tmp/upgrades.json
```

## `ghidra/`: reverse-engineering notes and helpers

`NOTES.md` is the reference for the port: fields, state machines and
formulas of `Wedding Dash.exe`, keyed by function address
(`FUN_xxxxxxxx`, also quoted in the Rust sources). The rest supports it:

- `functions.tsv`, `strings.tsv`, `classes.txt`, `rtti.json`: index of
  the binary (functions, strings, MSVC RTTI classes with their vtables),
  from `scripts/DumpIndex.java` and `parse_rtti.py`.
- `gen_seeds.py` → `seeds.txt` (vtable methods and constructors), then
  `closure.py` decompiles their callees transitively; `summarize.py`
  lists strings, constants and field offsets per function. The
  decompiled output (`decompiled/`) is not committed.
- `scripts/`: Ghidra headless scripts (`DecompileBatch`, `XrefTo`,
  `DisasmRange`, `DumpIndex`). Run them with an absolute `-scriptPath`:
  `analyzeHeadless <project dir> WeddingDash -process -noanalysis
  -readOnly -scriptPath "$PWD/tools/ghidra/scripts" -postScript XrefTo.java 0x537098`.
- `record_ui.lua` + `lua-recordings/`: each UI script (menus, dialogs,
  comics, high scores…) run against host stubs, every host call recorded
  with its parent container: the source for screen layouts.

## `bot/`: headless playtest bot

Plays the game in headless Chrome through the cheatmode automation API:
see [bot/README.md](bot/README.md).

