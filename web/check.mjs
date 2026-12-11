// The browser check: a phone and a desktop each walk to the coupe, get in and drive it.
//   cd <engine> && bun <hotwire>/web/check.mjs [--toolchain nightly|stable]
// The engine is `engine/` beside this game, or `EXACT_ENGINE`.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { resolve } from 'node:path';

const game = resolve(import.meta.dirname, '..'), engine = process.env.EXACT_ENGINE ?? resolve(game, 'engine');
const { checkPage, canvasPixels } = await import(`${engine}/game/web/tests/page.mjs`);
const shots = resolve(game, 'target/shots');

const PHONE = { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true };
const DESKTOP = { viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 };
const wait = ms => new Promise(done => setTimeout(done, ms));
const hud = async page => ({ mode: await page.locator('#mode').textContent(), speed: Number(await page.locator('#speed').textContent()), wanted: Number(await page.locator('#stars').getAttribute('data-wanted')), score: Number(await page.locator('#score').textContent()) });
/** The law's HUD: stars and score inside the screen, out of the finger's way. */
async function assertLaw(page, size) {
  for (const id of ['#law', '#busted']) assert.equal(await page.locator(id).evaluate(e => getComputedStyle(e).pointerEvents), 'none', `${id} takes touches`);
  const box = await page.locator('#law').boundingBox();
  assert(box.x >= 0 && box.y >= 0 && box.x + box.width <= size.width && box.y + box.height <= size.height, `the stars ${JSON.stringify(box)} are not inside the screen`);
  const now = await hud(page);
  assert(now.wanted >= 0 && now.wanted <= 3 && (await page.locator('#stars').textContent()).length === 3, `the stars read ${JSON.stringify(now)}`);
  return { wanted: now.wanted, score: now.score };
}
async function modeIs(page, mode) {
  try {
    await page.waitForFunction(mode => document.querySelector('#mode').textContent === mode, mode, { timeout: 6000 });
  } catch (error) {
    await mkdir(shots, { recursive: true });
    await page.screenshot({ path: resolve(shots, 'failed.png') });
    throw new Error(`never became ${mode}; the readout shows ${JSON.stringify(await hud(page))}; ${error.message}`);
  }
}

/** One finger, as the browser sends it: a touch at `from`, dragged to `to`, held `ms`, then lifted. */
async function finger(cdp, from, to, ms) {
  const send = (type, point) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: point ? [{ ...point, id: 1 }] : [] });
  await send('touchStart', from);
  for (let step = 1; step <= 6; step++) await send('touchMove', { x: from.x + ((to.x - from.x) * step) / 6, y: from.y + ((to.y - from.y) * step) / 6 });
  await wait(ms);
  await send('touchEnd');
}

/** The canvas shows the city: its pixels are not one flat colour and it is not mostly black. */
async function assertCity(page, label) {
  const { width, height, pixels } = await canvasPixels(page, { x: 0, y: 0, width: 1, height: 1 }).then(async one => {
    const size = await page.locator('canvas').evaluate(canvas => ({ width: canvas.width, height: canvas.height }));
    return canvasPixels(page, { x: 0, y: 0, width: size.width, height: size.height }).then(shot => ({ ...shot, one }));
  });
  const colours = new Set();
  let black = 0;
  for (let at = 0; at < pixels.length; at += 4) {
    colours.add((pixels[at] >> 4) * 256 + (pixels[at + 1] >> 4) * 16 + (pixels[at + 2] >> 4));
    if (pixels[at] + pixels[at + 1] + pixels[at + 2] < 24) black++;
  }
  assert(colours.size > 12, `${label}: the canvas (${width} by ${height}) holds ${colours.size} colours; it is not showing the city`);
  assert(black < (pixels.length / 4) * 0.2, `${label}: ${black} of ${pixels.length / 4} pixels are black; the camera runs off the map`);
  return { colours: colours.size, black };
}

async function open(browser, origin, options) {
  const page = await browser.newPage(options), errors = [];
  page.on('pageerror', error => errors.push(String(error)));
  page.on('console', message => message.type() === 'error' && errors.push(message.text()));
  await page.goto(`${origin}/index.html`);
  await page.waitForFunction(() => window.game);
  await page.evaluate(async () => { await window.game; });
  await page.waitForFunction(() => document.querySelector('canvas').width > 0);
  return { page, errors };
}

async function phone(browser, origin, profile) {
  const { page, errors } = await open(browser, origin, PHONE);
  try {
    assert.equal((await hud(page)).mode, 'On foot');
    const law = await assertLaw(page, PHONE.viewport);
    const box = await page.locator('#hud').boundingBox(), size = PHONE.viewport;
    assert(box.x >= 0 && box.y >= 0 && box.x + box.width <= size.width && box.y + box.height <= size.height, `the HUD ${JSON.stringify(box)} is not inside the phone's screen`);
    assert.equal(await page.locator('#hud').evaluate(hud => getComputedStyle(hud).pointerEvents), 'none');
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true, 'the page scrolls sideways');
    assert(await page.locator('#zones').isVisible(), 'the touch zones are hidden on a phone');
    const cdp = await page.context().newCDPSession(page);
    // Left half drags right and down the screen: a short walk to the coupe. Right top taps: gets in.
    await finger(cdp, { x: 100, y: 600 }, { x: 170, y: 635 }, 350);
    await finger(cdp, { x: 300, y: 200 }, { x: 300, y: 200 }, 80);
    await modeIs(page, 'Coupe');
    // Drag up: drive north.
    const drive = finger(cdp, { x: 100, y: 650 }, { x: 100, y: 560 }, 2500);
    await wait(2000);
    const moving = await hud(page);
    await drive;
    assert(moving.speed > 20, `the coupe reads ${moving.speed} km/h under a held drag`);
    await mkdir(shots, { recursive: true });
    await wait(300);
    await page.screenshot({ path: resolve(shots, `phone-${profile}.png`) });
    const city = await assertCity(page, `phone ${profile}`);
    assert.deepEqual(errors, [], 'the page logged errors');
    return { entered: 'Coupe', topSpeed: moving.speed, law, ...city };
  } finally {
    await page.close();
  }
}

async function desktop(browser, origin, profile) {
  const { page, errors } = await open(browser, origin, DESKTOP);
  try {
    assert.equal(await page.locator('#zones').isVisible(), false, 'the touch zones show on a desktop');
    const law = await assertLaw(page, DESKTOP.viewport);
    await page.focus('canvas');
    await page.keyboard.down('KeyD');
    await wait(350);
    await page.keyboard.up('KeyD');
    await page.keyboard.press('KeyE');
    await modeIs(page, 'Coupe');
    await page.keyboard.down('KeyW');
    await wait(2000);
    const moving = await hud(page);
    await page.keyboard.up('KeyW');
    assert(moving.speed > 20, `the coupe reads ${moving.speed} km/h under a held W`);
    await mkdir(shots, { recursive: true });
    await page.screenshot({ path: resolve(shots, `desktop-${profile}.png`) });
    const city = await assertCity(page, `desktop ${profile}`);
    assert.deepEqual(errors, [], 'the page logged errors');
    return { entered: 'Coupe', topSpeed: moving.speed, law, ...city };
  } finally {
    await page.close();
  }
}

await checkPage(game, {
  check: async (browser, origin, profile) => ({ phone: await phone(browser, origin, profile), desktop: await desktop(browser, origin, profile) }),
  summary: results => ({ results }),
});
