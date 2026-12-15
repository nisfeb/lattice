#!/usr/bin/env node
// Unit tests for sharing a memory or a memory folder from the web Knowledge
// tab (the know branch of <lat-share>, ui-src/lattice/66-share.js).
// 66-share.js from pagePath to the know share end marker runs in a vm with
// shareWith, a stub DOM, a stub fetch and a stub confirm, so this needs no
// browser and no ship. The page group code comes along because
// renderGroupAccess's know branch is knowGroupRows. panel() at the end runs
// the real setOpen, the memory editor and the roads that move the target.
//
// Usage:  node scripts/ui-know-share.mjs
import vm from 'vm';
import { makeCheck, read, cut } from './lib/check.mjs';

const L = 'ui-src/lattice/';
// from pagePath on: the real renderGroupAccess, whose know branch is
// knowGroupRows, runs with it
const src = cut(L + '66-share.js',
  /const pagePath = [\s\S]*?\/\/ ── know share: end[^\n]*/, 'the know share section');
const shareWith = cut(L + '66-share.js', /const normShip = [\s\S]*?const shareWith = async \([\s\S]*?\n {2}\};/, 'shareWith');
const check = makeCheck();

function El(id) {
  this.id = id; this.kids = []; this.className = ''; this.hidden = false; this.text = '';
  this.dataset = {}; this.style = {};
  const cls = new Set();
  this.classList = {
    add: (c) => cls.add(c),
    remove: (c) => cls.delete(c),
    toggle: (c, f) => (f === undefined ? (cls.has(c) ? (cls.delete(c), false) : (cls.add(c), true)) : (f ? cls.add(c) : cls.delete(c), !!f)),
    contains: (c) => cls.has(c),
  };
}
Object.defineProperty(El.prototype, 'textContent', {
  get() { return this.text + this.kids.map((k) => k.textContent).join(''); },
  set(v) { this.text = v; this.kids = []; },
});
El.prototype.appendChild = function (k) { this.kids.push(k); return k; };
El.prototype.append = El.prototype.appendChild;

const json = (status, body) => ({
  ok: status < 300, status, json: async () => body, clone() { return this; },
});

// `shares` is what know-shares answers; `grants` what each share-file answers
function boot({ shares, grants, confirms = [true, true], cur = {} }) {
  const els = {};
  const calls = [], asked = [], said = [];
  const ctx = {
    mode: 'know', current: null, knowFolder: 'a', api: '/apps/lattice',
    $: (id) => (els[id] = els[id] || new El(id)),
    document: { createElement: (t) => new El(t) },
    permsLoaded: true, permGroups: [{ name: 'crew', peek: [], make: [] }],
    permsErr: null,
    st: (m, ok) => said.push([m, ok]),
    errText: async (r) => (r ? ': ' + (await r.json()).error : ''),
    askConfirm: async (m) => { asked.push(m); return confirms.length ? confirms.shift() : true; },
    fetch: async (u) => { calls.push(['GET', u]); return json(200, shares); },
    mutate: async (u) => { calls.push(['POST', u]); return grants.length ? grants.shift() : json(200, {}); },
    loadPerms() {},
    ...cur,
  };
  vm.runInNewContext(src + '\n' + shareWith + '\nthis.__t = { knowShareShow, knowShareWith, knowPick, shareWith };', ctx);
  return { ctx, els, calls, asked, said, t: ctx.__t };
}
const posts = (c) => c.filter((x) => x[0] === 'POST').map((x) => x[1]);
const deep = (e, f) => (f(e) ? e : e.kids.reduce((a, k) => a || deep(k, f), null));
const SHARES = { ships: [{ ship: '~bus', mode: 'read' }], groups: [{ name: 'crew', mode: 'edit' }], sensitive: 2 };

{ // a folder with sensitive memories: confirm, then grant with sens
  const b = boot({ shares: SHARES, grants: [] });
  await b.t.knowShareShow();
  check('know-shares is asked for the folder',
    b.calls[0][1] === '/apps/lattice/know-shares?key=%2Fa&dir=1', b.calls[0][1]);
  check('the mode buttons, address row and sensitive box are hidden',
    b.els.sharetop.hidden === true && b.els.senssec.hidden === true);
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('read');
  check('folder confirm copy', b.asked[0] === 'This folder has 2 sensitive memories. They will be shared too.', b.asked[0]);
  check('grant url', posts(b.calls)[0] === '/apps/lattice/share-file?kind=know&name=%2Fa&dir=1&ship=~nec&mode=read&sens=2', posts(b.calls)[0]);
  const grp = b.els.grouplist.kids.map((r) => r.kids[0].textContent + ':' + r.kids.filter((k) => k.className === 'on').map((k) => k.textContent));
  check('group rows show the held mode', JSON.stringify(grp) === '["crew:Edit"]', JSON.stringify(grp));
  const rows = b.els.knowhold.kids.map((r) => r.kids[0].textContent);
  check('holders listed', rows.includes('~bus'), JSON.stringify(rows));
}
{ // a 409 with a new count: confirm again, resend with it
  const b = boot({ shares: SHARES, grants: [json(409, { error: 'sens', sensitive: 3 })] });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('read');
  check('second confirm names the new count', b.asked.length === 2
    && b.asked[1] === 'This folder has 3 sensitive memories. They will be shared too.', JSON.stringify(b.asked));
  check('resend carries sens=3', posts(b.calls)[1].endsWith('&mode=read&sens=3'), posts(b.calls)[1]);
}
{ // a cancelled confirm grants nothing
  const b = boot({ shares: SHARES, grants: [], confirms: [false] });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('read');
  check('cancel grants nothing', posts(b.calls).length === 0);
}
{ // a second 409 shows the error and does not loop
  const e = { error: 'sensitive changed', sensitive: 3 };
  const b = boot({ shares: SHARES, grants: [json(409, e), json(409, e), json(409, e)] });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('read');
  check('one resend only', posts(b.calls).length === 2, String(posts(b.calls).length));
  check('the error is shown', b.said.some((s) => s[0].includes('sensitive changed') && s[1] === false), JSON.stringify(b.said));
}
{ // one sensitive memory in a folder, singular copy
  const b = boot({ shares: { ...SHARES, sensitive: 1 }, grants: [] });
  await b.t.knowShareShow();
  await b.t.knowPick('group', 'crew', 'read');
  check('singular folder copy', b.asked[0] === 'This folder has 1 sensitive memory. It will be shared too.', b.asked[0]);
  check('group grant url', posts(b.calls)[0] === '/apps/lattice/share-file?kind=know&name=%2Fa&dir=1&group=crew&mode=read&sens=1', posts(b.calls)[0]);
}
{ // a memory: its own copy, dir=0, a leading slash added
  const b = boot({ shares: { ships: [], groups: [], sensitive: 1 }, grants: [], cur: { knowFolder: null, current: 'x/y' } });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('edit');
  check('memory confirm copy', b.asked[0] === 'This memory is sensitive. Share it anyway?', b.asked[0]);
  check('memory grant url', posts(b.calls)[0] === '/apps/lattice/share-file?kind=know&name=%2Fx%2Fy&dir=0&ship=~nec&mode=edit&sens=1', posts(b.calls)[0]);
}
{ // no sensitive memories: no confirm, no sens. None removes the holder
  const b = boot({ shares: { ...SHARES, sensitive: 0 }, grants: [] });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('read');
  check('no confirm at zero', b.asked.length === 0);
  check('no sens at zero', posts(b.calls)[0] === '/apps/lattice/share-file?kind=know&name=%2Fa&dir=1&ship=~nec&mode=read', posts(b.calls)[0]);
  await b.t.knowPick('ship', '~bus', 'none');
  check('None unshares', posts(b.calls)[1] === '/apps/lattice/unshare-file?kind=know&name=%2Fa&dir=1&ship=~bus', posts(b.calls)[1]);
}

// ── Share… on a memory folder, from the tree menu ───────────────────────
// It must end in know mode with the share panel on /a (dir=1), and touch
// nothing a page folder owns: no selectFolder, no permSave, no curFolder, no
// folderCtx, no page ?into= address.
const pick = cut(L + '95-know.js', /async function pickKnowFolder\([\s\S]*?\n {2}\}/, 'pickKnowFolder');
// the real setOpen: what is open, set in one place (20-state.js)
const setOpen = cut(L + '20-state.js', /function setOpen\([\s\S]*?\n {2}\}/, 'setOpen');
async function folderShare(startMode) {
  const spy = { selectFolder: 0, permSave: 0, urls: [], shown: [], tags: null };
  const kupd = { textContent: 'updated yesterday' };
  const ctx = {
    renderKnowTags(t) { spy.tags = t; }, $: (id) => (id === 'kupd' ? kupd : null), kupd,
    mode: startMode, current: 'x', curFolder: null, knowFolder: null, folderCtx: '',
    dirty: true, autoTimer: 0, src: { value: 'body' }, api: '/apps/lattice',
    docTab: async () => true, guardDirty: async () => true,
    setMode(m) { ctx.mode = m; ctx.knowFolder = null; },
    openNext() {}, exitRev() {}, render() {}, prevBlank() {}, markCurrent() {},
    pname: { dispatchEvent() {} }, pkind: { options: [] }, Event: function () {},
    history: { replaceState: (a, b, u) => spy.urls.push(u) },
    tabFollow() {}, editLock() {}, grubPath: null,
    showShare() { spy.shown.push(ctx.__t.target()); },
    selectFolder() { spy.selectFolder++; }, pickFolder() { spy.selectFolder++; },
    permSave() { spy.permSave++; },
    st() {}, clearTimeout() {},
  };
  vm.runInNewContext(pick + '\n' + setOpen + '\n' + src + '\nthis.__t = { pickKnowFolder, target: knowTarget };', ctx);
  await ctx.__t.pickKnowFolder('a');
  return { ctx, spy };
}
for (const start of ['pages', 'know']) {
  const { ctx, spy } = await folderShare(start);
  check('from ' + start + ': ends in know mode', ctx.mode === 'know', ctx.mode);
  check('from ' + start + ': the share target is /a, dir=1',
    JSON.stringify(spy.shown) === '[{"key":"/a","dir":1}]', JSON.stringify(spy.shown));
  check('from ' + start + ': no page folder is selected or granted',
    spy.selectFolder === 0 && spy.permSave === 0 && ctx.curFolder === null && ctx.folderCtx === '');
  check('from ' + start + ': the address is not a page ?into= link',
    spy.urls.every((u) => !u.includes('into=')), JSON.stringify(spy.urls));
  // $('mv'), the tab path and the tab menu route on curFolder first, and it is null
  check('from ' + start + ': move has no page folder to route to', ctx.curFolder === null);
  check('from ' + start + ': the last memory\'s tags and date are cleared',
    JSON.stringify(spy.tags) === '[]' && ctx.kupd.textContent === '', JSON.stringify(spy.tags) + ' ' + ctx.kupd.textContent);
}
// the memory tab keeps its identity while a folder is the share target
const live = vm.runInNewContext('(' + cut(L + '21-tabs.js',
  /live: \(\) => \(!grubPath && mode === 'know'[^\n]*\n[^\n]*\n/, 'the know tab live').replace(/^live: /, '').replace(/,\s*$/, '') + ')',
  { grubPath: null, mode: 'know', knowFolder: 'a', current: 'x' });
check('a folder as share target is not a live memory document', live() === null);

// ── groups: a ship's own and nested ones are not group rows (PR 537) ────
{ // /share-groups names a ship auto-group's ship. know-shares lists it as
  // that ship's row, so a group row of it was a second, always-None one
  const b = boot({ shares: { ships: [{ ship: '~nec', mode: 'read' }], groups: [], sensitive: 0 }, grants: [],
    cur: { permGroups: [{ name: 'crew', ship: null }, { name: 'nec', ship: '~nec' },
      { name: 'a/b', ship: null }, { name: 'dev', ship: null }] } });
  await b.t.knowShareShow();
  const grp = b.els.grouplist.kids.map((r) => r.kids[0].textContent);
  check('group rows leave out a ship\'s own group and nested groups',
    JSON.stringify(grp) === '["crew","dev"]', JSON.stringify(grp));
}
{ // a failed first groups load: the groups that hold the memory, then the
  // error and a retry, as a page shows it
  let loads = 0;
  const b = boot({ shares: SHARES, grants: [],
    cur: { permsLoaded: false, permsErr: '500', loadPerms() { loads++; } } });
  await b.t.knowShareShow();
  const host = b.els.grouplist;
  const grp = host.kids.filter((r) => r.className === 'grow-row')
    .map((r) => r.kids[0].textContent + ':' + r.kids.filter((k) => k.className === 'on').map((k) => k.textContent));
  check('a failed groups load still lists the groups holding the memory',
    JSON.stringify(grp) === '["crew:Edit"]', JSON.stringify(grp));
  const last = host.kids[host.kids.length - 1];
  check('...and says it failed below them',
    !!last && last.textContent.startsWith('could not load groups (500)'), host.textContent);
  const retry = deep(host, (k) => k.id === 'button' && k.textContent === 'retry');
  if (retry) retry.onclick();
  check('...and its retry loads them again', !!retry && loads === 1, String(loads));
}

// ── the share row's ship field (PR 537) ─────────────────────────────────
{ // the know mode with nothing open: no request, and it asks for a memory
  const b = boot({ shares: SHARES, grants: [], cur: { knowFolder: null } });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.shareWith('read');
  check('sharing with nothing open in the know mode asks for a memory',
    JSON.stringify(b.said) === '[["open a memory first",false]]' && posts(b.calls).length === 0,
    JSON.stringify(b.said));
}
{ // a page shares as before
  const b = boot({ shares: SHARES, grants: [], cur: { mode: 'pages', knowFolder: null, current: 'p' } });
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.shareWith('edit');
  check('a page grant is unchanged',
    posts(b.calls)[0] === '/apps/lattice/share-file?name=p&ship=~nec&mode=edit', posts(b.calls)[0]);
  check('...and names who can now edit it',
    b.els.shres.textContent.startsWith('~nec can now edit p'), b.els.shres.textContent);
}

// ── the share panel follows what is on screen (PR 537 items 4 and 5) ────
// The real setOpen, flushNoAsk, showShare, the memory editor
// (pickKnowFolder to setMode), selectFolder, the memory move and the know
// tab's restore run together, so each road is the app's own.
const flush = cut(L + '20-state.js', /async function flushNoAsk\(\) \{[\s\S]*?\n {2}\}/, 'flushNoAsk');
const show = cut(L + '66-share.js', /function showShare\(m\) \{[\s\S]*?\n {2}\}/, 'showShare');
const know = cut(L + '95-know.js',
  /async function pickKnowFolder\([\s\S]*?\n {2}function setMode\(m\) \{[\s\S]*?\n {2}\}/, 'the memory editor');
const select = cut(L + '30-tree.js', /function selectFolder\(path\) \{[\s\S]*?\n {2}\}/, 'selectFolder');
const mv = cut(L + '77-history.js', /async function renameKnowTo\([\s\S]*?\$\('mv'\)\.onclick = async \(\) => \{[\s\S]*?\n {2}\};/, 'the move handler');
const restore = cut(L + '21-tabs.js',
  /restore: \(t, s\) => \{\n {8}if \(mode !== 'know'\) setMode\('know'\);[\s\S]*?\n {6}\},/, 'the know tab restore')
  .replace(/^restore: /, 'const knowRestore = ').replace(/,$/, ';');
function panel() {
  const els = {}, writes = [];
  const ctx = {
    mode: 'know', current: null, knowFolder: null, curFolder: null, curKind: null, curRev: null,
    deletedHere: null, grubPath: null, folderCtx: '', viewingRev: null, saving: false, dirty: false,
    autoTimer: 0, knowGen: 0, knowKeys: [], knowAt: 0, treeAt: 0, nodes: [], selfBase: '/b',
    api: '/apps/lattice', permsLoaded: true, permsErr: null, permGroups: [],
    $: (id) => (els[id] = els[id] || new El(id)),
    document: { createElement: (t) => new El(t), querySelectorAll: () => [] },
    Event: function () {}, history: { replaceState() {} },
    pname: { value: '', readOnly: false, dispatchEvent() {} }, pkind: { options: [] },
    src: { value: '', readOnly: false },
    ws: { classList: { toggle() {} } }, knowMeta: {}, ktagsEl: new El('ktags'), cerr: {}, cwurl: new El('cwurl'),
    fetch: async () => json(200, { ships: [], groups: [], sensitive: 0 }),
    mutate: async () => json(200, {}),
    shipWrite: async (u) => { writes.push(u); return { r: json(200, {}) }; },
    askDanger: async () => true, askName: async () => 'y', realName: (t) => ({ name: t }),
    docTab: async () => true, guardDirty: async () => true, validName: () => true,
    nameable: () => false, knowFresh: () => true, revFresh: () => true, knowEntry: () => null,
    autosaveOn: () => true, writerSync: () => true, waitSave: async () => {}, pageCount: () => 0,
    errText: async () => '', exitRev() { ctx.src.readOnly = false; },
  };
  for (const f of ['st', 'clearTimeout', 'tabFollow', 'editLock', 'exitGrub', 'openNext', 'render',
    'prevBlank', 'markCurrent', 'setCtlLabels', 'loadKnow', 'loadTree', 'sync', 'paintLocal',
    'resetPanels', 'drawersClose', 'queueSave', 'tabLanded', 'flushPending', 'renderKnowChips',
    'renderKnowTree', 'recentsDrop', 'paintShareCopy', 'paintVia', 'orreryShow', 'refreshSensitive',
    'loadPerms', 'permSave', 'tabsRemap', 'save', 'revealKnow']) ctx[f] = () => {};
  vm.runInNewContext([setOpen, flush, show, src, know, select, mv, restore].join('\n') +
    '\nthis.__t = { hold: () => knowHold, pickKnowFolder, applyKnow, saveKnow, deleteKnow,'
    + ' setMode, selectFolder, flushNoAsk, knowRestore };', ctx);
  // the share panel's memory target, a folder with a trailing slash
  const at = () => { const h = ctx.__t.hold(); return h ? h.t.key + (h.t.dir ? '/' : '') : null; };
  return { ctx, els, writes, at, t: ctx.__t };
}
{
  const b = panel();
  await b.t.pickKnowFolder('a');
  check('a picked memory folder locks the editor', b.ctx.src.readOnly === true, String(b.ctx.src.readOnly));
  b.t.applyKnow('x', { body: 'b' });
  check('...and opening a memory unlocks it', b.ctx.src.readOnly === false && b.ctx.knowFolder === null);
  await b.t.pickKnowFolder('a');
  // stands in for the New memory road, openIn to showTab, which clears
  // readOnly too (21-tabs.js). This harness has no tabs.
  b.t.setMode('know');
  check('...and so does a new memory', b.ctx.src.readOnly === false && b.ctx.knowFolder === null);
}
for (const [road, go] of [['Ctrl+S', (b) => b.t.saveKnow()], ['a flush on the way off', (b) => b.t.flushNoAsk()]]) {
  const b = panel();
  await b.t.pickKnowFolder('a');
  b.ctx.src.value = 'typed';
  b.ctx.dirty = true;
  await go(b);
  check(road + ' with a memory folder picked writes no memory', b.writes.length === 0, JSON.stringify(b.writes));
}
{
  const b = panel();
  await b.t.pickKnowFolder('a');
  b.t.selectFolder('p');
  check('a page folder picked in the know mode leaves it', b.ctx.mode === 'pages', b.ctx.mode);
  check('...with no memory target and the memory rows hidden',
    b.at() === null && b.ctx.knowFolder === null && b.els.knowhold.hidden === true,
    b.at() + ' ' + b.ctx.knowFolder + ' ' + b.els.knowhold.hidden);
}
{
  const b = panel();
  b.t.applyKnow('x', { body: 'b' });
  b.t.setMode('pages');
  check('the pages mode drops the memory target and hides its rows',
    b.at() === null && b.els.knowhold.hidden === true, b.at() + ' ' + b.els.knowhold.hidden);
}
{
  const b = panel();
  b.t.setMode('know');
  b.ctx.pname.value = 'n';
  b.ctx.src.value = 'body';
  await b.t.saveKnow(true);
  check('a new memory, once saved, is the share target', b.at() === '/n', b.at());
}
{
  const b = panel();
  b.t.applyKnow('x', { body: 'b' });
  await b.t.deleteKnow();
  check('a deleted memory is no longer the share target', b.at() === null, b.at());
}
{
  const b = panel();
  b.t.applyKnow('x', { body: 'b' });
  await b.els.mv.onclick();
  check('a moved memory is the share target by its new key', b.at() === '/y', b.at());
}
{
  const b = panel();
  await b.t.pickKnowFolder('a');
  b.t.knowRestore({ key: '' }, { shown: '', body: '' });
  check('a blank memory tab drops the picked folder as share target',
    b.ctx.knowFolder === null && b.at() === null, b.ctx.knowFolder + ' ' + b.at());
}

// granting spinner (.busy + disabled buttons) and Groundwire comet recipient normalization
{
  const comet = '~foppel-fitdyn-doznux-fithut--somdur-famdev-forpet-daplyd';
  const bareComet = comet.slice(1);
  let release = null;
  let busyWhilePending = false;
  let disabledWhilePending = false;
  let textWhilePending = '';
  const els = {};
  const calls = [];
  const ctx = {
    mode: 'pages', current: 'notes/doc', curFolder: null, knowFolder: null, api: '/apps/lattice',
    $: (id) => (els[id] = els[id] || new El(id)),
    document: { createElement: (t) => new El(t) },
    permsLoaded: true, permGroups: [], permsErr: null, selfBase: '/apps/lattice',
    nodes: [], st() {}, errText: async () => '', loadPerms() {},
    mutate: (u) => {
      calls.push(u);
      busyWhilePending = els.shres.classList.contains('busy');
      disabledWhilePending = els.shread.disabled === true && els.shedit.disabled === true;
      textWhilePending = els.shres.textContent;
      return new Promise((res) => { release = () => res(json(200, { ok: true, notified: true })); });
    },
    askConfirm: async () => true,
  };
  const { shareWith: runShare } = vm.runInNewContext(shareWith + '\n' + src + '\n({ shareWith });', ctx);
  ctx.$('shwith').value = '  ' + bareComet.toUpperCase() + '  ';
  const p = runShare('edit');
  check('granting sets .busy spinner class on #shres while in flight', busyWhilePending);
  check('granting sets textContent to granting… while in flight', textWhilePending === 'granting…', textWhilePending);
  check('granting disables read and edit buttons while in flight', disabledWhilePending);
  release();
  await p;
  check('granting clears .busy after response', !els.shres.classList.contains('busy'));
  check('granting re-enables read and edit buttons after response', !els.shread.disabled && !els.shedit.disabled);
  check('Groundwire comet name without ~ is normalized to ~comet in share-file URL',
    calls[0] === '/apps/lattice/share-file?name=notes%2Fdoc&ship=' + encodeURIComponent(comet) + '&mode=edit',
    calls[0]);
  check('result message names the normalized Groundwire comet',
    els.shres.textContent.startsWith(comet + ' can now edit notes/doc'), els.shres.textContent);
}

check.done();
