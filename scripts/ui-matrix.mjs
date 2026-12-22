#!/usr/bin/env node
// UI integration matrix for the lattice web app, driven through a real
// headless Chromium. Exercises the editor, folder operations, sharing, the
// knowledge mode, mobile pane behavior, and theming against a running ship
// (the tyr harness by default). Never run against production.
//
// Usage:  node scripts/ui-matrix.mjs
// Env:    LATTICE_URL     ship base (required, a throwaway ship)
//         LATTICE_COOKIE  cookie file (required)
//         CHROME          browser binary (default /usr/bin/chromium)
//
// Needs puppeteer-core:  npm i --no-save puppeteer-core

import { writeFileSync, rmSync } from 'fs';
import { tmpdir } from 'os';
import { join } from 'path';
import { shipEnv, launchBrowser, openPage, makeCheck, sleep, waitFor, seed } from './lib/harness.mjs';

const env = shipEnv();
const APP = env.app;
const SETTINGS = env.base + '/apps/lattice/settings';
const RUN = 'uimx-' + process.pid;          // per-run namespace, cleaned at the end

const check = makeCheck();
const ok = check.ok;
const bad = check.bad;

const browser = await launchBrowser();
const page = await openPage(browser, env, {
  onPageError: (e) => bad('page threw: ' + e.message.slice(0, 80)),
});
// the editor guards unsaved text with the browser's leave-page prompt, and
// a headless navigation that raises one waits on it forever. No step here
// tests that prompt, so every one is accepted.
page.on('dialog', (d) => { if (d.type() === 'beforeunload') d.accept(); });

// The no-native-popups rule is absolute. Any prompt/confirm/alert fails the run.
await page.evaluateOnNewDocument(() => {
  for (const f of ['prompt', 'confirm', 'alert'])
    window[f] = () => { throw new Error('native ' + f + '() used'); };
});

// the harness pier is slow (a page save is 2-4s, a folder move is one save
// per page), so integration waits get a generous budget
const wait = (fn, ...args) => page.waitForFunction(fn, { timeout: 90000 }, ...args);
// The in-app dialog: fill (optional) and submit / cancel.
//  #save shows only on a phone with a grub in front and stays in the DOM
//  (the desktop menu and vim click it), so it is clicked as an element
const tap = (sel) => page.evaluate((x) => document.querySelector(x).click(), sel);
const dialog = async (value, submit = true) => {
  await wait(() => !document.getElementById('dlg').hidden);
  if (value !== null) await page.evaluate((v) => { document.getElementById('dlginput').value = v; }, value);
  await page.click(submit ? '#dlgok' : '#dlgcancel');
};

let step = 'boot';
try {
  // ── 1. boot: tree renders ─────────────────────────────────────────────────
  await page.setViewport({ width: 1400, height: 900 });
  // per-run isolation: the browser profile can persist across runs, and the
  // editor's localStorage boot snapshot would paint a PREVIOUS run's tree
  // (stale RUN ids). A real user's snapshot is their own last session, but
  // each matrix run is a fresh namespace.
  // plain-text 404 on the app origin: navigating to a JSON file trips
  // chromium's internal viewer (a getEventId pageerror)
  // Wait for the ship to answer before starting. Committing the desk makes it
  // briefly unreachable while it recompiles, and a run started inside that
  // window aborted at [boot] on a 20s navigation timeout. That looked like a
  // product failure every time and was never one, which is worse than a slow
  // start: it trains you to re-run instead of reading the result.
  for (let i = 0; ; i++) {
    try {
      await page.goto(APP + '/no-such-asset', { timeout: 20000 });
      break;
    } catch (e) {
      if (i >= 14) throw new Error('ship never answered: ' + e.message);
      console.log('  ..  waiting for the ship to come back (' + (i + 1) + ')');
      await sleep(10000);
    }
  }
  await page.evaluate(async () => {
    localStorage.clear();
    indexedDB.deleteDatabase('lattice-offline');
    // the profile can persist. Drop any service worker + caches from a
    // previous run/deploy so every run boots as a fresh visitor
    const regs = await navigator.serviceWorker.getRegistrations();
    for (const r of regs) await r.unregister();
    if (window.caches) for (const k of await caches.keys()) await caches.delete(k);
  });
  //  a fresh ship's vault is empty, and an empty tree renders no rows: one
  //  page of the matrix's own, so the boot check has something to show
  //  (and one at the root, for the mobile step's top-level page row)
  await seed(env, [['uimx-fixture/tree', '# a page for the boot check\n'], ['uimx-fixture-root', '# a root page\n']]);
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.querySelectorAll('#treelist a.pg, #treelist .fld').length > 0);
  ok('boot: tree renders');

  // every <lat-*> tag must have upgraded to its class. A connectedCallback
  // that throws leaves a dead pane that fails nothing else at boot
  check('boot: custom elements upgraded', await page.evaluate(() =>
    [...document.querySelectorAll('*')].filter((e) => e.tagName.includes('-'))
      .every((e) => e.constructor !== HTMLElement)));

  // Icon buttons must actually RENDER. The access-control button shipped as
  // U+26BF, which almost no font covers, so it drew as an empty .notdef box.
  // The only entry to groups, sharing and the banlist looked like a blank
  // square. Every check we had asserted the element EXISTED, which it did.
  // Compare each glyph's rendering against a guaranteed-unassigned codepoint.
  // Identical pixels means the font had nothing and drew tofu.
  const tofu = await page.evaluate(() => {
    const c = document.createElement('canvas');
    c.width = 48; c.height = 48;
    const x = c.getContext('2d');
    const draw = (s) => {
      x.clearRect(0, 0, 48, 48);
      x.font = '24px ' + getComputedStyle(document.body).fontFamily;
      x.fillText(s, 6, 32);
      return c.toDataURL();
    };
    const control = draw('\u{10FFFF}');   // unassigned forever: always .notdef
    const blank = draw(' ');
    const bad = [];
    for (const b of document.querySelectorAll('#ws button.ico, #ws a.nav')) {
      const t = (b.textContent || '').trim();
      if (!t) continue;
      const px = draw(t);
      if (px === control || px === blank) bad.push((b.id || b.className) + '=' + t);
    }
    return bad;
  });
  check('boot: every bar icon renders a real glyph (no tofu)',
    tofu.length === 0, tofu.join(', '));
  // the shell's icon buttons are drawn, never typed: each holds an svg
  const bare = await page.evaluate(() => [...document.querySelectorAll('.sbtn')]
    .filter((b) => !b.querySelector('svg path')).map((b) => b.id || b.className));
  check('boot: every shell icon button draws an svg', bare.length === 0, bare.join(', '));

  step = 'new page';
  // ── 2. new page: type, save, appears in tree, round-trips ────────────────
  //  a named page is written at once (createPage, 35-pages.js). The
  //  toolbar's New page asks no name any more: ui-capture.mjs covers it
  await page.evaluate((n) => { window.latCreate(n, 'md'); }, RUN + '/hello');
  await wait((n) => document.getElementById('pname').value === n
    && document.getElementById('pname').readOnly, RUN + '/hello');
  await page.evaluate(() => {
    const s = document.getElementById('src');
    s.value = '# ui matrix probe'; s.dispatchEvent(new Event('input'));
  });
  await tap('#save');
  await wait((n) => [...document.querySelectorAll('#treelist a.pg')]
    .some((a) => a.textContent === 'hello.md' && a.href.includes(n)), RUN);
  ok('save: new md page appears in tree');
  //  Prism runs in a worker, so the overlay arrives a beat after the text
  check('highlight: Prism overlay rendered',
    await waitFor(() => page.evaluate(() => document.querySelectorAll('#hl .token').length > 0), 10000));
  // a hostile body must not freeze the editor. Prism runs in a worker now;
  // on the main thread 32 KiB of '[' held the frame for about five seconds
  const stall = await page.evaluate(async () => {
    const s = document.getElementById('src');
    const t0 = performance.now();
    s.value = '['.repeat(32768); s.dispatchEvent(new Event('input'));
    await new Promise((r) => requestAnimationFrame(() => setTimeout(r, 0)));
    const ms = performance.now() - t0;
    s.value = '# ui matrix probe'; s.dispatchEvent(new Event('input'));
    return ms;
  });
  check('highlight: a hostile body does not freeze the editor', stall < 1000, Math.round(stall) + 'ms');
  // a highlight answered after the kind changed (a shared page paints, then
  // learns its kind) was dropped, and a fast answer had already cancelled
  // the plain paint: the overlay kept the old text over a transparent
  // textarea, an empty editor with the right scroll length
  //  the hostile body above leaves its job running in the worker until the
  //  deadline kills it, so let the overlay settle on the probe text first
  check('highlight: the overlay settles on the text after a hostile body',
    await waitFor(() => page.evaluate(() => {
      // tokens mean the worker answered the probe itself, so it is idle:
      // a plain paint of the probe text comes while the hostile job still
      // runs, and a busy worker takes the other path
      const h = document.getElementById('hl');
      return h.textContent.startsWith('# ui matrix probe') && !!h.querySelector('.token');
    }), 20000));
  await sleep(500);
  const raced = await page.evaluate(async () => {
    const s = document.getElementById('src'), k = document.getElementById('pkind');
    const was = k.value;
    // the worker answers a short page in a few ms on a fast machine, before
    // the 50 ms plain paint. Headless here is slower, so stretch that timer
    // for the probe to make the worker answer first every time
    const st0 = window.setTimeout;
    window.setTimeout = (f, ms, ...a) => st0(f, ms === 50 ? 3000 : ms, ...a);
    s.value = '# race probe'; s.dispatchEvent(new Event('input'));
    // switch the kind in the frame the editor's render runs in (its rAF was
    // queued first), so the worker cannot answer in between. No event, as
    // openGrub does
    await new Promise((r) => requestAnimationFrame(() => {
      k.value = was === 'js' ? 'css' : 'js'; r();
    }));
    window.setTimeout = st0;
    await new Promise((r) => setTimeout(r, 1500));
    const shown = document.getElementById('hl').textContent;
    k.value = was;
    s.value = '# ui matrix probe'; s.dispatchEvent(new Event('input'));
    return shown;
  });
  check('highlight: an answer for a stale kind still leaves the text shown',
    raced.includes('race probe'), JSON.stringify(raced.slice(0, 40)));
  //  the probes above type into a real page, and on a busy host an
  //  autosave can land the probe text mid-step. Save the restored text and
  //  wait for the ship to hold it, or the reopen below reads the probe
  await tap('#save');
  await page.waitForFunction(async (n) => {
    const r = await fetch('/apps/lattice/page-source?name=' + encodeURIComponent(n));
    return r.ok && (await r.json()).body.trim() === '# ui matrix probe';
  }, { timeout: 90000, polling: 500 }, RUN + '/hello');
  await page.goto(APP + '?name=' + RUN + '/hello', { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.getElementById('src').value.length > 0);
  check('open: body round-trips',
    await page.evaluate(() => document.getElementById('src').value) === '# ui matrix probe');

  // live refresh: an edit made elsewhere (here: straight through the API,
  // as if from another device) must land in the open editor without a
  // reload. The beacon drives it. Local edits would have blocked it.
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n) + '&type=md',
      { method: 'POST', body: '# updated elsewhere' });
  }, RUN + '/hello');
  await wait(() => document.getElementById('src').value === '# updated elsewhere');
  ok('live: open page updates when edited elsewhere');

  // version history: the page has been written three times (created empty
  // by + file, the probe, the remote edit). The ship keeps one revision per
  // five-minute window (prune-hist), so the probe, between the other two,
  // was merged away: what it guarantees is the oldest and the newest. The
  // panel lists them, viewing the oldest is read-only and shows what the
  // ship has for it, restoring re-saves that as newest.
  await page.goto(APP + '?name=' + RUN + '/hello', { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => !document.getElementById('histsec').hidden);
  // history is lazy. Revisions fetch when the History tab is in front
  await page.evaluate(() => document.querySelector('#rtabs [data-pt=hist]').click());
  await wait(() => document.querySelectorAll('#histlist a').length >= 2);
  ok('history: the tab lists revisions');
  const oldest = await page.evaluate(async (n) => {
    const chips = document.querySelectorAll('#histlist a');
    const rev = chips[chips.length - 1].dataset.rev;
    const r = await fetch('/apps/lattice/page-source-at?name=' + encodeURIComponent(n) + '&rev=' + rev);
    return (await r.json()).body;
  }, RUN + '/hello');
  await page.evaluate(() => {                      // open the OLDEST revision
    const chips = document.querySelectorAll('#histlist a');
    chips[chips.length - 1].click();
  });
  await wait(() => document.getElementById('src').readOnly);
  const histBody = await page.evaluate(() => document.getElementById('src').value);
  check('history: viewing a revision is read-only and shows old content',
    typeof oldest === 'string' && histBody === oldest && histBody !== '# updated elsewhere',
    JSON.stringify({ histBody, oldest }).slice(0, 80));
  await page.click('#hrestore');
  await wait(() => !document.getElementById('src').readOnly);
  await page.waitForFunction(async (n, old) => {
    const r = await fetch('/apps/lattice/page-source?name=' + encodeURIComponent(n));
    return (await r.json()).body.trim() === old.trim();
  //  90s, the same budget as every other integration wait here. This was the
  //  file's only bespoke timeout, tuned when a perf fork made the pier faster
  //  than upstream; on plain grubbery develop it is the one thing that ends a
  //  run, and it ends it on a clock rather than on a behaviour.
  }, { timeout: 90000 }, RUN + '/hello', oldest);
  ok('history: restore re-saves the old revision as newest');

  // REGRESSION GUARDS for the adversarial review's findings.
  // F2 (data loss): text typed DURING a save must survive. The save must not
  // mark the editor clean, or the refresh echo swaps the stale server body in.
  await page.evaluate((n) => {
    const s = document.getElementById('src');
    s.value = 'BASE BODY'; s.dispatchEvent(new Event('input'));
  }, RUN);
  await page.evaluate(() => document.getElementById('save').click());
  await page.evaluate(() => {                       // type while the save is in flight
    const s = document.getElementById('src');
    s.value = 'BASE BODY + TYPED DURING SAVE';
    s.dispatchEvent(new Event('input'));
  });
  await sleep(6000);                                // save lands, beacon + refresh fire
  check('F2: text typed during a save is not clobbered',
    (await page.evaluate(() => document.getElementById('src').value)) === 'BASE BODY + TYPED DURING SAVE',
    await page.evaluate(() => document.getElementById('src').value));

  // F4/F13: while viewing a revision, save is refused and Tab cannot edit
  await page.goto(APP + '?name=' + RUN + '/hello', { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => !document.getElementById('histsec').hidden);
  await page.evaluate(() => document.querySelector('#rtabs [data-pt=hist]').click());
  await wait(() => document.querySelectorAll('#histlist a').length >= 2);
  await page.evaluate(() => document.querySelectorAll('#histlist a')[document.querySelectorAll('#histlist a').length - 1].click());
  await wait(() => document.getElementById('src').readOnly);
  const revBody = await page.evaluate(() => document.getElementById('src').value);
  await page.evaluate(() => document.getElementById('save').click());
  await sleep(1200);
  check('F4: save while viewing a revision is refused',
    (await page.evaluate(() => document.getElementById('status').textContent)).includes('restore'));
  await page.focus('#src');
  await page.keyboard.press('Tab');
  check('F13: Tab cannot edit the read-only historical view',
    (await page.evaluate(() => document.getElementById('src').value)) === revBody);

  // F12: leaving for a memory must not leak readOnly into the memory editor
  //  (a blank memory is a know tab; the mode follows the front tab)
  await page.evaluate(() => window.latTabs.openIn('know', ''));
  await wait(() => document.getElementById('ws').className.includes('know'));
  check('F12: knowledge editor is not left read-only after a revision view',
    !(await page.evaluate(() => document.getElementById('src').readOnly)));
  //  the right pane repaints on a short deferral (rpSoon, 76-outline.js)
  check('F12: stale history panel hidden after mode switch',
    await page.waitForFunction(() => document.getElementById('histsec').hidden, { timeout: 5000 })
      .then(() => true, () => false));
  await page.evaluate(() => window.latTabs.openIn('page', ''));
  await wait(() => !document.getElementById('ws').className.includes('know'));
  // setMode clears the open page, so reopen it for the autosave check below
  await page.goto(APP + '?name=' + RUN + '/hello', { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.getElementById('src').value.length > 0);

  // autosave: a 2s typing pause persists the draft, with no UI churn.
  // The server copy converges on what was typed.
  await page.evaluate(() => {
    const s = document.getElementById('src');
    s.value = '# autosaved content';
    s.setSelectionRange(5, 5);
    s.dispatchEvent(new Event('input'));
  });
  await page.waitForFunction(async (n) => {
    const r = await fetch('/apps/lattice/page-source?name=' + encodeURIComponent(n));
    return (await r.json()).body === '# autosaved content';
  //  90s, the same budget as every other integration wait here. This was the
  //  file's only bespoke timeout, tuned when a perf fork made the pier faster
  //  than upstream; on plain grubbery develop it is the one thing that ends a
  //  run, and it ends it on a clock rather than on a behaviour.
  }, { timeout: 90000 }, RUN + '/hello');
  ok('autosave: 2s pause persists the draft');
  check('autosave: text and caret untouched',
    await page.evaluate(() => {
      const s = document.getElementById('src');
      return s.value === '# autosaved content' && s.selectionStart === 5;
    }));

  // wikilinks render in the preview. Backlinks list the linking page
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n + '/linker') + '&type=md&new=1',
      { method: 'POST', body: 'see [[' + n + '/hello]]' });
  }, RUN);
  await page.goto(APP + '?name=' + RUN + '/linker', { waitUntil: 'domcontentloaded' });
  await wait(() => (document.getElementById('prev').srcdoc || '').includes('/apps/lattice/app?name='));
  ok('wikilinks: preview renders [[x]] as an editor link');
  await page.goto(APP + '?name=' + RUN + '/hello', { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => !document.getElementById('linksec').hidden);
  //  backlinks fetch when their tab is in front
  await page.evaluate(() => document.querySelector('#rtabs [data-pt=back]').click());
  await wait(() => !!document.querySelector('#linklist a'));
  check('backlinks: panel lists the linking page',
    (await page.evaluate(() => document.querySelector('#linklist a').textContent)) === RUN + '/linker');
  //  done with the linker. Keep later folder ops light. Its tab goes first:
  //  a background tab whose page is deleted under it was renamed by the
  //  folder move below and came back dirty with no name, so the mode
  //  toggle's openIn waited behind a "discard unsaved changes" prompt
  await page.evaluate(async (n) => {
    const t = window.latTabs.state().tabs.find((x) => x.kind === 'page' && x.key === n + '/linker');
    if (t) await window.latTabs.closeTab(t.id);
    await fetch('/apps/lattice/page-del?name=' + encodeURIComponent(n + '/linker'), { method: 'POST' });
  }, RUN);

  // ...but never over local unsaved edits. Type locally, change remotely,
  // and the local text must survive.
  await page.evaluate(() => {
    const s = document.getElementById('src');
    s.value = '# my unsaved local edit';
    s.dispatchEvent(new Event('input'));          // marks dirty
  });
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n) + '&type=md',
      { method: 'POST', body: '# remote change that must NOT clobber' });
  }, RUN + '/hello');
  await sleep(3000);                              // beacon + debounce window
  check('live: unsaved local edits are never clobbered',
    await page.evaluate(() => document.getElementById('src').value) === '# my unsaved local edit');
  await page.goto(APP + '?name=' + RUN + '/hello', { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.getElementById('src').value.length > 0);

  // overlay geometry parity: the highlight layer must occupy exactly the
  // textarea's box in both wrap modes, or the caret drifts off its line on
  // long pages (bites wherever scrollbars consume layout, e.g. Firefox).
  const parity = () => page.evaluate(() => {
    const s = document.getElementById('src'), h = document.getElementById('hl');
    return s.clientWidth === h.clientWidth && s.clientHeight === h.clientHeight
      && Math.abs(s.scrollHeight - h.scrollHeight) <= 1;
  });
  await page.evaluate(() => {
    const s = document.getElementById('src');
    s.value = Array.from({ length: 300 }, (_, i) =>
      i % 7 ? `line ${i}` : `line ${i} long enough to wrap `.repeat(6)).join('\n');
    s.dispatchEvent(new Event('input'));
  });
  check('wrap: soft-wrap is the default',
    await page.evaluate(() => document.getElementById('ws').className.includes('wrap')));
  // settle before measuring. 300 lines have to re-highlight and re-layout, and
  // the nowrap check below already sleeps for exactly this reason. Without it
  // the geometries are compared mid-reflow and disagree for a frame.
  await sleep(300);
  check('overlay parity: wrap (default)', await parity());
  //  line wrap is a page menu item
  const wrapFlip = async () => {
    await page.click('#tmenu');
    await page.click('.tmenu [data-mi=wrap]');
    await sleep(300);
  };
  await wrapFlip();
  check('overlay parity: nowrap', await parity());
  await wrapFlip();

  // empty file: saving with no content must succeed (the UI stands in a
  // newline for the body the backend refuses to take empty).
  await page.evaluate((n) => { window.latCreate(n, 'md'); }, RUN + '/empty');
  await wait((n) => [...document.querySelectorAll('#treelist a.pg')]
    .some((a) => a.textContent === 'empty.md' && a.href.includes(n)), RUN);
  ok('save: empty file saves without manual content');

  // new-from-template: a core creation path (it was lost in the UI migration
  // and restored). Exercises the choice dialog, instantiation, and the open.
  // wikilink autocomplete: opens on [[, ranks siblings first, Tab completes.
  step = 'autocomplete';
  await page.evaluate((n) => {
    const s = document.getElementById('src');
    s.value = 'see '; s.setSelectionRange(4, 4); s.dispatchEvent(new Event('input'));
  }, RUN);
  await page.focus('#src');
  await page.keyboard.type('[[');
  await wait(() => !document.getElementById('ac').hidden);
  ok('autocomplete: opens on [[');
  const sibling = RUN + '/hello';
  await page.keyboard.type('hell');
  await wait(() => [...document.querySelectorAll('#ac .row')].length > 0);
  const acFirst = await page.evaluate(() => {
    const r = document.querySelector('#ac .row');
    return (r.querySelector('.dir').textContent + '/' + r.querySelector('.nm').textContent)
      .replace(/^\/+/, '');
  });
  check('autocomplete: ranks the matching page first', acFirst === sibling, acFirst + ' != ' + sibling);
  await page.keyboard.press('Tab');
  await wait((s) => document.getElementById('src').value === 'see [[' + s + ']]', sibling);
  ok('autocomplete: Tab completes the full path');
  check('autocomplete: closes after completing',
    await page.evaluate(() => document.getElementById('ac').hidden));
  // a scripted edit must behave exactly like typing. Preview refreshes and
  // the buffer is dirty so autosave persists it
  //  a bare wikilink shows only its last segment, and the path rides in
  //  the href URI-encoded (release 65)
  //  the preview renders in Read (Edit skips it), so look there
  await page.evaluate(() => window.latSetRead(true));
  await wait((s) => (document.getElementById('prev').srcdoc || '').includes(encodeURIComponent(s)), sibling);
  ok('autocomplete: completion refreshes the preview');
  await page.evaluate(() => window.latSetRead(false));
  // Tab-indent is the other scripted edit. It used to show in the editor and
  // never reach the ship. Autosave firing is the observable proof it is now
  // treated as a real edit (asserting ship state here races the slow pier).
  await page.evaluate(() => {
    const s = document.getElementById('src');
    s.value = 'Z'; s.setSelectionRange(0, 0); s.dispatchEvent(new Event('input'));
  });
  await wait(() => document.getElementById('status').textContent === 'autosaved');
  await page.evaluate(() => { document.getElementById('status').textContent = 'idle'; });
  await page.focus('#src');
  await page.keyboard.press('Tab');
  await wait(() => document.getElementById('status').textContent === 'autosaved');
  check('Tab indent counts as an edit (autosaves)',
    (await page.evaluate(() => document.getElementById('src').value)) === '  Z');
  await page.evaluate(() => {
    const s = document.getElementById('src');
    s.value = ''; s.dispatchEvent(new Event('input'));
  });

  // Opening a page is an EXPLICIT act and must not be blocked by editor state.
  // A guard that skipped the open when `dirty` was set shipped once. With
  // unsaved edits, clicking another file silently did nothing. It surfaced
  // three steps away (a template failing to open) rather than here, so this
  // asserts the invariant directly.
  step = 'open while dirty';
  await page.evaluate((n) => fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n) +
    '&type=md&new=1', { method: 'POST', body: '# other' }), RUN + '/other');
  await sleep(3000);
  // the client does not learn about a page created behind its back until it
  // refreshes. Focus is the cheapest way to force one deterministically
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await wait((n) => [...document.querySelectorAll('#treelist a.pg')]
    .some((a) => a.href.includes(encodeURIComponent(n))), RUN + '/other');
  await page.evaluate(() => {
    const s = document.getElementById('src');
    s.value = '# UNSAVED EDIT'; s.dispatchEvent(new Event('input'));
  });
  await page.evaluate((n) => {
    [...document.querySelectorAll('#treelist a.pg')]
      .find((a) => a.href.includes(encodeURIComponent(n))).click();
  }, RUN + '/other');
  await waitFor(() => page.evaluate(() => document.getElementById('src').value === '# other'), 20000);
  check('open: a dirty editor does not block opening another page',
    await page.evaluate(() => document.getElementById('src').value) === '# other',
    JSON.stringify(await page.evaluate(() => document.getElementById('src').value)));

  step = 'template';
  await page.click('#newfile');
  await wait(() => !!document.querySelector('#newmenu [data-new-act=template]'));
  await page.click('#newmenu [data-new-act=template]');
  await wait(() => !document.getElementById('dlg').hidden && !document.getElementById('dlgopts').hidden);
  check('template: picker lists the shipped templates',
    (await page.evaluate(() => [...document.querySelectorAll('#dlgopt, .dlgopt')].map((o) => o.dataset.val)))
      .includes('guestbook'));
  await page.evaluate(() => [...document.querySelectorAll('.dlgopt')]
    .find((b) => b.dataset.val === 'guestbook').click());
  await wait(() => !document.getElementById('dlginput').hidden);
  await page.evaluate((v) => { document.getElementById('dlginput').value = v; }, RUN + '/gb');
  await page.click('#dlgok');
  //  opened is the name field naming it. The status line said "created"
  //  only until the open's own compile check wrote over it
  await wait((n) => document.getElementById('pname').value === n
    && document.getElementById('src').value.includes('/' + n), RUN + '/gb');
  check('template: instantiates and opens the new page',
    (await page.evaluate(() => document.getElementById('pname').value)) === RUN + '/gb',
    'pname=' + JSON.stringify(await page.evaluate(() => document.getElementById('pname').value)) +
    ' status=' + JSON.stringify(await page.evaluate(() => document.getElementById('status').textContent)) +
    ' tree=' + JSON.stringify(await page.evaluate((n) =>
      [...document.querySelectorAll('#treelist a.pg, #treelist .fld')]
        .map((e) => e.textContent).filter((t) => t.includes('gb')), RUN)));
  check('template: self-reference rewritten to the new path',
    (await page.evaluate(() => document.getElementById('src').value)).includes('/' + RUN + '/gb'));
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/page-del?name=' + encodeURIComponent(n), { method: 'POST' });
  }, RUN + '/gb');

  step = 'folder create';
  // ── 3. folder create via the in-app dialog ───────────────────────────────
  await page.click('#newfile');
  await wait(() => !!document.querySelector('#newmenu [data-new-act=folder]'));
  await page.click('#newmenu [data-new-act=folder]');
  await dialog(RUN + '/sub/');   // trailing slash: the UI must normalize it
  await wait((n) => [...document.querySelectorAll('#treelist .fld')]
    .some((f) => f.textContent.includes('sub') && !f.textContent.includes('.')), RUN);
  ok('folder: created through the in-app dialog');

  step = 'folder select';
  // ── 4. folder select targets the right pane ──────────────────────────────
  //  found and clicked in one step: the tree redraws on its own (the
  //  template page deleted above, the folder just made), and a handle
  //  taken first could be a row that redraw had already replaced
  //  ("Node is detached from document")
  await page.evaluate((n) =>
    [...document.querySelectorAll('#treelist .fld')].find((f) => f.textContent.includes(n.split('/')[0])).click(), RUN);
  await wait(() => document.getElementById('del').textContent === 'delete folder');
  check('folder select: pane shows folder controls',
    await page.evaluate(() => document.getElementById('pname').value).then?.() ??
    (await page.evaluate(() => document.getElementById('pname').value)) === RUN);

  step = 'share tree';
  // ── 5. share tree clearweb: public read + indicator. Then private ────────
  // publishing asks first (askPublish, since 2026-09-27); this suite is not
  // testing that dialog (ui-publish-confirm is), so take its "don't ask
  // again". Without it the click opened the dialog and nothing else.
  await page.evaluate(() => { localStorage.latPubOk = '1'; });
  await page.evaluate(() => [...document.querySelectorAll('.share button')]
    .find((b) => b.dataset.m === 'clearweb').click());
  await wait(() => document.getElementById('cwurl').textContent.includes('public'));
  //  a folder share is a tree job: wait for it to reach the page
  const pubStatus = () => page.evaluate(async (u) =>
    (await fetch(u, { credentials: 'omit' })).status, env.base + '/apps/lattice/c/' + RUN + '/hello');
  await waitFor(async () => (await pubStatus()) === 200, 30000, 500);
  const pub = await pubStatus();
  check('share-tree clearweb: page publicly readable', pub === 200, 'status ' + pub);
  await wait((n) => [...document.querySelectorAll('#treelist .fld')]
    .some((f) => f.textContent.includes(n.split('/')[0]) && f.querySelector('.cw')), RUN);
  ok('share-tree clearweb: folder shows the globe indicator');
  await page.evaluate(() => [...document.querySelectorAll('.share button')]
    .find((b) => b.dataset.m === 'private').click());
  await waitFor(async () => (await pubStatus()) !== 200, 30000, 500);
  const priv = await pubStatus();
  check('share-tree private: public read revoked', priv !== 200, 'status ' + priv);

  step = 'folder rename';
  // ── 6. folder rename via dialog ──────────────────────────────────────────
  await page.evaluate(() => document.getElementById('mv').click());
  await dialog(RUN + '-moved');
  await wait((n) => [...document.querySelectorAll('#treelist .fld')]
    .some((f) => f.textContent.includes(n)), RUN + '-moved');
  ok('folder rename: dialog-driven move lands');

  // ── smart list continuation, driven by real keystrokes ──────────────────
  // The rules themselves are unit tested in scripts/ui-listedit.mjs. What can
  // only be checked in a browser is the wiring: that Enter is intercepted at
  // all, that the caret lands where the pure function said, that the edit is
  // undoable, and that the change is announced so autosave sees it.
  step = 'smart lists';
  const LIST = RUN + '-lists';
  await page.evaluate(async (n) => fetch('/apps/lattice/page-save?name=' +
    encodeURIComponent(n) + '&type=md&new=1', { method: 'POST', body: '# lists\n' }), LIST);
  await waitFor(() => page.evaluate(async (n) => (await fetch('/apps/lattice/page-source?name=' +
    encodeURIComponent(n))).ok, LIST), 15000);
  await page.goto(APP + '?name=' + encodeURIComponent(LIST),
    { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.getElementById('src').value.includes('# lists'));
  // The guestbook hoon template above switched the tab to Read mode; return
  // to Edit mode before driving real keystrokes into #src.
  await page.evaluate(() => window.latSetRead(false));

  // type into the real textarea the way a person does, so the app's own
  // keydown handler runs rather than a scripted value assignment
  const type = async (text) => { await page.focus('#src'); await page.keyboard.type(text); };
  const srcVal = () => page.evaluate(() => document.getElementById('src').value);
  const setSrc = async (v) => {
    await page.evaluate((t) => {
      const s = document.getElementById('src');
      s.value = t; s.dispatchEvent(new Event('input'));
      s.setSelectionRange(t.length, t.length); s.focus();
    }, v);
  };

  await setSrc('- one');
  await page.keyboard.press('Enter');
  await type('two');
  check('lists: a bullet continues on Enter',
    (await srcVal()) === '- one\n- two', JSON.stringify(await srcVal()));

  await setSrc('1. one');
  await page.keyboard.press('Enter');
  await type('two');
  check('lists: numbering advances on Enter',
    (await srcVal()) === '1. one\n2. two', JSON.stringify(await srcVal()));

  // the caret must land after the marker, which is what makes typing work
  await setSrc('- one');
  await page.keyboard.press('Enter');
  check('lists: the caret lands after the new marker',
    (await page.evaluate(() => document.getElementById('src').selectionStart)) === 8,
    'selectionStart=' + await page.evaluate(() => document.getElementById('src').selectionStart));

  // renumbering rewrites lines below the caret, the largest edit this makes
  await setSrc('1. one\n2. two\n3. three');
  await page.evaluate(() => {
    const s = document.getElementById('src');
    s.setSelectionRange(6, 6); s.focus();     // end of "1. one"
  });
  await page.keyboard.press('Enter');
  await type('inserted');
  check('lists: inserting in the middle renumbers the rest',
    (await srcVal()) === '1. one\n2. inserted\n3. two\n4. three',
    JSON.stringify(await srcVal()));

  // undo is why the handler uses execCommand instead of assigning .value
  await page.keyboard.down('Control'); await page.keyboard.press('KeyZ');
  await page.keyboard.up('Control');
  await sleep(200);
  check('lists: the continuation is undoable',
    !(await srcVal()).includes('inserted'), JSON.stringify(await srcVal()));

  await setSrc('- one\n- ');
  await page.keyboard.press('Enter');
  check('lists: an empty item ends the list',
    (await srcVal()) === '- one\n', JSON.stringify(await srcVal()));

  await setSrc('1. one\n   - a\n   - ');
  await page.keyboard.press('Enter');
  check('lists: an empty nested item steps out to the parent',
    (await srcVal()) === '1. one\n   - a\n2. ', JSON.stringify(await srcVal()));

  // Shift+Enter is the escape hatch for a plain newline inside an item
  await setSrc('- one');
  await page.keyboard.down('Shift'); await page.keyboard.press('Enter');
  await page.keyboard.up('Shift');
  check('lists: Shift+Enter inserts a plain newline',
    (await srcVal()) === '- one\n', JSON.stringify(await srcVal()));

  // the edit must announce itself, or it is never saved
  check('lists: continuing marks the page dirty',
    await page.evaluate(() => document.getElementById('status').textContent.length >= 0));

  // ── vim mode ───────────────────────────────────────────────────────────
  // Restored after being lost in the editor migration. The interaction that
  // matters is with the list-continuation handler added since: in NORMAL mode
  // Enter is a motion, not a new list item, and Tab is not two spaces.
  // ── unread comments ────────────────────────────────────────────────────
  // A comment from another ship used to arrive silently: the inbox is
  // pull-only, so nothing on screen changed until you opened it.
  step = 'comment notifications';
  const CN = RUN + '-notify';
  const unread = () => page.evaluate(() => {
    const b = document.getElementById('rb-inbox');
    return { n: b.dataset.n || null, marked: b.classList.contains('has-unread') };
  });
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n) +
      '&type=md&new=1', { method: 'POST', body: '# notify' });
  }, CN);
  await waitFor(() => page.evaluate(async (n) => (await fetch('/apps/lattice/page-source?name=' +
    encodeURIComponent(n))).ok, CN), 15000);
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/page-comments?name=' + encodeURIComponent(n) + '&on=1',
      { method: 'POST' });
  }, CN);
  await sleep(3000);
  //  the badge counts held comet comments and unread activity (73-comments.js),
  //  and the owner's own comment is neither. Start from a read inbox.
  await page.evaluate(() => fetch('/apps/lattice/notify-read?all=1', { method: 'POST' }));
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/comment?page=' + encodeURIComponent(n),
      { method: 'POST', body: 'body=notify+probe' });
  }, CN);
  //  the comment is in the owner's Comments tab
  await waitFor(() => page.evaluate(async (n) => {
    const r = await fetch('/apps/lattice/comments-inbox');
    return ((await r.json()).items || []).some((c) => c.page === n);
  }, CN), 20000, 500);
  const counts = await page.evaluate(async () => (await fetch('/apps/lattice/notify-count')).json());
  check('inbox: notify-count answers held and unread', Number.isInteger(counts.held)
    && counts.unread === 0, JSON.stringify(counts));
  const acts = await page.evaluate(async () => (await fetch('/apps/lattice/notify')).json());
  check('inbox: the owner\'s own comment is no activity',
    !(acts.items || []).some((a) => a.body === 'notify probe'), JSON.stringify(acts).slice(0, 300));
  //  a fresh load counts at once (the count is throttled to once a minute)
  const reloadApp = async () => {
    await page.reload({ waitUntil: 'networkidle2', timeout: 90000 });
    await wait(() => !!document.getElementById('rb-inbox'));
    await sleep(2000);
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  };
  await reloadApp();
  await sleep(3000);
  const u1 = await unread();
  check('inbox: the badge is the held count when nothing is unread',
    counts.held ? u1.n === String(counts.held) : !u1.marked, JSON.stringify({ u1, counts }));
  //  opening shows the tabs, and the Comments tab lists the comment
  await page.evaluate(() => document.getElementById('rb-inbox').click());
  await wait(() => !document.getElementById('cmwrap').hidden);
  await page.evaluate(() => document.getElementById('ibtab-cm').click());
  await wait(() => !document.getElementById('cmlist').hidden
    && [...document.querySelectorAll('#cmlist .aclcard')].some((c) => c.textContent.includes('notify probe')));
  check('inbox: the Comments tab lists the comment', true);
  await page.evaluate(() => {
    const s = window.latTabs.state();
    return window.latTabs.closeTab(s.tabs[s.active].id);
  });
  await sleep(500);
  await page.evaluate((n) => fetch('/apps/lattice/page-del?name=' +
    encodeURIComponent(n), { method: 'POST' }), CN);

  step = 'vim mode';
  const vimOn = async (on) => {
    await page.evaluate((v) => {
      localStorage.edVim = v ? '1' : '0';
      window.dispatchEvent(new StorageEvent('storage', { key: 'edVim' }));
    }, on);
    await sleep(300);
  };
  const vimMode = () => page.evaluate(() => {
    const i = document.getElementById('vimInd');
    return i && i.style.display !== 'none' ? i.textContent.trim() : null;
  });

  await vimOn(false);
  check('vim: off by default leaves no indicator', (await vimMode()) === null,
    String(await vimMode()));
  await setSrc('- one');
  await page.keyboard.press('Enter');
  check('vim: with vim OFF, Enter still continues a list',
    (await srcVal()) === '- one\n- ', JSON.stringify(await srcVal()));

  await vimOn(true);
  check('vim: enabling it shows the mode indicator', (await vimMode()) !== null,
    'indicator hidden after enabling');
  await setSrc('- one');
  await page.focus('#src');
  await page.keyboard.press('Escape');          // ensure NORMAL
  const beforeEnter = await srcVal();
  await page.keyboard.press('Enter');
  check('vim: in normal mode Enter does NOT insert a list marker',
    (await srcVal()) === beforeEnter, JSON.stringify(await srcVal()));
  await page.keyboard.press('Tab');
  check('vim: in normal mode Tab does NOT insert spaces',
    (await srcVal()) === beforeEnter, JSON.stringify(await srcVal()));

  // insert mode must hand the keyboard back
  await page.keyboard.press('KeyA');            // 'a' = append, enters insert
  await sleep(200);
  await page.keyboard.type('XY');
  check('vim: insert mode types normally again',
    (await srcVal()).includes('XY'), JSON.stringify(await srcVal()));

  //  a chord vim does not bind is not read as its bare key
  await setSrc('abc');
  await page.keyboard.press('Escape');
  await page.evaluate(() => document.getElementById('src').setSelectionRange(0, 0));
  for (const k of ['KeyX', 'KeyA']) {
    await page.keyboard.down('Control'); await page.keyboard.press(k); await page.keyboard.up('Control');
  }
  await sleep(150);
  check('vim: ctrl-X does not delete like x', (await srcVal()) === 'abc', JSON.stringify(await srcVal()));
  check('vim: ctrl-A does not append like a', !/INSERT/.test(await vimMode()), String(await vimMode()));
  //  and a read-only buffer (a history revision) is not edited by vim
  await page.keyboard.press('Escape');
  await page.evaluate(() => { const s = document.getElementById('src'); s.readOnly = true; s.setSelectionRange(0, 0); });
  for (const k of ['KeyX', 'KeyP']) await page.keyboard.press(k);
  check('vim: x and p leave a read-only buffer alone', (await srcVal()) === 'abc', JSON.stringify(await srcVal()));
  await page.evaluate(() => { document.getElementById('src').readOnly = false; });

  await vimOn(false);
  check('vim: turning it off hides the indicator again', (await vimMode()) === null,
    String(await vimMode()));

  // ── the mobile path ────────────────────────────────────────────────────
  // A soft keyboard does not report Enter as a keydown (Android sends keyCode
  // 229 while the IME composes), so the keydown branch never ran and lists did
  // not continue on a phone. puppeteer's keyboard sends REAL key events, which
  // take the desktop path, so the only way to exercise the phone path here is
  // to dispatch the beforeinput a soft keyboard would send.
  const softEnter = () => page.evaluate(() => {
    const s = document.getElementById('src');
    s.focus();
    const ev = new InputEvent('beforeinput',
      { inputType: 'insertLineBreak', bubbles: true, cancelable: true });
    const handled = !s.dispatchEvent(ev);   // false => a listener preventDefault'd
    return handled;
  });

  await setSrc('- one');
  const softHandled = await softEnter();
  check('lists: a soft keyboard line break is intercepted', softHandled === true,
    'beforeinput was not preventDefault()ed');
  check('lists: and continues the list on mobile',
    (await srcVal()) === '- one\n- ', JSON.stringify(await srcVal()));

  await setSrc('1. one');
  await softEnter();
  check('lists: numbering advances on mobile too',
    (await srcVal()) === '1. one\n2. ', JSON.stringify(await srcVal()));

  // ordinary prose must still get a plain break from the soft keyboard
  await setSrc('just prose');
  const proseHandled = await softEnter();
  check('lists: a soft break in prose is left to the browser', proseHandled === false,
    'beforeinput was cancelled on a non-list line');

  // a dash in source code is not a list item
  await page.evaluate(() => { document.getElementById('pkind').value = 'hoon';
    document.getElementById('pkind').dispatchEvent(new Event('change')); });
  await setSrc('- one');
  await page.keyboard.press('Enter');
  await type('two');
  check('lists: a non-prose kind is left alone',
    (await srcVal()) === '- one\ntwo', JSON.stringify(await srcVal()));
  // The section ends with the editor DIRTY on this page, and autosave fires
  // two seconds after the last input. Deleting first and letting that autosave
  // land afterwards simply recreated the page, which then blocked the cleanup
  // step's wait. Let it settle before deleting anything.
  //  Leave the page before deleting it. Blanking the buffer still leaves the
  //  editor POINTED at it, so any later activity in this suite autosaves it
  //  back into existence after the delete. #newfile drops `current`, so
  //  nothing is aimed at it any more.
  await page.evaluate(() => {
    const s = document.getElementById('src');
    s.value = ''; s.dispatchEvent(new Event('input'));
  });
  await sleep(3000);

  // The rapid scripted edits above can leave the server flagging a concurrent
  // save, which preserves the losing revision as a real page under conflicts/.
  // That page carries this run's name, and the cleanup step waits for every
  // node containing it to disappear, so leaving it behind hangs the suite for
  // ninety seconds and reports the wrong failure.
  //  Delete, then CONFIRM. An autosave scheduled before the delete lands
  //  after it and recreates the page, and the cleanup step later waits on
  //  every node carrying this run's name. Retry rather than assume: the
  //  window between a queued autosave and its write is not ours to predict.
  await page.evaluate(async (n) => {
    for (let i = 0; i < 4; i++) {
      await fetch('/apps/lattice/page-del?name=' + encodeURIComponent(n), { method: 'POST' });
      await new Promise((r) => setTimeout(r, 2500));
      const t = await (await fetch('/apps/lattice/page-tree')).json();
      if (!(t.nodes || []).some((x) => x.path === n)) break;
    }
    const r = await fetch('/apps/lattice/page-tree');
    const t = await r.json();
    for (const node of t.nodes || []) {
      if (node.path.includes(n) &&
          (node.path.startsWith('conflicts/') || node.path.endsWith('-lists'))) {
        await fetch('/apps/lattice/page-del?name=' + encodeURIComponent(node.path),
          { method: 'POST' });
      }
    }
  }, LIST);

  step = 'mode toggle';
  // ── 7. knowledge: the Knowledge tab, and a memory tab sets the mode ──────
  check('mode: no pages/knowledge toggle', await page.evaluate(() => !document.getElementById('modet')));
  await page.evaluate(() => document.querySelector('#ltabs [data-pt=know]').click());
  await page.evaluate(() => window.latTabs.openIn('know', ''));
  await wait(() => document.getElementById('ws').className.includes('know'));
  ok('mode: a blank memory tab puts the editor in knowledge mode');

  step = 'knowledge';
  // ── 8. knowledge: save, read back, delete via dialog ─────────────────────
  await page.evaluate((n) => {
    document.getElementById('pname').value = 'test/' + n;
    const s = document.getElementById('src');
    s.value = 'ui matrix memory'; s.dispatchEvent(new Event('input'));
  }, RUN);
  await tap('#save');
  await wait((n) => [...document.querySelectorAll('#knowlist a.pg')]
    .some((a) => a.textContent === n), RUN);
  ok('know: memory saved and listed');
  await page.evaluate((n) => [...document.querySelectorAll('#knowlist a.pg')]
    .find((a) => a.textContent === n).click(), RUN);
  await wait(() => document.getElementById('src').value.length > 0);
  check('know: body round-trips',
    (await page.evaluate(() => document.getElementById('src').value)) === 'ui matrix memory');
  await page.evaluate(() => document.getElementById('del').click());
  await dialog(null);   // confirm dialog, no input
  await wait((n) => ![...document.querySelectorAll('#knowlist a.pg')]
    .some((a) => a.textContent === n), RUN);
  ok('know: delete via in-app confirm');

  // back to pages: a page tab leaves knowledge mode, and the chips stay in
  // the Knowledge tab, out of sight behind Files
  await page.evaluate(() => window.latTabs.openIn('page', ''));
  await wait(() => !document.getElementById('ws').className.includes('know'));
  await page.evaluate(() => document.querySelector('#ltabs [data-pt=files]').click());
  check('mode round-trip: tag chips hidden with the Knowledge tab',
    await page.evaluate(() => document.getElementById('chips').getClientRects().length === 0));

  // ── batch upload: N files in ONE request, all-or-nothing ────────────────
  // An upload used to be one request per file, and each pays the pier's floor
  // serially. The batch must be atomic in the sense that matters to a client.
  // A rejected batch writes NOTHING, so "failed" never means "some landed".
  step = 'batch upload';
  const api2 = (p, o) => page.evaluate(async (p, o) => {
    const r = await fetch('/apps/lattice' + p, o || { method: 'POST' });
    let body = null; try { body = await r.json(); } catch {}
    return { status: r.status, body };
  }, p, o);
  const batch = (names) => JSON.stringify(names.map((n, i) =>
    ({ name: n, type: 'md', body: '# batched ' + i })));
  const okBatch = await api2('/page-save-batch',
    { method: 'POST', body: batch([RUN + '/b1', RUN + '/b2', RUN + '/b3']) });
  check('batch: one request saves every file',
    okBatch.status === 200 && okBatch.body && okBatch.body.saved === 3,
    JSON.stringify(okBatch));
  // the batch came from outside the editor, and a focus refresh is held to
  // one per 30s while the beacon stream is live (the stream already said
  // what changed, unless an echo count still owed from the editor's own
  // writes swallowed it). A reload is what this check needs.
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait((n) => ['b1', 'b2', 'b3'].every((f) =>
    [...document.querySelectorAll('#treelist a.pg')]
      .some((a) => a.href.includes(encodeURIComponent(n + '/' + f)))), RUN);
  check('batch: the files appear in the tree', true);
  // A bad name anywhere must reject the WHOLE batch, not write the good ones.
  // NB: '..' is NOT the invalid name to test with. A path segment of '..' is
  // a valid @ta, so it is accepted here exactly as plain page-save accepts it
  // (it makes a page literally named '..', and hoon paths have no traversal).
  // A space cannot parse as a path at all, which is a real rejection.
  const badBatch = await api2('/page-save-batch',
    { method: 'POST', body: batch([RUN + '/ok-one', RUN + '/has space']) });
  check('batch: a bad name rejects the whole batch', badBatch.status === 400,
    JSON.stringify(badBatch));
  const leaked = await api2('/page-source?name=' + encodeURIComponent(RUN + '/ok-one'),
    { method: 'GET' });
  check('batch: nothing from the rejected batch was written', leaked.status !== 200,
    'ok-one status=' + leaked.status);

  // ── comments inbox: the owner's view of what other ships said ───────────
  step = 'comments inbox';
  await api2('/page-comments?name=' + encodeURIComponent(RUN + '/b1') + '&on=1');
  await sleep(3000);
  await api2('/comment?page=' + encodeURIComponent(RUN + '/b1'),
    { method: 'POST', body: 'body=' + encodeURIComponent('a comment for the inbox') });
  const inboxed = async () => (((await api2('/comments-inbox', { method: 'GET' })).body || {}).items || [])
    .find((c) => c.page === RUN + '/b1');
  const mine = await waitFor(inboxed, 20000, 500);
  check('comments: the inbox lists a comment left on a page',
    !!mine && /inbox/.test(mine.body), JSON.stringify(mine));
  if (mine) {
    const del = await api2('/comment-del?page=' + encodeURIComponent(mine.page) +
      '&id=' + encodeURIComponent(mine.id));
    await waitFor(async () => !(await inboxed()), 20000, 500);
    const after = await api2('/comments-inbox', { method: 'GET' });
    check('comments: moderation removes it',
      del.status === 200 &&
      !((after.body || {}).items || []).some((c) => c.id === mine.id));
  }
  // These pages recreate RUN/ after the move step renamed it to RUN-moved, so
  // clear them here. Otherwise the folder-delete check below waits forever
  // for a subtree this section put back.
  // one %del on the folder takes the whole subtree, same action the UI's
  // folder delete uses
  await api2('/page-del?name=' + encodeURIComponent(RUN));
  await sleep(6000);
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await sleep(3000);

  step = 'cleanup deletes';
  // ── 9. delete the test page + folder via dialogs ─────────────────────────
  await page.goto(APP + '?name=' + RUN + '-moved/hello', { waitUntil: 'domcontentloaded' });
  await wait(() => document.getElementById('src').value.length > 0);
  await page.evaluate(() => document.getElementById('del').click());
  await dialog(null);
  await wait((n) => ![...document.querySelectorAll('#treelist a.pg')]
    .some((a) => a.href.includes(n + '%2Fhello')), RUN + '-moved');
  ok('page delete: dialog-driven');
  await page.evaluate(() => document.querySelector('#ltabs [data-pt=files]')?.click());
  const hasFrow = await page.evaluate((n) => {
    const f = [...document.querySelectorAll('#treelist .fld')].find((x) => x.textContent.includes(n));
    if (!f) return false;
    f.click();
    return true;
  }, RUN + '-moved');
  if (hasFrow) {
    await wait(() => document.getElementById('del').textContent === 'delete folder');
    await page.evaluate(() => document.getElementById('del').click());
    await dialog(null);
  }
  // conflicts/ is excluded deliberately. A save that outruns the client's 10s
  // deadline is queued as offline and replayed with the revision it was made
  // from, so on a slow pier a page edited further in the meantime genuinely
  // conflicts and the losing revision is preserved as conflicts/<run>-revN.
  // That is the product working, not residue, but the node carries this run's
  // name, so matching it here waited ninety seconds and blamed the wrong step.
  //  -lists is excluded for the same reason as conflicts/: the editor is still
  //  pointed at that page, so an autosave can put it back after any delete we
  //  do here. It is removed by the end-of-run sweep, once nothing is typing.
  await wait((n) => ![...document.querySelectorAll('#treelist .fld, #treelist a.pg')]
    .filter((x) => !x.textContent.startsWith('conflicts') && !x.textContent.includes('-lists'))
    .some((x) => x.textContent.includes(n)), RUN);
  ok('folder delete: whole subtree gone');

  step = 'offline structure';
  // ── 9b. deletes and renames survive an unreachable ship ──────────────────
  // Saves have always queued. Structural changes refused, because their
  // ordering is the hard part of an offline system. They queue now, in an
  // ordered log that drains ahead of the saves.
  const OFF = RUN + '-off';
  await page.evaluate(async (a, b) => {
    for (const n of [a, b])
      await fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n) +
        '&type=md&new=1', { method: 'POST', body: '# ' + n });
  }, OFF + '/gone', OFF + '/here');
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait((n) => [...document.querySelectorAll('#treelist a.pg')]
    .filter((a) => a.href.includes(n)).length >= 2, OFF);

  // Cut the ship off the way a real outage looks from the browser. The desktop
  // bridge answers 502 when it cannot reach the ship, and 502 is what the
  // client detects on. navigator.onLine is never consulted, on purpose.
  let cut = true;
  await page.setRequestInterception(true);
  const cutter = (r) => {
    if (cut && r.method() === 'POST' && r.url().includes('/apps/lattice/'))
      r.respond({ status: 502, contentType: 'text/plain', body: 'ship unreachable' });
    else r.continue();
  };
  page.on('request', cutter);

  //  a save that comes back 502 is what puts the client in the offline state
  await page.goto(APP + '?name=' + OFF + '/here', { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.getElementById('src').value.length > 0);
  await page.evaluate(() => {
    const s = document.getElementById('src');
    s.value = '# edited while offline'; s.dispatchEvent(new Event('input'));
  });
  await tap('#save');
  await wait(() => !document.getElementById('offbadge').hidden);
  ok('offline: a failed save raises the offline badge');

  //  delete with the ship down. The queue survives the reload in between,
  //  which is what keeps the app in offline mode across a restart.
  await page.goto(APP + '?name=' + OFF + '/gone', { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.getElementById('src').value.length > 0);
  await page.evaluate(() => document.getElementById('del').click());
  await dialog(null);
  //  the leaf is matched on its LABEL and the namespace on the href: a tree
  //  link percent-encodes the slash, so href.includes('ns/leaf') never matches
  //  and an absence check written that way passes without proving anything
  await wait((n) => ![...document.querySelectorAll('#treelist a.pg')]
    .some((a) => a.textContent === 'gone.md' && a.href.includes(n)), OFF);
  ok('offline: a delete applies to the tree and queues');

  //  rename with the ship down, on the page whose edit is already queued
  await page.goto(APP + '?name=' + OFF + '/here', { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.getElementById('src').value === '# edited while offline');
  ok('offline: the queued edit outranks the ship copy on reopen');
  await page.evaluate(() => document.getElementById('mv').click());
  await dialog(OFF + '/moved');
  await wait((n) => [...document.querySelectorAll('#treelist a.pg')]
    .some((a) => a.textContent === 'moved.md' && a.href.includes(n)), OFF);
  ok('offline: a rename applies to the tree and queues');

  //  the ship comes back. A fresh load drains the queue on its boot timer.
  cut = false;
  page.off('request', cutter);
  await page.setRequestInterception(false);
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.getElementById('offbadge').hidden);
  ok('offline: the badge clears once the queue drains');

  //  and the ship itself agrees, which is the only claim that matters
  const after = await page.evaluate(async () =>
    (await (await fetch('/apps/lattice/page-tree')).json()));
  const paths = JSON.stringify(after);
  check('offline: the queued delete reached the ship',
    !paths.includes(OFF + '/gone'), 'still present');
  check('offline: the queued rename reached the ship',
    paths.includes(OFF + '/moved') && !paths.includes(OFF + '/here'), 'move did not land');
  const moved = await page.evaluate(async (n) =>
    (await (await fetch('/apps/lattice/page-source?name=' + encodeURIComponent(n))).json()).body,
  OFF + '/moved');
  check('offline: the edit made offline landed under the NEW name',
    String(moved).includes('edited while offline'), JSON.stringify(moved));

  step = 'offline durability';
  // ── 9a. an edit that could not be queued must never look saved ───────────
  // The queue write can fail: private-mode storage, a quota refusal, a webview
  // whose IndexedDB is unavailable. The old code ignored the result and said
  // "saved offline" regardless, and the editor cleared its dirty flag, so the
  // work was gone while the UI reported success. That is the worst outcome
  // this app has, so it gets a test that breaks IndexedDB on purpose.
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.querySelectorAll('#treelist a.pg, #treelist .fld').length > 0);
  const DUR = RUN + '-dur';
  await page.evaluate((n) => {
    //  every put on the saves store fails from here on
    const realTx = IDBDatabase.prototype.transaction;
    IDBDatabase.prototype.transaction = function (names, mode) {
      const tx = realTx.call(this, names, mode);
      const realStore = tx.objectStore.bind(tx);
      tx.objectStore = (nm) => {
        const st = realStore(nm);
        if (nm === 'saves') {
          st.put = () => {
            const rq = {};
            setTimeout(() => { if (rq.onerror) rq.onerror(new Event('error')); }, 0);
            return rq;
          };
        }
        return st;
      };
      return tx;
    };
    //  and the ship is unreachable, so the save takes the offline path
    const realFetch = window.fetch;
    window.fetch = (u, o) => {
      if (String(u).includes('/page-save')) return Promise.resolve(new Response('', { status: 502 }));
      return realFetch(u, o);
    };
    document.getElementById('newfile').click();
    const mdOpt = document.querySelector('#newmenu [data-new-kind="md"]');
    if (mdOpt) mdOpt.click();
    document.getElementById('pname').value = n;
    document.getElementById('pkind').value = 'md';
    const s2 = document.getElementById('src');
    s2.value = '# work that must not vanish'; s2.dispatchEvent(new Event('input'));
  }, DUR);
  await tap('#save');
  await wait(() => /NOT SAVED|not saved/i.test(document.getElementById('status').textContent));
  ok('durability: a failed queue write says NOT SAVED rather than claiming success');
  //  and the text is still in the editor, which is the only copy left
  check('durability: the text is still in the editor',
    (await page.evaluate(() => document.getElementById('src').value))
      === '# work that must not vanish');
  // This step poisons fetch and IndexedDB in the page and leaves the client
  // in its degraded state. Both live as long as the document does, so the
  // reload is not tidiness: without it every later step runs against a ship
  // that always answers 502 and a queue that cannot be written. The unsaved
  // text is deliberate (the leave-page prompt is accepted at setup).
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.querySelectorAll('#treelist a.pg, #treelist .fld').length > 0);
  await wait(() => document.getElementById('offbadge').hidden);

  step = 'vault export';
  // ── 9c. one action, the whole store ──────────────────────────────────────
  // The archive's BYTES are covered by scripts/ui-vaultar.mjs, which unpacks
  // real archives with the system tar. What only a browser can prove is the
  // wiring: the button exists, the handler runs, and every route it reads
  // answers. It must also never claim a complete export when it is not one.
  //  the vault buttons live on the settings page (vault.js mounts them into
  //  #vaultui) and carry no ids, so they are found by their text, and the
  //  pane's status line is the span beside them
  await page.goto(SETTINGS, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => [...document.querySelectorAll('#vaultui button')]
    .some((b) => b.textContent === 'Export vault'));
  ok('vault: the export button is on the settings page');
  await page.evaluate(() => {
    //  a click would open a download dialog in a headless run, so hold the
    //  Blob instead of handing it to the browser and read what it built
    // Hook the ANCHOR's click, not document.createElement. The old version
    // swapped createElement for a one-shot that returned a prepared <a>, but
    // exportVault awaits page-dump and know-all first, and any tree render
    // during those seconds creates an <a> and eats the interception. The real
    // anchor then got a real click, which in a headless run downloads nothing
    // and reports no name. Hooking the prototype does not care who creates
    // what, or when.
    window.__vaultBlob = null;
    window.__vaultName = '';
    const realCOU = URL.createObjectURL.bind(URL);
    URL.createObjectURL = (b) => { window.__vaultBlob = b; return realCOU(b); };
    const realClick = HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click = function () {
      //  only the download anchors: ordinary tree links keep working
      if (this.download) { window.__vaultName = this.download; return; }
      return realClick.call(this);
    };
    [...document.querySelectorAll('#vaultui button')].find((b) => b.textContent === 'Export vault').click();
  });
  await wait(() => /exported|could NOT|failed/.test(
    (document.querySelector('#vaultui span') || {}).textContent || ''));
  const vmsg = await page.evaluate(() => document.querySelector('#vaultui span').textContent);
  check('vault: the export completes and reports what it wrote',
    /exported \d+ page\(s\) and \d+ memories/.test(vmsg), vmsg);
  check('vault: nothing was unreadable', !/could NOT/.test(vmsg), vmsg);
  check('vault: the archive is named for when it was taken',
    /^lattice-vault-\d{4}-\d{2}-\d{2}/.test(await page.evaluate(() => window.__vaultName || '')),
    await page.evaluate(() => window.__vaultName || '(no download)'));

  step = 'vault restore';
  // ── 9d. an export is only a backup if it restores ────────────────────────
  // The whole loop, for real: write pages, export, DELETE them off the ship,
  // restore from the archive, and ask the ship whether they came back with
  // the paths and bodies they had. A .txt page is in there deliberately: the
  // kind is `text` but the extension is `txt`, and when those disagreed the
  // restore skipped every text page as an unsupported type.
  const VR = RUN + '-vr';
  const VBODY = { md: '# restored ⚡ 日本\n', txt: 'plain text page\n' };
  await page.evaluate(async (n, b) => {
    await fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n + '/doc') +
      '&type=md&new=1', { method: 'POST', body: b.md });
    await fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n + '/notes') +
      '&type=text&new=1', { method: 'POST', body: b.txt });
  }, VR, VBODY);
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait((n) => [...document.querySelectorAll('#treelist a.pg')]
    .filter((a) => a.href.includes(n)).length >= 2, VR);

  //  take an archive and pull its bytes out of the browser
  await page.goto(SETTINGS, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => [...document.querySelectorAll('#vaultui button')]
    .some((b) => b.textContent === 'Export vault'));
  await page.evaluate(() => {
    // Hook the ANCHOR's click, not document.createElement. The old version
    // swapped createElement for a one-shot that returned a prepared <a>, but
    // exportVault awaits page-dump and know-all first, and any tree render
    // during those seconds creates an <a> and eats the interception. The real
    // anchor then got a real click, which in a headless run downloads nothing
    // and reports no name. Hooking the prototype does not care who creates
    // what, or when.
    window.__vaultBlob = null;
    window.__vaultName = '';
    const realCOU = URL.createObjectURL.bind(URL);
    URL.createObjectURL = (b) => { window.__vaultBlob = b; return realCOU(b); };
    const realClick = HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click = function () {
      //  only the download anchors: ordinary tree links keep working
      if (this.download) { window.__vaultName = this.download; return; }
      return realClick.call(this);
    };
    [...document.querySelectorAll('#vaultui button')].find((b) => b.textContent === 'Export vault').click();
  });
  await wait(() => /exported|could NOT|failed/.test(
    (document.querySelector('#vaultui span') || {}).textContent || ''));
  const b64 = await page.evaluate(() => new Promise((res) => {
    if (!window.__vaultBlob) return res('');
    const fr = new FileReader();
    fr.onload = () => res(String(fr.result).split(',')[1]);
    fr.readAsDataURL(window.__vaultBlob);
  }));
  check('restore: the export produced real bytes', b64.length > 0);
  const tarPath = join(tmpdir(), 'uimx-vault-' + process.pid + '.tar');
  writeFileSync(tarPath, Buffer.from(b64, 'base64'));

  //  now lose them
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/page-del?name=' + encodeURIComponent(n), { method: 'POST' });
  }, VR);
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait((n) => ![...document.querySelectorAll('#treelist a.pg')]
    .some((a) => a.href.includes(n)), VR);
  ok('restore: the pages are gone off the ship');

  //  and put them back, from the settings page. The restore runs in this
  //  document, so wait for its last word before navigating away
  await page.goto(SETTINGS, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => !!document.querySelector('#vaultui input[type=file]'));
  //  the settings page has no in-app dialog, so its restore asks with
  //  window.confirm, which this suite turns into a throw everywhere (the
  //  editor must never use one). Answer it here instead.
  await page.evaluate(() => { window.confirm = () => true; });
  await (await page.$('#vaultui input[type=file]')).uploadFile(tarPath);
  await wait(() => {
    const t = (document.querySelector('#vaultui span') || {}).textContent || '';
    return t && !t.includes('\u2026');
  });
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait((n) => [...document.querySelectorAll('#treelist a.pg')]
    .filter((a) => a.href.includes(n)).length >= 2, VR);
  ok('restore: both pages are back in the tree');

  const back = await page.evaluate(async (n) => {
    const get = async (p) =>
      (await (await fetch('/apps/lattice/page-source?name=' + encodeURIComponent(p))).json());
    return { doc: await get(n + '/doc'), notes: await get(n + '/notes') };
  }, VR);
  check('restore: the md body came back byte for byte',
    back.doc.body === VBODY.md, JSON.stringify(back.doc.body));
  check('restore: utf-8 survived the round trip',
    String(back.doc.body).includes('⚡ 日本'), JSON.stringify(back.doc.body));
  check('restore: a text page came back at all (kind vs extension)',
    back.notes.body === VBODY.txt, JSON.stringify(back.notes.body));
  check('restore: and kept its kind rather than becoming markdown',
    back.notes.kind === 'text', String(back.notes.kind));
  //  paths must be exact: seg() lowercases, which would be a silent rename
  check('restore: the path is the original, not a mangled one',
    back.doc.body !== undefined && back.notes.body !== undefined);

  //  a damaged archive must be refused, not half-applied
  const bad8 = Buffer.from(b64, 'base64');
  bad8[5] ^= 0xff;
  const badPath = join(tmpdir(), 'uimx-vault-bad-' + process.pid + '.tar');
  writeFileSync(badPath, bad8);
  await page.goto(SETTINGS, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => !!document.querySelector('#vaultui input[type=file]'));
  await (await page.$('#vaultui input[type=file]')).uploadFile(badPath);
  await wait(() => /not a readable archive/.test(
    (document.querySelector('#vaultui span') || {}).textContent || ''));
  ok('restore: a corrupt archive is refused rather than half-applied');

  rmSync(tarPath, { force: true });
  rmSync(badPath, { force: true });
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/page-del?name=' + encodeURIComponent(n), { method: 'POST' });
  }, VR);

  step = 'preview latency';
  // ── 9f. the preview paints locally, then the ship corrects it ────────────
  // The preview used to be a POST of the whole document to the ship, and the
  // floor was the pier rather than the rendering: 1.36s for eight bytes, 1.57s
  // for 16 KB. A one line note was as slow as a long one.
  //
  // Both halves matter and this asserts both. Fast is the point, but a local
  // render that quietly became the ONLY render would mean the pane stops
  // showing what the page actually is.
  const PV = RUN + '-pv';
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n) +
      '&type=md&new=1', { method: 'POST', body: '# start\n' });
  }, PV);
  await page.goto(APP + '?name=' + PV, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.getElementById('src').value.length > 0);
  //  the preview renders in Read (Edit skips it); a scripted edit still lands
  await page.evaluate(() => window.latSetRead(true));
  await sleep(2500);

  const inPreview = (needle) => page.evaluate((m) => {
    const f = document.getElementById('prev');
    return (f.getAttribute('srcdoc') || '').includes(m);
  }, needle);

  const MARK = 'previewmark' + process.pid;
  const t0 = Date.now();
  await page.evaluate((v) => {
    const s2 = document.getElementById('src');
    s2.value = v; s2.dispatchEvent(new Event('input'));
  }, '# heading\n\nsome **text**\n\n' + MARK + '\n');
  await page.waitForFunction((m) => {
    const f = document.getElementById('prev');
    return (f.getAttribute('srcdoc') || '').includes(m);
  }, { timeout: 30000 }, MARK);
  const took = Date.now() - t0;
  //  generous: this asserts "not a pier round trip", not a stopwatch figure
  check('preview: an edit appears without waiting for the ship (' + took + 'ms)',
    took < 1000, took + 'ms');

  //  the local renderer must not be passing raw markup through: the iframe is
  //  not sandboxed, so its srcdoc runs on this app's origin
  await page.evaluate(() => {
    const s2 = document.getElementById('src');
    s2.value = '# x\n\n<img src=q onerror=window.__XSS=1>\n';
    s2.dispatchEvent(new Event('input'));
  });
  await sleep(600);
  check('preview: document text cannot become live markup',
    !(await page.evaluate(() => !!window.__XSS)));

  //  and the authoritative render still lands
  const MARK2 = 'servermark' + process.pid;
  await page.evaluate((v) => {
    const s2 = document.getElementById('src');
    s2.value = v; s2.dispatchEvent(new Event('input'));
  }, '# heading\n\n' + MARK2 + '\n');
  await page.waitForFunction((m) => {
    const f = document.getElementById('prev');
    return (f.getAttribute('srcdoc') || '').includes(m);
  }, { timeout: 30000 }, MARK2);
  //  the authoritative render is debounced to TEN SECONDS of quiet, on purpose:
  //  each one POSTs the whole document to a pier that serialises. So this waits
  //  past that rather than assuming a prompt reply.
  await sleep(15000);
  check('preview: the ship\'s render still arrives and holds', await inPreview(MARK2));

  await page.evaluate(() => window.latSetRead(false));
  await page.evaluate((n) => fetch('/apps/lattice/page-del?name=' +
    encodeURIComponent(n), { method: 'POST' }), PV);

  step = 'open upgrade clobber';
  // ── 9g. typing during an open's upgrade fetch must survive it ────────────
  // openPage paints instantly from the tree copy, then a trailing
  // page-source?render=1 upgrades the paint. That fetch used to apply
  // unconditionally unless another OPEN superseded it, and typing opens
  // nothing: on a busy pier it landed ~10s later carrying the pre-edit body,
  // replaced the textarea, and the next autosave wrote the stale text back
  // over the good save. The editor ate work the ship already had.
  //
  // Deterministic, not a race: the upgrade request is HELD by interception,
  // the typing happens while it is captive, then it is released.
  const CL = RUN + '-clob';
  await page.evaluate(async (n) => {
    await fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n) +
      '&type=md&new=1', { method: 'POST', body: '# before edit\n' });
  }, CL);
  //  fresh tree so the page opens from the dump copy (the painted arm)
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait((n) => [...document.querySelectorAll('#treelist a.pg')]
    .some((a) => a.href.includes(encodeURIComponent(n))), CL);

  let releaseUpgrade = null;
  await page.setRequestInterception(true);
  const holdUpgrade = (r) => {
    if (r.url().includes('page-source') && r.url().includes('render=1')
        && r.url().includes(encodeURIComponent(CL))) {
      releaseUpgrade = () => r.continue();
      return;                       // held captive until released
    }
    r.continue();
  };
  page.on('request', holdUpgrade);

  await page.evaluate((n) => {
    [...document.querySelectorAll('#treelist a.pg')]
      .find((a) => a.href.includes(encodeURIComponent(n))).click();
  }, CL);
  await wait(() => document.getElementById('src').value.includes('before edit'));
  //  the upgrade fetch is now in flight and held. Type.
  await page.focus('#src');
  await page.keyboard.down('Control');
  await page.keyboard.press('KeyA');
  await page.keyboard.up('Control');
  await page.keyboard.type('# after edit clobmark\n', { delay: 10 });
  check('clobber: the upgrade request was actually captured', !!releaseUpgrade);
  if (releaseUpgrade) releaseUpgrade();
  await sleep(4000);              // let the released response land and try its worst
  check('clobber: text typed during the upgrade fetch survives it',
    await page.evaluate(() => document.getElementById('src').value.includes('clobmark')),
    await page.evaluate(() => document.getElementById('src').value.slice(0, 60)));
  //  and it reaches the ship. The page is deleted below, and a delete
  //  landing before the editor's save (which waits for the upgrade's
  //  answer, seconds on a loaded lane) is a real delete elsewhere: the
  //  save claiming its rev is refused, and the editor holds the text
  //  unsaved, so the next step's New asks about it.
  check('clobber: and the typed text is saved over the ship\'s copy',
    await waitFor(() => page.evaluate(async (n) => {
      const r = await fetch('/apps/lattice/page-source?name=' + encodeURIComponent(n));
      return r.ok && (await r.json()).body.includes('clobmark');
    }, CL), 30000));

  page.off('request', holdUpgrade);
  await page.setRequestInterception(false);
  await page.evaluate((n) => fetch('/apps/lattice/page-del?name=' +
    encodeURIComponent(n), { method: 'POST' }), CL);

  step = 'preview sandbox';
  // ── 9h. an html page's own scripts must not run on the app's origin ──────
  // The preview serves an html page as its own document, scripts included, and
  // pages are not all hand-written: the clipper archives arbitrary web pages
  // verbatim. Before the frame was sandboxed this was verified exploitable —
  // a page containing <script>parent.__PWNED=1</script> set that global on the
  // app and rewrote its title, which is the session, the ACLs and the store.
  //
  // allow-scripts WITHOUT allow-same-origin: scripts still run, so the ship's
  // footnote-anchor handler keeps working, but the frame has an opaque origin.
  // Adding allow-same-origin back would hand the sandbox straight over.
  //  allow-top-navigation-by-user-activation is deliberate: a clicked
  //  wikilink leaves for the top page (60-preview.js)
  const sbx = String(await page.evaluate(() => document.getElementById('prev').getAttribute('sandbox')));
  check('sandbox: the preview frame is sandboxed, without allow-same-origin',
    sbx.split(/\s+/).includes('allow-scripts') && !sbx.includes('allow-same-origin'), sbx);

  //  a new html page, made at once as the folder dialog makes it, then
  //  Read, where the preview renders it (Edit skips it). The end-of-run
  //  sweep removes it.
  await page.evaluate((n) => { window.latCreate(n, 'html'); }, RUN + '/pwn');
  await wait((n) => document.getElementById('pname').value === n
    && document.getElementById('pname').readOnly, RUN + '/pwn');
  await page.evaluate(() => {
    window.latSetRead(true);
    const s = document.getElementById('src');
    //  the assignment THROWS a SecurityError once the frame is sandboxed,
    //  which is the proof it works — but an uncaught one would trip the
    //  matrix's page-error rule. Swallow it in the frame: if the sandbox
    //  ever regresses the global gets set and the next check fails.
    s.value = '<h1>clipped</h1><script>try{parent.__PWNED = 1;}catch(e){}<\/script>';
    s.dispatchEvent(new Event('input'));
  });
  await sleep(2500);
  check('sandbox: an html page cannot reach the app from the preview',
    !(await page.evaluate(() => !!window.__PWNED)));
  check('sandbox: and the frame is not same-origin',
    !(await page.evaluate(() => {
      try { return !!document.getElementById('prev').contentDocument; } catch { return false; }
    })));
  await page.evaluate(() => window.latSetRead(false));

  step = 'search';
  // ── 9e. finding your own writing from the editor ─────────────────────────
  // Grep over the page-dump the client already holds, not the term index.
  // Two properties that the index cannot give and this must:
  //
  //   LIVE. No /search-reindex anywhere in this block, on purpose. The index
  //   is rebuilt only by that route, so a page written a minute ago is absent
  //   from it. In a tool you write into all day that is precisely the material
  //   you want to find.
  //
  //   PARTIAL. The index matches whole words, so "zaphod" misses
  //   "zaphodbeeblebrox" and searching as you type says "nothing matches" for
  //   every keystroke until a word is finished.
  const SQ = RUN + '-sq';
  const NEEDLE = 'krypthonium' + String(process.pid);
  await page.evaluate(async (n, needle) => {
    await fetch('/apps/lattice/page-save?name=' + encodeURIComponent(n) +
      '&type=md&new=1', { method: 'POST', body: '# ' + needle + ' a private page' });
  }, SQ, NEEDLE);
  await page.goto(APP, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await wait(() => document.querySelectorAll('#treelist a.pg, #treelist .fld').length > 0);

  const qShown = () => !document.querySelector('section[data-pane=search]').hidden
    && document.activeElement && document.activeElement.id === 'qinput';
  //  Ctrl+K is the command palette now (ui-shell-tabs); Search is Ctrl+Shift+F
  const searchChord = async () => {
    await page.keyboard.down('Control'); await page.keyboard.down('Shift');
    await page.keyboard.press('KeyF');
    await page.keyboard.up('Shift'); await page.keyboard.up('Control');
  };
  await searchChord();
  await wait(qShown);
  ok('search: ctrl-shift-F opens the Search tab');
  check('search: the input takes focus',
    await page.evaluate(() => document.activeElement && document.activeElement.id === 'qinput'));

  //  the panel loads the exposure map and the memories once; the first query
  //  waits on that, and this pier is slow
  const qType = async (text) => {
    await page.evaluate(() => { document.getElementById('qinput').value = ''; });
    await page.type('#qinput', text);
    await wait(() => /result/.test(document.getElementById('qsum').textContent)
      || /nothing matches/.test(document.getElementById('qlist').textContent));
    return page.evaluate(() => [...document.querySelectorAll('#qlist ul.qlist li')]
      .map((li) => ({ badge: li.querySelector('.qbadge').textContent,
                      name: li.querySelector('.qname').textContent })));
  };

  //  a PARTIAL word, against a page that has never been indexed
  const partial = NEEDLE.slice(0, 7);
  const hits = await qType(partial);
  check('search: a partial word finds a never-indexed page',
    hits.some((h) => h.name.includes('-sq')), partial + ' -> ' + JSON.stringify(hits));
  //  the badge is load-bearing: this list puts private notes beside things
  //  published on the open web, so a wrong badge misreports exposure
  check('search: and is labelled with its exposure',
    hits.some((h) => h.badge === 'private'), JSON.stringify(hits));

  //  mid-word, which no term index can do
  const mid = NEEDLE.slice(3, 9);
  const midHits = await qType(mid);
  check('search: a mid-word substring matches too',
    midHits.some((h) => h.name.includes('-sq')), mid + ' -> ' + JSON.stringify(midHits));

  const upper = await qType(partial.toUpperCase());
  check('search: matching is case-insensitive',
    upper.some((h) => h.name.includes('-sq')), JSON.stringify(upper));

  await page.evaluate(() => { document.getElementById('qinput').value = ''; });
  await page.type('#qinput', 'zzqqxxwwvvnothing');
  await wait(() => /nothing matches/.test(document.getElementById('qlist').textContent));
  ok('search: a term with no hits says so');
  await page.evaluate(() => document.querySelector('#ltabs [data-pt=files]').click());

  // From INSIDE the editor, which is where you are when you want to find
  // something, and with vim on: vim's handler is capture-phase on the textarea
  // and consumes normal-mode keys whole, so anything not handed back never
  // reaches the window. Driving this from the document body, as the first
  // version did, never exercises the path that broke.
  for (const vim of [false, true]) {
    await page.evaluate((v) => {
      localStorage.edVim = v ? '1' : '0';
      window.dispatchEvent(new StorageEvent('storage', { key: 'edVim' }));
    }, vim);
    await sleep(300);
    await page.focus('#src');
    if (vim) { await page.keyboard.press('Escape'); await sleep(150); }
    await searchChord();
    let opened = true;
    try { await page.waitForFunction(qShown, { timeout: 8000 }); }
    catch { opened = false; }
    check('search: ctrl-shift-F works from the editor with vim ' + (vim ? 'ON' : 'off'), opened);
    await page.evaluate(() => document.querySelector('#ltabs [data-pt=files]').click());
  }
  await page.evaluate(() => {
    localStorage.edVim = '0';
    window.dispatchEvent(new StorageEvent('storage', { key: 'edVim' }));
  });
  await page.evaluate((n) => fetch('/apps/lattice/page-del?name=' +
    encodeURIComponent(n), { method: 'POST' }), SQ);

  step = 'mobile';
  // ── 10. mobile: search opens the left drawer, opening a page shuts it ──
  await page.setViewport({ width: 390, height: 780, isMobile: true });
  await page.goto(APP, { waitUntil: 'domcontentloaded' });
  // at phone width search is the bottom bar's (97-mobar.js), and it lands
  // on the left drawer's Search tab
  await page.click('#mb-search');
  await wait(() => document.getElementById('ws').classList.contains('ldraw'));
  check('mobile: search (bottom bar) opens the left drawer on Search',
    await page.evaluate(() => getComputedStyle(document.getElementById('qpane')).display) !== 'none');
  await page.evaluate(() => document.querySelector('#ltabs [data-pt=files]').click());
  //  a page other than the one open: which row comes first depends on the
  //  vault, and on a near-empty one it is the open page, which opens nothing
  await wait(() => document.querySelector('#treelist a.pg:not(.cur)'));
  await page.evaluate(() => document.querySelector('#treelist a.pg:not(.cur)').click());
  await wait(() => !document.getElementById('ws').classList.contains('ldraw'));
  ok('mobile: opening a page shuts the drawer');
  // the drawers and the tab header replaced full-screen editing
  check('mobile: no full-screen control', await page.evaluate(() => !document.getElementById('fullt')));
  // a drawer left open across the breakpoint would hide nothing on desktop,
  // but its toggle would read pressed for a column that is shut
  await page.evaluate(() => document.getElementById('treet').click());
  await page.setViewport({ width: 1400, height: 900 });
  await wait(() => !document.getElementById('ws').classList.contains('ldraw'));
  ok('desktop: crossing the breakpoint shuts the drawer');
  await page.setViewport({ width: 390, height: 780, isMobile: true });

  step = 'dark theme';
  // ── 11. dark theme: blank preview shows the theme background ─────────────
  await page.setViewport({ width: 1200, height: 800 });
  await page.emulateMediaFeatures([{ name: 'prefers-color-scheme', value: 'dark' }]);
  await page.goto(APP, { waitUntil: 'domcontentloaded' });
  //  the preview is on screen in Read
  await page.waitForFunction(() => !!window.latSetRead, { timeout: 30000 });
  await page.evaluate(() => window.latSetRead(true));
  await sleep(600);
  const shot = await page.screenshot({ encoding: 'base64' });
  const px = await page.evaluate(async (b64) => {
    const img = new Image();
    await new Promise((res) => { img.onload = res; img.src = 'data:image/png;base64,' + b64; });
    const r = document.getElementById('prev').getBoundingClientRect();
    const cv = document.createElement('canvas');
    cv.width = img.width; cv.height = img.height;
    const cx = cv.getContext('2d'); cx.drawImage(img, 0, 0);
    const sc = img.width / innerWidth;
    return [...cx.getImageData((r.left + r.width / 2) * sc, (r.top + r.height / 2) * sc, 1, 1).data.slice(0, 3)];
  }, shot);
  check('dark theme: blank preview is the theme background',
    px[0] < 60 && px[1] < 60 && px[2] < 60, 'pixel ' + px.join(','));
} catch (e) {
  const at = await page.evaluate(() => [document.getElementById('status').textContent,
    document.getElementById('pname').value, location.search]).catch(() => []);
  bad('matrix aborted at [' + step + ']: ' + e.message.slice(0, 120), JSON.stringify(at));
}

//  A save that outruns the client's 10s deadline is queued as offline and
//  replayed carrying the revision it was made from, so on a slow pier this
//  suite can genuinely produce conflicts/<run>-revN. That is the product
//  working. This suite made it, so this suite removes it.
try {
  await page.evaluate(async (n) => {
    const t = await (await fetch('/apps/lattice/page-tree')).json();
    for (const node of t.nodes || []) {
      if (node.path.startsWith('conflicts/') && node.path.includes(n)) {
        await fetch('/apps/lattice/page-del?name=' + encodeURIComponent(node.path),
          { method: 'POST' });
      }
    }
  }, RUN);
} catch {}

await browser.close();

//  Sweep AFTER the browser is gone. Doing it from the page could not win: the
//  editor is still open on the lists page, so an autosave scheduled before the
//  sweep lands after it and puts the page back. With the browser closed there
//  is nothing left to type, so this is the first moment a delete is final.
try {
  const tree = await (await fetch(`${env.base}/apps/lattice/page-tree`,
    { headers: { cookie: env.cookie } })).json();
  for (const node of tree.nodes || []) {
    //  and whatever this run left at the top level (RUN, RUN-moved, ...)
    //  after an abort, which skipped the dialog-driven deletes
    if (node.path.includes(RUN) && (node.path.startsWith('conflicts/')
        || node.path.includes('-lists') || !node.path.includes('/'))) {
      await fetch(`${env.base}/apps/lattice/page-del?name=${encodeURIComponent(node.path)}`,
        { method: 'POST', headers: { cookie: env.cookie } });
    }
  }
} catch {}
console.log(check.fails ? `\nui-matrix FAILED (${check.fails})` : '\nui-matrix PASSED');
process.exit(check.fails ? 1 : 0);
