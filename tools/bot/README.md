# Playtest bot

Plays career weddings (and Endless Reception) headlessly, much faster than
real time, to catch crashes and gameplay regressions.

```sh
# once: build the wasm into web/pkg (see the main README), then
cd tools/bot && bun install

bun run.mjs all                 # the 50 career weddings (~20 s)
bun run.mjs v3 1-1 e2           # venue 3, level 1-1, Endless venue 2
bun run.mjs 2-5 --verbose       # score breakdown, chains and every action
```

Visual sweep: `bun screens.mjs [out-dir]` captures every screen and level
overlay (menus, comics, map, planning, shop, help, scores, pause, end
dialogs, Endless shop) in English and French, through the cheatmode-only
`wd_goto` API.

Input check: `bun touch.mjs` sends real pointer events (two fingers, right
click) and hides the page: a second finger must neither move nor drop a
dragged guest, and a hidden page pauses the level. Each step waits for its
event to have gone through the game's handlers, not for a delay.

Options: `--parallel N` (default 4), `--upgrades all|none|N` (owned upgrades,
default all), `--chrome PATH` (or `CHROME=`), `--set k=v,...` (strategy
knobs), `--search N`, `--best`, `--lang fr`, `--overflows`. Results also go to
`last-results.json`; the exit code is non-zero if any level hit a JS error
(a Rust panic shows up as one).

## How it works

- `crates/wedding-dash-wasm/src/bot_api.rs` exports a small automation API
  from the wasm module: `wd_start`, `wd_state` (full JSON game state),
  `wd_advance(ms)`, `wd_click`, `wd_drag`... Every call is a no-op unless the
  save has `cheatmode` on, so players never see it.
- `run.mjs` serves `web/`, seeds a cheatmode profile, opens headless Chrome
  and runs `brain.js` inside the page.
- `brain.js` freezes the real-time loop and alternates decisions with
  `wd_advance(120)`: clear tutorial boxes, send Quinn to every problem, seat
  and reseat guests on the chair that best fits their wish and their
  neighbours', and plan the waitress's trips (plates, drinks, gifts, song
  requests) to keep same-item chains going. Chairs are scored with the
  game's own seating rules (match_score > 0 keeps the seating combo), the
  confetti cannon and Quinn's champagne are used when patience runs low, and
  in Endless every reached goal is spent in the upgrade dialog through real
  pointer events (those buttons are drawn UI, not game hit-tests).

Runs are reproducible: each level uses a fixed seed and the bot owns the
clock, so a pure refactor must give byte-identical results (compare
`last-results.json` before/after).

Current level of play (all upgrades): every one of the 50 weddings is won
at the **expert** score. With the default strategy 38 are expert in one
try; `--search N` tries up to N strategy variants per level (same game
seed) and saved the winners in `expert-knobs.json`, which `--best` replays
(`bun run.mjs all --best` -> 50/50 expert in ~20 s; CI runs it).
Each worker reuses one page (own browser context) and resets the profile
before every level (`wd_set_save`). Node works too (`node run.mjs ...`). Endless
receptions last 8 to 11 minutes and pass up to five goals.

Strategy, in short: all waitresses serve one item type at a time and keep
it while anyone wants it or is about to (chains pay n x base for the n-th
delivery in a row); a new chain waits a few seconds for the next wave to
join it; song requests (no chain) fill free hands; seating picks the best
(guest, chair) pair of the whole queue with the game's own rules.

Pointer actions go through the game's real input handlers
(`on_mouse_down/move/up`), so hit-testing bugs show up as stalls.
