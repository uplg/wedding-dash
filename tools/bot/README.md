# Playtest bot

Plays career weddings (and Endless Reception) headlessly, much faster than
real time, to catch crashes and gameplay regressions.

```sh
# once: build the wasm into web/pkg (see the main README), then
cd tools/bot && npm install

node run.mjs all                 # the 50 career weddings (~20 s)
node run.mjs v3 1-1 e2           # venue 3, level 1-1, Endless venue 2
node run.mjs 2-5 --verbose       # score breakdown, chains and every action
```

Options: `--parallel N` (default 4), `--upgrades all|none|N` (owned upgrades,
default all), `--chrome PATH` (or `CHROME=`). Results also go to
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
  requests) to keep same-item chains going.

Pointer actions go through the game's real input handlers
(`on_mouse_down/move/up`), so hit-testing bugs show up as stalls.
