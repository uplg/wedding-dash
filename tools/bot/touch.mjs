// Touch and pointer handling, with real browser input events (not the bot
// API): a tap presses a menu button, a second finger must neither move
// nor drop a dragged guest, a right click must not start a press, and a
// hidden page pauses the level.
// Every step waits for the pointer event itself to have gone through the
// game's handlers: no timing assumptions.
//   bun touch.mjs                exit code 1 if a check fails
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
const page = await browser.newPage();
await page.setViewport({ width: 800, height: 600, hasTouch: true });
const errors = [];
page.on('pageerror', (e) => errors.push(String(e.message || e).split('\n')[0]));
const save = { lang: 'en', music_volume: 0, sfx_volume: 0, muted: true, current_player: 'Bot', cheatmode: true, arcade_scores: [],
  players: [{ name: 'Bot', completed: {}, lifetime_earned: 0, spent: 0, upgrades: [], seen_intro_comic: true, rules_seen: [] }] };
// seeded once per tab: the save-code check below reloads the page and must
// find what the game restored, not this profile again
await page.evaluateOnNewDocument((s) => {
  if (sessionStorage.getItem('wd-seeded')) return;
  sessionStorage.setItem('wd-seeded', '1');
  localStorage.setItem('wedding-dash-wasm-v1', JSON.stringify(s));
}, save);
await page.goto(`http://127.0.0.1:${server.address().port}/`, { waitUntil: 'load' });
await page.evaluate(async () => {
  window.__m = await import('/pkg/wedding_dash_wasm.js');
  const ready = () => { try { return JSON.parse(window.__m.wd_state()).screen !== 'disabled'; } catch { return false; } };
  while (!ready()) await new Promise((r) => requestAnimationFrame(r));
});

// Run `action` (which makes the browser dispatch one `type` event) and
// return once that event has bubbled to the window, i.e. after the game's
// own listeners (registered earlier, on the canvas and the window) ran.
async function after(type, action) {
  await page.evaluate((type) => {
    window.__seen = new Promise((r) => window.addEventListener(type, () => r(), { once: true }));
  }, type);
  await action();
  await page.evaluate(() => window.__seen);
}
const state = () => page.evaluate(() => JSON.parse(window.__m.wd_state()));

let failed = 0;
function check(label, ok, detail = '') {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${label}${detail ? `  ${detail}` : ''}`);
  if (!ok) failed++;
}

// a tap on a menu button: buttons light up under the pointer and take the
// click on release, and after a touch nothing stays hovered. The tap must
// land in the frame that draws the button: wait for that frame.
const frame = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => r())));
async function tap(x, y) {
  let t;
  await after('pointerdown', async () => { t = await page.touchscreen.touchStart(x, y); });
  await frame();
  await after('pointerup', () => t.end());
  await frame();
}
await page.evaluate(() => window.__m.wd_goto('intro', 1, 1));
await frame();
await tap(330, 570); // "Let's plan a wedding!" (190,538 284x70)
check('tap on "Let\'s plan a wedding!" opens the planning', (await state()).screen === 'planning', (await state()).screen);

// a level with the clock frozen (nothing moves but what the pointers do),
// advanced until a guest waits in the queue
await page.evaluate(() => window.__m.wd_start(2, 3, 3, 7));
let guest = null;
for (let i = 0; i < 400 && !guest; i++) {
  await page.evaluate(() => window.__m.wd_advance(500));
  guest = (await state()).guests.find((g) => g.vis && g.table < 0 && g.desire === 0 && g.click);
}
if (!guest) { console.error('no queued guest'); process.exit(2); }
const where = async () => { const g = (await state()).guests.find((x) => x.id === guest.id); return [g.x, g.y]; };
const home = await where();
const [gx, gy] = guest.click;
const same = (a, b) => a[0] === b[0] && a[1] === b[1];
// the dragged guest hangs 31 px below the pointer (free spots: no chair there)
const SPOT1 = [200, 480], SPOT2 = [250, 480];
const under = ([x, y]) => [x, y + 31];

// right click: no press, no drag
await after('pointerdown', () => page.mouse.move(gx, gy).then(() => page.mouse.down({ button: 'right' })));
await after('pointermove', () => page.mouse.move(...SPOT1));
check('right click does not pick a guest up', same(await where(), home));
await after('pointerup', () => page.mouse.up({ button: 'right' }));

// first finger drags the guest
let a;
await after('pointerdown', async () => { a = await page.touchscreen.touchStart(gx, gy); });
await after('pointermove', () => a.move(...SPOT1));
check('first finger drags the guest', same(await where(), under(SPOT1)), JSON.stringify(await where()));

// second finger: press, move, lift; the drag must not notice
let b;
await after('pointerdown', async () => { b = await page.touchscreen.touchStart(100, 100); });
await after('pointermove', () => b.move(600, 150));
check('second finger does not move the dragged guest', same(await where(), under(SPOT1)), JSON.stringify(await where()));
await after('pointerup', () => b.end());
check('second finger lifting does not drop the guest', same(await where(), under(SPOT1)), JSON.stringify(await where()));
await after('pointermove', () => a.move(...SPOT2));
check('first finger still drags after that', same(await where(), under(SPOT2)), JSON.stringify(await where()));

// first finger lifts away from any chair: back to the queue
await after('pointerup', () => a.end());
check('lifting the first finger drops the guest (back in the queue)', same(await where(), home), JSON.stringify(await where()));

// a new touch works (no pointer left stuck)
let c;
await after('pointerdown', async () => { c = await page.touchscreen.touchStart(gx, gy); });
await after('pointermove', () => c.move(...SPOT2));
check('a new touch drags again', same(await where(), under(SPOT2)), JSON.stringify(await where()));

// page hidden mid-drag (app switch, screen lock): the press is dropped and
// the running level pauses itself. Dispatched synchronously: no wait.
await page.evaluate(() => window.__m.wd_freeze(false));
const hide = (hidden) => page.evaluate((hidden) => {
  Object.defineProperty(document, 'hidden', { configurable: true, get: () => hidden });
  document.dispatchEvent(new Event('visibilitychange'));
}, hidden);
await hide(true);
check('hidden page drops the press', same(await where(), home), JSON.stringify(await where()));
check('hidden page pauses the level', (await state()).paused === true);
await hide(false);
await after('pointerup', () => c.end()); // the finger of the interrupted drag
check('still paused when the page is back', (await state()).paused === true);

// near-miss taps (fingers land low): the skirt under a plate takes that
// plate, not the first one available, and the table in front of a seated
// guest counts as the guest
await page.evaluate(() => { window.__m.wd_freeze(true); window.__m.wd_start(2, 3, 3, 7); });
const advanceUntil = async (ok, steps = 200) => {
  for (let i = 0; i < steps; i++) {
    const s = await state();
    if (ok(s)) return s;
    await page.evaluate(() => window.__m.wd_advance(120));
  }
  return state();
};
const carried = (s) => s.servers[s.active].carry;
let lv = await advanceUntil((s) => s.ready[2] > 0 && !s.textbox);
const cake = lv.slots.find((sl) => sl.c === 2);
await page.evaluate((x, y) => window.__m.wd_click(x, y), cake.x, cake.y + 45);
lv = await advanceUntil((s) => carried(s).some(Boolean) || !s.servers[s.active].busy && s.servers[s.active].q === 0 && s.time > lv.time + 500);
check('a tap on the skirt under a cake takes the cake', carried(lv).includes('cake'), JSON.stringify(carried(lv)));
lv = await advanceUntil((s) => s.guests.some((g) => g.vis && g.table < 0 && g.desire === 0));
const queued = lv.guests.find((g) => g.vis && g.table < 0 && g.desire === 0);
const chair = lv.chairs.find((c) => c.occ < 0);
await page.evaluate((a, b, c, d) => window.__m.wd_drag(a, b, c, d), ...queued.click, chair.dx, chair.dy);
lv = await advanceUntil((s) => s.guests[queued.id].desire === 1 && s.guests[queued.id].phase === -2);
const seated = lv.guests[queued.id];
await page.evaluate((x, y) => window.__m.wd_click(x, y), seated.x, seated.y + 26);
lv = await advanceUntil((s) => carried(s).includes('gift'), 120);
check('a tap on the table in front of a guest goes to that guest', carried(lv).includes('gift'), JSON.stringify(carried(lv)));

// a second click on a disaster Quinn is already going to must not queue
// another trip: once it was fixed she walked to the middle of the room
await page.evaluate(() => window.__m.wd_start(1, 5, 3, 7));
const fire = await page.evaluate(() => {
  const m = window.__m;
  const get = () => JSON.parse(m.wd_state());
  for (let t = 0; t < 180000; t += 250) {
    const s = get();
    if (s.screen !== 'game') return null;
    if (s.textbox) m.wd_click(...s.textbox);
    const a = s.alerts.find((x) => x.active && x.cat === 2000);
    if (a) {
      m.wd_click(...a.click);
      m.wd_advance(200);
      m.wd_click(...a.click);
      return { queued: get().servers.at(-1).q };
    }
    const g = s.guests.find((x) => x.vis && x.desire === 0 && x.table < 0 && x.phase === -2);
    const c = g && s.chairs.find((x) => x.occ < 0);
    if (c) m.wd_drag((g.hb[0] + g.hb[2]) / 2, (g.hb[1] + g.hb[3]) / 2, c.dx, c.dy);
    m.wd_advance(250);
  }
  return null;
});
check('a second click on a disaster does not send Quinn twice', fire?.queued === 0, JSON.stringify(fire));

// save codes (main menu): page dialogs, not prompt() (an installed iOS app
// cannot type into prompt()). Save State shows the code; Restore State
// refuses a wrong code, and a valid one is restored after a reload.
const open = () => page.waitForSelector('#code-dialog:not([hidden])');
const closed = () => page.waitForSelector('#code-dialog[hidden]', { hidden: true });
const field = (v) => page.evaluate((v) => { const t = document.getElementById('code-text'); if (v !== undefined) { t.value = v; t.dispatchEvent(new Event('input')); } return t.value; }, v);
await page.evaluate(() => window.__m.wd_goto('menu', 0, 0));
await frame();
await tap(307, 491); // Save State (212,469 190x44)
await open();
const code = await field();
const decoded = JSON.parse(Buffer.from(code, 'base64url').toString('utf8'));
check('Save State shows the save code', decoded.current_player === 'Bot', code.slice(0, 24) + '…');
await page.tap('#code-ok');
await closed();
await tap(509, 491); // Restore State (414,469 190x44)
await open();
await field('not-a-code');
await page.tap('#code-ok');
const note = await page.$eval('#code-note', (e) => e.textContent);
const stillOpen = await page.$eval('#code-dialog', (e) => !e.hidden);
check('Restore State refuses a wrong code and says so', note.length > 0 && stillOpen, JSON.stringify({ note, stillOpen, errors }));
decoded.current_player = 'Restored';
decoded.players[0].name = 'Restored';
await field(Buffer.from(JSON.stringify(decoded)).toString('base64url'));
await Promise.all([page.waitForNavigation({ waitUntil: 'load' }), page.tap('#code-ok')]);
const restored = await page.evaluate(() => JSON.parse(localStorage.getItem('wedding-dash-wasm-v1')).current_player);
check('a valid code is restored after the reload', restored === 'Restored', restored);
check('no JS error', errors.length === 0, errors.join(' | '));

await browser.close();
server.close();
console.log(failed ? `${failed} check(s) failed` : 'all touch checks pass');
process.exit(failed ? 1 : 0);
