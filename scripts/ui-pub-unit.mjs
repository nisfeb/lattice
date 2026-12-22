#!/usr/bin/env node
// ui-pub-unit.mjs: fast pure-Node unit and component tests for the consumer
// Lattice publishing and discovery front-end (/apps/lattice/pub).
import assert from 'node:assert/strict';
import { createHash, createHmac } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';
import {
  buildShareLinks,
  composePostMarkdown,
  defaultPostPath,
  detectDirectTarget,
  formatMediaSnippet,
  formatPaywallAmountInput,
  formatPaywallPrice,
  isEditablePostKind,
  isSafeEmbedUrl,
  isSafeUrl,
  isUserPostNode,
  mediaKindOfUrl,
  normalizePaywall,
  normalizeVisibility,
  parsePaywallAmountInput,
  parsePostDoc,
  publishPostWorkflow,
  renderRichContent,
  searchCatalog,
  slugifyTitle,
  validatePaywallDraft,
  validatePostPath,
} from '../ui-src/pub/core.mjs';
import {
  PUB_S3_MAX_BYTES,
  buildS3UploadKey,
  chooseRecordingFormat,
  formatDuration,
  formatFileSize,
  formatFromMime,
  isS3Ready,
  loadS3Config,
  parseS3Config,
  parseS3Creds,
  presignS3Put,
  pubS3MediaKind,
  pubS3MimeOf,
  pubS3TimeoutMs,
  recordingFilename,
  s3Hmac,
  s3Sha256,
  uploadBlobToS3,
} from '../ui-src/pub/s3.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
let passed = 0;

async function test(name, fn) {
  await fn();
  passed++;
  console.log(`  ok  ${name}`);
}

function uvHash(buf) {
  const bytes = createHash('sha256').update(buf).digest().subarray(0, 16);
  let n = 0n;
  for (let i = bytes.length - 1; i >= 0; i--) n = (n << 8n) | BigInt(bytes[i]);
  const A = '0123456789abcdefghijklmnopqrstuv';
  let s = '';
  do { s = A[Number(n & 31n)] + s; n >>= 5n; } while (n > 0n);
  const parts = [];
  while (s.length > 5) { parts.unshift(s.slice(-5)); s = s.slice(0, -5); }
  parts.unshift(s);
  return '0v' + parts.join('.');
}

console.log('==> assets and build consistency');

await test('pub.html carries the current ?h= tag of built pub.js and preserves regexes', () => {
  const html = readFileSync(join(ROOT, 'code', 'nex', 'lattice', 'ui-app', 'pub.html'), 'utf8');
  const jsBuf = readFileSync(join(ROOT, 'code', 'nex', 'lattice', 'ui-app', 'pub.js'));
  const js = jsBuf.toString('utf8');
  const expectedH = uvHash(jsBuf);

  assert.match(html, /id="pub-root"/, 'pub.html defines #pub-root');
  assert.match(html, /src="\/apps\/lattice\/app\/theme\.js"/, 'pub.html loads theme.js');
  assert.ok(html.includes(`src="/apps/lattice/pub/pub.js?h=${expectedH}"`), 'pub.html pins pub.js hash');
  assert.ok(js.includes('BUILT FILE'), 'pub.js carries built header');
  // Confirm dropComments did not mangle // literals or regexes inside pub.js
  assert.ok(js.includes('urb://'), 'pub.js preserves urb:// literals');
  assert.ok(js.includes('https?:\\/\\/'), 'pub.js preserves http(s) regex');
});

console.log('==> URL safety, media playback, privacy, and XSS sanitization');

await test('isSafeUrl blocks traversal (%2e%2e), backslashes, hostile schemes, and same-origin action routes', () => {
  assert.equal(isSafeUrl('https://example.com/post.mp3'), true);
  assert.equal(isSafeUrl('http://localhost:8080/audio.wav'), true);
  assert.equal(isSafeUrl('urb://~nisfeb/start'), true);
  assert.equal(isSafeUrl('/apps/lattice/f/posts/media/cover.png'), true);
  assert.equal(isSafeUrl('/apps/lattice/c/posts/hello'), true);

  // Blocked for non-own remote documents
  assert.equal(isSafeUrl('/apps/lattice/f/posts/cover.png', { own: false }), false);
  assert.equal(isSafeUrl('/apps/lattice/c/posts/hello', { own: false }), false);

  // Same-origin action routes and query strings on /apps/lattice/ are always blocked
  assert.equal(isSafeUrl('/apps/lattice/clip?url=https://evil.test'), false);
  assert.equal(isSafeUrl('/apps/lattice/share?url=https://evil.test'), false);
  assert.equal(isSafeUrl('/apps/lattice/f/foo?preview=1'), false);

  // Traversal & encoding bypasses
  assert.equal(isSafeUrl('/apps/lattice/f/%2e%2e/%2e%2e/secret'), false);
  assert.equal(isSafeUrl('/apps/lattice/f/%2E%2E/secret'), false);
  assert.equal(isSafeUrl('/apps/lattice/f/a%2fb'), false);
  assert.equal(isSafeUrl('/apps/lattice/f/a\\b'), false);
  assert.equal(isSafeUrl('/apps/lattice/../etc/passwd'), false);

  // Hostile schemes
  assert.equal(isSafeUrl('javascript:alert(1)'), false);
  assert.equal(isSafeUrl('JaVaScRiPt:alert(1)'), false);
  assert.equal(isSafeUrl('data:text/html,<script>alert(1)</script>'), false);
  assert.equal(isSafeUrl('vbscript:msgbox(1)'), false);
  assert.equal(isSafeUrl('//evil.example/payload.js'), false);
  assert.equal(isSafeUrl('https://example.com/\x00bad'), false);

  // Embeds never allow urb://
  assert.equal(isSafeEmbedUrl('urb://~nisfeb/start'), false);
});

await test('mediaKindOfUrl classifies audio, video, image, and #audio/#video hash hints', () => {
  assert.equal(mediaKindOfUrl('https://cdn.example.com/ep1.mp3?sig=abc'), 'audio');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/voice.m4a#t=10'), 'audio');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/track.ogg'), 'audio');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/voice.oga'), 'audio');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/clip.weba'), 'audio');
  assert.equal(mediaKindOfUrl('https://s3.example.com/signed-object#audio'), 'audio');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/demo.mp4?dl=1'), 'video');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/clip.webm'), 'video');
  assert.equal(mediaKindOfUrl('https://s3.example.com/signed-object#video'), 'video');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/photo.webp'), 'image');
  assert.equal(mediaKindOfUrl('https://example.com/article'), 'link');
});

await test('renderRichContent upgrades audio, video, images, nested links, and blocks XSS', () => {
  const md = [
    '# Episode 1',
    '',
    'Welcome to **Lattice** with *clean* `formatting`.',
    '',
    '![Intro Episode](https://cdn.example.com/ep1.mp3)',
    '',
    '![Extensionless Stream](https://s3.example.com/blob/123#audio)',
    '',
    '![Launch Clip](https://cdn.example.com/launch.mp4)',
    '',
    '![Cover Art](https://cdn.example.com/cover.png)',
    '',
    'Linked image: [![Badge](https://cdn.example.com/badge.png)](https://groundwire.io) and code link: [`code`](https://groundwire.io).',
    '',
    'Read [Start Here](urb://~nisfeb/start) or [Docs](https://groundwire.io).',
    '',
    '\u0000T0\u0000 <script>alert("xss")</script> [Bad](javascript:alert(1)) ![A & B](javascript:alert(2))',
  ].join('\n');

  const html = renderRichContent(md, 'md', { own: true });
  assert.match(html, /<audio controls preload="metadata" src="https:\/\/cdn\.example\.com\/ep1\.mp3"/);
  assert.match(html, /<audio controls preload="metadata" src="https:\/\/s3\.example\.com\/blob\/123#audio"/);
  assert.match(html, /<video controls playsinline preload="metadata" src="https:\/\/cdn\.example\.com\/launch\.mp4"/);
  assert.match(html, /<figure class="pub-media pub-image"><img src="https:\/\/cdn\.example\.com\/cover\.png"/);
  assert.match(html, /<a href="https:\/\/groundwire\.io"[^>]*><img src="https:\/\/cdn\.example\.com\/badge\.png"/, 'linked image restores nested token');
  assert.match(html, /<a href="https:\/\/groundwire\.io"[^>]*><code>code<\/code><\/a>/, 'code inside link restores cleanly');
  assert.ok(!html.includes('\u0000'), 'no NUL placeholder leaks');
  assert.ok(!html.includes('&amp;amp;'), 'unsafe image alt is escaped once, not twice');
  assert.ok(html.includes('A &amp; B'), 'unsafe image alt text preserved safely');
  assert.ok(!html.includes('<script>'), 'raw script tag must be escaped');
  assert.ok(!html.includes('javascript:'), 'javascript: URLs must never appear in output');
});

await test('renderRichContent gates external media on remote pages until reader consents', () => {
  const md = '![Remote Podcast](https://cdn.example.com/ep1.mp3)\n\n![Remote Photo](https://cdn.example.com/pic.jpg)';
  const gated = renderRichContent(md, 'md', { own: false, allowRemoteMedia: false });
  assert.ok(!gated.includes('<audio '), 'remote audio blocked before consent');
  assert.ok(!gated.includes('<img '), 'remote image blocked before consent');
  assert.match(gated, /data-load-remote-media="1"/, 'renders click-to-load control');

  const allowed = renderRichContent(md, 'md', { own: false, allowRemoteMedia: true });
  assert.match(allowed, /<audio controls/, 'remote audio loads after consent');
  assert.match(allowed, /<img src="https:\/\/cdn\.example\.com\/pic\.jpg"/, 'remote image loads after consent');
});

await test('renderRichContent renders gemtext with media playback and safe links', () => {
  const gmi = [
    '# Dispatch',
    '=> https://cdn.example.com/podcast.ogg Weekly Podcast',
    '=> urb://~ricsul-bilwyt/lattice Architecture Guide',
    '* First point',
    '> A short pull quote',
  ].join('\n');
  const html = renderRichContent(gmi, 'gmi', { own: true });
  assert.match(html, /<h1>Dispatch<\/h1>/);
  assert.match(html, /<audio controls preload="metadata" src="https:\/\/cdn\.example\.com\/podcast\.ogg"/);
  assert.match(html, /data-urb="urb:\/\/~ricsul-bilwyt\/lattice"/);
  assert.match(html, /<ul>\n<li>First point<\/li>\n<\/ul>/);
  assert.match(html, /<blockquote><p>A short pull quote<\/p><\/blockquote>/);
});

console.log('==> slugging, parsing, and composer helpers');

await test('slugifyTitle, defaultPostPath, validatePostPath, and isEditablePostKind', () => {
  assert.equal(slugifyTitle('Hello, World! 2026'), 'hello-world-2026');
  assert.equal(slugifyTitle('Café & Résumé'), 'cafe-resume');
  assert.equal(slugifyTitle('   !!!   '), 'untitled-post');
  assert.equal(defaultPostPath('My First Dispatch'), 'posts/my-first-dispatch');

  assert.deepEqual(validatePostPath('posts/my-post'), { ok: true, path: 'posts/my-post' });
  assert.equal(validatePostPath('').ok, false);
  assert.equal(validatePostPath('posts/../secret').ok, false);
  assert.equal(validatePostPath('posts/bad name').ok, false);

  assert.equal(isEditablePostKind('md'), true);
  assert.equal(isEditablePostKind('gmi'), true);
  assert.equal(isEditablePostKind('html'), false);
  assert.equal(isEditablePostKind('text'), false);
  assert.equal(isEditablePostKind('css'), false);

  const headOnly = parsePostDoc('# Only Title\n\n> Short subtitle\n', '', 'posts/only-title');
  assert.equal(headOnly.hasHeading, true);
  assert.equal(headOnly.title, 'Only Title');
  assert.equal(headOnly.subtitle, 'Short subtitle');
  assert.equal(headOnly.bodyWithoutHeader, '');

  const noHead = parsePostDoc('Just a plain paragraph.', 'Fallback', 'posts/plain');
  assert.equal(noHead.hasHeading, false);
  assert.equal(noHead.title, 'Fallback');
  assert.equal(noHead.bodyWithoutHeader, 'Just a plain paragraph.');
});

await test('formatMediaSnippet encodes #audio/#video for extensionless URLs and buildShareLinks encodes paths', () => {
  assert.equal(
    formatMediaSnippet('audio', 'https://s3.example.com/obj/abc?sig=1', 'Ep 1'),
    '![Ep 1](https://s3.example.com/obj/abc?sig=1#audio)',
  );
  assert.equal(
    formatMediaSnippet('video', 'https://s3.example.com/obj/xyz', 'Clip'),
    '![Clip](https://s3.example.com/obj/xyz#video)',
  );
  assert.equal(formatMediaSnippet('image', 'javascript:alert(1)', 'Bad'), '');

  const links = buildShareLinks({
    origin: 'https://urbit.example.com',
    ship: '~nisfeb',
    path: 'Notes/My Post',
    mode: 'clearweb',
  });
  assert.equal(links.webUrl, 'https://urbit.example.com/apps/lattice/c/Notes/My%20Post');
  assert.equal(links.urbUrl, 'urb://~nisfeb/Notes/My%20Post');

  assert.equal(isUserPostNode({ page: true, path: 'posts/hello', kind: 'md' }), true);
  assert.equal(isUserPostNode({ page: true, path: 'posts/raw', kind: 'html' }), false);
  assert.equal(isUserPostNode({ page: true, path: 'conflicts/old', kind: 'md' }), false);
  assert.equal(isUserPostNode({ page: true, path: 'theme', kind: 'css' }, true), true);
});

console.log('==> curated discovery and instant search');

await test('searchCatalog ranks matches, handles non-Latin queries, and rejects punctuation-only noise', () => {
  const creators = [
    { ship: '~nisfeb', name: 'Nisfeb', handle: '~nisfeb', bio: 'Lattice and Talon', category: 'software', tags: ['lattice', 'featured'] },
    { ship: '~ricsul-bilwyt', name: 'Ricsul', handle: '~ricsul-bilwyt', bio: 'Groundwire engineering', category: 'guides', tags: ['guides'] },
  ];
  const featured = [
    { id: '1', ship: '~nisfeb', author: 'Nisfeb', title: 'Welcome to Lattice', summary: 'Personal servers', url: 'urb://~nisfeb/start', category: 'guides', media: 'guide', tags: ['featured'] },
    { id: '2', ship: '~nisfeb', author: 'Nisfeb', title: 'Talon Voice Calls', summary: 'Private calls', url: 'urb://~nisfeb/site/talon/index', category: 'software', media: 'article', tags: ['talon'] },
  ];
  const localPages = [
    { page: true, path: 'posts/audio-log', kind: 'md', share: 'clearweb', body: '# Audio Log\n\n![Ep 1](https://cdn.example.com/ep1.mp3)' },
    { page: true, path: 'posts/jp', kind: 'md', share: 'private', body: '# 東京ノート\n\n日本語のテスト' },
    { page: true, path: 'theme', kind: 'css', share: 'private', body: 'body { color: red; }' },
  ];

  const r1 = searchCatalog({ query: 'talon', creators, featured, localPages });
  assert.equal(r1.creators.length, 1);
  assert.equal(r1.featured[0].id, '2');

  // Punctuation-only query must NOT match everything
  const rPunct = searchCatalog({ query: '!!! ???', creators, featured, localPages });
  assert.equal(rPunct.total, 0);

  // Unicode/CJK query matches Unicode local post cleanly
  const rJp = searchCatalog({ query: '東京ノート', creators, featured, localPages });
  assert.equal(rJp.local.length, 1);
  assert.equal(rJp.local[0].path, 'posts/jp');

  // Non-post kinds like css are excluded from Your Posts search
  const rCss = searchCatalog({ query: 'color', creators, featured, localPages });
  assert.equal(rCss.local.length, 0);

  assert.deepEqual(detectDirectTarget('~nisfeb'), { kind: 'creator', ship: '~nisfeb', url: 'urb://~nisfeb/index', label: '~nisfeb' });
  assert.deepEqual(detectDirectTarget('urb://~nisfeb/start'), { kind: 'urb', url: 'urb://~nisfeb/start', label: 'urb://~nisfeb/start' });
});

console.log('==> 1-click publish workflow');

await test('publishPostWorkflow preserves existing path verbatim and only calls setComments when changed', async () => {
  const calls = [];
  const mockApi = {
    async savePage(req) { calls.push(['savePage', req]); return { ok: true, status: 200, rev: 4 }; },
    async setShare(req) { calls.push(['setShare', req]); return { ok: true, status: 200 }; },
    async setComments(req) { calls.push(['setComments', req]); return { ok: true, status: 200 }; },
  };

  const res = await publishPostWorkflow(mockApi, {
    path: 'Notes/Existing-Page',
    title: 'Updated Title',
    body: 'Body text',
    visibility: 'clearweb',
    allowComments: true,
    initialComments: true,
    isNew: false,
    baseRev: 3,
    origin: 'https://ship.test',
    ship: '~zod',
  });

  assert.equal(res.path, 'Notes/Existing-Page', 'keeps existing case-sensitive path verbatim');
  assert.equal(calls.length, 2, 'does not call setComments when unchanged');
  assert.equal(calls[0][1].name, 'Notes/Existing-Page');
  assert.equal(calls[1][1].name, 'Notes/Existing-Page');
});

await test('publishPostWorkflow attaches savedPath on setShare failure and falls back past 10 collisions', async () => {
  // Partial failure after savePage succeeds
  const partialApi = {
    async savePage() { return { ok: true, status: 200, rev: 1 }; },
    async setShare() { return { ok: false, status: 500, error: 'share failed' }; },
  };
  let caught = null;
  try {
    await publishPostWorkflow(partialApi, { title: 'Partial Test', body: 'Hello', isNew: true });
  } catch (e) {
    caught = e;
  }
  assert.ok(caught && caught.saved === true, 'error marks post as saved');
  assert.equal(caught.savedPath, 'posts/partial-test');
  assert.equal(caught.savedRev, 1);

  // Exhaust 1..10 collisions -> timestamp fallback succeeds
  const attempts = [];
  const busyApi = {
    async savePage(req) {
      attempts.push(req.name);
      if (attempts.length <= 10) return { ok: false, status: 409, error: 'page exists' };
      return { ok: true, status: 200, rev: 0 };
    },
    async setShare() { return { ok: true, status: 200 }; },
  };
  const res = await publishPostWorkflow(busyApi, {
    title: '日本語',
    body: 'Body',
    visibility: 'shared',
    isNew: true,
    now: 1700000000000,
    ship: '~zod',
  });
  assert.equal(attempts.length, 11);
  assert.equal(res.path, 'posts/untitled-post-' + (1700000000000).toString(36));
});

console.log('==> built pub.js deterministic boot and render smoke test');

await test('built pub.js boots deterministically in a minimal DOM and renders curated discovery', async () => {
  const pubJs = readFileSync(join(ROOT, 'code', 'nex', 'lattice', 'ui-app', 'pub.js'), 'utf8');
  let mainHtml = '';
  const mainNode = {
    get innerHTML() { return mainHtml; },
    set innerHTML(v) { mainHtml = v; },
    querySelector: () => null,
    querySelectorAll: () => [],
  };
  const modalNode = { innerHTML: '', querySelector: () => null };
  const toastNode = { hidden: true, textContent: '', className: '' };
  const rootEl = {
    innerHTML: '',
    addEventListener() {},
    querySelector(sel) {
      if (sel === '#pub-main') return mainNode;
      if (sel === '#pub-modal-host') return modalNode;
      if (sel === '#pub-toast') return toastNode;
      return null;
    },
    querySelectorAll: () => [],
  };

  let fetchesCompleted = 0;
  let resolveAll;
  const allFetched = new Promise((r) => { resolveAll = r; });
  const fetches = [];
  const mockFetch = async (url) => {
    fetches.push(url);
    const jsonResp = (obj) => ({
      ok: true,
      status: 200,
      headers: { get: () => 'application/json' },
      async json() {
        fetchesCompleted++;
        if (fetchesCompleted >= 3) queueMicrotask(resolveAll);
        return obj;
      },
      async text() { return JSON.stringify(obj); },
    });
    if (url === '/apps/lattice/discover') {
      return jsonResp({
        our: '~zod',
        categories: ['all', 'featured', 'software', 'guides'],
        creators: [{ ship: '~nisfeb', name: 'Nisfeb', handle: '~nisfeb', bio: 'Sovereign software', category: 'software', accent: '#4a7c59', home: 'urb://~nisfeb/start', tags: ['featured'] }],
        featured: [{ id: 'nisfeb-start', ship: '~nisfeb', author: 'Nisfeb', title: 'Welcome to Lattice', summary: 'The internet you own.', url: 'urb://~nisfeb/start', clearweb: 'https://lattice.nisfeb.com', category: 'guides', media: 'guide', tags: ['featured'] }],
        follows: [],
        folder_follows: [],
      });
    }
    if (url === '/apps/lattice/page-dump') {
      return jsonResp({
        nodes: [{
          page: true,
          path: 'posts/paid-ep',
          kind: 'md',
          share: 'clearweb',
          body: '# Paid Episode\n\n![Ep 1](https://cdn.test/ep1.m4a)',
          mtime: '~2026.12.21..12.00.00..0000',
          paywall: { enabled: true, amount: 5000, currency: 'sats', teaser: 'Preview' },
        }],
      });
    }
    if (url === '/apps/lattice/bookmarks') return jsonResp({ ok: true, items: [] });
    if (url === '/apps/lattice/paywall-settings') return jsonResp({ configured: true, btcpay_url: 'https://btc.test/<img src=x>', btcpay_store: 'st1', key_set: true, hook_set: false, site_url: '', webhook_path: '/apps/lattice/hooks/btcpay' });
    return jsonResp({ ok: true });
  };

  const sandbox = {
    console,
    setTimeout,
    clearTimeout,
    URLSearchParams,
    encodeURIComponent,
    decodeURIComponent,
    fetch: mockFetch,
    location: { hash: '#discover', origin: 'https://ship.test', href: 'https://ship.test/apps/lattice/pub' },
    history: { replaceState() {} },
    navigator: {},
    window: { addEventListener() {} },
    document: {
      readyState: 'complete',
      activeElement: null,
      getElementById: (id) => (id === 'pub-root' ? rootEl : null),
      querySelector: (sel) => (sel === '#pub-toast' ? toastNode : null),
      addEventListener() {},
    },
  };
  vm.runInNewContext(pubJs, sandbox);
  await allFetched;
  await new Promise((r) => setImmediate(r));

  assert.ok(fetches.includes('/apps/lattice/discover'), 'boot fetches /discover');
  assert.ok(fetches.includes('/apps/lattice/page-dump'), 'boot fetches /page-dump');
  assert.ok(fetches.includes('/apps/lattice/bookmarks'), 'boot fetches /bookmarks');
  assert.match(mainHtml, /Featured Creators/, 'renders Featured Creators section');
  assert.match(mainHtml, /Welcome to Lattice/, 'renders featured story card');
  assert.match(mainHtml, /\+ Start a post/, 'renders 1-click write CTA');
  assert.match(mainHtml, /Record Podcast/, 'renders Record Podcast CTA');
  assert.match(mainHtml, /5,000 sats/, 'renders Bitcoin paywall pill on live post card');
  assert.ok(!mainHtml.includes('<img src=x>'), 'btcpay_url is never injected unescaped');
});

await test('built pub.js recorder cancels cleanly during getUserMedia without leaking mic tracks', async () => {
  const pubJs = readFileSync(join(ROOT, 'code', 'nex', 'lattice', 'ui-app', 'pub.js'), 'utf8');
  let mainHtml = '';
  let clickHandler = null;
  let startHandler = null;
  let closeHandler = null;
  const startBtn = { addEventListener(ev, fn) { if (ev === 'click') startHandler = fn; } };
  const closeBtn = { addEventListener(ev, fn) { if (ev === 'click') closeHandler = fn; } };
  const mainNode = {
    get innerHTML() { return mainHtml; },
    set innerHTML(v) { mainHtml = v; },
    querySelector(sel) {
      if (sel === '#rec-start-btn') return startBtn;
      if (sel === '#rec-close-btn') return closeBtn;
      return null;
    },
    querySelectorAll: () => [],
  };
  const modalNode = { innerHTML: '', querySelector: () => null };
  const toastNode = { hidden: true, textContent: '', className: '' };
  const rootEl = {
    innerHTML: '',
    addEventListener(ev, fn) { if (ev === 'click') clickHandler = fn; },
    querySelector(sel) {
      if (sel === '#pub-main') return mainNode;
      if (sel === '#pub-modal-host') return modalNode;
      if (sel === '#pub-toast') return toastNode;
      return null;
    },
    querySelectorAll: () => [],
  };

  let resolveGum;
  let gumCalls = 0;
  let stoppedTracks = 0;
  let mrInstances = 0;
  const fakeStream = { getTracks: () => [{ stop() { stoppedTracks++; } }] };
  class FakeMediaRecorder {
    static isTypeSupported(m) { return m === 'audio/mp4'; }
    constructor() { mrInstances++; this.mimeType = 'audio/mp4'; this.state = 'inactive'; }
    start() { this.state = 'recording'; }
    stop() { this.state = 'inactive'; }
  }

  let fetchesCompleted = 0;
  let resolveAll;
  const allFetched = new Promise((r) => { resolveAll = r; });
  const mockFetch = async (url) => {
    const jsonResp = (obj) => ({
      ok: true,
      status: 200,
      headers: { get: () => 'application/json' },
      async json() {
        fetchesCompleted++;
        if (fetchesCompleted >= 3) queueMicrotask(resolveAll);
        return obj;
      },
      async text() { return JSON.stringify(obj); },
    });
    if (url.endsWith('credentials.json')) return jsonResp({ credentials: { endpoint: 'https://s3.test', accessKeyId: 'a', secretAccessKey: 'b' } });
    if (url.endsWith('configuration.json')) return jsonResp({ configuration: { currentBucket: '<script>b</script>', region: 'us-east-1' } });
    if (url === '/apps/lattice/discover') return jsonResp({ our: '~zod', categories: ['all'], creators: [], featured: [], follows: [], folder_follows: [] });
    if (url === '/apps/lattice/page-dump') return jsonResp({ nodes: [] });
    if (url === '/apps/lattice/bookmarks') return jsonResp({ ok: true, items: [] });
    if (url === '/apps/lattice/paywall-settings') return jsonResp({ configured: false });
    return jsonResp({ ok: true });
  };

  let pagehideFn = null;
  const sandbox = {
    console,
    setTimeout,
    clearTimeout,
    setInterval,
    clearInterval,
    URLSearchParams,
    encodeURIComponent,
    decodeURIComponent,
    MediaRecorder: FakeMediaRecorder,
    Blob: class FakeBlob { constructor(p, o) { this.size = 10; this.type = o && o.type; } },
    fetch: mockFetch,
    location: { hash: '#write?record=1', origin: 'https://ship.test', protocol: 'https:', hostname: 'ship.test', href: 'https://ship.test/apps/lattice/pub#write?record=1' },
    history: { replaceState() {} },
    navigator: {
      mediaDevices: {
        getUserMedia() {
          gumCalls++;
          return new Promise((r) => { resolveGum = r; });
        },
      },
    },
    window: { addEventListener(ev, fn) { if (ev === 'pagehide') pagehideFn = fn; } },
    document: {
      readyState: 'complete',
      activeElement: null,
      getElementById: (id) => (id === 'pub-root' ? rootEl : null),
      querySelector: (sel) => (sel === '#pub-toast' ? toastNode : null),
      addEventListener() {},
    },
  };
  vm.runInNewContext(pubJs, sandbox);
  await allFetched;
  await new Promise((r) => setImmediate(r));
  assert.ok(!mainHtml.includes('<script>b</script>'), 'bucket name is escaped in recorder deck');
  assert.ok(typeof startHandler === 'function', 'recorder start button wired');

  // Double-clicking Start while getUserMedia is pending must only invoke getUserMedia once
  const p1 = startHandler();
  const p2 = startHandler();
  assert.equal(gumCalls, 1, 'double-click during starting status opens only one mic stream');

  // Navigating away (pagehide) during getUserMedia must stop tracks immediately once resolved
  assert.ok(typeof pagehideFn === 'function', 'pagehide listener registered');
  pagehideFn();
  resolveGum(fakeStream);
  await Promise.all([p1, p2]);
  assert.equal(stoppedTracks, 1, 'mic track stopped when cancelled during permission prompt');
  assert.equal(mrInstances, 0, 'MediaRecorder never instantiated after cancellation');
  assert.ok(typeof clickHandler === 'function');
  assert.ok(typeof closeHandler === 'function');
});

console.log('==> podcast recording, S3 SigV4 upload, and playable audio embeds');

await test('pure-JS SHA-256, HMAC (including >64-byte keys), and SigV4 signature match node:crypto', () => {
  const toHex = (u8) => Buffer.from(u8).toString('hex');
  const hmacHex = (k, d) => createHmac('sha256', k).update(d).digest('hex');
  for (const msg of ['', 'abc', 'a'.repeat(55), 'a'.repeat(56), 'a'.repeat(64), 'a'.repeat(119), 'a'.repeat(120), 'b'.repeat(200), 'podcast episode 1']) {
    assert.equal(toHex(s3Sha256(msg)), createHash('sha256').update(msg).digest('hex'));
  }
  assert.equal(toHex(s3Hmac('AWS4secret-key', '20261221')), hmacHex('AWS4secret-key', '20261221'));
  const longKey = 'k'.repeat(80);
  assert.equal(toHex(s3Hmac(longKey, 'payload')), hmacHex(longKey, 'payload'));

  // Independent node:crypto AWS SigV4 presigned PUT reference signer
  const refSign = ({ endpoint, bucket, region, accessKeyId, secretAccessKey, key, contentType, now, isDO }) => {
    const u = new URL(`${endpoint.replace(/\/+$/, '')}/${bucket}/${key}`);
    const pad2 = (n) => String(n).padStart(2, '0');
    const ds = `${now.getUTCFullYear()}${pad2(now.getUTCMonth() + 1)}${pad2(now.getUTCDate())}`;
    const amz = `${ds}T${pad2(now.getUTCHours())}${pad2(now.getUTCMinutes())}${pad2(now.getUTCSeconds())}Z`;
    const scope = `${ds}/${region}/s3/aws4_request`;
    const extra = isDO ? { 'cache-control': 'public, max-age=3600', 'content-type': contentType, 'x-amz-acl': 'public-read' } : {};
    const names = ['host', ...Object.keys(extra)].sort();
    const sh = names.join(';');
    const qs = [
      ['X-Amz-Algorithm', 'AWS4-HMAC-SHA256'],
      ['X-Amz-Credential', `${accessKeyId}/${scope}`],
      ['X-Amz-Date', amz],
      ['X-Amz-Expires', '3600'],
      ['X-Amz-SignedHeaders', sh],
    ].map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(v)}`).sort().join('&');
    const ch = names.map((n) => `${n}:${n === 'host' ? u.host : extra[n]}\n`).join('');
    const cr = `PUT\n${u.pathname}\n${qs}\n${ch}\n${sh}\nUNSIGNED-PAYLOAD`;
    const sts = `AWS4-HMAC-SHA256\n${amz}\n${scope}\n${createHash('sha256').update(cr).digest('hex')}`;
    const kDate = createHmac('sha256', `AWS4${secretAccessKey}`).update(ds).digest();
    const kReg = createHmac('sha256', kDate).update(region).digest();
    const kSvc = createHmac('sha256', kReg).update('s3').digest();
    const kSig = createHmac('sha256', kSvc).update('aws4_request').digest();
    return createHmac('sha256', kSig).update(sts).digest('hex');
  };

  const now = new Date('2026-12-21T12:00:00Z');
  const req = presignS3Put({
    creds: { endpoint: 'https://s3.infinitum.test/s3', accessKeyId: 'test-access-id', secretAccessKey: 'test-secret-val' },
    cfg: { bucket: 'media', region: 'us-east-1', publicUrlBase: '' },
    key: 'lattice/sample-ep1.m4a',
    contentType: 'audio/mp4',
    now,
  });
  const wantSig = refSign({
    endpoint: 'https://s3.infinitum.test/s3', bucket: 'media', region: 'us-east-1',
    accessKeyId: 'test-access-id', secretAccessKey: 'test-secret-val',
    key: 'lattice/sample-ep1.m4a', contentType: 'audio/mp4', now, isDO: false,
  });
  assert.equal(new URL(req.url).searchParams.get('X-Amz-Signature'), wantSig, 'SigV4 signature matches node:crypto');
  assert.equal(req.headers['Content-Type'], 'audio/mp4');
  assert.equal(req.headers['x-amz-acl'], undefined, 'non-DO S3 omits DO extra headers');
  assert.equal(req.publicUrl, 'https://s3.infinitum.test/s3/media/lattice/sample-ep1.m4a');

  const doReq = presignS3Put({
    creds: { endpoint: 'nyc3.digitaloceanspaces.com', accessKeyId: 'test-do-id', secretAccessKey: 'test-do-val' },
    cfg: { bucket: 'pods', region: 'nyc3', publicUrlBase: 'https://cdn.example.com' },
    key: 'lattice/abcd.weba',
    contentType: 'audio/webm',
    now,
  });
  const wantDoSig = refSign({
    endpoint: 'https://nyc3.digitaloceanspaces.com', bucket: 'pods', region: 'nyc3',
    accessKeyId: 'test-do-id', secretAccessKey: 'test-do-val',
    key: 'lattice/abcd.weba', contentType: 'audio/webm', now, isDO: true,
  });
  assert.equal(new URL(doReq.url).searchParams.get('X-Amz-Signature'), wantDoSig, 'DO Spaces SigV4 signature matches node:crypto');
  assert.equal(doReq.headers['x-amz-acl'], 'public-read');
  assert.equal(doReq.headers['Cache-Control'], 'public, max-age=3600');
  assert.equal(doReq.publicUrl, 'https://cdn.example.com/lattice/abcd.weba');
});

await test('chooseRecordingFormat preference order, formatFromMime fallback, and playable <audio> embeds', () => {
  const allMR = { isTypeSupported: () => true };
  assert.equal(chooseRecordingFormat(allMR).ext, 'm4a');
  const webmAndOgg = { isTypeSupported: (m) => m.includes('webm') || m.includes('ogg') };
  assert.equal(chooseRecordingFormat(webmAndOgg).ext, 'weba');

  assert.equal(formatFromMime('audio/mp4', { ext: 'weba', contentType: 'audio/webm', label: 'Audio' }).ext, 'm4a');
  assert.equal(formatFromMime('audio/ogg;codecs=opus').ext, 'ogg');
  assert.equal(formatFromMime('audio/webm;codecs=opus').ext, 'weba');
  assert.equal(formatFromMime('', { ext: 'm4a', contentType: 'audio/mp4', label: 'M4A' }).ext, 'm4a');

  const cases = [
    { supported: ['audio/mp4;codecs=mp4a.40.2'], wantExt: 'm4a', wantCt: 'audio/mp4' },
    { supported: ['audio/webm;codecs=opus'], wantExt: 'weba', wantCt: 'audio/webm' },
    { supported: ['audio/ogg;codecs=opus'], wantExt: 'ogg', wantCt: 'audio/ogg' },
    { supported: [], wantExt: 'weba', wantCt: 'audio/webm' },
  ];
  for (const tc of cases) {
    const fakeMR = { isTypeSupported: (m) => tc.supported.includes(m) };
    const fmt = chooseRecordingFormat(fakeMR);
    assert.equal(fmt.ext, tc.wantExt);
    assert.equal(fmt.contentType, tc.wantCt);
    const url = `https://s3.example.com/media/lattice/0123456789abcdef0123456789abcdef.${fmt.ext}`;
    assert.equal(mediaKindOfUrl(url), 'audio', `${fmt.ext} must classify as audio, never video`);
    const snippet = formatMediaSnippet('audio', url, 'Episode 1');
    const html = renderRichContent(snippet, 'md', { own: true });
    assert.match(html, /<audio controls preload="metadata"/, `${fmt.ext} embeds playable <audio>`);
  }
  assert.equal(formatDuration(0), '00:00');
  assert.equal(formatDuration(125), '02:05');
  assert.equal(formatDuration(3661), '1:01:01');
  assert.equal(formatFileSize(1536), '1.5 KB');
  assert.equal(formatFileSize(2 * 1024 * 1024 * 1024), '2 GB');
  assert.equal(recordingFilename('My First Podcast!', 'm4a'), 'my-first-podcast.m4a');
  assert.equal(recordingFilename('Bad Ext', '../evil'), 'bad-ext.weba');
});

await test('loadS3Config, MIME/kind checks, and uploadBlobToS3 error handling', async () => {
  const mockScry = async (url) => {
    if (url.endsWith('credentials.json')) {
      return { ok: true, status: 200, json: async () => ({ 'storage-update': { credentials: { endpoint: 'https://s3.test/s3', 'access-key-id': 'k', 'secret-access-key': 's' } } }) };
    }
    return { ok: true, status: 200, json: async () => ({ 'storage-update': { configuration: { 'current-bucket': 'bucket1', region: 'us-east-1', 'public-url-base': 'https://cdn.test' } } }) };
  };
  const loaded = await loadS3Config(mockScry);
  assert.equal(loaded.ok, true);
  assert.ok(isS3Ready(loaded.creds, loaded.cfg));
  assert.equal((await loadS3Config(async () => ({ ok: false, status: 401 }))).reason, 'auth');
  assert.equal((await loadS3Config(async () => { throw new Error('offline'); })).reason, 'network');
  assert.equal(parseS3Creds({ credentials: { endpoint: 'e', 'access-key-id': 'kb', 'secret-access-key': 'sk' } }).accessKeyId, 'kb');
  assert.equal(parseS3Creds({ credentials: { endpoint: 'e', accessKeyId: 'a', secretAccessKey: 's' } }).accessKeyId, 'a');
  assert.equal(parseS3Config({ configuration: { currentBucket: 'b' } }).region, 'us-east-1');

  assert.equal(pubS3TimeoutMs(1024), 120000);
  assert.equal(pubS3TimeoutMs(200 * 1024 * 1024), 8192000);
  assert.equal(pubS3TimeoutMs(1024 * 1024 * 1024), 14400000);
  assert.equal(pubS3MimeOf('track.mp3', 'audio/mp3'), 'audio/mpeg');
  assert.equal(pubS3MimeOf('track.m4a', ''), 'audio/mp4');
  assert.equal(pubS3MediaKind('svg', 'image/svg+xml'), 'file', 'SVG blocked from public S3 image uploads');
  assert.equal(pubS3MediaKind('pdf', 'application/pdf'), 'file');
  assert.equal(pubS3MediaKind('m4a', 'audio/mp4'), 'audio');

  const key = buildS3UploadKey('Secret Interview.m4a', 'audio/mp4', (u8) => u8.fill(0xab));
  assert.equal(key, 'lattice/' + 'ab'.repeat(16) + '.m4a', 'randomized key hides original filename');

  const puts = [];
  const fakeBlob = { size: 4096, type: 'audio/webm;codecs=opus' };
  const up = await uploadBlobToS3(fakeBlob, 'ep1.weba', loaded, {
    contentType: 'audio/webm',
    randomBytesFn: (u8) => u8.fill(0x11),
    fetchFn: async (url, init) => {
      puts.push({ url, init });
      return { ok: true, status: 200, text: async () => '' };
    },
  });
  assert.equal(puts.length, 1);
  assert.equal(puts[0].init.method, 'PUT');
  assert.equal(puts[0].init.headers['Content-Type'], 'audio/webm');
  assert.equal(up.url, 'https://cdn.test/lattice/' + '11'.repeat(16) + '.weba');
  assert.equal(up.mediaKind, 'audio');

  await assert.rejects(() => uploadBlobToS3(fakeBlob, 'a.weba', null, { fetchFn: async () => ({}) }), /not configured/);
  await assert.rejects(() => uploadBlobToS3({ size: PUB_S3_MAX_BYTES + 1, type: 'audio/mp4' }, 'huge.m4a', loaded, { fetchFn: async () => ({}) }), /500 MB/);
  await assert.rejects(() => uploadBlobToS3(fakeBlob, 'ep1.weba', { creds: { ...loaded.creds, endpoint: 'http://lan.local/s3' }, cfg: loaded.cfg }, { pageProtocol: 'https:', fetchFn: async () => ({}) }), /mixed-content/);
  await assert.rejects(() => uploadBlobToS3(fakeBlob, 'ep1.weba', loaded, { fetchFn: async () => ({ ok: false, status: 403, text: async () => 'RequestTimeTooSkewed' }) }), /device clock/);
  await assert.rejects(() => uploadBlobToS3(fakeBlob, 'ep1.weba', loaded, { fetchFn: async () => ({ ok: false, status: 413, text: async () => 'EntityTooLarge' }) }), /quota or size limit/);
  await assert.rejects(() => uploadBlobToS3(fakeBlob, 'ep1.weba', loaded, { fetchFn: async () => ({ ok: false, status: 500, text: async () => 'oops' }) }), /HTTP 500/);
  await assert.rejects(() => uploadBlobToS3(fakeBlob, 'ep1.weba', loaded, { fetchFn: async () => { const e = new Error('aborted'); e.name = 'AbortError'; throw e; } }), /timed out/);
  await assert.rejects(() => uploadBlobToS3(fakeBlob, 'ep1.weba', loaded, { fetchFn: async () => { throw new Error('ECONNREFUSED'); } }), /network or CORS/);
});

console.log('==> Bitcoin paywall helpers and fail-closed publish workflow');

await test('paywall normalization, pricing, strict amount parsing, and validation', () => {
  assert.deepEqual(normalizePaywall(null), { enabled: false, amount: 0, currency: 'sats', teaser: '', unlocks: 0 });
  assert.equal(normalizePaywall({ enabled: true, amount: 5000, currency: 'sats', teaser: 'x'.repeat(700) }).teaser.length, 600);
  assert.equal(formatPaywallPrice({ amount: 5000, currency: 'sats' }), '5,000 sats');
  assert.equal(formatPaywallPrice({ amount: 500, currency: 'usd' }), '$5.00');
  assert.equal(formatPaywallPrice({ amount: 99, currency: 'usd' }), '$0.99');

  assert.equal(parsePaywallAmountInput('5000', 'sats'), 5000);
  assert.equal(parsePaywallAmountInput('5,000', 'sats'), 5000);
  assert.equal(parsePaywallAmountInput('$5.00', 'usd'), 500);
  assert.equal(parsePaywallAmountInput('$1,250.5', 'usd'), 125050);
  assert.ok(Number.isNaN(parsePaywallAmountInput('5.123', 'usd')));
  assert.ok(Number.isNaN(parsePaywallAmountInput('5.', 'usd')));
  assert.ok(Number.isNaN(parsePaywallAmountInput('.5', 'usd')));
  assert.ok(Number.isNaN(parsePaywallAmountInput('1,2,3', 'sats')));
  assert.ok(Number.isNaN(parsePaywallAmountInput('5 000', 'sats')));
  assert.ok(Number.isNaN(parsePaywallAmountInput('abc', 'sats')));
  assert.equal(formatPaywallAmountInput(500, 'usd'), '5.00');
  assert.equal(formatPaywallAmountInput(5000, 'sats'), '5000');

  assert.equal(validatePaywallDraft({ enabled: true, amount: 5000, currency: 'sats', teaser: 'Intro' }).ok, true);
  // 250 3-byte CJK chars = 750 UTF-8 bytes > 600-byte server cap (must be rejected client-side too)
  assert.equal(validatePaywallDraft({ enabled: true, amount: 5000, currency: 'sats', teaser: 'あ'.repeat(250) }).ok, false);
  assert.equal(validatePaywallDraft({ enabled: true, amount: 5000, currency: 'sats', teaser: 'あ'.repeat(200) }).ok, true);
  assert.equal(validatePaywallDraft({ enabled: true, amount: 0, currency: 'sats', teaser: '' }).ok, false);
  assert.equal(validatePaywallDraft({ enabled: false, amount: 0, currency: 'sats', teaser: '' }).ok, true);
  assert.equal(validatePaywallDraft({ enabled: true, amount: 99999999999, currency: 'sats', teaser: '' }).ok, false);
});

await test('publishPostWorkflow paywall ordering, fail-closed on private/public, pre-arming public edits, and disable retry', async () => {
  const order = [];
  const okApi = {
    async savePage() { order.push('savePage'); return { ok: true, status: 200, rev: 1 }; },
    async setPaywall(req) { order.push(['setPaywall', req.paywall]); return { ok: true, status: 200 }; },
    async setShare(req) { order.push(['setShare', req.mode]); return { ok: true, status: 200 }; },
    async setComments() { order.push('setComments'); return { ok: true, status: 200 }; },
  };
  const res = await publishPostWorkflow(okApi, {
    title: 'Paid Podcast Ep 1',
    body: '![Ep 1](https://cdn.test/lattice/abc.m4a)',
    visibility: 'clearweb',
    paywall: { enabled: true, amount: 5000, currency: 'sats', teaser: 'Listen to the full episode.' },
    isNew: true,
    origin: 'https://ship.test',
    ship: '~zod',
  });
  assert.equal(res.paywall.enabled, true);
  assert.equal(order[0], 'savePage');
  assert.equal(order[1][0], 'setPaywall', 'setPaywall must run before setShare');
  assert.equal(order[2][0], 'setShare');

  const editOrder = [];
  await publishPostWorkflow({
    async setPaywall() { editOrder.push('setPaywall'); return { ok: true, status: 200 }; },
    async savePage() { editOrder.push('savePage'); return { ok: true, status: 200, rev: 2 }; },
    async setShare() { editOrder.push('setShare'); return { ok: true, status: 200 }; },
  }, {
    path: 'posts/existing-pub',
    title: 'Now Paid',
    body: 'Paid content',
    visibility: 'clearweb',
    initialVisibility: 'clearweb',
    paywall: { enabled: true, amount: 500, currency: 'usd', teaser: '' },
    initialPaywall: { enabled: false, amount: 0, currency: 'sats', teaser: '' },
    isNew: false,
    baseRev: 1,
  });
  assert.deepEqual(editOrder, ['setPaywall', 'savePage', 'setShare']);

  let shareCalled = false;
  const failPwApi = {
    async savePage() { return { ok: true, status: 200, rev: 2 }; },
    async setPaywall() { return { ok: false, status: 500, error: 'paywall store error' }; },
    async setShare() { shareCalled = true; return { ok: true, status: 200 }; },
  };
  await assert.rejects(
    () => publishPostWorkflow(failPwApi, {
      title: 'Paid Video',
      body: '![Video](https://cdn.test/lattice/v.mp4)',
      visibility: 'private',
      paywall: { enabled: true, amount: 500, currency: 'usd', teaser: '' },
      isNew: true,
    }),
    /Bitcoin paywall failed/,
  );
  assert.equal(shareCalled, false);

  const failDisable = await publishPostWorkflow({
    async savePage() { return { ok: true, status: 200, rev: 3 }; },
    async setPaywall() { return { ok: false, status: 500, error: 'db busy' }; },
    async setShare() { return { ok: true, status: 200 }; },
  }, {
    path: 'posts/was-paid',
    title: 'Free Now',
    body: 'Body',
    visibility: 'clearweb',
    initialVisibility: 'clearweb',
    paywall: { enabled: false, amount: 0, currency: 'sats', teaser: '' },
    initialPaywall: { enabled: true, amount: 5000, currency: 'sats', teaser: '' },
    isNew: false,
    baseRev: 2,
  });
  assert.equal(failDisable.paywall, null);
  assert.match(failDisable.paywallWarning, /db busy/);

  let pwCalls = 0;
  await publishPostWorkflow({
    async savePage() { return { ok: true, status: 200, rev: 4 }; },
    async setPaywall() { pwCalls++; return { ok: true, status: 200 }; },
    async setShare() { return { ok: true, status: 200 }; },
  }, {
    path: 'posts/same-pw',
    title: 'Same',
    body: 'Body',
    visibility: 'clearweb',
    initialVisibility: 'clearweb',
    paywall: { enabled: true, amount: 5000, currency: 'sats', teaser: 'Hi' },
    initialPaywall: { enabled: true, amount: 5000, currency: 'sats', teaser: 'Hi' },
    isNew: false,
    baseRev: 3,
  });
  assert.equal(pwCalls, 0, 'unchanged paywall skips setPaywall');

  const noPwRes = await publishPostWorkflow({
    async savePage() { return { ok: true, status: 200, rev: 1 }; },
    async setShare() { return { ok: true, status: 200 }; },
  }, {
    title: 'Legacy Client',
    body: 'Body',
    visibility: 'clearweb',
    paywall: { enabled: false, amount: 0, currency: 'sats', teaser: '' },
    isNew: true,
  });
  assert.equal(noPwRes.ok, true);
});

await test('review fixes: multi-line blockquote preserved, heading optional, invalid visibility defaults private, non-collision 409 does not retry', async () => {
  const multiBq = parsePostDoc('# Title\n\n> Line one\n> Line two\n\nBody text.', '', 'posts/bq');
  assert.equal(multiBq.subtitle, '', 'multi-line blockquote is not split into subtitle');
  assert.match(multiBq.bodyWithoutHeader, /^> Line one\n> Line two/, 'multi-line blockquote remains in body');

  const noH1 = composePostMarkdown({ title: 'Untitled', subtitle: '', body: 'Plain paragraph.', includeHeading: false });
  assert.equal(noH1, 'Plain paragraph.\n', 'includeHeading=false does not prepend # heading');

  let shareSeen = '';
  const mockPriv = {
    async savePage() { return { ok: true, status: 200, rev: 1 }; },
    async setShare(arg) { shareSeen = arg.mode; return { ok: true, status: 200 }; },
    async setComments() { return { ok: true, status: 200 }; },
  };
  await publishPostWorkflow(mockPriv, {
    path: 'posts/priv-test',
    title: 'Priv',
    body: 'Body',
    visibility: 'bogus-mode',
    isNew: true,
  });
  assert.equal(shareSeen, 'private', 'invalid visibility falls back to private, not clearweb');

  let saveCalls = 0;
  const mock409 = {
    async savePage() { saveCalls++; return { ok: false, status: 409, error: 'stale revision conflict' }; },
    async setShare() { return { ok: true, status: 200 }; },
    async setComments() { return { ok: true, status: 200 }; },
  };
  await assert.rejects(
    () => publishPostWorkflow(mock409, { path: 'posts/conflict', title: 'Conflict', body: 'Body', visibility: 'private', isNew: true }),
    /stale revision conflict/
  );
  assert.equal(saveCalls, 1, 'non-collision 409 does not retry slugs');
});

console.log(`ui-pub-unit: ${passed} passed, 0 failed`);
