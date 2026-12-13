# Wedding Dash — WASM remake

A clean, faithful WebAssembly remake of **Wedding Dash** (PlayFirst /
ImaginEngine, 2007), rebuilt from the original game files in `Game Files/`:
the assets, the level scripts and the strings were extracted from the
original packfile and re-implemented in Rust (edition 2024) targeting
`wasm32-unknown-unknown`. Same art, same music and SFX, same 50 career
levels + 5 Endless Reception levels, same tutorial scripts, same scoring
structure — now in the browser, on desktop and on mobile (touch).

## Play

```sh
# build the WASM bundle into web/pkg/
cd crates/wedding-dash-wasm
wasm-pack build --release --target web --out-dir ../../web/pkg

# serve the web/ directory
cd ../..
python3 -m http.server 8931 --directory web
# → http://localhost:8931/
```

A statically hosted `web/` directory is enough (the game is fully
client-side; saves live in `localStorage`). `trunk` also works:
`trunk serve` from `web/` after pointing it at `pkg/`… the plain
`wasm-pack` + static server flow above is the reference one.

### Controls

| Action | Mouse | Touch | Keyboard |
|---|---|---|---|
| Seat / reseat a guest | click-drag guest to a chair | drag (lifted above finger) | — |
| Pick up / deliver food, gifts, drinks… | click the item, click the guest (or couple table / DJ / dish bin to drop off) | same | — |
| Switch server (2+ servers) | click a server | tap a server | `Space` |
| Pause | Pause button | tap | `Esc` / `P` |
| Mute | Options dialog | — | `M` |

## Languages (i18n)

English and French, switchable from the **top-left button on the main
menu** (preference saved; auto-detected from the browser language on
first launch). The French strings are the fan translation previously made
for the Wine port on Minimir (`original-fr/strings.fr.xml`, recovered from
the machine — see `tools/README.md`); English is the original
`Game Files/assets/strings.xml`. Both are converted to JSON by
`tools/prepare_assets.py` and baked into the WASM binary
(`data/strings.{en,fr}.json`). Missing keys fall back to English.

Fonts: the original `.mvec` vector fonts (Monotype Corsiva / Comic Book /
Arial) are replaced by OFL metric-compatible webfonts (Allura, Comic Neue,
system Arial) in `web/fonts/` — accents included.

## Layout

```
Game Files/                     original game (exe, assets.pfp, strings.xml) — untouched reference
original-fr/strings.fr.xml      French strings recovered from Minimir (/data/.../Jeux/Wedding Dash)
tools/
  prepare_assets.py             PFPK unpack + ZXML animation decoding + strings → JSON, OGG→AAC transcode
  build_data.py                 level/script extraction dumps → data/levels.json
  extract/                      the Lua 5.0 extraction harness (patched interpreter notes)
crates/wedding-dash-wasm/
  src/lib.rs                    entry, canvas loop, pointer/keyboard, resize
  src/game.rs                   the level simulation (guests, servers, chef, problems, tutorial)
  src/screens.rs                menus, metamap, intro + wedding planning, comics, shop…
  src/ui.rs                     canvas helpers, rich text, buttons, options/help/scores dialogs
  src/assets.rs                 asset index resolution + lazy ImageBitmap loading
  src/audio.rs                  WebAudio SFX + looping music
  src/state.rs                  screens, saves (localStorage), i18n
  src/data.rs                   serde models for the extracted data
  data/levels.json              50 career + 5 arcade levels, basic settings, planning, upgrades
  data/anims.json               267 sprite animations decoded from the ZXML files
  data/strings.{en,fr}.json
web/
  index.html                    responsive shell (100dvh letterbox, touch-action none, PWA manifest)
  assets/                       extracted images + AAC-transcoded audio, served statically
  pkg/                          wasm-pack output (rebuild, not committed conceptually — safe to regenerate)
```

## How the original data was recovered

* `assets.pfp` is a PlayFirst **PFPK** packfile (trivial index: count,
  then name/offset/size per entry) — 1305 files: PNG/JPG art, OGG audio,
  sprite-sheet XMLs wrapped in **ZXML** (zlib), fonts, and Lua 5.0
  bytecode scripts.
* The level scripts (`game{v}.{n}.lua`, `arcade{n}.lua`,
  `LevelManager.lua`, `LevelDefines.lua`, `basicSetting.lua`…) are
  **Lua 5.0.0 bytecode** (the Windows build's opcode enum differs from
  stock 5.0.3 by four removed opcodes). `tools/extract/` documents the
  small patched Lua 5.0.3 interpreter (32-bit `size_t`/instruction
  loading + opcode remapping to 5.0.0 numbering) used to *execute* every
  level script against a recording stub of the engine's host functions,
  dumping exact level data: tables, guests (tolerances, likes/dislikes,
  match requests), scores, timers, music, Quinn events, reseating
  schedules, and the tutorial state machines (actions recorded by
  executing them against the same stubs).
* Wedding-planning (`selection*.lua`) and upgrade (`upgrades.lua`) data
  were extracted the same way.
* Audio is transcoded OGG Vorbis → AAC/M4A at build time (Safari cannot
  play OGG Vorbis): `tools/prepare_assets.py` (needs `ffmpeg`).

Gameplay constants that lived only in the original C++ engine (base
point values, chair layout, problem scheduling details) were
re-implemented to match the observable behaviour described by the
in-game help/strings and calibrated against the per-level pass/expert
goals. Everything data-driven (levels, guests, tutorials, planning
answers, upgrades, texts, art, music) is the original content.

## Saves

`localStorage` key `wedding-dash-wasm-v1`: player profiles (progress,
upgrades, earnings), language, volumes, mute, Endless high scores.
