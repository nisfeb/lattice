#!/usr/bin/env node
// ui-pub-unit.mjs: fast pure-Node unit and component tests for the consumer
// Lattice publishing and discovery front-end (/apps/lattice/pub).
import assert from 'node:assert/strict';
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
  isSafeUrl,
  isUserPostNode,
  mediaKindOfUrl,
  normalizeVisibility,
  parsePostDoc,
  publishPostWorkflow,
  renderRichContent,
  searchCatalog,
  slugifyTitle,
  validatePostPath,
} from '../ui-src/pub/core.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
let passed = 0;

async function test(name, fn) {
  await fn();
  passed++;
  console.log(`  ok  ${name}`);
}

console.log('==> assets and app.hoon wiring');

await test('pub.html and built pub.js exist and wire expected entry points', () => {
  const html = readFileSync(join(ROOT, 'code', 'nex', 'lattice', 'ui-app', 'pub.html'), 'utf8');
  const js = readFileSync(join(ROOT, 'code', 'nex', 'lattice', 'ui-app', 'pub.js'), 'utf8');
  const appHoon = readFileSync(join(ROOT, 'code', 'nex', 'lattice', 'app.hoon'), 'utf8');

  assert.match(html, /id="pub-root"/, 'pub.html defines #pub-root');
  assert.match(html, /src="\/apps\/lattice\/app\/theme\.js"/, 'pub.html loads theme.js');
  assert.match(html, /src="\/apps\/lattice\/pub\/pub\.js"/, 'pub.html loads pub.js');
  assert.ok(js.includes('BUILT FILE'), 'pub.js carries built header');

  assert.match(appHoon, /\/<\s+ld\s+\/lib\/lattice-discover\.hoon/, 'app.hoon imports lattice-discover');
  assert.match(appHoon, /\/<\s+pbh\s+ui-app\/pub\.html/, 'app.hoon imports pub.html');
  assert.match(appHoon, /\/<\s+pbj\s+ui-app\/pub\.js/, 'app.hoon imports pub.js');
  assert.match(appHoon, /\[%over %& \[\/app %'pub\.html'\]/, 'on-load covers pub.html');
  assert.match(appHoon, /\[%over %& \[\/app %'pub\.js'\]/, 'on-load covers pub.js');
  assert.match(appHoon, /\[%'GET' %discover\]/, 'app.hoon exposes GET /discover');
  assert.match(appHoon, /\[%'GET' %discover-search\]/, 'app.hoon exposes GET /discover-search');
  assert.match(appHoon, /\+\+\s+serve-pub/, 'app.hoon defines serve-pub');
  assert.match(appHoon, /href=\\"\/apps\/lattice\/pub\\">Open Publish/, 'Settings links /apps/lattice/pub');
  assert.match(appHoon, /class=\\"appcard\\" href=\\"\/apps\/lattice\/pub\\"/, 'Home links /apps/lattice/pub');
});

console.log('==> URL safety, media playback, and XSS sanitization');

await test('isSafeUrl allows safe protocols and blocks hostile schemes', () => {
  assert.equal(isSafeUrl('https://example.com/post.mp3'), true);
  assert.equal(isSafeUrl('http://localhost:8080/audio.wav'), true);
  assert.equal(isSafeUrl('urb://~nisfeb/start'), true);
  assert.equal(isSafeUrl('/apps/lattice/f/posts/media/cover.svg'), true);

  assert.equal(isSafeUrl('javascript:alert(1)'), false);
  assert.equal(isSafeUrl('JaVaScRiPt:alert(1)'), false);
  assert.equal(isSafeUrl('data:text/html,<script>alert(1)</script>'), false);
  assert.equal(isSafeUrl('vbscript:msgbox(1)'), false);
  assert.equal(isSafeUrl('//evil.example/payload.js'), false);
  assert.equal(isSafeUrl('/apps/lattice/../etc/passwd'), false);
  assert.equal(isSafeUrl('https://example.com/\x00bad'), false);
});

await test('mediaKindOfUrl classifies audio, video, image, and link URLs', () => {
  assert.equal(mediaKindOfUrl('https://cdn.example.com/ep1.mp3?sig=abc'), 'audio');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/voice.m4a#t=10'), 'audio');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/track.ogg'), 'audio');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/demo.mp4?dl=1'), 'video');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/clip.webm'), 'video');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/photo.webp'), 'image');
  assert.equal(mediaKindOfUrl('https://cdn.example.com/icon.svg'), 'image');
  assert.equal(mediaKindOfUrl('https://example.com/article'), 'link');
});

await test('renderRichContent upgrades audio, video, images, and urb:// links safely', () => {
  const md = [
    '# Episode 1',
    '',
    'Welcome to **Lattice** with *clean* `formatting`.',
    '',
    '![Intro Episode](https://cdn.example.com/ep1.mp3)',
    '',
    '![Launch Clip](https://cdn.example.com/launch.mp4)',
    '',
    '![Cover Art](https://cdn.example.com/cover.png)',
    '',
    'Read [Start Here](urb://~nisfeb/start) or [Docs](https://groundwire.io).',
    '',
    '<script>alert("xss")</script> [Bad](javascript:alert(1)) ![Nope](javascript:alert(2))',
  ].join('\n');

  const html = renderRichContent(md, 'md');
  assert.match(html, /<audio controls preload="metadata" src="https:\/\/cdn\.example\.com\/ep1\.mp3"/);
  assert.match(html, /<video controls playsinline preload="metadata" src="https:\/\/cdn\.example\.com\/launch\.mp4"/);
  assert.match(html, /<figure class="pub-media pub-image"><img src="https:\/\/cdn\.example\.com\/cover\.png"/);
  assert.match(html, /href="#read\/urb%3A%2F%2F~nisfeb%2Fstart"/);
  assert.match(html, /data-urb="urb:\/\/~nisfeb\/start"/);
  assert.match(html, /href="https:\/\/groundwire\.io" target="_blank" rel="noopener noreferrer"/);
  assert.ok(!html.includes('<script>'), 'raw script tag must be escaped');
  assert.ok(!html.includes('javascript:'), 'javascript: URLs must never appear in output');
});

await test('renderRichContent renders gemtext with media playback and safe links', () => {
  const gmi = [
    '# Dispatch',
    '=> https://cdn.example.com/podcast.ogg Weekly Podcast',
    '=> urb://~ricsul-bilwyt/lattice Architecture Guide',
    '* First point',
    '> A short pull quote',
  ].join('\n');
  const html = renderRichContent(gmi, 'gmi');
  assert.match(html, /<h1>Dispatch<\/h1>/);
  assert.match(html, /<audio controls preload="metadata" src="https:\/\/cdn\.example\.com\/podcast\.ogg"/);
  assert.match(html, /data-urb="urb:\/\/~ricsul-bilwyt\/lattice"/);
  assert.match(html, /<ul>\n<li>First point<\/li>\n<\/ul>/);
  assert.match(html, /<blockquote><p>A short pull quote<\/p><\/blockquote>/);
});

console.log('==> slugging, parsing, and composer helpers');

await test('slugifyTitle, defaultPostPath, and validatePostPath handle edge cases', () => {
  assert.equal(slugifyTitle('Hello, World! 2026'), 'hello-world-2026');
  assert.equal(slugifyTitle('Café & Résumé'), 'cafe-resume');
  assert.equal(slugifyTitle('   !!!   '), 'untitled-post');
  assert.equal(defaultPostPath('My First Dispatch'), 'posts/my-first-dispatch');

  assert.deepEqual(validatePostPath('posts/my-post'), { ok: true, path: 'posts/my-post' });
  assert.equal(validatePostPath('').ok, false);
  assert.equal(validatePostPath('posts/../secret').ok, false);
  assert.equal(validatePostPath('posts/bad name').ok, false);
});

await test('composePostMarkdown and parsePostDoc round-trip metadata and media detection', () => {
  const md = composePostMarkdown({
    title: 'Podcast Launch',
    subtitle: 'Why personal servers make better media feeds',
    body: 'Listen below:\n\n![Ep 1](https://cdn.example.com/ep1.mp3)\n\nThanks for tuning in.',
  });
  const parsed = parsePostDoc(md, '', 'posts/podcast-launch');
  assert.equal(parsed.title, 'Podcast Launch');
  assert.equal(parsed.subtitle, 'Why personal servers make better media feeds');
  assert.equal(parsed.mediaType, 'audio');
  assert.ok(parsed.words >= 12);
  assert.equal(parsed.readMinutes, 1);
  assert.match(parsed.bodyWithoutHeader, /Listen below:/);
});

await test('formatMediaSnippet, normalizeVisibility, buildShareLinks, and isUserPostNode', () => {
  assert.equal(formatMediaSnippet('audio', 'https://cdn.example.com/a.mp3', 'Ep 1'), '![Ep 1](https://cdn.example.com/a.mp3)');
  assert.equal(formatMediaSnippet('image', 'javascript:alert(1)', 'Bad'), '');

  assert.equal(normalizeVisibility('clearweb').published, true);
  assert.equal(normalizeVisibility('shared').label, 'Network Only');
  assert.equal(normalizeVisibility('private').published, false);

  const links = buildShareLinks({
    origin: 'https://urbit.example.com',
    ship: '~nisfeb',
    path: 'posts/hello',
    mode: 'clearweb',
  });
  assert.equal(links.webUrl, 'https://urbit.example.com/apps/lattice/c/posts/hello');
  assert.equal(links.urbUrl, 'urb://~nisfeb/posts/hello');

  assert.equal(isUserPostNode({ page: true, path: 'posts/hello', kind: 'md' }), true);
  assert.equal(isUserPostNode({ page: true, path: 'conflicts/old', kind: 'md' }), false);
  assert.equal(isUserPostNode({ page: true, path: 'theme', kind: 'css' }), false);
  assert.equal(isUserPostNode({ page: true, path: 'theme', kind: 'css' }, true), true);
});

console.log('==> curated discovery and instant search');

await test('searchCatalog ranks creators, featured pages, local posts, follows, and bookmarks', () => {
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
  ];
  const folderFollows = [
    { host: '~nisfeb', path: '/notes', pages: [{ key: '/notes/talon-notes', title: 'Talon Roadmap', new: true }] },
  ];
  const bookmarks = [
    { url: 'urb://~nisfeb/site/talon/index', title: 'Talon Saved Bookmark', folder: 'apps' },
  ];

  const r1 = searchCatalog({ query: 'talon', creators, featured, localPages, folderFollows, bookmarks });
  assert.equal(r1.creators.length, 1);
  assert.equal(r1.featured[0].id, '2');
  assert.equal(r1.following.length, 1);
  assert.equal(r1.bookmarks.length, 1);

  const rMedia = searchCatalog({ query: '', category: 'media', creators, featured, localPages });
  assert.equal(rMedia.local.length, 1);
  assert.equal(rMedia.local[0].path, 'posts/audio-log');

  assert.deepEqual(detectDirectTarget('~nisfeb'), { kind: 'creator', ship: '~nisfeb', url: 'urb://~nisfeb/index', label: '~nisfeb' });
  assert.deepEqual(detectDirectTarget('urb://~nisfeb/start'), { kind: 'urb', url: 'urb://~nisfeb/start', label: 'urb://~nisfeb/start' });
  assert.equal(detectDirectTarget('plain search'), null);
});

console.log('==> 1-click publish workflow');

await test('publishPostWorkflow saves, publishes, enables comments, and returns links', async () => {
  const calls = [];
  const mockApi = {
    async savePage(req) {
      calls.push(['savePage', req]);
      return { ok: true, status: 200, rev: 1 };
    },
    async setShare(req) {
      calls.push(['setShare', req]);
      return { ok: true, status: 200 };
    },
    async setComments(req) {
      calls.push(['setComments', req]);
      return { ok: true, status: 200 };
    },
  };

  const res = await publishPostWorkflow(mockApi, {
    title: 'Hello Sovereign Web',
    subtitle: 'First issue',
    body: 'Publishing directly from my ship.',
    visibility: 'clearweb',
    allowComments: true,
    isNew: true,
    origin: 'https://ship.test',
    ship: '~zod',
  });

  assert.equal(res.ok, true);
  assert.equal(res.path, 'posts/hello-sovereign-web');
  assert.equal(res.rev, 1);
  assert.equal(res.links.webUrl, 'https://ship.test/apps/lattice/c/posts/hello-sovereign-web');
  assert.equal(res.links.urbUrl, 'urb://~zod/posts/hello-sovereign-web');
  assert.equal(calls.length, 3);
  assert.equal(calls[0][1].dname, 'Hello Sovereign Web');
  assert.equal(calls[1][1].mode, 'clearweb');
  assert.equal(calls[2][1].on, true);
});

await test('publishPostWorkflow retries slug suffix on 409 conflict and validates input', async () => {
  const attempts = [];
  const mockApi = {
    async savePage(req) {
      attempts.push(req.name);
      if (req.name === 'posts/duplicate') return { ok: false, status: 409, error: 'page exists' };
      return { ok: true, status: 200, rev: 0 };
    },
    async setShare() {
      return { ok: true, status: 200 };
    },
  };

  const res = await publishPostWorkflow(mockApi, {
    title: 'Duplicate',
    body: 'Second post with the same title.',
    visibility: 'shared',
    isNew: true,
    ship: '~zod',
  });
  assert.deepEqual(attempts, ['posts/duplicate', 'posts/duplicate-2']);
  assert.equal(res.path, 'posts/duplicate-2');
  assert.equal(res.links.webUrl, '');
  assert.equal(res.links.urbUrl, 'urb://~zod/posts/duplicate-2');

  await assert.rejects(
    () => publishPostWorkflow(mockApi, { title: '', body: 'Text', isNew: true }),
    /Add a title/,
  );
  await assert.rejects(
    () => publishPostWorkflow(mockApi, { title: 'Title', body: '   ', isNew: true }),
    /Write something/,
  );
});

console.log('==> built pub.js boot and render smoke test');

await test('built pub.js boots in a minimal DOM and renders curated discovery landing page', async () => {
  const pubJs = readFileSync(join(ROOT, 'code', 'nex', 'lattice', 'ui-app', 'pub.js'), 'utf8');
  const rootEl = {
    innerHTML: '',
    listeners: new Map(),
    addEventListener(ev, fn) { this.listeners.set(ev, fn); },
    querySelector() { return null; },
  };
  const fetches = [];
  const mockFetch = async (url) => {
    fetches.push(url);
    const jsonResp = (obj) => ({
      ok: true,
      status: 200,
      headers: { get: () => 'application/json' },
      async json() { return obj; },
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
      getElementById: (id) => (id === 'pub-root' ? rootEl : null),
      querySelector: () => null,
      addEventListener() {},
    },
  };
  vm.runInNewContext(pubJs, sandbox);
  await new Promise((r) => setTimeout(r, 25));

  assert.ok(fetches.includes('/apps/lattice/discover'), 'boot fetches /discover');
  assert.ok(fetches.includes('/apps/lattice/page-dump'), 'boot fetches /page-dump');
  assert.ok(fetches.includes('/apps/lattice/bookmarks'), 'boot fetches /bookmarks');
  assert.match(rootEl.innerHTML, /Featured Creators/, 'renders Featured Creators section');
  assert.match(rootEl.innerHTML, /Welcome to Lattice/, 'renders featured story card');
  assert.match(rootEl.innerHTML, /\+ Start a post/, 'renders 1-click write CTA');
});

console.log(`ui-pub-unit: ${passed} passed, 0 failed`);
