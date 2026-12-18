#!/usr/bin/env node
// Fast local unit and component tests for:
// 1. Desktop button sizing (@media (pointer: fine) and (min-width: 821px)) across
//    editor, reader, settings, skills, forum, and Rune boot UI while preserving
//    touch-friendly targets on coarse-pointer / narrow viewports.
// 2. Shared Grubbery top bar loader (ui-app/topbar.js): Grubbery hosting detection,
//    mounting <grubbery-topbar>, theme sync, layout offset tracking, and graceful
//    fallback in standalone/desktop/iframe/404/timeout modes.
//
// Usage: node scripts/ui-desktop-topbar-unit.mjs
import { readFileSync } from 'fs';
import { dirname, join } from 'path';
import { fileURLToPath } from 'url';
import vm from 'vm';
import { makeCheck } from './lib/check.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (rel) => readFileSync(join(root, rel), 'utf8');
const check = makeCheck();

const topbarSrc = read('code/nex/lattice/ui-app/topbar.js');
const themeSrc = read('code/nex/lattice/ui-app/theme.js');
const indexHtml = read('code/nex/lattice/ui-app/index.html');
const runeHtml = read('code/nex/lattice/ui-app/rune.html');
const settingsJs = read('code/nex/lattice/ui-app/settings.js');
const desktopSettingsJs = read('desktop/ui/settings.js');
const skillsJs = read('code/nex/lattice/ui-app/skills.js');
const appJs = read('code/nex/lattice/ui-app/app.js');
const appHoon = read('code/nex/lattice/app.hoon');
const forumHoon = read('code/lib/lattice-forum-render.hoon');
const toolsSrc = read('ui-src/lattice/24-tools.js');
const bootSrc = read('ui-src/lattice/99-boot.js');

function makeStyle() {
  const map = new Map();
  return {
    get colorScheme() { return map.get('color-scheme') || ''; },
    set colorScheme(v) { map.set('color-scheme', String(v)); },
    setProperty(k, v) { map.set(k, String(v)); },
    getPropertyValue(k) { return map.get(k) || ''; },
    removeProperty(k) { map.delete(k); },
    _map: map,
  };
}

function makeEnv(opts = {}) {
  const winListeners = new Map();
  const storageMap = new Map(Object.entries(opts.storage || {}));
  const defined = new Set(opts.defined || []);
  const waiters = new Map();
  let roCb = null;
  let hostHeight = opts.hostHeight ?? 58;

  function mkClassList() {
    const s = new Set();
    return {
      add: (...cs) => cs.forEach((c) => c && s.add(c)),
      remove: (...cs) => cs.forEach((c) => s.delete(c)),
      contains: (c) => s.has(c),
    };
  }

  function mkEl(tag) {
    const attrs = {};
    const listeners = new Map();
    const el = {
      tagName: tag.toUpperCase(),
      id: '',
      className: '',
      hidden: false,
      src: '',
      href: '',
      rel: '',
      async: false,
      children: [],
      parentNode: null,
      style: makeStyle(),
      classList: mkClassList(),
      get firstChild() { return el.children[0] || null; },
      setAttribute(k, v) {
        attrs[k] = String(v);
        if (k === 'id') el.id = String(v);
      },
      getAttribute(k) { return k in attrs ? attrs[k] : null; },
      hasAttribute(k) { return k in attrs; },
      appendChild(child) {
        if (child.parentNode) child.remove();
        child.parentNode = el;
        el.children.push(child);
        return child;
      },
      insertBefore(child, ref) {
        if (child.parentNode) child.remove();
        child.parentNode = el;
        const idx = el.children.indexOf(ref);
        if (idx >= 0) el.children.splice(idx, 0, child);
        else el.children.push(child);
        return child;
      },
      remove() {
        if (!el.parentNode) return;
        const idx = el.parentNode.children.indexOf(el);
        if (idx >= 0) el.parentNode.children.splice(idx, 1);
        el.parentNode = null;
      },
      addEventListener(type, fn) {
        if (!listeners.has(type)) listeners.set(type, []);
        listeners.get(type).push(fn);
      },
      removeEventListener(type, fn) {
        const list = listeners.get(type);
        if (!list) return;
        const i = list.indexOf(fn);
        if (i >= 0) list.splice(i, 1);
      },
      dispatchEvent(ev) {
        for (const fn of [...(listeners.get(ev.type) || [])]) fn(ev);
      },
      querySelector(sel) {
        for (const c of el.children) {
          if (sel === 'grubbery-topbar' && c.tagName === 'GRUBBERY-TOPBAR') return c;
          if (sel === 'link[data-lat-gtb]' && c.tagName === 'LINK' && c.hasAttribute('data-lat-gtb')) return c;
          if (sel === 'script[data-lat-gtb]' && c.tagName === 'SCRIPT' && c.hasAttribute('data-lat-gtb')) return c;
          const hit = c.querySelector(sel);
          if (hit) return hit;
        }
        return null;
      },
      getBoundingClientRect() {
        return { width: 1200, height: el.id === 'gtb-host' && !el.hidden ? hostHeight : 0 };
      },
      get offsetHeight() { return el.id === 'gtb-host' && !el.hidden ? hostHeight : 0; },
      _attrs: attrs,
    };
    return el;
  }

  const head = mkEl('head');
  const body = mkEl('body');
  const html = mkEl('html');
  html.appendChild(head);
  html.appendChild(body);

  let hostEl = null;
  if (opts.withHost !== false) {
    hostEl = mkEl('div');
    hostEl.id = 'gtb-host';
    hostEl.className = 'gtb-host';
    hostEl.hidden = true;
    if (opts.sticky) hostEl.setAttribute('data-gtb-sticky', '1');
    body.appendChild(hostEl);
  }
  if (opts.noTopbarOnHtml) html.setAttribute('data-no-grubbery-topbar', '');
  if (opts.noTopbarOnBody) body.setAttribute('data-no-grubbery-topbar', '');
  if (opts.colorScheme) html.style.colorScheme = opts.colorScheme;
  if (opts.dataTheme) html.setAttribute('data-theme', opts.dataTheme);

  const mqListeners = [];
  let darkMq = !!opts.prefersDark;
  const mqObj = {
    get matches() { return darkMq; },
    addEventListener(type, fn) { if (type === 'change') mqListeners.push(fn); },
    removeEventListener(type, fn) {
      const i = mqListeners.indexOf(fn);
      if (i >= 0) mqListeners.splice(i, 1);
    },
  };

  const doc = {
    readyState: 'complete',
    documentElement: html,
    head,
    body,
    createElement: mkEl,
    getElementById(id) {
      const walk = (n) => {
        if (n.id === id) return n;
        for (const c of n.children) {
          const hit = walk(c);
          if (hit) return hit;
        }
        return null;
      };
      return walk(html);
    },
    querySelector(sel) { return html.querySelector(sel); },
    addEventListener() {},
  };

  const customElements = opts.noCustomElements ? undefined : {
    get(name) { return defined.has(name) ? class {} : undefined; },
    define(name) {
      defined.add(name);
      const list = waiters.get(name) || [];
      waiters.delete(name);
      for (const r of list) r();
    },
    whenDefined(name) {
      if (defined.has(name)) return Promise.resolve();
      return new Promise((resolve) => {
        if (!waiters.has(name)) waiters.set(name, []);
        waiters.get(name).push(resolve);
      });
    },
  };

  const win = {
    __LATTICE_TOPBAR_TEST__: true,
    document: doc,
    location: {
      protocol: opts.protocol ?? 'https:',
      hostname: opts.hostname ?? 'urbit.example.com',
      pathname: opts.pathname ?? '/apps/lattice/app',
      search: opts.search ?? '',
    },
    localStorage: {
      getItem: (k) => (storageMap.has(k) ? storageMap.get(k) : null),
      setItem: (k, v) => { storageMap.set(k, String(v)); },
      removeItem: (k) => { storageMap.delete(k); },
    },
    customElements,
    matchMedia: () => mqObj,
    ResizeObserver: class {
      constructor(cb) { roCb = cb; }
      observe() {}
      disconnect() { roCb = null; }
    },
    addEventListener(type, fn) {
      if (!winListeners.has(type)) winListeners.set(type, []);
      winListeners.get(type).push(fn);
    },
    removeEventListener(type, fn) {
      const list = winListeners.get(type);
      if (!list) return;
      const i = list.indexOf(fn);
      if (i >= 0) list.splice(i, 1);
    },
    dispatchEvent(ev) {
      for (const fn of [...(winListeners.get(ev.type) || [])]) fn(ev);
    },
    setTimeout,
    clearTimeout,
    URLSearchParams,
  };
  win.window = win;
  win.top = opts.framed ? { framedParent: true } : win;
  if (opts.tauri) win.__TAURI__ = { core: { invoke() {} } };
  if (opts.tauriInternals) win.__TAURI_INTERNALS__ = {};

  vm.runInNewContext(topbarSrc, win);
  return {
    api: win.latGrubberyTopbar,
    win,
    doc,
    head,
    body,
    html,
    storageMap,
    customElements,
    setHostHeight(h) { hostHeight = h; if (roCb) roCb(); },
    setDarkMq(v) { darkMq = v; for (const fn of [...mqListeners]) fn({ matches: v }); },
  };
}

// ── 1. Hosting detection (Grubbery vs standalone/desktop/iframe/clearweb) ───
{
  const e = makeEnv();
  check('hosted under /apps/lattice/app returns true', e.api.isHosted(e.win, e.doc) === true);
  for (const pathname of ['/apps/lattice', '/apps/lattice/', '/apps/lattice/rune', '/apps/lattice/settings', '/apps/lattice/forum', '/apps/lattice/marks']) {
    const x = makeEnv({ pathname });
    check(`hosted under ${pathname} returns true`, x.api.isHosted(x.win, x.doc) === true);
  }
  check('Tauri __TAURI__ desktop mode skips Grubbery top bar', makeEnv({ tauri: true }).api.isHosted() === false);
  check('Tauri __TAURI_INTERNALS__ skips Grubbery top bar', makeEnv({ tauriInternals: true }).api.isHosted() === false);
  check('tauri.localhost hostname skips Grubbery top bar', makeEnv({ hostname: 'tauri.localhost' }).api.isHosted() === false);
  check('subdomain.tauri.localhost skips Grubbery top bar', makeEnv({ hostname: 'app.tauri.localhost' }).api.isHosted() === false);
  check('iframe inside editor tool tab skips Grubbery top bar', makeEnv({ framed: true }).api.isHosted() === false);
  check('clearweb /c/ route skips Grubbery top bar', makeEnv({ pathname: '/c/hello' }).api.isHosted() === false);
  check('file:// standalone protocol skips Grubbery top bar', makeEnv({ protocol: 'file:' }).api.isHosted() === false);
  check('tauri:// protocol skips Grubbery top bar', makeEnv({ protocol: 'tauri:' }).api.isHosted() === false);
  check('?standalone=1 opt-out skips Grubbery top bar', makeEnv({ search: '?standalone=1' }).api.isHosted() === false);
  check('?topbar=0 opt-out skips Grubbery top bar', makeEnv({ search: '?topbar=0' }).api.isHosted() === false);
  check('data-no-grubbery-topbar on <html> skips Grubbery top bar', makeEnv({ noTopbarOnHtml: true }).api.isHosted() === false);
  check('data-no-grubbery-topbar on <body> skips Grubbery top bar', makeEnv({ noTopbarOnBody: true }).api.isHosted() === false);
}

// ── 2. Mount lifecycle, layout offset, sticky attribute, and theme sync ─────
{
  const e = makeEnv({ sticky: true, colorScheme: 'dark', hostHeight: 58 });
  const ctrl = e.api.createController({ window: e.win, document: e.doc, timeoutMs: 200 });
  const p = ctrl.mount();
  const link = e.head.querySelector('link[data-lat-gtb]');
  const script = e.head.querySelector('script[data-lat-gtb]');
  check('mount injects /apps/grubbery/trinity-bar.css and .js',
    !!link && link.href === '/apps/grubbery/trinity-bar.css'
      && !!script && script.src === '/apps/grubbery/trinity-bar.js');
  check('host stays hidden before custom element defines',
    e.doc.getElementById('gtb-host').hidden === true && !e.body.classList.contains('has-gtb'));

  e.customElements.define('grubbery-topbar');
  script.onload();
  const ok = await p;
  const host = e.doc.getElementById('gtb-host');
  const bar = host.querySelector('grubbery-topbar');
  check('mount resolves true and unhides host once defined', ok === true && host.hidden === false && e.body.classList.contains('has-gtb'));
  check('mounted <grubbery-topbar> has expected Lattice attributes and sticky',
    !!bar
      && bar.getAttribute('app') === 'Lattice'
      && bar.getAttribute('app-icon') === '/apps/lattice/icon.svg'
      && bar.getAttribute('active-href') === '/apps/lattice'
      && bar.getAttribute('home-href') === '/apps/grubbery'
      && bar.hasAttribute('no-document-theme')
      && bar.hasAttribute('sticky')
      && bar.getAttribute('theme') === 'dark');
  check('sets --gtb-top CSS variable from host height', e.html.style.getPropertyValue('--gtb-top') === '58px');

  e.setHostHeight(64);
  check('ResizeObserver updates --gtb-top dynamically', e.html.style.getPropertyValue('--gtb-top') === '64px');

  // Lattice theme change -> updates <grubbery-topbar theme>
  e.html.style.colorScheme = 'light';
  e.win.dispatchEvent({ type: 'lattheme' });
  check('lattheme event syncs <grubbery-topbar theme> to light', bar.getAttribute('theme') === 'light');

  // Trinity theme toggle -> invokes window.latSetThemeMode when available
  let setModeArg = null;
  e.win.latSetThemeMode = (m) => { setModeArg = m; };
  bar.dispatchEvent({ type: 'trinity-theme-change', detail: { theme: 'dark' } });
  check('trinity-theme-change calls window.latSetThemeMode', setModeArg === 'dark' && bar.getAttribute('theme') === 'dark');

  // Fallback theme persistence when theme.js is not loaded
  delete e.win.latSetThemeMode;
  bar.dispatchEvent({ type: 'trinity-theme-change', detail: { theme: 'light' } });
  const savedLat = JSON.parse(e.storageMap.get('latTheme') || '{}');
  check('trinity-theme-change updates localStorage.latTheme and colorScheme without theme.js',
    savedLat.mode === 'light' && e.html.style.colorScheme === 'light');

  ctrl.unmount();
  check('unmount cleans up host, body.has-gtb, and --gtb-top',
    host.hidden === true && !e.body.classList.contains('has-gtb') && e.html.style.getPropertyValue('--gtb-top') === '');
}

// ── 3. Graceful fallback when standalone/desktop, 404/onerror, or timeout ───
{
  const desk = makeEnv({ tauri: true });
  const ctrl = desk.api.createController({ window: desk.win, document: desk.doc, timeoutMs: 100 });
  const ok = await ctrl.mount();
  check('desktop mode skips without injecting script or unhiding host',
    ok === false
      && ctrl.state().status === 'skipped'
      && !desk.head.querySelector('script[data-lat-gtb]')
      && desk.doc.getElementById('gtb-host').hidden === true
      && !desk.body.classList.contains('has-gtb'));
}
{
  const oldShip = makeEnv();
  const ctrl = oldShip.api.createController({ window: oldShip.win, document: oldShip.doc, timeoutMs: 200 });
  const p = ctrl.mount();
  const script = oldShip.head.querySelector('script[data-lat-gtb]');
  script.onerror();
  const ok = await p;
  check('404/network error on trinity-bar.js falls back cleanly with zero dead space',
    ok === false
      && ctrl.state().status === 'fallback'
      && ctrl.state().reason === 'load-error'
      && oldShip.doc.getElementById('gtb-host').hidden === true
      && !oldShip.body.classList.contains('has-gtb')
      && !oldShip.head.querySelector('script[data-lat-gtb]')
      && !oldShip.head.querySelector('link[data-lat-gtb]'));
}
{
  const stuck = makeEnv();
  const ctrl = stuck.api.createController({ window: stuck.win, document: stuck.doc, timeoutMs: 25 });
  const ok = await ctrl.mount();
  check('timeout waiting for grubbery-topbar definition falls back cleanly',
    ok === false
      && ctrl.state().status === 'fallback'
      && ctrl.state().reason === 'timeout'
      && stuck.doc.getElementById('gtb-host').hidden === true
      && !stuck.body.classList.contains('has-gtb'));
}
{
  const predef = makeEnv({ defined: ['grubbery-topbar'], withHost: false, prefersDark: true });
  const ctrl = predef.api.createController({ window: predef.win, document: predef.doc, timeoutMs: 100 });
  const ok = await ctrl.mount();
  const host = predef.doc.getElementById('gtb-host');
  check('pre-defined grubbery-topbar creates #gtb-host if absent and mounts without duplicate script',
    ok === true
      && !!host && host.hidden === false
      && !predef.head.querySelector('script[data-lat-gtb]')
      && host.querySelector('grubbery-topbar').getAttribute('theme') === 'dark');
}

// ── 4. theme.js exposes latSetThemeMode ─────────────────────────────────────
{
  check('theme.js exposes window.latSetThemeMode hook for Grubbery theme sync',
    themeSrc.includes('window.latSetThemeMode = (m) =>')
      && themeSrc.includes("m !== 'light' && m !== 'dark' && m !== 'system'"));
}

// ── 5. Responsive desktop button sizing (@media (pointer: fine)) & touch safety ─
{
  check('index.html scales down .newcta, .rp, .acl, .dlg, .tread buttons under @media (pointer: fine) and (min-width: 821px)',
    indexHtml.includes('@media (pointer: fine) and (min-width: 821px)')
      && indexHtml.includes('.newcta { height: 28px;')
      && indexHtml.includes('.rp button:where(:not(.sbtn)) { padding: 3px 8px;')
      && indexHtml.includes('.aclbody > .row button, .aclban button { padding: 4px 10px;')
      && indexHtml.includes('.dlgbtns button { padding: 4px 11px;')
      && indexHtml.includes('.dlgopt { padding: 6px 10px;'));
  check('index.html preserves touch/mobile button targets (.newcta base 36px, .mbar .sbtn 48x40, pointer: coarse)',
    indexHtml.includes('height: 36px; padding: 0 12px;')
      && indexHtml.includes('.mbar .sbtn { width: 48px; height: 40px; }')
      && indexHtml.includes('@media (pointer: coarse)'));
  check('index.html includes #gtb-host container and body.has-gtb flex/mobile offset layout',
    indexHtml.includes('<div id="gtb-host" class="gtb-host" hidden></div>')
      && indexHtml.includes('body.has-gtb { display: flex; flex-direction: column;')
      && indexHtml.includes('body.has-gtb .tgroup.gfocus > .fhead { top: var(--gtb-top, 58px); }'));

  check('settings.js tightens desktop buttons under @media(pointer:fine) and (min-width:821px)',
    settingsJs.includes('@media(pointer:fine) and (min-width:821px)')
      && settingsJs.includes(':where(.st,.st-top) :where(button,.btn){padding:4px 10px;'));
  check('desktop/ui/settings.js stays byte-identical to ui-app/settings.js',
    settingsJs === desktopSettingsJs);

  check('skills.js tightens .skb buttons on desktop fine pointer',
    skillsJs.includes('@media (pointer: fine) and (min-width: 821px)')
      && skillsJs.includes('#skwrap .skb { padding: 3px 8px;'));

  check('rune.html mounts #gtb-host, loads topbar.js, offsets canvas cleanly, and tightens desktop status buttons',
    runeHtml.includes('<div id="gtb-host" class="gtb-host" hidden></div>')
      && runeHtml.includes('<script src="/apps/lattice/app/topbar.js" defer></script>')
      && runeHtml.includes('body.has-gtb canvas{top:var(--gtb-top,58px)!important;height:calc(100% - var(--gtb-top,58px))!important}')
      && runeHtml.includes('@media(pointer:fine) and (min-width:821px){#status button,#status a{padding:4px 10px;'));

  check('forum-css tightens .btn on desktop fine pointer while preserving touch padding',
    forumHoon.includes('padding: 8px 24px;')
      && forumHoon.includes('@media (pointer: fine) and (min-width: 821px)')
      && forumHoon.includes('.btn { padding: 5px 14px; font-size: 13px; border-radius: 5px; }'));
}

// ── 6. Hoon app.hoon & classic UI bundle wiring ─────────────────────────────
{
  check('app.hoon imports, lays, serves, versions, and SW-caches ui-app/topbar.js',
    appHoon.includes('/<  tbj  ui-app/topbar.js')
      && appHoon.includes("[%over %& [/app %'topbar.js'] [[/ %mime] tbj]]")
      && appHoon.includes("?:  =(%'topbar.js' nam)   `'application/javascript'")
      && appHoon.includes('sjs skj tbj icon')
      && appHoon.includes('orrery-slot  grubbery-topbar-slot  nav-script')
      && appHoon.includes('"/apps/lattice/app/topbar.js"'));
  check('app.hoon wires +grubbery-topbar-slot into reader, browser page, and authed forum only',
    appHoon.includes('++  grubbery-topbar-slot')
      && appHoon.includes('?:(authed grubbery-topbar-slot "")')
      && appHoon.includes('"<title>"  (esc title)  "</title><style>"  web-css  "</style></head><body>"\n    grubbery-topbar-slot')
      && appHoon.includes('"</style></head><body class=\\"bp\\">"\n    grubbery-topbar-slot'));
  check('app.hoon adds desktop @media(pointer:fine) button sizing to bar, clearweb, comments, home, settings, marks, browser page',
    appHoon.includes('++  bar-css-desktop')
      && appHoon.includes('.bar button,.bar a.home,.bar a.nav,.bar .eb,.bar .bm{height:28px;padding:0 9px;')
      && appHoon.includes('.cbar button,.cbar a.home{height:28px;padding:0 9px;')
      && appHoon.includes('.cbox button{padding:3px 10px;')
      && appHoon.includes('.appcard{padding:14px 16px;')
      && appHoon.includes('.btn{padding:4px 10px;font-size:.85rem;')
      && appHoon.includes('.bmops button{padding:2px 7px;'));
  check('app.hoon keeps .hamw as the last control inside form.bar (ui-navbar invariant)',
    appHoon.includes('nav-hamburger\n    "</form><main>"')
      && appHoon.includes('nav-hamburger\n    "</form>"\n    "<main><iframe'));
  check('24-tools.js hides .gtb-host and grubbery-topbar inside editor iframes',
    toolsSrc.includes("s.textContent = 'form.bar,form.cbar,.gtb-host,grubbery-topbar{display:none}';"));
  check('99-boot.js loads /apps/lattice/app/topbar.js in sideScripts and built app.js includes it',
    bootSrc.includes("'/apps/lattice/app/topbar.js'")
      && appJs.includes("'/apps/lattice/app/topbar.js'"));
}

check.done();
