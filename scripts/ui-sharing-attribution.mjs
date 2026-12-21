#!/usr/bin/env node
// Unit tests for classic web workspace changes:
//   1. Bug 3 — Preserve Read mode when following a link from Read (desktop & mobile)
//   2. Feature #2 — Memory metadata in details panel instead of above Read heading,
//      while preserving metadata in raw buffer & exports
//   3. Feature #13 — Label effective access and inherited folder/group sources in
//      Pages & Knowledge Share UI (both server `inherited` and ancestor fallback)
//   4. History writer & operation attribution display in Page & Knowledge History
//
// Usage: node scripts/ui-sharing-attribution.mjs
import vm from 'vm';
import { makeCheck, cut } from './lib/check.mjs';

const L = 'ui-src/lattice/';
const check = makeCheck();

function El(tag) {
  this.tagName = String(tag || 'div').toUpperCase();
  this.id = '';
  this.kids = [];
  this.className = '';
  this.hidden = false;
  this.disabled = false;
  this.text = '';
  this.title = '';
  this.dataset = {};
  this.attrs = {};
  this.style = {};
  const cls = new Set();
  this.classList = {
    add: (c) => cls.add(c),
    remove: (c) => cls.delete(c),
    toggle: (c, f) => (f === undefined
      ? (cls.has(c) ? (cls.delete(c), false) : (cls.add(c), true))
      : (f ? cls.add(c) : cls.delete(c), !!f)),
    contains: (c) => cls.has(c),
  };
}
Object.defineProperty(El.prototype, 'textContent', {
  get() { return this.text + this.kids.map((k) => k.textContent).join(''); },
  set(v) { this.text = String(v == null ? '' : v); this.kids = []; },
});
Object.defineProperty(El.prototype, 'children', {
  get() { return this.kids; },
});
El.prototype.appendChild = function (k) { this.kids.push(k); return k; };
El.prototype.append = function (...ks) { for (const k of ks) this.kids.push(k); };
El.prototype.setAttribute = function (k, v) { this.attrs[k] = String(v); };
El.prototype.getAttribute = function (k) { return this.attrs[k]; };

const json = (status, body) => ({
  ok: status < 300,
  status,
  json: async () => body,
  clone() { return this; },
});

// ═══════════════════════════════════════════════════════════════════════════
// 1. Bug 3 — Preserve Read mode when following a link from Read
// ═══════════════════════════════════════════════════════════════════════════
{
  const tabsHead = cut(L + '21-tabs.js',
    /let tabs = \[\];[\s\S]*?const tabDec = [^\n]*\n/, 'tabs state + mkTab');
  const tabPendStart = cut(L + '21-tabs.js',
    /const tabPend = [\s\S]*?function tabStart\([\s\S]*?\n {2}\}/, 'tabPend/tabStart');
  const openInSrc = cut(L + '21-tabs.js',
    /function openIn\([\s\S]*?\n {2}\}/, 'openIn');
  const tabsBootSrc = cut(L + '21-tabs.js',
    /function tabsBoot\(\) \{[\s\S]*?\n {2}\}/, 'tabsBoot');
  const applyReadSrc = cut(L + '23-tabhead.js',
    /function applyRead\(\) \{[\s\S]*?\n {2}\}[^\n]*\n {2}function setRead\([\s\S]*?\n {2}\}/, 'applyRead/setRead');

  function makeTabEnv({ savedTabs, query = '', mobile = false }) {
    const ws = new El('div');
    ws.classList.add('ve');
    const tread = new El('div');
    const bEdit = new El('button'); bEdit.dataset.r = '0';
    const bRead = new El('button'); bRead.dataset.r = '1';
    tread.append(bEdit, bRead);
    let previewShown = 0;
    const saved = { appTabs: savedTabs ? JSON.stringify(savedTabs) : '' };
    const ctx = {
      ws,
      $: (id) => (id === 'tread' ? tread : null),
      isMobile: () => mobile,
      qs: new URLSearchParams(query),
      localStorage: saved,
      TAB_KINDS: {
        page: { live: () => ({ key: '' }), shows: () => true, park: async () => true, open: async () => true },
        know: { live: () => ({ key: '' }), shows: () => true, park: async () => true, open: async () => true },
        tool: { shows: () => true, park: async () => true, open: async () => true },
      },
      docFront: () => !ctx.__t.active() || !!ctx.TAB_KINDS[ctx.__t.active().kind].live,
      gAdd(g) { if (!ctx.__t.groups().includes(g)) ctx.__t.groups().push(g); },
      splitLoad() { return true; },
      splitPaint() {},
      splitSave() { return 0; },
      tabsSave() {
        saved.appTabs = JSON.stringify({
          v: 2,
          groups: ctx.__t.groups().map((g) => ({
            tabs: g.tabs.map((t) => ({ kind: t.kind, key: t.key || t.start || '', ship: t.ship, pinned: t.pinned, read: t.read })),
            active: g.tabs.indexOf(g === ctx.__t.focusG() ? ctx.__t.active() : g.active),
          })),
          focus: ctx.__t.groups().indexOf(ctx.__t.focusG()),
          tree: 0,
        });
      },
      tabsChanged() { ctx.tabsSave(); ctx.__t.applyRead(); },
      showPreview() { previewShown++; },
      scadFollow() {},
      tmplPaint() {},
      window: {},
      validName: (n) => /^[a-z0-9/._~-]+$/.test(n),
      linkOf: () => null,
      wikiTarget: () => null,
      tabSerial: (fn) => fn(),
      tabTo: async (t) => { ctx.__t.setActive(t); ctx.tabsChanged(); return true; },
      guardDirty: async () => true,
      dirty: false,
      showTab() {},
      startNamed() {},
      history: { replaceState() {} },
    };
    const code = [
      tabsHead, tabPendStart, openInSrc, tabsBootSrc, applyReadSrc,
      `this.__t = {
        mkTab, tabsBoot, openIn, tabStart, applyRead, setRead,
        active: () => activeTab,
        setActive: (t) => { activeTab = t; focusG.active = t; },
        tabs: () => tabs,
        groups: () => groups,
        focusG: () => focusG,
      };`,
    ].join('\n');
    vm.runInNewContext(code, ctx);
    return { ctx, ws, bEdit, bRead, saved, previewShown: () => previewShown, t: ctx.__t };
  }

  for (const [label, mobile] of [['desktop (1366px)', false], ['mobile (390px)', true]]) {
    // 1a. Following a Markdown link from Read mode keeps destination in Read mode
    const env1 = makeTabEnv({
      mobile,
      query: 'name=notes/next',
      savedTabs: {
        v: 2, focus: 0, tree: 0,
        groups: [{ tabs: [{ kind: 'page', key: 'notes/start', ship: null, pinned: false, read: true }], active: 0 }],
      },
    });
    const r1 = env1.t.tabsBoot();
    check(label + ': following ?name= from Read opens destination in Read mode',
      r1.tab.key === 'notes/next' && r1.tab.read === true,
      JSON.stringify({ key: r1.tab.key, read: r1.tab.read }));
    check(label + ': applyRead sets .vp and marks Read button pressed',
      env1.ws.classList.contains('vp') && !env1.ws.classList.contains('ve')
        && env1.bRead.classList.contains('on') && env1.bRead.attrs['aria-pressed'] === 'true');
    check(label + ': showPreview ran for destination tab in Read mode', env1.previewShown() >= 1);

    // 1b. Chained link from notes/next (still Read) -> notes/third stays in Read mode
    const env2 = makeTabEnv({
      mobile,
      query: 'name=notes/third',
      savedTabs: JSON.parse(env1.saved.appTabs),
    });
    const r2 = env2.t.tabsBoot();
    check(label + ': chained link notes/next -> notes/third stays in Read mode',
      r2.tab.key === 'notes/third' && r2.tab.read === true
        && env2.ws.classList.contains('vp'));

    // 1c. Navigating to a URL matching an already-open Edit tab preserves its saved Edit mode
    const envHit = makeTabEnv({
      mobile,
      query: 'name=notes/other',
      savedTabs: {
        v: 2, focus: 0, tree: 0,
        groups: [{
          tabs: [
            { kind: 'page', key: 'notes/start', ship: null, pinned: false, read: true },
            { kind: 'page', key: 'notes/other', ship: null, pinned: false, read: false },
          ],
          active: 0,
        }],
      },
    });
    const rHit = envHit.t.tabsBoot();
    check(label + ': navigating to an already-open Edit tab preserves its saved Edit mode',
      rHit.tab.key === 'notes/other' && rHit.tab.read === false);

    // 1c-2. Bare ?view=know while a Read tab is active opens blank memory in Edit, not Read
    const envBareKnow = makeTabEnv({
      mobile,
      query: 'view=know',
      savedTabs: {
        v: 2, focus: 0, tree: 0,
        groups: [{ tabs: [{ kind: 'page', key: 'notes/start', ship: null, pinned: false, read: true }], active: 0 }],
      },
    });
    const rBareKnow = envBareKnow.t.tabsBoot();
    check(label + ': bare ?view=know while Read tab is active opens in Edit mode',
      rBareKnow.tab.kind === 'know' && rBareKnow.tab.key === '' && rBareKnow.tab.read === false);

    // 1d. Following a link from Edit mode keeps normal Edit behavior
    const envEdit = makeTabEnv({
      mobile,
      query: 'name=notes/next',
      savedTabs: {
        v: 2, focus: 0, tree: 0,
        groups: [{ tabs: [{ kind: 'page', key: 'notes/start', ship: null, pinned: false, read: false }], active: 0 }],
      },
    });
    const rEdit = envEdit.t.tabsBoot();
    check(label + ': following ?name= from Edit keeps destination in Edit mode',
      rEdit.tab.key === 'notes/next' && rEdit.tab.read === false
        && envEdit.ws.classList.contains('ve') && !envEdit.ws.classList.contains('vp'));

    // 1e. Ghost link (nonexistent page) clicked from Read switches to Edit via tabStart
    const envGhost = makeTabEnv({
      mobile,
      query: 'name=notes/missing',
      savedTabs: {
        v: 2, focus: 0, tree: 0,
        groups: [{ tabs: [{ kind: 'page', key: 'notes/start', ship: null, pinned: false, read: true }], active: 0 }],
      },
    });
    envGhost.t.tabsBoot();
    const started = envGhost.t.tabStart('notes/missing');
    check(label + ': ghost link started via tabStart switches to Edit so user can type',
      started === true && envGhost.t.active().read === false
        && envGhost.ws.classList.contains('ve'));

    // 1f. openIn() in-place, pinned/Ctrl+click new tab, blank new page, and tool tab
    const envOpen = makeTabEnv({
      mobile,
      savedTabs: {
        v: 2, focus: 0, tree: 0,
        groups: [{ tabs: [{ kind: 'page', key: 'notes/start', ship: null, pinned: true, read: true }], active: 0 }],
      },
    });
    envOpen.t.tabsBoot();
    await envOpen.t.openIn('page', 'notes/pinned-dest');
    check(label + ': openIn from pinned Read tab opens destination in Read mode',
      envOpen.t.active().key === 'notes/pinned-dest' && envOpen.t.active().read === true);
    await envOpen.t.openIn('page', 'notes/in-place');
    check(label + ': openIn in-place from Read tab stays in Read mode',
      envOpen.t.active().key === 'notes/in-place' && envOpen.t.active().read === true);
    await envOpen.t.openIn('know', '');
    check(label + ': openIn blank memory in-place from non-pinned Read tab switches to Edit',
      envOpen.t.active().kind === 'know' && envOpen.t.active().key === '' && envOpen.t.active().read === false);
    envOpen.t.setRead(true);
    await envOpen.t.openIn('page', '');
    check(label + ': openIn blank page in-place from non-pinned Read tab switches to Edit',
      envOpen.t.active().kind === 'page' && envOpen.t.active().key === '' && envOpen.t.active().read === false);
    envOpen.t.setRead(true);
    await envOpen.t.openIn('page', '', { newTab: true });
    check(label + ': openIn blank new page from Read tab opens in Edit mode',
      envOpen.t.active().key === '' && envOpen.t.active().read === false);
  }
}

// ═══════════════════════════════════════════════════════════════════════════
// 2. Feature #2 — Memory metadata in details panel, stripped in Read, kept in exports
// ═══════════════════════════════════════════════════════════════════════════
{
  const mdSrc = cut(L + '59-md.js', /const mdEsc = [\s\S]*$/, '59-md.js');
  const prevHelpers = cut(L + '60-preview.js',
    /const isKnowView = [\s\S]*?const localBody = [\s\S]*?\n {2}\};/, 'isKnowView/localBody');
  const ghostDocSrc = cut(L + '60-preview.js',
    /const ghostDoc = [\s\S]*?\n {2}\};/, 'ghostDoc');
  const detailsSrc = cut(L + '95-know.js',
    /const KNOW_META_ORDER = [\s\S]*?function renderKnowDetails\(\) \{[\s\S]*?\n {2}\}/, 'renderKnowDetails');
  const outlineSrc = cut(L + '76-outline.js',
    /function outLinks\([\s\S]*?function outline\([\s\S]*?\n {2}\}/, 'outLinks/outline');
  const pdfBodySrc = cut(L + '78-pdf.js',
    /async function pdfBody\([\s\S]*?\n {2}\}/, 'pdfBody');

  const kdetSec = new El('div'); kdetSec.hidden = true;
  const kdetEl = new El('dl');
  const ctx = {
    mode: 'know', knowFolder: null, grubPath: null, current: 'user/prefs',
    src: { value: '' },
    kdetSec, kdetEl,
    document: { createElement: (t) => new El(t) },
    kindNow: () => 'md',
    outsideOn: () => false,
    ghostTest: () => null,
    knowTest: () => null,
    dnameLookup: () => null,
    knowOf: (p) => (/\/know\/vault\//.test(p) ? { key: 'shared/k', dir: false } : null),
    localHtml: (kind, body, tasks) => ctx.__m.mdToHtml(body, tasks),
    localShell: () => '<shell>',
    isRich: () => false,
    richLib: () => null,
    previewScrollbars: () => '',
    LMAP: {},
    window: {},
    texRust: () => null,
  };
  vm.runInNewContext([
    mdSrc, prevHelpers, ghostDocSrc, detailsSrc, outlineSrc, pdfBodySrc,
    'this.__m = { mdToHtml, knowFront, taskToggle, isKnowView, localBody, ghostDoc, renderKnowDetails, outline, outLinks, pdfBody };',
  ].join('\n'), ctx);
  const m = ctx.__m;

  const MEM = [
    '---',
    'created: 2026-11-17',
    'author: ~ricsul-bilwyt',
    'source: agent',
    'verified: 2026-12-01',
    'verified-by: claude-laptop',
    '---',
    '# User preferences',
    '',
    '- [ ] check task line offset',
    '',
    'Keep answers concise.',
  ].join('\n');

  // 2a. knowFront parses metadata accurately
  const fm = m.knowFront(MEM);
  check('knowFront extracts all 5 metadata fields', fm.meta.length === 5 && fm.lines === 7, JSON.stringify(fm));
  check('knowFront rest starts cleanly at heading', fm.rest.startsWith('# User preferences'), fm.rest.slice(0, 40));

  // Non-front-matter rule blocks are left untouched
  const nonFm = '---\nJust a paragraph with no field\n---\n# Heading';
  check('knowFront ignores plain horizontal rules without key: value fields',
    m.knowFront(nonFm).lines === 0 && m.knowFront(nonFm).rest === nonFm);
  const emptyClose = '---\n---\nauthor: x\n---\n# Heading';
  check('knowFront ignores immediate closing rule on line 1 (mirrors +front-split)',
    m.knowFront(emptyClose).lines === 4 && m.knowFront(emptyClose).meta[0][0] === 'author');

  // 2b. Read mode strips metadata from preview HTML & preserves task line offsets
  ctx.src.value = MEM;
  const html = m.localBody(true);
  check('Read mode does not render author/source/verified above heading',
    html.startsWith('<h1>User preferences</h1>')
      && !html.includes('~ricsul-bilwyt') && !html.includes('claude-laptop') && !html.includes('<hr>'),
    html);
  const lineMatch = /data-line="(\d+)"/.exec(html);
  const taskLine = lineMatch ? Number(lineMatch[1]) : -1;
  const toggled = m.taskToggle(MEM, taskLine, true);
  check('task checkbox in memory after front matter toggles the exact source line',
    taskLine === 9 && !!toggled && MEM.slice(toggled.at - 1, toggled.at + 2) === '[ ]',
    JSON.stringify({ taskLine, toggled }));

  // 2c. Parked split Read mode (ghostDoc) also strips memory metadata
  const ghostMem = m.ghostDoc('md', MEM, true);
  check('ghostDoc strips memory front matter when isKnow=true',
    ghostMem.includes('<h1>User preferences</h1>') && !ghostMem.includes('claude-laptop'), ghostMem);
  const ghostPage = m.ghostDoc('md', MEM, false);
  check('ghostDoc preserves leading --- block for ordinary pages',
    ghostPage.includes('author: ~ricsul-bilwyt'), ghostPage);

  // 2d. Details panel displays author, source, created, verified, verified-by cleanly
  m.renderKnowDetails();
  check('details panel becomes visible when memory has metadata', kdetSec.hidden === false);
  const pairs = [];
  for (let i = 0; i < kdetEl.kids.length; i += 2)
    pairs.push([kdetEl.kids[i].textContent, kdetEl.kids[i + 1].textContent]);
  check('details panel shows Author, Source, Created, Verified, Verified by in order',
    JSON.stringify(pairs) === JSON.stringify([
      ['Author', '~ricsul-bilwyt'],
      ['Source', 'agent'],
      ['Created', '2026-11-17'],
      ['Verified', '2026-12-01'],
      ['Verified by', 'claude-laptop'],
    ]), JSON.stringify(pairs));

  // 2e. Remote shared memory in grub mode also strips Read metadata & shows Details panel
  ctx.mode = 'pages';
  ctx.grubPath = '/apps/lattice.lattice_app/know/vault/shared/k/entry';
  const rHtml = m.localBody(false);
  m.renderKnowDetails();
  check('remote shared memory strips front matter in Read and shows Details panel',
    rHtml.startsWith('<h1>User preferences</h1>') && kdetSec.hidden === false, rHtml);

  // 2f. Ordinary page hides details panel and keeps raw markdown intact
  ctx.grubPath = null;
  const pHtml = m.localBody(false);
  m.renderKnowDetails();
  check('ordinary page hides details panel and does not strip leading --- block',
    kdetSec.hidden === true && pHtml.includes('author: ~ricsul-bilwyt'));

  // 2g. Exports preserve metadata (raw src.value untouched, pdfBody includes metadata)
  const pdf = await m.pdfBody('md', MEM, 'user/prefs');
  check('raw buffer preserves front matter for downloads/saves', ctx.src.value === MEM);
  check('PDF export preserves memory metadata',
    pdf.html.includes('~ricsul-bilwyt') && pdf.html.includes('2026-12-01') && pdf.html.includes('User preferences'),
    pdf.html);
}

// ═══════════════════════════════════════════════════════════════════════════
// 3. Feature #13 — Effective access and its sources in Share UI
// ═══════════════════════════════════════════════════════════════════════════
{
  const shareSrc = cut(L + '66-share.js',
    /const pagePath = [\s\S]*?\/\/ ── know share: end[^\n]*/, 'share access section');

  function makeShareEnv(opts = {}) {
    const els = {};
    const calls = [];
    const ctx = {
      mode: opts.mode || 'pages',
      current: opts.current ?? 'notes/doc',
      curFolder: opts.curFolder ?? null,
      knowFolder: opts.knowFolder ?? null,
      selfBase: '/apps/lattice.lattice_app',
      api: '/apps/lattice',
      nodes: opts.nodes || [
        { path: 'notes', page: false },
        { path: 'notes/doc', page: true },
        { path: 'notes/secret', page: true },
      ],
      sensKnown: opts.sensKnown || new Map(),
      permsLoaded: opts.permsLoaded ?? true,
      permsErr: opts.permsErr ?? null,
      permGroups: opts.permGroups || [],
      $: (id) => (els[id] = els[id] || new El(id)),
      document: { createElement: (t) => new El(t) },
      st() {},
      errText: async () => '',
      askConfirm: async () => true,
      permSave() {},
      loadPerms() {},
      mutate: async () => json(200, {}),
      fetch: opts.fetch || (async (u) => { calls.push(u); return json(200, { ships: [], groups: [], sensitive: 0 }); }),
    };
    vm.runInNewContext(shareSrc + '\nthis.__s = { renderGroupAccess, knowShareShow, effectiveSummary, pageEffectiveSources, knowEffectiveSources };', ctx);
    return { ctx, els, calls, s: ctx.__s };
  }

  // 3a. Page: direct Read + inherited folder Edit -> "Can edit through folder notes"
  {
    const base = '/apps/lattice.lattice_app/page/';
    const env = makeShareEnv({
      mode: 'pages',
      current: 'notes/doc',
      permGroups: [
        {
          name: 'nec', ship: '~nec', ships: ['~nec'],
          peek: [base + 'notes/doc', base + 'notes', base + 'notes/dir-index'],
          make: [base + 'notes'],
        },
        {
          name: 'crew', ship: null, ships: ['~nec', '~bus'],
          peek: [base + 'notes', base + 'notes/dir-index'],
          make: [base + 'notes'],
        },
      ],
    });
    env.s.renderGroupAccess();
    const necRow = env.els.grouplist.kids[0];
    const necNote = necRow.kids.find((k) => k.className.includes('eff-access'));
    check('page row shows inherited folder edit beside direct read',
      !!necNote && necNote.textContent.includes('Can edit through folder notes')
        && necNote.className.includes('eff-up') && necNote.dataset.effective === 'edit',
      necNote && necNote.textContent);
    check('page row also labels group folder source for ship in group',
      !!necNote && necNote.textContent.includes('Can edit through group crew (folder notes)'),
      necNote && necNote.textContent);
  }

  // 3b. Sensitive page does NOT falsely claim inherited folder access
  {
    const base = '/apps/lattice.lattice_app/page/';
    const env = makeShareEnv({
      mode: 'pages',
      current: 'notes/secret',
      sensKnown: new Map([['notes/secret', true]]),
      permGroups: [
        {
          name: 'crew', ship: null, ships: ['~nec'],
          peek: [base + 'notes', base + 'notes/dir-index'],
          make: [base + 'notes'],
        },
      ],
    });
    env.s.renderGroupAccess();
    const crewRow = env.els.grouplist.kids[0];
    const crewNote = crewRow.kids.find((k) => k.className.includes('eff-access'));
    check('sensitive page does not show inherited folder access', !crewNote, crewNote && crewNote.textContent);
  }

  // 3c. Knowledge: server-provided `inherited` field (authoritative, no extra ancestor fetches)
  {
    const fetched = [];
    const env = makeShareEnv({
      mode: 'know',
      current: 'notes/fact',
      knowFolder: null,
      permGroups: [{ name: 'crew', ship: null, ships: ['~nec'] }],
      fetch: async (u) => {
        fetched.push(u);
        return json(200, {
          ships: [{ ship: '~nec', mode: 'read' }],
          groups: [],
          sensitive: 0,
          inherited: {
            ships: [
              { ship: '~nec', mode: 'edit', from: '/notes' },
              { ship: '~bus', mode: 'read', from: 'notes' },
            ],
            groups: [
              { name: 'crew', mode: 'edit', from: '/notes' },
            ],
          },
        });
      },
    });
    await env.s.knowShareShow();
    check('know-shares with server inherited makes no extra ancestor fetches',
      fetched.length === 1, JSON.stringify(fetched));
    const necRow = env.els.knowhold.kids.find((r) => r.kids[0].textContent === '~nec');
    const necNote = necRow && necRow.kids.find((k) => k.className.includes('eff-access'));
    check('know ship with direct Read + inherited folder Edit shows "Can edit through folder notes"',
      !!necNote && necNote.textContent.includes('Can edit through folder notes')
        && necNote.className.includes('eff-up'),
      necNote && necNote.textContent);
    const busRow = env.els.knowhold.kids.find((r) => r.kids[0].textContent === '~bus');
    const busNote = busRow && busRow.kids.find((k) => k.className.includes('eff-access'));
    check('know ship with only inherited folder Read still appears with source label',
      !!busRow && !!busNote && busNote.textContent === 'Can read through folder notes',
      busNote && busNote.textContent);
    const crewRow = env.els.grouplist.kids.find((r) => r.kids[0].textContent === 'crew');
    const crewNote = crewRow && crewRow.kids.find((k) => k.className.includes('eff-access'));
    check('know group row shows inherited folder Edit source',
      !!crewNote && crewNote.textContent === 'Can edit through folder notes',
      crewNote && crewNote.textContent);
  }

  // 3d. Knowledge: fallback to ancestor folder queries when server omits `inherited`
  {
    const fetched = [];
    const env = makeShareEnv({
      mode: 'know',
      current: 'notes/fact',
      knowFolder: null,
      permGroups: [{ name: 'crew', ship: null, ships: [] }],
      fetch: async (u) => {
        fetched.push(u);
        if (u.includes('dir=0')) return json(200, { ships: [{ ship: '~nec', mode: 'read' }], groups: [], sensitive: 0 });
        if (u.includes('key=%2Fnotes&dir=1')) return json(200, { ships: [{ ship: '~nec', mode: 'edit' }], groups: [{ name: 'crew', mode: 'read' }], sensitive: 0 });
        return json(404, {});
      },
    });
    await env.s.knowShareShow();
    check('legacy ship fallback fetches ancestor folder know-shares',
      fetched.length === 2 && fetched[1].includes('key=%2Fnotes&dir=1'), JSON.stringify(fetched));
    const necRow = env.els.knowhold.kids.find((r) => r.kids[0].textContent === '~nec');
    const necNote = necRow && necRow.kids.find((k) => k.className.includes('eff-access'));
    check('legacy fallback still labels "Can edit through folder notes"',
      !!necNote && necNote.textContent === 'Can edit through folder notes',
      necNote && necNote.textContent);
  }

  // 3e. Knowledge legacy fallback: skip ancestor folder inference on sensitive memory
  {
    const fetched = [];
    const env = makeShareEnv({
      mode: 'know',
      current: 'notes/secret',
      knowFolder: null,
      permGroups: [{ name: 'crew', ship: null, ships: [] }],
      fetch: async (u) => {
        fetched.push(u);
        return json(200, { ships: [{ ship: '~nec', mode: 'read' }], groups: [], sensitive: 1 });
      },
    });
    await env.s.knowShareShow();
    check('legacy fallback skips ancestor folder fetch for sensitive single memory',
      fetched.length === 1, JSON.stringify(fetched));
    const necRow = env.els.knowhold.kids.find((r) => r.kids[0].textContent === '~nec');
    const necNote = necRow && necRow.kids.find((k) => k.className.includes('eff-access'));
    check('legacy fallback shows no false inherited folder access on sensitive memory', !necNote);
  }

  // 3f. Root folder ("/") inherited grant renders "through root folder", never trailing space
  {
    const env = makeShareEnv({
      mode: 'know',
      current: 'notes/fact',
      knowFolder: null,
      permGroups: [],
      fetch: async () => json(200, {
        ships: [{ ship: '~nec', mode: 'read' }],
        groups: [],
        sensitive: 0,
        inherited: { ships: [{ ship: '~nec', mode: 'edit', from: '/' }], groups: [] },
      }),
    });
    await env.s.knowShareShow();
    const necRow = env.els.knowhold.kids.find((r) => r.kids[0].textContent === '~nec');
    const necNote = necRow && necRow.kids.find((k) => k.className.includes('eff-access'));
    check('root folder inherited source renders cleanly',
      !!necNote && necNote.textContent === 'Can edit through root folder',
      necNote && necNote.textContent);
  }
}

// ═══════════════════════════════════════════════════════════════════════════
// 4. History writer & operation attribution display (wire contract #7)
// ═══════════════════════════════════════════════════════════════════════════
{
  const histSrc = cut(L + '77-history.js',
    /const HIST_OP_LABELS = [\s\S]*?async function loadHistory\(\) \{[\s\S]*?\n {2}\}/, 'loadHistory');
  const histList = new El('div');
  const opened = [];
  const ctx = {
    current: 'notes/doc',
    mode: 'pages',
    viewingRev: null,
    api: '/apps/lattice',
    histList,
    $: () => new El('div'),
    document: { createElement: (t) => new El(t) },
    openRev: (rev, lbl) => opened.push([rev, lbl]),
    busyFetch: async () => json(200, {
      name: 'notes/doc',
      revisions: [
        { rev: 4, updated: '~2026.12.20..23.36.00..0000', writer: '~nec', writer_kind: 'peer', op: 'remote-save' },
        { rev: 3, updated: '~2026.12.20..23.35.00..0000', writer: 'claude-laptop', writer_kind: 'agent', op: 'conflict-save' },
        { rev: 2, updated: '~2026.12.20..23.34.00..0000', writer: 'owner', writer_kind: 'owner', op: 'link-rewrite' },
        { rev: 1, updated: '~2026.12.20..23.30.00..0000' },
      ],
    }),
  };
  vm.runInNewContext(histSrc + '\nthis.__h = { formatHistAttribution, loadHistory };', ctx);
  await ctx.__h.loadHistory();
  check('history renders 4 revision links', histList.kids.length === 4, String(histList.kids.length));
  const [r4, r3, r2, r1] = histList.kids;
  check('peer remote-save shows ~ship and remote edit',
    r4.kids[1] && r4.kids[1].textContent === '~nec \u00b7 remote edit'
      && r4.dataset.rev === 4 && r4.dataset.writer === '~nec' && r4.dataset.writerKind === 'peer' && r4.dataset.op === 'remote-save',
    r4.textContent);
  check('agent conflict-save shows key name (agent) and conflict save',
    r3.kids[1] && r3.kids[1].textContent === 'claude-laptop (agent) \u00b7 conflict save',
    r3.textContent);
  check('owner link-rewrite shows you and links updated',
    r2.kids[1] && r2.kids[1].textContent === 'you \u00b7 links updated',
    r2.textContent);
  check('legacy revision without writer/op renders clean timestamp only',
    r1.kids.length === 1 && !r1.textContent.includes('undefined'),
    r1.textContent);
  r4.onclick();
  check('clicking attributed revision passes writer/op label to openRev',
    opened.length === 1 && opened[0][0] === 4 && opened[0][1].includes('~nec \u00b7 remote edit'),
    JSON.stringify(opened));

  // Knowledge ops & hostile writer string safety
  const kAttr = ctx.__h.formatHistAttribution({ writer: '<img onerror=alert(1)>', writer_kind: 'agent', op: 'verify' });
  check('knowledge verify op formats cleanly',
    kAttr.text === '<img onerror=alert(1)> (agent) \u00b7 verified', kAttr.text);
}

check.done();
