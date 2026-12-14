#!/usr/bin/env node
// build-rune-web.mjs: pack the Rune Wasm32 browser build for ship serving
// (/apps/lattice/rune/<file>) and verify pinned constants in app.hoon.
//
// Usage:
//   node scripts/build-rune-web.mjs --pack OUT_DIR [--web rune-ui/target/web] [--version X.Y.Z]
//   node scripts/build-rune-web.mjs --check-pin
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

export function checkPin(root = ROOT) {
  const errors = [];
  const cargoVer = cargoVersion(root);
  if (PIN.version !== cargoVer) {
    errors.push(`rune-web-pin.mjs version ${PIN.version} != rune-ui/Cargo.toml ${cargoVer}`);
  }
  const appHoon = readFileSync(join(root, 'code', 'nex', 'lattice', 'app.hoon'), 'utf8');
  const verMatch = appHoon.match(/^\+\+\s+rune-ver\s+\^-\(@t\s+'([^']*)'\)/m);
  if (!verMatch || verMatch[1] !== PIN.version) {
    errors.push(`app.hoon +rune-ver (${verMatch ? verMatch[1] : 'missing'}) != PIN.version (${PIN.version})`);
  }
  const urlMatch = appHoon.match(/^\+\+\s+rune-url\s+\^-\(@t\s+'([^']*)'\)/m);
  if (!urlMatch || urlMatch[1] !== PIN.url) {
    errors.push(`app.hoon +rune-url (${urlMatch ? urlMatch[1] : 'missing'}) != PIN.url (${PIN.url})`);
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

if (import.meta.url === 'file://' + process.argv[1]) {
  const args = process.argv.slice(2);
  if (args.includes('--check-pin')) {
    const errs = checkPin();
    if (errs.length) {
      for (const e of errs) console.error('build-rune-web: ' + e);
      process.exit(1);
    }
    console.log(`build-rune-web: pin ${PIN.version} and default UI routes match`);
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
  console.error('usage: build-rune-web.mjs --pack OUT_DIR [--web DIR] [--version VER] | --check-pin');
  process.exit(1);
}
