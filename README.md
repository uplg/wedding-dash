# Wedding Dash: WebAssembly port

A browser-playable port of **Wedding Dash** (PlayFirst, 2007), rebuilt in
Rust on WebAssembly with a Canvas renderer. Same look, same music and
sound effects, same 50 career weddings across 5 venues plus the Endless
Reception mode: playable on desktop and mobile (mouse, touch and
keyboard), in English or French.

**▶ Play online:** https://uplg.github.io/wedding-dash/

## Features

- **Career mode**: 50 weddings in 5 venues (Backyard, Grand Hotel
  Ballroom, Cruise Ship, Island, Castle), with the full wedding-planning
  step, tutorials, comics between venues, and the upgrade shop after
  odd-numbered weddings.
- **Endless Reception**: the arcade mode: survive as long as you can;
  each goal reached earns a free upgrade that applies at once (kept in
  its own list, separate from the career upgrades, as in the original).
- **Faithful gameplay**: seating and re-seating guests by their wishes,
  chained serving bonuses, drinks and music requests, Quinn's champagne
  table and confetti blaster, wedding-day disasters to fix.
- **English / French**: switchable from the main menu (saved
  preference, auto-detected on first launch).
- **Offline play**: once loaded, the game (or the installed PWA) keeps
  working without network.
- **Portable saves**: progress lives in `localStorage`; an export code
  (main menu → *Save state*) transfers a profile to another device, and
  importing via `?save=<code>` in the URL restores it.

## Build & run locally

Requirements: [Rust](https://www.rust-lang.org/) (wasm32 target) and
[`wasm-pack`](https://github.com/drager/wasm-pack); [Bun](https://bun.sh) and Chrome for the playtest tools.

```sh
# build the WASM bundle into web/pkg/
cd crates/wedding-dash-wasm
wasm-pack build --release --target web --out-dir ../../web/pkg

# serve the web/ directory
cd ../..
python3 -m http.server 8931 --directory web
# → http://localhost:8931/
```

Only a static file server is needed: the game runs fully client-side.
After rebuilding, hard-refresh the browser (Cmd/Ctrl+Shift+R) to bypass
the cached bundle. Deployed builds don't need that: the Pages workflow
stamps the commit id on the JS glue, the `.wasm` and the service worker.

**Offline:** `web/sw.js` caches everything the game fetches, so after one
session the installed app (or the page) works without network. It is not
registered on `localhost` unless the URL has `?sw=1`.

### Controls

| Action | Mouse | Touch | Keyboard |
|---|---|---|---|
| Seat / reseat a guest | click-drag guest to a chair | drag | – |
| Pick up / deliver food, gifts, drinks… | click the item, then the guest (or the couple table, DJ booth or dish bin) | same | – |
| Switch server (with 2 staff) | click a server sprite | tap a server | `Space` |
| Pause | Pause button | tap | `Esc` or `P` |
| Mute | Options dialog | – | `M` |

One pointer plays at a time: while a finger is down, other fingers (or a
resting palm) are ignored. Leaving the page (app switch, tab change,
screen lock) pauses the level and silences the audio.

## Checks

```sh
cd crates/wedding-dash-wasm
cargo test                                                   # unit tests (native)
cargo clippy --target wasm32-unknown-unknown --release -- -D warnings

cd ../../tools/bot && bun install                            # once
bun run.mjs all --best          # plays the 50 weddings (~20 s): all at expert score
bun run.mjs e1 e2 e3 e4 e5      # Endless receptions
bun overflows.mjs               # every text of every screen/dialog fits (EN + FR)
bun touch.mjs                   # multi-touch, right click, hidden page (real input events)
bun screens.mjs                 # screenshots of every screen, EN + FR
```

The bot drives the game through a small automation API that only exists
when the save has cheatmode on; runs are reproducible (fixed seed per
level, bot-owned clock), so a pure refactor must give identical results.
See [tools/bot/README.md](tools/bot/README.md).

CI (`.github/workflows/pages.yml`) runs two jobs in parallel on every
push and pull request, lint + unit tests and build + playtest bot (Rust
build cache via `Swatinem/rust-cache`, Bun for the bot); a push to `main`
then deploys to GitHub Pages.

## Layout

```
crates/wedding-dash-wasm/
  src/lib.rs        entry point, canvas loop, pointer/keyboard input
  src/game/         the level simulation (guests, servers, chef, alerts, tutorials)
    mod.rs          constants, data types and the Game struct
    setup.rs        level construction, scoring and FX helpers
    tick.rs         per-frame update (timers, chef, alerts, goals)
    guest_update.rs per-guest state machine and desires
    servers.rs      task queue, pathing and server animation
    delivery.rs     deliveries and pickups
    seating.rs      seating, reseating, matches and dancing
    input.rs        pointer/keyboard handling and pause
    draw.rs         scene rendering (draw_fx.rs: balloons/particles,
                    hud.rs: HUD, dialogs.rs: pause/end of level,
                    anims.rs: sprite names, debug.rs: state dump)
    tutorial.rs, desires.rs, arcade.rs
  src/screens/      menus, players, level map, intro + wedding planning,
                    comics, shop, high scores
  src/ui/           canvas helpers and buttons (mod.rs), rich text and
                    .mvec glyph layout (text.rs), shared dialogs (dialogs.rs)
  src/bot_api.rs    cheatmode-only automation API for tools/bot
  src/assets.rs     asset resolution and lazy image loading
  src/audio.rs      WebAudio music and sound effects
  src/state.rs      screens, profiles and saves (localStorage), i18n
  src/data.rs       serde models for the game data
  data/             levels, animations and strings (JSON, baked into the build)
web/
  index.html        responsive shell (letterboxed 800×600, touch support, PWA manifest)
  sw.js             service worker (offline play)
  assets/           images, fonts and audio served statically
  pkg/              wasm-pack output (regenerated by the build)
tools/              development scripts and project notes
  bot/              headless playtest bot (see tools/bot/README.md)
.github/            CI: lint, tests and playtest bot, then GitHub Pages deployment (main)
```

## Saves

Profiles are stored in `localStorage` under the key
`wedding-dash-wasm-v1` (progress per level, upgrades, earnings,
language, volumes, mute, Endless high scores). Use **Save state** /
**Restore state** on the main menu to move a profile between devices,
or append `?save=<code>` to the game URL to import directly.

A `?test=1` URL parameter opens an isolated sandbox profile (all levels
completed, cheat shortcuts enabled) for trying out any level quickly;
it never touches the real save slot.
