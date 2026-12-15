// Screenshot helper for visual checks: node shot.mjs <venue> <level> <out-dir>
// Captures a hovered guest and a guest held over a free chair.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import puppeteer from 'puppeteer-core';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WEB = path.resolve(HERE, '../../web');
const [venue, level, out] = [+process.argv[2] || 1, +process.argv[3] || 2, process.argv[4] || '.'];
const server = http.createServer((req, res) => {
  const url = decodeURIComponent(req.url.split('?')[0]);
  const file = path.join(WEB, url === '/' ? 'index.html' : url);
  fs.readFile(file, (e, d) => {
    if (e) return res.writeHead(404).end();
    const ext = path.extname(file);
    res.writeHead(200, { 'content-type': { '.js': 'text/javascript', '.wasm': 'application/wasm', '.html': 'text/html', '.json': 'application/json' }[ext] || 'application/octet-stream' }).end(d);
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const browser = await puppeteer.launch({ executablePath: chrome, headless: true, args: ['--mute-audio'] });
const page = await browser.newPage();
await page.setViewport({ width: 800, height: 600 });
const save = { lang: 'en', music_volume: 0, sfx_volume: 0, muted: true, current_player: 'Bot', cheatmode: true,
  players: [{ name: 'Bot', completed: {}, lifetime_earned: 0, spent: 0, upgrades: [], seen_intro_comic: true, rules_seen: [] }], arcade_scores: [] };
await page.evaluateOnNewDocument((s) => localStorage.setItem('wedding-dash-wasm-v1', JSON.stringify(s)), save);
await page.goto(`http://127.0.0.1:${server.address().port}/`, { waitUntil: 'networkidle0' });
const snap = async (name) => {
  await new Promise((r) => setTimeout(r, 400));
  await (await page.$('canvas')).screenshot({ path: path.join(out, `${name}.png`) });
};
const info = await page.evaluate(async (v, l) => {
  const m = await import('/pkg/wedding_dash_wasm.js');
  const ok = () => { try { return JSON.parse(m.wd_state()).screen !== 'disabled'; } catch { return false; } };
  while (!ok()) await new Promise((r) => setTimeout(r, 25));
  m.wd_freeze(true);
  m.wd_start(v, l, 3, 1);
  let s, g;
  for (let i = 0; i < 80 && !g; i++) {
    s = JSON.parse(m.wd_state());
    if (s.textbox) m.wd_click(...s.textbox);
    m.wd_advance(250);
    s = JSON.parse(m.wd_state());
    g = s.guests.find((g) => g.vis && g.desire === 0 && g.table < 0 && g.phase === -2);
  }
  const c = (b) => [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2];
  m.wd_move(...c(g.hb));
  window.__wd = { m, g, chair: s.chairs.find((ch) => ch.occ < 0), c };
  return { g: g.id };
}, venue, level);
await snap('hover');
await page.evaluate(() => { const { m, g, chair, c } = window.__wd; m.wd_press(...c(g.hb)); m.wd_move(chair.dx, chair.dy); });
await snap('drag');
console.log('guest', info.g, '->', out);
await browser.close();
server.close();
