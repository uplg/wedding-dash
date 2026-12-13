# Extracting the original data (reproducibility notes)

The shipped data files (`crates/wedding-dash-wasm/data/*.json`) and web
assets (`web/assets/`) were generated from `Game Files/` as follows.
You do not need to redo this to play — it is documented so the remake
stays auditable against the original.

## 1. Assets — `tools/prepare_assets.py`

* `assets.pfp` is a **PFPK** packfile: magic `PFPK`, `u32` entry count,
  then per entry `u8 name_len, name, u32 offset, u32 size`. 1305 entries.
* Sprite-sheet XMLs inside the pack are **ZXML**: `ZXML` + `u32`
  compressed length + `u32` plain length + zlib stream. Each describes a
  sprite sheet (`<img name=…>`), frames (`x/y/w/h/regx/regy`) and a
  `DoAnim` script (`delay(ms); frames{…}`) → `data/anims.json`.
* `strings.xml` (Excel 2003 XML spreadsheet: key/value rows) is converted
  to `data/strings.en.json`; the French translation recovered from
  Minimir (`original-fr/strings.fr.xml`) to `data/strings.fr.json`.
* Audio (`.ogg` Vorbis) is transcoded to AAC/M4A with `ffmpeg` because
  Safari cannot play OGG Vorbis. `web/assets/index.json` maps each
  logical asset path from the scripts to the shipped file.

## 2. Level scripts — patched Lua 5.0 + recording harness

All gameplay scripts (`game{v}.{n}.lua`, `arcade{n}.lua`,
`LevelManager.lua`, `LevelDefines.lua`, `basicSetting.lua`,
`LevelDialogGenerator.lua`, `style.lua`, the `selection scripts/…`,
`upgrades.lua`, `fx/…`) are **Lua 5.0.0 bytecode** (`\x1bLuaP`).
Stock Lua 5.0.3 differs in two ways:

1. 64-bit `size_t`/`Instruction` (`unsigned long`) vs the 32-bit values
   in the files — `lundump.c` is patched to read the byte sizes from the
   chunk header instead of rejecting the chunk.
2. The 5.0.0 opcode enum has four extra opcodes before `OP_JMP`
   (`MOD` and friends, unused by these scripts) — `lundump.c` remaps
   file opcodes ≥ 23 down by 4 (and 16→`OP_MOD`, 17→`OP_POW`,
   18→`OP_UNM`, 19→`OP_NOT`, 20→`OP_LEN`) onto a 5.0.3 VM extended with
   `OP_MOD`/`OP_NE`/`OP_LEN` cases. The code-check (`luaG_checkcode`)
   is disabled for the same reason (5.0.0 chunks have no final return
   in `main`).

`lua50-weddingdash.patch` is the diff against pristine Lua 5.0.3
(apply inside a `lua-5.0.3` tree, build `src/liblua.a` + `src/lib`,
link `src/lua/lua.c`).

`harness.lua` then *executes* each level script under that interpreter
with the engine's host functions stubbed by recording fakes
(`DebugOut`, `GetRandomRange`, dialog constructors, and every tutorial
action such as `TextBox`/`PauseCook`/`RestrictServerPickUpToCakeOnly`…).
After the script runs, the harness serializes `LManager` (tables,
guests, reseating list, Quinn events, level settings), the
`gameObject`/`levelSetting` globals, level extras
(`useWineTable`, `numServers`, …), and the tutorial state machine —
executing each step's action function to capture its host calls.
`tools/build_data.py` merges those dumps into `data/levels.json`.
