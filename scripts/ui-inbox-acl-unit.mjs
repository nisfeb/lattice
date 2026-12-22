#!/usr/bin/env node
// Fast local unit tests for:
// 1. Fast Inbox loading (73-comments.js + 73r-access.js): immediate visible tab,
//    single /inbox fast path with graceful split fallback, zero bgFetch stall,
//    direct badge update without redundant /notify-count, and non-blocking /comments-inbox.
// 2. Daily Note / Today's page (openBrief in 24-tools.js): no 404 probes on an empty
//    loaded tree, sets activeTab.start + URL + focus, and avoids duplicate unsaved tabs.
// 3. Redesigned Access & Groups panel (72-acl.js): unified read/edit grants, friendly
//    relative path resolution, collapsed grant form & bans, and hidden empty requests.
//
// Usage: node scripts/ui-inbox-acl-unit.mjs
import vm from 'vm';
import { makeCheck, read, cut } from './lib/check.mjs';

const L = 'ui-src/lattice/';
const check = makeCheck();

function El(tag) {
  this.tagName = tag.toUpperCase();
  this.kids = [];
  this.style = {};
  this.className = '';
  this.text = '';
  this.value = '';
  this.hidden = false;
  this.open = false;
  this.disabled = false;
  this.dataset = {};
  this.attrs = {};
  const cls = new Set();
  this.classList = {
    add: (...cs) => cs.forEach((c) => cls.add(c)),
    remove: (...cs) => cs.forEach((c) => cls.delete(c)),
    toggle: (c, on) => (on ? cls.add(c) : cls.delete(c)),
    contains: (c) => cls.has(c),
  };
}
El.prototype.setAttribute = function (k, v) { this.attrs[k] = String(v); };
El.prototype.getAttribute = function (k) { return this.attrs[k] ?? null; };
Object.defineProperty(El.prototype, 'textContent', {
  get() { return this.text + this.kids.map((k) => (typeof k === 'string' ? k : k.textContent)).join(''); },
  set(v) { this.text = String(v ?? ''); this.kids = []; },
});
Object.defineProperty(El.prototype, 'childElementCount', {
  get() { return this.kids.filter((k) => k instanceof El).length; },
});
El.prototype.append = function (...ks) { this.kids.push(...ks); };
El.prototype.appendChild = function (k) { this.kids.push(k); return k; };
El.prototype.remove = function () {};
El.prototype.all = function (tag) {
  const out = [];
  for (const k of this.kids) {
    if (!(k instanceof El)) continue;
    if (!tag || k.tagName === tag.toUpperCase()) out.push(k);
    out.push(...k.all(tag));
  }
  return out;
};
El.prototype.querySelector = function (tag) { return this.all(tag)[0] || null; };

const json = (status, body) => ({
  ok: status >= 200 && status < 300,
  status,
  json: async () => body,
  clone() { return this; },
});

// ── 1. Fast Inbox loading ─────────────────────────────────────────────────
{
  const src = cut(L + '69-shared.js', /const knowOf = [\s\S]*?\n {2}const swmRead = .*/, 'swm helpers') + '\n'
    + read(L + '73r-access.js') + '\n'
    + read(L + '73-comments.js')
    + '\n;this.T = { cmLoad, ibShow, loadComments, refreshInboxBadge, isSelfCommentActivity, filterActivity, get ibTab() { return ibTab; }, get acts() { return acts; }, get held() { return held; }, get pend() { return askPend; } };';

  function bootInbox({ routes = {}, ourShip = '~zod' } = {}) {
    const tabHeld = new El('button'); tabHeld.dataset.ib = 'held';
    const tabAct = new El('button'); tabAct.dataset.ib = 'act';
    const tabCm = new El('button'); tabCm.dataset.ib = 'cm';
    const els = {
      cmwrap: new El('div'),
      ibheld: new El('div'),
      ibact: new El('div'),
      cmlist: new El('div'),
      cmsum: new El('span'),
      ibreadall: new El('button'),
      cmreload: new El('button'),
      'rb-inbox': new El('button'),
      reqlist: new El('div'),
      aclreqn: new El('span'),
      aclreq: new El('section'),
    };
    els.ibheld.hidden = true;
    els.ibact.hidden = true;
    els.cmlist.hidden = true;
    const calls = { busyFetch: [], fetch: [], bgFetch: [], st: [] };
    const dispatch = async (url, lane) => {
      calls[lane].push(url);
      const key = url.replace(/^\/apps\/lattice/, '');
      if (routes[key]) return routes[key](url);
      return json(404, { error: 'not found' });
    };
    const ctx = {
      api: '/apps/lattice',
      ourShip,
      sharedWithMe: [],
      grubPath: null, grubShip: null, curFolder: null, mode: 'pages', current: null,
      linkOf: () => null,
      $: (id) => els[id] || null,
      customElements: { define() {} },
      HTMLElement: class {},
      document: {
        createElement: (t) => new El(t),
        querySelectorAll: (sel) => (sel === '#cmwrap .ibtabs button' ? [tabHeld, tabAct, tabCm] : []),
      },
      localStorage: { getItem: () => null, setItem() {} },
      TextEncoder,
      tip: (el, t) => { el.title = t; return el; },
      st: (m, good = true) => calls.st.push([m, good]),
      askDanger: async () => true,
      errText: async (r) => (r ? ' ' + r.status : ''),
      mutate: async () => json(200, { ok: true }),
      busyFetch: (u) => dispatch(u, 'busyFetch'),
      fetch: (u) => dispatch(u, 'fetch'),
      bgFetch: (u) => dispatch(u, 'bgFetch'),
      openIn() {},
      browseIn() {},
      pickFolder() {},
      toolOpen() {},
      window: { focus() {} },
    };
    vm.runInNewContext(src, ctx);
    return { T: ctx.T, els, calls, tabs: { tabHeld, tabAct, tabCm } };
  }

  // Fast /inbox path: single request populates Held + Activity + Asks, paints immediately,
  // updates badge without /notify-count, and defers /comments-inbox until after /inbox.
  {
    let releaseInbox;
    let releaseComments;
    const inboxGate = new Promise((r) => { releaseInbox = r; });
    const commentsGate = new Promise((r) => { releaseComments = r; });
    const { T, els, calls } = bootInbox({
      routes: {
        '/inbox': async () => {
          await inboxGate;
          return json(200, {
            held: [],
            unread: 1,
            items: [{ id: '1', kind: 'share', who: '~nec', host: '~nec', where: '/apps/x/page/doc/code', title: 'doc', body: 'shared', when: 100, read: false }],
            asks: { pending: [{ ship: '~bus', path: '/apps/x/page/doc/code', name: 'doc', note: 'please', when: 101 }], sent: [] },
          });
        },
        '/comments-inbox': async () => {
          await commentsGate;
          return json(200, { items: [{ page: 'doc', id: 'c1', author: '~nec', when: 'now', body: 'hi' }], total: 1 });
        },
      },
    });
    const loadP = T.cmLoad();
    check('cmLoad reveals the active tab immediately before network finishes',
      els.ibact.hidden === false && /loading/.test(els.ibact.textContent));
    check('cmLoad starts with /inbox and does NOT block on /comments-inbox first',
      calls.busyFetch.length === 1 && calls.busyFetch[0] === '/apps/lattice/inbox');
    releaseInbox();
    await loadP;
    check('cmLoad never touches bgFetch on user open', calls.bgFetch.length === 0);
    check('cmLoad updates unread badge directly without calling /notify-count',
      els['rb-inbox'].dataset.n === '1'
      && !calls.bgFetch.some((u) => u.includes('/notify-count'))
      && !calls.busyFetch.some((u) => u.includes('/notify-count')));
    check('cmLoad populates activity and edit asks from single /inbox payload',
      T.acts.length === 1 && T.pend.length === 1 && els.aclreq.hidden === false);
    check('cmLoad kicks off /comments-inbox only AFTER /inbox settled',
      calls.busyFetch.length === 2 && calls.busyFetch[1] === '/apps/lattice/comments-inbox');
    releaseComments();
    await new Promise((r) => setTimeout(r, 0));
    check('comments still populate asynchronously once /comments-inbox finishes',
      els.cmlist.all('div').length > 0);
  }

  // Fallback path (older ship returning 404 for /inbox): uses foreground split routes, zero bgFetch.
  {
    const { T, els, calls } = bootInbox({
      routes: {
        '/inbox': async () => json(404, { error: 'not found' }),
        '/held-comments': async () => json(200, { items: [{ page: 'p', id: 'h1', author: '~comet', when: 1, body: 'hi' }] }),
        '/notify': async () => json(200, { items: [] }),
        '/access-requests': async () => json(200, { pending: [], sent: [] }),
        '/comments-inbox': async () => json(200, { items: [], total: 0 }),
      },
    });
    await T.cmLoad();
    check('older-ship fallback uses foreground fetch/busyFetch and zero bgFetch',
      calls.bgFetch.length === 0 && calls.fetch.includes('/apps/lattice/access-requests'));
    check('fallback auto-selects Held tab when held comments exist',
      T.ibTab === 'held' && els.ibheld.hidden === false && els['rb-inbox'].dataset.n === '1');
  }

  // User switching tabs while /inbox is in flight is not yanked back when /inbox settles,
  // and loading placeholder in Comments tab is kept while /comments-inbox is in flight.
  {
    let releaseInbox;
    let releaseComments;
    const inboxGate = new Promise((r) => { releaseInbox = r; });
    const commentsGate = new Promise((r) => { releaseComments = r; });
    const { T, els, tabs, calls } = bootInbox({
      routes: {
        '/inbox': async () => { await inboxGate; return json(200, { held: [], items: [], asks: { pending: [], sent: [] } }); },
        '/comments-inbox': async () => { await commentsGate; return json(200, { items: [], total: 0 }); },
      },
    });
    const loadP = T.cmLoad();
    tabs.tabCm.onclick();
    check('switching to Comments while loading keeps loading placeholder',
      /loading/.test(els.cmlist.textContent));
    releaseInbox();
    await loadP;
    check('switching tabs mid-load keeps the user on their chosen tab', T.ibTab === 'cm');
    check('re-entering cmLoad while on Comments still requests /inbox before /comments-inbox',
      calls.busyFetch[0] === '/apps/lattice/inbox');
    check('clicking Comments mid-load does not issue a duplicate /comments-inbox request',
      calls.busyFetch.filter((u) => u === '/apps/lattice/comments-inbox').length === 1);
    releaseComments();
    await new Promise((r) => setTimeout(r, 0));
  }

  // Non-404 /inbox failure (e.g. 500) does not spam split fallback endpoints, clears loading text, and does not paint badge.
  {
    const { T, els, calls } = bootInbox({
      routes: {
        '/inbox': async () => json(500, { error: 'boom' }),
        '/comments-inbox': async () => json(200, { items: [], total: 0 }),
      },
    });
    await T.cmLoad();
    check('500 from /inbox reports error without hammering split fallback routes',
      !calls.busyFetch.includes('/apps/lattice/held-comments')
      && !calls.busyFetch.includes('/apps/lattice/notify')
      && calls.st.some(([m, ok]) => /inbox failed/.test(m) && ok === false));
    check('500 from /inbox replaces loading placeholder with error text',
      els.ibact.textContent === 'Could not load inbox.' && els.ibheld.textContent === 'Could not load inbox.');
    check('500 from /inbox does not overwrite badge', els['rb-inbox'].dataset.n === undefined);
  }

  // Forced loadComments(true) supersedes an older in-flight comments fetch.
  {
    let releaseFirst;
    let callsN = 0;
    const firstGate = new Promise((r) => { releaseFirst = r; });
    const { T, els } = bootInbox({
      routes: {
        '/comments-inbox': async () => {
          callsN++;
          if (callsN === 1) {
            await firstGate;
            return json(200, { items: [{ page: 'stale', id: 'c1', author: '~nec', when: 'old', body: 'deleted' }], total: 1 });
          }
          return json(200, { items: [], total: 0 });
        },
      },
    });
    const p1 = T.loadComments(false);
    const p2 = T.loadComments(true);
    await p2;
    releaseFirst();
    await p1;
    check('forced loadComments(true) discards stale earlier response',
      !els.cmlist.textContent.includes('deleted'));
  }

  // Self-comment notification suppression: self comments/replies are dropped
  // from Activity and never increment the unread badge, while other ships'
  // comments, replies, shares, asks, and followed-folder updates are kept.
  {
    const { T, els } = bootInbox({
      ourShip: '~zod',
      routes: {
        '/inbox': async () => json(200, {
          held: [],
          unread: 1,
          items: [
            { id: 's1', kind: 'comment', who: '~zod', host: '~zod', where: 'notes/a', post: 0, title: '', body: 'note to self', when: 200, read: false },
          ],
          asks: { pending: [], sent: [] },
        }),
        '/comments-inbox': async () => json(200, { items: [], total: 0 }),
      },
    });
    await T.cmLoad();
    check('self-comment-only /inbox payload produces empty Activity and no unread badge',
      T.acts.length === 0
      && els['rb-inbox'].dataset.n === undefined
      && els.ibreadall.hidden === true
      && /No activity yet/.test(els.ibact.textContent));
  }

  // Self-comment suppression works even before ourShip finishes loading (who === host),
  // while preserving other ships' comments, remote host replies, and non-comment items.
  {
    const { T, els } = bootInbox({
      ourShip: '',
      routes: {
        '/inbox': async () => json(200, {
          held: [],
          unread: 6,
          items: [
            { id: 's1', kind: 'comment', who: '~zod', host: '~zod', where: 'notes/a', post: 0, title: '', body: 'self comment', when: 200, read: false },
            { id: 's2', kind: 'reply', who: '~zod', host: '~zod', where: 'main', post: 1, title: 'T', body: 'self reply', when: 201, read: false },
            { id: 'p1', kind: 'comment', who: '~nec', host: '~zod', where: 'notes/a', post: 0, title: '', body: 'peer comment', when: 202, read: false },
            { id: 'r1', kind: 'remote', who: '~nec', host: '~nec', where: 'main', post: 2, title: 'Board', body: 'host replied', when: 203, read: false },
            { id: 'sh1', kind: 'share', who: '~bus', host: '~bus', where: '/apps/x/page/doc/code', post: 0, title: 'doc', body: 'shared doc', when: 204, read: false },
            { id: 'f1', kind: 'folder', who: '~bus', host: '~bus', where: '/docs', post: 2, title: '2 new pages in /docs from ~bus', body: '', when: 205, read: false },
          ],
          asks: { pending: [], sent: [] },
        }),
        '/comments-inbox': async () => json(200, { items: [], total: 0 }),
      },
    });
    await T.cmLoad();
    check('mixed /inbox payload drops self comments/replies and preserves other-ship activity',
      T.acts.map((a) => a.id).join(',') === 'p1,r1,sh1,f1',
      T.acts.map((a) => a.id).join(','));
    check('unread badge counts only other-ship activity after self-comment filtering',
      els['rb-inbox'].dataset.n === '4'
      && els.ibact.textContent.includes('peer comment')
      && !els.ibact.textContent.includes('self comment')
      && els.ibact.textContent.includes('host replied'));
  }

  // Fallback /notify path (older ship returning 404 for /inbox) also filters self-comments
  // and self-remote replies while preserving other-ship notifications.
  {
    const { T, els } = bootInbox({
      ourShip: '~zod',
      routes: {
        '/inbox': async () => json(404, { error: 'not found' }),
        '/held-comments': async () => json(200, { items: [] }),
        '/notify': async () => json(200, {
          items: [
            { id: 's1', kind: 'comment', who: '~zod', host: '~zod', where: 'notes/a', post: 0, title: '', body: 'self fallback', when: 300, read: false },
            { id: 'sr1', kind: 'remote', who: '~zod', host: '~nec', where: 'main', post: 1, title: 'T', body: 'self remote', when: 301, read: false },
            { id: 'p1', kind: 'comment', who: '~sampel-palnet', host: '~zod', where: 'notes/a', post: 0, title: '', body: 'other ship note', when: 302, read: false },
          ],
        }),
        '/access-requests': async () => json(200, { pending: [], sent: [] }),
        '/comments-inbox': async () => json(200, { items: [], total: 0 }),
      },
    });
    await T.cmLoad();
    check('fallback /notify path suppresses self comments/remote replies and delivers other-ship comments',
      T.acts.length === 1 && T.acts[0].id === 'p1'
      && els['rb-inbox'].dataset.n === '1'
      && els.ibact.textContent.includes('other ship note')
      && !els.ibact.textContent.includes('self fallback')
      && !els.ibact.textContent.includes('self remote'));
  }

  // Edge cases: null ourShip, whitespace/case normalization, remote items with
  // distinct who/host, and /notify-count badge refresh.
  {
    const { T, els } = bootInbox({
      ourShip: null,
      routes: {
        '/notify-count': async () => json(200, { held: 0, unread: 2 }),
      },
    });
    check('null ourShip safely suppresses self comment/reply with case and whitespace normalization',
      T.isSelfCommentActivity({ kind: 'comment', who: ' ~ZOD ', host: '~zod' }) === true
      && T.isSelfCommentActivity({ kind: 'reply', who: '~Zod', host: ' ~zod ' }) === true);
    check('null ourShip preserves remote replies where who differs from host or equals host',
      T.isSelfCommentActivity({ kind: 'remote', who: '~bus', host: '~nec' }) === false
      && T.isSelfCommentActivity({ kind: 'remote', who: '~nec', host: '~nec' }) === false);
    await T.refreshInboxBadge(true);
    check('refreshInboxBadge reflects server /notify-count unread tally',
      els['rb-inbox'].dataset.n === '2');
  }
}

// ── 2. Daily Note / Today's page (openBrief) ──────────────────────────────
{
  const briefSrc = cut(L + '24-tools.js', /const briefForms = [\s\S]*?async function openBrief[\s\S]*?\n {2}\}/, 'openBrief')
    + '\n;this.T = { openBrief, briefKey, briefForms };';

  function bootBrief({ nodes = [], treeLoaded = true, tabs = [], autosave = true, switchOk = true, openOk = true } = {}) {
    const calls = { fetch: [], openIn: [], startNamed: [], switchTab: [], st: [], tabsChanged: 0, focused: 0, replaceState: [] };
    let activeTab = tabs[0] || null;
    let current = null;
    const ctx = {
      api: '/apps/lattice',
      nodes,
      treeLoaded,
      get activeTab() { return activeTab; },
      get current() { return current; },
      allTabs: () => tabs,
      autosaveOn: () => autosave,
      src: { focus() { calls.focused++; } },
      history: { replaceState: (...a) => calls.replaceState.push(a) },
      fetch: async (u) => { calls.fetch.push(u); return json(404, {}); },
      openIn: async (kind, key) => {
        calls.openIn.push([kind, key]);
        if (!openOk) return false;
        if (key === '') {
          activeTab = { id: 't' + (tabs.length + 1), kind: 'page', key: '', start: null };
          tabs.push(activeTab);
          current = null;
        }
        return true;
      },
      switchTab: async (id) => {
        calls.switchTab.push(id);
        if (!switchOk) return false;
        activeTab = tabs.find((t) => t.id === id) || activeTab;
        return true;
      },
      startNamed: (k) => { calls.startNamed.push(k); },
      tabsChanged: () => { calls.tabsChanged++; },
      st: (m) => { calls.st.push(m); },
    };
    vm.runInNewContext(briefSrc, ctx);
    return { T: ctx.T, calls, tabs };
  }

  // New user with loaded empty tree: zero 404 probes, named unsaved tab, focused editor.
  {
    const { T, calls, tabs } = bootBrief({ nodes: [], treeLoaded: true, autosave: true });
    await T.openBrief({});
    const want = T.briefForms(new Date())[0];
    check('openBrief skips 404 /page-source probes when treeLoaded is true on empty workspace',
      calls.fetch.length === 0);
    check('openBrief starts today\'s note with activeTab.start, URL, tabsChanged, and focus',
      calls.startNamed[0] === want && tabs[0].start === want
      && calls.tabsChanged === 1 && calls.focused === 1
      && calls.replaceState.length === 1);
    check('openBrief gives clear non-Orrery status hint with autosave on',
      calls.st[0].includes("Today's note: " + want) && calls.st[0].includes('saves as you write'),
      calls.st[0]);
    // Clicking Today's page a second time routes through switchTab without duplicating.
    await T.openBrief({});
    check('re-clicking Today\'s page switches via switchTab without duplicating',
      calls.switchTab.length === 1 && calls.switchTab[0] === tabs[0].id
      && calls.openIn.length === 1 && calls.focused === 2);
  }

  // Real 21-tabs.js openIn and switchTab return false on cancel/failure so openBrief's guards fire.
  {
    const tabsSrc = read(L + '21-tabs.js');
    check('21-tabs.js openIn returns false on failed tabTo and cancelled guardDirty',
      tabsSrc.includes('if ((await tabTo(t)) === false) { tabs.splice(tabs.indexOf(t), 1); tabsChanged(); return false; }')
      && tabsSrc.includes('if (!(await guardDirty())) return false;'));
    check('21-tabs.js switchTab propagates tabTo result and returns false for unknown id',
      tabsSrc.includes('return t ? tabTo(t) : false;'));
  }

  // Cancelling unsaved prompt on openIn does not wipe current unsaved tab.
  {
    const existingUnsaved = { id: 'u1', kind: 'page', key: '', start: null };
    const { T, calls } = bootBrief({ nodes: [], treeLoaded: true, tabs: [existingUnsaved], openOk: false });
    await T.openBrief({});
    check('cancelled openIn does not clobber unsaved page with startNamed',
      calls.startNamed.length === 0 && existingUnsaved.start === null);
  }

  // Failed switchTab to existing today tab does not steal focus.
  {
    const want = 'journal/' + (() => { const d = new Date(); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); })();
    const existing = { id: 't1', kind: 'page', key: '', start: want };
    const { T, calls } = bootBrief({ nodes: [], treeLoaded: true, tabs: [existing], switchOk: false });
    await T.openBrief({});
    check('failed switchTab does not steal focus', calls.switchTab.length === 1 && calls.focused === 0);
  }

  // Autosave off gives accurate manual-save status hint.
  {
    const { T, calls } = bootBrief({ nodes: [], treeLoaded: true, autosave: false });
    await T.openBrief({});
    check('openBrief status hint respects manual-save mode',
      calls.st[0].includes('Ctrl+S to save'), calls.st[0]);
  }

  // Before tree loads (treeLoaded=false, nodes=[]), falls back to probing the ship.
  {
    const { T, calls } = bootBrief({ nodes: [], treeLoaded: false });
    await T.openBrief({});
    check('openBrief probes ship only when tree has not loaded yet', calls.fetch.length === 3);
  }
}

// ── 3. Redesigned Access & Groups panel ───────────────────────────────────
{
  const aclSrc = read(L + '72-acl.js')
    + '\n;this.T = { aclMergedGrants, aclResolvePath, renderAcl, renderBans, renderPublished, setGroups: (g) => { permGroups = g; }, setBans: (b) => { banned = b; } };';

  const els = {
    aclgrid: new El('div'),
    aclsum: new El('span'),
    aclpaths: new El('datalist'),
    aclreload: new El('button'),
    aclnewbtn: new El('button'),
    aclnew: new El('input'),
    banadd: new El('button'),
    banship: new El('input'),
    banlist: new El('div'),
    aclbann: new El('span'),
    aclbans: new El('details'),
    publist: new El('div'),
    aclpub: new El('section'),
    aclold: new El('section'),
    acloldlist: new El('div'),
  };
  const saved = [];
  const ctx = {
    api: '/apps/lattice',
    selfBase: '/apps/lattice',
    nodes: [{ page: true, path: 'notes/plan', share: 'shared' }],
    treeShares: true,
    permGroups: [],
    permLegacy: [],
    permsLoaded: true,
    shortPath: (p) => p.replace(/^\/apps\/lattice\/page\//, ''),
    normShip: (s) => (s.startsWith('~') ? s : '~' + s),
    urbUrl: (p) => 'urb://~zod/' + p,
    cwUrl: (p) => 'https://ship.example/apps/lattice/c/' + p,
    urbMissing: () => 'unavailable',
    ico: (n) => `<svg data-ico="${n}"></svg>`,
    tip: (el, t) => { el.title = t; return el; },
    $: (id) => els[id] || null,
    customElements: { define() {} },
    HTMLElement: class {},
    document: { createElement: (t) => new El(t) },
    action() {},
    toolOpen() {},
    loadPerms() {},
    permSave: (g) => saved.push(JSON.parse(JSON.stringify(g))),
    askDanger: async () => true,
    busyFetch: async () => json(200, {}),
    fetch: async () => json(200, []),
    st() {},
    errText: async () => '',
    loadAsks: async () => true,
    renderAsks() {},
    browseIn() {},
    copyLink() {},
  };
  vm.runInNewContext(aclSrc, ctx);
  const { T } = ctx;

  check('aclResolvePath resolves relative page names under selfBase/page/',
    T.aclResolvePath('notes/plan') === '/apps/lattice/page/notes/plan'
    && T.aclResolvePath('/apps/lattice/pub') === '/apps/lattice/pub');

  const g = {
    name: 'family',
    ships: ['~nec'],
    peek: ['/apps/lattice/page/notes/plan', '/apps/lattice/page/docs', '/apps/lattice/page/docs/dir-index'],
    make: ['/apps/lattice/page/notes/plan'],
    poke: ['/apps/lattice/comment'],
    opaque: 2,
  };
  const merged = T.aclMergedGrants(g);
  check('aclMergedGrants deduplicates read+edit and strips /dir-index',
    merged.length === 2
    && merged[0].path === '/apps/lattice/page/notes/plan' && merged[0].edit === true
    && merged[1].path === '/apps/lattice/page/docs' && merged[1].edit === false,
    JSON.stringify(merged));

  T.setGroups([g]);
  T.renderAcl();
  const card = els.aclgrid.kids[0];
  check('aclCard renders group header with summary and unified grant chips',
    card.querySelector('b').textContent === 'family'
    && card.all('details').length === 2);
  const removeLinks = card.all('a').filter((a) => a.title && a.title.startsWith('remove /apps/lattice/'));
  check('aclCard preserves remove chip contract with shortened tail',
    removeLinks.length === 2
    && removeLinks[0].title === 'remove /apps/lattice/page/notes/plan'
    && removeLinks[0].textContent === 'notes/plan \u00d7');

  // Toggle Edit -> Read on first grant, and verify accessible label/pressed state
  const permBtns = card.all('button').filter((b) => b.className.includes('acl-perm'));
  check('unified grant renders Edit badge with accessible name and pressed state',
    permBtns.length === 2 && permBtns[0].textContent === 'Edit' && permBtns[1].textContent === 'Read'
    && permBtns[0].attrs['aria-label'] === 'Edit access to notes/plan'
    && permBtns[0].attrs['aria-pressed'] === 'true'
    && permBtns[1].attrs['aria-pressed'] === 'false');
  permBtns[0].onclick();
  check('clicking Edit badge switches grant to read-only while preserving peek',
    saved.length === 1 && saved[0].make.length === 0 && saved[0].peek.includes('/apps/lattice/page/notes/plan'));

  // Downgrading a make-only grant adds it to peek so read access is not revoked
  const makeOnly = { name: 'legacy-make', ships: ['~nec'], peek: [], make: ['/apps/lattice/page/notes/only'] };
  T.setGroups([makeOnly]);
  T.renderAcl();
  const makeOnlyBtn = els.aclgrid.kids[0].all('button').find((b) => b.className.includes('acl-perm'));
  makeOnlyBtn.onclick();
  check('downgrading a make-only grant adds the path to peek before dropping make',
    saved.at(-1).make.length === 0 && saved.at(-1).peek.includes('/apps/lattice/page/notes/only'));

  // Removing folder grant drops both folder path and its /dir-index bookkeeping line
  removeLinks[1].onclick();
  check('removing folder grant strips both folder path and /dir-index',
    saved.at(-1).peek.indexOf('/apps/lattice/page/docs') === -1
    && saved.at(-1).peek.indexOf('/apps/lattice/page/docs/dir-index') === -1);

  // Banlist disclosure stays collapsed when empty, opens once when non-empty, and stays shut if user closes it
  T.setBans([]);
  T.renderBans();
  check('banned ships disclosure stays collapsed with hidden count when empty',
    els.aclbans.open === false && els.aclbann.hidden === true);
  T.setBans(['~zod']);
  T.renderBans();
  check('banned ships disclosure opens with count badge when ships are banned',
    els.aclbans.open === true && els.aclbann.hidden === false && els.aclbann.textContent === '1');
  els.aclbans.open = false;
  T.renderBans();
  check('banned ships disclosure does not pop back open after user collapses it',
    els.aclbans.open === false);
}

check.done();
