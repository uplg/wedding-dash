// Playtest bot brain. Runs inside the game page (imported by run.mjs) and
// drives a level through the cheatmode bot API exported by the wasm module
// (crates/wedding-dash-wasm/src/bot_api.rs): it reads the full game state,
// decides, sends pointer actions, and advances game time itself, so a
// 5-minute wedding plays in a few seconds.

// game constants (crates/wedding-dash-wasm/src/game/mod.rs)
const D = { SIT: 0, GIFT: 1, APP: 2, DIN: 3, CAKE: 4, MUSIC: 5, DRINK: 6, RESEAT: 7, TISSUE: 8, COFFEE: 9, DANCE: 10, POSTCAKE: 13, MATCH: 16 };
const PHASE = { BETWEEN: -3, ACTIVE: -2, DONE: 11 };
const STATE = { PLAYING: 2, WIN: 3, LOSE: 4, CELEBRATE: 5, PAUSED: 13 };
// carried item name -> desire it satisfies
const CARRY_FOR = { app: D.APP, din: D.DIN, cake: D.CAKE, drink: D.DRINK };
// chef slot course (0 app, 1 dinner, 2 cake) -> desire
const COURSE_DESIRE = [D.APP, D.DIN, D.CAKE];

const center = (b) => [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2];

const frame = () => new Promise((r) => requestAnimationFrame(() => r()));
/** Click a drawn UI button (HUD, dialogs): those react to the page's real
 * pointer events during the frame loop, not to the bot API. */
async function uiClick(x, y) {
  const c = document.getElementById('game');
  const r = c.getBoundingClientRect();
  const at = { clientX: r.left + (x * r.width) / 800, clientY: r.top + (y * r.height) / 600, isPrimary: true, bubbles: true };
  c.dispatchEvent(new PointerEvent('pointerdown', at));
  await frame();
  c.dispatchEvent(new PointerEvent('pointerup', at));
  await frame();
  await frame();
}
// Endless HUD upgrade button (140,550 130x44) and first shop row (185,150 425x100)
const UPGRADE_BUTTON = [205, 572];
const SHOP_FIRST_ROW = [397, 200];

// Several click points per station: a waitress standing in front of a
// station takes the click (server selection), so aim away from them.
const STATION_POINTS = {
  couple: [[250, 165], [430, 165], [340, 170], [290, 75], [395, 75]], // HEADTABLE_RECT (237,57,206x124)
  dishbin: [[769, 396], [745, 360], [785, 430]],
  dj: [[745, 552], [700, 520], [790, 590]],
  wine: [[758, 295], [730, 270], [790, 330]],
};
function stationPoint(s, name) {
  const pts = STATION_POINTS[name];
  if (!pts) return s.stations[name];
  let best = pts[0];
  let bestD = -1;
  for (const p of pts) {
    const d = Math.min(...s.servers.map((v) => Math.hypot(v.x - p[0], v.y - 40 - p[1])));
    if (d > bestD) { bestD = d; best = p; }
  }
  return best;
}

// Seating rules, as in seat_guest() / match_eval() (game/seating.rs):
// matchEval(a, b): how b as a neighbour fits a's wish: 1 ok, -1 violates, 0 neutral/none
function matchEval(a, b) {
  if (!b) return 0;
  const m = a.match;
  if (m === -1 || m === b.type) return 1;
  if (m >= 20 && m < 100) return m - 20 !== b.type ? 1 : -1;
  return 0;
}
function matchScore(g, ch, ln, rn) {
  const m = g.match;
  if (m < 100) return matchEval(g, ln) + matchEval(g, rn);
  return m < 150 ? (m - 100 === ch.tid ? 1 : 0) : (m - 150 !== ch.tid ? 1 : 0);
}

/** Best chair for guest g, or null. Seating with match_score > 0 keeps the
 * seating chain (x2, x3... points); a waiting (pre-gift) neighbour who likes
 * g scores too; an unhappy activation resets the chain and angers g. */
function pickChair(s, g, guestsById) {
  const occ = new Map();
  for (const ch of s.chairs) if (ch.occ >= 0 && ch.occ !== g.id) occ.set(`${ch.ti}:${ch.ci}`, guestsById.get(ch.occ));
  const free = (ti, ci) => s.chairs.some((c) => c.ti === ti && c.ci === ci) && !occ.has(`${ti}:${ci}`);
  let best = null;
  for (const ch of s.chairs) {
    if (ch.occ >= 0 && ch.occ !== g.id) continue;
    if (s.tut && s.tut.rc >= 0 && ch.ci !== s.tut.rc) continue; // tutorial seat restriction
    const ln = occ.get(`${ch.ti}:${ch.ci - 1}`);
    const rn = occ.get(`${ch.ti}:${ch.ci + 1}`);
    const ms = matchScore(g, ch, ln, rn);
    const emptyAdj = (free(ch.ti, ch.ci - 1) ? 1 : 0) + (free(ch.ti, ch.ci + 1) ? 1 : 0);
    let score;
    if (ms > 0) score = 20 + 5 * ms;
    else if (g.match < 100 && emptyAdj > 0 && ms === 0) score = 2; // decided when a neighbour arrives
    else score = -30;
    for (const n of [ln, rn]) {
      if (!n || n.desire !== -1) continue; // only waiting (pre-gift) neighbours re-evaluate
      const e = matchEval(n, g);
      score += e > 0 ? 15 * e : e < 0 ? -30 : 0;
    }
    if (g.desire === D.RESEAT && g.table === ch.ti && g.chair === ch.ci) score -= 100; // must move
    if (!best || score > best.score) best = { ch, score };
  }
  return best;
}

export async function playLevel(m, venue, level, opts = {}) {
  const step = opts.stepMs ?? 120; // game ms between decisions
  const maxGameMs = opts.maxGameMs ?? 15 * 60 * 1000;
  const log = [];
  const say = (t, msg) => opts.verbose && log.push(`[${(t / 1000).toFixed(1)}s] ${msg}`);
  m.wd_freeze(true);
  if (opts.overflows) m.wd_overflow_check(true);
  if (!m.wd_start(venue, level, opts.planning ?? 3, opts.seed ?? venue * 100 + level)) return { venue, level, status: 'NOLEVEL' };
  if (opts.verbose) {
    // log clicks that the active waitress did not queue
    const raw = m;
    m = Object.assign({}, raw, {
      wd_click(x, y) {
        const before = JSON.parse(raw.wd_state());
        const q0 = before.servers[before.active].q;
        raw.wd_click(x, y);
        const after = JSON.parse(raw.wd_state());
        if (after.servers[after.active].q === q0) {
          const g = after.guests.find((g) => x >= g.hb[0] && x <= g.hb[2] && y >= g.hb[1] && y <= g.hb[3]);
          log.push(`  [${(after.time / 1000).toFixed(1)}s] click (${x | 0},${y | 0}) not queued${g ? ` over g${g.id} d=${g.desire} ph=${g.phase} an=${g.anim}` : ''}`);
        }
      },
    });
  }
  const pending = new Map(); // key -> game time it was ordered (avoid re-ordering)
  const recent = (key, t, ms) => pending.has(key) && t - pending.get(key) < ms;
  let s;
  let lastScore = -1;
  let upgradesTaken = 0;
  let lastChain = [0, -1];
  const chains = []; // finished chains "itemType x length", for tuning
  let lastProgressT = 0;
  for (let it = 0; ; it++) {
    s = JSON.parse(m.wd_state());
    if (s.screen !== 'game') return { venue, level, status: 'LEFT', screen: s.screen, log };
    const t = s.time;
    if (s.state === STATE.WIN || s.state === STATE.LOSE) break;
    if (t > maxGameMs) return { venue, level, status: 'TIMEOUT', score: s.score, pass: s.level.pass, t, upgrades: upgradesTaken, log };
    if (s.score !== lastScore) { lastScore = s.score; lastProgressT = t; }
    if (s.chain !== lastChain[0] || s.chain_kind !== lastChain[1]) {
      if (s.chain_kind !== lastChain[1] && lastChain[0] > 0) chains.push(`${lastChain[1]}x${lastChain[0]}`);
      lastChain = [s.chain, s.chain_kind];
    }
    if (s.state === STATE.CELEBRATE || s.paused) { m.wd_advance(500); continue; }
    if (it % 4 === 0 && t - lastProgressT > 90000) {
      return { venue, level, status: 'STALL', score: s.score, pass: s.level.pass, t, tut: s.tut?.cur, log };
    }

    // overflow sweep: let the page draw regularly (tutorial boxes, speech)
    if (opts.overflows && (s.textbox || it % 6 === 0)) await frame();

    // 1. dialogs / tutorial text boxes block everything else
    if (s.textbox) { m.wd_click(...s.textbox); m.wd_advance(step); continue; }

    // Endless: spend every reached goal on an upgrade (real UI clicks)
    if (s.level.arcade && !opts.noShop && (s.arcade.shop || s.arcade.goals > 0)) {
      if (!s.arcade.shop) await uiClick(...UPGRADE_BUTTON);
      const s2 = JSON.parse(m.wd_state());
      if (s2.arcade.shop) await uiClick(...SHOP_FIRST_ROW);
      const s3 = JSON.parse(m.wd_state());
      if (s3.arcade.shop) await uiClick(750, 578); // nothing left to pick: OK
      upgradesTaken = JSON.parse(m.wd_state()).arcade.taken;
      say(t, `arcade upgrade -> taken ${upgradesTaken}`);
      if (JSON.parse(m.wd_state()).arcade.goals === s.arcade.goals && !s3.arcade.shop) {
        // button did not respond: stop trying for this goal
        opts.noShop = true;
        say(t, 'upgrade button unreachable');
      }
      continue;
    }

    const guests = s.guests;
    const byId = new Map(guests.map((g) => [g.id, g]));
    const live = guests.filter((g) => g.vis && g.phase !== PHASE.DONE);

    // 2. Quinn: problems (bridesmaids, dog, cake, speaker, fire/bees) and
    //    tissue/coffee guests; she works in parallel with the waitress
    for (const a of s.alerts) {
      const key = `alert:${a.click}`;
      if (a.active && !recent(key, t, 6000)) {
        m.wd_click(...a.click); pending.set(key, t); say(t, `alert ${a.cat}`);
      }
    }

    // 2b. patience boosts: the confetti cannon (seated guests, every 60 s)
    //     and Quinn's champagne (standing guests, a few per level)
    const low = (g) => g.patmax > 0 && g.pat < g.patmax * 0.5;
    if (s.hint_ready && s.stations.cannon && live.filter((g) => g.table >= 0 && low(g)).length >= (opts.cannonAt ?? 2)) {
      m.wd_click(...s.stations.cannon);
      say(t, 'confetti cannon');
    }
    if (s.mood_boosts > 0 && !recent('champagne', t, 8000) &&
        live.filter((g) => g.table < 0 && g.desire !== D.DANCE && low(g)).length >= (opts.champagneAt ?? 1)) {
      m.wd_click(...s.stations.champagne);
      pending.set('champagne', t);
      say(t, 'champagne');
    }

    // 3. seating and reseating (drag & drop), one per decision step
    const toSeat = live
      .filter((g) => (g.desire === D.SIT && g.table < 0) || (g.desire === D.RESEAT && g.phase === PHASE.ACTIVE))
      .sort((a, b) => a.pat - b.pat);
    for (const g of toSeat) {
      const best = pickChair(s, g, byId);
      if (!best) continue;
      const [gx, gy] = center(g.hb);
      m.wd_drag(gx, gy, best.ch.dx, best.ch.dy);
      say(t, `seat g${g.id} -> t${best.ch.ti}c${best.ch.ci} (${best.score})`);
      break;
    }

    // 4. serving: plan a whole trip for every idle waitress (the last
    //    entry of s.servers is Quinn); switching works like the Space key
    const waitresses = s.servers.length - 1;
    for (let i = 0; i < waitresses; i++) {
      const w = s.servers[i];
      if (w.q !== 0 || w.busy) continue;
      let cur = JSON.parse(m.wd_state());
      for (let k = 0; k < waitresses && cur.active !== i; k++) {
        m.wd_switch();
        cur = JSON.parse(m.wd_state());
      }
      if (cur.active !== i) continue;
      planTrip(m, cur, cur.servers[i], live, pending, t, say, opts);
    }

    m.wd_advance(step);
  }
  if (opts.overflows) {
    m.wd_freeze(false);
    await frame(); await frame(); // the end dialog
  }
  return {
    overflows: opts.overflows ? JSON.parse(m.wd_overflows()) : undefined,
    venue, level,
    status: s.state === STATE.WIN ? 'WIN' : 'LOSE',
    score: s.score, pass: s.level.pass, expert: s.level.expert,
    t: s.time, breakdown: s.level.breakdown, chains: chains.join(' '), upgrades: upgradesTaken, log,
  };
}

function planTrip(m, s, srv, live, pending, t, say, opts) {
  const recent = (key, ms) => pending.has(key) && t - pending.get(key) < ms;
  const order = (key, fn) => { fn(); pending.set(key, t); };
  const wants = (d) => live
    .filter((g) => g.desire === d && g.phase === PHASE.ACTIVE && g.table >= 0 && !recent(`deliver:${g.id}`, 9000))
    .sort((a, b) => a.pat - b.pat);
  const hands = srv.carry.slice();
  const free = () => hands.filter((h) => h === null).length;
  const guestClick = (g) => m.wd_click(...center(g.hb));
  const st = s.stations;

  // items already in hand: deliver, carry on (gift/sheet), or bin
  for (let i = 0; i < 2; i++) {
    const h = hands[i];
    if (!h) continue;
    if (h === 'gift') { order(`couple:${i}`, () => m.wd_click(...stationPoint(s, 'couple'))); continue; }
    if (h === 'sheet') { order(`dj:${i}`, () => m.wd_click(...stationPoint(s, 'dj'))); continue; }
    const target = wants(CARRY_FOR[h])[0];
    if (target) { order(`deliver:${target.id}`, () => guestClick(target)); say(t, `deliver ${h} -> g${target.id}`); }
    else { order(`bin:${i}`, () => m.wd_click(...stationPoint(s, 'dishbin'))); say(t, `bin ${h}`); }
    hands[i] = 'used';
  }
  if (free() === 0) return;

  // candidate jobs, most urgent guest first
  const jobs = [];
  s.slots.forEach((slot, si) => {
    const d = COURSE_DESIRE[slot.c];
    if (s.ready[slot.c] > 0) for (const g of wants(d)) jobs.push({ g, kind: 'plate', slot, si });
  });
  for (const g of wants(D.GIFT)) jobs.push({ g, kind: 'gift' });
  for (const g of wants(D.MUSIC)) jobs.push({ g, kind: 'sheet' });
  if (st.wine) for (const g of wants(D.DRINK)) jobs.push({ g, kind: 'drink' });
  // Chains multiply points (2nd same item x2, 3rd x3...), so stay on one
  // kind: the running chain if it can continue, else the biggest group.
  // A guest close to getting angry still goes first.
  const ITEM_OF = { plate: (j) => [1, 2, 3][j.slot.c], gift: () => 4, sheet: () => 6, drink: () => 7 };
  const itemOf = (j) => ITEM_OF[j.kind](j);
  const counts = new Map();
  for (const j of jobs) counts.set(itemOf(j), (counts.get(itemOf(j)) ?? 0) + 1);
  // gifts (item 4) pay little and break food chains: only focus on them
  // when nothing else is waiting
  const groups = [...counts.entries()].filter(([k]) => k !== 4 || counts.size === 1);
  let focus = counts.has(s.chain_kind) && (s.chain_kind !== 4 || groups.length === 1)
    ? s.chain_kind
    : groups.sort((a, b) => b[1] - a[1])[0]?.[0];
  const urgent = (g) => g.patmax > 0 && g.pat < g.patmax * (opts.urgent ?? 0.4);
  const rank = (j) => (urgent(j.g) ? 0 : itemOf(j) === focus ? 1 : 2);
  jobs.sort((a, b) => rank(a) - rank(b) || a.g.pat - b.g.pat);
  // a trip mixing kinds breaks the chain: keep only the focus kind (and
  // urgent guests) unless --mix
  if (!opts.mix) {
    const keep = jobs.filter((j) => rank(j) < 2);
    if (keep.length) jobs.splice(0, jobs.length, ...keep);
  }

  const usedGuests = new Set();
  const usedPlates = new Map(); // course -> plates claimed this trip
  const deliveries = [];
  for (const j of jobs) {
    if (free() === 0) break;
    if (usedGuests.has(j.g.id)) continue;
    if (j.kind === 'plate') {
      const c = j.slot.c;
      if ((usedPlates.get(c) ?? 0) >= s.ready[c]) continue;
      usedPlates.set(c, (usedPlates.get(c) ?? 0) + 1);
      m.wd_click(j.slot.x, j.slot.y);
    } else if (j.kind === 'drink') {
      m.wd_click(...stationPoint(s, 'wine'));
    }
    // gift / music sheet: picked up from the guest by the delivery click
    hands[hands.indexOf(null)] = j.kind;
    usedGuests.add(j.g.id);
    deliveries.push(j);
  }
  for (const j of deliveries) {
    order(`deliver:${j.g.id}`, () => m.wd_click(...center(j.g.hb)));
    say(t, `${j.kind} -> g${j.g.id}`);
  }
  // gifts and sheets then go to the couple table / DJ
  if (deliveries.some((j) => j.kind === 'gift')) m.wd_click(...stationPoint(s, 'couple'));
  if (deliveries.some((j) => j.kind === 'sheet')) m.wd_click(...stationPoint(s, 'dj'));
}
