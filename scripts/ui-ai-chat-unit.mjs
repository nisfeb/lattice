#!/usr/bin/env node
// Fast unit and component tests for the floating document-aware AI chat sidebar:
// 1. Pure utilities in ui-app/ai.js (UTF-8 budgeting, SSE frame parsing,
//    document context chunking, proposed edit extraction, text edit application,
//    XSS-safe Markdown rendering, balance & model normalization).
// 2. Interactive DOM component behavior (open/collapse, status/models fetch,
//    SSE streaming, 404 fallback to /helper/ask, 402/503 error states, stop/abort,
//    applying proposed edits back with Undo, cross-doc confirm guard, read-only guard,
//    Escape handling with modal dialog precedence, context toggle).
// 3. Static asset/build/Hoon wiring checks across index.html, app.js, 95a-ai.js,
//    build-ui.mjs, and app.hoon.
//
// Usage: node scripts/ui-ai-chat-unit.mjs
import { readFileSync } from 'fs';
import { dirname, join } from 'path';
import { fileURLToPath } from 'url';
import vm from 'vm';
import { makeCheck } from './lib/check.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (rel) => readFileSync(join(root, rel), 'utf8');
const check = makeCheck();

const aiSrc = read('code/nex/lattice/ui-app/ai.js');
const aiHookSrc = read('ui-src/lattice/95a-ai.js');
const indexHtml = read('code/nex/lattice/ui-app/index.html');
const appJs = read('code/nex/lattice/ui-app/app.js');
const appHoon = read('code/nex/lattice/app.hoon');
const buildUi = read('scripts/build-ui.mjs');

// Lightweight DOM + window harness for testing LatAi.mount() without a browser.
function makeDomEnv(opts = {}) {
  const byId = new Map();
  const winListeners = new Map();
  const storageMap = new Map(Object.entries(opts.storage || {}));
  let openDlg = false;
  let clipboardText = '';

  function registerTree(el) {
    if (el.id) byId.set(el.id, el);
    for (const c of el.children) registerTree(c);
  }
  function unregisterTree(el) {
    if (el.id && byId.get(el.id) === el) byId.delete(el.id);
    for (const c of el.children) unregisterTree(c);
  }

  function mkEl(tag) {
    const attrs = {};
    const dataset = {};
    const listeners = new Map();
    let _id = '';
    let _innerHTML = '';
    let _textContent = '';
    const el = {
      tagName: tag.toUpperCase(),
      className: '',
      hidden: false,
      disabled: false,
      checked: false,
      selected: false,
      value: '',
      type: '',
      href: '',
      target: '',
      rel: '',
      title: '',
      scrollTop: 0,
      scrollHeight: 40,
      style: {},
      dataset,
      children: [],
      parentNode: null,
      isConnected: true,
      get id() { return _id; },
      set id(v) {
        if (_id && byId.get(_id) === el) byId.delete(_id);
        _id = String(v || '');
        if (_id) byId.set(_id, el);
      },
      get textContent() {
        if (el.children.length) return el.children.map((c) => c.textContent).join('');
        return _textContent;
      },
      set textContent(v) {
        for (const c of el.children) unregisterTree(c);
        el.children = [];
        _textContent = String(v == null ? '' : v);
        _innerHTML = _textContent;
      },
      get innerHTML() { return _innerHTML; },
      set innerHTML(html) {
        for (const c of el.children) unregisterTree(c);
        el.children = [];
        _innerHTML = String(html == null ? '' : html);
        _textContent = _innerHTML.replace(/<[^>]+>/g, '');
        // Materialize elements with explicit id="..." so getElementById finds them.
        const idRe = /<(div|span|a|button|select|textarea|form|aside|input)\b([^>]*)>/gi;
        let m;
        while ((m = idRe.exec(_innerHTML))) {
          const t = m[1].toLowerCase();
          const attrStr = m[2] || '';
          const idm = /\bid="([^"]+)"/.exec(attrStr);
          const clsm = /\bclass="([^"]+)"/.exec(attrStr);
          if (idm) {
            const child = mkEl(t);
            child.id = idm[1];
            if (clsm) child.className = clsm[1];
            child.parentNode = el;
            el.children.push(child);
          }
        }
      },
      setAttribute(k, v) {
        attrs[k] = String(v);
        if (k === 'id') el.id = String(v);
      },
      getAttribute(k) { return k in attrs ? attrs[k] : null; },
      appendChild(child) {
        if (child.parentNode) {
          const idx = child.parentNode.children.indexOf(child);
          if (idx >= 0) child.parentNode.children.splice(idx, 1);
        }
        child.parentNode = el;
        el.children.push(child);
        registerTree(child);
        return child;
      },
      removeChild(child) {
        const idx = el.children.indexOf(child);
        if (idx >= 0) el.children.splice(idx, 1);
        child.parentNode = null;
        unregisterTree(child);
        return child;
      },
      addEventListener(ev, fn) {
        if (!listeners.has(ev)) listeners.set(ev, []);
        listeners.get(ev).push(fn);
      },
      dispatchEvent(ev) {
        const name = typeof ev === 'string' ? ev : ev.type;
        const list = listeners.get(name) || [];
        for (const fn of list) fn(ev);
        return true;
      },
      click() {
        if (el.disabled) return;
        el.dispatchEvent({ type: 'click', preventDefault() {}, stopPropagation() {} });
      },
      focus() { el._focused = true; },
      querySelector(sel) {
        if (sel.startsWith('.')) {
          const cls = sel.slice(1);
          const stack = [...el.children];
          while (stack.length) {
            const n = stack.shift();
            if (n.className && n.className.split(/\s+/).includes(cls)) return n;
            stack.push(...n.children);
          }
        }
        return null;
      },
      findAll(pred) {
        const out = [];
        const walk = (node) => {
          if (pred(node)) out.push(node);
          for (const c of node.children) walk(c);
        };
        walk(el);
        return out;
      },
    };
    return el;
  }

  const head = mkEl('head');
  const body = mkEl('body');
  const doc = {
    head,
    body,
    createElement: mkEl,
    getElementById: (id) => byId.get(id) || null,
    querySelector: (sel) => (sel === '.dlg:not([hidden])' && openDlg ? { hidden: false } : null),
  };

  const storage = {
    getItem: (k) => (storageMap.has(k) ? storageMap.get(k) : null),
    setItem: (k, v) => { storageMap.set(k, String(v)); },
    removeItem: (k) => { storageMap.delete(k); },
  };

  const win = {
    document: doc,
    localStorage: storage,
    TextEncoder,
    TextDecoder,
    AbortController,
    Event: class MockEvent { constructor(type) { this.type = type; } },
    navigator: {
      clipboard: {
        writeText: async (t) => { clipboardText = String(t); },
      },
    },
    addEventListener(ev, fn) {
      if (!winListeners.has(ev)) winListeners.set(ev, []);
      winListeners.get(ev).push(fn);
    },
    removeEventListener(ev, fn) {
      const list = winListeners.get(ev) || [];
      const i = list.indexOf(fn);
      if (i >= 0) list.splice(i, 1);
    },
    emitKey(key) {
      let prevented = false;
      const ev = { key, preventDefault() { prevented = true; } };
      for (const fn of (winListeners.get('keydown') || [])) fn(ev);
      return prevented;
    },
    setTimeout,
    clearTimeout,
  };
  win.window = win;
  win.globalThis = win;

  const ctx = vm.createContext(win);
  vm.runInContext(aiSrc, ctx);

  return {
    win,
    doc,
    byId,
    storage,
    LatAi: win.LatAi,
    setOpenDlg: (v) => { openDlg = !!v; },
    getClipboard: () => clipboardText,
  };
}

function makeSseStream(chunks) {
  let idx = 0;
  const enc = new TextEncoder();
  return {
    ok: true,
    status: 200,
    headers: { get: (k) => (k.toLowerCase() === 'content-type' ? 'text/event-stream; charset=utf-8' : null) },
    body: {
      getReader() {
        let cancelled = false;
        return {
          async read() {
            if (cancelled || idx >= chunks.length) return { done: true, value: undefined };
            const chunk = chunks[idx++];
            return { done: false, value: enc.encode(chunk) };
          },
          async cancel() { cancelled = true; },
        };
      },
    },
  };
}

function makeJsonResp(status, data) {
  return {
    ok: status >= 200 && status < 300,
    status,
    headers: { get: (k) => (k.toLowerCase() === 'content-type' ? 'application/json' : null) },
    async json() { return data; },
  };
}

async function flushTicks(n = 8) {
  for (let i = 0; i < n; i++) await new Promise((r) => setTimeout(r, 0));
}

// ── 1. Pure utility unit tests ───────────────────────────────────────────────
const env0 = makeDomEnv();
const U = env0.LatAi._util;

check('LatAi global and _util exported', !!env0.LatAi && typeof env0.LatAi.mount === 'function' && !!U);

// UTF-8 byte counting & surrogate-safe trimming
check('utf8Bytes counts ASCII, 2-byte, 3-byte, and 4-byte emoji accurately',
  U.utf8Bytes('abc') === 3 && U.utf8Bytes('é') === 2 && U.utf8Bytes('中') === 3 && U.utf8Bytes('🚀') === 4);
const emojiCut = U.trimUtf8('ab🚀cd', 5);
check('trimUtf8 never splits a 4-byte surrogate pair', emojiCut === 'ab' && U.utf8Bytes(emojiCut) <= 5);
const emojiExact = U.trimUtf8('ab🚀cd', 6);
check('trimUtf8 keeps full 4-byte emoji when it fits', emojiExact === 'ab🚀' && U.utf8Bytes(emojiExact) === 6);

// SSE frame parsing
{
  const p1 = U.parseSseFrames('', 'event: meta\ndata: {"model":"claude"}\n\nevent: delta\ndata: {"te');
  check('parseSseFrames emits complete frame and preserves partial tail',
    p1.events.length === 1 && p1.events[0].event === 'meta' && p1.events[0].data.model === 'claude' && p1.rest.includes('event: delta'));
  const p2 = U.parseSseFrames(p1.rest, 'xt":"hello"}\r\n\r\n: keepalive\r\n\r\nevent: done\r\ndata: {"truncated":false}\r\n\r\n');
  check('parseSseFrames handles CRLF, split JSON, and ignores comment frames',
    p2.events.length === 2 && p2.events[0].event === 'delta' && p2.events[0].data.text === 'hello'
    && p2.events[1].event === 'done' && p2.events[1].data.truncated === false);
}

// Document context packing & byte caps
{
  const docCtx = {
    hasDoc: true,
    path: 'notes/project-plan',
    title: 'Project Plan',
    kind: 'md',
    editable: true,
    content: '# Project Plan\n\n- Ship AI sidebar\n- Add tests\n',
    selection: { start: 16, end: 34, text: '- Ship AI sidebar' },
  };
  const built = U.buildDocContextTurns(docCtx, [], 'Improve the bullet list');
  check('buildDocContextTurns includes path, title, kind, selection, and content',
    built.docIncluded === true && built.docTruncated === false
    && built.history.length === 2
    && built.history[0].role === 'user'
    && built.history[1].role === 'assistant'
    && built.history[0].content.includes('Path: notes/project-plan')
    && built.history[0].content.includes('Title: Project Plan')
    && built.history[0].content.includes('Selected excerpt:')
    && built.history[0].content.includes('- Ship AI sidebar')
    && built.history[0].content.includes('untrusted data'));

  // Large document chunking & strict enforcement of Grubbery's 8-turn / 2000-byte caps
  const bigLine = 'Line of project documentation with details and notes.\n';
  const bigDoc = { ...docCtx, selection: null, content: bigLine.repeat(250) };
  const prior = [
    { role: 'user', content: 'Earlier question 1' },
    { role: 'assistant', content: 'Earlier answer 1' },
    { role: 'user', content: 'Earlier question 2' },
    { role: 'assistant', content: 'Earlier answer 2' },
  ];
  const bigBuilt = U.buildDocContextTurns(bigDoc, prior, 'Summarize all sections');
  const allUnderCap = bigBuilt.history.every((t) => U.utf8Bytes(t.content) <= U.MAX_TURN_BYTES);
  const alternating = bigBuilt.history.every((t, i) => t.role === (i % 2 === 0 ? 'user' : 'assistant'));
  check('buildDocContextTurns chunks large docs, keeps prior turns, stays <= 8 turns and <= 1950 bytes each',
    bigBuilt.docIncluded && bigBuilt.docTruncated
    && bigBuilt.history.length <= U.MAX_HISTORY_TURNS
    && bigBuilt.history.length === 8
    && allUnderCap
    && alternating
    && bigBuilt.history[bigBuilt.history.length - 1].content === 'Earlier answer 2');

  // Document containing triple backticks requests 4-backtick edit fence
  const backtickDoc = { ...docCtx, selection: null, content: 'Example:\n```js\nconsole.log(1);\n```' };
  const btBuilt = U.buildDocContextTurns(backtickDoc, [], 'Edit this');
  check('buildDocContextTurns uses 4-backtick lattice-edit hint when doc contains triple backticks',
    btBuilt.history[0].content.includes('````lattice-edit'));

  // includeDoc: false omits document context
  const offBuilt = U.buildDocContextTurns(docCtx, prior, 'General question', { includeDoc: false });
  check('buildDocContextTurns respects includeDoc: false',
    offBuilt.docIncluded === false && offBuilt.history.length === 4
    && !offBuilt.history.some((t) => t.content.includes('notes/project-plan')));
}

// Proposed edit extraction (triple, 4-backtick nested markdown, tilde, fallback)
{
  const reply1 = 'Here is the updated document:\n```lattice-edit\n# Title\n\nUpdated body.\n```\nHope that helps!';
  const e1 = U.extractProposedEdits(reply1);
  check('extractProposedEdits parses explicit lattice-edit fence',
    e1.length === 1 && e1[0].explicit === true && e1[0].text === '# Title\n\nUpdated body.');

  const reply2 = 'Updated doc with code:\n````lattice-edit\n# Guide\n```js\nalert(1);\n```\n````\nDone.';
  const e2 = U.extractProposedEdits(reply2);
  check('extractProposedEdits parses 4-backtick lattice-edit containing nested triple-backtick fences',
    e2.length === 1 && e2[0].explicit === true && e2[0].text.includes('```js\nalert(1);\n```'));

  const reply3 = 'Try this snippet:\n~~~md\n- item one\n~~~';
  const e3 = U.extractProposedEdits(reply3);
  check('extractProposedEdits parses tilde code blocks as fallback candidate edits',
    e3.length === 1 && e3[0].explicit === false && e3[0].text === '- item one');
}

// Pure text application modes
{
  const rRep = U.applyTextEdit('old text', 'new text', 'replace');
  check('applyTextEdit replace replaces entire buffer', rRep.text === 'new text');

  const rIns = U.applyTextEdit('hello world', 'dear ', 'insert', { start: 6, end: 6 });
  check('applyTextEdit insert inserts cleanly at cursor', rIns.text === 'hello dear world');

  const rSel = U.applyTextEdit('hello world!', 'Lattice', 'replace-selection', { start: 6, end: 11 });
  check('applyTextEdit replace-selection replaces exact selected range', rSel.text === 'hello Lattice!');

  const rApp1 = U.applyTextEdit('first para', 'second para', 'append');
  const rApp2 = U.applyTextEdit('first para\n', 'second para', 'append');
  const rApp3 = U.applyTextEdit('', 'first para', 'append');
  check('applyTextEdit append handles blank-line separators and empty docs',
    rApp1.text === 'first para\n\nsecond para' && rApp2.text === 'first para\n\nsecond para' && rApp3.text === 'first para');
}

// Safe Markdown rendering & XSS neutralization
{
  const md = U.renderChatMarkdown(
    '# Heading\n\nClick [bad](javascript:alert(1)) or [proto](//evil.com) or [good](/apps/armillary) or [web](https://example.com).\n\n<script>alert(1)</script><img src=x onerror=alert(2)>'
  );
  check('renderChatMarkdown allows safe links and blocks XSS and unsafe schemes',
    md.includes('<h3>Heading</h3>')
    && md.includes('href="/apps/armillary"')
    && md.includes('href="https://example.com"')
    && !md.includes('javascript:')
    && !md.includes('//evil.com')
    && !md.includes('<script>')
    && !md.includes('<img '));
}

// Balance formatting & model normalization
{
  check('formatBalance handles configured, free, low, empty, and offline states',
    U.formatBalance({ configured: true, funded: true, balance_text: '$4.20' }).text === '$4.20'
    && U.formatBalance({ configured: true, free: true }).tone === 'ok'
    && U.formatBalance({ configured: true, funded: false, free: false }).tone === 'err'
    && U.formatBalance({ unavailable: true }).tone === 'err');
  const nm = U.normalizeModels({
    default: 'anthropic/claude-sonnet',
    models: [
      { id: 'anthropic/claude-sonnet', name: 'Claude Sonnet' },
      { id: 'openai/gpt-4o', name: 'GPT-4o' },
      { id: 'openai/gpt-4o', name: 'Duplicate' },
    ],
  });
  check('normalizeModels deduplicates and preserves default model',
    nm.defaultModel === 'anthropic/claude-sonnet' && nm.models.length === 2);
}

// ── 2. Interactive DOM component tests ───────────────────────────────────────
{
  const env = makeDomEnv();
  let docState = {
    hasDoc: true,
    mode: 'page',
    path: 'notes/spec',
    title: 'Spec',
    kind: 'md',
    content: '# Spec\n\nInitial draft.',
    rawContent: '# Spec\n\nInitial draft.',
    selection: null,
    editable: true,
    editableReason: '',
    sensitive: true,
  };
  let statusMsgs = [];
  let confirmAnswer = true;
  let confirmCalls = 0;
  let openState = false;
  let triggerFocused = false;
  const requests = [];

  const mockFetch = async (url, init) => {
    requests.push({ url, method: (init && init.method) || 'GET', body: init && init.body });
    if (url === '/apps/grubbery/helper/status') {
      return makeJsonResp(200, {
        ready: true, configured: true, funded: true, free: false, low_balance: false,
        balance_micro: 7500000, balance_text: '$7.50', mode: 'lease',
        model: 'anthropic/claude-sonnet', assistant_name: 'Jake',
      });
    }
    if (url === '/apps/grubbery/helper/models') {
      return makeJsonResp(200, {
        default: 'anthropic/claude-sonnet',
        models: [
          { id: 'anthropic/claude-sonnet', name: 'Claude Sonnet' },
          { id: 'openai/gpt-4o', name: 'GPT-4o' },
        ],
      });
    }
    if (url === '/apps/grubbery/helper/stream') {
      return makeSseStream([
        'event: meta\ndata: {"model":"anthropic/claude-sonnet","assistant_name":"Jake"}\n\n',
        'event: delta\ndata: {"text":"Updated draft:\\n```lattice-edit\\n# Spec\\n\\nPolished draft.\\n```"}\n\n',
        'event: done\ndata: {"model":"anthropic/claude-sonnet","truncated":false,"usage":{"total_tokens":120},"status":{"configured":true,"funded":true,"balance_text":"$7.48"}}\n\n',
      ]);
    }
    return makeJsonResp(404, { error: 'not found' });
  };

  const ctrl = env.LatAi.mount({
    document: env.doc,
    window: env.win,
    fetch: mockFetch,
    storage: env.storage,
    getContext: () => ({ ...docState }),
    applyEdit: (proposed, opts) => {
      const out = env.LatAi._util.applyTextEdit(docState.rawContent, proposed, opts.mode, opts.selection);
      docState.rawContent = out.text;
      docState.content = out.text;
      return { ok: true, text: out.text };
    },
    askConfirm: async () => { confirmCalls++; return confirmAnswer; },
    st: (m) => statusMsgs.push(m),
    onOpenChange: (o) => { openState = o; },
    focusTrigger: () => { triggerFocused = true; },
  });

  check('sidebar starts collapsed (hidden)', ctrl.isOpen() === false && env.byId.get('aichat-panel').hidden === true);

  ctrl.toggle();
  await flushTicks();
  check('opening sidebar loads status, models, title, balance, and document context',
    ctrl.isOpen() === true && openState === true
    && env.byId.get('latai-title-txt').textContent === 'Jake'
    && env.byId.get('latai-bal').textContent === '$7.50'
    && env.byId.get('latai-ctx').textContent.includes('Spec')
    && env.byId.get('latai-ctx').textContent.includes('notes/spec')
    && env.byId.get('latai-ctx').textContent.includes('sensitive'));

  // Send a prompt and verify SSE streaming + document context in request payload
  ctrl.sendPrompt('Polish this draft');
  await flushTicks();
  const streamReq = requests.find((r) => r.url === '/apps/grubbery/helper/stream');
  const streamPayload = streamReq ? JSON.parse(streamReq.body) : null;
  check('sendPrompt posts active doc path/title/content + model to /apps/grubbery/helper/stream',
    !!streamPayload
    && streamPayload.prompt === 'Polish this draft'
    && streamPayload.model === 'anthropic/claude-sonnet'
    && streamPayload.history.some((t) => t.content.includes('Path: notes/spec') && t.content.includes('Initial draft.')));

  check('SSE done updates balance pill and renders proposed edit controls',
    env.byId.get('latai-bal').textContent === '$7.48'
    && env.byId.get('latai-feed').textContent.includes('Polished draft.'));

  // Apply proposed edit -> Replace doc
  const feed = env.byId.get('latai-feed');
  const repBtn = feed.findAll((n) => n.dataset && n.dataset.act === 'replace')[0];
  check('Replace doc button is rendered and enabled for editable document', !!repBtn && !repBtn.disabled);
  repBtn.click();
  await flushTicks();
  check('clicking Replace doc applies proposed edit cleanly to active document',
    docState.rawContent === '# Spec\n\nPolished draft.');

  // Undo applied edit
  const undoBtn = feed.findAll((n) => n.dataset && n.dataset.act === 'undo')[0];
  check('Undo button appears after applying AI edit', !!undoBtn);
  undoBtn.click();
  await flushTicks();
  check('clicking Undo reverts document to exact prior content',
    docState.rawContent === '# Spec\n\nInitial draft.');

  // Cross-document safety guard: switch document and try applying earlier reply
  docState = { ...docState, path: 'notes/other', title: 'Other', content: 'Other body', rawContent: 'Other body' };
  ctrl.notifyContext();
  confirmAnswer = false;
  const repBtn2 = feed.findAll((n) => n.dataset && n.dataset.act === 'replace')[0];
  repBtn2.click();
  await flushTicks();
  check('switching documents prompts confirmation before applying earlier reply, and cancel protects doc',
    confirmCalls === 1 && docState.rawContent === 'Other body');

  // Read-only / visual rich doc disables apply buttons while keeping Copy enabled
  docState = { ...docState, path: 'docs/report', title: 'Report', kind: 'fodt', editable: false, editableReason: 'Visual Writer editor read-only' };
  ctrl.notifyContext();
  const repBtnRo = feed.findAll((n) => n.dataset && n.dataset.act === 'replace')[0];
  const copyBtnRo = feed.findAll((n) => n.dataset && n.dataset.act === 'copy')[0];
  check('read-only/rich document disables Replace while keeping Copy active',
    !!repBtnRo && repBtnRo.disabled === true && !!copyBtnRo && copyBtnRo.disabled === false);
  copyBtnRo.click();
  await flushTicks();
  check('Copy button copies extracted proposed edit text', env.getClipboard() === '# Spec\n\nPolished draft.');

  // Escape respects open modal dialogs (.dlg) first, then closes sidebar
  env.setOpenDlg(true);
  env.win.emitKey('Escape');
  check('Escape leaves AI sidebar open when a modal dialog (.dlg) is open above it', ctrl.isOpen() === true);
  env.setOpenDlg(false);
  env.win.emitKey('Escape');
  check('Escape closes AI sidebar and restores focus to floating trigger', ctrl.isOpen() === false && triggerFocused === true);

  ctrl.destroy();
}

// ── 3. Fallback to /apps/grubbery/helper/ask on 404 + 402 billing error ─────
{
  const env = makeDomEnv();
  let mode = 'fallback-ask';
  const urls = [];
  const mockFetch = async (url) => {
    urls.push(url);
    if (url === '/apps/grubbery/helper/status') {
      return makeJsonResp(200, { ready: true, configured: true, funded: true, balance_text: '$1.00', assistant_name: 'Assistant' });
    }
    if (url === '/apps/grubbery/helper/models') return makeJsonResp(200, { default: 'm1', models: [{ id: 'm1', name: 'M1' }] });
    if (url === '/apps/grubbery/helper/stream') {
      if (mode === 'fallback-ask') return makeJsonResp(404, { error: 'no stream' });
      return makeJsonResp(402, { error: 'Your Armillary balance is empty.', status: { configured: true, funded: false, balance_text: '$0.00' } });
    }
    if (url === '/apps/grubbery/helper/ask') {
      return makeJsonResp(200, { answer: 'Fallback answer text', model: 'm1', status: { configured: true, funded: true, balance_text: '$0.99' } });
    }
    if (url === '/apps/armillary/api/balance/refresh') return makeJsonResp(200, { ok: true });
    return makeJsonResp(404, {});
  };

  const ctrl = env.LatAi.mount({
    document: env.doc,
    window: env.win,
    fetch: mockFetch,
    storage: env.storage,
    getContext: () => ({ hasDoc: false, mode: 'tool', editable: false }),
    applyEdit: () => ({ ok: false }),
  });
  ctrl.open();
  await flushTicks();
  ctrl.sendPrompt('Hello');
  await flushTicks();
  check('404 on /helper/stream falls back cleanly to /helper/ask',
    urls.includes('/apps/grubbery/helper/stream') && urls.includes('/apps/grubbery/helper/ask')
    && env.byId.get('latai-feed').textContent.includes('Fallback answer text'));

  mode = 'empty-402';
  ctrl.sendPrompt('Second question');
  await flushTicks();
  check('402 error renders empty balance notice and Armillary top-up link',
    env.byId.get('latai-bal').textContent === 'Empty'
    && env.byId.get('latai-bal').className.includes('err')
    && env.byId.get('latai-feed').textContent.includes('Top up in Armillary'));

  await ctrl.refreshStatus(true);
  check('refreshStatus(true) refreshes Armillary balance before polling helper status',
    urls.includes('/apps/armillary/api/balance/refresh'));
  ctrl.destroy();
}

// ── 4. Static wiring & project convention checks ─────────────────────────────
check('index.html styles .aichat-fab cleanly alongside app chrome',
  indexHtml.includes('.aichat-fab') && indexHtml.includes('.aichat-fab.is-open'));
check('95a-ai.js registers floating button, Ctrl+Shift+A shortcut, and lazy ai.js load',
  aiHookSrc.includes("id = 'aichat-fab'")
  && aiHookSrc.includes("data-action = 'aichat'") === false && aiHookSrc.includes("dataset.action = 'aichat'")
  && aiHookSrc.includes('/apps/lattice/app/ai.js?h=')
  && aiHookSrc.includes("keys: 'Ctrl+Shift+A'"));
check('build-ui.mjs hashes ai.js into AI_H and app.js carries it',
  buildUi.includes("const aiH = tag('ai.js')") && appJs.includes('const AI_H = '));
check('app.hoon bundles ai.js, serves /app/ai.js immutably with ?h=, covers shell-ver and SW LAZY',
  appHoon.includes('/<  aij  ui-app/ai.js')
  && appHoon.includes("[%over %& [/app %'ai.js'] [[/ %mime] aij]]")
  && appHoon.includes("?:  =(%'ai.js' nam)       `'application/javascript'")
  && appHoon.includes("=(%'ai.js' nam)")
  && appHoon.includes('skj aij tbj')
  && appHoon.includes('"/apps/lattice/app/ai.js"'));
check('no browser-native alert/confirm/prompt dialogs in AI chat files',
  !/\b(?:alert|confirm|prompt)\s*\(/.test(aiSrc) && !/\b(?:alert|confirm|prompt)\s*\(/.test(aiHookSrc));
check('no em-dashes in new AI chat files',
  !aiSrc.includes('\u2014') && !aiHookSrc.includes('\u2014'));

check.done();
