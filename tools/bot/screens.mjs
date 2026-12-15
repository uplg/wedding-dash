// Visual sweep: screenshots of every screen and level overlay, in English
// and French, for a quick look at layout/text problems.
//   node screens.mjs [out-dir]        (default ./screens)
// Needs a fresh wasm build in web/pkg and `npm install` here.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import puppeteer from 'puppeteer-core';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WEB = path.resolve(HERE, '../../web');
const OUT = path.resolve(process.argv[2] || path.join(HERE, 'screens'));
fs.mkdirSync(OUT, { recursive: true });

// [file name, screen, a, b] or [name, 'level', venue, level, gameMs, overlay]
const SHOTS = [
  ['menu', 'menu'], ['players', 'players'], ['name', 'name'],
  ['comic0', 'comic', 0], ['comic1', 'comic', 1], ['comic2', 'comic', 2], ['comic3', 'comic', 3],
  ['metamap1', 'metamap', 1], ['metamap3', 'metamap', 3], ['metamap5', 'metamap', 5], ['arcade', 'arcade', 2],
  ['intro1-1', 'intro', 1, 1], ['planning1-2', 'planning', 1, 2], ['planning4-6', 'planning', 4, 6],
  ['shop', 'shop', 2, 3], ['help0', 'help', 0], ['help1', 'help', 1], ['help2', 'help', 2], ['help3', 'help', 3],
  ['credits', 'credits'], ['scores', 'scores'], ['gameover', 'gameover'], ['goodbye', 'goodbye'],
  ['level1-1', 'level', 1, 1, 4000], ['level2-5', 'level', 2, 5, 60000], ['level5-9', 'level', 5, 9, 90000],
  ['pause', 'level', 3, 4, 20000, 'pause'], ['win', 'level', 2, 2, 30000, 'win'], ['expert', 'level', 2, 3, 30000, 'expert'], ['lose', 'level', 4, 3, 30000, 'lose'],
  ['endless', 'level', 3, 0, 60000], ['endless-shop', 'level', 3, 0, 20000, 'arcadeshop'],
];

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

for (const lang of ['en', 'fr']) {
  const page = await browser.newPage();
  await page.setViewport({ width: 800, height: 600 });
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e.message || e).split('\n')[0]));
  const save = {
    lang, music_volume: 0, sfx_volume: 0, muted: true, current_player: 'Quinn', cheatmode: true, arcade_scores: [['Quinn', 12340, 2], ['Flo', 9870, 1]],
    players: [{ name: 'Quinn', completed: { 1: { 1: 900, 2: 1500, 3: 3000 } }, lifetime_earned: 5400, spent: 0, upgrades: [1, 3, 5], seen_intro_comic: true, rules_seen: [] }],
  };
  await page.evaluateOnNewDocument((s) => localStorage.setItem('wedding-dash-wasm-v1', JSON.stringify(s)), save);
  await page.goto(`http://127.0.0.1:${server.address().port}/`, { waitUntil: 'networkidle0' });
  await page.evaluate(async () => {
    window.m = await import('/pkg/wedding_dash_wasm.js');
    const ok = () => { try { return JSON.parse(window.m.wd_state()).screen !== 'disabled'; } catch { return false; } };
    while (!ok()) await new Promise((r) => setTimeout(r, 25));
  });
  for (const [file, screen, a = 0, b = 0, ms = 0, overlay] of SHOTS) {
    await page.evaluate((screen, a, b, ms, overlay) => {
      const m = window.m;
      m.wd_freeze(false);
      if (screen !== 'level') return m.wd_goto(screen, a, b);
      m.wd_freeze(true);
      m.wd_start(a, b, 3, 7);
      // play a little with the bot-free basics: dismiss boxes, seat arrivals
      for (let t = 0; t < ms; t += 250) {
        const s = JSON.parse(m.wd_state());
        if (s.screen !== 'game') break;
        if (s.textbox) m.wd_click(...s.textbox);
        const g = s.guests.find((g) => g.vis && g.desire === 0 && g.table < 0 && g.phase === -2);
        const ch = g && s.chairs.find((c) => c.occ < 0 && (!s.tut || s.tut.rc < 0 || c.ci === s.tut.rc));
        if (g && ch) m.wd_drag((g.hb[0] + g.hb[2]) / 2, (g.hb[1] + g.hb[3]) / 2, ch.dx, ch.dy);
        m.wd_advance(250);
      }
      if (overlay) m.wd_goto(overlay, 0, 0);
      return true;
    }, screen, a, b, ms, overlay ?? null);
    await new Promise((r) => setTimeout(r, 700)); // lazy images + a few frames
    await (await page.$('canvas')).screenshot({ path: path.join(OUT, `${lang}-${file}.png`) });
  }
  console.log(`${lang}: ${SHOTS.length} screens${errors.length ? ` ERRORS: ${errors.join(' | ')}` : ''}`);
  await page.close();
}
await browser.close();
server.close();
console.log(`-> ${OUT}`);
