#!/usr/bin/env node
// Fast local unit tests for:
// 1. Default home view vs. published /index navigation (app.hoon + omni-autocomplete + 29-fhead.js)
// 2. Bookmark (star) button toggle, state/ARIA feedback, cache sync, and non-page gating
//    (bm-script, marks-script, pdf-script, 29-fhead.js, 31-marks.js, index.html).
// Runs offline in Node (no ship or browser required) and is picked up by CI's
// pure-function scripts/ui-*.mjs glob.
import { readFileSync } from 'fs';
import { dirname, join } from 'path';
import { fileURLToPath } from 'url';
import vm from 'vm';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const readSrc = (rel) => readFileSync(join(ROOT, rel), 'utf8');

let failed = 0;
function check(label, ok, detail = '') {
  if (ok) {
    console.log('  ok   - ' + label);
  } else {
    failed++;
    console.error('  FAIL - ' + label + (detail ? ': ' + detail : ''));
  }
}

const appHoon = readSrc('code/nex/lattice/app.hoon');
const fheadSrc = readSrc('ui-src/lattice/29-fhead.js');
const marksSrc = readSrc('ui-src/lattice/31-marks.js');
const indexHtml = readSrc('code/nex/lattice/ui-app/index.html');

function extractHoonScript(armName, pattern) {
  const m = pattern.exec(appHoon);
  check(`app.hoon ${armName} extracts cleanly`, Boolean(m));
  return m ? m[1] : null;
}

function makeClassList(initial = []) {
  const set = new Set(initial);
  return {
    add: (...cs) => cs.forEach((c) => set.add(c)),
    remove: (...cs) => cs.forEach((c) => set.delete(c)),
    contains: (c) => set.has(c),
    toggle(c, force) {
      if (force === undefined) {
        if (set.has(c)) { set.delete(c); return false; }
        set.add(c); return true;
      }
      if (force) set.add(c); else set.delete(c);
      return Boolean(force);
    },
  };
}

function makeButton({ dataUrl = null, text = '☆' } = {}) {
  const attrs = new Map();
  if (dataUrl !== null) attrs.set('data-url', dataUrl);
  let html = text;
  return {
    disabled: false,
    hidden: false,
    title: 'Bookmark this page',
    onclick: null,
    classList: makeClassList(),
    get innerHTML() { return html; },
    set innerHTML(v) {
      html = String(v);
      this.textContent = html.replace(/&#9733;/g, '★').replace(/&#9734;/g, '☆');
    },
    textContent: text,
    getAttribute: (k) => (attrs.has(k) ? attrs.get(k) : null),
    setAttribute: (k, v) => attrs.set(k, String(v)),
    removeAttribute: (k) => attrs.delete(k),
    closest: () => null,
    _attrs: attrs,
  };
}

const flush = () => new Promise((r) => setTimeout(r, 0));

// 1. bm-script: toggle on/off, ARIA/icon/class feedback, cache sync, races, non-page guard
const bmJs = extractHoonScript('bm-script', /\+\+\s+bm-script[\s\S]*?'<script>([\s\S]*?)<\/script>'/);
if (bmJs) {
  function bootBm({
    dataUrl = 'urb://~zod/notes/one',
    inputVal = dataUrl,
    title = 'Note One',
    storage = {},
    fetchImpl = null,
  } = {}) {
    const btn = makeButton({ dataUrl });
    const inp = { value: inputVal };
    const listeners = new Map();
    const calls = [];
    const defaultFetch = (url, opts) => {
      calls.push({ url, method: (opts && opts.method) || 'GET' });
      if (url === '/apps/lattice/bookmarks') {
        return Promise.resolve({ ok: true, json: () => Promise.resolve({ ok: true, items: [] }) });
      }
      return Promise.resolve({ ok: true, json: () => Promise.resolve({ ok: true }) });
    };
    const ctx = {
      document: {
        title,
        querySelector: (sel) => {
          if (sel === '.bm') return btn;
          if (sel === '.bar input') return inp;
          return null;
        },
      },
      localStorage: storage,
      encodeURIComponent,
      Date,
      JSON,
      Array,
      Promise,
      addEventListener(type, fn) {
        if (!listeners.has(type)) listeners.set(type, []);
        listeners.get(type).push(fn);
      },
      fetch: fetchImpl || defaultFetch,
    };
    vm.runInNewContext(bmJs, ctx);
    const fire = (type, ev) => (listeners.get(type) || []).forEach((fn) => fn(ev));
    return { btn, inp, storage, calls, fire };
  }

  // 1a. Bookmark then unbookmark toggle cycle
  {
    const url = 'urb://~zod/notes/one';
    const b = bootBm({
      dataUrl: url,
      inputVal: 'user typed something else',
      title: 'Note One',
      storage: { latBm: JSON.stringify({ t: Date.now(), u: ['urb://~zod/other'] }) },
    });
    check('bm-script starts unbookmarked when URL is not in cache',
      b.btn.textContent === '☆' && !b.btn.classList.contains('on')
      && b.btn.getAttribute('aria-pressed') !== 'true');

    b.btn.onclick();
    await flush();
    check('bm-script click 1 POSTs /bookmark with data-url and page title (ignoring edited input)',
      b.calls.length === 1 && b.calls[0].method === 'POST'
      && b.calls[0].url === `/apps/lattice/bookmark?url=${encodeURIComponent(url)}&title=${encodeURIComponent('Note One')}`,
      JSON.stringify(b.calls));
    check('bm-script click 1 updates icon, class, aria-pressed, constant aria-label, tooltip, and cache',
      b.btn.innerHTML === '&#9733;' && b.btn.classList.contains('on')
      && b.btn.getAttribute('aria-pressed') === 'true'
      && b.btn.title === 'Remove bookmark' && b.btn.getAttribute('aria-label') === 'Bookmark this page'
      && JSON.parse(b.storage.latBm).u.includes(url));

    b.btn.onclick();
    await flush();
    check('bm-script click 2 POSTs /unbookmark for the already-bookmarked page',
      b.calls.length === 2 && b.calls[1].method === 'POST'
      && b.calls[1].url === `/apps/lattice/unbookmark?url=${encodeURIComponent(url)}`,
      JSON.stringify(b.calls));
    check('bm-script click 2 restores hollow star, clears .on, updates aria/title, and drops from cache',
      b.btn.innerHTML === '&#9734;' && !b.btn.classList.contains('on')
      && b.btn.getAttribute('aria-pressed') === 'false'
      && b.btn.title === 'Bookmark this page' && b.btn.getAttribute('aria-label') === 'Bookmark this page'
      && !JSON.parse(b.storage.latBm).u.includes(url)
      && JSON.parse(b.storage.latBm).u.includes('urb://~zod/other'));
  }

  // 1b. Starts bookmarked from cache -> first click unbookmarks cleanly
  {
    const url = 'urb://~zod/notes/saved';
    const b = bootBm({
      dataUrl: url,
      storage: { latBm: JSON.stringify({ t: Date.now(), u: [url] }) },
    });
    check('bm-script paints bookmarked state immediately from fresh cache',
      b.btn.innerHTML === '&#9733;' && b.btn.classList.contains('on')
      && b.btn.getAttribute('aria-pressed') === 'true' && b.btn.title === 'Remove bookmark');
    b.btn.onclick();
    await flush();
    check('bm-script unbookmarks on first click when page is already bookmarked',
      b.calls.length === 1 && b.calls[0].url === `/apps/lattice/unbookmark?url=${encodeURIComponent(url)}`
      && b.btn.innerHTML === '&#9734;' && !b.btn.classList.contains('on')
      && b.btn.getAttribute('aria-pressed') === 'false');
  }

  // 1c. Failed POST does not lie about state, and busy guard blocks double-clicks
  {
    let resolveReq;
    let count = 0;
    const b = bootBm({
      storage: { latBm: JSON.stringify({ t: Date.now(), u: [] }) },
      fetchImpl: () => {
        count++;
        return new Promise((r) => { resolveReq = r; });
      },
    });
    b.btn.onclick();
    b.btn.onclick();
    check('bm-script blocks concurrent double-click while POST is in flight',
      count === 1 && b.btn.getAttribute('aria-busy') === 'true');
    resolveReq({ ok: false });
    await flush();
    check('bm-script leaves state unchanged on failed POST and clears aria-busy',
      !b.btn.classList.contains('on') && b.btn.getAttribute('aria-busy') === null);
  }

  // 1d. Cold cache: click before /bookmarks resolves awaits the real list first
  // so an already-bookmarked page unbookmarks instead of clobbering its folder/title.
  {
    let resolveList;
    const url = 'urb://~zod/notes/already-saved';
    const seen = [];
    const b = bootBm({
      dataUrl: url,
      storage: {},
      fetchImpl: (u, opts) => {
        seen.push({ url: u, method: (opts && opts.method) || 'GET' });
        if (u === '/apps/lattice/bookmarks') {
          return new Promise((r) => { resolveList = r; });
        }
        return Promise.resolve({ ok: true });
      },
    });
    b.fire('load');
    b.btn.onclick();
    await flush();
    check('bm-script cold-cache click reuses in-flight /bookmarks before toggling',
      seen.length === 1 && seen[0].url === '/apps/lattice/bookmarks' && b.btn.getAttribute('aria-busy') === 'true',
      JSON.stringify(seen));
    resolveList({ ok: true, json: () => Promise.resolve({ ok: true, items: [{ url }, { url: 'urb://~zod/other' }] }) });
    await flush();
    await flush();
    check('bm-script cold-cache click unbookmarks when server list already contains the page',
      seen.length === 2 && seen[1].url === `/apps/lattice/unbookmark?url=${encodeURIComponent(url)}`
      && !b.btn.classList.contains('on') && b.btn.innerHTML === '&#9734;'
      && JSON.stringify(JSON.parse(b.storage.latBm).u) === JSON.stringify(['urb://~zod/other']),
      JSON.stringify({ seen, latBm: b.storage.latBm }));
  }

  // 1e. Cold cache where /bookmarks fails does not blindly POST or flip state
  {
    const seen = [];
    const b = bootBm({
      dataUrl: 'urb://~zod/notes/offline',
      storage: {},
      fetchImpl: (u) => {
        seen.push(u);
        return Promise.resolve({ ok: false });
      },
    });
    b.btn.onclick();
    await flush();
    await flush();
    check('bm-script cold-cache click aborts safely when /bookmarks fails',
      seen.length === 1 && seen[0] === '/apps/lattice/bookmarks'
      && !b.btn.classList.contains('on') && b.btn.getAttribute('aria-busy') === null);
  }

  // 1f. Stale cache (>10m): click awaits the refresh so toggles act on fresh server state
  {
    const url = 'urb://~zod/notes/stale-click';
    const staleT = 12345;
    let resolveList;
    const seen = [];
    const b = bootBm({
      dataUrl: url,
      title: 'Stale Page',
      storage: { latBm: JSON.stringify({ t: staleT, u: [url] }) },
      fetchImpl: (u, opts) => {
        seen.push({ url: u, method: (opts && opts.method) || 'GET' });
        if (u === '/apps/lattice/bookmarks') {
          return new Promise((r) => { resolveList = r; });
        }
        return Promise.resolve({ ok: true });
      },
    });
    check('bm-script paints stale cached state immediately before refresh finishes',
      b.btn.classList.contains('on'));
    b.fire('load');
    b.btn.onclick();
    await flush();
    check('bm-script stale-cache click awaits in-flight /bookmarks before toggling',
      seen.length === 1 && seen[0].url === '/apps/lattice/bookmarks', JSON.stringify(seen));
    // Server says the bookmark was already removed elsewhere; toggling from false adds it.
    resolveList({ ok: true, json: () => Promise.resolve({ ok: true, items: [] }) });
    await flush();
    await flush();
    const after = JSON.parse(b.storage.latBm);
    check('bm-script stale-cache click toggles from reconciled server state and keeps fresh timestamp',
      seen.length === 2
      && seen[1].url === `/apps/lattice/bookmark?url=${encodeURIComponent(url)}&title=${encodeURIComponent('Stale Page')}`
      && b.btn.classList.contains('on') && b.btn.innerHTML === '&#9733;'
      && after.t > staleT && after.u.includes(url),
      JSON.stringify({ seen, after }));
  }

  // 1g. Stale cache refreshed by /bookmarks turns star OFF if removed elsewhere, and storage event syncs
  {
    const url = 'urb://~zod/notes/stale';
    const b = bootBm({
      dataUrl: url,
      storage: { latBm: JSON.stringify({ t: 1, u: [url] }) },
      fetchImpl: (u) => {
        if (u === '/apps/lattice/bookmarks') {
          return Promise.resolve({ ok: true, json: () => Promise.resolve({ ok: true, items: [] }) });
        }
        return Promise.resolve({ ok: true });
      },
    });
    check('bm-script initially paints stale cached bookmark as on', b.btn.classList.contains('on'));
    b.fire('load');
    await flush();
    check('bm-script turns star off when refreshed /bookmarks omits the page',
      !b.btn.classList.contains('on') && b.btn.innerHTML === '&#9734;'
      && b.btn.getAttribute('aria-pressed') === 'false');

    b.storage.latBm = JSON.stringify({ t: Date.now(), u: [url] });
    b.fire('storage', { key: 'latBm' });
    check('bm-script reacts to storage event turning bookmark on', b.btn.classList.contains('on'));
    b.storage.latBm = JSON.stringify({ t: Date.now(), u: [] });
    b.fire('storage', { key: 'latBm' });
    check('bm-script reacts to storage event turning bookmark off', !b.btn.classList.contains('on'));
  }

  // 1h. Long page title is capped at 200 characters; "lattice" falls back to URL
  {
    const url = 'urb://~zod/notes/long';
    const longTitle = 'A'.repeat(350);
    const b = bootBm({
      dataUrl: url,
      title: longTitle,
      storage: { latBm: JSON.stringify({ t: Date.now(), u: [] }) },
    });
    b.btn.onclick();
    await flush();
    check('bm-script caps remote document.title to 200 characters',
      b.calls.length === 1
      && b.calls[0].url === `/apps/lattice/bookmark?url=${encodeURIComponent(url)}&title=${'A'.repeat(200)}`);

    const b2 = bootBm({
      dataUrl: url,
      title: 'lattice',
      storage: { latBm: JSON.stringify({ t: Date.now(), u: [] }) },
    });
    b2.btn.onclick();
    await flush();
    check('bm-script falls back to URL when document.title is plain lattice',
      b2.calls.length === 1
      && b2.calls[0].url === `/apps/lattice/bookmark?url=${encodeURIComponent(url)}&title=${encodeURIComponent(url)}`);
  }

  // 1i. Non-urb URL disables and hides button defensively
  {
    const b = bootBm({ dataUrl: '', inputVal: '' });
    check('bm-script disables and hides button when no urb:// URL is open',
      b.btn.disabled === true && b.btn.hidden === true && b.btn.onclick === null);
  }
}

// 2. omni-autocomplete: hitting Go with empty input stays on home (never submits ?url=)
const omniJs = extractHoonScript('omni-autocomplete', /\+\+\s+omni-autocomplete[\s\S]*?"<script>"[\s\S]*?'([\s\S]*?)'[\s\S]*?"<\/script>"/);
if (omniJs) {
  function runOmniSubmit({ pathname = '/apps/lattice', search = '', value = '' } = {}) {
    const barListeners = new Map();
    const inp = {
      value,
      addEventListener() {},
    };
    const bar = {
      querySelector: (sel) => (sel === 'input[name=url]' ? inp : null),
      appendChild() {},
      submit() {},
      addEventListener(type, fn) {
        if (!barListeners.has(type)) barListeners.set(type, []);
        barListeners.get(type).push(fn);
      },
    };
    const loc = { pathname, search, href: 'http://ship' + pathname + search };
    vm.runInNewContext(omniJs, {
      document: {
        querySelector: (sel) => (sel === '.bar' ? bar : null),
        createElement: () => ({ className: '', hidden: false, textContent: '', appendChild() {}, addEventListener() {} }),
      },
      location: loc,
      setTimeout,
      clearTimeout,
      encodeURIComponent,
      fetch: () => Promise.resolve({ ok: true, json: () => Promise.resolve({ items: [] }) }),
    });
    let prevented = false;
    const ev = { preventDefault() { prevented = true; } };
    for (const fn of barListeners.get('submit') || []) fn(ev);
    return { prevented, href: loc.href, value: inp.value };
  }

  const homeEmpty = runOmniSubmit({ pathname: '/apps/lattice', search: '', value: '' });
  check('omni-autocomplete prevents empty Go submit on /apps/lattice without navigating away',
    homeEmpty.prevented === true && homeEmpty.href === 'http://ship/apps/lattice');

  const homeSw = runOmniSubmit({ pathname: '/apps/lattice', search: '?u=sw12345', value: '   ' });
  check('omni-autocomplete prevents whitespace Go submit on SW-busted /apps/lattice?u=...',
    homeSw.prevented === true && homeSw.href === 'http://ship/apps/lattice?u=sw12345');

  const fromPage = runOmniSubmit({ pathname: '/apps/lattice', search: '?url=urb%3A%2F%2F~zod%2Fnotes', value: '' });
  check('omni-autocomplete returns cleanly to /apps/lattice when Go is pressed with empty bar on a page',
    fromPage.prevented === true && fromPage.href === '/apps/lattice');

  const fromSettings = runOmniSubmit({ pathname: '/apps/lattice/settings', search: '', value: '' });
  check('omni-autocomplete returns cleanly to /apps/lattice when Go is pressed with empty bar on settings',
    fromSettings.prevented === true && fromSettings.href === '/apps/lattice');

  const realNav = runOmniSubmit({ pathname: '/apps/lattice', search: '', value: '  urb://~zod/notes  ' });
  check('omni-autocomplete trims and allows normal submit for non-empty addresses',
    realNav.prevented === false && realNav.value === 'urb://~zod/notes');
}

// 3. pdf-script: hides #hampdf on error pages without .bm even if input starts with urb://
const pdfJs = extractHoonScript('pdf-script', /\+\+\s+pdf-script[\s\S]*?'<script>([\s\S]*?)<\/script>'/);
if (pdfJs) {
  function runPdf({ hasBm, urlVal }) {
    const a = { hidden: true, onclick: null };
    let ready = null;
    vm.runInNewContext(pdfJs, {
      addEventListener(t, fn) { if (t === 'DOMContentLoaded') ready = fn; },
      document: {
        getElementById: (id) => (id === 'hampdf' ? a : null),
        querySelector: (sel) => {
          if (sel === 'form input[name=url]') return { value: urlVal };
          if (sel === '.bm') return hasBm ? {} : null;
          if (sel === 'main') return { textContent: 'some content' };
          return null;
        },
      },
    });
    if (ready) ready();
    return a.hidden;
  }
  check('pdf-script keeps export pdf hidden when .bm is absent (e.g. not published here)',
    runPdf({ hasBm: false, urlVal: 'urb://~zod/missing' }) === true);
  check('pdf-script reveals export pdf when a real bookmarkable urb:// page is open',
    runPdf({ hasBm: true, urlVal: 'urb://~zod/notes' }) === false);
}

// 4. marks-script: deleting a bookmark removes it from localStorage.latBm
const marksJs = extractHoonScript('marks-script', /\+\+\s+marks-script[\s\S]*?'<script>([\s\S]*?)<\/script>'/);
if (marksJs) {
  let clickFn = null;
  let reloaded = false;
  const storage = { latBm: JSON.stringify({ t: 123, u: ['urb://~zod/a', 'urb://~zod/b'] }) };
  vm.runInNewContext(marksJs, {
    document: { addEventListener(t, fn) { if (t === 'click') clickFn = fn; } },
    confirm: () => true,
    encodeURIComponent,
    localStorage: storage,
    JSON,
    Array,
    location: { reload() { reloaded = true; } },
    fetch: () => Promise.resolve({ ok: true }),
  });
  const btn = { dataset: { act: 'del', url: 'urb://~zod/a' } };
  await clickFn({ target: { closest: () => btn }, preventDefault() {} });
  check('marks-script removes deleted bookmark from localStorage.latBm before reloading',
    reloaded && JSON.stringify(JSON.parse(storage.latBm).u) === JSON.stringify(['urb://~zod/b']));
}

// 5. Classic shell 29-fhead.js: fhExtras, fnavAddr, fnavTarget
{
  const fnBody = (name) => {
    const re = new RegExp(`function ${name}\\([^)]*\\) \\{[\\s\\S]*?\\n  \\}`);
    const m = re.exec(fheadSrc);
    check(`29-fhead.js ${name} extracts cleanly`, Boolean(m));
    return m ? m[0] : '';
  };
  const code = [fnBody('fnavAddr'), fnBody('fnavTarget'), fnBody('fhExtras')].join('\n');
  const tips = new Map();
  const ctx = {
    URL,
    encodeURIComponent,
    location: { origin: 'http://ship' },
    frameUrl: (k) => k.slice(6),
    tip: (el, t) => {
      el.title = t;
      el.setAttribute('aria-label', t);
      tips.set(el, t);
      return el;
    },
  };
  vm.runInNewContext(code, ctx);

  // fnavAddr on default home view (empty bar input at /apps/lattice)
  const homeDoc = {
    URL: 'http://ship/apps/lattice',
    querySelector: () => ({ value: '' }),
  };
  check('29-fhead.js fnavAddr returns empty string on default home view',
    ctx.fnavAddr(homeDoc) === '');
  check('29-fhead.js fnavTarget maps empty string to /apps/lattice',
    ctx.fnavTarget('   ') === 'http://ship/apps/lattice');

  // fhExtras with no .bm button (default home / error page) -> star disabled and hidden
  const makeShellHeader = () => {
    const x = { textContent: '', append() {} };
    const attrs = new Map();
    const star = {
      disabled: false,
      title: '',
      style: { visibility: '' },
      onclick: null,
      classList: makeClassList(),
      setAttribute: (k, v) => attrs.set(k, String(v)),
      getAttribute: (k) => attrs.get(k) || null,
    };
    const h = {
      querySelector: (sel) => (sel === '.fhx' ? x : sel === '[data-fh=bm]' ? star : null),
    };
    return { h, star };
  };

  const { h: hNoPage, star: sNoPage } = makeShellHeader();
  ctx.fhExtras(hNoPage, { isConnected: true, querySelector: () => null, querySelectorAll: () => [] });
  check('29-fhead.js fhExtras disables and hides star when framed page has no .bm',
    sNoPage.disabled === true && sNoPage.style.visibility === 'hidden'
    && !sNoPage.classList.contains('on') && sNoPage.getAttribute('aria-pressed') === 'false'
    && sNoPage.onclick === null);

  // fhExtras with live .bm button toggling off -> on -> off
  let clicks = 0;
  const bm = makeButton({ dataUrl: 'urb://~zod/page' });
  bm.setAttribute('aria-pressed', 'false');
  bm.click = () => { clicks++; };
  const bar = {
    isConnected: true,
    querySelector: (sel) => (sel === '.bm' ? bm : null),
    querySelectorAll: () => [],
  };
  const { h: hPage, star: sPage } = makeShellHeader();
  ctx.fhExtras(hPage, bar);
  check('29-fhead.js fhExtras enables visible unbookmarked star on a real page',
    sPage.disabled === false && sPage.style.visibility === ''
    && !sPage.classList.contains('on') && sPage.getAttribute('aria-pressed') === 'false'
    && sPage.getAttribute('aria-label') === 'Bookmark this page'
    && tips.get(sPage) === 'Bookmark this page');
  sPage.onclick();
  check('29-fhead.js star click delegates to inner .bm button', clicks === 1);

  bm.innerHTML = '&#9733;';
  bm.setAttribute('aria-pressed', 'true');
  ctx.fhExtras(hPage, bar);
  check('29-fhead.js fhExtras reflects bookmarked state with .on, aria-pressed, constant aria-label, and Remove bookmark tip',
    sPage.disabled === false && sPage.classList.contains('on')
    && sPage.getAttribute('aria-pressed') === 'true'
    && sPage.getAttribute('aria-label') === 'Bookmark this page'
    && tips.get(sPage) === 'Remove bookmark');

  bm.innerHTML = '&#9734;';
  bm.setAttribute('aria-pressed', 'false');
  ctx.fhExtras(hPage, bar);
  check('29-fhead.js fhExtras reflects unbookmarked state after toggle off',
    !sPage.classList.contains('on') && sPage.getAttribute('aria-pressed') === 'false'
    && sPage.getAttribute('aria-label') === 'Bookmark this page'
    && tips.get(sPage) === 'Bookmark this page');

  bm.disabled = true;
  ctx.fhExtras(hPage, bar);
  check('29-fhead.js fhExtras hides star when inner .bm is disabled',
    sPage.disabled === true && sPage.style.visibility === 'hidden' && sPage.onclick === null);
}

// 6. Server-side Hoon & shell wiring checks
check('app.hoon normalizes ?url= through nav-url:lu so empty Go stays on home',
  /nav-url:lu\s+\(~\(get by args\)\s+'url'\)/.test(appHoon));
check('app.hoon default home view uses render-page-bare and (home-bar-addr:lu our |)',
  /render-page-bare\s+\(home-bar-addr:lu\s+our\s+\|\)/.test(appHoon));
check('app.hoon published /index uses read-page-body-rev and (home-bar-addr:lu our &)',
  /\(read-page-body-rev\s+our\s+our\s+\/index\)/.test(appHoon)
  && /\(home-bar-addr:lu\s+our\s+&\)/.test(appHoon));
check('app.hoon omits bookmark star on not-published, not-readable, and search results',
  /render-page-bare\s+canon[\s\S]{0,60}not published here/.test(appHoon)
  && /render-page-titled-bare\s+canon[\s\S]{0,40}"not readable"/.test(appHoon)
  && /render-page-titled-bare[\s\S]{0,80}search-results-html/.test(appHoon));
check('app.hoon render-page-chrome and render-browser-page gate .bm with can-bookmark:lu',
  /\(can-bookmark:lu\s+real-page\s+current\)/.test(appHoon)
  && /\(can-bookmark:lu\s+&\s+current\)/.test(appHoon));
check('index.html styles active .fhbm.on icon with filled path',
  indexHtml.includes('.fhead .fhbm.on { color: var(--green); }')
  && indexHtml.includes('.fhead .fhbm.on .ic path { fill: currentColor; }'));
check('31-marks.js syncs loaded bookmarks into localStorage.latBm',
  marksSrc.includes('localStorage.latBm = JSON.stringify'));

if (failed) {
  console.error(`\n${failed} check(s) failed`);
  process.exit(1);
}
console.log('\nall checks passed');
