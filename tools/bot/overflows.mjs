// Text-overflow sweep: every screen, every level intro / planning / end
// dialog (win, lose, expert), every shop, in English and French. The game
// reports each text that does not fit its box or button (cheatmode-only
// detector in ui/). In-game texts (tutorials, speech) are covered by
// `node run.mjs all --overflows`.
//   node overflows.mjs            exit code 1 if anything overflows
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import puppeteer from 'puppeteer-core';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WEB = path.resolve(HERE, '../../web');
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json' };
const server = http.createServer((req, res) => {
  const url = decodeURIComponent(req.url.split('?')[0]);
  const file = path.join(WEB, url === '/' ? 'index.html' : url);
  if (!file.startsWith(WEB)) return res.writeHead(403).end();
  fs.readFile(file, (e, d) => (e ? res.writeHead(404).end() : res.writeHead(200, { 'content-type': MIME[path.extname(file)] || 'application/octet-stream' }).end(d)));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const browser = await puppeteer.launch({ executablePath: chrome, headless: true, args: ['--mute-audio'] });

// [label, screen, a, b]; 'level:<overlay>' starts level (a, b) first
const targets = [];
for (const s of ['menu', 'players', 'name', 'credits', 'scores', 'gameover', 'goodbye', 'arcade']) targets.push([s, s, 0, 0]);
for (let i = 0; i < 4; i++) targets.push([`comic${i}`, 'comic', i, 0], [`help${i}`, 'help', i, 0]);
for (let v = 1; v <= 5; v++) {
  targets.push([`metamap${v}`, 'metamap', v, 0], [`shop${v}`, 'shop', v, 1]);
  for (let l = 0; l <= 10; l++) {
    if (l) targets.push([`intro${v}-${l}`, 'intro', v, l], [`planning${v}-${l}`, 'planning', v, l]);
    for (const o of ['win', 'lose', 'expert', 'pause']) targets.push([`${o}${v}-${l}`, `level:${o}`, v, l]);
  }
}

let total = 0;
for (const lang of ['en', 'fr']) {
  const page = await browser.newPage();
  await page.setViewport({ width: 800, height: 600 });
  const save = { lang, music_volume: 0, sfx_volume: 0, muted: true, current_player: 'Quinn', cheatmode: true, arcade_scores: [['Quinn', 12340, 2]],
    players: [{ name: 'Quinn', completed: { 1: { 1: 900 } }, lifetime_earned: 900, spent: 0, upgrades: [], seen_intro_comic: true, rules_seen: [] }] };
  await page.evaluateOnNewDocument((s) => localStorage.setItem('wedding-dash-wasm-v1', JSON.stringify(s)), save);
  await page.goto(`http://127.0.0.1:${server.address().port}/`, { waitUntil: 'networkidle0' });
  const found = await page.evaluate(async (targets) => {
    const m = await import('/pkg/wedding_dash_wasm.js');
    const ok = () => { try { return JSON.parse(m.wd_state()).screen !== 'disabled'; } catch { return false; } };
    while (!ok()) await new Promise((r) => setTimeout(r, 25));
    const frames = (n) => new Promise((r) => { const f = () => (--n ? requestAnimationFrame(f) : r()); requestAnimationFrame(f); });
    m.wd_overflow_check(true);
    const out = {};
    for (const [label, screen, a, b] of targets) {
      m.wd_freeze(false);
      if (screen.startsWith('level:')) {
        if (!m.wd_start(a, b, 3, 1)) continue;
        m.wd_freeze(true);
        m.wd_goto(screen.slice(6), 0, 0);
      } else if (!m.wd_goto(screen, a, b)) continue;
      await frames(3);
      const o = JSON.parse(m.wd_overflows());
      for (const line of o) (out[line] ||= []).push(label);
    }
    return out;
  }, targets);
  const lines = Object.entries(found);
  total += lines.length;
  console.log(`\n== ${lang}: ${lines.length} overflowing texts`);
  for (const [line, where] of lines) console.log(`  ${line}   [${where.slice(0, 6).join(' ')}${where.length > 6 ? ` +${where.length - 6}` : ''}]`);
  await page.close();
}
await browser.close();
server.close();
process.exit(total ? 1 : 0);
