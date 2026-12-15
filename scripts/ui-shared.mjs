#!/usr/bin/env node
// Unit tests for the "shared with me" folder (ui-src/lattice/69-shared.js):
// a folder per sharing ship, each page by its own name on that ship, folds
// that collapse, and a row that opens the page on its ship. 69-shared.js
// runs as-is in a vm with a stub DOM, so this needs no browser and no ship.
//
// Usage:  node scripts/ui-shared.mjs
import vm from 'vm';
import { makeCheck, read, cut } from './lib/check.mjs';

// the folder row and the fold store are shared with the other two trees,
// so they are lifted from where they live and run ahead of 69-shared.js
const L = 'ui-src/lattice/';
const src = cut(L + '20-state.js', /const collStore = [\s\S]*?\n {2}const paneColl = .*/, 'collStore') + '\n'
  + cut(L + '30-tree.js', /function folderRow\([\s\S]*?\n {2}\}/, 'folderRow') + '\n'
  + cut(L + '30-tree.js', /function treeItem\([\s\S]*?\n {2}\}/, 'treeItem') + '\n'
  + cut(L + '30-tree.js', /const SYSF = \{[\s\S]*?\n {2}\};/, 'SYSF') + '\n'
  + cut(L + '30-tree.js', /function sysFlair\([\s\S]*?\n {2}\}/, 'sysFlair') + '\n'
  + cut(L + '21-tabs.js', /const tabLink = [\s\S]*?\n {2}\};/, 'tabLink') + '\n'
  + cut(L + '30-tree.js', /function linkFrom\([\s\S]*?\n {2}\}/, 'linkFrom') + '\n'
  + cut(L + '66-share.js', /const swmUrb = .*/, 'swmUrb') + '\n'
  + read(L + '69-shared.js');
const check = makeCheck();

function El(tag) {
  this.tag = tag; this.kids = []; this.style = {}; this.className = ''; this.text = '';
  this.dataset = {}; this.attrs = {};
  const cl = new Set();
  this.classList = { add: (c) => cl.add(c), contains: (c) => cl.has(c) };
}
El.prototype.setAttribute = function (k, v) { this.attrs[k] = String(v); };
Object.defineProperty(El.prototype, 'textContent', {
  get() { return this.text + this.kids.map((k) => k.textContent).join(''); },
  set(v) { this.text = v; this.kids = []; },
});
El.prototype.append = function (...k) {
  this.kids.push(...k.map((x) => (typeof x === 'string' ? { textContent: x } : x)));
};
El.prototype.appendChild = function (k) { this.kids.push(k); };

const D = '/apps/shell.shell/desks/lattice.desk/desk/data/lattice.lattice_app';
function boot(items, coll = [], extra = {}) {
  const treeList = new El('div'), opened = [];
  const localStorage = { appColl: JSON.stringify(coll) };
  const ctx = {
    treeList, sharedWithMe: items, mode: 'pages', api: '/apps/lattice', localStorage,
    renderTree: () => { treeList.kids = []; ctx.renderShared(JSON.parse(localStorage.appColl)); },
    guardDirty: async () => true, history: { replaceState() {} },
    // a row opens through the tab model (21-tabs.js) as a grub tab
    openIn: (kind, p, o) => opened.push([kind, p, o.ship]), ico: () => '',
    // the move in and out (Task 5 of shared page links): its palette home
    // and its registration, stubbed
    action: () => {}, rowMore: () => {},
    // the fit to width (10-shell.js) needs layout; here the whole name
    fitName: (el, t) => { el.textContent = t; },
    tip: (b, name) => { b.title = name; b.setAttribute('aria-label', name); return b; },
    document: { createElement: (t) => new El(t), createTextNode: (t) => ({ textContent: t }), addEventListener() {}, hidden: false },
    // the refocus refetch (69-shared.js) listens on the window
    window: { addEventListener() {} },
    folds: [], foldIx: () => new El('a'), foldBadge: (t) => ({ textContent: t }),
    ...extra,
  };
  vm.runInNewContext(src, ctx);
  ctx.renderShared(coll);
  //  a page row sits in a wrapper beside its Move into my pages button
  const pages = () => treeList.kids.map((r) => (r.className === 'swrow' ? r.kids[0] : r));
  const rows = () => pages().map((r) => (r.className.includes('pg') ? 'page ' : 'fold ') + r.textContent);
  return { ctx, treeList, rows, opened, pages };
}
// ~nec's arrive unsorted, and not merely reversed
const items = [
  { host: '~nec', path: D + '/page/blog/draft/code', mode: 'read' },
  { host: '~bus', path: '/apps/lattice.lattice_app/page/notes/a/code', mode: 'read' },
  { host: '~nec', path: D + '/page/site/logging/code', mode: 'edit' },
  { host: '~nec', path: '/apps/calendar/thing', mode: 'read' },
];

{
  const { rows } = boot(items);
  const want = [
    'fold ▾shared with me',
    'fold ▾~bus', 'page notes/aread×',
    'fold ▾~nec', 'page apps/calendar/thingread×', 'page blog/draftread×', 'page site/loggingedit×',
  ];
  check('a folder per ship, each page by its own name there, sorted',
    JSON.stringify(rows()) === JSON.stringify(want), JSON.stringify(rows()));
}
{
  const { rows, treeList } = boot(items);
  treeList.kids.find((r) => r.textContent.includes('~bus')).onclick();
  check('a ship folder collapses to its row',
    !rows().some((r) => r.includes('notes/a')) && rows().some((r) => r.includes('~nec')) && rows().some((r) => r.includes('site/logging')),
    JSON.stringify(rows()));
  treeList.kids[0].onclick();
  check('the top folder collapses to one row', rows().length === 1, JSON.stringify(rows()));
}
{
  const { pages, opened } = boot(items);
  const row = pages().find((r) => r.textContent.startsWith('site/logging'));
  if (row) row.onclick({ preventDefault() {} });
  await new Promise((r) => setTimeout(r, 0));
  check('a row opens the page on its own ship',
    JSON.stringify(opened) === JSON.stringify([['grub', D + '/page/site/logging/code', '~nec']]), JSON.stringify(opened));
}
{
  const { treeList } = boot(items);
  const w = treeList.kids.find((r) => r.className === 'swrow' && r.kids[0].textContent.startsWith('site/logging'));
  const row = w && w.kids[0];
  const mv = w && w.kids[1];
  check('a row drags, and has Move into my pages beside it, a button',
    !!row && row.draggable === true && !!mv && mv.tag === 'button' && mv.className === 'swmv'
      && mv.dataset.action === 'swm-move' && mv.title === 'Move into my pages'
      && mv.attrs['aria-label'] === mv.title,
    JSON.stringify(row && { draggable: row.draggable, mv: mv && mv.title }));
}

{
  //  memories shared by key (share kinds, step 3): kind 'know' is decided
  //  before the page regexes, so a folder whose key starts with page/ is
  //  still a memory folder
  const KB = '/apps/lattice/know/vault';
  const kitems = [
    { host: '~nec', path: KB + '/a/b/entry', mode: 'edit', kind: 'know', rel: '/a/b', dir: false },
    { host: '~nec', path: KB + '/page/x/dir-index', mode: 'read', kind: 'know', rel: '/page/x', dir: true },
  ];
  const b = boot(kitems);
  const ev = (n) => vm.runInContext(n, b.ctx);
  const row = b.pages().find((r) => r.textContent.startsWith('/a/b'));
  check('a memory row is named by its key', !!row && row.textContent === '/a/bedit\u00d7', JSON.stringify(b.rows()));
  check('a memory row has no Move into my pages button',
    !b.treeList.kids.some((r) => r.className === 'swrow'), JSON.stringify(b.rows()));
  if (row) row.onclick({ preventDefault() {} });
  await new Promise((r) => setTimeout(r, 0));
  check('a memory row opens its entry grub on its ship',
    JSON.stringify(b.opened) === JSON.stringify([['grub', KB + '/a/b/entry', '~nec']]), JSON.stringify(b.opened));
  check('a memory folder is a folder row named by its key, not a page folder',
    b.rows().some((r) => r.startsWith('fold ') && r.includes('/page/x/')), JSON.stringify(b.rows()));

  check('Copy link on a memory is urb://host/k<key>, a folder with a trailing slash',
    ev('swmUrb')(kitems[0]) === 'urb://~nec/k/a/b' && ev('swmUrb')(kitems[1]) === 'urb://~nec/k/page/x/',
    ev('swmUrb')(kitems[0]) + ' ' + ev('swmUrb')(kitems[1]));
  check('a page row\'s link is unchanged',
    ev('swmUrb')({ host: '~nec', path: D + '/page/site/logging/code', mode: 'edit' }) === 'urb://~nec/site/logging',
    ev('swmUrb')({ host: '~nec', path: D + '/page/site/logging/code', mode: 'edit' }));
  check('the toast and inbox name a memory by its key',
    ev('sharedName')(KB + '/a/b/entry') === '/a/b' && ev('sharedName')(KB + '/page/x/dir-index') === '/page/x/',
    ev('sharedName')(KB + '/a/b/entry'));

  check('a memory row does not drag into my pages',
    !!row && !row.draggable && !row.ondragstart, JSON.stringify(row && row.draggable));
  const pg = '/apps/lattice/page/notes/know/vault/x/dir-index';
  check('a page folder whose name holds know/vault stays a page folder',
    ev('swmDir')(pg) && ev('sharedName')(pg) === 'notes/know/vault/x/',
    ev('sharedName')(pg));
  {
    const els = [];
    const tb = boot(kitems, [], { paneTab() {}, paneOpen() {} });
    tb.ctx.document.body = { appendChild: (e) => els.push(e) };
    tb.ctx.setTimeout = () => 0;
    tb.ctx.shareToast({ host: '~nec', path: KB + '/page/x/dir-index' });
    const el = els[0];
    check('a memory folder notice does not open the dir-index, it unfolds its row',
      !!el && !/dir-index/.test(el.href) && typeof el.onclick === 'function', JSON.stringify(el && el.href));
    el.onclick({ preventDefault() {} });
    check('...and that row is open',
      tb.rows().some((r) => r.startsWith('fold ') && r.includes('/page/x/')) && !tb.rows().some((r) => r.includes('▸/page/x/')),
      JSON.stringify(tb.rows()));
  }

  //  its folder-pages read says kind=know; each memory opens by its key
  const urls = [], got = [], grubs = [];
  const k = boot(kitems, [' shared/~nec/' + KB + '/page/x/dir-index +'], {
    fetch: async (u) => { urls.push(u); return { ok: true, json: async () => [{ key: '/page/x/m1', title: '/page/x/m1\tsensitive', when: 1 }] }; },
    foldPage: (host, rel, p, depth, key, open) => got.push({ host, rel, p, open }),
    openIn: (kind, p, o) => grubs.push([kind, p, o.ship]), browseIn: (u) => grubs.push(['browse', u]),
  });
  k.ctx.renderTree();
  await new Promise((r) => setTimeout(r, 5));
  check('a memory folder reads folder-pages with kind=know and its key as path',
    urls.length === 1 && /kind=know/.test(urls[0]) && /path=%2Fpage%2Fx(&|$)/.test(urls[0]), JSON.stringify(urls));
  check('its rows show the key, never the raw title',
    got.length === 1 && got[0].p.title === '/page/x/m1', JSON.stringify(got));
  if (got[0]) got[0].open();
  check('a memory in a folder opens by base + /know/vault + key + /entry',
    JSON.stringify(grubs) === JSON.stringify([['grub', '/apps/lattice/know/vault/page/x/m1/entry', '~nec']]), JSON.stringify(grubs));

  //  the real row (69x-follow.js): a new tab of it opens the same grub as
  //  a click, not the reader on its /k address (a 504, PR 537)
  const opened = [];
  const f = boot(kitems, [' shared/~nec/' + KB + '/page/x/dir-index +'], {
    fetch: async () => ({ ok: true, json: async () => [{ key: '/page/x/m1', title: '/page/x/m1', when: 1 }] }),
    openIn: (kind, p, o) => opened.push([kind, p, o.ship]), browseIn: (u) => opened.push(['browse', u]),
    foldUrl: (h, k) => 'urb://' + h + k,
  });
  vm.runInContext(cut(L + '69x-follow.js', /function foldPage\([\s\S]*?\n {2}\}/, 'foldPage'), f.ctx);
  f.ctx.renderTree();
  await new Promise((r) => setTimeout(r, 5));
  const m1 = f.pages().find((r) => r.className.includes('folpg'));
  const g = KB + '/page/x/m1/entry';
  check('a memory in a folder links its grub, for a new tab',
    !!m1 && m1.href === '/apps/lattice/app?grub=' + encodeURIComponent(g) + '&ship=~nec', m1 && m1.href);
  if (m1) m1.onclick({ ctrlKey: true, preventDefault() {} });
  check('...a ctrl-click is left to the browser', opened.length === 0, JSON.stringify(opened));
  if (m1) m1.onclick({ preventDefault() {} });
  check('...and a click still opens it in place',
    JSON.stringify(opened) === JSON.stringify([['grub', g, '~nec']]), JSON.stringify(opened));

  //  the toast's unfold, twice, into a left pane that was shut
  const opens = [];
  const r = boot(kitems, [], { paneTab() {}, paneOpen: (s, o) => opens.push([s, o]) });
  r.ctx.revealSwmDir('~nec', KB + '/page/x/dir-index');
  r.ctx.revealSwmDir('~nec', KB + '/page/x/dir-index');
  const keys = JSON.parse(r.ctx.localStorage.appColl);
  check('revealing a memory folder twice opens it once',
    keys.filter((k) => k === ' shared/~nec/' + KB + '/page/x/dir-index +').length === 1, JSON.stringify(keys));
  check('...and opens the left pane', opens.some((o) => o[0] === 'l' && o[1] === true), JSON.stringify(opens));

  //  a memory's key has its own leading slash
  const asked = [];
  const d = boot(kitems, [], { askDanger: async (w) => { asked.push(w); return false; } });
  await d.ctx.removeShared(kitems[0]);
  check('removing a memory names it ~host/key, one slash',
    !!asked[0] && asked[0].startsWith('remove ~nec/a/b from'), asked[0]);
}

{
  //  the folders lattice makes or draws itself carry a mark that says so:
  //  shared with me here, conflicts/ in the files tree (renderTree)
  const { treeList, ctx } = boot(items);
  const top = treeList.kids[0];
  const f = top.kids.find((k) => k.className === 'sysf');
  check('shared with me carries the system folder mark, with what it is in its tip',
    !!f && /Not a folder in your pages/.test(f.title) && f.attrs['aria-label'] === f.title,
    JSON.stringify(f && f.title));
  check('and only the top folder does, not a ship\'s',
    treeList.kids.filter((r) => r.kids && r.kids.some((k) => k.className === 'sysf')).length === 1);
  const row = new El('div');
  const c = ctx.sysFlair(row, 'conflicts');
  check('conflicts/ says it is safe to delete and made again on the next conflict',
    row.kids[0] === c && /Safe to delete/.test(c.title) && /made again on the next conflict/.test(c.title),
    c.title);
}

{
  //  un-hiding a tab fires focus and visibilitychange together: one GET
  const on = [];
  let gets = 0;
  const slow = async () => { gets++; await new Promise((r) => setTimeout(r, 20)); return { ok: true, json: async () => [] }; };
  const ctx = {
    treeList: new El('div'), sharedWithMe: [], mode: 'pages', api: '/apps/lattice',
    localStorage: { appColl: '[]' }, renderTree() {}, guardDirty: async () => true,
    history: { replaceState() {} }, openIn() {}, ico: () => '', action() {}, rowMore() {},
    fitName: (el, t) => { el.textContent = t; },
    tip: (b) => b, bgFetch: slow, fetch: slow, Date,
    document: { createElement: (t) => new El(t), createTextNode: (t) => ({ textContent: t }),
      addEventListener: (t, f) => on.push(f), hidden: false },
    window: { addEventListener: (t, f) => on.push(f) },
  };
  vm.runInNewContext(src, ctx);
  for (const f of on) f();
  await new Promise((r) => setTimeout(r, 50));
  check('focus and visibilitychange together fetch shared-with-me once', gets === 1, String(gets));
}

{
  //  a host-side move beacon ('move') remaps open grub tabs in place and clears
  //  cached folder listings without firing a new-share toast
  const remapped = [];
  let toasted = 0;
  const ctx = {
    treeList: new El('div'), sharedWithMe: [], mode: 'pages', api: '/apps/lattice',
    localStorage: { appColl: '[]' }, renderTree() {}, guardDirty: async () => true,
    history: { replaceState() {} }, openIn() {}, ico: () => '', action() {}, rowMore() {},
    fitName: (el, t) => { el.textContent = t; },
    tip: (b) => b, bgFetch: async () => ({ ok: true, json: async () => [] }),
    fetch: async () => ({ ok: true, json: async () => [] }), Date,
    setTimeout: () => 1, clearTimeout() {},
    remapGrubLive: (h, o, n) => remapped.push([h, o, n]),
    shareNotify: () => { toasted++; },
    document: { createElement: (t) => new El(t), createTextNode: (t) => ({ textContent: t }),
      body: { appendChild: () => { toasted++; } }, addEventListener() {}, hidden: false },
    window: { addEventListener() {} },
  };
  const { sharesBumped } = vm.runInNewContext(src + '\n({ sharesBumped });', ctx);
  sharesBumped(JSON.stringify({
    op: 'move',
    host: '~nec',
    old: '/apps/lattice/page/notes/foo/code',
    path: '/apps/lattice/page/notes/bar/code',
  }));
  check('move share beacon remaps open remote tab in place',
    JSON.stringify(remapped) === JSON.stringify([['~nec', '/apps/lattice/page/notes/foo/code', '/apps/lattice/page/notes/bar/code']]),
    JSON.stringify(remapped));
  check('move share beacon does not raise a new-share toast', toasted === 0, 'toasted=' + toasted);
}

check.done();
