#!/usr/bin/env node
//  ui-shared-rich-unit.mjs: fast pure-Node unit tests verifying that shared
//  files opened in grub mode (40-grub.js) mount the appropriate rich editor
//  UI (LatWriter for fodt, LatSheet for fods, LatMap for geojson, LatScad
//  for scad), flush via writerSync on saveGrub, isolate remote maps/scad
//  from local ship pages, and render Read previews once loaded.
//
//  Usage: node scripts/ui-shared-rich-unit.mjs
import { readFileSync } from 'fs';
import { dirname, join } from 'path';
import { fileURLToPath } from 'url';
import vm from 'vm';
import { makeCheck } from './lib/check.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const check = makeCheck();
const readSrc = (rel) => readFileSync(join(root, rel), 'utf8');

const writerSrc = readSrc('ui-src/lattice/26-writer.js');
const scadSrc = readSrc('ui-src/lattice/26-scad.js');
const grubSrc = readSrc('ui-src/lattice/40-grub.js');
const scadShellSrc = readSrc('ui-src/scad/shell.js');

const BLANK_FODT = readSrc('ui-src/writer/blank.fodt');
const BLANK_FODS = readSrc('ui-src/sheet/blank.fods');
const BLANK_MAP = '{"type":"FeatureCollection","lattice":{},"features":[]}';
const BLANK_SCAD = 'cube([10, 10, 10]);\n';

function mkEl(tag) {
  const el = {
    tagName: tag.toUpperCase(),
    children: [],
    parentNode: null,
    hidden: false,
    readOnly: false,
    value: '',
    textContent: '',
    style: {},
    className: '',
    srcdoc: '',
    options: [],
    listeners: new Map(),
    get firstChild() { return el.children[0] || null; },
    get lastChild() { return el.children[el.children.length - 1] || null; },
    append(...xs) {
      for (const x of xs) {
        if (x && typeof x === 'object') x.parentNode = el;
        el.children.push(x);
      }
    },
    before(x) {
      if (el.parentNode) el.parentNode.append(x);
    },
    replaceChildren(...xs) {
      el.children = [];
      el.append(...xs);
    },
    addEventListener(k, fn) {
      if (!el.listeners.has(k)) el.listeners.set(k, []);
      el.listeners.get(k).push(fn);
    },
    dispatchEvent(ev) {
      for (const fn of el.listeners.get(ev.type) || []) fn(ev);
    },
    focus() {},
    blur() {},
    setSelectionRange() {},
    remove() {},
  };
  return el;
}

const flushMicrotasks = () => new Promise((r) => setTimeout(r, 0));

async function makeHarness() {
  const wrap = mkEl('div');
  const docarea = mkEl('div');
  wrap.append(docarea);
  const edwrap = mkEl('div');
  const src = mkEl('textarea');
  const hl = mkEl('pre');
  edwrap.append(src, hl);
  const pname = mkEl('input');
  const pkind = mkEl('select');
  pkind.options = ['md', 'gmi', 'html', 'text', 'js', 'css', 'hoon', 'tex', 'fodt', 'fods', 'geojson', 'scad']
    .map((v) => ({ value: v }));
  pkind.value = 'md';
  const wrload = {
    content: {
      cloneNode() {
        const frag = mkEl('div');
        frag.append(mkEl('div'), mkEl('iframe'));
        return frag;
      },
    },
  };
  const els = { docarea, wrload };

  const mounts = [];
  const sentSaves = [];
  const browseResponses = new Map();
  let syncReturn = true;
  let syncMutateTo = null;
  let scadFollowOpts = null;
  let previewCount = 0;

  function makeRichLib(kind) {
    return {
      blank: kind === 'fodt' ? BLANK_FODT : kind === 'fods' ? BLANK_FODS : BLANK_MAP,
      show: (body) => `<div data-preview="${kind}">${body.slice(0, 16)}</div>`,
      mount(host, opts) {
        const rec = { kind, host, opts, destroyed: false, synced: 0, editable: opts.editable, baseText: opts.text };
        mounts.push(rec);
        return {
          base: () => rec.baseText,
          setEditable: (ed) => { rec.editable = ed; },
          sync: () => {
            rec.synced++;
            if (!syncReturn) return false;
            if (syncMutateTo !== null) {
              opts.onText(syncMutateTo);
              rec.baseText = syncMutateTo;
              syncMutateTo = null;
            }
            return true;
          },
          destroy: () => { rec.destroyed = true; },
        };
      },
    };
  }

  const win = {
    LatWriter: makeRichLib('fodt'),
    LatSheet: makeRichLib('fods'),
    LatMap: makeRichLib('geojson'),
    LatScad: {
      blank: BLANK_SCAD,
      shell(h) {
        scadFollowOpts = h;
        return {
          follow: () => { h.setLive(true); },
          off: () => { h.setLive(false); },
          retheme: () => {},
        };
      },
    },
  };

  const statuses = [];
  let seq = 0;
  let current = null;
  let curKind = 'md';
  let curFolder = null;
  let mode = 'pages';
  let dirty = false;
  let everTyped = false;
  let saving = false;
  let viewingRev = null;
  let activeTab = { id: 't1', read: false };
  let autoTimer = null;

  const sandbox = {
    window: win,
    document: {
      createElement: mkEl,
      head: mkEl('head'),
      activeElement: null,
      execCommand: () => false,
    },
    Event: class { constructor(type) { this.type = type; } },
    addEventListener: () => {},
    queueMicrotask,
    setTimeout,
    clearTimeout,
    localStorage: {},
    fetch: async (url) => {
      if (url.includes('/tile-status')) {
        return { ok: true, json: async () => ({ token: false, max: 17, styles: [] }) };
      }
      return { ok: false, status: 404, json: async () => ({}) };
    },
    api: '/apps/lattice',
    WRITER_H: 'w1',
    SHEET_H: 's1',
    MAP_H: 'm1',
    SCAD_H: 'c1',
    $: (id) => els[id],
    src, hl, pname, pkind,
    nodes: [],
    pageCache: new Map(),
    keptKnown: new Map(),
    openSeq: 0,
    openNext: () => ++sandbox.openSeq,
    get current() { return current; },
    set current(v) { current = v; },
    get curKind() { return curKind; },
    set curKind(v) { curKind = v; },
    get curFolder() { return curFolder; },
    set curFolder(v) { curFolder = v; },
    get mode() { return mode; },
    set mode(v) { mode = v; },
    get dirty() { return dirty; },
    set dirty(v) { dirty = v; },
    get everTyped() { return everTyped; },
    set everTyped(v) { everTyped = v; },
    get saving() { return saving; },
    set saving(v) { saving = v; },
    get viewingRev() { return viewingRev; },
    set viewingRev(v) { viewingRev = v; },
    get activeTab() { return activeTab; },
    set activeTab(v) { activeTab = v; },
    get autoTimer() { return autoTimer; },
    set autoTimer(v) { autoTimer = v; },
    bodyRead: async () => ({ kind: 'geojson', body: '{"type":"FeatureCollection","features":[{"type":"Feature"}]}' }),
    openPage: () => {},
    mdToHtml: (t) => t,
    latOpenSettings: () => {},
    rpSoon: () => {},
    isMobile: () => false,
    errText: async () => '',
    mutate: async () => ({ ok: true }),
    addTreeNode: () => {},
    snapTree: () => {},
    renderTree: () => {},
    setRead: () => {},
    edited: () => { dirty = true; everTyped = true; },
    flushFresh: () => {},
    st: (msg, ok = true) => statuses.push({ msg, ok }),
    stWork: (msg) => statuses.push({ msg, ok: true }),
    prevBlank: () => {},
    refreshPreview: () => { previewCount++; },
    setOpen: (name, opts) => { current = name; pname.value = (opts && opts.shown) || ''; },
    extKind: () => '',
    knowOf: () => null,
    sharedName: (p) => {
      const m = /\/page\/(.+)\/code$/.exec(p);
      return m ? m[1] : p;
    },
    tabsRemapGrub: () => {},
    remapMovedPath: () => null,
    queueSave: () => {},
    flushPending: () => {},
    shipGone: () => false,
    tabLanded: () => {},
    bustPages: () => {},
    busyFetch: async (url) => {
      const hit = browseResponses.get(url);
      if (!hit) return { ok: false, status: 404 };
      return typeof hit === 'function' ? hit() : { ok: true, json: async () => hit };
    },
    tfetch: async (url, init) => {
      sentSaves.push({ url, body: init && init.body });
      const payload = { ok: true, outcome: 'landed', rev: 9 };
      return {
        ok: true,
        status: 200,
        clone: () => ({ json: async () => payload }),
        json: async () => payload,
      };
    },
  };
  sandbox.render = () => {
    sandbox.writerFollow();
    sandbox.scadFollow();
  };

  vm.createContext(sandbox);
  vm.runInContext(
    `${writerSrc}\n${scadSrc}\n${grubSrc}\n`
      + `Object.assign(globalThis, { richHere, scadHere, wrKey, writerFollow, writerSource, writerSourceOn, writerSync, openGrub, saveGrub, exitGrub, enterGrub, scadFollow, getGrubLoading: () => grubLoading, mapLayer });`,
    sandbox
  );

  return {
    sandbox, src, hl, pkind, mounts, sentSaves, browseResponses, statuses,
    setSyncReturn: (v) => { syncReturn = v; },
    setSyncMutate: (v) => { syncMutateTo = v; },
    getScadOpts: () => scadFollowOpts,
    getPreviewCount: () => previewCount,
  };
}

// 1. Shared FODT opens in LatWriter (not raw textarea), with editable=true and proper name
{
  const h = await makeHarness();
  const path = '/apps/shell/desks/lattice.desk/desk/data/lattice.lattice_app/page/docs/memo/code';
  const url = '/apps/lattice/browse-file?ship=~nec&path=' + encodeURIComponent(path);
  let resolveFetch;
  h.browseResponses.set(url, () => new Promise((r) => { resolveFetch = r; }));

  // Start with a local fodt page open, then begin opening the shared fodt:
  // while loading, richHere() must stay '' so LatWriter is not mounted on ''.
  h.pkind.value = 'fodt';
  const openP = h.sandbox.openGrub(path, '~nec');
  await flushMicrotasks();
  check('grubLoading stays true while remote browse-file is in flight', h.sandbox.getGrubLoading() === true);
  check('richHere() returns empty string while grub is loading', h.sandbox.richHere() === '');
  check('LatWriter does not mount on temporary empty buffer while loading', h.mounts.length === 0);

  resolveFetch({ ok: true, json: async () => ({ body: BLANK_FODT, mark: 'page', builder: 'fodt', editable: true, rev: 8 }) });
  await openP;
  await flushMicrotasks();

  check('richHere() returns fodt for loaded shared Writer file', h.sandbox.richHere() === 'fodt');
  check('LatWriter mounts for shared FODT file', h.mounts.length === 1 && h.mounts[0].kind === 'fodt');
  check('shared FODT mounts editable with shared document name',
    h.mounts[0].editable === true && h.mounts[0].opts.name === 'docs/memo');
  check('raw textarea is hidden behind LatWriter', h.src.style.visibility === 'hidden');
  check('wrKey() scopes to ship:path for shared grub', h.sandbox.wrKey() === '~nec:' + path);

  // Page menu Source toggle works on shared FODT and switches back cleanly
  h.sandbox.writerSource(true);
  await flushMicrotasks();
  check('Source toggle turns writerSourceOn() true and reveals textarea',
    h.sandbox.writerSourceOn() === true && h.src.style.visibility === '');
  h.sandbox.writerSource(false);
  await flushMicrotasks();
  check('toggling Source off remounts LatWriter', h.sandbox.writerSourceOn() === false && h.mounts.length === 2 && h.src.style.visibility === 'hidden');

  // saveGrub() flushes via writerSync() and aborts if writerSync() refuses
  h.setSyncReturn(false);
  await h.sandbox.saveGrub();
  check('saveGrub aborts when writerSync refuses an edit in progress', h.sentSaves.length === 0);

  h.setSyncReturn(true);
  const editedXml = BLANK_FODT.replace('</office:text>', '<text:p>Edited remotely</text:p></office:text>');
  h.setSyncMutate(editedXml);
  await h.sandbox.saveGrub();
  check('saveGrub flushes LatWriter via writerSync and POSTs updated XML to /remote-save',
    h.sentSaves.length === 1
      && h.sentSaves[0].url.includes('/remote-save?ship=~nec')
      && h.sentSaves[0].url.includes('base=8')
      && h.sentSaves[0].body === editedXml);
}

// 2. Shared FODS opens in LatSheet and shared GeoJSON opens in LatMap (isolated from local layers/pages)
{
  const h = await makeHarness();
  const fodsPath = '/x/page/sheets/budget/code';
  h.browseResponses.set('/apps/lattice/browse-file?ship=~nec&path=' + encodeURIComponent(fodsPath),
    { body: BLANK_FODS, mark: 'page', builder: 'fods', editable: true, rev: 3 });
  await h.sandbox.openGrub(fodsPath, '~nec');
  await flushMicrotasks();
  check('shared FODS mounts LatSheet', h.mounts.length === 1 && h.mounts[0].kind === 'fods' && h.mounts[0].opts.name === 'sheets/budget');

  const mapPath = '/x/page/maps/trail/code';
  h.browseResponses.set('/apps/lattice/browse-file?ship=~nec&path=' + encodeURIComponent(mapPath),
    { body: BLANK_MAP, mark: 'page', builder: 'geojson', editable: true, rev: 2 });
  await h.sandbox.openGrub(mapPath, '~nec');
  await flushMicrotasks();
  const mapMount = h.mounts[h.mounts.length - 1];
  check('shared GeoJSON mounts LatMap', mapMount.kind === 'geojson' && mapMount.opts.name === 'maps/trail');
  check('remote GeoJSON does not expose local openPage handler', mapMount.opts.openPage === null);
  const layerRes = await mapMount.opts.layer('private-local-map');
  check('remote GeoJSON mapLayer returns null instead of leaking local ship maps', layerRes === null);
}

// 3. Shared SCAD opens with scadHere() active, remote() true, and shell.js guards remote includes/execution
{
  const h = await makeHarness();
  const scadPath = '/x/page/parts/box/code';
  h.browseResponses.set('/apps/lattice/browse-file?ship=~nec&path=' + encodeURIComponent(scadPath),
    { body: BLANK_SCAD, mark: 'page', builder: 'scad', editable: true, rev: 1 });
  await h.sandbox.openGrub(scadPath, '~nec');
  await flushMicrotasks();
  check('scadHere() is true for loaded shared SCAD file', h.sandbox.scadHere() === true);
  const so = h.getScadOpts();
  check('scad shell receives remote()=true, editable()=true, and shared docKey',
    so && so.remote() === true && so.editable() === true && so.docKey() === '~nec:' + scadPath && so.name() === 'parts/box');
  check('ui-src/scad/shell.js blocks readPage on remote SCAD files',
    scadShellSrc.includes('if (h.remote && h.remote()) return Promise.resolve(null);'));
  check('ui-src/scad/shell.js prompts before running remote SCAD models',
    scadShellSrc.includes('This OpenSCAD model is from another ship. Run it in the 3D viewer?'));
}

// 4. Read-only shared FODT mounts LatWriter with editable=false
{
  const h = await makeHarness();
  const roPath = '/x/page/docs/readonly/code';
  h.browseResponses.set('/apps/lattice/browse-file?ship=~nec&path=' + encodeURIComponent(roPath),
    { body: BLANK_FODT, mark: 'page', builder: 'fodt', editable: false, rev: 1 });
  await h.sandbox.openGrub(roPath, '~nec');
  await flushMicrotasks();
  check('read-only shared FODT mounts LatWriter in read-only mode',
    h.mounts.length === 1 && h.mounts[0].kind === 'fodt' && h.mounts[0].editable === false);
}

check.done();
