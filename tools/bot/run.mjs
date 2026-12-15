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
//
// Needs a fresh wasm build in web/pkg (see README) and `npm install` here.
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

const browser = await puppeteer.launch({ executablePath: chrome, headless: true, args: ['--mute-audio'] });
async function play([venue, level]) {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e.message || e).split('\n')[0]));
  await page.evaluateOnNewDocument((s) => localStorage.setItem('wedding-dash-wasm-v1', JSON.stringify(s)), save);
  await page.goto(base, { waitUntil: 'load' });
  const t0 = Date.now();
  let res;
  try {
    res = await page.evaluate(async (venue, level, verbose, overflows, knobs) => {
      const m = await import('/pkg/wedding_dash_wasm.js');
      // wait for the game to boot (the bot API answers once the app exists)
      // (wd_state throws until init() resolves, then says 'disabled' until the app exists)
      const ready = () => { try { return JSON.parse(m.wd_state()).screen !== 'disabled'; } catch { return false; } };
      for (let i = 0; i < 400 && !ready(); i++) await new Promise((r) => setTimeout(r, 25));
      const brain = await import('/__bot/brain.js');
      return brain.playLevel(m, venue, level, { ...knobs, verbose, overflows });
    }, venue, level, verbose, overflows, knobs);
  } catch (e) {
    res = { venue, level, status: 'CRASH', why: String(e.message || e).split('\n')[0] };
  }
  await page.close();
  return { ...res, wall: ((Date.now() - t0) / 1000).toFixed(1), errors };
}

const results = [];
const queue = jobs.slice();
await Promise.all(Array.from({ length: Math.min(parallel, queue.length) }, async () => {
  while (queue.length) {
    const r = await play(queue.shift());
    results.push(r);
    const name = r.level ? `${r.venue}-${r.level}` : `e${r.venue}`;
    const sc = r.score !== undefined ? ` ${r.score}/${r.pass}${r.level && r.expert && r.score >= r.expert ? ' EXPERT' : ''}` : '';
    const gt = r.t ? ` game ${(r.t / 1000).toFixed(0)}s` : '';
    const up = r.level === 0 && r.upgrades !== undefined ? ` upgrades ${r.upgrades}` : '';
    console.log(`${name.padEnd(5)} ${r.status.padEnd(7)}${sc}${gt}${up} (wall ${r.wall}s)${r.errors.length ? ` ERRORS: ${r.errors.join(' | ')}` : ''}${r.why ? ` ${r.why}` : ''}${r.tut ? ` tut=${r.tut}` : ''}`);
    for (const o of r.overflows ?? []) console.log(`    overflow ${o}`);
    if (verbose && r.breakdown) console.log('   ', JSON.stringify(r.breakdown), '\n    chains:', r.chains);
    if (verbose && r.log) console.log(r.log.join('\n'));
  }
}));
await browser.close();
server.close();

const count = (st) => results.filter((r) => r.status === st).length;
const experts = results.filter((r) => r.level && r.expert && r.score >= r.expert).length;
console.log(`\n${results.length} levels: ${count('WIN')} won (${experts} expert), ${count('LOSE')} lost, ${results.length - count('WIN') - count('LOSE')} other, ` +
  `${results.filter((r) => r.errors.length).length} with JS errors`);
fs.writeFileSync(path.join(HERE, 'last-results.json'), JSON.stringify(results.map(({ log, ...r }) => r), null, 1));
process.exit(results.some((r) => r.errors.length || r.status === 'CRASH') ? 1 : 0);
