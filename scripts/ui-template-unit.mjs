#!/usr/bin/env node
// Fast unit and component tests for template naming validation and site
// template post-creation UX (10-shell.js, 15-dialog.js, 30-tree.js,
// 45-templates.js, 60-preview.js).
//
// Usage: node scripts/ui-template-unit.mjs

import { makeCheck, cut } from './lib/check.mjs';

const check = makeCheck();

// ── 1. realName and wikiTarget (10-shell.js) ─────────────────────────────────
console.log('# realName and wikiTarget');
const nameHelpers = new Function(`
  ${cut('ui-src/lattice/10-shell.js', /const validName = [\s\S]*?const wikiTarget = [\s\S]*?\n {2}\};\n/, 'name helpers')}
  return { validName, slugSeg, realName, wikiTarget };
`)();

const { realName, wikiTarget } = nameHelpers;

check('realName accepts plain valid name', realName('site')?.name === 'site');
check('realName collapses double slash from editing middle segment',
  realName('inbox//site')?.name === 'inbox/site', JSON.stringify(realName('inbox//site')));
check('realName collapses slash-space-slash',
  realName('inbox/ /site')?.name === 'inbox/site', JSON.stringify(realName('inbox/ /site')));
check('realName strips leading slash-space-slash',
  realName('/ /site')?.name === 'site', JSON.stringify(realName('/ /site')));
check('realName strips trailing slash-space-slash',
  realName('site/ /')?.name === 'site', JSON.stringify(realName('site/ /')));
check('realName preserves display name across collapsed slashes',
  realName('inbox//My Site')?.name === 'inbox/my-site' && realName('inbox//My Site')?.dname === 'My Site',
  JSON.stringify(realName('inbox//My Site')));
check('realName preserves valid leading-dot segment beside display-name folder',
  realName('My Folder/.site')?.name === 'my-folder/.site',
  JSON.stringify(realName('My Folder/.site')));
check('realName returns null for empty, spaces, and slash-only inputs',
  ['', '   ', '/', '///', ' / / '].every((s) => realName(s) === null));
check('realName still rejects dot and dot-dot path traversal segments',
  realName('.') === null && realName('..') === null && realName('a/./b') === null && realName('a/../b') === null);
check('realName still rejects punctuation-only name', realName('!!!') === null);
check('wikiTarget still rejects empty segments in wikilinks',
  wikiTarget('a//b') === null && wikiTarget('a/ /b') === null);
check('wikiTarget accepts display-name wikilinks',
  wikiTarget('notes/My Page')?.name === 'notes/my-page');

// ── 2. askName and askNameKind (15-dialog.js) ────────────────────────────────
console.log('# askName and askNameKind');
function makeDialogHarness(answers) {
  const queue = [...answers];
  const calls = [];
  const sel = { hidden: true, value: '' };
  const opts = { hidden: true, textContent: '' };
  const kind = {
    hidden: true, value: 'md', disabled: false, textContent: '',
    appendChild() {},
  };
  const inp = {
    hidden: true, value: '', selStart: 0, selEnd: 0,
    focus() {},
    setSelectionRange(a, b) { this.selStart = a; this.selEnd = b; },
  };
  const srcKind = { value: 'md', options: [{ cloneNode: () => ({}) }] };
  const dlg = { hidden: true };
  const dlgMsg = { textContent: '' };
  const dlgOk = { textContent: '' };
  const $ = (id) => ({ dlg, dlgmsg: dlgMsg, dlginput: inp, dlgsel: sel, dlgopts: opts, dlgkind: kind, dlgok: dlgOk, pkind: srcKind }[id]);
  const dlgOpen = (msg, okLabel) => {
    dlgMsg.textContent = msg;
    dlgOk.textContent = okLabel || 'ok';
    calls.push({ msg, seed: inp.value, okLabel });
    return Promise.resolve(queue.length ? queue.shift() : null);
  };
  const code = `
    let dlg = $('dlg'), dlgMsg = $('dlgmsg'), dlgIn = $('dlginput'),
        dlgSel = $('dlgsel'), dlgOpts = $('dlgopts'), dlgKind = $('dlgkind');
    ${cut('ui-src/lattice/10-shell.js', /const validName = [\s\S]*?const wikiTarget = [\s\S]*?\n {2}\};\n/, 'name helpers')}
    ${cut('ui-src/lattice/15-dialog.js', /const ask = [\s\S]*?const askConfirm = /, 'ask/askNameKind/askName').replace(/\s*const askConfirm = $/, '')}
    return { ask, askName, askNameKind, NO_NAME };
  `;
  const api = new Function('$', 'dlgOpen', code)($, dlgOpen);
  return { ...api, calls, inp };
}

{
  // Clearing the input to empty, "/", or "/ /" must cancel cleanly without NO_NAME
  for (const cleared of ['', '   ', '/', ' / / ']) {
    const h = makeDialogHarness([cleared]);
    const res = await h.askName('name for the new site', 'site', 'create', true);
    check(`askName(${JSON.stringify(cleared)}) cancels without NO_NAME`,
      res === null && h.calls.length === 1 && !h.calls[0].msg.includes('nothing to go by'),
      JSON.stringify({ res, calls: h.calls }));
  }

  // Editing with stray slashes succeeds on the first try without NO_NAME
  for (const [typed, want] of [['inbox//my-site', 'inbox/my-site'], ['/ /My Site/ /', 'My Site'], ['a/ /b', 'a/b']]) {
    const h = makeDialogHarness([typed]);
    const res = await h.askName('name for the new site', 'inbox/site', 'create', true);
    check(`askName(${JSON.stringify(typed)}) normalizes to ${JSON.stringify(want)}`,
      res === want && h.calls.length === 1, JSON.stringify({ res, calls: h.calls }));
  }

  // selectLeaf selects only the leaf after '/'
  {
    const h = makeDialogHarness(['notes/my-site']);
    await h.askName('name for the new site', 'notes/site', 'create', true);
    check('askName with selectLeaf=true selects only the leaf segment',
      h.inp.selStart === 6 && h.inp.selEnd === 10,
      JSON.stringify({ start: h.inp.selStart, end: h.inp.selEnd }));
  }

  // Truly invalid name shows NO_NAME once, then accepts a valid retry
  {
    const h = makeDialogHarness(['!!!', 'my-site']);
    const res = await h.askName('name for the new site', 'site', 'create', true);
    check('askName retries after punctuation-only input and succeeds on valid retry',
      res === 'my-site' && h.calls.length === 2 && h.calls[1].msg.includes(h.NO_NAME),
      JSON.stringify({ res, calls: h.calls }));
  }

  // askNameKind treats "/ /" as empty rather than NO_NAME
  {
    const h = makeDialogHarness([' / / ']);
    const res = await h.askNameKind('page name', 'notes/', 'create', 'md', false, true);
    check('askNameKind(optional=true) treats "/ /" as empty name without NO_NAME',
      res && res.name === '' && h.calls.length === 1, JSON.stringify({ res, calls: h.calls }));
  }
}

// ── 3. Template creation, revealFolder, #tmplbar, and preview bridge ─────────
console.log('# template post-creation UX and site guide bar');

function makeEl(tag) {
  const el = {
    tagName: tag.toUpperCase(),
    id: '',
    className: '',
    hidden: false,
    disabled: false,
    title: '',
    href: '',
    target: '',
    rel: '',
    children: [],
    attrs: {},
    listeners: {},
    parentNode: null,
    get isConnected() { return !!this.parentNode; },
    _text: '',
    get textContent() {
      return this._text + this.children.map((c) => (typeof c === 'string' ? c : c.textContent)).join('');
    },
    set textContent(v) {
      this._text = String(v);
      this.children = [];
    },
    setAttribute(k, v) { this.attrs[k] = String(v); },
    getAttribute(k) { return this.attrs[k]; },
    addEventListener(ev, fn) { (this.listeners[ev] = this.listeners[ev] || []).push(fn); },
    dispatch(ev) { for (const fn of this.listeners[ev] || []) fn(); },
    append(...items) {
      for (const it of items) {
        if (typeof it === 'object' && it) it.parentNode = this;
        this.children.push(it);
      }
    },
    before(node) {
      node.parentNode = this.parentNode || { tagName: 'DIV' };
      this._before = node;
    },
    onclick: null,
    click() { if (!this.disabled && this.onclick) return this.onclick(); },
    scrollIntoViewCalls: 0,
    scrollIntoView() { this.scrollIntoViewCalls++; },
  };
  return el;
}

{
  const docarea = makeEl('div');
  docarea.id = 'docarea';
  docarea.parentNode = makeEl('div');
  const pname = makeEl('input');
  const newtmpl = makeEl('button');
  const newfile = makeEl('button');
  const newfolder = makeEl('button');
  const saveBtn = makeEl('button');
  const srcEl = makeEl('textarea');
  const byId = { docarea, newtmpl, newfile, newfolder, save: saveBtn };

  const events = [];
  let coll = ['projects', 'projects/my-site'];
  let nodes = [];
  let current = null;
  let curFolder = null;
  let folderCtx = 'inbox';
  let mode = 'pages';
  let grubPath = null;
  let activeTab = { read: false };
  let rowByPath = new Map();
  let askQueue = [];
  let mutateCalls = [];
  let mutateHandler = async () => ({ ok: true, status: 200 });
  let askPublishAns = true;
  let copied = [];
  let previewUrls = [];

  const paneColl = {
    get: () => [...coll],
    set: (v) => { coll = [...v]; },
  };

  const sandboxDocument = {
    createElement: (tag) => makeEl(tag),
  };

  const revealSrc = cut('ui-src/lattice/30-tree.js', /function revealFolder\(path\) \{[\s\S]*?\n {2}\}/, 'revealFolder');
  const pickSrc = cut('ui-src/lattice/30-tree.js', /async function pickFolder\([\s\S]*?\n {2}\}/, 'pickFolder');
  const tmplSrc = cut('ui-src/lattice/45-templates.js', /let tmplBanner = null;[\s\S]*?^\s{2}\}\n {2}\$\('newtmpl'\)/m, 'tmplBar + newFromTemplate')
    .replace(/\n {2}\$\('newtmpl'\)$/, '');

  const env = new Function(
    'document', '$', 'pname', 'api', 'paneColl', 'isMobile', 'paneTab', 'paneOpen',
    'renderTree', 'rowByPath', 'docTab', 'guardDirty', 'selectFolder', 'setRead',
    'refreshPreview', 'busyFetch', 'askChoice', 'askName', 'mutate', 'errText',
    'loadTree', 'openIn', 'st', 'stWork', 'treeShare', 'askPublish', 'displayPath',
    'cwUrl', 'copyLink', 'showShare', 'NO_NAME', 'getState', 'setState',
    `
    ${cut('ui-src/lattice/10-shell.js', /const validName = [\s\S]*?const wikiTarget = [\s\S]*?\n {2}\};\n/, 'name helpers')}
    let dirty = false, autoTimer = 0;
    let nodes = [], current = null, curFolder = null, folderCtx = '', mode = 'pages', grubPath = null, activeTab = { read: false };
    const syncIn = () => { ({ nodes, current, curFolder, folderCtx, mode, grubPath, activeTab } = getState()); };
    const _loadTree = async () => { await loadTree(); syncIn(); };
    const _openIn = async (k, p) => { await openIn(k, p); syncIn(); };
    const _selectFolder = (p) => { selectFolder(p); syncIn(); };
    const _setRead = (on) => { setRead(on); syncIn(); };
    ${revealSrc}
    ${pickSrc.replace('selectFolder(path)', '_selectFolder(path)').replace('setRead(true)', '_setRead(true)')}
    ${tmplSrc
      .replaceAll('await loadTree()', 'await _loadTree()')
      .replaceAll("await openIn('page',", "await _openIn('page',")
      .replaceAll('setRead(', '_setRead(')
      .replace('async function newFromTemplate() {', 'async function newFromTemplate() { syncIn();')}
    return {
      newFromTemplate, revealFolder, pickFolder, tmplPaint, tmplBar,
      sync: () => { syncIn(); tmplPaint(); },
    };
    `
  )(
    sandboxDocument,
    (id) => byId[id] || null,
    pname,
    '/apps/lattice',
    paneColl,
    () => false,
    (side, tab) => events.push(['paneTab', side, tab]),
    (side, open) => events.push(['paneOpen', side, open]),
    () => events.push(['renderTree']),
    rowByPath,
    async () => true,
    async () => true,
    (p) => {
      curFolder = p;
      current = null;
      events.push(['selectFolder', p]);
      pname.dispatch('input');
    },
    (on) => {
      activeTab = { read: !!on };
      events.push(['setRead', !!on]);
    },
    () => {
      if (curFolder && nodes.some((n) => n.page && n.path === curFolder + '/index')) {
        previewUrls.push('/apps/lattice/f/' + curFolder + '/index?preview=1');
      }
      events.push(['refreshPreview']);
    },
    async () => ({ ok: true, json: async () => ({ templates: ['guestbook', 'site', 'where'] }) }),
    async () => 'site',
    async (msg, seed, okLabel, selectLeaf) => {
      events.push(['askName', msg, seed, okLabel, selectLeaf]);
      return askQueue.shift() ?? null;
    },
    async (url) => {
      mutateCalls.push(url);
      return mutateHandler(url);
    },
    async (r) => (r ? ' ' + r.status : ''),
    async () => {
      nodes = [
        { page: false, path: 'projects' },
        { page: false, path: 'projects/my-site', dname: 'My Site' },
        { page: true, path: 'projects/my-site/about', kind: 'md', share: 'private' },
        { page: true, path: 'projects/my-site/index', kind: 'index', share: 'private' },
        { page: true, path: 'projects/my-site/theme', kind: 'css', share: 'private' },
        { page: true, path: 'projects/my-site/welcome', kind: 'md', share: 'private' },
      ];
      rowByPath.set('projects/my-site', makeEl('div'));
    },
    async (kind, path) => {
      curFolder = null;
      current = path;
      events.push(['openIn', kind, path]);
      pname.dispatch('input');
    },
    (m, ok = true) => events.push(['st', m, ok]),
    (m) => events.push(['stWork', m]),
    (path) => {
      const f = nodes.find((n) => !n.page && n.path === path);
      return (f && f.dshare) || 'private';
    },
    async () => { events.push(['askPublish']); return askPublishAns; },
    (p) => (p === 'projects/my-site' ? 'projects/My Site' : p),
    (t) => 'https://ship.example/apps/lattice/c/' + t,
    async (u) => { copied.push(u); return true; },
    (m) => events.push(['showShare', m]),
    'that name has nothing to go by: use at least one letter or digit.',
    () => ({ nodes, current, curFolder, folderCtx, mode, grubPath, activeTab }),
    (s) => { ({ nodes, current, curFolder, folderCtx, mode, grubPath, activeTab } = s); },
  );

  // Test 3a: folderCtx === 'inbox' does NOT trap the seed inside inbox/,
  // selectLeaf=true is passed, 409 conflict re-prompts with error + typed name,
  // and creation expands folder, opens index in Read mode, and shows guide bar.
  let attempt = 0;
  mutateHandler = async (url) => {
    if (url.includes('/template-new') && attempt++ === 0) return { ok: false, status: 409 };
    return { ok: true, status: 200 };
  };
  askQueue = ['taken-site', 'projects/My Site'];
  await env.newFromTemplate();

  const askCalls = events.filter((e) => e[0] === 'askName');
  check('newFromTemplate does not seed inside inbox/',
    askCalls[0][2] === 'site' && askCalls[0][4] === true, JSON.stringify(askCalls[0]));
  check('409 conflict re-prompts with reason in dialog and keeps typed seed',
    askCalls.length === 2 && askCalls[1][1].includes('exists') && askCalls[1][2] === 'taken-site',
    JSON.stringify(askCalls[1]));
  check('revealFolder uncollapses ancestor and created folder in paneColl',
    coll.length === 0, JSON.stringify(coll));
  check('revealFolder brings Files pane forward on desktop',
    events.some((e) => e[0] === 'paneTab' && e[1] === 'l' && e[2] === 'files')
      && events.some((e) => e[0] === 'paneOpen' && e[1] === 'l' && e[2] === true));
  check('revealFolder scrolls the created folder row into view',
    rowByPath.get('projects/my-site').scrollIntoViewCalls === 1);
  check('multi-page site template opens index in Read mode immediately',
    current === 'projects/my-site/index' && activeTab.read === true);
  check('post-creation guide bar is visible and lists folder and pages',
    !env.tmplBar.hidden
      && env.tmplBar.textContent.includes('projects/My Site/')
      && env.tmplBar.textContent.includes('4 pages')
      && env.tmplBar.textContent.includes('welcome'),
    env.tmplBar.textContent);

  const btnByLabel = (lbl) => env.tmplBar.children.find((c) => c && c.tagName === 'BUTTON' && c.textContent === lbl);
  check('guide bar offers Edit welcome, Publish to web, and Folder sharing',
    !!btnByLabel('Edit welcome') && !!btnByLabel('Publish to web') && !!btnByLabel('Folder sharing'));

  // Test 3b: Edit welcome jumps to welcome in Edit mode and shows Preview site button
  await btnByLabel('Edit welcome').click();
  env.sync();
  check('Edit welcome opens welcome page in Edit mode',
    current === 'projects/my-site/welcome' && activeTab.read === false);
  check('guide bar stays visible inside folder and offers Preview site',
    !env.tmplBar.hidden && !!btnByLabel('Preview site'));

  // Test 3c: Preview site returns to index in Read mode
  await btnByLabel('Preview site').click();
  env.sync();
  check('Preview site returns to site index in Read mode',
    current === 'projects/my-site/index' && activeTab.read === true);

  // Test 3d: Publish to web confirms (even when widening from Urbit shared),
  // calls page-share-dir clearweb, and updates banner with link
  const setFolderShare = (m) => {
    const f = nodes.find((n) => !n.page && n.path === 'projects/my-site');
    if (f) f.dshare = m;
  };
  setFolderShare('shared');
  env.sync();
  mutateHandler = async (url) => {
    if (url.includes('/page-share-dir')) setFolderShare('clearweb');
    return { ok: true, status: 200 };
  };
  const pubBtn = btnByLabel('Publish to web');
  const callsBefore = mutateCalls.length;
  const askBefore = events.filter((e) => e[0] === 'askPublish').length;
  await pubBtn.click();
  const shareCall = mutateCalls.slice(callsBefore).find((u) => u.includes('/page-share-dir'));
  check('Publish to web calls page-share-dir with mode=clearweb',
    !!shareCall && shareCall.includes('name=projects%2Fmy-site') && shareCall.includes('mode=clearweb'),
    String(shareCall));
  check('Publish to web asks confirmation when widening from shared to clearweb',
    events.filter((e) => e[0] === 'askPublish').length === askBefore + 1);
  // Simulate server returning dshare=clearweb in tree after publish
  setFolderShare('clearweb');
  env.sync();
  check('after publishing, guide bar shows public link and Copy web link button',
    env.tmplBar.textContent.includes('/c/projects/my-site/') && !!btnByLabel('Copy web link'),
    env.tmplBar.textContent);
  await btnByLabel('Copy web link').click();
  check('Copy web link copies the clearweb folder URL',
    copied[0] === 'https://ship.example/apps/lattice/c/projects/my-site/', JSON.stringify(copied));

  // Test 3e: Normal pickFolder preserves Edit mode; Folder sharing passes preview:true
  activeTab = { read: false };
  await env.pickFolder('projects/my-site');
  check('plain pickFolder does not force Edit mode into Read mode', activeTab.read === false);
  await btnByLabel('Folder sharing').click();
  check('Folder sharing selects the folder, previews index, and opens the right Page panel',
    curFolder === 'projects/my-site' && activeTab.read === true
      && events.some((e) => e[0] === 'paneTab' && e[1] === 'r' && e[2] === 'page')
      && events.some((e) => e[0] === 'paneOpen' && e[1] === 'r' && e[2] === true));

  // Test 3f: Navigating away hides the bar without losing it on transient switches;
  // deleting/renaming the folder or clicking Dismiss clears it permanently
  curFolder = null;
  current = 'other/note';
  env.sync();
  check('navigating to another page hides the template guide bar', env.tmplBar.hidden === true);
  current = 'projects/my-site/index';
  env.sync();
  check('returning to the created folder shows the guide bar again', env.tmplBar.hidden === false);
  const savedNodes = [...nodes];
  nodes = [{ page: true, path: 'projects/renamed/index', kind: 'index' }];
  env.sync();
  check('renaming or deleting the folder clears the guide bar permanently', env.tmplBar.hidden === true);
  nodes = savedNodes;
  env.sync();
  check('re-syncing after folder removal keeps the guide bar hidden', env.tmplBar.hidden === true);
}

// ── 4. Preview link bridge (60-preview.js) ───────────────────────────────────
console.log('# preview latOpenPage link bridge');
{
  const opened = [];
  const prevWin = {};
  let handler = null;
  let state = { grubPath: null, mode: 'pages', current: 'my-site/index', curFolder: null, curKind: 'index', linked: false };
  const nodes = [
    { page: true, path: 'my-site/welcome' },
    { page: true, path: 'my-site/index' },
  ];
  const msgSrc = cut('ui-src/lattice/60-preview.js', /window\.addEventListener\('message', \(e\) => \{\n {4}if \(!prev \|\| e\.source !== prev\.contentWindow\)[\s\S]*?\n {2}\}\);/, 'preview message handler');
  new Function(
    'window', 'prev', 'nodes', 'outShow', 'taskFlip', 'openIn', 'linkOf', 'getState',
    `
    ${cut('ui-src/lattice/10-shell.js', /const validName = [\s\S]*?const wikiTarget = [\s\S]*?\n {2}\};\n/, 'name helpers')}
    let grubPath, mode, current, curFolder, curKind;
    const sync = () => { ({ grubPath, mode, current, curFolder, curKind } = getState()); };
    const _add = window.addEventListener;
    window.addEventListener = (ev, fn) => _add(ev, (e) => { sync(); fn(e); });
    ${msgSrc}
    `
  )(
    { addEventListener: (_ev, fn) => { handler = fn; } },
    { contentWindow: prevWin, parentNode: null },
    nodes,
    () => {},
    () => {},
    (k, p) => opened.push([k, p]),
    () => (state.linked ? { host: '~nec', path: '/x' } : null),
    () => state,
  );

  // Allowed on own folder-index preview
  handler({ source: prevWin, data: { latOpenPage: 'my-site/welcome' } });
  handler({ source: prevWin, data: { latOpenPage: 'my-site/' } });
  // Ignored on unknown, invalid, or foreign source
  handler({ source: prevWin, data: { latOpenPage: 'does-not-exist' } });
  handler({ source: prevWin, data: { latOpenPage: '../etc/passwd' } });
  handler({ source: {}, data: { latOpenPage: 'my-site/welcome' } });
  // Ignored on non-index HTML pages (prevents peer-written HTML from steering tabs)
  state = { grubPath: null, mode: 'pages', current: 'shared-html', curFolder: null, curKind: 'html', linked: false };
  handler({ source: prevWin, data: { latOpenPage: 'my-site/welcome' } });
  // Ignored on linked foreign pages
  state = { grubPath: null, mode: 'pages', current: 'my-site/index', curFolder: null, curKind: 'index', linked: true };
  handler({ source: prevWin, data: { latOpenPage: 'my-site/welcome' } });
  // Allowed on folder preview (curFolder with !current)
  state = { grubPath: null, mode: 'pages', current: null, curFolder: 'my-site', curKind: null, linked: false };
  handler({ source: prevWin, data: { latOpenPage: 'my-site/welcome' } });

  check('latOpenPage opens existing page and folder index only on own index/folder previews',
    JSON.stringify(opened) === JSON.stringify([
      ['page', 'my-site/welcome'],
      ['page', 'my-site/index'],
      ['page', 'my-site/welcome'],
    ]),
    JSON.stringify(opened));
}

check.done();
