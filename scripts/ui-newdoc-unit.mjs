#!/usr/bin/env node
//  ui-newdoc-unit.mjs: fast local JS/UI unit and component tests for the
//  Google-style + New button & document-type popover, inline document title
//  renaming, Writer portrait layout without the Got it overlay, and clear
//  icons/tooltips. Pure Node, no ship, < 1 second.
//
//  Usage: node scripts/ui-newdoc-unit.mjs
import { readFileSync, readdirSync } from 'fs';
import { dirname, join } from 'path';
import { fileURLToPath } from 'url';
import vm from 'vm';
import { makeCheck } from './lib/check.mjs';
import { importWriter } from './lib/writer-node.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const check = makeCheck();

const readSrc = (rel) => readFileSync(join(root, rel), 'utf8');
const shellSrc = readSrc('ui-src/lattice/10-shell.js');
const frameSrc = readSrc('ui-src/lattice/13-frame.js');
const tabheadSrc = readSrc('ui-src/lattice/23-tabhead.js');
const treeSrc = readSrc('ui-src/lattice/30-tree.js');
const pagesSrc = readSrc('ui-src/lattice/35-pages.js');
const writerSrc = readSrc('ui-src/lattice/26-writer.js');
const moveSrc = readSrc('ui-src/lattice/75-move.js');
const histSrc = readSrc('ui-src/lattice/77-history.js');
const indexHtml = readSrc('code/nex/lattice/ui-app/index.html');
const appJs = readSrc('code/nex/lattice/ui-app/app.js');
const writerJs = readSrc('code/nex/lattice/ui-app/writer.js');

// ── 1. Lightweight DOM harness for real component tests ─────────────────────
function makeDom() {
  const listeners = new Map();
  let activeElement = null;
  const byId = new Map();

  function mkClassList(el) {
    const set = new Set();
    return {
      add: (...cs) => cs.forEach((c) => c && set.add(c)),
      remove: (...cs) => cs.forEach((c) => set.delete(c)),
      toggle: (c, on) => { const v = on === undefined ? !set.has(c) : !!on; if (v) set.add(c); else set.delete(c); return v; },
      contains: (c) => set.has(c),
      get value() { return [...set].join(' '); },
      set value(s) { set.clear(); String(s || '').split(/\s+/).filter(Boolean).forEach((c) => set.add(c)); },
    };
  }

  function mkEl(tag) {
    const el = {
      tagName: tag.toUpperCase(),
      _id: '',
      _text: '',
      _html: '',
      children: [],
      parentNode: null,
      hidden: false,
      disabled: false,
      value: '',
      placeholder: '',
      title: '',
      type: '',
      autocomplete: '',
      spellcheck: false,
      style: {},
      dataset: {},
      attrs: {},
      selected: false,
      get id() { return el._id; },
      set id(v) {
        if (el._id && byId.get(el._id) === el) byId.delete(el._id);
        el._id = v;
        if (v) byId.set(v, el);
      },
      classList: null,
      get className() { return el.classList.value; },
      set className(v) { el.classList.value = v; },
      get textContent() {
        if (el.children.length) return el.children.map((c) => (typeof c === 'string' ? c : c.textContent)).join('');
        return el._text;
      },
      set textContent(v) {
        for (const c of el.children) if (c && typeof c === 'object') detach(c);
        el.children = [];
        el._text = String(v ?? '');
      },
      get innerHTML() { return el._html; },
      set innerHTML(v) { el._html = String(v ?? ''); },
      get firstChild() { return el.children[0] || null; },
      get lastChild() { return el.children[el.children.length - 1] || null; },
      get isConnected() {
        let cur = el;
        while (cur) { if (cur === body) return true; cur = cur.parentNode; }
        return false;
      },
      setAttribute(k, v) {
        el.attrs[k] = String(v);
        if (k === 'id') el.id = String(v);
        if (k === 'title') el.title = String(v);
      },
      getAttribute(k) { return k in el.attrs ? el.attrs[k] : null; },
      append(...nodes) {
        for (const n of nodes) {
          if (typeof n === 'string') { el.children.push(n); continue; }
          if (n.parentNode) n.remove();
          n.parentNode = el;
          el.children.push(n);
          indexTree(n);
        }
      },
      before(node) {
        if (!el.parentNode) return;
        const p = el.parentNode;
        const i = p.children.indexOf(el);
        node.parentNode = p;
        p.children.splice(i, 0, node);
        indexTree(node);
      },
      after(node) {
        if (!el.parentNode) return;
        const p = el.parentNode;
        const i = p.children.indexOf(el);
        node.parentNode = p;
        p.children.splice(i + 1, 0, node);
        indexTree(node);
      },
      replaceChildren(...nodes) {
        for (const c of el.children) if (c && typeof c === 'object') { c.parentNode = null; detach(c); }
        el.children = [];
        el.append(...nodes);
      },
      remove() {
        if (!el.parentNode) return;
        const blurred = activeElement && el.contains(activeElement) ? activeElement : null;
        const p = el.parentNode;
        const i = p.children.indexOf(el);
        if (i >= 0) p.children.splice(i, 1);
        el.parentNode = null;
        detach(el);
        if (blurred) {
          activeElement = null;
          if (blurred.onblur) blurred.onblur({ target: blurred });
        }
      },
      contains(other) {
        let cur = other;
        while (cur) { if (cur === el) return true; cur = cur.parentNode; }
        return false;
      },
      focus() { activeElement = el; },
      select() { el.selected = true; },
      click() { if (el.onclick) el.onclick({ target: el, preventDefault() {}, stopPropagation() {} }); },
      getBoundingClientRect() { return { left: 16, top: 44, right: 160, bottom: 80, width: 144, height: 36 }; },
      offsetWidth: 256,
      offsetHeight: 380,
      querySelectorAll(sel) {
        const out = [];
        const match = (n) => {
          if (typeof n !== 'object') return false;
          if (sel === 'button[role=menuitem]') return n.tagName === 'BUTTON' && n.attrs.role === 'menuitem';
          if (sel.startsWith('[data-new-kind=')) {
            const want = sel.slice('[data-new-kind='.length, -1).replace(/^"|"$/g, '');
            return n.dataset.newKind === want;
          }
          if (sel.startsWith('[data-new-act=')) {
            const want = sel.slice('[data-new-act='.length, -1).replace(/^"|"$/g, '');
            return n.dataset.newAct === want;
          }
          if (sel.startsWith('.')) return n.classList.contains(sel.slice(1));
          return false;
        };
        const walk = (n) => {
          for (const c of n.children) {
            if (typeof c === 'object') {
              if (match(c)) out.push(c);
              walk(c);
            }
          }
        };
        walk(el);
        return out;
      },
      querySelector(sel) { return el.querySelectorAll(sel)[0] || null; },
      addEventListener() {},
      dispatchEvent() {},
    };
    el.classList = mkClassList(el);
    return el;
  }

  function indexTree(n) {
    if (!n || typeof n !== 'object') return;
    if (n._id) byId.set(n._id, n);
    for (const c of n.children) indexTree(c);
  }
  function detach(n) {
    if (!n || typeof n !== 'object') return;
    if (n._id && byId.get(n._id) === n) byId.delete(n._id);
    for (const c of n.children) detach(c);
  }

  const body = mkEl('body');
  const document = {
    body,
    createElement: mkEl,
    getElementById: (id) => byId.get(id) || null,
    get activeElement() { return activeElement; },
    set activeElement(v) { activeElement = v; },
    addEventListener(ev, fn) {
      if (!listeners.has(ev)) listeners.set(ev, []);
      listeners.get(ev).push(fn);
    },
  };
  const addEventListener = (ev, fn) => document.addEventListener(ev, fn);
  const dispatchWin = (ev, e) => { for (const fn of listeners.get(ev) || []) fn(e); };
  return { document, addEventListener, dispatchWin, mkEl };
}

// ── 2. Extract and verify ICON + DOC_TYPES + KIND_EXT parity ────────────────
console.log('# document types, icons, and labels');
{
  const iconSlice = shellSrc.slice(shellSrc.indexOf('const ICON = {'), shellSrc.indexOf('const ico ='));
  const kindExtMatch = treeSrc.match(/const KIND_EXT = \{[\s\S]*?\};/);
  const kindsMatch = tabheadSrc.match(/const KINDS = \[[^\]]+\];/);
  check('found ICON, DOC_TYPES, KIND_EXT, KINDS in source', !!(iconSlice && kindExtMatch && kindsMatch));

  const ctx = {};
  vm.runInNewContext(iconSlice + '\n' + kindExtMatch[0] + '\n' + kindsMatch[0]
    + '\nthis.ICON = ICON; this.DOC_TYPES = DOC_TYPES; this.docType = docType; this.docTypeLabel = docTypeLabel; this.KIND_EXT = KIND_EXT; this.KINDS = KINDS;', ctx);

  const { ICON, DOC_TYPES, docType, docTypeLabel, KIND_EXT, KINDS } = ctx;
  check('DOC_TYPES covers every entry in KINDS',
    KINDS.every((k) => DOC_TYPES.some((d) => d.kind === k)) && DOC_TYPES.length === KINDS.length,
    `DOC_TYPES=${DOC_TYPES.length} KINDS=${KINDS.length}`);
  check('every DOC_TYPES entry has valid ICON and matches KIND_EXT',
    DOC_TYPES.every((d) => ICON[d.icon] && KIND_EXT[d.kind] === d.ext && d.name.length > 0));
  check('Document (.fodt), Spreadsheet (.fods), Note / Markdown (.md) are top items with exact labels',
    docTypeLabel('fodt') === 'Document (.fodt)'
      && docTypeLabel('fods') === 'Spreadsheet (.fods)'
      && docTypeLabel('md') === 'Note / Markdown (.md)'
      && DOC_TYPES[0].kind === 'fodt'
      && DOC_TYPES[1].kind === 'fods'
      && DOC_TYPES[2].kind === 'md',
    JSON.stringify(DOC_TYPES.slice(0, 3)));

  // Cryptic icon replacements
  const oldMdRibbon = 'M20.7 6.7v9.9h3.8';
  const oldRuneKey = 'M4 15a4 4 0 1 0 8 0a4 4 0 1 0-8 0M11 12l9-9';
  const oldFlatList = 'M9 6h12M9 12h12M9 18h12M4 6h.01';
  const oldSunGear = 'M12 2v3M12 19v3M4.9 4.9l2.1 2.1';
  const oldDiamondKnow = 'M12 3l8 9-8 9-8-9z';
  check('markdown icon replaced (no Seti-UI downward ribbon)', ICON.md[1] && !ICON.md[1].includes(oldMdRibbon) && ICON.md[2] === 'stroke');
  check('access control key replaced with clear padlock (no rune-like diagonal key)', ICON.key[1] && !ICON.key[1].includes(oldRuneKey) && /V7a5 5/.test(ICON.key[1]));
  check('outline icon replaced with indented heading hierarchy', ICON.list[1] && !ICON.list[1].includes(oldFlatList) && ICON.list[1].includes('M4 6h16M8 11h12M12 16h8'));
  check('settings gear upgraded to toothed gear', ICON.gear[1] && !ICON.gear[1].includes(oldSunGear));
  check('knowledge icon replaced with open book (no bare diamond)', ICON.know[1] && !ICON.know[1].includes(oldDiamondKnow));
  check('right-pane Sharing tab uses sliders icon instead of duplicating Settings gear',
    frameSrc.includes("['page', 'sliders', 'Sharing']") && !!ICON.sliders);
  check('floating tooltip #lattip is wired in 13-frame.js and styled in index.html',
    frameSrc.includes("tipEl.id = 'lattip'") && indexHtml.includes('.lattip {'));
}

// ── 3. Component test: prominent + New button and visual popover ────────────
console.log('# prominent + New button and visual document-type popover');
{
  check('30-tree.js renders prominent .newcta #newfile button with aria-haspopup=menu and clear label',
    treeSrc.includes('id="newfile" class="newcta"')
      && treeSrc.includes('aria-haspopup="menu"')
      && treeSrc.includes('title="New document" aria-label="New document"')
      && treeSrc.includes('<span>New</span>'));

  const dom = makeDom();
  const anchor = dom.mkEl('button');
  anchor.id = 'newfile';
  anchor.className = 'newcta';
  anchor.setAttribute('aria-haspopup', 'menu');
  anchor.setAttribute('aria-expanded', 'false');
  dom.document.body.append(anchor);

  const calls = [];
  const iconSlice = shellSrc.slice(shellSrc.indexOf('const ICON = {'), shellSrc.indexOf('let lastAction'));
  const menuStart = pagesSrc.indexOf('let newMenuEl = null;');
  const menuEnd = pagesSrc.indexOf('  //  a name a page can be started under');
  const menuSlice = pagesSrc.slice(menuStart, menuEnd);
  check('extracted openNewMenu slice from 35-pages.js', menuStart > 0 && menuEnd > menuStart);

  const sandbox = {
    document: dom.document,
    addEventListener: dom.addEventListener,
    innerWidth: 1280,
    innerHeight: 800,
    newBlank: (opts) => calls.push(['newBlank', opts]),
    newFolder: () => calls.push(['newFolder']),
    newFromTemplate: () => calls.push(['newFromTemplate']),
  };
  vm.runInNewContext(iconSlice + '\n' + menuSlice + '\nthis.openNewMenu = openNewMenu; this.closeNewMenu = closeNewMenu; this.DOC_TYPES = DOC_TYPES;', sandbox);

  sandbox.openNewMenu(anchor);
  const menu = dom.document.getElementById('newmenu');
  check('clicking + New opens #newmenu popover and sets aria-expanded=true',
    !!menu && anchor.getAttribute('aria-expanded') === 'true');

  const docBtns = menu.querySelectorAll('button[role=menuitem]').filter((b) => b.dataset.newKind);
  check('popover lists all 12 document types', docBtns.length === 12, `got ${docBtns.length}`);
  check('first 3 items show Document (.fodt), Spreadsheet (.fods), Note / Markdown (.md)',
    docBtns[0].textContent === 'Document (.fodt)'
      && docBtns[1].textContent === 'Spreadsheet (.fods)'
      && docBtns[2].textContent === 'Note / Markdown (.md)',
    JSON.stringify(docBtns.slice(0, 3).map((b) => b.textContent)));
  check('every document item has an icon badge', docBtns.every((b) => !!b.querySelector('.newic')));

  // Keyboard navigation
  check('opening popover focuses the first menu item', dom.document.activeElement === docBtns[0]);
  menu.onkeydown({ key: 'ArrowDown', preventDefault() {} });
  check('ArrowDown moves focus to Spreadsheet (.fods)', dom.document.activeElement === docBtns[1]);
  menu.onkeydown({ key: 'ArrowUp', preventDefault() {} });
  check('ArrowUp moves focus back to Document (.fodt)', dom.document.activeElement === docBtns[0]);
  menu.onkeydown({ key: 'Escape', preventDefault() {} });
  check('Escape closes popover, resets aria-expanded, and restores focus to #newfile',
    !dom.document.getElementById('newmenu')
      && anchor.getAttribute('aria-expanded') === 'false'
      && dom.document.activeElement === anchor);

  // Picking Document (.fodt), Spreadsheet (.fods), Note / Markdown (.md), Folder, Template
  for (const kind of ['fodt', 'fods', 'md']) {
    sandbox.openNewMenu(anchor);
    const b = dom.document.getElementById('newmenu').querySelector(`[data-new-kind="${kind}"]`);
    b.click();
    check(`picking ${kind} closes popover and calls newBlank({ kind: '${kind}' })`,
      !dom.document.getElementById('newmenu')
        && calls[calls.length - 1][0] === 'newBlank'
        && calls[calls.length - 1][1].kind === kind,
      JSON.stringify(calls[calls.length - 1]));
  }
  sandbox.openNewMenu(anchor);
  dom.document.getElementById('newmenu').querySelector('[data-new-act="folder"]').click();
  check('New Folder item calls newFolder()', calls[calls.length - 1][0] === 'newFolder');
  sandbox.openNewMenu(anchor);
  dom.document.getElementById('newmenu').querySelector('[data-new-act="template"]').click();
  check('From Template item calls newFromTemplate()', calls[calls.length - 1][0] === 'newFromTemplate');
}

// ── 4. Component test: inline document title renaming & friendly prompts ────
console.log('# inline document title renaming and friendly prompt wording');
{
  const allLattice = readdirSync(join(root, 'ui-src/lattice'))
    .filter((f) => f.endsWith('.js'))
    .map((f) => readSrc('ui-src/lattice/' + f))
    .join('\n');
  check('no raw "move page ... to:" prompt remains in ui-src/lattice/', !/move page /.test(allLattice));
  check('no raw "move memory ... to:" prompt remains in ui-src/lattice/', !/move memory /.test(allLattice));
  check('no raw "move / rename folder" prompt remains in ui-src/lattice/', !/move \/ rename folder/.test(allLattice));
  check('rename prompts use friendly Document title / Rename document wording',
    histSrc.includes("askName('Rename document'") && histSrc.includes("askName('Document title'")
      && moveSrc.includes("askName('Rename folder'"));

  const dom = makeDom();
  const header = dom.mkEl('div');
  const tpath = dom.mkEl('button');
  tpath.id = 'tpath';
  header.append(tpath);
  dom.document.body.append(header);

  const iconSlice = shellSrc.slice(shellSrc.indexOf('const ICON = {'), shellSrc.indexOf('let lastAction'));
  const editStart = tabheadSrc.indexOf('let titleEditEl = null;');
  const editEnd = tabheadSrc.indexOf("  $('tpath').onclick = () => {");
  const paintStart = tabheadSrc.indexOf('  function paintPath() {');
  const paintEnd = tabheadSrc.indexOf('  // every writer of the name');
  check('extracted startTitleEdit and paintPath from 23-tabhead.js',
    editStart > 0 && editEnd > editStart && paintStart > 0 && paintEnd > paintStart);

  const ops = [];
  const state = {
    current: null,
    curFolder: null,
    mode: 'pages',
    grubPath: null,
    viewingRev: null,
    dirty: false,
    autoTimer: 0,
    openSeq: 1,
    activeTab: { id: 't1', kind: 'page' },
    pname: { value: '', readOnly: false },
    pkind: { value: 'fodt' },
  };
  const slug = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
  const realName = (raw) => {
    const segs = raw.split('/').map((s) => s.trim()).filter(Boolean);
    const out = segs.map(slug);
    if (!out.length || out.some((x) => !x)) return null;
    const leaf = segs[segs.length - 1];
    return { name: out.join('/'), dname: leaf !== out[out.length - 1] ? leaf : '', dnames: '' };
  };
  const sandbox = {
    document: dom.document,
    $: (id) => dom.document.getElementById(id),
    NO_NAME: 'bad name',
    TAB_KINDS: { page: { label: () => 'page' } },
    docFront: () => true,
    isMobile: () => false,
    linkOf: () => null,
    displayPath: (p) => (p === 'notes/my-doc' ? 'notes/My Doc' : p),
    fitName: (el, s) => { el.dataset.full = s; el.textContent = s; },
    fitStop: (el) => { delete el.dataset.full; },
    nameable: () => !state.current && state.mode !== 'know' && !state.grubPath && !state.pname.readOnly,
    normPath: (s) => String(s || '').replace(/^[\s/]+|[\s/]+$/g, '').split('/').map((x) => x.trim()).filter(Boolean).join('/'),
    realName,
    sameDnames: () => false,
    clearTimeout: () => {},
    autosave: () => ops.push(['autosave']),
    st: (m, ok) => ops.push(['st', m, ok]),
    openPage: (n) => ops.push(['openPage', n]),
    nameFirstApply: async (_t, rn) => ops.push(['nameFirstApply', rn]),
    movePage: async (from, to, rn) => { ops.push(['movePage', from, to, rn]); return { ok: true }; },
    renameFolderTo: async (from, rn) => { ops.push(['renameFolderTo', from, rn]); return true; },
    renameKnowTo: async (from, to) => { ops.push(['renameKnowTo', from, to]); return true; },
    get current() { return state.current; },
    get curFolder() { return state.curFolder; },
    get mode() { return state.mode; },
    get grubPath() { return state.grubPath; },
    get viewingRev() { return state.viewingRev; },
    get dirty() { return state.dirty; },
    get autoTimer() { return state.autoTimer; },
    get openSeq() { return state.openSeq; },
    get activeTab() { return state.activeTab; },
    get pname() { return state.pname; },
    get pkind() { return state.pkind; },
  };
  vm.runInNewContext(iconSlice + '\n' + tabheadSrc.slice(editStart, editEnd) + '\n' + tabheadSrc.slice(paintStart, paintEnd)
    + '\nthis.startTitleEdit = startTitleEdit; this.paintPath = paintPath;', sandbox);

  // Untitled new .fodt document
  sandbox.paintPath();
  check('untitled .fodt shows "Untitled Document" in tab header', tpath.textContent === 'Untitled Document', tpath.textContent);
  state.pkind.value = 'fods';
  sandbox.paintPath();
  check('untitled .fods shows "Untitled Spreadsheet" in tab header', tpath.textContent === 'Untitled Spreadsheet', tpath.textContent);
  state.pkind.value = 'md';
  sandbox.paintPath();
  check('untitled .md shows "Untitled Note" in tab header', tpath.textContent === 'Untitled Note', tpath.textContent);

  // Naming an untitled document inline
  sandbox.startTitleEdit();
  let inp = dom.document.getElementById('tpath-in');
  check('inline edit opens #tpath-in and hides #tpath', !!inp && tpath.hidden && inp.selected);
  inp.value = 'Project Plan';
  await inp.onkeydown({ key: 'Enter', preventDefault() {} });
  check('Enter on untitled doc calls nameFirstApply with slug and display name',
    ops.length > 0 && ops[ops.length - 1][0] === 'nameFirstApply'
      && ops[ops.length - 1][1].name === 'project-plan'
      && ops[ops.length - 1][1].dname === 'Project Plan',
    JSON.stringify(ops[ops.length - 1]));

  // Root page followed by folder-nested document clears stale fitName observer state
  state.current = 'welcome';
  state.pname.value = 'welcome';
  state.pkind.value = 'md';
  sandbox.paintPath();
  check('root page stores dataset.full via fitName', tpath.dataset.full === 'welcome', String(tpath.dataset.full));

  // Saved document inside a folder
  state.current = 'notes/my-doc';
  state.pname.value = 'notes/my-doc';
  state.pkind.value = 'fodt';
  sandbox.paintPath();
  check('folder-nested document keeps full display path in textContent with split .tdir/.tname',
    tpath.textContent === 'notes/My Doc'
      && tpath.querySelector('.tdir')?.textContent === 'notes/'
      && tpath.querySelector('.tname')?.textContent === 'My Doc'
      && tpath.dataset.full === undefined,
    tpath.textContent);

  // Renaming title leaf preserves folder prefix
  sandbox.startTitleEdit();
  inp = dom.document.getElementById('tpath-in');
  const dirSpan = dom.document.getElementById('tpath-edit').querySelector('.tdir');
  check('inline rename shows folder prefix and selects only the title leaf',
    dirSpan?.textContent === 'notes/' && inp.value === 'My Doc' && inp.selected);
  inp.value = 'Q4 Report';
  await inp.onkeydown({ key: 'Enter', preventDefault() {} });
  const mvOp = ops.find((o) => o[0] === 'movePage');
  check('committing a new title renames inside the same folder',
    !!mvOp && mvOp[1] === 'notes/my-doc' && mvOp[2] === 'notes/q4-report' && mvOp[3].dname === 'Q4 Report',
    JSON.stringify(mvOp));

  // Escape cancels cleanly without renaming
  const beforeLen = ops.length;
  sandbox.startTitleEdit();
  inp = dom.document.getElementById('tpath-in');
  inp.value = 'Should Not Save';
  inp.onkeydown({ key: 'Escape', preventDefault() {} });
  check('Escape cancels inline rename, restores #tpath and focus, and makes no move',
    !dom.document.getElementById('tpath-in') && !tpath.hidden
      && dom.document.activeElement === tpath && ops.length === beforeLen);

  // Typing a path with / moves to that folder; leading / moves to root
  sandbox.startTitleEdit();
  inp = dom.document.getElementById('tpath-in');
  inp.value = '/Root Doc';
  inp.onkeydown({ key: 'Enter', preventDefault() {} });
  await new Promise((r) => setTimeout(r, 0));
  const rootMv = ops.filter((o) => o[0] === 'movePage').pop();
  check('leading slash moves document to root',
    !!rootMv && rootMv[2] === 'root-doc' && rootMv[3].dname === 'Root Doc',
    JSON.stringify(rootMv));

  // Tab switch mid-edit (e.g. Ctrl+Tab): removing focused input triggers blur, must NOT rename new tab's doc
  {
    const tab2 = { id: 't2', kind: 'page' };
    state.current = 'notes/my-doc';
    state.pname.value = 'notes/my-doc';
    const before = ops.length;
    sandbox.startTitleEdit();
    inp = dom.document.getElementById('tpath-in');
    inp.value = 'Stolen Name';
    state.activeTab = tab2;
    state.current = 'other/victim';
    state.pname.value = 'other/victim';
    state.openSeq++;
    sandbox.paintPath();
    await Promise.resolve();
    check('tab switch mid-edit cancels without committing on blur-on-remove',
      !dom.document.getElementById('tpath-in') && !tpath.hidden && ops.length === before,
      JSON.stringify(ops.slice(before)));
    state.activeTab = { id: 't1', kind: 'page' };
  }

  // Same-tab document switch before blur: commit aborts instead of renaming the newly open doc
  {
    state.current = 'notes/my-doc';
    state.pname.value = 'notes/my-doc';
    const before = ops.length;
    sandbox.startTitleEdit();
    inp = dom.document.getElementById('tpath-in');
    inp.value = 'Wrong Target';
    state.current = 'other/victim';
    state.openSeq++;
    await inp.onblur();
    check('blur after same-tab doc change aborts without renaming the new doc',
      !dom.document.getElementById('tpath-in') && ops.length === before,
      JSON.stringify(ops.slice(before)));
  }

  // Folder and memory edits abort if the open folder/memory changed
  {
    state.current = null;
    state.curFolder = 'work';
    state.pname.value = 'work';
    const before = ops.length;
    sandbox.startTitleEdit();
    inp = dom.document.getElementById('tpath-in');
    inp.value = 'Archive';
    state.curFolder = 'personal';
    state.openSeq++;
    await inp.onblur();
    check('folder inline rename aborts when curFolder changed before commit',
      ops.length === before, JSON.stringify(ops.slice(before)));

    state.curFolder = null;
    state.mode = 'know';
    state.current = 'topic/a';
    state.pname.value = 'topic/a';
    sandbox.startTitleEdit();
    inp = dom.document.getElementById('tpath-in');
    inp.value = 'topic/b';
    state.current = 'topic/victim';
    state.openSeq++;
    await inp.onblur();
    check('memory inline rename aborts when current memory changed before commit',
      ops.length === before, JSON.stringify(ops.slice(before)));
    state.mode = 'pages';
  }
}

// ── 4b. Component test: newBlank loads templates once, no change-event race ──
console.log('# newBlank single template load and wrFocusNext cleanup');
{
  const nbStart = pagesSrc.indexOf('  async function newBlank(');
  const nbEnd = pagesSrc.indexOf('  // ── visual + New document-type popover');
  check('extracted newBlank from 35-pages.js', nbStart > 0 && nbEnd > nbStart);

  const calls = [];
  const pkind = {
    value: 'md',
    dispatchEvent(ev) {
      calls.push(['pkind.change', pkind.value, ev.type]);
      if (pkind.value === 'fodt' || pkind.value === 'fods' || pkind.value === 'geojson') calls.push(['writerBlank-from-change', pkind.value]);
      if (pkind.value === 'scad') calls.push(['scadBlank-from-change']);
    },
  };
  const state = { activeTab: { kind: 'page', key: '' }, current: null };
  const nbBox = {
    Event: class { constructor(t) { this.type = t; } },
    pkind,
    src: { focus: () => calls.push(['src.focus']) },
    openIn: async () => { pkind.value = 'md'; },
    docTab: async () => true,
    guardDirty: async () => true,
    blankPage: () => { pkind.value = 'md'; calls.push(['blankPage']); },
    isRich: (k) => k === 'fodt' || k === 'fods' || k === 'geojson',
    paintPath: () => calls.push(['paintPath', pkind.value]),
    refreshTexButton: () => calls.push(['refreshTexButton', pkind.value]),
    render: () => calls.push(['render', pkind.value]),
    writerBlank: async (k) => { calls.push(['writerBlank', k]); return true; },
    scadBlank: async () => { calls.push(['scadBlank']); return true; },
    get activeTab() { return state.activeTab; },
    get current() { return state.current; },
  };
  vm.runInNewContext(pagesSrc.slice(nbStart, nbEnd) + '\nthis.newBlank = newBlank;', nbBox);

  await nbBox.newBlank({ kind: 'fodt' });
  const fodtWrites = calls.filter((c) => c[0] === 'writerBlank' || c[0] === 'writerBlank-from-change');
  check('newBlank({ kind: "fodt" }) calls writerBlank exactly once and repaints path',
    fodtWrites.length === 1 && fodtWrites[0][0] === 'writerBlank'
      && calls.some((c) => c[0] === 'paintPath' && c[1] === 'fodt')
      && !calls.some((c) => c[0] === 'src.focus'),
    JSON.stringify(calls));

  calls.length = 0;
  await nbBox.newBlank({ kind: 'scad' });
  const scadWrites = calls.filter((c) => c[0] === 'scadBlank' || c[0] === 'scadBlank-from-change');
  check('newBlank({ kind: "scad" }) calls scadBlank exactly once and focuses src',
    scadWrites.length === 1 && scadWrites[0][0] === 'scadBlank'
      && calls.some((c) => c[0] === 'paintPath' && c[1] === 'scad')
      && calls.some((c) => c[0] === 'src.focus'),
    JSON.stringify(calls));

  calls.length = 0;
  await nbBox.newBlank({ kind: 'md' });
  check('newBlank({ kind: "md" }) does not re-dispatch pkind change and focuses src',
    !calls.some((c) => c[0] === 'pkind.change') && calls.some((c) => c[0] === 'src.focus'),
    JSON.stringify(calls));
}

// ── 4c. Component test: wrFocusNext clears on mount error, load fail, switch ─
{
  const dom = makeDom();
  const docarea = dom.mkEl('div');
  docarea.id = 'docarea';
  const edwrap = dom.mkEl('div');
  const src = dom.mkEl('textarea');
  const hl = dom.mkEl('pre');
  edwrap.append(hl, src);
  const wrload = { content: { cloneNode: () => { const d = dom.mkEl('div'); d.append(dom.mkEl('div'), dom.mkEl('iframe')); return d; } } };
  dom.document.body.append(docarea, edwrap);
  const byIdExtra = { wrload };

  let mountMode = 'ok';
  let readyFail = false;
  let focusCalls = 0;
  const fakeLib = {
    blank: '<office:document/>',
    mount(_el, opts) {
      if (mountMode === 'error') return { error: 'broken xml' };
      return {
        base: () => opts.text,
        setEditable: () => {},
        destroy: () => {},
        sync: () => true,
        focus: () => { focusCalls++; },
      };
    },
  };
  const wState = {
    mode: 'pages',
    grubPath: null,
    grubShip: null,
    grubLoading: false,
    curFolder: null,
    current: null,
    curKind: null,
    viewingRev: null,
    activeTab: { id: 't1', kind: 'page' },
    pkind: { value: 'fodt' },
    dirty: false,
    everTyped: false,
  };
  const win = {};
  const wBox = {
    window: win,
    document: dom.document,
    $: (id) => dom.document.getElementById(id) || byIdExtra[id] || null,
    addEventListener: () => {},
    queueMicrotask: (fn) => fn(),
    clearTimeout: () => {},
    WRITER_H: '1', SHEET_H: '1', MAP_H: '1',
    api: '',
    src, hl,
    pageCache: new Map(),
    keptKnown: new Map(),
    st: () => {},
    edited: () => {},
    render: () => wBox.writerApply(),
    get mode() { return wState.mode; },
    get grubPath() { return wState.grubPath; },
    get grubShip() { return wState.grubShip; },
    get grubLoading() { return wState.grubLoading; },
    linkOf: () => null,
    get curFolder() { return wState.curFolder; },
    get current() { return wState.current; },
    get curKind() { return wState.curKind; },
    get viewingRev() { return wState.viewingRev; },
    get activeTab() { return wState.activeTab; },
    get pkind() { return wState.pkind; },
    get dirty() { return wState.dirty; },
    set dirty(v) { wState.dirty = v; },
    get everTyped() { return wState.everTyped; },
    set everTyped(v) { wState.everTyped = v; },
  };
  // Patch writerReady to use fakeLib / readyFail synchronously via resolved/rejected promises
  const patchedWriterSrc = writerSrc.replace(
    /const writerReady = [\s\S]*?\)\)\);/,
    'const writerReady = () => (globalThis.__customReady ? globalThis.__customReady() : (globalThis.__readyFail() ? Promise.reject(new Error("fail")) : Promise.resolve(globalThis.__fakeLib)));',
  );
  wBox.__fakeLib = fakeLib;
  wBox.__readyFail = () => readyFail;
  vm.runInNewContext(patchedWriterSrc
    + '\nthis.writerBlank = writerBlank; this.writerApply = writerApply; this.writerNewDoc = writerNewDoc; this.writerOff = writerOff;', wBox);
  const flush = () => new Promise((r) => setTimeout(r, 0));

  // 1. Normal writerBlank focuses once, then does not focus a subsequent unrelated doc
  mountMode = 'ok'; readyFail = false; focusCalls = 0;
  await wBox.writerBlank('fodt');
  await flush();
  check('writerBlank focuses the newly mounted Writer document once', focusCalls === 1, `focusCalls=${focusCalls}`);

  // 2. Mount error clears wrFocusNext so a later unrelated mount does NOT steal focus
  wBox.writerNewDoc();
  mountMode = 'error'; focusCalls = 0;
  await wBox.writerBlank('fodt');
  await flush();
  wBox.writerNewDoc();
  wState.current = 'other-doc';
  src.value = '<office:document/>';
  mountMode = 'ok';
  wBox.writerApply();
  await flush();
  check('mount error clears wrFocusNext so later mount does not steal focus', focusCalls === 0, `focusCalls=${focusCalls}`);

  // 3. Load failure clears wrFocusNext so a later unrelated mount does NOT steal focus
  wBox.writerNewDoc();
  wState.current = null;
  focusCalls = 0;
  // Simulate blank already loaded, then mount-time writerReady rejects
  await wBox.writerBlank('fodt');
  await flush();
  check('baseline blank focus before load-fail test', focusCalls === 1);
  wBox.writerNewDoc();
  focusCalls = 0;
  // Trigger writerBlank with succeeding ready, then fail the mount's Promise.all
  wBox.__fakeLib = fakeLib;
  let callsToReady = 0;
  wBox.__readyFail = () => (++callsToReady === 2);
  await wBox.writerBlank('fodt');
  await flush();
  wBox.__readyFail = () => false;
  wState.current = 'unrelated-after-fail';
  src.value = '<office:document/>';
  wBox.writerApply();
  await flush();
  check('load failure clears wrFocusNext so later mount does not steal focus', focusCalls === 0, `focusCalls=${focusCalls}`);

  // 4. Switching tabs before mount clears wrFocusNext so other tab does NOT steal focus
  wBox.writerNewDoc();
  wState.current = null;
  focusCalls = 0;
  wState.activeTab = { id: 't1', kind: 'page' };
  let readyCalls = 0;
  let resolveSlowMount;
  wBox.__readyFail = () => false;
  const origLib = wBox.__fakeLib;
  // First call (writerBlank) resolves immediately; second call (Tab 1's mount) stays pending until after tab switch
  wBox.__customReady = () => {
    readyCalls++;
    if (readyCalls === 2) return new Promise((r) => { resolveSlowMount = () => r(origLib); });
    return Promise.resolve(origLib);
  };
  await wBox.writerBlank('fodt');
  // Switch tab while Tab 1's mount is still pending
  wState.activeTab = { id: 't2', kind: 'page' };
  wState.current = 'tab2-doc';
  src.value = '<office:document/>';
  wBox.writerApply();
  resolveSlowMount();
  await flush();
  check('switching tabs clears wrFocusNext so another tab mount does not steal focus', focusCalls === 0, `focusCalls=${focusCalls}`);
}

// ── 5. Writer portrait orientation & no blocking Got it overlay ─────────────
console.log('# Writer .fodt portrait orientation and no Got it overlay');
{
  const core = await importWriter('styles.js', 'parse.js', 'view.js');
  const blank = readSrc('ui-src/writer/blank.fodt');
  const parsed = core.parseFodt(blank);
  const box = core.pageBox(parsed.layout);
  check('new blank.fodt layout parses as portrait US Letter (816x1056)',
    parsed.layout.orientation === 'portrait' && box.width === 816 && box.height === 1056 && box.orientation === 'portrait',
    JSON.stringify({ layout: parsed.layout, box }));
  check('built writer.js contains no lw-draft or Got it blocking overlay',
    !writerJs.includes('lw-draft') && !writerJs.includes('"Got it"') && !writerJs.includes("'Got it'"));
  check('built writer.js sets minHeight from pageBox height for portrait sheets',
    writerJs.includes('minHeight') && writerJs.includes('orientation'));
  check('built app.js includes prominent #newfile, #upbtn, openNewMenu, openUploadMenu, startTitleEdit, and #lattip',
    appJs.includes('id="newfile" class="newcta"')
      && appJs.includes('id="upbtn" class="newcta upcta"')
      && appJs.includes('function openNewMenu(')
      && appJs.includes('function openUploadMenu(')
      && appJs.includes('function startTitleEdit(')
      && appJs.includes("tipEl.id = 'lattip'"));
}

// ── 6. Sidebar cleanup: single Upload menu, no Files .ptool, Ctrl+Alt+N ─────
console.log('# sidebar cleanup: single Upload popover and Ctrl+Alt+N capture');
{
  const uploadSrc = readSrc('ui-src/lattice/70-upload.js');
  const palSrc = readSrc('ui-src/lattice/26-palette.js');
  check('30-tree.js drops Files .ptool toolbar and #qopen button, keeps #upbtn beside #newfile',
    !treeSrc.includes('class="ptool"')
      && !treeSrc.includes('id="qopen"')
      && treeSrc.includes('id="upbtn" class="newcta upcta"')
      && treeSrc.includes('class="sec secrow" id="treesec"'));
  check('30-tree.js registers capture action with Ctrl+Alt+N and keeps qopen with Ctrl+O',
    treeSrc.includes("id: 'capture'") && treeSrc.includes("keys: 'Ctrl+Alt+N'")
      && treeSrc.includes("id: 'qopen'") && treeSrc.includes("keys: 'Ctrl+O'")
      && palSrc.includes("'qopen'") && palSrc.includes("'capture'"));

  // Component test: openUploadMenu opens #upmenu with files + folder items and wires Escape/clicks.
  const dom = makeDom();
  const upAnchor = dom.document.createElement('button');
  upAnchor.id = 'upbtn';
  upAnchor.setAttribute('aria-expanded', 'false');
  const upFilesBtn = dom.document.createElement('button');
  upFilesBtn.id = 'upfiles';
  let filesClicked = 0;
  upFilesBtn.click = () => { filesClicked++; };
  const upDirBtn = dom.document.createElement('button');
  upDirBtn.id = 'updir';
  let dirClicked = 0;
  upDirBtn.click = () => { dirClicked++; };
  dom.document.body.append(upAnchor, upFilesBtn, upDirBtn);

  const upStart = uploadSrc.indexOf('let upMenuEl = null;');
  const upEnd = uploadSrc.indexOf('// drag-and-drop', upStart);
  check('extracted openUploadMenu slice from 70-upload.js', upStart > 0 && upEnd > upStart);
  const upCtx = {
    document: dom.document,
    $: (id) => dom.document.getElementById(id),
    ico: (name) => `<svg class="ic ic-${name}"></svg>`,
    addEventListener: dom.addEventListener,
    innerWidth: 1200,
    innerHeight: 800,
    closeNewMenu: () => {},
  };
  vm.runInNewContext(uploadSrc.slice(upStart, upEnd) + '\nthis.openUploadMenu = openUploadMenu; this.closeUploadMenu = closeUploadMenu;', upCtx);

  upAnchor.onclick();
  const upMenu = dom.document.getElementById('upmenu');
  const upItems = upMenu ? upMenu.querySelectorAll('button[role=menuitem]') : [];
  check('clicking Upload opens #upmenu with Upload files and Upload folder items',
    !!upMenu && upAnchor.getAttribute('aria-expanded') === 'true'
      && upItems.length === 2
      && upItems[0].textContent.includes('Upload files')
      && upItems[1].textContent.includes('Upload folder'),
    JSON.stringify(upItems.map((b) => b.textContent)));

  upItems[0].onclick();
  check('selecting Upload files closes popover and clicks #upfiles',
    !dom.document.getElementById('upmenu') && filesClicked === 1);

  upAnchor.onclick();
  dom.document.getElementById('upmenu').querySelectorAll('button[role=menuitem]')[1].onclick();
  check('selecting Upload folder closes popover and clicks #updir',
    !dom.document.getElementById('upmenu') && dirClicked === 1);

  upAnchor.onclick();
  dom.document.getElementById('upmenu').onkeydown({ key: 'Escape', preventDefault() {} });
  check('Escape closes #upmenu and resets aria-expanded',
    !dom.document.getElementById('upmenu') && upAnchor.getAttribute('aria-expanded') === 'false');

  // Component test: Ctrl+Alt+N keydown invokes newBlank() for inbox capture.
  const capDom = makeDom();
  let captured = 0;
  const start = pagesSrc.indexOf('let newMenuEl = null;');
  const end = pagesSrc.indexOf('const startable =', start);
  const capCtx = {
    document: capDom.document,
    DOC_TYPES: [],
    ico: (n) => n,
    addEventListener: capDom.addEventListener,
    innerWidth: 1200,
    innerHeight: 800,
    newBlank: () => { captured++; },
    newFolder: () => {},
    newFromTemplate: () => {},
    closeUploadMenu: () => {},
  };
  vm.runInNewContext(pagesSrc.slice(start, end), capCtx);
  let prevented = false;
  capDom.dispatchWin('keydown', { ctrlKey: true, altKey: true, shiftKey: false, code: 'KeyN', key: 'n', preventDefault() { prevented = true; } });
  check('Ctrl+Alt+N triggers inbox capture (newBlank)', prevented && captured === 1, JSON.stringify({ prevented, captured }));
  let macPrevented = false;
  capDom.dispatchWin('keydown', { metaKey: true, altKey: true, shiftKey: false, code: 'KeyN', key: '\u02dc', preventDefault() { macPrevented = true; } });
  check('Cmd+Option+N triggers inbox capture even with macOS dead-key character', macPrevented && captured === 2, JSON.stringify({ macPrevented, captured }));
}

check.done();
