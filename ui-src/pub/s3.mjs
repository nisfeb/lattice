// ui-src/pub/s3.mjs: pure-JS S3 SigV4 presigned PUT upload and browser
// audio recording format helpers for /apps/lattice/pub.
// Matches ui-src/lattice/69z-s3.js signing semantics so uploads work across
// Infinitum (/s3), Jars (/jars), DigitalOcean Spaces, R2, MinIO, and AWS S3
// on HTTPS, localhost, plain-HTTP LAN ships, and Node unit tests alike.

const S3_K = new Uint32Array([
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
]);

let _s3Enc = null;
function s3EncodeUtf8(str) {
  if (!_s3Enc && typeof TextEncoder === 'function') _s3Enc = new TextEncoder();
  if (_s3Enc) return _s3Enc.encode(String(str));
  const s = unescape(encodeURIComponent(String(str)));
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}
const s3Bytes = (v) => (v instanceof Uint8Array ? v : s3EncodeUtf8(v));
const s3Hex = (b) => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
const s3Str = (v) => (typeof v === 'string' ? v.trim() : '');

export function s3Sha256(input) {
  const msg = s3Bytes(input);
  const len = msg.length;
  const blocks = Math.ceil((len + 9) / 64);
  const buf = new Uint8Array(blocks * 64);
  buf.set(msg);
  buf[len] = 0x80;
  const dv = new DataView(buf.buffer);
  const hi = Math.floor(len / 0x20000000);
  const lo = (len << 3) >>> 0;
  dv.setUint32(buf.length - 8, hi, false);
  dv.setUint32(buf.length - 4, lo, false);
  let h0 = 0x6a09e667, h1 = 0xbb67ae85, h2 = 0x3c6ef372, h3 = 0xa54ff53a;
  let h4 = 0x510e527f, h5 = 0x9b05688c, h6 = 0x1f83d9ab, h7 = 0x5be0cd19;
  const w = new Uint32Array(64);
  for (let off = 0; off < buf.length; off += 64) {
    for (let i = 0; i < 16; i++) w[i] = dv.getUint32(off + i * 4, false);
    for (let i = 16; i < 64; i++) {
      const s0 = ((w[i - 15] >>> 7) | (w[i - 15] << 25)) ^ ((w[i - 15] >>> 18) | (w[i - 15] << 14)) ^ (w[i - 15] >>> 3);
      const s1 = ((w[i - 2] >>> 17) | (w[i - 2] << 15)) ^ ((w[i - 2] >>> 19) | (w[i - 2] << 13)) ^ (w[i - 2] >>> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
    }
    let a = h0, b = h1, c = h2, d = h3, e = h4, f = h5, g = h6, h = h7;
    for (let i = 0; i < 64; i++) {
      const S1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7));
      const ch = (e & f) ^ (~e & g);
      const t1 = (h + S1 + ch + S3_K[i] + w[i]) >>> 0;
      const S0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10));
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const t2 = (S0 + maj) >>> 0;
      h = g; g = f; f = e; e = (d + t1) >>> 0;
      d = c; c = b; b = a; a = (t1 + t2) >>> 0;
    }
    h0 = (h0 + a) >>> 0; h1 = (h1 + b) >>> 0; h2 = (h2 + c) >>> 0; h3 = (h3 + d) >>> 0;
    h4 = (h4 + e) >>> 0; h5 = (h5 + f) >>> 0; h6 = (h6 + g) >>> 0; h7 = (h7 + h) >>> 0;
  }
  const out = new Uint8Array(32);
  const odv = new DataView(out.buffer);
  odv.setUint32(0, h0, false); odv.setUint32(4, h1, false);
  odv.setUint32(8, h2, false); odv.setUint32(12, h3, false);
  odv.setUint32(16, h4, false); odv.setUint32(20, h5, false);
  odv.setUint32(24, h6, false); odv.setUint32(28, h7, false);
  return out;
}

export function s3Hmac(key, data) {
  let k = s3Bytes(key);
  if (k.length > 64) k = s3Sha256(k);
  const pad = new Uint8Array(64);
  pad.set(k);
  const ipad = new Uint8Array(64), opad = new Uint8Array(64);
  for (let i = 0; i < 64; i++) { ipad[i] = pad[i] ^ 0x36; opad[i] = pad[i] ^ 0x5c; }
  const d = s3Bytes(data);
  const inner = new Uint8Array(64 + d.length);
  inner.set(ipad); inner.set(d, 64);
  const ih = s3Sha256(inner);
  const outer = new Uint8Array(96);
  outer.set(opad); outer.set(ih, 64);
  return s3Sha256(outer);
}

function s3UriEnc(s) {
  const bytes = s3EncodeUtf8(s);
  let out = '';
  for (const c of bytes) {
    if ((c >= 0x41 && c <= 0x5a) || (c >= 0x61 && c <= 0x7a) || (c >= 0x30 && c <= 0x39)
      || c === 0x2d || c === 0x5f || c === 0x2e || c === 0x7e) {
      out += String.fromCharCode(c);
    } else {
      out += '%' + c.toString(16).toUpperCase().padStart(2, '0');
    }
  }
  return out;
}

function s3EncPath(k) {
  return String(k).split('/').map(s3UriEnc).join('/');
}

export function parseS3Creds(body) {
  if (!body || typeof body !== 'object') return null;
  const inner = (body['storage-update'] && body['storage-update'].credentials)
    || body.credentials || body;
  if (!inner || typeof inner !== 'object') return null;
  return {
    endpoint: s3Str(inner.endpoint),
    accessKeyId: s3Str(inner['access-key-id'] || inner.accessKeyId),
    secretAccessKey: s3Str(inner['secret-access-key'] || inner.secretAccessKey),
  };
}

export function parseS3Config(body) {
  if (!body || typeof body !== 'object') return null;
  const inner = (body['storage-update'] && body['storage-update'].configuration)
    || body.configuration || body;
  if (!inner || typeof inner !== 'object') return null;
  return {
    bucket: s3Str(inner['current-bucket'] || inner.currentBucket),
    region: s3Str(inner.region) || 'us-east-1',
    publicUrlBase: s3Str(inner['public-url-base'] || inner.publicUrlBase),
    service: s3Str(inner.service),
  };
}

export function isS3Ready(creds, cfg) {
  return !!(creds && cfg && creds.endpoint && creds.accessKeyId && creds.secretAccessKey && cfg.bucket);
}

function s3PrefixEndpoint(ep) {
  const t = s3Str(ep).replace(/\/+$/, '');
  return /^https?:\/\//i.test(t) ? t : 'https://' + t;
}

// Returns { ok: true, creds, cfg } when %storage is ready, or
// { ok: false, reason: 'unconfigured' | 'auth' | 'network' } on failure.
export async function loadS3Config(fetchFn) {
  const fn = typeof fetchFn === 'function' ? fetchFn : (typeof fetch === 'function' ? fetch : null);
  if (!fn) return { ok: false, reason: 'network' };
  try {
    const [cr, cf] = await Promise.all([
      fn('/~/scry/storage/credentials.json', { credentials: 'same-origin' }),
      fn('/~/scry/storage/configuration.json', { credentials: 'same-origin' }),
    ]);
    if (cr.status === 401 || cr.status === 403 || cf.status === 401 || cf.status === 403) {
      return { ok: false, reason: 'auth' };
    }
    if (!cr.ok || !cf.ok) return { ok: false, reason: 'unconfigured' };
    const creds = parseS3Creds(await cr.json());
    const cfg = parseS3Config(await cf.json());
    if (!isS3Ready(creds, cfg)) return { ok: false, reason: 'unconfigured' };
    return { ok: true, creds, cfg };
  } catch {
    return { ok: false, reason: 'network' };
  }
}

// SVG is intentionally omitted from public S3 image uploads so active script
// documents are never uploaded with public-read to a bucket origin.
const PUB_S3_MIME = {
  mp3: 'audio/mpeg', wav: 'audio/wav', ogg: 'audio/ogg', oga: 'audio/ogg',
  opus: 'audio/opus', flac: 'audio/flac', m4a: 'audio/mp4', aac: 'audio/aac',
  weba: 'audio/webm',
  mp4: 'video/mp4', m4v: 'video/mp4', webm: 'video/webm', ogv: 'video/ogg',
  mov: 'video/quicktime',
  png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif',
  webp: 'image/webp', avif: 'image/avif', bmp: 'image/bmp',
};

const PUB_S3_AUDIO_EXT = new Set(['mp3', 'wav', 'ogg', 'oga', 'opus', 'flac', 'm4a', 'aac', 'weba']);
const PUB_S3_VIDEO_EXT = new Set(['mp4', 'm4v', 'webm', 'ogv', 'mov']);
const PUB_S3_IMAGE_EXT = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'avif', 'bmp']);

export function pubS3Ext(name) {
  const s = String(name || '');
  const leaf = s.slice(s.lastIndexOf('/') + 1);
  const dot = leaf.lastIndexOf('.');
  return dot > 0 ? leaf.slice(dot + 1).toLowerCase() : '';
}

export function pubS3MediaKind(ext, mime = '') {
  const e = String(ext || '').toLowerCase();
  if (PUB_S3_AUDIO_EXT.has(e)) return 'audio';
  if (PUB_S3_VIDEO_EXT.has(e)) return 'video';
  if (PUB_S3_IMAGE_EXT.has(e)) return 'image';
  const m = String(mime || '').split(';')[0].trim().toLowerCase();
  if (m === 'image/svg+xml') return 'file';
  if (m.startsWith('audio/')) return 'audio';
  if (m.startsWith('video/')) return 'video';
  if (m.startsWith('image/')) return 'image';
  return 'file';
}

export function pubS3MimeOf(filename, fileType) {
  let t = String(fileType || '').split(';')[0].trim().toLowerCase();
  if (t === 'audio/mp3') t = 'audio/mpeg';
  if (t && t !== 'application/octet-stream') return t;
  return PUB_S3_MIME[pubS3Ext(filename)] || 'application/octet-stream';
}

export function buildS3UploadKey(filename, mime, randomBytesFn) {
  const ok = (x) => (/^[a-z0-9]{1,8}$/.test(x) ? x : '');
  const baseMime = String(mime || '').split(';')[0].trim().toLowerCase();
  let ext = ok(pubS3Ext(filename));
  if (!ext) {
    if (baseMime === 'audio/mp4') ext = 'm4a';
    else if (baseMime === 'audio/webm') ext = 'weba';
    else if (baseMime === 'audio/ogg') ext = 'ogg';
    else if (baseMime === 'audio/mpeg') ext = 'mp3';
    else if (baseMime === 'audio/wav') ext = 'wav';
    else {
      const sub = baseMime.split('/')[1] || '';
      ext = ok(sub);
    }
  }
  const rnd = new Uint8Array(16);
  if (typeof randomBytesFn === 'function') {
    randomBytesFn(rnd);
  } else if (typeof crypto !== 'undefined' && crypto.getRandomValues) {
    crypto.getRandomValues(rnd);
  } else {
    throw new Error('Secure random generator unavailable for S3 upload key');
  }
  const id = s3Hex(rnd);
  return 'lattice/' + (ext ? id + '.' + ext : id);
}

export function presignS3Put({ creds, cfg, key, contentType, now }) {
  const endpoint = s3PrefixEndpoint(creds.endpoint);
  const baseUrl = endpoint + '/' + s3UriEnc(cfg.bucket) + '/' + s3EncPath(key);
  const parsed = new URL(baseUrl);
  const host = parsed.host;
  const canonicalUri = parsed.pathname;
  const d = now || new Date();
  const pad2 = (n) => String(n).padStart(2, '0');
  const dateStamp = '' + d.getUTCFullYear() + pad2(d.getUTCMonth() + 1) + pad2(d.getUTCDate());
  const amzDate = dateStamp + 'T' + pad2(d.getUTCHours()) + pad2(d.getUTCMinutes()) + pad2(d.getUTCSeconds()) + 'Z';
  const region = cfg.region || 'us-east-1';
  const isDO = host.toLowerCase().includes('digitaloceanspaces.com');
  const extra = isDO ? {
    'cache-control': 'public, max-age=3600',
    'content-type': contentType,
    'x-amz-acl': 'public-read',
  } : {};
  const signedNames = ['host', ...Object.keys(extra)].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  const signedHeaders = signedNames.join(';');
  const scope = dateStamp + '/' + region + '/s3/aws4_request';
  const credential = creds.accessKeyId + '/' + scope;
  const qEntries = [
    ['X-Amz-Algorithm', 'AWS4-HMAC-SHA256'],
    ['X-Amz-Credential', credential],
    ['X-Amz-Date', amzDate],
    ['X-Amz-Expires', '3600'],
    ['X-Amz-SignedHeaders', signedHeaders],
  ].map(([k, v]) => [s3UriEnc(k), s3UriEnc(v)])
    .sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
  const canonicalQuery = qEntries.map(([k, v]) => k + '=' + v).join('&');
  const canonicalHeaders = signedNames.map((n) => n + ':' + (n === 'host' ? host : extra[n]).trim() + '\n').join('');
  const canonicalRequest = 'PUT\n' + canonicalUri + '\n' + canonicalQuery + '\n'
    + canonicalHeaders + '\n' + signedHeaders + '\nUNSIGNED-PAYLOAD';
  const stringToSign = 'AWS4-HMAC-SHA256\n' + amzDate + '\n' + scope + '\n' + s3Hex(s3Sha256(canonicalRequest));
  const kDate = s3Hmac('AWS4' + creds.secretAccessKey, dateStamp);
  const kRegion = s3Hmac(kDate, region);
  const kService = s3Hmac(kRegion, 's3');
  const kSigning = s3Hmac(kService, 'aws4_request');
  const sig = s3Hex(s3Hmac(kSigning, stringToSign));
  const headers = { 'Content-Type': contentType };
  if (isDO) {
    headers['Cache-Control'] = extra['cache-control'];
    headers['x-amz-acl'] = extra['x-amz-acl'];
  }
  const base = s3Str(cfg.publicUrlBase).replace(/\/+$/, '');
  const enc = s3EncPath(key);
  const publicUrl = base ? base + '/' + enc : endpoint + '/' + s3UriEnc(cfg.bucket) + '/' + enc;
  return {
    url: baseUrl + '?' + canonicalQuery + '&X-Amz-Signature=' + sig,
    headers,
    publicUrl,
  };
}

export const PUB_S3_MAX_BYTES = 500 * 1024 * 1024;

export function pubS3TimeoutMs(size) {
  const n = typeof size === 'number' && Number.isFinite(size) && size > 0 ? size : 0;
  // Budget ~25 KiB/s with a 4-hour ceiling so slow uplinks can upload large podcast episodes.
  return Math.min(14400000, Math.max(120000, Math.ceil(n / 25600) * 1000));
}

export async function uploadBlobToS3(blob, filename, s3cfg, opts = {}) {
  const fetchFn = typeof opts.fetchFn === 'function' ? opts.fetchFn : (typeof fetch === 'function' ? fetch : null);
  if (!fetchFn) throw new Error('Network fetch is unavailable in this environment.');
  if (!s3cfg || !isS3Ready(s3cfg.creds, s3cfg.cfg)) {
    throw new Error('S3 storage is not configured on this ship (%storage).');
  }
  const endpoint = s3PrefixEndpoint(s3cfg.creds.endpoint);
  const pageProto = opts.pageProtocol || (typeof location !== 'undefined' && location.protocol) || '';
  if (pageProto === 'https:' && /^http:\/\//i.test(endpoint)) {
    throw new Error('S3 endpoint uses plain HTTP while this page is HTTPS (blocked by browser mixed-content rules).');
  }
  const size = blob && typeof blob.size === 'number' ? blob.size : null;
  if (size !== null && size > PUB_S3_MAX_BYTES) {
    throw new Error('File exceeds the 500 MB upload limit.');
  }
  const contentType = pubS3MimeOf(filename, opts.contentType || (blob && blob.type));
  const key = buildS3UploadKey(filename, contentType, opts.randomBytesFn);
  const req = presignS3Put({ creds: s3cfg.creds, cfg: s3cfg.cfg, key, contentType, now: opts.now });
  const ctl = typeof AbortController !== 'undefined' ? new AbortController() : null;
  let timedOut = false;
  const onExternalAbort = () => { if (ctl) ctl.abort(); };
  if (opts.signal && ctl) {
    if (opts.signal.aborted) {
      const err = new Error('Upload cancelled.');
      err.name = 'AbortError';
      throw err;
    }
    opts.signal.addEventListener('abort', onExternalAbort, { once: true });
  }
  const timer = ctl ? setTimeout(() => { timedOut = true; ctl.abort(); }, pubS3TimeoutMs(size)) : 0;
  let r;
  try {
    r = await fetchFn(req.url, {
      method: 'PUT',
      headers: req.headers,
      body: blob,
      signal: ctl ? ctl.signal : undefined,
    });
  } catch (e) {
    if (e && e.name === 'AbortError') {
      if (opts.signal && opts.signal.aborted && !timedOut) {
        const err = new Error('Upload cancelled.');
        err.name = 'AbortError';
        throw err;
      }
      throw new Error('S3 upload timed out.');
    }
    throw new Error('S3 upload failed (network or CORS).');
  } finally {
    if (timer) clearTimeout(timer);
    if (opts.signal && ctl) opts.signal.removeEventListener('abort', onExternalAbort);
  }
  if (!r.ok) {
    let detail = '';
    try { detail = (await r.text()).trim().slice(0, 160); } catch {}
    if (r.status === 413 || /quota|limit|too large/i.test(detail)) {
      throw new Error('S3 storage quota or size limit exceeded (HTTP ' + r.status + ').');
    }
    if (r.status === 401 || r.status === 403) {
      const hint = /RequestTimeTooSkewed/i.test(detail)
        ? ' (check your device clock)'
        : /SignatureDoesNotMatch/i.test(detail)
        ? ' (check S3 credentials or CORS)'
        : ' (check S3 credentials, clock skew, or bucket CORS)';
      throw new Error('S3 storage rejected the upload (HTTP ' + r.status + ')' + hint + '.');
    }
    throw new Error('S3 upload failed (HTTP ' + r.status + ').');
  }
  const ext = pubS3Ext(key);
  return {
    url: req.publicUrl,
    key,
    ext,
    contentType,
    size,
    mediaKind: pubS3MediaKind(ext, contentType),
  };
}

// Browser audio recording format selection. Always picks audio extensions
// recognized by both ui-src/pub/core.mjs and code/lib/lattice-md.hoon
// (.m4a, .weba, .ogg), never .webm which Markdown classifies as video.
const RECORDING_CANDIDATES = [
  { mimeType: 'audio/mp4;codecs=mp4a.40.2', contentType: 'audio/mp4', ext: 'm4a', label: 'M4A (AAC)' },
  { mimeType: 'audio/mp4', contentType: 'audio/mp4', ext: 'm4a', label: 'M4A' },
  { mimeType: 'audio/webm;codecs=opus', contentType: 'audio/webm', ext: 'weba', label: 'WebM Audio (Opus)' },
  { mimeType: 'audio/ogg;codecs=opus', contentType: 'audio/ogg', ext: 'ogg', label: 'OGG (Opus)' },
  { mimeType: 'audio/webm', contentType: 'audio/webm', ext: 'weba', label: 'WebM Audio' },
  { mimeType: 'audio/ogg', contentType: 'audio/ogg', ext: 'ogg', label: 'OGG Audio' },
];

export function chooseRecordingFormat(MediaRecorderCtor) {
  if (MediaRecorderCtor && typeof MediaRecorderCtor.isTypeSupported === 'function') {
    for (const c of RECORDING_CANDIDATES) {
      try {
        if (MediaRecorderCtor.isTypeSupported(c.mimeType)) return { ...c };
      } catch {}
    }
  }
  return { mimeType: '', contentType: 'audio/webm', ext: 'weba', label: 'Audio' };
}

// Derive matching audio extension and clean contentType from the actual
// MediaRecorder.mimeType after instantiation (handles browser fallbacks such as
// Safari defaulting to audio/mp4 even when no mimeType option was accepted).
export function formatFromMime(actualMime, fallback) {
  const raw = String(actualMime || '').trim().toLowerCase();
  const base = raw.split(';')[0].trim();
  if (base) {
    const exact = RECORDING_CANDIDATES.find((c) => c.mimeType === raw);
    if (exact) return { ...exact };
    if (base === 'audio/mp4' || base === 'video/mp4') {
      return { mimeType: actualMime, contentType: 'audio/mp4', ext: 'm4a', label: 'M4A' };
    }
    if (base === 'audio/ogg' || base === 'application/ogg') {
      return { mimeType: actualMime, contentType: 'audio/ogg', ext: 'ogg', label: 'OGG Audio' };
    }
    if (base === 'audio/webm' || base === 'video/webm') {
      return { mimeType: actualMime, contentType: 'audio/webm', ext: 'weba', label: 'WebM Audio' };
    }
    if (base === 'audio/wav' || base === 'audio/wave' || base === 'audio/x-wav') {
      return { mimeType: actualMime, contentType: 'audio/wav', ext: 'wav', label: 'WAV Audio' };
    }
    if (base === 'audio/mpeg' || base === 'audio/mp3') {
      return { mimeType: actualMime, contentType: 'audio/mpeg', ext: 'mp3', label: 'MP3 Audio' };
    }
  }
  return fallback ? { ...fallback } : { mimeType: '', contentType: 'audio/webm', ext: 'weba', label: 'Audio' };
}

export function formatDuration(totalSeconds) {
  const sec = Math.max(0, Math.floor(Number(totalSeconds) || 0));
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  const pad = (n) => String(n).padStart(2, '0');
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

export function formatFileSize(n) {
  if (typeof n !== 'number' || !Number.isFinite(n) || n < 0) return '';
  if (n < 1024) return n + ' B';
  if (n < 1024 * 1024) return (n / 1024).toFixed(1).replace(/\.0$/, '') + ' KB';
  if (n < 1024 * 1024 * 1024) return (n / (1024 * 1024)).toFixed(1).replace(/\.0$/, '') + ' MB';
  return (n / (1024 * 1024 * 1024)).toFixed(2).replace(/\.?0+$/, '') + ' GB';
}

export function recordingFilename(title, ext = 'weba') {
  const stem = String(title || '')
    .toLowerCase()
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 48) || 'podcast-episode';
  const cleanExt = /^[a-z0-9]{1,6}$/.test(String(ext || '').toLowerCase())
    ? String(ext).toLowerCase()
    : 'weba';
  return `${stem}.${cleanExt}`;
}
