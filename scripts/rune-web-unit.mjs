#!/usr/bin/env node
// rune-web-unit.mjs: fast pure-Node unit and component tests for the default
// Rune Wasm32 web UI routing, runtime packing, and boot/fallback shell.
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gunzipSync } from 'node:zlib';
import { checkPin, isSafeAssetName, packRuneWeb, sha256Hex, snippetFlatName } from './build-rune-web.mjs';
import { PIN } from './lib/rune-web-pin.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
let passed = 0;

async function test(name, fn) {
  await fn();
  passed++;
  console.log(`  ok  ${name}`);
}

function loadBootModule() {
  const html = readFileSync(join(ROOT, 'code', 'nex', 'lattice', 'ui-app', 'rune.html'), 'utf8');
  assert.match(html, /<base\s+href="\/apps\/lattice\/rune\/">/, 'rune.html sets base href to /apps/lattice/rune/');
  assert.match(html, /href="\/apps\/lattice\/manifest\.webmanifest"/, 'rune.html links manifest.webmanifest');
  const m = html.match(/<script type="module">([\s\S]*?)<\/script>/);
  assert.ok(m, 'rune.html has inline module script');
  const dataUrl = 'data:text/javascript;base64,' + Buffer.from(m[1], 'utf8').toString('base64');
  return import(dataUrl);
}

function makeMockStorage(initial = {}) {
  const map = new Map(Object.entries(initial));
  return {
    getItem: (k) => (map.has(k) ? map.get(k) : null),
    setItem: (k, v) => map.set(k, String(v)),
    removeItem: (k) => map.delete(k),
    _map: map,
  };
}

function makeMockCache(initialEntries = {}) {
  const store = new Map(Object.entries(initialEntries));
  const cacheObj = {
    async match(url) {
      const hit = store.get(url);
      return hit ? hit.clone() : undefined;
    },
    async put(url, resp) {
      store.set(url, resp);
    },
    async keys() {
      return [...store.keys()].map((u) => ({ url: u.startsWith('http') ? u : 'https://ship.test' + u }));
    },
    async delete(k) {
      const target = typeof k === 'string' ? k : k.url;
      for (const existing of [...store.keys()]) {
        const full = existing.startsWith('http') ? existing : 'https://ship.test' + existing;
        if (existing === target || full === target) store.delete(existing);
      }
      return true;
    },
  };
  return {
    store,
    api: { async open() { return cacheObj; } },
  };
}

function makeResp(body, { status = 200, headers = {} } = {}) {
  const buf = Buffer.isBuffer(body) ? body : Buffer.from(typeof body === 'string' ? body : JSON.stringify(body));
  const hdrs = new Map(Object.entries(headers).map(([k, v]) => [k.toLowerCase(), v]));
  const resp = {
    ok: status >= 200 && status < 300,
    status,
    headers: { get: (k) => hdrs.get(k.toLowerCase()) ?? null },
    async json() { return JSON.parse(buf.toString('utf8')); },
    async arrayBuffer() { return buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength); },
    clone() { return makeResp(buf, { status, headers }); },
  };
  return resp;
}

function makeEnv(overrides = {}) {
  const redirects = [];
  const statuses = [];
  const imports = [];
  const fetches = [];
  let cleared = false;
  let initedWith = null;
  let booted = false;
  const storage = makeMockStorage(overrides.storage || {});
  const cache = makeMockCache(overrides.cache || {});
  const env = {
    WebAssembly: { Suspending: function Suspending() {} },
    navigator: { gpu: { async requestAdapter() { return { name: 'mock-gpu' }; } } },
    location: {
      origin: 'https://ship.test',
      pathname: '/apps/lattice/rune',
      search: overrides.search || '',
      replace(u) { redirects.push(u); },
    },
    localStorage: storage,
    caches: cache.api,
    pollMs: 0,
    pollMax: 5,
    async sleep() {},
    async fetch(url, opts = {}) {
      fetches.push({ url, method: opts.method || 'GET' });
      if (overrides.onFetch) return overrides.onFetch(url, opts);
      throw new Error(`unexpected fetch: ${url}`);
    },
    async importModule(url) {
      imports.push(url);
      return {
        async default(arg) { initedWith = arg; },
        async boot() { booted = true; },
      };
    },
    setStatus(text, opts) { statuses.push({ text, opts }); },
    clearStatus() { cleared = true; },
    ...overrides.env,
  };
  return {
    env, redirects, statuses, imports, fetches, storage, cache,
    get cleared() { return cleared; },
    get initedWith() { return initedWith; },
    get booted() { return booted; },
  };
}

const bootMod = await loadBootModule();

console.log('==> ship defaults & pin checks');
await test('pin and default UI routes match across repo', () => {
  const errs = checkPin(ROOT);
  assert.deepEqual(errs, [], errs.join('\n'));
});

await test('checkPin rejects missing source URL, redirect URLs, empty files, and mismatched hashes', () => {
  const noUrl = checkPin(ROOT, { ...PIN, url: '' });
  assert.ok(noUrl.some((e) => /PIN\.url is empty/.test(e)), `expected empty url error, got: ${noUrl}`);

  const redirectUrl = checkPin(ROOT, { ...PIN, url: 'https://github.com/nisfeb/lattice/releases/download/v1.0.61/' });
  assert.ok(redirectUrl.some((e) => /release redirects/.test(e)), `expected redirect url error, got: ${redirectUrl}`);

  const noFiles = checkPin(ROOT, { ...PIN, files: [] });
  assert.ok(noFiles.some((e) => /PIN\.files is empty/.test(e)), `expected empty files error, got: ${noFiles}`);

  const badSha = checkPin(ROOT, {
    ...PIN,
    files: PIN.files.map((f, i) => (i === 0 ? { ...f, sha256: '0'.repeat(64) } : f)),
  });
  assert.ok(badSha.some((e) => /\.sha256/.test(e)), `expected sha256 mismatch error, got: ${badSha}`);
});

await test('app.hoon wires Rune as default tile, PWA start_url, SW cache, Settings links, and stale-file cleanup', () => {
  const appHoon = readFileSync(join(ROOT, 'code', 'nex', 'lattice', 'app.hoon'), 'utf8');
  assert.match(appHoon, /href\+s\+default-ui-href:lrn/, 'tile.json grub uses default-ui-href:lrn');
  assert.match(appHoon, /"start_url":"\/apps\/lattice\/rune"/, 'manifest-json start_url is /apps/lattice/rune');
  assert.match(appHoon, /\['off' b\+&\]/, 'rune-drop persists opt-out flag in /rune/state.json');
  assert.match(appHoon, /\['off' b\+\|\]/, 'rune-install clears opt-out flag in /rune/state.json');
  assert.match(appHoon, /"id":"\/apps\/lattice"/, 'manifest-json keeps stable PWA id');
  assert.match(appHoon, /"scope":"\/apps\/lattice"/, 'manifest-json keeps scope');
  assert.match(appHoon, /k!=="lattice-rune"/, 'sw-js preserves lattice-rune cache on activate');
  assert.match(appHoon, /\[uih rnh uij/, 'shell-ver mug covers rnh');
  assert.match(appHoon, /href=\\"\/apps\/lattice\/rune\\">&#9998; editor/, 'reader menu points to /apps/lattice/rune');
  assert.match(appHoon, /class=\\"appcard\\" href=\\"\/apps\/lattice\/rune\\"/, 'home card points to /apps/lattice/rune');
  assert.match(appHoon, /href=\\"\/apps\/lattice\/rune\?ui=classic\\">Open classic web UI/, 'Settings classic link routes through /rune?ui=classic to save latUi');
  assert.match(appHoon, /href=\\"\/apps\/lattice\/rune\?ui=rune\\">Open Lattice UI/, 'Settings Rune link routes through /rune?ui=rune');
  assert.match(appHoon, /stale-files:lrn/, '+rune-install-run deletes stale /rune/* files from previous manifest');
});

console.log('==> build-rune-web packer');
await test('packs snippets, app.js, gzipped wasm, fonts, and valid manifest', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'lattice-rune-pack-'));
  try {
    const webDir = join(tmp, 'web');
    const outDir = join(tmp, 'out');
    const snip1 = join(webDir, 'snippets', 'rune-0123456789abcdef', 'src', 'platform', 'web');
    const snip2 = join(webDir, 'snippets', 'rune-text-fedcba9876543210', 'src', 'fonts');
    mkdirSync(snip1, { recursive: true });
    mkdirSync(snip2, { recursive: true });
    writeFileSync(join(snip1, 'bridge.js'), 'export function mount() { return 1; }\n');
    writeFileSync(join(snip2, 'platform_text.js'), 'export function rasterize() { return 2; }\n');
    writeFileSync(join(webDir, 'app.js'),
      "import { mount } from './snippets/rune-0123456789abcdef/src/platform/web/bridge.js';\n"
      + "import * as t from \"./snippets/rune-text-fedcba9876543210/src/fonts/platform_text.js\";\n"
      + "export default async function init() { return [mount(), t.rasterize()]; }\n"
      + "export async function boot() {}\n");
    const rawWasm = Buffer.from('\0asm\x01\0\0\0mock-wasm-payload');
    writeFileSync(join(webDir, 'app_bg.wasm'), rawWasm);
    const rawFont = Buffer.from('mock-inter-font-bytes');
    writeFileSync(join(webDir, 'Inter-Regular.ttf'), rawFont);

    const manifest = packRuneWeb(webDir, outDir, '1.0.61');
    assert.equal(manifest.version, '1.0.61');
    assert.equal(manifest.files.length, 5);
    for (const f of manifest.files) {
      assert.ok(isSafeAssetName(f.name), `safe name ${f.name}`);
      assert.ok(isSafeAssetName(f.file), `safe file ${f.file}`);
      const bytes = readFileSync(join(outDir, f.file));
      assert.equal(bytes.length, f.size);
      assert.equal(sha256Hex(bytes), f.sha256);
    }

    const packedApp = readFileSync(join(outDir, 'app.js'), 'utf8');
    assert.ok(!packedApp.includes('./snippets/'), 'no ./snippets/ import remains');
    const bridgeEntry = manifest.files.find((f) => f.name === 's-rune-bridge.js');
    assert.ok(bridgeEntry);
    assert.ok(packedApp.includes(`./s-rune-bridge.js?h=${bridgeEntry.sha256}`));

    const wasmEntry = manifest.files.find((f) => f.name === 'app_bg.wasm');
    assert.equal(wasmEntry.file, 'app_bg.wasm.gz');
    assert.equal(wasmEntry.encoding, 'gzip');
    assert.deepEqual(gunzipSync(readFileSync(join(outDir, 'app_bg.wasm.gz'))), rawWasm);

    const fontEntry = manifest.files.find((f) => f.name === 'Inter-Regular.ttf');
    assert.equal(fontEntry.file, 'Inter-Regular.ttf.gz');
    assert.equal(fontEntry.type, 'font/ttf');
    assert.deepEqual(gunzipSync(readFileSync(join(outDir, 'Inter-Regular.ttf.gz'))), rawFont);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

await test('packer rejects relative snippet imports and missing core files', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'lattice-rune-bad-'));
  try {
    const webDir = join(tmp, 'web');
    const snip = join(webDir, 'snippets', 'rune-0123456789abcdef', 'src');
    mkdirSync(snip, { recursive: true });
    writeFileSync(join(snip, 'a.js'), "import x from './b.js';\nexport default x;\n");
    writeFileSync(join(webDir, 'app.js'), "import a from './snippets/rune-0123456789abcdef/src/a.js';\n");
    writeFileSync(join(webDir, 'app_bg.wasm'), Buffer.from('\0asm\x01\0\0\0'));
    assert.throws(() => packRuneWeb(webDir, join(tmp, 'out'), '1.0.61'), /imports a relative file/);
    assert.throws(() => packRuneWeb(join(tmp, 'empty'), join(tmp, 'out2'), '1.0.61'), /missing/);
    assert.equal(snippetFlatName('rune-0123456789abcdef/src/platform/web/bridge.js'), 's-rune-bridge.js');
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

console.log('==> rune.html boot & fallback controller');
await test('classicUrl strips ui/fallback while preserving deep-link params', () => {
  assert.equal(bootMod.classicUrl('?ui=classic&name=notes%2Ftoday'), '/apps/lattice/app?name=notes%2Ftoday');
  assert.equal(bootMod.classicUrl('?fallback=0&view=know&key=a'), '/apps/lattice/app?view=know&key=a');
  assert.equal(bootMod.classicUrl('?ui=classic'), '/apps/lattice/app');
  assert.equal(bootMod.classicUrl(''), '/apps/lattice/app');
});

await test('boots Rune UI directly when capable and installed, caching immutable wasm and pruning stale', async () => {
  const staleUrl = 'https://ship.test/apps/lattice/rune/app_bg.wasm?h=oldhash';
  const wasmBytes = Buffer.from('\0asm\x01\0\0\0live');
  const h = makeEnv({
    cache: { [staleUrl]: makeResp(Buffer.from('stale')) },
    onFetch(url) {
      if (url === '/apps/lattice/rune-status') {
        return makeResp({
          pin: '1.0.61',
          have: '1.0.61',
          busy: false,
          source: true,
          files: { 'app.js': 'aaa', 'app_bg.wasm': 'bbb' },
        });
      }
      if (url === '/apps/lattice/rune/app_bg.wasm?h=bbb') {
        return makeResp(wasmBytes, { headers: { 'cache-control': 'private, max-age=31536000, immutable' } });
      }
      throw new Error('unexpected ' + url);
    },
  });
  const res = await bootMod.runBoot(h.env);
  assert.equal(res, 'booted');
  assert.deepEqual(h.imports, ['/apps/lattice/rune/app.js?h=aaa']);
  assert.ok(h.initedWith && h.initedWith.module_or_path instanceof ArrayBuffer);
  assert.equal(Buffer.from(h.initedWith.module_or_path).toString(), wasmBytes.toString());
  assert.equal(h.booted, true);
  assert.equal(h.cleared, true);
  assert.equal(h.redirects.length, 0);
  assert.ok(!h.cache.store.has(staleUrl), 'stale wasm cache entry pruned');
  assert.ok(h.cache.store.has('/apps/lattice/rune/app_bg.wasm?h=bbb'), 'new wasm cached');
});

await test('boots immediately and triggers background update when installed version is behind pin on pinned source', async () => {
  const h = makeEnv({
    onFetch(url, opts) {
      if (url === '/apps/lattice/rune-status') {
        return makeResp({
          pin: '1.0.62',
          have: '1.0.61',
          busy: false,
          source: true,
          override: false,
          files: { 'app.js': 'aaa', 'app_bg.wasm': 'bbb' },
        });
      }
      if (url === '/apps/lattice/rune-install' && opts.method === 'POST') return makeResp({ ok: true });
      if (url === '/apps/lattice/rune/app_bg.wasm?h=bbb') return makeResp(Buffer.from('\0asm'));
      throw new Error('unexpected ' + url);
    },
  });
  const res = await bootMod.runBoot(h.env);
  assert.equal(res, 'booted');
  assert.ok(h.fetches.some((f) => f.url === '/apps/lattice/rune-install' && f.method === 'POST'));
});

await test('does not loop background re-install when source.json override serves a version different from pin', async () => {
  const h = makeEnv({
    onFetch(url) {
      if (url === '/apps/lattice/rune-status') {
        return makeResp({
          pin: '1.0.61',
          have: '1.0.62-dev',
          busy: false,
          source: true,
          override: true,
          files: { 'app.js': 'aaa', 'app_bg.wasm': 'bbb' },
        });
      }
      if (url === '/apps/lattice/rune/app_bg.wasm?h=bbb') return makeResp(Buffer.from('\0asm'));
      throw new Error('unexpected ' + url);
    },
  });
  const res = await bootMod.runBoot(h.env);
  assert.equal(res, 'booted');
  assert.equal(h.fetches.filter((f) => f.url === '/apps/lattice/rune-install').length, 0);
});

await test('does not hammer background re-install on every load after a pinned update error', async () => {
  const h = makeEnv({
    onFetch(url) {
      if (url === '/apps/lattice/rune-status') {
        return makeResp({
          pin: '1.0.62',
          have: '1.0.61',
          busy: false,
          source: true,
          override: false,
          error: 'app_bg.wasm.gz: HTTP 502',
          files: { 'app.js': 'aaa', 'app_bg.wasm': 'bbb' },
        });
      }
      if (url === '/apps/lattice/rune/app_bg.wasm?h=bbb') return makeResp(Buffer.from('\0asm'));
      throw new Error('unexpected ' + url);
    },
  });
  const res = await bootMod.runBoot(h.env);
  assert.equal(res, 'booted');
  assert.equal(h.fetches.filter((f) => f.url === '/apps/lattice/rune-install').length, 0);
});

await test('auto-installs and boots once ready on freshly provisioned ship with source configured', async () => {
  let statusCalls = 0;
  const h = makeEnv({
    onFetch(url, opts) {
      if (url === '/apps/lattice/rune-status') {
        statusCalls++;
        if (statusCalls === 1) return makeResp({ pin: '1.0.61', have: null, busy: false, source: true, files: null, error: null });
        if (statusCalls === 2) return makeResp({ pin: '1.0.61', have: null, busy: true, source: true, files: null, error: null });
        return makeResp({ pin: '1.0.61', have: '1.0.61', busy: false, source: true, files: { 'app.js': 'a1', 'app_bg.wasm': 'b1' }, error: null });
      }
      if (url === '/apps/lattice/rune-install' && opts.method === 'POST') return makeResp({ ok: true });
      if (url === '/apps/lattice/rune/app_bg.wasm?h=b1') return makeResp(Buffer.from('\0asm'));
      throw new Error('unexpected ' + url);
    },
  });
  const res = await bootMod.runBoot(h.env);
  assert.equal(res, 'booted');
  assert.equal(h.fetches.filter((f) => f.url === '/apps/lattice/rune-install').length, 1);
  assert.equal(h.booted, true);
});

await test('does not double-POST rune-install when background boot install is already busy', async () => {
  let statusCalls = 0;
  const h = makeEnv({
    onFetch(url) {
      if (url === '/apps/lattice/rune-status') {
        statusCalls++;
        if (statusCalls === 1) return makeResp({ pin: '1.0.61', have: null, busy: true, source: true, files: null, error: null });
        return makeResp({ pin: '1.0.61', have: '1.0.61', busy: false, source: true, files: { 'app.js': 'a2', 'app_bg.wasm': 'b2' }, error: null });
      }
      if (url === '/apps/lattice/rune/app_bg.wasm?h=b2') return makeResp(Buffer.from('\0asm'));
      throw new Error('unexpected ' + url);
    },
  });
  const res = await bootMod.runBoot(h.env);
  assert.equal(res, 'booted');
  assert.equal(h.fetches.filter((f) => f.url === '/apps/lattice/rune-install').length, 0);
});

await test('falls back to classic UI when browser lacks JSPI or WebGPU, preserving query params', async () => {
  const noJspi = makeEnv({
    search: '?name=notes%2Fplan',
    env: { WebAssembly: {} },
  });
  assert.equal(await bootMod.runBoot(noJspi.env), 'fallback-cap');
  assert.deepEqual(noJspi.redirects, ['/apps/lattice/app?name=notes%2Fplan']);

  const noAdapter = makeEnv({
    search: '?view=know&key=foo',
    env: { navigator: { gpu: { async requestAdapter() { return null; } } } },
  });
  assert.equal(await bootMod.runBoot(noAdapter.env), 'fallback-cap');
  assert.deepEqual(noAdapter.redirects, ['/apps/lattice/app?view=know&key=foo']);

  const noFallback = makeEnv({
    search: '?fallback=0',
    env: { WebAssembly: {} },
  });
  assert.equal(await bootMod.runBoot(noFallback.env), 'unsupported');
  assert.equal(noFallback.redirects.length, 0);
  assert.match(noFallback.statuses[0].text, /WebAssembly JSPI/);
  assert.equal(noFallback.statuses[0].opts.showClassic, true);
});

await test('honors ?ui=classic, saved latUi preference, and ?ui=rune override', async () => {
  const param = makeEnv({ search: '?ui=classic&name=a' });
  assert.equal(await bootMod.runBoot(param.env), 'classic-param');
  assert.equal(param.storage.getItem('latUi'), 'classic');
  assert.deepEqual(param.redirects, ['/apps/lattice/app?name=a']);

  const pref = makeEnv({ storage: { latUi: 'classic' }, search: '?name=b' });
  assert.equal(await bootMod.runBoot(pref.env), 'classic-pref');
  assert.deepEqual(pref.redirects, ['/apps/lattice/app?name=b']);

  const override = makeEnv({
    storage: { latUi: 'classic' },
    search: '?ui=rune',
    onFetch(url) {
      if (url === '/apps/lattice/rune-status') {
        return makeResp({ pin: '1.0.61', have: '1.0.61', busy: false, source: false, files: { 'app.js': 'x', 'app_bg.wasm': 'y' } });
      }
      if (url === '/apps/lattice/rune/app_bg.wasm?h=y') return makeResp(Buffer.from('\0asm'));
      throw new Error('unexpected ' + url);
    },
  });
  assert.equal(await bootMod.runBoot(override.env), 'booted');
  assert.equal(override.storage.getItem('latUi'), null);
});

await test('falls back cleanly when runtime is not installed and no source is configured', async () => {
  const h = makeEnv({
    search: '?name=welcome',
    onFetch(url) {
      if (url === '/apps/lattice/rune-status') {
        return makeResp({ pin: '1.0.61', have: null, busy: false, source: false, files: null, error: null });
      }
      throw new Error('unexpected ' + url);
    },
  });
  assert.equal(await bootMod.runBoot(h.env), 'fallback-uninstalled');
  assert.deepEqual(h.redirects, ['/apps/lattice/app?name=welcome']);
});

await test('honors uninstall opt-out (off: true) without auto-reinstalling on visit', async () => {
  const fallback = makeEnv({
    search: '?name=welcome',
    onFetch(url) {
      if (url === '/apps/lattice/rune-status') {
        return makeResp({ pin: '1.0.61', have: null, busy: false, source: true, off: true, files: null, error: null });
      }
      throw new Error('unexpected ' + url);
    },
  });
  assert.equal(await bootMod.runBoot(fallback.env), 'fallback-uninstalled');
  assert.deepEqual(fallback.redirects, ['/apps/lattice/app?name=welcome']);
  assert.equal(fallback.fetches.filter((f) => f.url === '/apps/lattice/rune-install').length, 0);

  let statusCalls = 0;
  const explicit = makeEnv({
    search: '?ui=rune',
    onFetch(url, opts) {
      if (url === '/apps/lattice/rune-status') {
        statusCalls++;
        if (statusCalls === 1) return makeResp({ pin: '1.0.61', have: null, busy: false, source: true, off: true, files: null, error: null });
        return makeResp({ pin: '1.0.61', have: '1.0.61', busy: false, source: true, off: false, files: { 'app.js': 'a3', 'app_bg.wasm': 'b3' }, error: null });
      }
      if (url === '/apps/lattice/rune-install' && opts.method === 'POST') return makeResp({ ok: true });
      if (url === '/apps/lattice/rune/app_bg.wasm?h=b3') return makeResp(Buffer.from('\0asm'));
      throw new Error('unexpected ' + url);
    },
  });
  assert.equal(await bootMod.runBoot(explicit.env), 'uninstalled');
  assert.equal(explicit.redirects.length, 0);
  assert.equal(explicit.fetches.filter((f) => f.url === '/apps/lattice/rune-install').length, 0);
  assert.match(explicit.statuses[0].text, /uninstalled/);
  assert.equal(explicit.statuses[0].opts.retryLabel, 'Install');
  assert.equal(typeof explicit.statuses[0].opts.retry, 'function');
  assert.equal(await explicit.statuses[0].opts.retry(), 'booted');
  assert.equal(explicit.fetches.filter((f) => f.url === '/apps/lattice/rune-install').length, 1);
});

await test('redirects to /~/login on 401/403 from rune-status', async () => {
  const h = makeEnv({
    search: '?name=secret',
    onFetch() { return makeResp({ error: 'forbidden' }, { status: 403 }); },
  });
  assert.equal(await bootMod.runBoot(h.env), 'login');
  assert.deepEqual(h.redirects, ['/~/login?redirect=%2Fapps%2Flattice%2Frune%3Fname%3Dsecret']);
});

await test('shows retry and classic link when rune-install reports an error', async () => {
  const h = makeEnv({
    onFetch() {
      return makeResp({ pin: '1.0.61', have: null, busy: false, source: true, files: null, error: 'manifest.json: HTTP 502' });
    },
  });
  assert.equal(await bootMod.runBoot(h.env), 'install-error');
  assert.match(h.statuses[0].text, /manifest\.json: HTTP 502/);
  assert.equal(typeof h.statuses[0].opts.retry, 'function');
  assert.equal(h.statuses[0].opts.showClassic, true);
});

console.log(`rune-web-unit: ${passed} passed, 0 failed`);
