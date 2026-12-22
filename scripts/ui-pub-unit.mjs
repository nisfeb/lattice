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
  isS3Ready,
  loadS3Config,
  parseS3Config,
  parseS3Creds,
  presignS3Put,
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
    if (url === '/apps/lattice/page-dump') return jsonResp({ nodes: [] });
    if (url === '/apps/lattice/bookmarks') return jsonResp({ ok: true, items: [] });
    if (url === '/apps/lattice/paywall-settings') return jsonResp({ configured: false, btcpay_url: '', btcpay_store: '', key_set: false, hook_set: false, site_url: '', webhook_path: '/apps/lattice/hooks/btcpay' });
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
});

console.log('==> podcast recording, S3 SigV4 upload, and playable audio embeds');

await test('pure-JS SHA-256, HMAC, and SigV4 presign match node:crypto', () => {
  const toHex = (u8) => Buffer.from(u8).toString('hex');
  for (const msg of ['', 'abc', 'a'.repeat(55), 'a'.repeat(64), 'podcast episode 1 🎙️']) {
    assert.equal(toHex(s3Sha256(msg)), createHash('sha256').update(msg).digest('hex'));
  }
  assert.equal(
    toHex(s3Hmac('AWS4secret-key', '20261221')),
    createHmac('sha256', 'AWS4secret-key').update('20261221').digest('hex'),
  );

  const now = new Date('2026-12-21T12:00:00Z');
  const req = presignS3Put({
    creds: { endpoint: 'https://s3.infinitum.test/s3', accessKeyId: 'test-access-id', secretAccessKey: 'test-secret-val' },
    cfg: { bucket: 'media', region: 'us-east-1', publicUrlBase: '' },
    key: 'lattice/sample-ep1.m4a',
    contentType: 'audio/mp4',
    now,
  });
  assert.ok(req.url.startsWith('https://s3.infinitum.test/s3/media/lattice/sample-ep1.m4a?'));
  assert.ok(req.url.includes('X-Amz-Algorithm=AWS4-HMAC-SHA256'));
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
  assert.equal(doReq.headers['x-amz-acl'], 'public-read');
  assert.equal(doReq.headers['Cache-Control'], 'public, max-age=3600');
  assert.equal(doReq.publicUrl, 'https://cdn.example.com/lattice/abcd.weba');
});

await test('chooseRecordingFormat always picks audio extensions and renders playable <audio>', () => {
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
  assert.equal(recordingFilename('My First Podcast!', 'm4a'), 'my-first-podcast.m4a');
});

await test('loadS3Config and uploadBlobToS3 upload recorded audio and enforce limits', async () => {
  const mockScry = async (url) => {
    if (url.endsWith('credentials.json')) {
      return { ok: true, json: async () => ({ 'storage-update': { credentials: { endpoint: 'https://s3.test/s3', 'access-key-id': 'k', 'secret-access-key': 's' } } }) };
    }
    return { ok: true, json: async () => ({ 'storage-update': { configuration: { 'current-bucket': 'bucket1', region: 'us-east-1', 'public-url-base': 'https://cdn.test' } } }) };
  };
  const loaded = await loadS3Config(mockScry);
  assert.ok(loaded && isS3Ready(loaded.creds, loaded.cfg));
  assert.equal(parseS3Creds({ credentials: { endpoint: 'e', accessKeyId: 'a', secretAccessKey: 's' } }).accessKeyId, 'a');
  assert.equal(parseS3Config({ configuration: { currentBucket: 'b' } }).region, 'us-east-1');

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

  await assert.rejects(
    () => uploadBlobToS3({ size: PUB_S3_MAX_BYTES + 1, type: 'audio/mp4' }, 'huge.m4a', loaded),
    /500 MB/,
  );
  await assert.rejects(
    () => uploadBlobToS3(fakeBlob, 'ep1.weba', loaded, {
      fetchFn: async () => ({ ok: false, status: 403, text: async () => 'AccessDenied' }),
    }),
    /rejected the upload/,
  );
});

console.log('==> Bitcoin paywall helpers and fail-closed publish workflow');

await test('paywall normalization, pricing, parsing, and validation', () => {
  assert.deepEqual(normalizePaywall(null), { enabled: false, amount: 0, currency: 'sats', teaser: '', unlocks: 0 });
  assert.equal(formatPaywallPrice({ amount: 5000, currency: 'sats' }), '5,000 sats');
  assert.equal(formatPaywallPrice({ amount: 500, currency: 'usd' }), '$5.00');
  assert.equal(formatPaywallPrice({ amount: 99, currency: 'usd' }), '$0.99');

  assert.equal(parsePaywallAmountInput('5000', 'sats'), 5000);
  assert.equal(parsePaywallAmountInput('5,000', 'sats'), 5000);
  assert.equal(parsePaywallAmountInput('$5.00', 'usd'), 500);
  assert.equal(parsePaywallAmountInput('12.5', 'usd'), 1250);
  assert.ok(Number.isNaN(parsePaywallAmountInput('5.123', 'usd')));
  assert.ok(Number.isNaN(parsePaywallAmountInput('abc', 'sats')));
  assert.equal(formatPaywallAmountInput(500, 'usd'), '5.00');
  assert.equal(formatPaywallAmountInput(5000, 'sats'), '5000');

  assert.equal(validatePaywallDraft({ enabled: true, amount: 5000, currency: 'sats', teaser: 'Intro' }).ok, true);
  assert.equal(validatePaywallDraft({ enabled: true, amount: 0, currency: 'sats', teaser: '' }).ok, false);
  assert.equal(validatePaywallDraft({ enabled: false, amount: 0, currency: 'sats', teaser: '' }).ok, true);
  assert.equal(validatePaywallDraft({ enabled: true, amount: 99999999999, currency: 'sats', teaser: '' }).ok, false);
});

await test('publishPostWorkflow sets Bitcoin paywall BEFORE setShare and fails closed on paywall error', async () => {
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
  assert.equal(res.paywall.amount, 5000);
  assert.equal(order[0], 'savePage');
  assert.equal(order[1][0], 'setPaywall', 'setPaywall must run before setShare');
  assert.equal(order[2][0], 'setShare');

  // Fail closed: if setPaywall fails on a newly enabled paid post, setShare must NOT be called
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
      visibility: 'clearweb',
      paywall: { enabled: true, amount: 500, currency: 'usd', teaser: '' },
      isNew: true,
    }),
    /Bitcoin paywall failed/,
  );
  assert.equal(shareCalled, false, 'paid post must never flip public if setPaywall fails');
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
