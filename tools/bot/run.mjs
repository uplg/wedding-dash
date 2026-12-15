// Playtest bot runner: serves web/ itself, opens headless Chrome, and plays
// levels through brain.js at accelerated speed.
//
//   node tools/bot/run.mjs 1-1 2-5          specific levels
//   node tools/bot/run.mjs v3               all of venue 3
//   node tools/bot/run.mjs all              the 50 career weddings
//   node tools/bot/run.mjs e2               Endless Reception, venue 2
//   options: --parallel N (default 4)  --verbose  --chrome PATH
//            --upgrades all|none|N (owned upgrades, default all)
//            --overflows (report texts that do not fit, see overflows.mjs)
//            --lang en|fr (game language, default en)
//            --set k=v,... (brain.js strategy knobs, e.g. urgent=0.1)
//            --search N (try up to N strategy variants per level for expert;
//                        winners are saved to expert-knobs.json)
//            --best (replay the saved winning variant of each level)
//
// Needs a fresh wasm build in web/pkg (see README) and `bun install` here.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import puppeteer from 'puppeteer-core';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WEB = path.resolve(HERE, '../../web');
const argv = process.argv.slice(2);
const opt = (name, def) => {
  const i = argv.indexOf(name);
  if (i < 0) return def;
  const v = argv[i + 1];
  argv.splice(i, 2);
  return v;
};
const flag = (name) => {
  const i = argv.indexOf(name);
  if (i >= 0) argv.splice(i, 1);
  return i >= 0;
};
const parallel = parseInt(opt('--parallel', '4'), 10);
const chrome = opt('--chrome', process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome');
const verbose = flag('--verbose');
// also collect text-overflow reports while playing (slower: real frames)
const overflows = flag('--overflows');
const lang = opt('--lang', 'en');
// --search N: per level, try up to N strategy variants until one reaches
// the expert score (same game seed: it searches a strategy, not luck)
const search = parseInt(opt('--search', '0'), 10);
// expert-knobs.json: the variant --search found per level; --best replays them
const KNOBS_FILE = path.join(HERE, 'expert-knobs.json');
const useBest = flag('--best');
const bestKnobs = fs.existsSync(KNOBS_FILE) ? JSON.parse(fs.readFileSync(KNOBS_FILE, 'utf8')) : {};
// strategy knobs for brain.js: --set urgent=0.1,holdUrgent=0.3
const knobs = Object.fromEntries((opt('--set', '') || '').split(',').filter(Boolean).map((kv) => {
  const [k, v] = kv.split('=');
  return [k, v === 'true' ? true : v === 'false' ? false : Number(v)];
}));
// upgrades owned by the bot profile: all (default), none, or a count (first N ids)
const upgradesArg = opt('--upgrades', 'all');
const upgrades = upgradesArg === 'none' ? [] : Array.from({ length: upgradesArg === 'all' ? 32 : +upgradesArg }, (_, i) => i + 1);

const jobs = [];
for (const a of argv.length ? argv : ['all']) {
  if (a === 'all') for (let v = 1; v <= 5; v++) for (let l = 1; l <= 10; l++) jobs.push([v, l]);
  else if (/^v\d$/.test(a)) for (let l = 1; l <= 10; l++) jobs.push([+a[1], l]);
  else if (/^e\d$/.test(a)) jobs.push([+a[1], 0]);
  else if (/^\d+-\d+$/.test(a)) jobs.push(a.split('-').map(Number));
  else { console.error(`unknown level spec: ${a}`); process.exit(2); }
}

// --- static server for web/ (+ the brain module) ---
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm',
  '.json': 'application/json', '.png': 'image/png', '.jpg': 'image/jpeg', '.m4a': 'audio/mp4', '.css': 'text/css' };
const server = http.createServer((req, res) => {
  const url = decodeURIComponent(req.url.split('?')[0]);
  const file = url === '/__bot/brain.js' ? path.join(HERE, 'brain.js') : path.join(WEB, url === '/' ? 'index.html' : url);
  if (!file.startsWith(WEB) && !file.startsWith(HERE)) { res.writeHead(403).end(); return; }
  fs.readFile(file, (err, data) => {
    if (err) { res.writeHead(404).end(); return; }
    res.writeHead(200, { 'content-type': MIME[path.extname(file)] || 'application/octet-stream' }).end(data);
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${server.address().port}/`;

// a profile with every level unlocked, no upgrades, cheatmode (bot API) on
const save = {
  lang, music_volume: 0, sfx_volume: 0, muted: true, current_player: 'Bot', cheatmode: true,
  players: [{ name: 'Bot', completed: {}, lifetime_earned: 0, spent: 0, upgrades, seen_intro_comic: true, rules_seen: [] }],
  arcade_scores: [],
};

// pages run side by side: keep background tabs at full speed (the Endless
// shop clicks wait for animation frames, which background tabs skip)
const browser = await puppeteer.launch({
  executablePath: chrome,
  headless: true,
  args: ['--mute-audio', '--disable-background-timer-throttling', '--disable-backgrounding-occluded-windows', '--disable-renderer-backgrounding'],
});
function variants(n) {
  const axes = {
    gatherMs: [6000, 3000, 10000, 0], urgent: [0.12, 0.05, 0.2], holdUrgent: [0.35, 0.2, 0.5],
    waitUrgent: [0.4, 0.25, 0.6], seatWait: [1.1, 0.4], lookahead: [true, false], step: [120, 80],
    giftBase: [10, 40, 2], minGroup: [3, 1, 2],
  };
  const out = [{}];
  for (const [k, vals] of Object.entries(axes)) for (const v of vals.slice(1)) out.push({ [k]: v });
  let x = 12345; // deterministic pseudo-random combinations after that
  const rnd = (m) => { x = (x * 1103515245 + 12345) % 2147483648; return x % m; };
  while (out.length < n) {
    const c = {};
    for (const [k, vals] of Object.entries(axes)) c[k] = vals[rnd(vals.length)];
    out.push(c);
  }
  return out.slice(0, n);
}

async function play(job, worker) {
  const key = `${job[0]}-${job[1]}`;
  if (useBest && bestKnobs[key]) {
    const r = await playOnce(job, { ...knobs, ...bestKnobs[key] }, worker);
    r.knobs = bestKnobs[key];
    return r;
  }
  if (!search || job[1] === 0) return playOnce(job, knobs, worker);
  let best = null;
  for (const v of variants(search)) {
    const r = await playOnce(job, { ...knobs, ...v }, worker);
    r.knobs = v;
    if (!best || (r.score ?? -1) > (best.score ?? -1) || r.errors.length) best = r;
    if (r.errors.length || (r.expert && r.score >= r.expert)) break;
  }
  return best;
}

// One page per worker, reused across levels: wd_start resets the level
// (seed, clock), so only a page that hit a JS error is thrown away.
async function openPage() {
  // own browser context = own window: every worker's page stays visible
  // (a background tab gets no animation frames, which UI clicks need)
  const context = await browser.createBrowserContext();
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e.message || e).split('\n')[0]));
  await page.evaluateOnNewDocument((s) => localStorage.setItem('wedding-dash-wasm-v1', JSON.stringify(s)), save);
  await page.goto(base, { waitUntil: 'load' });
  await page.evaluate(async () => {
    window.__m = await import('/pkg/wedding_dash_wasm.js');
    // wd_state throws until init() resolves, then says 'disabled' until the app exists
    const ready = () => { try { return JSON.parse(window.__m.wd_state()).screen !== 'disabled'; } catch { return false; } };
    for (let i = 0; i < 400 && !ready(); i++) await new Promise((r) => setTimeout(r, 25));
    window.__brain = await import('/__bot/brain.js');
  });
  return { page, errors };
}

async function playOnce([venue, level], knobs, worker) {
  if (!worker.tab) worker.tab = await openPage();
  const { page, errors } = worker.tab;
  errors.length = 0;
  const t0 = Date.now();
  let res;
  try {
    res = await page.evaluate(
      (venue, level, opts, save) => {
        window.__m.wd_set_save(save); // same starting profile for every level
        return window.__brain.playLevel(window.__m, venue, level, opts);
      },
      venue, level, { ...knobs, verbose, overflows }, JSON.stringify(save),
    );
  } catch (e) {
    res = { venue, level, status: 'CRASH', why: String(e.message || e).split('\n')[0] };
  }
  const errs = [...errors];
  if (errs.length || res.status === 'CRASH') {
    // a panic poisons the wasm instance: start the next level on a fresh page
    await page.browserContext().close();
    worker.tab = null;
  }
  return { ...res, wall: ((Date.now() - t0) / 1000).toFixed(1), errors: errs };
}

const results = [];
const queue = jobs.slice();
await Promise.all(Array.from({ length: Math.min(parallel, queue.length) }, async () => {
  const worker = { tab: null };
  while (queue.length) {
    const r = await play(queue.shift(), worker);
    results.push(r);
    const name = r.level ? `${r.venue}-${r.level}` : `e${r.venue}`;
    const sc = r.score !== undefined ? ` ${r.score}/${r.pass}${r.level && r.expert && r.score >= r.expert ? ' EXPERT' : ''}` : '';
    const gt = r.t ? ` game ${(r.t / 1000).toFixed(0)}s` : '';
    const up = r.level === 0 && r.upgrades !== undefined ? ` upgrades ${r.upgrades}` : '';
    const kn = r.knobs && Object.keys(r.knobs).length ? ` knobs ${JSON.stringify(r.knobs)}` : '';
    console.log(`${name.padEnd(5)} ${r.status.padEnd(7)}${sc}${gt}${up}${kn} (wall ${r.wall}s)${r.errors.length ? ` ERRORS: ${r.errors.join(' | ')}` : ''}${r.why ? ` ${r.why}` : ''}${r.tut ? ` tut=${r.tut}` : ''}`);
    for (const o of r.overflows ?? []) console.log(`    overflow ${o}`);
    if (verbose && r.breakdown) console.log('   ', JSON.stringify(r.breakdown), '\n    chains:', r.chains);
    if (verbose && r.log) console.log(r.log.join('\n'));
  }
}));
await browser.close();
server.close();

if (search) {
  for (const r of results) if (r.level && r.expert && r.score >= r.expert) bestKnobs[`${r.venue}-${r.level}`] = r.knobs ?? {};
  const sorted = Object.fromEntries(Object.keys(bestKnobs).sort((a, b) => a.localeCompare(b, 'en', { numeric: true })).map((k) => [k, bestKnobs[k]]));
  fs.writeFileSync(KNOBS_FILE, JSON.stringify(sorted, null, 1) + '\n');
}
const count = (st) => results.filter((r) => r.status === st).length;
const experts = results.filter((r) => r.level && r.expert && r.score >= r.expert).length;
console.log(`\n${results.length} levels: ${count('WIN')} won (${experts} expert), ${count('LOSE')} lost, ${results.length - count('WIN') - count('LOSE')} other, ` +
  `${results.filter((r) => r.errors.length).length} with JS errors`);
fs.writeFileSync(path.join(HERE, 'last-results.json'), JSON.stringify(results.map(({ log, ...r }) => r), null, 1));
process.exit(results.some((r) => r.errors.length || r.status === 'CRASH') ? 1 : 0);
