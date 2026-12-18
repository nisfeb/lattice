  // ── S3 media upload (%storage credentials + AWS SigV4 presigned PUT) ───
  //  Unsupported upload types (audio, video, images, binaries) go to the
  //  ship's configured S3 bucket (scried from %storage, e.g. Infinitum's
  //  preconfigured 5 GB bucket) and land in lattice as a clean Markdown page
  //  with a playable/embeddable reference and download link.
  //
  //  Pure-JS SHA-256 + HMAC-SHA-256 signs only the small SigV4 metadata
  //  strings (<1 KB; body uses UNSIGNED-PAYLOAD), so signing works on HTTPS,
  //  localhost, plain-HTTP LAN ships, WebViews, and Node unit tests alike.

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
  const S3_ENC = new TextEncoder();
  const s3Bytes = (v) => (v instanceof Uint8Array ? v : S3_ENC.encode(String(v)));
  const s3Hex = (b) => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');

  function s3Sha256(input) {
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

  function s3Hmac(key, data) {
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

  //  AWS SigV4 RFC 3986 percent-encoding (ASCII unreserved set only)
  const s3UriEnc = (s) => {
    const bytes = S3_ENC.encode(String(s));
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
  };
  const s3EncPath = (k) => String(k).split('/').map(s3UriEnc).join('/');

  const s3Str = (v) => (typeof v === 'string' ? v.trim() : '');

  function s3ParseCreds(body) {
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

  function s3ParseConfig(body) {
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

  //  Ready whenever %storage holds endpoint, key, secret, and bucket —
  //  independent of `service` (matches Talon's storageS3Ready).
  const s3Ready = (creds, cfg) => !!(creds && cfg
    && creds.endpoint && creds.accessKeyId && creds.secretAccessKey && cfg.bucket);

  const s3PrefixEndpoint = (ep) => {
    const t = s3Str(ep).replace(/\/+$/, '');
    return /^https?:\/\//i.test(t) ? t : 'https://' + t;
  };

  async function s3LoadConfig() {
    try {
      const [cr, cf] = await Promise.all([
        fetch('/~/scry/storage/credentials.json'),
        fetch('/~/scry/storage/configuration.json'),
      ]);
      if (!cr.ok || !cf.ok) return null;
      const creds = s3ParseCreds(await cr.json());
      const cfg = s3ParseConfig(await cf.json());
      return s3Ready(creds, cfg) ? { creds, cfg } : null;
    } catch { return null; }
  }

  const S3_MIME = {
    mp3: 'audio/mpeg', wav: 'audio/wav', ogg: 'audio/ogg', oga: 'audio/ogg',
    opus: 'audio/opus', flac: 'audio/flac', m4a: 'audio/mp4', aac: 'audio/aac',
    weba: 'audio/webm',
    mp4: 'video/mp4', m4v: 'video/mp4', webm: 'video/webm', ogv: 'video/ogg',
    mov: 'video/quicktime', mkv: 'video/x-matroska',
    png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif',
    webp: 'image/webp', avif: 'image/avif', bmp: 'image/bmp', ico: 'image/x-icon',
    svg: 'image/svg+xml',
    pdf: 'application/pdf', zip: 'application/zip', gz: 'application/gzip',
    tar: 'application/x-tar', json: 'application/json', xml: 'application/xml',
  };
  const S3_AUDIO_EXT = new Set(['mp3', 'wav', 'ogg', 'oga', 'opus', 'flac', 'm4a', 'aac', 'weba']);
  const S3_VIDEO_EXT = new Set(['mp4', 'm4v', 'webm', 'ogv', 'mov']);
  const S3_IMAGE_EXT = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'avif', 'bmp', 'ico', 'svg']);

  function s3Ext(rel) {
    const s = String(rel || '');
    const leaf = s.slice(s.lastIndexOf('/') + 1);
    const dot = leaf.lastIndexOf('.');
    return dot > 0 ? leaf.slice(dot + 1).toLowerCase() : '';
  }

  function s3MediaKind(ext) {
    const e = String(ext || '').toLowerCase();
    if (S3_AUDIO_EXT.has(e)) return 'audio';
    if (S3_VIDEO_EXT.has(e)) return 'video';
    if (S3_IMAGE_EXT.has(e)) return 'image';
    return 'file';
  }

  function s3MimeOf(rel, fileType) {
    let t = String(fileType || '').split(';')[0].trim().toLowerCase();
    if (t === 'audio/mp3') t = 'audio/mpeg';
    if (t && t !== 'application/octet-stream') return t;
    return S3_MIME[s3Ext(rel)] || 'application/octet-stream';
  }

  function s3UploadKey(rel, mime) {
    const ok = (x) => /^[a-z0-9]{1,8}$/.test(x) ? x : '';
    const sub = String(mime || '').split('/')[1] || '';
    const ext = ok(s3Ext(rel)) || ok(sub.split(';')[0].trim().toLowerCase());
    if (typeof crypto === 'undefined' || !crypto.getRandomValues) {
      throw new Error('secure random generator unavailable for S3 upload key');
    }
    const rnd = new Uint8Array(16);
    crypto.getRandomValues(rnd);
    const id = s3Hex(rnd);
    return 'lattice/' + (ext ? id + '.' + ext : id);
  }

  function s3PublicUrl(cfg, endpoint, key) {
    const enc = s3EncPath(key);
    const base = s3Str(cfg.publicUrlBase).replace(/\/+$/, '');
    return base ? base + '/' + enc : endpoint + '/' + s3UriEnc(cfg.bucket) + '/' + enc;
  }

  //  Builds an AWS SigV4 presigned PUT request matching Talon's S3Uploader.kt
  //  and Tlon's storageApi.ts. Auth lives in query params (no Authorization
  //  header), with UNSIGNED-PAYLOAD and DO Spaces' extra-header carve-out.
  function s3PresignPut({ creds, cfg, key, contentType, now }) {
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
    return {
      url: baseUrl + '?' + canonicalQuery + '&X-Amz-Signature=' + sig,
      headers,
      publicUrl: s3PublicUrl(cfg, endpoint, key),
    };
  }

  //  Per-file upload cap (500 MiB) and adaptive timeout scaled by size
  //  (floor 120 s, 100 KB/s budget, capped at 3500 s inside the 3600 s expiry).
  const S3_MAX_BYTES = 500 * 1024 * 1024;
  function s3TimeoutMs(size) {
    const n = typeof size === 'number' && Number.isFinite(size) && size > 0 ? size : 0;
    return Math.min(3500000, Math.max(120000, Math.ceil(n / 102400) * 1000));
  }

  async function s3PutFile(file, rel, s3cfg) {
    const size = file && typeof file.size === 'number' ? file.size : null;
    if (size !== null && size > S3_MAX_BYTES) {
      throw new Error('file exceeds 500 MB upload limit');
    }
    const contentType = s3MimeOf(rel, file && file.type);
    const key = s3UploadKey(rel, contentType);
    const req = s3PresignPut({ creds: s3cfg.creds, cfg: s3cfg.cfg, key, contentType });
    const ctl = typeof AbortController !== 'undefined' ? new AbortController() : null;
    const timer = ctl ? setTimeout(() => ctl.abort(), s3TimeoutMs(size)) : 0;
    let r;
    try {
      r = await fetch(req.url, {
        method: 'PUT',
        headers: req.headers,
        body: file,
        signal: ctl ? ctl.signal : undefined,
      });
    } catch (e) {
      if (e && e.name === 'AbortError') throw new Error('S3 upload timed out');
      throw new Error('S3 upload failed (network or CORS)');
    } finally {
      if (timer) clearTimeout(timer);
    }
    if (!r.ok) {
      let detail = '';
      try { detail = (await r.text()).trim().slice(0, 160); } catch {}
      if (r.status === 413 || /quota|limit|too large/i.test(detail)) {
        throw new Error('S3 storage quota or size limit exceeded (HTTP ' + r.status + ')');
      }
      if (r.status === 401 || r.status === 403) {
        throw new Error('S3 storage rejected the upload (HTTP ' + r.status + ')');
      }
      throw new Error('S3 upload failed (HTTP ' + r.status + ')');
    }
    return {
      url: req.publicUrl,
      contentType,
      size,
      mediaKind: s3MediaKind(s3Ext(rel)),
    };
  }

  function s3FormatBytes(n) {
    if (typeof n !== 'number' || !Number.isFinite(n) || n < 0) return '';
    if (n < 1024) return n + ' B';
    if (n < 1024 * 1024) return (n / 1024).toFixed(1).replace(/\.0$/, '') + ' KB';
    if (n < 1024 * 1024 * 1024) return (n / (1024 * 1024)).toFixed(1).replace(/\.0$/, '') + ' MB';
    return (n / (1024 * 1024 * 1024)).toFixed(2).replace(/\.?0+$/, '') + ' GB';
  }

  //  Creates a clean, safe Markdown page referencing an S3-uploaded asset.
  //  Audio, video, and images use `![label](url)` so both lattice-md.hoon and
  //  59-md.js render native <audio>/<video>/<img> embeds; all files include a
  //  direct download link and metadata line.
  function s3RefMarkdown({ filename, url, contentType, size, mediaKind }) {
    const cleanName = String(filename || 'file').replace(/[\r\n]+/g, ' ').trim() || 'file';
    const safeLabel = cleanName.replace(/\[/g, '(').replace(/\]/g, ')').replace(/\\/g, '/');
    const safeHeading = safeLabel.replace(/([*_`])/g, '\\$1');
    const safeUrl = String(url || '').trim().replace(/[()<>'"\s]/g, (ch) =>
      '%' + ch.charCodeAt(0).toString(16).toUpperCase().padStart(2, '0'));
    if (!/^https?:\/\//i.test(safeUrl)) throw new Error('invalid S3 public URL');
    const meta = [contentType, s3FormatBytes(size)].filter(Boolean).join(' \u00b7 ');
    const lines = ['# ' + safeHeading, ''];
    if (mediaKind === 'audio' || mediaKind === 'video' || mediaKind === 'image') {
      lines.push('![' + safeLabel + '](' + safeUrl + ')', '');
      lines.push('[Download ' + safeLabel + '](' + safeUrl + ')' + (meta ? ' \u00b7 ' + meta : ''));
    } else {
      lines.push('[Download ' + safeLabel + '](' + safeUrl + ')');
      if (meta) lines.push('', '*' + meta + '*');
    }
    return lines.join('\n') + '\n';
  }
