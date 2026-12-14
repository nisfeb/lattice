#!/usr/bin/env node
// Fast local unit tests for default new-user UI visibility:
// - Knowledge tab is hidden by default until enabled or opened directly
// - Browser button is removed from the ribbon and home landing page
// - Orrery controls stay hidden when unconfigured/unused and settings avoid
//   unconditional Orrery copy
import { readFileSync } from 'fs';
import vm from 'vm';
import { makeCheck } from './lib/check.mjs';

const read = (rel) => readFileSync(new URL('../' + rel, import.meta.url), 'utf8');
const check = makeCheck();

const frameSrc = read('ui-src/lattice/13-frame.js');
const toolsSrc = read('ui-src/lattice/24-tools.js');
const mobarSrc = read('ui-src/lattice/97-mobar.js');
const knowSrc = read('ui-src/lattice/95-know.js');
const skillsSrc = read('ui-src/lattice/95s-skills.js');
const appHoon = read('code/nex/lattice/app.hoon');

// Minimal DOM harness to execute 13-frame.js directly in a Node VM.
function bootFrame({ storage = {}, search = '' } = {}) {
  const buttons = new Map();
  const sections = new Map();
  const listeners = new Map();
  const events = [];

  const mkClassList = () => {
    const s = new Set();
    return {
      toggle(c, on) { if (on === undefined) { if (s.has(c)) s.delete(c); else s.add(c); } else if (on) s.add(c); else s.delete(c); },
      contains(c) { return s.has(c); },
      add(c) { s.add(c); },
    };
  };
  const mkEl = (id, extra = {}) => ({
    id,
    hidden: false,
    title: '',
    textContent: '',
    className: '',
    dataset: {},
    attrs: {},
    classList: mkClassList(),
    children: [],
    setAttribute(k, v) { this.attrs[k] = String(v); },
    getAttribute(k) { return this.attrs[k] ?? null; },
    append(...xs) { this.children.push(...xs); },
    ...extra,
  });

  const ids = {
    ws: mkEl('ws'),
    treet: mkEl('treet'),
    ctlt: mkEl('ctlt'),
    errchip: mkEl('errchip'),
    cerr: mkEl('cerr'),
    status: mkEl('status'),
    spin: mkEl('spin'),
    offbadge: mkEl('offbadge'),
  };
  for (const [side, names] of [['l', ['files', 'know', 'search', 'marks']], ['r', ['page', 'out', 'back', 'outline', 'comments', 'hist']]]) {
    for (const id of names) {
      const b = mkEl(`${side}-tab-${id}`, { dataset: { pt: id, action: 'pt-' + id } });
      b.click = () => b.onclick && b.onclick();
      buttons.set(`${side}:${id}`, b);
      sections.set(`${side}:${id}`, mkEl(`${side}-sec-${id}`, { dataset: { pane: id }, hidden: true }));
    }
  }
  const rtop = mkEl('rtop');
  const rbot = mkEl('rbot');

  const document = {
    querySelector(sel) {
      let m;
      if ((m = /^#([lr])tabs \[data-pt="?([a-z]+)"?\]$/.exec(sel))) return buttons.get(`${m[1]}:${m[2]}`) || null;
      if ((m = /^#([lr])body > \[data-pane=([a-z]+)\]$/.exec(sel))) return sections.get(`${m[1]}:${m[2]}`) || null;
      if ((m = /^\[data-action="([^"]+)"\]$/.exec(sel))) {
        for (const b of buttons.values()) if (b.dataset.action === m[1]) return b;
        return null;
      }
      if (sel === '#ribbon .rtop') return rtop;
      if (sel === '#ribbon .rbot') return rbot;
      return null;
    },
    querySelectorAll(sel) {
      let m;
      if ((m = /^#([lr])tabs \[data-pt\]$/.exec(sel))) {
        return [...buttons.entries()].filter(([k]) => k.startsWith(m[1] + ':')).map(([, v]) => v);
      }
      if ((m = /^#([lr])body > section$/.exec(sel))) {
        return [...sections.entries()].filter(([k]) => k.startsWith(m[1] + ':')).map(([, v]) => v);
      }
      return [];
    },
    createElement(tag) { return mkEl(tag); },
    dispatchEvent(ev) { events.push(ev); },
  };
  const window = {
    addEventListener(type, fn) {
      if (!listeners.has(type)) listeners.set(type, []);
      listeners.get(type).push(fn);
    },
    dispatchStorage(key) {
      for (const fn of listeners.get('storage') || []) fn({ key });
    },
  };
  const ctx = {
    window,
    document,
    localStorage: storage,
    location: { search },
    URLSearchParams,
    CSS: { escape: (s) => s },
    CustomEvent: class { constructor(type, init) { this.type = type; this.detail = init?.detail; } },
    MutationObserver: class { observe() {} },
    customElements: { define() {} },
    HTMLElement: class {},
    matchMedia: () => ({ matches: false }),
    $: (id) => ids[id] || mkEl(id),
    ico: (n) => `<svg data-ico="${n}"></svg>`,
    renderOffline: () => {},
    treeFocus: () => {},
    status: null,
    spinner: null,
    offbadge: null,
  };
  vm.runInNewContext(frameSrc, ctx);
  return { shell: window.latShell, buttons, sections, storage, window, rtop, rbot };
}

// 1. Knowledge tab visibility for new users vs opted-in users
{
  const f = bootFrame();
  const knowBtn = f.buttons.get('l:know');
  check('Knowledge tab is hidden by default for new users', knowBtn.hidden === true);
  check('Default left pane falls back to files when Knowledge is hidden', !f.sections.get('l:files').hidden && f.sections.get('l:know').hidden);

  // Even stale localStorage.appLTab='know' falls back to files when latShowKnow is unset
  const stale = bootFrame({ storage: { appLTab: 'know' } });
  check('Stale appLTab=know falls back to files when Knowledge is hidden',
    stale.buttons.get('l:know').hidden === true && !stale.sections.get('l:files').hidden && stale.sections.get('l:know').hidden);

  // Toggling Settings (localStorage.latShowKnow='1' + storage event) reveals the tab live
  f.storage.latShowKnow = '1';
  f.window.dispatchStorage('latShowKnow');
  check('Setting latShowKnow=1 reveals Knowledge tab via storage event', knowBtn.hidden === false && f.shell.knowShown() === true);
  f.shell.paneTab('l', 'know');
  check('Once revealed, switching to Knowledge tab shows its pane', !f.sections.get('l:know').hidden);

  // Turning latShowKnow back off hides the tab and returns left pane to files
  f.storage.latShowKnow = '0';
  f.window.dispatchStorage('latShowKnow');
  check('Clearing latShowKnow hides Knowledge tab and returns left pane to files',
    knowBtn.hidden === true && !f.sections.get('l:files').hidden && f.sections.get('l:know').hidden);
}

{
  // Direct ?view=know link reveals Knowledge tab automatically
  const f = bootFrame({ search: '?view=know' });
  check('?view=know reveals Knowledge tab automatically', f.buttons.get('l:know').hidden === false && f.shell.knowShown() === true);
}

{
  // revealKnow() (called when opening a memory tab) unhides Knowledge tab
  const f = bootFrame();
  check('revealKnow unhides Knowledge tab on demand', f.buttons.get('l:know').hidden === true);
  f.shell.revealKnow();
  check('after revealKnow, Knowledge tab is visible', f.buttons.get('l:know').hidden === false);
}

// 2. Knowledge toolbar actions are gated on knowShown
check('Knowledge toolbar palette actions gate on knowShown',
  knowSrc.includes("clickAction('knew', 'New memory', 'Knowledge toolbar', undefined, knowShown)")
  && knowSrc.includes("clickAction('ktidy', 'Tidy memories', 'Knowledge toolbar', undefined, knowShown)")
  && knowSrc.includes("clickAction('ktrash', 'Memory trash', 'Knowledge toolbar', undefined, knowShown)")
  && skillsSrc.includes("clickAction('kskills', 'Skills', 'Knowledge toolbar', undefined, knowShown)"));

// 3. Dead Browser button is removed from ribbon and home page; Today's page replaces Today's brief
check('Browser button is removed from the web ribbon while browseIn stays for bookmarks/links',
  !/ribbonAdd\(\{\s*id:\s*'browser'/.test(toolsSrc) && /const browseIn\s*=/.test(toolsSrc));
check('Ribbon and mobile bar use Today\'s page instead of Today\'s brief',
  toolsSrc.includes('name: "Today\'s page"') && mobarSrc.includes('"Today\'s page"')
  && !toolsSrc.includes("Today's brief") && !mobarSrc.includes("Today's brief"));

// 4. Server-rendered HTML (app.hoon) checks
check('app.hoon home-index-html removes the dead self-linking Browser card',
  !appHoon.includes('<strong>Browser</strong>'));
check('app.hoon home-index-html accepts optional know=(unit tape) and omits Knowledge when empty',
  appHoon.includes('know=(unit tape)') && appHoon.includes('?~  know  ""'));
check('app.hoon nav-hamburger hides #hamknow by default and nav-script syncs it with latShowKnow',
  appHoon.includes('<a id=\\"hamknow\\" href=\\"/apps/lattice/know\\" hidden>')
  && appHoon.includes('localStorage.latShowKnow!=="1"'));
check('app.hoon settings-html provides #showknow toggle and hides #orrset by default',
  appHoon.includes('id=\\"showknow\\"') && appHoon.includes('bind("showknow","latShowKnow",false)')
  && appHoon.includes('id=\\"orrset\\" hidden') && appHoon.includes('/apps/lattice/orrery-status'));
check('app.hoon Map tiles static description does not unconditionally mention orrery',
  !appHoon.includes('With no token here, the one set in orrery is used.'));

check.done();
