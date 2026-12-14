#!/usr/bin/env node
// build-rune-web.mjs: pack the Rune Wasm32 browser build for ship serving
// (/apps/lattice/rune/<file>) and verify pinned constants in app.hoon.
//
// Usage:
//   node scripts/build-rune-web.mjs --pack OUT_DIR [--web rune-ui/target/web] [--version X.Y.Z]
//   node scripts/build-rune-web.mjs --check-pin
//   node scripts/build-rune-web.mjs --verify [URL]
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { PIN } from './lib/rune-web-pin.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const SAFE_NAME = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;

export function sha256Hex(buf) {
  return createHash('sha256').update(buf).digest('hex');
}

export function isSafeAssetName(name) {
  return SAFE_NAME.test(name) && !name.includes('..');
}

function walkJs(dir, baseDir) {
  if (!existsSync(dir)) return [];
  const out = [];
  for (const entry of readdirSync(dir).sort()) {
    const full = join(dir, entry);
    const st = statSync(full);
    if (st.isDirectory()) {
      out.push(...walkJs(full, baseDir));
    } else if (entry.endsWith('.js')) {
      out.push(relative(baseDir, full).split(sep).join('/'));
    }
  }
  return out;
}

export function snippetFlatName(relFromSnippets) {
  const parts = relFromSnippets.split('/');
  const crate = parts.length > 1 ? parts[0].replace(/-[0-9a-f]{16}$/, '') : '';
  const fileStem = parts[parts.length - 1].replace(/\.js$/, '');
  const stem = [crate, fileStem].filter(Boolean).join('-');
  const flat = 's-' + stem.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '') + '.js';
  if (!isSafeAssetName(flat)) throw new Error(`unsafe flattened snippet name: ${flat}`);
  return flat;
}

function escapeRegExp(s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

export function cargoVersion(root = ROOT) {
  const cargo = readFileSync(join(root, 'rune-ui', 'Cargo.toml'), 'utf8');
  const m = cargo.match(/^version\s*=\s*"([^"]+)"/m);
  if (!m) throw new Error('could not read version from rune-ui/Cargo.toml');
  return m[1];
}

export function packRuneWeb(webDir, outDir, version) {
  const appPath = join(webDir, 'app.js');
  const wasmPath = join(webDir, 'app_bg.wasm');
  if (!existsSync(appPath)) throw new Error(`missing ${appPath}`);
  if (!existsSync(wasmPath)) throw new Error(`missing ${wasmPath}`);

  mkdirSync(outDir, { recursive: true });
  let appJs = readFileSync(appPath, 'utf8');
  const files = [];

  const snippetsDir = join(webDir, 'snippets');
  const seenNames = new Set();
  for (const relFromSnippets of walkJs(snippetsDir, snippetsDir)) {
    const flat = snippetFlatName(relFromSnippets);
    if (seenNames.has(flat)) throw new Error(`duplicate flattened snippet name: ${flat}`);
    seenNames.add(flat);

    const relImport = `./snippets/${relFromSnippets}`;
    const snippetText = readFileSync(join(snippetsDir, relFromSnippets), 'utf8');
    if (/^\s*import\s.*from\s+['"]\./m.test(snippetText)) {
      throw new Error(`snippet imports a relative file: ${relImport}`);
    }
    const buf = Buffer.from(snippetText, 'utf8');
    const sha = sha256Hex(buf);
    writeFileSync(join(outDir, flat), buf);
    files.push({
      name: flat,
      file: flat,
      sha256: sha,
      size: buf.length,
      type: 'application/javascript',
      encoding: null,
    });

    const re = new RegExp(`(\\bfrom\\s*)(['"])${escapeRegExp(relImport)}\\2`, 'g');
    appJs = appJs.replace(re, (_, pre, q) => `${pre}${q}./${flat}?h=${sha}${q}`);
  }

  if (/\bfrom\s*['"]\.\/snippets\//.test(appJs)) {
    throw new Error('unresolved ./snippets/ import remained in app.js');
  }

  const appBuf = Buffer.from(appJs, 'utf8');
  writeFileSync(join(outDir, 'app.js'), appBuf);
  files.push({
    name: 'app.js',
    file: 'app.js',
    sha256: sha256Hex(appBuf),
    size: appBuf.length,
    type: 'application/javascript',
    encoding: null,
  });

  const wasmGz = gzipSync(readFileSync(wasmPath), { level: 9, mtime: 0 });
  writeFileSync(join(outDir, 'app_bg.wasm.gz'), wasmGz);
  files.push({
    name: 'app_bg.wasm',
    file: 'app_bg.wasm.gz',
    sha256: sha256Hex(wasmGz),
    size: wasmGz.length,
    type: 'application/wasm',
    encoding: 'gzip',
  });

  for (const entry of readdirSync(webDir).sort()) {
    if (!entry.endsWith('.ttf')) continue;
    if (!isSafeAssetName(entry)) throw new Error(`unsafe font filename: ${entry}`);
    const gzName = `${entry}.gz`;
    const gzBuf = gzipSync(readFileSync(join(webDir, entry)), { level: 9, mtime: 0 });
    writeFileSync(join(outDir, gzName), gzBuf);
    files.push({
      name: entry,
      file: gzName,
      sha256: sha256Hex(gzBuf),
      size: gzBuf.length,
      type: 'font/ttf',
      encoding: 'gzip',
    });
  }

  const manifest = { version: version || cargoVersion(), files };
  writeFileSync(join(outDir, 'manifest.json'), JSON.stringify(manifest, null, 2) + '\n');
  return manifest;
}

const ALLOWED_TYPES = new Set(['application/wasm', 'application/javascript', 'font/ttf']);
const SHA256_RE = /^[0-9a-f]{64}$/;

export function parseHoonRunePin(appHoon) {
  const verMatch = appHoon.match(/^\+\+\s+rune-ver\s+\^-\(@t\s+'([^']*)'\)/m);
  const urlMatch = appHoon.match(/^\+\+\s+rune-url\s+\^-\(@t\s+'([^']*)'\)/m);
  const filesBlock = appHoon.match(/^\+\+\s+rune-files\b([\s\S]*?)^\+\+\s+/m);
  const files = [];
  if (filesBlock) {
    const rowRe = /:\*\s+%'([^']+)'\s+%'([^']+)'\s+'([0-9a-f]{64})'\s+([0-9.]+)\s+'([^']+)'\s+(~|`'([^']+)')\s*==/g;
    for (const m of filesBlock[1].matchAll(rowRe)) {
      files.push({
        name: m[1],
        file: m[2],
        sha256: m[3],
        size: Number(m[4].replace(/\./g, '')),
        type: m[5],
        encoding: m[6] === '~' ? null : m[7],
      });
    }
  }
  return {
    version: verMatch ? verMatch[1] : null,
    url: urlMatch ? urlMatch[1] : null,
    hasFilesArm: Boolean(filesBlock),
    files,
  };
}

export function checkPin(root = ROOT, pin = PIN) {
  const errors = [];
  const cargoVer = cargoVersion(root);
  if (pin.version !== cargoVer) {
    errors.push(`rune-web-pin.mjs version ${pin.version} != rune-ui/Cargo.toml ${cargoVer}`);
  }
  if (!pin.url || typeof pin.url !== 'string') {
    errors.push('rune-web-pin.mjs PIN.url is empty: a real hosted bundle URL must be configured for release');
  } else {
    if (!/^https:\/\/.+\/$/.test(pin.url)) {
      errors.push(`rune-web-pin.mjs PIN.url (${pin.url}) must be an https:// URL ending with '/'`);
    }
    if (pin.url.includes('/releases/download/')) {
      errors.push(`rune-web-pin.mjs PIN.url (${pin.url}) uses GitHub release redirects, which a ship HTTP client cannot follow`);
    }
  }
  const pinFiles = Array.isArray(pin.files) ? pin.files : [];
  if (pinFiles.length === 0) {
    errors.push('rune-web-pin.mjs PIN.files is empty: pinned runtime file hashes are required for release');
  } else {
    const names = new Set();
    for (const f of pinFiles) {
      if (!isSafeAssetName(f.name || '')) errors.push(`PIN.files unsafe name: ${f.name}`);
      if (!isSafeAssetName(f.file || '')) errors.push(`PIN.files unsafe file: ${f.file}`);
      if (!SHA256_RE.test(f.sha256 || '')) errors.push(`PIN.files invalid sha256 for ${f.name}`);
      if (!Number.isInteger(f.size) || f.size <= 0) errors.push(`PIN.files invalid size for ${f.name}`);
      if (!ALLOWED_TYPES.has(f.type)) errors.push(`PIN.files disallowed type ${f.type} for ${f.name}`);
      if (f.encoding !== null && f.encoding !== 'gzip') errors.push(`PIN.files invalid encoding ${f.encoding} for ${f.name}`);
      if (names.has(f.name)) errors.push(`PIN.files duplicate name: ${f.name}`);
      names.add(f.name);
    }
    if (!names.has('app.js')) errors.push('PIN.files is missing app.js');
    if (!names.has('app_bg.wasm')) errors.push('PIN.files is missing app_bg.wasm');
  }

  const appHoon = readFileSync(join(root, 'code', 'nex', 'lattice', 'app.hoon'), 'utf8');
  const hoon = parseHoonRunePin(appHoon);
  if (hoon.version !== pin.version) {
    errors.push(`app.hoon +rune-ver (${hoon.version ?? 'missing'}) != PIN.version (${pin.version})`);
  }
  if (hoon.url !== pin.url) {
    errors.push(`app.hoon +rune-url (${hoon.url ?? 'missing'}) != PIN.url (${pin.url})`);
  }
  if (!hoon.hasFilesArm) {
    errors.push('app.hoon +rune-files arm is missing');
  } else if (hoon.files.length !== pinFiles.length) {
    errors.push(`app.hoon +rune-files count (${hoon.files.length}) != PIN.files count (${pinFiles.length})`);
  } else {
    for (let i = 0; i < pinFiles.length; i++) {
      const p = pinFiles[i];
      const h = hoon.files.find((x) => x.name === p.name);
      if (!h) {
        errors.push(`app.hoon +rune-files is missing ${p.name}`);
        continue;
      }
      for (const k of ['file', 'sha256', 'size', 'type', 'encoding']) {
        if (h[k] !== p[k]) {
          errors.push(`app.hoon +rune-files ${p.name}.${k} (${JSON.stringify(h[k])}) != PIN (${JSON.stringify(p[k])})`);
        }
      }
    }
  }

  const tile = JSON.parse(readFileSync(join(root, 'code', 'tile.json'), 'utf8'));
  if (tile.href !== '/apps/lattice/rune') {
    errors.push(`code/tile.json href is ${JSON.stringify(tile.href)}, expected "/apps/lattice/rune"`);
  }
  if (!appHoon.includes('href+s+default-ui-href:lrn')) {
    errors.push('app.hoon tile.json grub must use default-ui-href:lrn');
  }
  if (!appHoon.includes('"start_url":"/apps/lattice/rune"')) {
    errors.push('app.hoon manifest-json start_url must be "/apps/lattice/rune"');
  }
  if (!existsSync(join(root, 'code', 'nex', 'lattice', 'ui-app', 'rune.html'))) {
    errors.push('code/nex/lattice/ui-app/rune.html is missing');
  }
  return errors;
}

export async function verifyHostedBundle(baseUrl = PIN.url, pin = PIN) {
  if (!baseUrl) throw new Error('no bundle URL configured');
  const base = baseUrl.endsWith('/') ? baseUrl : baseUrl + '/';
  const fetchNoRedirect = async (url) => {
    const r = await fetch(url, { redirect: 'error' });
    if (!r.ok) throw new Error(`${url} answered HTTP ${r.status}`);
    return Buffer.from(await r.arrayBuffer());
  };
  const mBuf = await fetchNoRedirect(base + 'manifest.json');
  const manifest = JSON.parse(mBuf.toString('utf8'));
  if (manifest.version !== pin.version) {
    throw new Error(`remote manifest.json version ${manifest.version} != PIN ${pin.version}`);
  }
  if (!Array.isArray(manifest.files) || manifest.files.length !== pin.files.length) {
    throw new Error(`remote manifest.json file count ${manifest.files?.length} != PIN ${pin.files.length}`);
  }
  let total = 0;
  for (const f of pin.files) {
    const rf = manifest.files.find((x) => x.name === f.name);
    if (!rf) throw new Error(`remote manifest.json missing ${f.name}`);
    for (const k of ['file', 'sha256', 'size', 'type', 'encoding']) {
      if (rf[k] !== f[k]) throw new Error(`remote manifest.json ${f.name}.${k} mismatch`);
    }
    const buf = await fetchNoRedirect(base + f.file);
    if (buf.length !== f.size) throw new Error(`${f.file}: size ${buf.length} != pinned ${f.size}`);
    const gotSha = sha256Hex(buf);
    if (gotSha !== f.sha256) throw new Error(`${f.file}: sha256 ${gotSha} != pinned ${f.sha256}`);
    total += buf.length;
  }
  return { count: pin.files.length, total, url: base };
}

if (import.meta.url === 'file://' + process.argv[1]) {
  const args = process.argv.slice(2);
  if (args.includes('--check-pin')) {
    const errs = checkPin();
    if (errs.length) {
      for (const e of errs) console.error('build-rune-web: ' + e);
      process.exit(1);
    }
    console.log(`build-rune-web: pin ${PIN.version} (${PIN.files.length} files, ${PIN.url}) and default UI routes match`);
    process.exit(0);
  }
  const verifyIdx = args.indexOf('--verify');
  if (verifyIdx !== -1) {
    const nextArg = args[verifyIdx + 1];
    const url = nextArg && !nextArg.startsWith('--') ? nextArg : PIN.url;
    const res = await verifyHostedBundle(url);
    console.log(`build-rune-web: verified ${res.count} files (${res.total} bytes) at ${res.url} with no redirects`);
    process.exit(0);
  }
  const packIdx = args.indexOf('--pack');
  if (packIdx !== -1) {
    const outDir = args[packIdx + 1];
    if (!outDir) { console.error('usage: build-rune-web.mjs --pack OUT_DIR [--web DIR] [--version VER]'); process.exit(1); }
    const webIdx = args.indexOf('--web');
    const verIdx = args.indexOf('--version');
    const webDir = webIdx !== -1 ? args[webIdx + 1] : join(ROOT, 'rune-ui', 'target', 'web');
    const version = verIdx !== -1 ? args[verIdx + 1] : cargoVersion();
    const manifest = packRuneWeb(webDir, outDir, version);
    const total = manifest.files.reduce((a, f) => a + f.size, 0);
    console.log(`packed ${manifest.files.length} files (${total} bytes) for Rune UI ${manifest.version} into ${outDir}`);
    process.exit(0);
  }
  console.error('usage: build-rune-web.mjs --pack OUT_DIR [--web DIR] [--version VER] | --check-pin | --verify [URL]');
  process.exit(1);
}
