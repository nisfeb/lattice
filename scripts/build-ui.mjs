#!/usr/bin/env node
// Concatenate ui-src/lattice/*.js (filename order) into the served app.js.
// One IIFE, one served asset. The pier serializes requests (~2s each),
// so the client must stay a single file. No deps, no bundler.
import { createHash } from 'crypto';
import { copyFileSync, existsSync, readdirSync, readFileSync, writeFileSync } from 'fs';
import { dirname, join } from 'path';
import { fileURLToPath } from 'url';
import vm from 'vm';

const ui = join(dirname(fileURLToPath(import.meta.url)),
  '..', 'code', 'nex', 'lattice', 'ui-app');
// sources live OUTSIDE code/: code/ is the published code dir a desk
// mirrors, and a guest must not carry 37 files its ball never loads.
const srcDir = join(dirname(fileURLToPath(import.meta.url)),
  '..', 'ui-src', 'lattice');
const files = readdirSync(srcDir).filter((f) => f.endsWith('.js')).sort();
if (!files.length) { console.error('no src files'); process.exit(1); }

// The sources' whole-line // comments stay in ui-src and are left out of
// the served file: they were 287 KB of its 737 KB, compiled into the nexus
// and read by every cold boot. Only whole lines go, never a comment after
// code, and ui-app-comments.mjs proves the result is the same program
// (the same tokens) as the sources with every comment in.
const dropComments = (t) => t.replace(/^[ \t]*\/\/.*\n/gm, '');
const body = files
  .map((f) => `// ── src/${f} ` + '─'.repeat(Math.max(1, 66 - f.length)) + '\n'
    + dropComments(readFileSync(join(srcDir, f), 'utf8').trimEnd() + '\n'))
  .join('\n');

// The hash the ship gives writer.js (+js-tag in app.hoon: the first 16
// bytes of its SHA-256, read as a little-endian atom, printed @uv), so
// 26-writer.js asks for writer.js?h=H and the ship can answer it
// immutable. Build writer.js first (build-writer.mjs): a writer.js change
// changes app.js too.
const uv = (bytes) => {
  let n = 0n;
  for (let i = bytes.length - 1; i >= 0; i--) n = (n << 8n) | BigInt(bytes[i]);
  const A = '0123456789abcdefghijklmnopqrstuv';
  let s = '';
  do { s = A[Number(n & 31n)] + s; n >>= 5n; } while (n > 0n);
  const parts = [];
  while (s.length > 5) { parts.unshift(s.slice(-5)); s = s.slice(0, -5); }
  parts.unshift(s);
  return '0v' + parts.join('.');
};
const tag = (f) => (existsSync(join(ui, f))
  ? uv(createHash('sha256').update(readFileSync(join(ui, f))).digest().subarray(0, 16)) : '');
const writerH = tag('writer.js');
// sheet.js, the spreadsheet editor (ui-src/sheet/, build-sheet.mjs), the same
const sheetH = tag('sheet.js');
// map.js, the map view (ui-src/map/, build-map.mjs), the same
const mapH = tag('map.js');
// scad.js, the 3D pane of scad pages (ui-src/scad/, build-scad.mjs), the same
const scadH = tag('scad.js');
// pdf.js, the Export PDF layout (78-pdf.js), is hand-written in ui-app/
// and loaded the same way
const pdfH = tag('pdf.js');
// skills.js, the Skills tool tab (95s-skills.js), hand-written in ui-app/ too
const skillsH = tag('skills.js');
// ai.js, the floating AI chat sidebar (95a-ai.js), hand-written in ui-app/ too
const aiH = tag('ai.js');

writeFileSync(join(ui, 'app.js'),
  '/* BUILT FILE — do not edit. Source: ui-src/lattice/, build: scripts/build-ui.mjs */\n'
  + '(function () {\n\'use strict\';\n'
  + `// the served writer.js's hash (build-ui.mjs, 26-writer.js)\nconst WRITER_H = '${writerH}';\n`
  + `// and sheet.js's, the spreadsheet editor (26-writer.js)\nconst SHEET_H = '${sheetH}';\n`
  + `// and map.js's, the map view (26-writer.js)\nconst MAP_H = '${mapH}';\n`
  + `// and scad.js's, the 3D pane of scad pages (26-scad.js)\nconst SCAD_H = '${scadH}';\n`
  + `// and pdf.js's (78-pdf.js)\nconst PDF_H = '${pdfH}';\n`
  + `// and skills.js's (95s-skills.js)\nconst SKILLS_H = '${skillsH}';\n`
  + `// and ai.js's (95a-ai.js)\nconst AI_H = '${aiH}';\n\n`
  + body + '})();\n');
console.log(`built app.js from ${files.length} src files`);

// settings.js is the one look and tab model of the ship's Settings page and
// the desktop manager page. The manager must work with no ship, so it
// carries a copy: this one, byte for byte. CI diffs it like app.js.
copyFileSync(join(ui, 'settings.js'),
  join(dirname(fileURLToPath(import.meta.url)), '..', 'desktop', 'ui', 'settings.js'));

// pub.js: the standalone consumer publishing and discovery front-end
// (/apps/lattice/pub), built from ui-src/pub/{s3,core,app}.mjs into one file.
const pubSrcDir = join(dirname(fileURLToPath(import.meta.url)), '..', 'ui-src', 'pub');
const pubS3Path = join(pubSrcDir, 's3.mjs');
const pubCorePath = join(pubSrcDir, 'core.mjs');
const pubAppPath = join(pubSrcDir, 'app.mjs');
if (!existsSync(pubS3Path) || !existsSync(pubCorePath) || !existsSync(pubAppPath)) {
  console.error('missing ui-src/pub/{s3,core,app}.mjs');
  process.exit(1);
}
const stripExports = (src) => dropComments(src)
  .replace(/^export\s+(?=(?:async\s+)?(?:function|const|let|var)\b)/gm, '')
  .trimEnd();
const pubS3 = stripExports(readFileSync(pubS3Path, 'utf8'));
const pubCore = stripExports(readFileSync(pubCorePath, 'utf8'));
const pubApp = stripExports(readFileSync(pubAppPath, 'utf8'))
  .replace(/^import\s+\{[\s\S]*?\}\s+from\s+['"]\.\/(?:core|s3)\.mjs['"];?\s*\n?/gm, '')
  .trimEnd();
const seenTopNames = new Map();
for (const [modName, src] of [['s3.mjs', pubS3], ['core.mjs', pubCore], ['app.mjs', pubApp]]) {
  for (const m of src.matchAll(/^(?:async\s+)?(?:function|const|let|var)\s+([A-Za-z_$][A-Za-z0-9_$]*)/gm)) {
    const id = m[1];
    if (seenTopNames.has(id)) {
      console.error(`build-ui: duplicate top-level identifier "${id}" in ${seenTopNames.get(id)} and ${modName}`);
      process.exit(1);
    }
    seenTopNames.set(id, modName);
  }
}
const pubBundle =
  '/* BUILT FILE — do not edit. Source: ui-src/pub/, build: scripts/build-ui.mjs */\n'
  + '(function () {\n\'use strict\';\n\n'
  + '// ── pub/s3.mjs ─────────────────────────────────────────────────────────\n'
  + pubS3 + '\n\n'
  + '// ── pub/core.mjs ───────────────────────────────────────────────────────\n'
  + pubCore + '\n\n'
  + '// ── pub/app.mjs ────────────────────────────────────────────────────────\n'
  + pubApp + '\n})();\n';
if (/^[ \t]*import\s+/m.test(pubBundle)) {
  console.error('build-ui: unstripped import statement left in pub.js');
  process.exit(1);
}
try {
  new vm.Script(pubBundle, { filename: 'pub.js' });
} catch (err) {
  console.error('build-ui: pub.js failed syntax check (duplicate identifier or syntax error):', err.message);
  process.exit(1);
}
writeFileSync(join(ui, 'pub.js'), pubBundle);
const pubH = tag('pub.js');
const pubHtmlPath = join(ui, 'pub.html');
if (existsSync(pubHtmlPath)) {
  const pubHtml = readFileSync(pubHtmlPath, 'utf8');
  const nextHtml = pubHtml.replace(
    /src="\/apps\/lattice\/pub\/pub\.js(?:\?h=[^"]*)?"/,
    `src="/apps/lattice/pub/pub.js?h=${pubH}"`,
  );
  if (nextHtml !== pubHtml) writeFileSync(pubHtmlPath, nextHtml);
}
console.log(`built pub.js (${pubH}) from ui-src/pub/{s3,core,app}.mjs`);
