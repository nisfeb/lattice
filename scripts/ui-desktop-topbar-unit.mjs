#!/usr/bin/env node
// Fast local unit and component tests for:
// 1. Desktop button sizing (@media (pointer: fine) and (min-width: 821px)) across
//    editor, reader, settings, skills, forum, and Rune boot UI while preserving
//    touch-friendly targets on coarse-pointer / narrow viewports.
// 2. Shared Grubbery top bar loader (ui-app/topbar.js): Grubbery hosting detection,
//    mounting <grubbery-topbar>, loop-free theme sync, layout offset + resize
//    notification, late-define recovery, and graceful fallback in
//    standalone/desktop/iframe/404/timeout modes.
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
const pubHtml = read('code/nex/lattice/ui-app/pub.html');
const pubJs = read('code/nex/lattice/ui-app/pub.js');
const iconRootSvg = read('code/icon.svg');
const iconNexSvg = read('code/nex/lattice/icon.svg');
const frameSrc = read('ui-src/lattice/13-frame.js');
const shareSrc = read('ui-src/lattice/66-share.js');
const aclSrc = read('ui-src/lattice/72-acl.js');
const commentsSrc = read('ui-src/lattice/73-comments.js');
const outlineSrc = read('ui-src/lattice/76-outline.js');
const toolsSrc = read('ui-src/lattice/24-tools.js');
const bootSrc = read('ui-src/lattice/99-boot.js');

// Extract a named Hoon arm body (from ++  name to the next arm at the same or outer indent).
function hoonArm(src, name) {
  const re = new RegExp(`^([ \\t]*)\\+\\+  ${name}(?![\\w-])[\\s\\S]*?(?=^\\1\\+\\+  |(?![\\s\\S]))`, 'm');
  const m = re.exec(src);
  return m ? m[0] : '';
}

function makeStyle() {
  const map = new Map();
  return {
    get colorScheme() { return map.get('color-scheme') || ''; },
    set colorScheme(v) {
      if (v) map.set('color-scheme', String(v));
      else map.delete('color-scheme');
    },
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
  let resizeEvents = 0;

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
    let setAttrCount = 0;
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
        setAttrCount++;
        attrs[k] = String(v);
        if (k === 'id') el.id = String(v);
        // Simulate <grubbery-topbar> attributeChangedCallback('theme') syncing data-gtb-theme.
        if (el.tagName === 'GRUBBERY-TOPBAR' && k === 'theme' && (v === 'light' || v === 'dark')) {
          attrs['data-gtb-theme'] = String(v);
        }
      },
      getAttribute(k) { return k in attrs ? attrs[k] : null; },
      hasAttribute(k) { return k in attrs; },
      get _setAttrCount() { return setAttrCount; },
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
          if (sel === 'style[data-lat-gtb-style]' && c.tagName === 'STYLE' && c.hasAttribute('data-lat-gtb-style')) return c;
          if (sel === '[slot="left"]' && c.getAttribute('slot') === 'left') return c;
          if (sel === 'a.gtb-lat-back' && c.tagName === 'A' && c.className === 'gtb-lat-back') return c;
          if (sel === 'a.gtb-lat-logo' && c.tagName === 'A' && c.className === 'gtb-lat-logo') return c;
          if (sel === 'img' && c.tagName === 'IMG') return c;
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
  if (opts.customVars) {
    for (const [k, v] of Object.entries(opts.customVars)) html.style.setProperty(k, v);
  }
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

  class FakeEvent {
    constructor(type) { this.type = type; }
  }

  const win = {
    __LATTICE_TOPBAR_TEST__: true,
    document: doc,
    Event: FakeEvent,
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
    matchMedia: opts.noMatchMedia ? undefined : (() => mqObj),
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
      if (ev && ev.type === 'resize') resizeEvents++;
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
    get resizeEvents() { return resizeEvents; },
    setHostHeight(h) { hostHeight = h; if (roCb) roCb(); },
    setDarkMq(v) { darkMq = v; for (const fn of [...mqListeners]) fn({ matches: v }); },
  };
}

// ── 1. Environment gate (hosted under /apps/lattice* vs standalone/desktop) ──
{
  const e = makeEnv();
  check('hosted under /apps/lattice/app passes environment gate', e.api.isHosted(e.win, e.doc) === true);
  for (const pathname of ['/apps/lattice', '/apps/lattice/', '/apps/lattice/rune', '/apps/lattice/settings', '/apps/lattice/forum', '/apps/lattice/marks']) {
    const x = makeEnv({ pathname });
    check(`hosted under ${pathname} passes environment gate`, x.api.isHosted(x.win, x.doc) === true);
  }
  check('Tauri __TAURI__ desktop mode skips Grubbery top bar', makeEnv({ tauri: true }).api.isHosted() === false);
  check('Tauri __TAURI_INTERNALS__ skips Grubbery top bar', makeEnv({ tauriInternals: true }).api.isHosted() === false);
  check('tauri.localhost hostname skips Grubbery top bar', makeEnv({ hostname: 'tauri.localhost' }).api.isHosted() === false);
  check('subdomain.tauri.localhost skips Grubbery top bar', makeEnv({ hostname: 'app.tauri.localhost' }).api.isHosted() === false);
  check('iframe inside editor tool tab skips Grubbery top bar', makeEnv({ framed: true }).api.isHosted() === false);
  check('clearweb /c/ route skips Grubbery top bar', makeEnv({ pathname: '/c/hello' }).api.isHosted() === false);
  check('clearweb /apps/lattice/c/ route skips Grubbery top bar', makeEnv({ pathname: '/apps/lattice/c/hello' }).api.isHosted() === false);
  check('file:// standalone protocol skips Grubbery top bar', makeEnv({ protocol: 'file:' }).api.isHosted() === false);
  check('tauri:// protocol skips Grubbery top bar', makeEnv({ protocol: 'tauri:' }).api.isHosted() === false);
  check('?standalone=1 opt-out skips Grubbery top bar', makeEnv({ search: '?standalone=1' }).api.isHosted() === false);
  check('?topbar=0 opt-out skips Grubbery top bar', makeEnv({ search: '?topbar=0' }).api.isHosted() === false);
  check('data-no-grubbery-topbar on <html> skips Grubbery top bar', makeEnv({ noTopbarOnHtml: true }).api.isHosted() === false);
  check('data-no-grubbery-topbar on <body> skips Grubbery top bar', makeEnv({ noTopbarOnBody: true }).api.isHosted() === false);
}

// ── 2. Mount lifecycle, resize notification, and loop-free theme sync ───────
{
  const e = makeEnv({
    sticky: true,
    colorScheme: 'dark',
    customVars: { '--bg': '#123456', '--text': '#fedcba' },
    hostHeight: 58,
  });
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
  const leftSlot = bar.querySelector('[slot="left"]');
  const backLink = leftSlot && leftSlot.querySelector('a.gtb-lat-back');
  const logoLink = leftSlot && leftSlot.querySelector('a.gtb-lat-logo');
  const logoImg = logoLink && logoLink.querySelector('img');
  check('mounted <grubbery-topbar> slots a simplified top-left header with only back button and Lattice logo (no text or username)',
    !!leftSlot
      && leftSlot.children.length === 2
      && !!backLink && backLink.getAttribute('href') === '/apps/grubbery' && backLink.getAttribute('aria-label') === 'Back to Grubbery'
      && !!logoLink && logoLink.getAttribute('href') === '/apps/lattice/app' && logoLink.getAttribute('aria-label') === 'Lattice'
      && !!logoImg && logoImg.getAttribute('src') === '/apps/lattice/icon.svg' && logoImg.getAttribute('alt') === ''
      && !leftSlot.children.some((c) => c.tagName === 'SPAN')
      && !!e.head.querySelector('style[data-lat-gtb-style]'));
  check('sets --gtb-top CSS variable and dispatches resize once on mount',
    e.html.style.getPropertyValue('--gtb-top') === '58px' && e.resizeEvents === 1);

  // ResizeObserver height change dispatches resize once without re-entering
  e.setHostHeight(64);
  check('ResizeObserver updates --gtb-top and notifies resize once per height change',
    e.html.style.getPropertyValue('--gtb-top') === '64px' && e.resizeEvents === 2);
  e.setHostHeight(64);
  check('unchanged height does not re-dispatch resize', e.resizeEvents === 2);

  // Lattice theme change -> updates <grubbery-topbar theme> only when changed
  e.html.style.colorScheme = 'light';
  e.win.dispatchEvent({ type: 'lattheme' });
  const attrsAfterLight = bar._setAttrCount;
  check('lattheme event syncs <grubbery-topbar theme> to light', bar.getAttribute('theme') === 'light');
  e.win.dispatchEvent({ type: 'lattheme' });
  check('redundant lattheme event does not call setAttribute again', bar._setAttrCount === attrsAfterLight);

  // Echo trinity-theme-change matching current theme does not call latSetThemeMode (preserves system mode / no loop)
  let setModeCalls = [];
  e.win.latSetThemeMode = (m) => { setModeCalls.push(m); e.html.style.colorScheme = m; };
  bar.dispatchEvent({ type: 'trinity-theme-change', detail: { theme: 'light' } });
  check('echo trinity-theme-change with current theme is a no-op', setModeCalls.length === 0);

  // Real theme toggle calls latSetThemeMode once and syncs to resolved theme
  bar.dispatchEvent({ type: 'trinity-theme-change', detail: { theme: 'dark' } });
  check('trinity-theme-change calls window.latSetThemeMode once',
    setModeCalls.length === 1 && setModeCalls[0] === 'dark' && bar.getAttribute('theme') === 'dark');

  // Under an active custom light Talon theme, trinity's setTheme sets data-gtb-theme='dark'
  // before emitting trinity-theme-change. onTrinityTheme must skip latSetThemeMode and snap
  // data-gtb-theme back to 'light'.
  e.storageMap.set('latTheme', JSON.stringify({
    mode: 'system',
    useTalon: true,
    talon: { activeId: 'sun', themes: [{ id: 'sun', name: 'Sun', dark: false }] },
  }));
  e.html.style.colorScheme = 'light';
  e.win.dispatchEvent({ type: 'lattheme' });
  const callsBeforeCustom = setModeCalls.length;
  bar.setAttribute('data-gtb-theme', 'dark');
  bar.dispatchEvent({ type: 'trinity-theme-change', detail: { theme: 'dark' } });
  check('custom light theme: Dark click reverts data-gtb-theme to light without mutating latSetThemeMode',
    bar.getAttribute('theme') === 'light'
      && bar.getAttribute('data-gtb-theme') === 'light'
      && setModeCalls.length === callsBeforeCustom);

  // Symmetric case: custom dark Talon theme + Light click reverts data-gtb-theme to dark.
  e.storageMap.set('latTheme', JSON.stringify({
    mode: 'system',
    useTalon: true,
    talon: { activeId: 'nord', themes: [{ id: 'nord', name: 'Nord', dark: true }] },
  }));
  e.html.style.colorScheme = 'dark';
  e.win.dispatchEvent({ type: 'lattheme' });
  bar.setAttribute('data-gtb-theme', 'light');
  bar.dispatchEvent({ type: 'trinity-theme-change', detail: { theme: 'light' } });
  check('custom dark theme: Light click reverts data-gtb-theme to dark without mutating latSetThemeMode',
    bar.getAttribute('theme') === 'dark'
      && bar.getAttribute('data-gtb-theme') === 'dark'
      && setModeCalls.length === callsBeforeCustom);

  // Clear active custom theme before testing fallback persistence without theme.js
  e.storageMap.delete('latTheme');

  // Rune surface (/apps/lattice/rune) has no theme.js and canvas owns its own theme:
  // toggling light/dark in the bar must not write colorScheme or desync from the page.
  const runeEnv = makeEnv({
    pathname: '/apps/lattice/rune',
    prefersDark: false,
    colorScheme: 'light',
    defined: ['grubbery-topbar'],
  });
  const runeCtrl = runeEnv.api.createController({ window: runeEnv.win, document: runeEnv.doc, timeoutMs: 200 });
  await runeCtrl.mount();
  const runeBar = runeEnv.doc.getElementById('gtb-host').querySelector('grubbery-topbar');
  const runeLogo = runeBar.querySelector('[slot="left"]') && runeBar.querySelector('[slot="left"]').querySelector('a.gtb-lat-logo');
  check('Rune surface logo link stays on /apps/lattice/rune instead of bouncing to classic UI',
    !!runeLogo && runeLogo.getAttribute('href') === '/apps/lattice/rune');
  runeBar.setAttribute('data-gtb-theme', 'dark');
  runeBar.dispatchEvent({ type: 'trinity-theme-change', detail: { theme: 'dark' } });
  check('Rune surface without theme.js reverts bar theme instead of mutating colorScheme',
    runeBar.getAttribute('theme') === 'light'
      && runeBar.getAttribute('data-gtb-theme') === 'light'
      && runeEnv.html.style.colorScheme === 'light'
      && !runeEnv.storageMap.has('latTheme'));
  runeCtrl.unmount();

  // Fallback theme persistence without theme.js does NOT clobber custom --bg/--text vars
  delete e.win.latSetThemeMode;
  e.html.style.colorScheme = 'dark';
  bar.dispatchEvent({ type: 'trinity-theme-change', detail: { theme: 'light' } });
  const savedLat = JSON.parse(e.storageMap.get('latTheme') || '{}');
  check('fallback theme change updates latTheme.mode and colorScheme without clobbering custom CSS vars',
    savedLat.mode === 'light'
      && e.html.style.colorScheme === 'light'
      && e.html.style.getPropertyValue('--bg') === '#123456'
      && e.html.style.getPropertyValue('--text') === '#fedcba');

  ctrl.unmount();
  check('unmount cleans up host, style tag, body.has-gtb, --gtb-top, and restores colorScheme',
    host.hidden === true
      && !e.head.querySelector('style[data-lat-gtb-style]')
      && !e.body.classList.contains('has-gtb')
      && e.html.style.getPropertyValue('--gtb-top') === ''
      && e.html.style.colorScheme === 'dark');
}

// ── 3. resolveTheme matches Lattice under system mode vs stale grubbery-theme ─
{
  const e = makeEnv({
    storage: { latTheme: JSON.stringify({ mode: 'system' }), 'grubbery-theme': 'dark' },
    prefersDark: false,
  });
  check('resolveTheme follows prefers-color-scheme (light) under system mode despite stale dark grubbery-theme',
    e.api.resolveTheme(e.win, e.doc) === 'light');
  e.setDarkMq(true);
  check('resolveTheme follows prefers-color-scheme (dark) when OS switches to dark',
    e.api.resolveTheme(e.win, e.doc) === 'dark');

  const explicit = makeEnv({
    storage: { latTheme: JSON.stringify({ mode: 'dark' }) },
    prefersDark: false,
  });
  check('resolveTheme honors explicit latTheme.mode over prefers-color-scheme',
    explicit.api.resolveTheme(explicit.win, explicit.doc) === 'dark');
}

// ── 4. Zero-height guard (no permanent 58px dead gap) ───────────────────────
{
  const e = makeEnv({ defined: ['grubbery-topbar'], hostHeight: 0 });
  const ctrl = e.api.createController({ window: e.win, document: e.doc, timeoutMs: 100 });
  const ok = await ctrl.mount();
  check('zero measured height does not add body.has-gtb or invent a 58px --gtb-top',
    ok === true
      && !e.body.classList.contains('has-gtb')
      && e.html.style.getPropertyValue('--gtb-top') === '');
  e.setHostHeight(54);
  check('once ResizeObserver measures non-zero height, has-gtb and --gtb-top activate',
    e.body.classList.contains('has-gtb') && e.html.style.getPropertyValue('--gtb-top') === '54px');
}

// ── 5. Graceful fallback: desktop, 404/onerror, timeout + late define ───────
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
  const slowShip = makeEnv();
  const ctrl = slowShip.api.createController({ window: slowShip.win, document: slowShip.doc, timeoutMs: 20 });
  const ok = await ctrl.mount();
  check('timeout resolves false in fallback state with host hidden',
    ok === false
      && ctrl.state().status === 'fallback'
      && ctrl.state().reason === 'timeout'
      && slowShip.doc.getElementById('gtb-host').hidden === true
      && !slowShip.body.classList.contains('has-gtb'));

  // Late definition after timeout still upgrades cleanly
  slowShip.customElements.define('grubbery-topbar');
  await new Promise((r) => setTimeout(r, 5));
  check('late custom element definition after timeout still mounts cleanly',
    ctrl.state().status === 'mounted'
      && slowShip.doc.getElementById('gtb-host').hidden === false
      && slowShip.body.classList.contains('has-gtb'));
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
{
  const htmlFallback = makeEnv();
  let probeMethods = [];
  const sess = new Map();
  htmlFallback.win.sessionStorage = {
    getItem: (k) => (sess.has(k) ? sess.get(k) : null),
    setItem: (k, v) => sess.set(k, String(v)),
    removeItem: (k) => sess.delete(k),
  };
  htmlFallback.win.fetch = async (url, init) => {
    probeMethods.push(init && init.method);
    return {
      ok: true,
      status: 200,
      headers: { get: (k) => (k.toLowerCase() === 'content-type' ? 'text/html' : null) },
    };
  };
  const ctrl = htmlFallback.api.createController({ window: htmlFallback.win, document: htmlFallback.doc, timeoutMs: 200 });
  const ok = await ctrl.mount();
  check('HTTP 200 text/html fallback on trinity-bar.js skips script injection without SyntaxError',
    ok === false
      && probeMethods[0] === 'HEAD'
      && ctrl.state().status === 'fallback'
      && ctrl.state().reason === 'not-javascript'
      && !htmlFallback.head.querySelector('script[data-lat-gtb]')
      && !htmlFallback.head.querySelector('link[data-lat-gtb]')
      && htmlFallback.doc.getElementById('gtb-host').hidden === true);
  // Second mount in same session hits sessionStorage negative cache without another fetch
  const ctrl2 = htmlFallback.api.createController({ window: htmlFallback.win, document: htmlFallback.doc, timeoutMs: 200 });
  const ok2 = await ctrl2.mount();
  check('cached probe failure skips redundant fetch on subsequent navigation',
    ok2 === false && probeMethods.length === 1 && ctrl2.state().reason === 'not-javascript');
}
{
  const blip = makeEnv();
  const sess = new Map();
  let calls = 0;
  blip.win.sessionStorage = {
    getItem: (k) => (sess.has(k) ? sess.get(k) : null),
    setItem: (k, v) => sess.set(k, String(v)),
    removeItem: (k) => sess.delete(k),
  };
  blip.win.fetch = async () => {
    calls++;
    return { ok: false, status: 503, headers: { get: () => '' } };
  };
  const c1 = blip.api.createController({ window: blip.win, document: blip.doc, timeoutMs: 200 });
  await c1.mount();
  const c2 = blip.api.createController({ window: blip.win, document: blip.doc, timeoutMs: 200 });
  await c2.mount();
  check('transient 503 probe failure is not cached in sessionStorage', calls === 2 && sess.size === 0);
}
{
  const jsOk = makeEnv();
  let calls = 0;
  jsOk.win.fetch = async (url, init) => {
    calls++;
    if (init && init.method === 'HEAD') return { ok: false, status: 405, headers: { get: () => null } };
    return {
      ok: true,
      status: 200,
      headers: { get: (k) => (k.toLowerCase() === 'content-type' ? 'application/javascript; charset=utf-8' : null) },
    };
  };
  const ctrl = jsOk.api.createController({ window: jsOk.win, document: jsOk.doc, timeoutMs: 200 });
  const mountP = ctrl.mount();
  await new Promise((r) => setTimeout(r, 15));
  jsOk.win.customElements.define('grubbery-topbar', class {});
  const ok = await mountP;
  check('HEAD 405 falls back to GET and HTTP 200 application/javascript mounts topbar',
    ok === true
      && calls === 2
      && ctrl.state().status === 'mounted'
      && !!jsOk.head.querySelector('script[data-lat-gtb]')
      && jsOk.doc.getElementById('gtb-host').hidden === false);
}

// ── 6. theme.js latSetThemeMode hook ────────────────────────────────────────
{
  check('theme.js exposes window.latSetThemeMode with validation and early-return guard',
    /window\.latSetThemeMode\s*=\s*\(m\)\s*=>\s*\{[\s\S]*?if\s*\(st\.mode\s*===\s*m\)\s*return;/.test(themeSrc));
}

// ── 7. Responsive desktop button sizing & touch safety ──────────────────────
{
  const desktopBlock = indexHtml.match(/@media\s*\(pointer:\s*fine\)\s*and\s*\(min-width:\s*821px\)\s*\{([\s\S]*?)\n\}/);
  check('index.html has @media (pointer: fine) and (min-width: 821px) tightening .newcta, .rp, .acl, .dlg, .tread buttons',
    !!desktopBlock
      && /\.newcta\s*\{[^}]*height:\s*28px/.test(desktopBlock[1])
      && /\.rp button:where\(:not\(\.sbtn\)\)\s*\{[^}]*padding:\s*3px 8px/.test(desktopBlock[1])
      && /\.aclbody > \.row button,\s*\.aclban button\s*\{[^}]*padding:\s*4px 10px/.test(desktopBlock[1])
      && /\.dlgbtns button\s*\{[^}]*padding:\s*4px 11px/.test(desktopBlock[1])
      && /\.dlgopt\s*\{[^}]*padding:\s*6px 10px/.test(desktopBlock[1])
      && /\.tread button\s*\{[^}]*min-height:\s*24px;[^}]*padding:\s*2px 8px/.test(desktopBlock[1])
      && /\.grow-row button\s*\{[^}]*min-height:\s*24px;[^}]*padding:\s*2px 7px/.test(desktopBlock[1]));
  check('index.html preserves touch/mobile targets (.newcta base 36px, .mbar .sbtn 48x40, pointer: coarse)',
    /\.newcta\s*\{[^}]*height:\s*36px/.test(indexHtml)
      && /\.mbar \.sbtn\s*\{[^}]*width:\s*48px;\s*height:\s*40px/.test(indexHtml)
      && /@media\s*\(pointer:\s*coarse\)/.test(indexHtml));
  const gtbHostBlock = indexHtml.match(/^\.gtb-host\s*\{([\s\S]*?)\}/m);
  check('index.html #gtb-host avoids creating a stacking context over modals, color-matches --pane/--text/--border, and defaults --gtb-top to 0px',
    indexHtml.includes('<div id="gtb-host" class="gtb-host" hidden></div>')
      && !!gtbHostBlock
      && /flex:\s*none;/.test(gtbHostBlock[1])
      && /--gtb-bg:\s*var\(--pane\);/.test(gtbHostBlock[1])
      && /--gtb-surface:\s*var\(--bg\);/.test(gtbHostBlock[1])
      && /--gtb-border:\s*var\(--border-soft\);/.test(gtbHostBlock[1])
      && /--gtb-text:\s*var\(--text\);/.test(gtbHostBlock[1])
      && !/(?:z-index|transform|filter|contain)\s*:/.test(gtbHostBlock[1])
      && /@supports\s*\(color:\s*color-mix\(in srgb,\s*red,\s*blue\)\)\s*\{\s*\.gtb-host\s*\{[^}]*--gtb-text-muted:\s*color-mix\(in srgb,\s*var\(--text\)\s*70%,\s*var\(--pane\)\)/.test(indexHtml)
      && /body\.has-gtb > \.gtb-host\s*\{\s*padding-top:\s*env\(safe-area-inset-top\);\s*background:\s*var\(--pane\);\s*\}/.test(indexHtml)
      && /body\.has-gtb \.tgroup\.gfocus > \.fhead\s*\{\s*top:\s*var\(--gtb-top,\s*0px\);\s*\}/.test(indexHtml));

  check('settings.js tightens desktop buttons under @media(pointer:fine) and (min-width:821px)',
    /@media\(pointer:fine\)\s*and\s*\(min-width:821px\)/.test(settingsJs)
      && /:where\(\.st,\.st-top\)\s*:where\(button,\.btn\)\{padding:4px 10px/.test(settingsJs));
  check('desktop/ui/settings.js stays byte-identical to ui-app/settings.js',
    settingsJs === desktopSettingsJs);

  check('skills.js tightens .skb buttons on desktop fine pointer',
    /@media\s*\(pointer:\s*fine\)\s*and\s*\(min-width:\s*821px\)[\s\S]*?#skwrap \.skb\s*\{[^}]*padding:\s*3px 8px/.test(skillsJs));

  check('rune.html mounts #gtb-host, declares Rune light/dark ground and --gtb-* color tokens, pads safe-area-inset-top, offsets canvas and a11y mirror, and tightens desktop status buttons',
    runeHtml.includes('<div id="gtb-host" class="gtb-host" hidden></div>')
      && runeHtml.includes('<script src="/apps/lattice/app/topbar.js" defer></script>')
      && /:root\{[^}]*--bg:#f0f1f4[^}]*--text:#1a1c1f[^}]*--muted:#606369[^}]*--gtb-bg:var\(--bg\)/.test(runeHtml)
      && /@media\(prefers-color-scheme:dark\)\{:root\{--bg:#121314;--surface:#1c1d20;[^}]*--text:#eff0f2;--muted:#a2a5aa/.test(runeHtml)
      && /\.gtb-host\{[^}]*padding-top:env\(safe-area-inset-top\);background:var\(--gtb-bg,var\(--bg\)\)/.test(runeHtml)
      && /body\.has-gtb canvas\{top:var\(--gtb-top,0px\)!important;height:calc\(100% - var\(--gtb-top,0px\)\)!important\}/.test(runeHtml)
      && /body\.has-gtb \[data-rune-a11y\]\{top:var\(--gtb-top,0px\)!important\}/.test(runeHtml)
      && /@media\(pointer:fine\)\s*and\s*\(min-width:821px\)\{#status button,#status a\{padding:4px 10px/.test(runeHtml));

  check('forum-css tightens .btn on desktop fine pointer while preserving touch padding',
    /\.btn\s*\{[^}]*padding:\s*8px 24px/.test(forumHoon)
      && /@media\s*\(pointer:\s*fine\)\s*and\s*\(min-width:\s*821px\)[\s\S]*?\.btn\s*\{[^}]*padding:\s*5px 14px/.test(forumHoon));
}

// ── 8. Hoon app.hoon & classic UI bundle wiring (structural arm checks) ─────
{
  const onLoad = hoonArm(appHoon, 'on-load');
  const serveUi = hoonArm(appHoon, 'serve-ui');
  const shellVer = hoonArm(appHoon, 'shell-ver');
  const pageVer = hoonArm(appHoon, 'page-ver');
  const swJs = hoonArm(appHoon, 'sw-js');
  const renderBare = hoonArm(appHoon, 'render-bare');
  const clearwebBar = hoonArm(appHoon, 'clearweb-bar');
  const forumDoc = hoonArm(appHoon, 'forum-doc');
  const renderPageTitled = hoonArm(appHoon, 'render-page-titled');
  const renderPageChrome = hoonArm(appHoon, 'render-page-chrome');
  const renderBrowserPage = hoonArm(appHoon, 'render-browser-page');

  const barCssBar = hoonArm(appHoon, 'bar-css-bar');
  check('app.hoon .gtb-host color-matches reader/forum --bg/--text/--border with color-mix @supports upgrade and sticky safe-area padding',
    barCssBar.includes('.gtb-host{flex:none;background:var(--bg,#fafafa);--gtb-bg:var(--bg,#fafafa);')
      && barCssBar.includes('@supports(color:color-mix(in srgb,red,blue)){.gtb-host{')
      && barCssBar.includes('.gtb-host[data-gtb-sticky="1"]{position:sticky;top:0;z-index:60;padding-top:env(safe-area-inset-top);background:var(--bg,#fafafa)}'));

  const iconSvgArm = hoonArm(appHoon, 'icon-svg');
  check('app.hoon +icon-svg serves imported code/nex/lattice/icon.svg (matching code/icon.svg) instead of legacy navy/amber icon',
    iconRootSvg === iconNexSvg
      && iconRootSvg.includes('#4c51bf')
      && !iconRootSvg.includes('#f9a804')
      && iconSvgArm.includes('`@t`q.q.icon')
      && !iconSvgArm.includes('#f9a804')
      && hoonArm(appHoon, 'manifest-json').includes('"theme_color":"#4c51bf"'));

  check('/apps/lattice/pub renders /apps/lattice/icon.svg with rounded brand image styling',
    pubHtml.includes('<link rel="icon" href="/apps/lattice/icon.svg" type="image/svg+xml">')
      && pubHtml.includes('.pub-brand img { display: block; border-radius: 6px; }')
      && pubJs.includes('src="/apps/lattice/icon.svg"'));

  check('classic web UI renames Page tab to Sharing while preserving persisted page tab id',
    frameSrc.includes("['page', 'sliders', 'Sharing']")
      && frameSrc.includes("const TABDEF = { l: 'files', r: 'page' };")
      && frameSrc.includes("Show the error in the Sharing tab")
      && shareSrc.includes("'Right pane › Sharing'")
      && !shareSrc.includes("'Right pane › Page'")
      && aclSrc.includes('Share a page from its Sharing tab')
      && commentsSrc.includes('page\\\'s Sharing tab.')
      && commentsSrc.includes('held in its Sharing tab.')
      && outlineSrc.includes('Switch them on in the Sharing tab.')
      && !/(['"])(?:\\.|(?!\1)[^\\\n])*(?:\bPage tab\b|› Page)(?:\\.|(?!\1)[^\\\n])*\1/.test(appJs));

  check('app.hoon imports, lays, serves, versions, and SW-caches ui-app/topbar.js',
    /\/<\s+tbj\s+ui-app\/topbar\.js/.test(appHoon)
      && /\[%over %& \[\/app %'topbar\.js'\] \[\[\s*\/ %mime\] tbj\]\]/.test(onLoad)
      && /=\(\s*%'topbar\.js'\s+nam\s*\)/.test(serveUi)
      && /\btbj\b/.test(shellVer)
      && /\bgrubbery-topbar-slot\b/.test(pageVer)
      && swJs.includes('"/apps/lattice/app/topbar.js"'));

  check('app.hoon omits topbar.js from public/clearweb renderers (+render-bare, +clearweb-bar)',
    !renderBare.includes('topbar.js')
      && !renderBare.includes('grubbery-topbar-slot')
      && !clearwebBar.includes('topbar.js')
      && !clearwebBar.includes('grubbery-topbar-slot'));

  check('app.hoon gates +forum-doc topbar slot on authed and mounts it in owner reader/browser views',
    forumDoc.includes('?:(authed grubbery-topbar-slot "")')
      && renderPageTitled.includes('render-page-chrome')
      && /<\/head><body>"\s+grubbery-topbar-slot/.test(renderPageChrome)
      && /<body class=\\"bp\\">"\s+grubbery-topbar-slot/.test(renderBrowserPage));

  check('app.hoon adds desktop @media(pointer:fine) button sizing across bar, clearweb, comments, home, settings, marks, browser page',
    /\+\+  bar-css-desktop\b/.test(appHoon)
      && /\.bar button,\.bar a\.home,\.bar a\.nav,\.bar \.eb,\.bar \.bm\{box-sizing:border-box;height:28px;padding:0 9px/.test(appHoon)
      && /\.cbar input\{box-sizing:border-box;padding:3px 8px;font-size:\.875rem;height:28px\}/.test(clearwebBar)
      && /\.cbar button,\.cbar a\.home\{box-sizing:border-box;height:28px;padding:0 9px/.test(clearwebBar)
      && /@media\(pointer:fine\)\s*and\s*\(min-width:821px\)\{\.bar \.eb,\.bar \.bm\{[^}]*justify-content:center/.test(renderBrowserPage)
      && /\.cbox button\{padding:3px 10px/.test(hoonArm(appHoon, 'comments-css'))
      && /\.appcard\{padding:14px 16px/.test(hoonArm(appHoon, 'home-css'))
      && /\.btn\{padding:4px 10px/.test(hoonArm(appHoon, 'settings-html'))
      && /\.bmops button\{min-height:24px;padding:2px 7px/.test(hoonArm(appHoon, 'marks-css')));

  check('app.hoon keeps .hamw as the last control inside form.bar (ui-navbar invariant)',
    /nav-hamburger\s+"<\/form><main>"/.test(renderPageChrome)
      && /nav-hamburger\s+"<\/form>"\s+"<main><iframe/.test(renderBrowserPage));

  check('24-tools.js hides .gtb-host and grubbery-topbar inside editor iframes',
    /form\.bar,form\.cbar,\.gtb-host,grubbery-topbar\{display:none\}/.test(toolsSrc));
  check('99-boot.js loads /apps/lattice/app/topbar.js in sideScripts and built app.js includes it',
    bootSrc.includes("'/apps/lattice/app/topbar.js'")
      && appJs.includes("'/apps/lattice/app/topbar.js'"));
}

check.done();
