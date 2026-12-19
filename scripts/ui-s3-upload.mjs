#!/usr/bin/env node
// Unit tests for S3 media upload (ui-src/lattice/69z-s3.js and 70-upload.js).
//
// Verifies:
//   1. Pure-JS SHA-256 and HMAC-SHA-256 match node:crypto byte for byte.
//   2. AWS SigV4 presigned PUT URLs (Infinitum /s3 path prefix, Jars /jars
//      with port, bare AWS endpoint, DigitalOcean Spaces carve-out, and
//      publicUrlBase) match an independent node:crypto SigV4 computation.
//   3. %storage JSON parsing (kebab-case and camelCase, nested and flat,
//      independent of `service` mode).
//   4. MIME normalization, randomized S3 object keys, and safe Markdown
//      reference generation (audio, video, image, binary, hostile names).
//   5. End-to-end uploadItems() routing: MP3/video/image/binary go to S3 and
//      create playable Markdown pages with outsideAllow enabled; mixed batches
//      disambiguate name collisions; missing %storage fails clearly without
//      breaking supported text uploads; S3 PUT errors never save broken pages.
//
// Usage:  node scripts/ui-s3-upload.mjs

import { createHash, createHmac } from 'node:crypto';
import { makeCheck, read, cut } from './lib/check.mjs';

const check = makeCheck();

// ── 1. Load 69z-s3.js standalone for pure helper tests ─────────────────────
const s3Mod = new Function(`
${read('ui-src/lattice/69z-s3.js')}
return {
  s3Sha256, s3Hmac, s3Hex, s3UriEnc, s3EncPath,
  s3ParseCreds, s3ParseConfig, s3Ready, s3PrefixEndpoint,
  s3Ext, s3MediaKind, s3MimeOf, s3UploadKey, s3PublicUrl,
  s3PresignPut, s3TimeoutMs, S3_MAX_BYTES, s3FormatBytes, s3RefMarkdown,
};
`)();

console.log('crypto: pure-JS SHA-256 and HMAC-SHA-256 match node:crypto');
for (const sample of ['', 'abc', 'a'.repeat(55), 'a'.repeat(56), 'a'.repeat(63), 'a'.repeat(64), 'a'.repeat(65), 'a'.repeat(130), 'héllo 🌍 mp3']) {
  const got = s3Mod.s3Hex(s3Mod.s3Sha256(sample));
  const want = createHash('sha256').update(sample, 'utf8').digest('hex');
  check.eq(`sha256(${sample.length} chars)`, got, want);
}
for (const [k, d] of [['key', 'data'], ['AWS4wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY', '20261218'], ['k'.repeat(80), 'long-key-payload']]) {
  const got = s3Mod.s3Hex(s3Mod.s3Hmac(k, d));
  const want = createHmac('sha256', Buffer.from(k, 'utf8')).update(d, 'utf8').digest('hex');
  check.eq(`hmac(${k.length}/${d.length})`, got, want);
}

console.log('\nSigV4: presigned PUT matches independent node:crypto signing');
function refSigV4({ endpoint, accessKeyId, secretAccessKey, bucket, region, key, contentType, now }) {
  const ep = (/^https?:\/\//i.test(endpoint) ? endpoint : 'https://' + endpoint).replace(/\/+$/, '');
  const enc = (s) => [...Buffer.from(s, 'utf8')].map((b) => (
    (b >= 0x41 && b <= 0x5a) || (b >= 0x61 && b <= 0x7a) || (b >= 0x30 && b <= 0x39)
    || b === 0x2d || b === 0x5f || b === 0x2e || b === 0x7e
      ? String.fromCharCode(b)
      : '%' + b.toString(16).toUpperCase().padStart(2, '0')
  )).join('');
  const baseUrl = `${ep}/${enc(bucket)}/${key.split('/').map(enc).join('/')}`;
  const u = new URL(baseUrl);
  const pad2 = (n) => String(n).padStart(2, '0');
  const ds = `${now.getUTCFullYear()}${pad2(now.getUTCMonth() + 1)}${pad2(now.getUTCDate())}`;
  const amz = `${ds}T${pad2(now.getUTCHours())}${pad2(now.getUTCMinutes())}${pad2(now.getUTCSeconds())}Z`;
  const isDO = u.host.toLowerCase().includes('digitaloceanspaces.com');
  const hdrs = isDO
    ? { 'cache-control': 'public, max-age=3600', 'content-type': contentType, host: u.host, 'x-amz-acl': 'public-read' }
    : { host: u.host };
  const shNames = Object.keys(hdrs).sort();
  const sh = shNames.join(';');
  const scope = `${ds}/${region}/s3/aws4_request`;
  const q = [
    ['X-Amz-Algorithm', 'AWS4-HMAC-SHA256'],
    ['X-Amz-Credential', `${accessKeyId}/${scope}`],
    ['X-Amz-Date', amz],
    ['X-Amz-Expires', '3600'],
    ['X-Amz-SignedHeaders', sh],
  ].map(([k, v]) => `${enc(k)}=${enc(v)}`).sort().join('&');
  const ch = shNames.map((n) => `${n}:${hdrs[n]}\n`).join('');
  const cr = `PUT\n${u.pathname}\n${q}\n${ch}\n${sh}\nUNSIGNED-PAYLOAD`;
  const sts = `AWS4-HMAC-SHA256\n${amz}\n${scope}\n${createHash('sha256').update(cr).digest('hex')}`;
  const hm = (k, d) => createHmac('sha256', k).update(d).digest();
  const kSig = hm(hm(hm(hm(Buffer.from('AWS4' + secretAccessKey), ds), region), 's3'), 'aws4_request');
  const sig = hm(kSig, sts).toString('hex');
  return `${baseUrl}?${q}&X-Amz-Signature=${sig}`;
}

const FIXED_NOW = new Date('2026-12-18T22:15:30Z');
{
  const creds = { endpoint: 'https://portal.infinitum.systems/s3/', accessKeyId: 'AKIAINF', secretAccessKey: 'sec/ret+key' };
  const cfg = { bucket: 'media', region: 'auto', publicUrlBase: '' };
  const got = s3Mod.s3PresignPut({ creds, cfg, key: 'lattice/deadbeef.mp3', contentType: 'audio/mpeg', now: FIXED_NOW });
  const want = refSigV4({ ...creds, ...cfg, key: 'lattice/deadbeef.mp3', contentType: 'audio/mpeg', now: FIXED_NOW });
  const LITERAL_INF_URL = 'https://portal.infinitum.systems/s3/media/lattice/deadbeef.mp3?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AKIAINF%2F20261218%2Fauto%2Fs3%2Faws4_request&X-Amz-Date=20261218T221530Z&X-Amz-Expires=3600&X-Amz-SignedHeaders=host&X-Amz-Signature=db32d1268eed08fc5bece5d90cc00bb9b6db93e13e07aa6f5ff9708fd4a3d8c0';
  check.eq('Infinitum /s3 path-prefix presigned URL matches independent literal vector', got.url, LITERAL_INF_URL);
  check.eq('Infinitum /s3 path-prefix presigned URL matches', got.url, want);
  check.eq('Infinitum public URL keeps /s3/media prefix', got.publicUrl, 'https://portal.infinitum.systems/s3/media/lattice/deadbeef.mp3');
  check.eq('non-DO headers carry only Content-Type', Object.keys(got.headers).sort().join(','), 'Content-Type');
  check('no Authorization header on presigned PUT', !('Authorization' in got.headers));
}
{
  const creds = { endpoint: 'http://localhost:8095/jars', accessKeyId: '~dys', secretAccessKey: 'jars-secret' };
  const cfg = { bucket: 'default', region: 'us-east-1', publicUrlBase: 'https://cdn.example/files/' };
  const got = s3Mod.s3PresignPut({ creds, cfg, key: 'lattice/0123abcd.mp4', contentType: 'video/mp4', now: FIXED_NOW });
  const want = refSigV4({ ...creds, ...cfg, key: 'lattice/0123abcd.mp4', contentType: 'video/mp4', now: FIXED_NOW });
  check.eq('Jars /jars + non-default port presigned URL matches', got.url, want);
  check.eq('publicUrlBase overrides endpoint/bucket', got.publicUrl, 'https://cdn.example/files/lattice/0123abcd.mp4');
}
{
  const creds = { endpoint: 'nyc3.digitaloceanspaces.com', accessKeyId: 'DOKEY', secretAccessKey: 'DOSEC' };
  const cfg = { bucket: 'my-space', region: 'nyc3', publicUrlBase: '' };
  const got = s3Mod.s3PresignPut({ creds, cfg, key: 'lattice/pic.png', contentType: 'image/png', now: FIXED_NOW });
  const want = refSigV4({ ...creds, ...cfg, key: 'lattice/pic.png', contentType: 'image/png', now: FIXED_NOW });
  check.eq('DigitalOcean Spaces presigned URL matches with extra signed headers', got.url, want);
  check.eq('DO Spaces sets x-amz-acl public-read', got.headers['x-amz-acl'], 'public-read');
  check.eq('DO Spaces sets Cache-Control', got.headers['Cache-Control'], 'public, max-age=3600');
}

console.log('\n%storage parsing and readiness');
{
  const c1 = s3Mod.s3ParseCreds({ 'storage-update': { credentials: { endpoint: 'https://portal.infinitum.systems/s3', 'access-key-id': 'k1', 'secret-access-key': 's1' } } });
  const g1 = s3Mod.s3ParseConfig({ 'storage-update': { configuration: { 'current-bucket': 'media', region: 'auto', 'public-url-base': 'https://cdn.infinitum.systems/m', service: 'presigned-url' } } });
  check('kebab-case nested storage-update is ready even in presigned-url service mode', s3Mod.s3Ready(c1, g1));
  check.eq('publicUrlBase parsed', g1.publicUrlBase, 'https://cdn.infinitum.systems/m');

  const c2 = s3Mod.s3ParseCreds({ credentials: { endpoint: 's3.amazonaws.com', accessKeyId: 'k2', secretAccessKey: 's2' } });
  const g2 = s3Mod.s3ParseConfig({ configuration: { currentBucket: 'bkt', region: '' } });
  check('camelCase config is ready', s3Mod.s3Ready(c2, g2));
  check.eq('blank region defaults to us-east-1', g2.region, 'us-east-1');

  check('missing bucket is not ready', !s3Mod.s3Ready(c2, { bucket: '', region: 'us-east-1' }));
  check('missing secret is not ready', !s3Mod.s3Ready({ endpoint: 'e', accessKeyId: 'k', secretAccessKey: '' }, g2));
}

console.log('\nMIME, upload key privacy, and Markdown reference formatting');
check.eq('mp3 with empty type -> audio/mpeg', s3Mod.s3MimeOf('song.mp3', ''), 'audio/mpeg');
check.eq('mp3 with audio/mp3 -> audio/mpeg', s3Mod.s3MimeOf('song.mp3', 'audio/mp3'), 'audio/mpeg');
check.eq('mp3 with octet-stream -> audio/mpeg', s3Mod.s3MimeOf('song.mp3', 'application/octet-stream'), 'audio/mpeg');
check.eq('mp4 -> video/mp4', s3Mod.s3MimeOf('clip.MP4', ''), 'video/mp4');
check.eq('unknown ext -> octet-stream', s3Mod.s3MimeOf('blob.xyz', ''), 'application/octet-stream');
{
  const k = s3Mod.s3UploadKey('Secret Passport 2026.mp3', 'audio/mpeg');
  check('upload key is randomized under lattice/<32hex>.mp3', /^lattice\/[0-9a-f]{32}\.mp3$/.test(k), k);
  check('upload key does not leak original filename', !k.toLowerCase().includes('passport'), k);
}
{
  const md = s3Mod.s3RefMarkdown({
    filename: 'Podcast Ep 1.mp3',
    url: 'https://portal.infinitum.systems/s3/media/lattice/abcd.mp3',
    contentType: 'audio/mpeg',
    size: 4_500_000,
    mediaKind: 'audio',
  });
  check('audio markdown includes heading', md.includes('# Podcast Ep 1.mp3\n'));
  check('audio markdown includes playable embed', md.includes('![Podcast Ep 1.mp3](https://portal.infinitum.systems/s3/media/lattice/abcd.mp3)'));
  check('audio markdown includes download link and size', md.includes('[Download Podcast Ep 1.mp3](https://portal.infinitum.systems/s3/media/lattice/abcd.mp3) \u00b7 audio/mpeg \u00b7 4.3 MB'));
}
{
  const md = s3Mod.s3RefMarkdown({
    filename: 'archive.zip',
    url: 'https://portal.infinitum.systems/s3/media/lattice/abcd.zip',
    contentType: 'application/zip',
    size: 2048,
    mediaKind: 'file',
  });
  check('generic binary has download link, no image/media embed', !md.includes('![') && md.includes('[Download archive.zip]('));
}
{
  const md = s3Mod.s3RefMarkdown({
    filename: 'Track [01] *live*\n](javascript:alert(1)).mp3',
    url: 'https://portal.infinitum.systems/s3/media/lattice/safe.mp3',
    contentType: 'audio/mpeg',
    size: 100,
    mediaKind: 'audio',
  });
  check('hostile filename brackets neutralized in embed', md.includes('![Track (01) *live* )(javascript:alert(1)).mp3](https://portal.infinitum.systems/s3/media/lattice/safe.mp3)'), md);
  check('hostile filename brackets and emphasis escaped in heading', md.startsWith('# Track (01) \\*live\\* )(javascript:alert(1)).mp3\n'), md);
}
check.eq('timeout floor for small files is 120s', s3Mod.s3TimeoutMs(1024), 120000);
check('timeout scales up for 200 MB file', s3Mod.s3TimeoutMs(200 * 1024 * 1024) > 120000);
check.eq('timeout capped at 3500s', s3Mod.s3TimeoutMs(1024 * 1024 * 1024), 3500000);

// ── 2. End-to-end uploadItems() integration harness ────────────────────────
console.log('\nuploadItems() end-to-end routing (mocked ship + S3)');
function makeHarness(opts = {}) {
  const els = {};
  const mkEl = (id) => ({
    id, hidden: true, textContent: '', value: '', files: [],
    style: { width: '' }, classList: { add() {}, remove() {} },
    onclick: null, onchange: null,
  });
  for (const id of ['uppanel', 'upmsg', 'upfill', 'uperr', 'upfiles', 'updir', 'fpick', 'dpick', 'tree']) {
    els[id] = mkEl(id);
  }
  const batches = [];
  const s3Puts = [];
  const scryCalls = [];
  const allowedOutside = [];
  const nodes = (opts.nodes || []).map((n) => ({ ...n }));
  const pageCache = new Map();
  const confirmCalls = [];

  const fetchMock = async (url, init = {}) => {
    const u = String(url);
    if (u === '/~/scry/storage/credentials.json') {
      scryCalls.push(u);
      if (!opts.storage) return { ok: false, status: 404, json: async () => ({}) };
      return { ok: true, status: 200, json: async () => ({ 'storage-update': { credentials: opts.storage.creds } }) };
    }
    if (u === '/~/scry/storage/configuration.json') {
      scryCalls.push(u);
      if (!opts.storage) return { ok: false, status: 404, json: async () => ({}) };
      return { ok: true, status: 200, json: async () => ({ 'storage-update': { configuration: opts.storage.cfg } }) };
    }
    if ((init.method || 'GET').toUpperCase() === 'PUT') {
      s3Puts.push({ url: u, headers: init.headers || {}, body: init.body });
      if (opts.putFail) {
        const pf = typeof opts.putFail === 'function' ? opts.putFail(u, init) : opts.putFail;
        if (pf === 'network') throw new Error('network down');
        if (pf) return { ok: false, status: pf.status || 500, text: async () => pf.body || '' };
      }
      return { ok: true, status: 200, text: async () => '' };
    }
    return { ok: false, status: 404, text: async () => '' };
  };

  const mutateMock = async (url, init) => {
    const payload = JSON.parse(init.body);
    batches.push({ url, payload });
    if (opts.batchFail) return { ok: false, status: 500, json: async () => ({ error: 'boom' }) };
    return { ok: true, status: 200, json: async () => ({ ok: true }) };
  };

  const code = `
    const $ = (id) => els[id] || null;
    const window = { addEventListener() {} };
    const addEventListener = () => {};
    const document = { body: { append() {} }, createElement() { return {}; } };
    const api = '/apps/lattice';
    let degraded = false, offCount = 0, folderCtx = opts.folderCtx || '';
    const EXT_KIND = { md: 'md', gmi: 'gmi', html: 'html', htm: 'html', txt: 'text', text: 'text', js: 'js', css: 'css', hoon: 'hoon', tex: 'tex', latex: 'tex', fodt: 'fodt', odt: 'fodt', fods: 'fods', ods: 'fods', geojson: 'geojson', scad: 'scad' };
    const extKind = (e) => EXT_KIND[String(e || '').toLowerCase()] || null;
    ${cut('ui-src/lattice/10-shell.js', /const slugSeg = [\s\S]*?\n {2}\};\n/, 'slugSeg')}
    const outsideAllow = (name) => allowedOutside.push(name);
    const addTreeNode = (path, kind) => nodes.push({ page: true, path, kind });
    const snapTree = () => {};
    const renderTree = () => {};
    const bustAll = () => {};
    const mutate = mutateMock;
    const fetch = fetchMock;
    const setTimeout = (fn, ms) => (ms >= 100000 ? 0 : 0);
    const clearTimeout = () => {};
    const confirm = opts.confirm ? (msg) => { confirmCalls.push(msg); return opts.confirm(msg); } : undefined;
    ${read('ui-src/lattice/69z-s3.js')}
    ${read('ui-src/lattice/70-upload.js')}
    return { uploadItems };
  `;
  const { uploadItems } = new Function('els', 'opts', 'nodes', 'pageCache', 'allowedOutside', 'mutateMock', 'fetchMock', 'confirmCalls', code)(
    els, opts, nodes, pageCache, allowedOutside, mutateMock, fetchMock, confirmCalls
  );
  return { uploadItems, els, batches, s3Puts, scryCalls, allowedOutside, nodes, confirmCalls };
}

const INF_STORAGE = {
  creds: { endpoint: 'https://portal.infinitum.systems/s3', accessKeyId: 'AKIA123', secretAccessKey: 'SECRET456' },
  cfg: { currentBucket: 'media', region: 'auto', publicUrlBase: '' },
};
const mkFile = (name, bytes, type = '') => ({
  name,
  type,
  size: typeof bytes === 'string' ? Buffer.byteLength(bytes) : bytes.length,
  text: async () => (typeof bytes === 'string' ? bytes : Buffer.from(bytes).toString('utf8')),
});

// Case 1: Single MP3 upload routes to S3 and creates playable Markdown page
{
  const h = makeHarness({ storage: INF_STORAGE });
  await h.uploadItems([{ file: mkFile('Morning Talk.mp3', new Uint8Array([0xff, 0xfb, 0x90, 0x00])), rel: 'Morning Talk.mp3' }]);
  check.eq('mp3: 1 S3 PUT sent', h.s3Puts.length, 1);
  check('mp3: PUT URL hits Infinitum /s3/media/lattice/*.mp3 with SigV4',
    /^https:\/\/portal\.infinitum\.systems\/s3\/media\/lattice\/[0-9a-f]{32}\.mp3\?.*X-Amz-Signature=[0-9a-f]{64}$/.test(h.s3Puts[0].url),
    h.s3Puts[0].url);
  check.eq('mp3: Content-Type is audio/mpeg', h.s3Puts[0].headers['Content-Type'], 'audio/mpeg');
  check.eq('mp3: 1 page batch saved', h.batches.length, 1);
  const saved = h.batches[0].payload[0];
  check.eq('mp3: page name is slugged stem', saved.name, 'morning-talk');
  check.eq('mp3: page type is md', saved.type, 'md');
  check('mp3: page has playable embed', /^!\[Morning Talk\.mp3\]\(https:\/\/portal\.infinitum\.systems\/s3\/media\/lattice\/[0-9a-f]{32}\.mp3\)$/m.test(saved.body), saved.body);
  check('mp3: page has download link', saved.body.includes('[Download Morning Talk.mp3](https://portal.infinitum.systems/s3/media/lattice/'));
  check('mp3: page allowed for outside media playback', h.allowedOutside.includes('morning-talk'));
  check.eq('mp3: status says uploaded 1 files', h.els.upmsg.textContent, 'uploaded 1 files');
  check('mp3: never says no supported files', !/no supported/i.test(h.els.upmsg.textContent));
}

// Case 2: Mixed batch with text, audio, video, binary, dotfiles, and name collision
{
  const h = makeHarness({ storage: INF_STORAGE, folderCtx: 'inbox' });
  await h.uploadItems([
    { file: mkFile('notes.md', '# Notes\n'), rel: 'v1.0/notes.md' },
    { file: mkFile('notes.mp3', new Uint8Array(10)), rel: 'v1.0/notes.mp3' },
    { file: mkFile('demo.mp4', new Uint8Array(20)), rel: 'v1.0/demo.mp4' },
    { file: mkFile('spec.pdf', new Uint8Array(30)), rel: 'v1.0/spec.pdf' },
    { file: mkFile('README', new Uint8Array(5)), rel: 'v1.0/README' },
    { file: mkFile('.DS_Store', new Uint8Array(4)), rel: 'v1.0/.DS_Store' },
  ]);
  check.eq('mixed: 4 S3 PUTs (mp3, mp4, pdf, README; .DS_Store skipped)', h.s3Puts.length, 4);
  const items = h.batches[0].payload;
  check.eq('mixed: 5 pages saved total', items.length, 5);
  const names = items.map((x) => x.name);
  check('mixed: text page claims v1.0/notes', names.includes('inbox/v1.0/notes'), JSON.stringify(names));
  check('mixed: colliding mp3 disambiguates to v1.0/notes-mp3', names.includes('inbox/v1.0/notes-mp3'), JSON.stringify(names));
  check('mixed: extensionless file under dotted folder keeps full leaf', names.includes('inbox/v1.0/readme'), JSON.stringify(names));
  const pdfPage = items.find((x) => x.name === 'inbox/v1.0/spec');
  check('mixed: pdf is a download link (not ![])', pdfPage && !pdfPage.body.includes('![') && pdfPage.body.includes('[Download spec.pdf]('));
  const mp4Page = items.find((x) => x.name === 'inbox/v1.0/demo');
  check('mixed: mp4 is embedded with ![]', mp4Page && mp4Page.body.includes('![demo.mp4](https://'));
  check.eq('mixed: outsideAllow called for all 4 S3 pages only', h.allowedOutside.length, 4);
}

// Case 3: Pure text upload never scries %storage
{
  const h = makeHarness({ storage: INF_STORAGE });
  await h.uploadItems([{ file: mkFile('plain.md', '# Hi\n'), rel: 'plain.md' }]);
  check.eq('text-only: zero storage scry calls', h.scryCalls.length, 0);
  check.eq('text-only: zero S3 PUTs', h.s3Puts.length, 0);
  check.eq('text-only: 1 page saved', h.batches[0].payload.length, 1);
}

// Case 4: Missing %storage configuration
{
  const h = makeHarness({ storage: null });
  await h.uploadItems([{ file: mkFile('song.mp3', new Uint8Array(4)), rel: 'song.mp3' }]);
  check.eq('no-storage: zero page-save-batch calls', h.batches.length, 0);
  check('no-storage: clear status message', /S3 storage is not configured/i.test(h.els.upmsg.textContent), h.els.upmsg.textContent);
}
{
  const h = makeHarness({ storage: null });
  await h.uploadItems([
    { file: mkFile('ok.md', '# Ok\n'), rel: 'ok.md' },
    { file: mkFile('song.mp3', new Uint8Array(4)), rel: 'song.mp3' },
  ]);
  check.eq('no-storage mixed: text file still saved', h.batches[0].payload.length, 1);
  check.eq('no-storage mixed: status reports skipped count', h.els.upmsg.textContent, 'uploaded 1 files (1 skipped)');
  check('no-storage mixed: uperr explains skipped binary file', /S3 storage is not configured/i.test(h.els.uperr.textContent), h.els.uperr.textContent);
}

// Case 5: S3 PUT failure (quota / 413) reports error and saves no broken page
{
  const h = makeHarness({ storage: INF_STORAGE, putFail: { status: 413, body: 'Storage quota exceeded' } });
  await h.uploadItems([{ file: mkFile('huge.mp3', new Uint8Array(4)), rel: 'huge.mp3' }]);
  check.eq('s3-fail: zero page-save-batch calls', h.batches.length, 0);
  check.eq('s3-fail: reports 1 failure', h.els.upmsg.textContent, 'done with 1 failures');
  check('s3-fail: uperr mentions quota/size limit', /quota|size limit/i.test(h.els.uperr.textContent), h.els.uperr.textContent);
}

// Case 6: Existing page in nodes is NOT overwritten by an S3 media upload
{
  const h = makeHarness({
    storage: INF_STORAGE,
    nodes: [{ page: true, path: 'song', kind: 'md', body: '# Original notes\n' }],
  });
  await h.uploadItems([{ file: mkFile('song.mp3', new Uint8Array(8)), rel: 'song.mp3' }]);
  check.eq('existing-page: S3 page disambiguated to song-mp3', h.batches[0].payload[0].name, 'song-mp3');
  check('existing-page: original song page untouched', h.nodes.find((n) => n.path === 'song').body === '# Original notes\n');
  check('existing-page: outsideAllow set only for new song-mp3, not song',
    h.allowedOutside.length === 1 && h.allowedOutside[0] === 'song-mp3', JSON.stringify(h.allowedOutside));
}

// Case 7: Hidden text page still uploads while hidden binary dotfile is skipped and reported
{
  const h = makeHarness({ storage: INF_STORAGE });
  await h.uploadItems([
    { file: mkFile('.notes.md', '# Hidden note\n'), rel: '.notes.md' },
    { file: mkFile('.DS_Store', new Uint8Array(4)), rel: '.DS_Store' },
  ]);
  check.eq('dotfiles: text .notes.md still saved as notes', h.batches[0].payload[0].name, 'notes');
  check.eq('dotfiles: .DS_Store not uploaded to S3', h.s3Puts.length, 0);
  check('dotfiles: .DS_Store reported in uperr', h.els.uperr.textContent.includes('.DS_Store'), h.els.uperr.textContent);
}

// Case 8: Per-file size cap rejects >500 MB file before calling S3 PUT
{
  const h = makeHarness({ storage: INF_STORAGE });
  await h.uploadItems([{ file: { name: 'giant.mp4', type: 'video/mp4', size: s3Mod.S3_MAX_BYTES + 1 }, rel: 'giant.mp4' }]);
  check.eq('size-cap: zero S3 PUTs', h.s3Puts.length, 0);
  check.eq('size-cap: reports 1 failure', h.els.upmsg.textContent, 'done with 1 failures');
  check('size-cap: uperr explains 500 MB limit', /500 MB/i.test(h.els.uperr.textContent), h.els.uperr.textContent);
}

// Case 9: Bulk S3 upload (>25 files) asks confirmation and respects cancellation
{
  const h = makeHarness({ storage: INF_STORAGE, confirm: () => false });
  const many = Array.from({ length: 26 }, (_, i) => ({ file: mkFile(`t${i}.mp3`, new Uint8Array(4)), rel: `t${i}.mp3` }));
  await h.uploadItems(many);
  check.eq('bulk-cancel: confirm called once', h.confirmCalls.length, 1);
  check.eq('bulk-cancel: zero S3 PUTs after cancel', h.s3Puts.length, 0);
  check.eq('bulk-cancel: status says upload cancelled', h.els.upmsg.textContent, 'upload cancelled');
}

// Case 9b: Folder upload or non-media binary file asks public-link consent
{
  const hFolder = makeHarness({ storage: INF_STORAGE, confirm: () => false });
  await hFolder.uploadItems([
    { file: mkFile('note.md', '# Note\n'), rel: 'notes/note.md' },
    { file: mkFile('taxes.pdf', new Uint8Array(8)), rel: 'notes/taxes.pdf' },
  ], { fromFolder: true });
  check.eq('folder-consent: confirm called once', hFolder.confirmCalls.length, 1);
  check('folder-consent: warns files may be readable by anyone with the link',
    /readable by anyone with the link/i.test(hFolder.confirmCalls[0]), hFolder.confirmCalls[0]);
  check.eq('folder-consent: S3 upload cancelled while text page still saves', hFolder.s3Puts.length, 0);
  check.eq('folder-consent: note.md saved', hFolder.batches[0].payload[0].name, 'notes/note');

  const hNonMedia = makeHarness({ storage: INF_STORAGE, confirm: () => false });
  await hNonMedia.uploadItems([{ file: mkFile('id_rsa', new Uint8Array(8)), rel: 'id_rsa' }]);
  check.eq('nonmedia-consent: confirm called once for single non-media binary', hNonMedia.confirmCalls.length, 1);
  check.eq('nonmedia-consent: zero S3 PUTs when cancelled', hNonMedia.s3Puts.length, 0);

  const hPhoto = makeHarness({ storage: INF_STORAGE, confirm: () => { throw new Error('unexpected confirm'); } });
  await hPhoto.uploadItems([{ file: mkFile('photo.jpg', new Uint8Array(8)), rel: 'photo.jpg' }]);
  check.eq('single-media: photo.jpg uploads without confirm dialog', hPhoto.confirmCalls.length, 0);
  check.eq('single-media: photo.jpg performs 1 S3 PUT', hPhoto.s3Puts.length, 1);
}

// Case 10: Network/CORS failure message mentions CORS; batch failure notes already-uploaded S3 object
{
  const h1 = makeHarness({ storage: INF_STORAGE, putFail: 'network' });
  await h1.uploadItems([{ file: mkFile('net.mp3', new Uint8Array(4)), rel: 'net.mp3' }]);
  check('network-err: mentions network or CORS', /network or CORS/i.test(h1.els.uperr.textContent), h1.els.uperr.textContent);

  const h2 = makeHarness({ storage: INF_STORAGE, batchFail: true });
  await h2.uploadItems([{ file: mkFile('orphan.mp3', new Uint8Array(4)), rel: 'orphan.mp3' }]);
  check.eq('batch-fail: S3 PUT succeeded before batch failed', h2.s3Puts.length, 1);
  check('batch-fail: uperr notes S3 object already uploaded', /S3 object\(s\) already uploaded/i.test(h2.els.uperr.textContent), h2.els.uperr.textContent);
}

check.done();
