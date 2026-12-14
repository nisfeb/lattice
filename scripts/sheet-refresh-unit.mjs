#!/usr/bin/env node
//  sheet-refresh-unit.mjs: pure-node regression tests proving background
//  refreshes, preview repaints, boot reconciliation, SW checks, and autosave
//  never wipe out an active spreadsheet cell edit in ui-src/lattice/.
//
//  Usage: node scripts/sheet-refresh-unit.mjs
import { readFileSync } from 'fs';
import { dirname, join } from 'path';
import { fileURLToPath } from 'url';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const readUi = (f) => readFileSync(join(root, 'ui-src', 'lattice', f), 'utf8');

const pagesSrc = readUi('35-pages.js');
const previewSrc = readUi('60-preview.js');
const stateSrc = readUi('20-state.js');
const syncSrc = readUi('90-sync.js');
const bootSrc = readUi('99-boot.js');

//  extract a named function or const arrow block from a source file by brace matching
function extract(src, startRe) {
  const m = startRe.exec(src);
  if (!m) throw new Error('missing block: ' + startRe);
  const start = m.index;
  let i = src.indexOf('{', start);
  let depth = 0, str = '', esc = false;
  for (; i < src.length; i++) {
    const ch = src[i];
    if (str) {
      if (esc) { esc = false; continue; }
      if (ch === '\\') { esc = true; continue; }
      if (ch === str) str = '';
      continue;
    }
    if (ch === '/' && src[i + 1] === '/') { i = src.indexOf('\n', i); if (i < 0) break; continue; }
    if (ch === "'" || ch === '"' || ch === '`') { str = ch; continue; }
    if (ch === '{') depth++;
    else if (ch === '}') {
      depth--;
      if (depth === 0) {
        let end = i + 1;
        if (src[end] === ';') end++;
        return src.slice(start, end);
      }
    }
  }
  throw new Error('unterminated block: ' + startRe);
}

let bad = 0, n = 0;
const check = (what, ok, detail = '') => {
  n++;
  if (ok) { console.log('  ok   - ' + what); return; }
  bad++;
  console.error('  FAIL - ' + what + (detail ? ': ' + detail : ''));
};

//  1. openReadRun + reconcileFresh: painted spreadsheet with active cell edit
console.log('==> openReadRun and reconcileFresh');
{
  const fnOpen = extract(pagesSrc, /async function openReadRun\(/);
  const fnRec = extract(pagesSrc, /async function reconcileFresh\(/);
  const run = new Function('env', `
    let {
      current, mode, grubPath, curRev, curKind, dirty, openSeq, sensGen,
      src, status, wr, wrIsLive, shipText, freshPending, pageCache,
      ownSent, casHold, cfKept, pkind,
      applyPage, snapPage, linkOf, linkSeen, linkStale, linkCf,
      bodyRead, srcRead, cmtShow, offGet, render, refreshPreview,
      merge3, looseKind, paintCas, keepAside, keptName, addTreeNode,
      snapTree, renderTree, renderConfBadge, st, startable, tabStart,
      errText, isRev, history, location
    } = env;
    const wrLive = () => wrIsLive;
    ${fnOpen}
    ${fnRec}
    return {
      openReadRun,
      reconcileFresh,
      state: () => ({ curRev, dirty, body: src.value, ship: shipText.get('sheet'), fresh: freshPending.has('sheet') }),
    };
  `);

  const mkEnv = ({ editing, dirty = false, remoteBody = '<remote/>', remoteRev = 2 }) => {
    let applyCount = 0, renderCount = 0;
    const env = {
      current: 'sheet', mode: 'pages', grubPath: null, curRev: 1, curKind: 'fods',
      dirty, openSeq: 7, sensGen: 1,
      src: { value: '<local/>' }, status: { style: { color: '' } },
      wr: { editing: () => editing }, wrIsLive: true,
      shipText: new Map([['sheet', '<local/>']]),
      freshPending: new Map([['sheet', { body: '<local/>', at: Date.now() }]]),
      pageCache: new Map(), ownSent: new Set(), casHold: new Map(), cfKept: new Map(),
      pkind: { value: 'fods' },
      applyPage: () => { applyCount++; },
      snapPage: () => {},
      linkOf: () => null, linkSeen: () => {}, linkStale: new Set(), linkCf: new Set(),
      bodyRead: async () => null,
      srcRead: async () => ({ ok: true, status: 200, json: async () => ({ body: remoteBody, kind: 'fods', rev: remoteRev, comments: true }) }),
      cmtShow: () => {},
      offGet: async () => null,
      render: () => { renderCount++; },
      refreshPreview: () => {},
      merge3: () => null, looseKind: () => false,
      paintCas: () => {}, keepAside: async () => null, keptName: () => '',
      addTreeNode: () => {}, snapTree: () => {}, renderTree: () => {}, renderConfBadge: () => {},
      st: () => {}, startable: async () => false, tabStart: () => false,
      errText: async () => '', isRev: (r) => typeof r === 'number',
      history: { replaceState: () => {} }, location: { pathname: '/', search: '' },
    };
    const api = run(env);
    return { api, env, counts: () => ({ applyCount, renderCount }) };
  };

  //  Active cell edit + diverged background fetch: must not call applyPage or clobber src/curRev
  {
    const { api, counts } = mkEnv({ editing: true, remoteBody: '<remote/>', remoteRev: 2 });
    await api.openReadRun('sheet', 7, { body: '<local/>', kind: 'fods', rev: 1 }, true, () => {}, false, null);
    const st = api.state();
    check('openReadRun skips applyPage when user is typing in a cell', counts().applyCount === 1 && counts().renderCount === 0, JSON.stringify(counts()));
    check('openReadRun keeps local body and rev when diverged during cell edit', st.body === '<local/>' && st.curRev === 1, JSON.stringify(st));
  }

  //  Active cell edit + identical body: skips second applyPage but records rev safely
  {
    const { api, counts } = mkEnv({ editing: true, remoteBody: '<local/>', remoteRev: 5 });
    await api.openReadRun('sheet', 7, { body: '<local/>', kind: 'fods', rev: 1 }, true, () => {}, false, null);
    const st = api.state();
    check('openReadRun skips remount when body matches during cell edit', counts().applyCount === 1 && counts().renderCount === 0);
    check('openReadRun still records rev when body matches during cell edit', st.curRev === 5 && st.body === '<local/>', JSON.stringify(st));
  }

  //  Committed edit within 300ms flush debounce (dirty=true, src.value unchanged): must not clobber or advance curRev
  {
    const { api, counts } = mkEnv({ editing: false, dirty: true, remoteBody: '<remote/>', remoteRev: 3 });
    await api.openReadRun('sheet', 7, { body: '<local/>', kind: 'fods', rev: 1 }, true, () => {}, false, null);
    const st = api.state();
    check('openReadRun skips applyPage while committed cell edit awaits flush', counts().applyCount === 1 && counts().renderCount === 0);
    check('reconcileFresh does not advance curRev over an unflushed dirty edit', st.curRev === 1 && st.body === '<local/>', JSON.stringify(st));
  }

  //  Not editing and clean: normal upgrade calls applyPage twice (initial paint + upgrade)
  {
    const { api, counts } = mkEnv({ editing: false, dirty: false, remoteBody: '<remote/>', remoteRev: 2 });
    await api.openReadRun('sheet', 7, { body: '<local/>', kind: 'fods', rev: 1 }, true, () => {}, false, null);
    check('openReadRun still upgrades normally when idle and clean', counts().applyCount === 2, JSON.stringify(counts()));
  }
}

//  2. autosave: never force-closes active cell editor on timer, still flushes on hide
console.log('==> autosave');
{
  const fnAuto = extract(pagesSrc, /async function autosave\(/);
  let synced = 0, timers = [];
  const makeAutosave = (editing) => new Function('env', `
    let { grubPath, dirty, autoTimer, curFolder, viewingRev, wr, wrIsLive, writerSync, st, setTimeout, clearTimeout } = env;
    const wrLive = () => wrIsLive;
    ${fnAuto}
    return autosave;
  `)({
    grubPath: null, dirty: true, autoTimer: null, curFolder: null, viewingRev: null,
    wr: { editing: () => editing }, wrIsLive: true,
    writerSync: () => { synced++; return true; },
    st: () => {},
    setTimeout: (fn, ms) => { timers.push(ms); return timers.length; },
    clearTimeout: () => {},
  });

  await makeAutosave(true)(undefined);
  check('background autosave does not call writerSync while typing in a cell', synced === 0 && timers.length === 1 && timers[0] === 2000, `synced=${synced} timers=${JSON.stringify(timers)}`);

  synced = 0; timers = [];
  await makeAutosave(true)(true).catch(() => {});
  check('hiding autosave still calls writerSync on pagehide', synced === 1, `synced=${synced}`);
}

//  3. paintLocal: never force-closes active cell editor on preview repaint
console.log('==> paintLocal');
{
  const fnPaint = extract(previewSrc, /const paintLocal = \(\) => \{/);
  let synced = 0, rendered = '';
  const runPaint = (editing) => new Function('env', `
    const { CONTENT, document, previewHidden, scadOn, pkind, isRich, kindNow, wr, wrIsLive, writerSync, prevDoc, withPreviewScrollbars, richLib, src } = env;
    const wrLive = () => wrIsLive;
    ${fnPaint}
    paintLocal();
  `)({
    CONTENT: () => true, document: { hidden: false }, previewHidden: () => false, scadOn: () => false,
    pkind: { value: 'fods' }, isRich: (k) => k === 'fods', kindNow: () => 'fods',
    wr: { editing: () => editing, text: () => '<committed-model/>' }, wrIsLive: true,
    writerSync: () => { synced++; },
    prevDoc: (html) => { rendered = html; },
    withPreviewScrollbars: (s) => s,
    richLib: () => ({ show: (body) => 'HTML:' + body }),
    src: { value: '<src-buffer/>' },
  });

  runPaint(true);
  check('paintLocal skips writerSync during active cell edit and renders model text', synced === 0 && rendered === 'HTML:<committed-model/>', `synced=${synced} rendered=${rendered}`);

  synced = 0; rendered = '';
  runPaint(false);
  check('paintLocal still calls writerSync when no cell edit is open', synced === 1 && rendered === 'HTML:<src-buffer/>', `synced=${synced} rendered=${rendered}`);
}

//  4. window.__latUnsaved: reports unsaved without force-closing an active cell edit
console.log('==> __latUnsaved');
{
  const m = /window\.__latUnsaved\s*=\s*\(\)\s*=>[\s\S]*?skUnsaved\(\);/.exec(stateSrc);
  check('__latUnsaved definition found', !!m);
  let synced = 0;
  const evalUnsaved = (editing) => {
    const win = {};
    new Function('window', 'wrLive', 'wr', 'writerSync', 'dirty', 'allTabs', 'activeTab', 'skUnsaved', m[0])(
      win, () => true, { editing: () => editing }, () => { synced++; return true; }, false, () => [], null, () => false,
    );
    return win.__latUnsaved();
  };
  const active = evalUnsaved(true);
  check('__latUnsaved returns true during active cell edit without calling writerSync', active === true && synced === 0, `active=${active} synced=${synced}`);
  const idle = evalUnsaved(false);
  check('__latUnsaved still calls writerSync when not editing a cell', idle === false && synced === 1, `idle=${idle} synced=${synced}`);
}

//  5. refreshOpen: skips before and after fetch while actively typing in a cell
console.log('==> refreshOpen');
{
  const fnRef = extract(syncSrc, /async function refreshOpen\(/);
  let fetched = 0, rendered = 0, editing = true;
  const runRef = new Function('env', `
    let { current, curFolder, document, viewingRev, wr, wrIsLive, dirty, mode, casHold, src, offGet, api, fetch, isRev, baseFor, curRev, shipText, freshPending, pageCache, ownSent, render, sync, snapPage, showShare, cmtShow, refreshPreview, st } = env;
    const wrLive = () => wrIsLive;
    ${fnRef}
    return refreshOpen;
  `);

  //  Editing before fetch: does not even fetch
  let srcObj = { value: '<v1/>', scrollTop: 0 };
  const ref1 = runRef({
    current: 'sheet', curFolder: null, document: { hidden: false }, viewingRev: null,
    wr: { editing: () => editing }, wrIsLive: true, dirty: false, mode: 'pages',
    casHold: new Set(), src: srcObj, offGet: async () => null, api: '/api',
    fetch: async () => { fetched++; return { ok: true, status: 200, json: async () => ({ body: '<v2/>', kind: 'fods', rev: 2 }) }; },
    isRev: (r) => typeof r === 'number', baseFor: () => 1, curRev: 1,
    shipText: new Map(), freshPending: new Map(), pageCache: new Map(), ownSent: new Set(),
    render: () => { rendered++; }, sync: () => {}, snapPage: () => {}, showShare: () => {}, cmtShow: () => {}, refreshPreview: () => {}, st: () => {},
  });
  await ref1();
  check('refreshOpen returns before fetch while typing in a cell', fetched === 0 && srcObj.value === '<v1/>' && rendered === 0);

  //  Started editing while fetch was in flight: discards response without touching src.value
  editing = false; fetched = 0; rendered = 0; srcObj = { value: '<v1/>', scrollTop: 0 };
  const ref2 = runRef({
    current: 'sheet', curFolder: null, document: { hidden: false }, viewingRev: null,
    wr: { editing: () => editing }, wrIsLive: true, dirty: false, mode: 'pages',
    casHold: new Set(), src: srcObj, offGet: async () => null, api: '/api',
    fetch: async () => {
      fetched++;
      editing = true;
      return { ok: true, status: 200, json: async () => ({ body: '<v2/>', kind: 'fods', rev: 2 }) };
    },
    isRev: (r) => typeof r === 'number', baseFor: () => 1, curRev: 1,
    shipText: new Map(), freshPending: new Map(), pageCache: new Map(), ownSent: new Set(),
    render: () => { rendered++; }, sync: () => {}, snapPage: () => {}, showShare: () => {}, cmtShow: () => {}, refreshPreview: () => {}, st: () => {},
  });
  await ref2();
  check('refreshOpen discards in-flight response if user started typing in a cell', fetched === 1 && srcObj.value === '<v1/>' && rendered === 0);
}

//  6. boot touched guard checks wr.editing()
console.log('==> boot touched guard');
check('99-boot.js marks an active cell edit as touched', /const touched =[\s\S]*?wrLive\(\)\s*&&\s*wr\.editing\s*&&\s*wr\.editing\(\)/.test(bootSrc));

if (bad) { console.error(`\n${bad} of ${n} checks failed`); process.exit(1); }
console.log(`\nall ${n} checks passed`);
