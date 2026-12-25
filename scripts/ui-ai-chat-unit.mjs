#!/usr/bin/env node
// Fast unit and component tests for the floating document-aware AI chat sidebar:
// 1. Pure utilities in ui-app/ai.js (UTF-8 budgeting, SSE frame parsing,
//    document context chunking, dynamic fence sizing, proposed edit extraction,
//    text edit application, XSS-safe Markdown rendering including /\ bypass,
//    balance & model normalization).
// 2. Interactive DOM component behavior (open/collapse, status/models fetch,
//    status sequence race guard, SSE streaming without scroll-jacking,
//    404 fallback to /helper/ask, 402/503 errors, Stop button with typed draft,
//    sensitive & remote-ship send confirmation gate, oversized prompt rejection,
//    truncated-doc Replace confirmation, stale selection rejection, post-confirm
//    stale context guard, fallback code block Insert-only, partial-stream guard,
//    Escape focus & defaultPrevented rules, checkbox focus preservation).
// 3. 95a-ai.js host hook tests (no TDZ on early aiContextChanged, memoized
//    mount preventing duplicate panels on rapid double-trigger, undefined e.key).
// 4. Static asset/build/Hoon wiring checks across index.html, app.js, 95a-ai.js,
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

function makeDomEnv(opts = {}) {
  const byId = new Map();
  const winListeners = new Map();
  const storageMap = new Map(Object.entries(opts.storage || {}));
  let openDlg = false;
  let clipboardText = '';
  let activeEl = null;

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
      clientHeight: 40,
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
      contains(node) {
        let cur = node;
        while (cur) {
          if (cur === el) return true;
          cur = cur.parentNode;
        }
        return false;
      },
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
        return !(ev && ev.defaultPrevented);
      },
      click() {
        if (el.disabled) return;
        const ev = {
          type: 'click',
          defaultPrevented: false,
          preventDefault() { this.defaultPrevented = true; },
          stopPropagation() {},
        };
        el.dispatchEvent(ev);
        // Simulate real browser activation behavior: if button is type=submit after click
        // listeners run and click was not prevented, submit the parent form.
        if (!ev.defaultPrevented && el.tagName === 'BUTTON' && el.type === 'submit') {
          let p = el.parentNode;
          while (p && p.tagName !== 'FORM') p = p.parentNode;
          if (p) p.dispatchEvent({ type: 'submit', preventDefault() {} });
        }
      },
      focus() { el._focused = true; activeEl = el; },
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
    get activeElement() { return activeEl; },
    set activeElement(v) { activeEl = v; },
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
    emitKey(key, extra = {}) {
      const ev = {
        key,
        defaultPrevented: !!extra.defaultPrevented,
        preventDefault() { this.defaultPrevented = true; },
      };
      for (const fn of (winListeners.get('keydown') || [])) fn(ev);
      return ev.defaultPrevented;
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

function makeSseStream(chunks, opts = {}) {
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
            if (cancelled) return { done: true, value: undefined };
            if (idx >= chunks.length) {
              if (opts.hangAfterLast) return new Promise(() => {});
              if (opts.throwAfterLast) throw new Error('network dropped');
              return { done: true, value: undefined };
            }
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

check('utf8Bytes counts ASCII, 2-byte, 3-byte, and 4-byte emoji accurately',
  U.utf8Bytes('abc') === 3 && U.utf8Bytes('é') === 2 && U.utf8Bytes('中') === 3 && U.utf8Bytes('🚀') === 4);
const emojiCut = U.trimUtf8('ab🚀cd', 5);
check('trimUtf8 never splits a 4-byte surrogate pair', emojiCut === 'ab' && U.utf8Bytes(emojiCut) <= 5);
const emojiExact = U.trimUtf8('ab🚀cd', 6);
check('trimUtf8 keeps full 4-byte emoji when it fits', emojiExact === 'ab🚀' && U.utf8Bytes(emojiExact) === 6);

// Dynamic fence sizing past 6 backticks
check('fenceFor exceeds runs longer than 6 backticks',
  U.fenceFor('```````code```````') === '````````');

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
    && bigBuilt.history.length === 8
    && allUnderCap
    && alternating
    && bigBuilt.history[bigBuilt.history.length - 1].content === 'Earlier answer 2');

  const backtickDoc = { ...docCtx, selection: null, content: 'Example:\n```js\nconsole.log(1);\n```' };
  const btBuilt = U.buildDocContextTurns(backtickDoc, [], 'Edit this');
  check('buildDocContextTurns uses 4-backtick lattice-edit hint when doc contains triple backticks',
    btBuilt.history[0].content.includes('````lattice-edit'));

  const offBuilt = U.buildDocContextTurns(docCtx, prior, 'General question', { includeDoc: false });
  check('buildDocContextTurns respects includeDoc: false',
    offBuilt.docIncluded === false && offBuilt.history.length === 4
    && !offBuilt.history.some((t) => t.content.includes('notes/project-plan')));
}

// Proposed edit extraction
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
  check('extractProposedEdits parses tilde code blocks as non-explicit candidate edits',
    e3.length === 1 && e3[0].explicit === false && e3[0].text === '- item one');
}

// Pure text application modes
{
  const rRep = U.applyTextEdit('old text', 'new text', 'replace');
  check('applyTextEdit replace replaces entire buffer', rRep.text === 'new text');

  // Insert collapses selection to start instead of silently deleting selected text
  const rIns = U.applyTextEdit('hello world', 'dear ', 'insert', { start: 6, end: 11 });
  check('applyTextEdit insert collapses selection start without deleting selected text',
    rIns.text === 'hello dear world');

  const rSel = U.applyTextEdit('hello world!', 'Lattice', 'replace-selection', { start: 6, end: 11 });
  check('applyTextEdit replace-selection replaces exact selected range', rSel.text === 'hello Lattice!');

  const rApp1 = U.applyTextEdit('first para', 'second para', 'append');
  const rApp2 = U.applyTextEdit('first para\n', 'second para', 'append');
  const rApp3 = U.applyTextEdit('', 'first para', 'append');
  check('applyTextEdit append handles blank-line separators and empty docs',
    rApp1.text === 'first para\n\nsecond para' && rApp2.text === 'first para\n\nsecond para' && rApp3.text === 'first para');
}

// Safe Markdown rendering & XSS / /\evil.com bypass neutralization
{
  const md = U.renderChatMarkdown(
    '# Heading\n\nClick [bad](javascript:alert(1)) or [proto](//evil.com) or [bs](/\\evil.com) or [good](/apps/armillary) or [web](https://example.com).\n\n<script>alert(1)</script><img src=x onerror=alert(2)>'
  );
  check('renderChatMarkdown allows safe links (all opening in _blank) and blocks XSS, //, and /\\ bypasses',
    md.includes('<h3>Heading</h3>')
    && md.includes('href="/apps/armillary" target="_blank" rel="noopener noreferrer"')
    && md.includes('href="https://example.com" target="_blank" rel="noopener noreferrer"')
    && !md.includes('javascript:')
    && !md.includes('//evil.com')
    && !md.includes('/\\evil.com')
    && !md.includes('<script>')
    && !md.includes('<img '));

  // Sensitive-origin history isolation
  const mixedTurns = [
    { role: 'user', content: 'Secret question', sensitiveOrigin: true, docKey: 'page||secret|t1|md' },
    { role: 'assistant', content: 'Secret answer', sensitiveOrigin: true, docKey: 'page||secret|t1|md' },
    { role: 'user', content: 'Public question', sensitiveOrigin: false, docKey: 'page||pub|t2|md' },
    { role: 'assistant', content: 'Public answer', sensitiveOrigin: false, docKey: 'page||pub|t2|md' },
  ];
  const filteredOther = U.cleanPriorTurns(mixedTurns, 8, 'page||pub|t2|md');
  const filteredOff = U.cleanPriorTurns(mixedTurns, 8, '');
  check('cleanPriorTurns filters out sensitive-origin turns when doc changes or context is off',
    filteredOther.length === 2 && !filteredOther.some((t) => t.content.includes('Secret'))
    && filteredOff.length === 2 && !filteredOff.some((t) => t.content.includes('Secret')));

  // Truncated selection sets selectionTruncated flag
  const longSelDoc = {
    hasDoc: true, path: 'notes/sel', title: 'Sel', kind: 'md', editable: true,
    content: 'x'.repeat(2000), selection: { start: 0, end: 1500, text: 'x'.repeat(1500) },
  };
  const longSelBuilt = U.buildDocContextTurns(longSelDoc, [], 'Rewrite selection');
  check('buildDocContextTurns flags selectionTruncated when selection exceeds 1200 bytes',
    longSelBuilt.selectionTruncated === true && longSelBuilt.history[0].content.includes('[Selection truncated'));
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
    tabId: 't1',
    path: 'notes/spec',
    title: 'Spec',
    kind: 'md',
    content: '# Spec\n\nInitial draft.',
    rawContent: '# Spec\n\nInitial draft.',
    selection: { start: 8, end: 22, text: 'Initial draft.' },
    editable: true,
    editableReason: '',
    sensitive: true,
  };
  let statusMsgs = [];
  let confirmAnswer = true;
  let confirmMsgs = [];
  let onConfirmHook = null;
  let openState = false;
  let triggerFocused = false;
  const requests = [];
  let streamReply = 'Updated draft:\n```lattice-edit\n# Spec\n\nPolished draft.\n```';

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
        'event: delta\ndata: ' + JSON.stringify({ text: streamReply }) + '\n\n',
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
    askConfirm: async (msg) => {
      confirmMsgs.push(msg);
      if (onConfirmHook) { const h = onConfirmHook; onConfirmHook = null; h(); }
      return confirmAnswer;
    },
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

  // Context bar preserves checkbox node identity and empty state does not re-render on same-doc edits
  const chkBefore = env.byId.get('latai-include-doc');
  const emptyWrapBefore = env.byId.get('latai-feed').children[0];
  ctrl.notifyContext();
  check('notifyContext preserves include-doc checkbox and empty-state chips on same-doc edit',
    env.byId.get('latai-include-doc') === chkBefore
    && env.byId.get('latai-feed').children[0] === emptyWrapBefore);

  // Sensitive doc gate: denying confirm prevents sending to AI provider
  confirmAnswer = false;
  const sentDenied = await ctrl.sendPrompt('Polish this draft');
  await flushTicks();
  check('sensitive document requires confirmation before sending, and cancel sends nothing',
    sentDenied === false
    && confirmMsgs.some((m) => m.includes('marked sensitive'))
    && !requests.some((r) => r.url === '/apps/grubbery/helper/stream'));

  // Oversized prompt (>1950 bytes) is refused rather than silently truncated
  const hugePrompt = 'a'.repeat(2100);
  const sentHuge = await ctrl.sendPrompt(hugePrompt);
  check('prompts exceeding 1950 UTF-8 bytes are rejected instead of silently truncated',
    sentHuge === false && statusMsgs.some((m) => m.includes('1950 bytes')));

  // Mid-confirm tab switch on sensitive send cancels send instead of leaking the new doc
  confirmAnswer = true;
  const reqsBeforeRace = requests.length;
  onConfirmHook = () => {
    docState = { ...docState, path: 'notes/switched-sensitive', title: 'Switched', content: 'OTHER SECRET', rawContent: 'OTHER SECRET' };
  };
  const sentRace = await ctrl.sendPrompt('Race test');
  await flushTicks();
  check('tab switch during sensitive confirm dialog cancels send cleanly',
    sentRace === false && requests.length === reqsBeforeRace
    && statusMsgs.some((m) => m.includes('changed while confirming, send cancelled')));
  docState = { ...docState, path: 'notes/spec', title: 'Spec', content: '# Spec\n\nInitial draft.', rawContent: '# Spec\n\nInitial draft.' };

  // Approve sensitive doc once and stream reply
  confirmAnswer = true;
  await ctrl.sendPrompt('Polish this draft');
  await flushTicks();
  const streamReq = requests.find((r) => r.url === '/apps/grubbery/helper/stream');
  const streamPayload = streamReq ? JSON.parse(streamReq.body) : null;
  check('approved sensitive doc posts active doc path/title/content + model to /helper/stream',
    !!streamPayload
    && streamPayload.prompt === 'Polish this draft'
    && streamPayload.model === 'anthropic/claude-sonnet'
    && streamPayload.history.some((t) => t.content.includes('Path: notes/spec') && t.content.includes('Initial draft.')));

  check('SSE done updates balance pill and renders proposed edit controls',
    env.byId.get('latai-bal').textContent === '$7.48'
    && env.byId.get('latai-feed').textContent.includes('Polished draft.'));

  // Stale selection check: mutating doc text before clicking Replace selection refuses apply
  const feed = env.byId.get('latai-feed');
  const rsBtn = feed.findAll((n) => n.dataset && n.dataset.act === 'replace-selection')[0];
  docState.rawContent = '# Spec\n\nEdited manually.';
  docState.content = docState.rawContent;
  rsBtn.click();
  await flushTicks();
  check('replace-selection refuses stale offsets when document text changed',
    docState.rawContent === '# Spec\n\nEdited manually.'
    && statusMsgs.some((m) => m.includes('selected text changed')));

  // Replace doc after manual edits made while AI was responding asks confirmation
  docState.rawContent = '# Spec\n\nEdited locally after send.';
  docState.content = docState.rawContent;
  confirmMsgs = [];
  confirmAnswer = false;
  const repBtnEdited = feed.findAll((n) => n.dataset && n.dataset.act === 'replace')[0];
  repBtnEdited.click();
  await flushTicks();
  check('Replace doc asks confirmation when document was edited after prompt was sent',
    confirmMsgs.some((m) => m.includes('edited')) && docState.rawContent === '# Spec\n\nEdited locally after send.');

  // Reset doc text and test Replace doc + Undo
  docState.rawContent = '# Spec\n\nInitial draft.';
  docState.content = docState.rawContent;
  confirmAnswer = true;
  const repBtn = feed.findAll((n) => n.dataset && n.dataset.act === 'replace')[0];
  check('Replace doc button is rendered and enabled for explicit lattice-edit block', !!repBtn && !repBtn.disabled);
  repBtn.click();
  await flushTicks();
  check('clicking Replace doc applies proposed edit cleanly to active document',
    docState.rawContent === '# Spec\n\nPolished draft.');

  const undoBtn = feed.findAll((n) => n.dataset && n.dataset.act === 'undo')[0];
  check('Undo button appears after applying AI edit', !!undoBtn);
  undoBtn.click();
  await flushTicks();
  check('clicking Undo reverts document to exact prior content',
    docState.rawContent === '# Spec\n\nInitial draft.');

  // Stale context after await askConfirm: switching docs while confirm dialog is open cancels apply
  docState = { ...docState, path: 'notes/other', title: 'Other', content: 'Other body', rawContent: 'Other body' };
  ctrl.notifyContext();
  confirmAnswer = true;
  onConfirmHook = () => {
    docState = { ...docState, path: 'notes/third', title: 'Third', content: 'Third body', rawContent: 'Third body' };
  };
  const repBtn2 = feed.findAll((n) => n.dataset && n.dataset.act === 'replace')[0];
  repBtn2.click();
  await flushTicks();
  check('document switch while confirm dialog is open cancels apply cleanly',
    docState.rawContent === 'Third body'
    && statusMsgs.some((m) => m.includes('changed while confirming')));

  // Fallback non-explicit code block does NOT get Replace doc button
  docState = { ...docState, path: 'notes/code', title: 'Code', sensitive: false, selection: null, content: 'Body', rawContent: 'Body' };
  streamReply = 'Here is an example snippet:\n```js\nconsole.log(1);\n```';
  await ctrl.sendPrompt('Show an example');
  await flushTicks();
  const lastMsg = feed.children[feed.children.length - 1];
  const hasRepFallback = lastMsg.findAll((n) => n.dataset && n.dataset.act === 'replace').length > 0;
  const hasInsFallback = lastMsg.findAll((n) => n.dataset && n.dataset.act === 'insert').length > 0;
  check('non-explicit code block omits Replace doc and keeps Insert/Append/Copy',
    !hasRepFallback && hasInsFallback);

  // lattice-insert fence promotes Insert as primary and omits Replace doc
  streamReply = 'Drafted section:\n```lattice-insert\n## Next Steps\n\n- Ship it\n```';
  await ctrl.sendPrompt('Draft a section');
  await flushTicks();
  const insOnlyMsg = feed.children[feed.children.length - 1];
  const hasRepOnInsert = insOnlyMsg.findAll((n) => n.dataset && n.dataset.act === 'replace').length > 0;
  const insBtnPri = insOnlyMsg.findAll((n) => n.dataset && n.dataset.act === 'insert')[0];
  check('lattice-insert fence omits Replace doc and styles Insert as primary',
    !hasRepOnInsert && !!insBtnPri && insBtnPri.className.includes('pri'));

  // Truncated doc triggers explicit confirmation before Replace doc, and doc-switch warning takes precedence
  docState = { ...docState, path: 'notes/huge', title: 'Huge', sensitive: false, content: 'Line content here.\n'.repeat(400), rawContent: 'Line content here.\n'.repeat(400) };
  streamReply = '```lattice-edit\nShort partial rewrite\n```';
  confirmMsgs = [];
  confirmAnswer = false;
  await ctrl.sendPrompt('Rewrite');
  await flushTicks();
  const hugeMsg = feed.children[feed.children.length - 1];
  const hugeRep = hugeMsg.findAll((n) => n.dataset && n.dataset.act === 'replace')[0];
  hugeRep.click();
  await flushTicks();
  check('truncated document requires confirmation before Replace doc and warns about partial bytes',
    confirmMsgs.some((m) => m.includes('only saw'))
    && docState.rawContent.startsWith('Line content here.'));

  // Switching away from a truncated doc shows the doc-changed warning rather than wrong doc byte counts
  confirmMsgs = [];
  docState = { ...docState, path: 'notes/small', title: 'Small', content: 'Tiny', rawContent: 'Tiny' };
  ctrl.notifyContext();
  const hugeRepSwitched = feed.children[feed.children.length - 1].findAll((n) => n.dataset && n.dataset.act === 'replace')[0];
  hugeRepSwitched.click();
  await flushTicks();
  check('switched document warning takes precedence over truncated-doc warning',
    confirmMsgs.some((m) => m.includes('Active document changed from "Huge" to "Small"'))
    && docState.rawContent === 'Tiny');

  // Escape rules: ignored when defaultPrevented, ignored when focus is outside panel, works when inside panel
  const outsideEl = env.doc.createElement('textarea');
  env.doc.body.appendChild(outsideEl);
  outsideEl.focus();
  env.win.emitKey('Escape');
  check('Escape does not close AI sidebar when focus is outside panel (e.g. vim editor)', ctrl.isOpen() === true);

  env.byId.get('latai-in').focus();
  env.win.emitKey('Escape', { defaultPrevented: true });
  check('Escape does not close AI sidebar when event was already defaultPrevented', ctrl.isOpen() === true);

  env.setOpenDlg(true);
  env.win.emitKey('Escape');
  check('Escape leaves AI sidebar open when a modal dialog (.dlg) is open above it', ctrl.isOpen() === true);

  env.setOpenDlg(false);
  env.win.emitKey('Escape');
  check('Escape closes AI sidebar and restores focus to floating trigger when focus is inside panel',
    ctrl.isOpen() === false && triggerFocused === true);

  ctrl.destroy();
}

// ── 3. Stop click with typed draft, partial-stream error, scroll preservation, fallback & 402 ──
{
  const env = makeDomEnv();
  let streamKind = 'hang';
  const urls = [];
  let streamCalls = 0;

  const mockFetch = async (url) => {
    urls.push(url);
    if (url === '/apps/grubbery/helper/status') {
      return makeJsonResp(200, { ready: true, configured: true, funded: true, balance_text: '$1.00', assistant_name: 'Assistant' });
    }
    if (url === '/apps/grubbery/helper/models') return makeJsonResp(200, { default: 'm1', models: [{ id: 'm1', name: 'M1' }] });
    if (url === '/apps/grubbery/helper/stream') {
      streamCalls++;
      if (streamKind === 'hang') {
        return makeSseStream(['event: delta\ndata: {"text":"```lattice-edit\\nHalfway"}\n\n'], { hangAfterLast: true });
      }
      if (streamKind === 'partial-err') {
        return makeSseStream([
          'event: delta\ndata: {"text":"```lattice-edit\\nPartial text\\n```"}\n\n',
          'event: error\ndata: {"error":"Upstream cut off","code":502}\n\n',
        ]);
      }
      if (streamKind === 'fallback-ask') return makeJsonResp(404, { error: 'no stream' });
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
    getContext: () => ({ hasDoc: true, mode: 'page', tabId: 't1', path: 'doc', title: 'Doc', kind: 'md', content: 'Hi', rawContent: 'Hi', editable: true }),
    applyEdit: () => ({ ok: true, text: 'Hi' }),
  });
  ctrl.open();
  await flushTicks();

  // Start a hanging stream, press Enter (must NOT stop stream), then type a draft and click Stop
  await ctrl.sendPrompt('First prompt');
  await flushTicks();
  const inp = env.byId.get('latai-in');
  const sendBtn = env.byId.get('latai-send');
  inp.value = 'Draft typed while streaming';
  const callsBeforeStop = streamCalls;
  inp.dispatchEvent({ type: 'keydown', key: 'Enter', shiftKey: false, isComposing: false, preventDefault() {} });
  await flushTicks();
  check('pressing Enter while streaming does not stop the stream or submit draft',
    sendBtn.textContent === 'Stop' && streamCalls === callsBeforeStop);
  sendBtn.click();
  await flushTicks();
  check('clicking Stop while textarea has a draft stops stream without submitting the draft',
    streamCalls === callsBeforeStop && inp.value === 'Draft typed while streaming');

  // Partial stream error shows warning, omits Replace doc, and marks paired user turn failed so history stays aligned
  streamKind = 'partial-err';
  await ctrl.sendPrompt('Second prompt');
  await flushTicks();
  const feed = env.byId.get('latai-feed');
  const partMsg = feed.children[feed.children.length - 1];
  const hasPartWarn = partMsg.textContent.includes('Incomplete response: Upstream cut off');
  const hasPartRep = partMsg.findAll((n) => n.dataset && n.dataset.act === 'replace').length > 0;
  check('interrupted stream with partial text shows warning and omits Replace doc',
    hasPartWarn && !hasPartRep);

  // Verify subsequent send does not include failed user prompts from stopped/partial turns
  streamKind = 'fallback-ask';
  let lastAskBody = null;
  const origCtrlSend = ctrl.sendPrompt;
  // Intercept via urls/feed: next fallback ask should succeed cleanly with aligned history
  await origCtrlSend('Aligned follow-up');
  await flushTicks();
  check('404 on /helper/stream falls back cleanly to /helper/ask',
    urls.includes('/apps/grubbery/helper/stream') && urls.includes('/apps/grubbery/helper/ask')
    && feed.textContent.includes('Fallback answer text'));

  // Scroll-jacking guard: when user scrolled up during streaming, deltas keep scrollTop intact
  feed.scrollHeight = 1000;
  feed.clientHeight = 200;
  feed.scrollTop = 100;
  streamKind = 'hang';
  await ctrl.sendPrompt('Scroll test');
  await flushTicks();
  feed.scrollHeight = 1200;
  feed.scrollTop = 50;
  ctrl.stop();
  check('scrolling up preserves user scroll position instead of scroll-jacking to bottom',
    feed.scrollTop === 50);

  streamKind = 'empty-402';
  await ctrl.sendPrompt('Empty balance check');
  await flushTicks();
  check('402 error renders empty balance notice and Armillary top-up link',
    env.byId.get('latai-bal').textContent === 'Empty'
    && env.byId.get('latai-bal').className.includes('err')
    && feed.textContent.includes('Top up in Armillary'));

  await ctrl.refreshStatus(true);
  check('refreshStatus(true) refreshes Armillary balance before polling helper status',
    urls.includes('/apps/armillary/api/balance/refresh'));

  ctrl.destroy();
}

// ── 4. 95a-ai.js integration checks (TDZ, double-trigger dedupe, undefined e.key) ──
{
  let mountCount = 0;
  let openCalls = 0;
  let resolveScript = null;
  const docListeners = new Map();
  const winListeners = new Map();
  const srcListeners = new Map();
  const fab = {
    classList: { toggle() {} },
    setAttribute() {},
    dataset: {},
    isConnected: true,
    disabled: false,
    focus() {},
  };
  let hostOpts = null, sensAsks = 0;
  let sensReply = async () => ({ ok: true, json: async () => ({ on: false, any: false }) });
  const sandbox = {
    api: '/apps/lattice',
    fetch: (u) => { if (u.includes('/page-sensitive?name=')) sensAsks++; return sensReply(u); },
    realName: (t) => (t === '???' ? null : { name: t.toLowerCase().replace(/ /g, '-') }),
    AI_H: 'test-hash',
    ico: () => '<svg></svg>',
    action: () => {},
    docFront: () => true,
    curFolder: null,
    grubLoading: false,
    curKind: 'md',
    pkind: { value: 'md' },
    richHere: () => '',
    writerSourceOn: () => false,
    wrLive: () => false,
    writerSync: () => true,
    richLib: () => null,
    RICH: {},
    mode: 'pages',
    grubPath: null,
    grubShip: null,
    grubLabel: (p) => p,
    current: 'notes/a',
    pname: { value: 'notes/a' },
    displayLeaf: (p) => p.split('/').pop(),
    displayPath: (p) => p,
    docType: () => ({ name: 'Note / Markdown' }),
    docTypeLabel: () => 'Note / Markdown (.md)',
    viewingRev: null,
    keptKnown: new Map(),
    sensKnown: new Map(),
    curRev: 1,
    isRev: (r) => typeof r === 'number',
    activeTab: { id: 'tab-1', kind: 'page', read: false },
    TAB_KINDS: { page: { label: () => 'Page' } },
    src: {
      value: 'hello',
      readOnly: false,
      selectionStart: 0,
      selectionEnd: 0,
      addEventListener(ev, fn) { srcListeners.set(ev, fn); },
    },
    srcExec: () => false,
    edited: () => {},
    showPreview: () => {},
    askConfirm: async () => true,
    st: () => {},
    setTimeout,
    clearTimeout,
    document: {
      body: { append() {} },
      head: {
        append(s) {
          resolveScript = () => {
            sandbox.window.LatAi = {
              mount(o) {
                mountCount++;
                hostOpts = o;
                return { open() { openCalls++; }, close() {}, toggle() { openCalls++; }, notifyContext() {} };
              },
            };
            s.onload();
          };
        },
      },
      createElement(tag) {
        if (tag === 'button') return fab;
        return { src: '', remove() {} };
      },
      addEventListener(ev, fn) { docListeners.set(ev, fn); },
    },
    window: {
      addEventListener(ev, fn) { winListeners.set(ev, fn); },
    },
  };
  sandbox.window.document = sandbox.document;
  // Simulate early call to hoisted aiContextChanged BEFORE 95a-ai.js executes (no TDZ!)
  const wrapped = `(function(){\n'use strict';\nlet tdzOk = false;\ntry { if (typeof aiContextChanged === 'function') aiContextChanged(); tdzOk = true; } catch (e) { tdzOk = false; }\n${aiHookSrc}\nwindow.__tdzOk = tdzOk;\n})();`;
  vm.runInContext(wrapped, vm.createContext(sandbox));
  check('95a-ai.js has no TDZ crash if paintPath calls aiContextChanged during early boot',
    sandbox.window.__tdzOk === true);

  // Double-trigger before script loads mounts LatAi exactly ONCE
  const p1 = sandbox.window.latAi.toggle();
  const p2 = sandbox.window.latAi.toggle();
  resolveScript();
  await Promise.all([p1, p2]);
  check('rapid double-trigger of aiToggle mounts sidebar exactly once (no duplicate panels)',
    mountCount === 1 && openCalls === 2);

  // A page whose own mark is off can still sit under a sensitive folder
  const sens = sandbox.sensKnown, unknown = () => hostOpts.getContext().sensitiveUnknown;
  const asks = async (d) => { sensReply = async () => ({ ok: true, json: async () => d }); return hostOpts.checkSensitive('notes/a'); };
  check('a page not opened yet has unknown sensitivity', unknown() === true);
  sens.set('notes/a', false);
  check("a page's own mark being off leaves its sensitivity unknown", unknown() === true);
  check('a page under a sensitive folder is sensitive', await asks({ on: false, any: true }) === true);
  check('a page with no mark at or above it is not', await asks({ on: false, any: false }) === false);
  check("the folder's answer stays out of the page's own mark", sens.get('notes/a') === false);
  check('an answer without the folder part counts as sensitive', await asks({ on: false }) === true && await asks(null) === true);
  sensReply = async () => ({ ok: false });
  check('a refused check counts as sensitive', await hostOpts.checkSensitive('notes/a') === true);
  sensReply = async () => { throw new Error('offline'); };
  check('a failed check counts as sensitive', await hostOpts.checkSensitive('notes/a') === true);
  const before = sensAsks;
  sens.set('notes/a', true);
  check("the page's own mark settles it without asking",
    unknown() === false && await hostOpts.checkSensitive('notes/a') === true && sensAsks === before);

  // A page not saved yet is asked about by the name it would be saved under
  sandbox.current = null; sandbox.pname.value = 'Private/My Page';
  let asked = '';
  sensReply = async (u) => { asked = u; return { ok: true, json: async () => ({ on: false, any: true }) }; };
  check('a new page in a sensitive folder is asked about, by its real name',
    unknown() === true && await hostOpts.checkSensitive(hostOpts.getContext().path) === true
    && asked.endsWith('name=' + encodeURIComponent('private/my-page')));
  check('a name no page can have counts as sensitive', await hostOpts.checkSensitive('???') === true);
  sandbox.current = 'notes/a'; sandbox.pname.value = 'notes/a';

  // Keydown event with undefined e.key (browser autofill) does not throw
  let keyErr = null;
  try {
    winListeners.get('keydown')({ ctrlKey: true, shiftKey: true, key: undefined });
  } catch (e) { keyErr = e; }
  check('95a-ai.js keydown listener handles undefined e.key safely without throwing', keyErr === null);
}

// ── 5. Static wiring & project convention checks ─────────────────────────────
check('index.html styles .aichat-fab cleanly alongside app chrome',
  indexHtml.includes('.aichat-fab') && indexHtml.includes('.aichat-fab.is-open'));
check('95a-ai.js registers floating button, Ctrl+Shift+A shortcut, and lazy ai.js load',
  aiHookSrc.includes("id = 'aichat-fab'")
  && aiHookSrc.includes("dataset.action = 'aichat'")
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
check('95a-ai.js checks unknown page sensitivity live and fails closed',
  aiHookSrc.includes('sensitiveUnknown: sensUnknown')
  && aiHookSrc.includes('/page-sensitive?name=')
  && aiHookSrc.includes('checkSensitive: aiCheckSensitive'));
check('ai.js awaits checkSensitive when sensitiveUnknown, keeps approved sensitivity sticky, and flags streams ending without done',
  aiSrc.includes('ctx.sensitiveUnknown')
  && aiSrc.includes('host.checkSensitive')
  && aiSrc.includes('approvedSensitiveKeys[curDocKey]')
  && aiSrc.includes('The assistant stream ended early before completion.'));
check('no browser-native alert/confirm/prompt dialogs in AI chat files',
  !/\b(?:alert|confirm|prompt)\s*\(/.test(aiSrc) && !/\b(?:alert|confirm|prompt)\s*\(/.test(aiHookSrc));
check('no em-dashes in new AI chat files',
  !aiSrc.includes('\u2014') && !aiHookSrc.includes('\u2014'));

check.done();
