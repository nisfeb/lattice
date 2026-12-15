#!/usr/bin/env node
//  ui-navbar.mjs — the reader's browser bar: contextual back/forward over
//  the tab's own visit stack, the hamburger holding editor/knowledge/
//  bookmarks/settings, Go beside the omnibar, and Enter == Go.
//
//  Env:    LATTICE_URL, LATTICE_COOKIE, CHROME   (as ui-matrix.mjs)
import { shipEnv, launchBrowser, openPage, makeCheck, sleep, shipName, seed } from './lib/harness.mjs';

const env = shipEnv();
const check = makeCheck();
const SHIP = await shipName(env);
await seed(env, [['harnessdir/one', '# one'], ['harnessdir/other', '# other']], { share: 'shared' });
const browser = await launchBrowser();
const p = await openPage(browser, env);
const HOME = env.base + '/apps/lattice';
const PAGE = HOME + '?url=' + encodeURIComponent('urb://' + SHIP + '/harnessdir/one');
const st = () => p.evaluate(() => ({
  b: document.getElementById('navb')?.disabled,
  f: document.getElementById('navf')?.disabled,
  ham: !!document.getElementById('ham'),
  // VISIBILITY, not the DOM property: display:flex on the id once
  // outranked [hidden]{display:none} and the menu rendered open while
  // .hidden read true — the property lied, the box did not
  menuHidden: (document.getElementById('hammenu')?.getBoundingClientRect().height || 0) === 0,
  // the fixed entries: export pdf (#hampdf) is contextual, shown only on a
  // page whose bar holds an urb:// address, and ui-pdf.mjs covers it
  links: [...(document.getElementById('hammenu')?.querySelectorAll('a') || [])]
    .filter((a) => a.id !== 'hampdf').map((a) => a.getAttribute('href')),
  // Go must be the input's NEXT element; the hamburger the bar's LAST
  goNext: document.querySelector('.bar input[name=url]')?.nextElementSibling?.textContent,
  // the omni suggest box is appended after everything and positioned
  // absolutely, and the pdf export's <script> rides after the hamburger:
  // the hamburger must be the last CONTROL, not the last node
  lastEl: (() => { const els = [...document.querySelectorAll('.bar > *')]
    .filter((e) => !e.classList.contains('omni') && e.tagName !== 'SCRIPT');
    return els[els.length - 1]?.className; })(),
}));

// fresh tab: nothing to go back or forward to
await p.goto(HOME, { waitUntil: 'domcontentloaded', timeout: 60000 });
let s = await st();
check('back is disabled on a fresh tab', s.b === true, JSON.stringify(s.b));
check('forward is disabled on a fresh tab', s.f === true, JSON.stringify(s.f));
check('the hamburger exists and starts closed', s.ham && s.menuHidden === true);
check('the hamburger holds editor/knowledge/bookmarks/forum/settings',
  JSON.stringify(s.links) === JSON.stringify([
    '/apps/lattice/rune', '/apps/lattice/know', '/apps/lattice/marks', '/apps/lattice/forum', '/apps/lattice/settings']),
  JSON.stringify(s.links));
check('Go sits just right of the omnibar', s.goNext === 'Go', s.goNext);
check('the hamburger is the last thing in the bar', s.lastEl === 'hamw', s.lastEl);

// navigate: back lights up, forward stays off
await p.goto(PAGE, { waitUntil: 'domcontentloaded', timeout: 60000 });
s = await st();
check('back enables after a navigation', s.b === false, JSON.stringify(s.b));
check('forward stays disabled at the stack top', s.f === true, JSON.stringify(s.f));

// go back: land home with forward now available
await p.evaluate(() => document.getElementById('navb').click());
await p.waitForNavigation({ waitUntil: 'domcontentloaded', timeout: 60000 }).catch(() => {});
await sleep(800);
s = await st();
check('back returns to the previous page', p.url().replace(/\/$/, '') === HOME, p.url());
check('and forward is now available', s.f === false, JSON.stringify(s.f));

// forward again
await p.evaluate(() => document.getElementById('navf').click());
await p.waitForNavigation({ waitUntil: 'domcontentloaded', timeout: 60000 }).catch(() => {});
await sleep(800);
//  the page by its address without the worker's ?u= marker: a page-cache
//  miss is a redirect to the same address plus u=, and whether this one is
//  a miss is a race with the worker (the reader's own canon drops u= too)
const canon = (u) => { const x = new URL(u); x.searchParams.delete('u'); return x.href; };
check('forward returns to the page', canon(p.url()) === canon(PAGE), p.url());

// the hamburger opens, and a document click closes it
await p.evaluate(() => document.getElementById('ham').click());
s = await st();
check('the hamburger opens on click', s.menuHidden === false);
await p.evaluate(() => document.body.click());
s = await st();
check('and closes on a click elsewhere', s.menuHidden === true);

// Enter in the omnibar submits like Go (from a fresh view: probed to
// work on fresh AND bfcache-restored pages; the traversal sequence
// above leaves headless focus in a state that eats synthetic keys)
await p.goto(PAGE, { waitUntil: 'domcontentloaded', timeout: 60000 });
await p.click('.bar input[name=url]', { clickCount: 3 });
await p.type('.bar input[name=url]', 'urb://' + SHIP + '/harnessdir/other');
await p.keyboard.press('Enter');
// poll rather than waitForNavigation: SW-served navigations can commit
// before the waiter attaches, and the suggest box may be mid-fetch
let landed = false;
for (let i = 0; i < 20 && !landed; i++) {
  await sleep(1000);
  landed = decodeURIComponent(p.url()).includes('harnessdir/other');
}
check('Enter in the omnibar navigates like Go', landed, p.url());

await browser.close();
check.done();
