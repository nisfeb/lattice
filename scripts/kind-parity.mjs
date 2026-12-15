#!/usr/bin/env node
//  kind-parity.mjs: the page-kind <-> extension table exists in three
//  places that cannot see each other, and it has already drifted apart
//  three separate times, each one a shipped data-loss bug:
//
//    KMAP (vault.js) missing tex        every .tex page vanished, silently,
//                                        on an export/restore round trip
//    projection.rs missing tex          a .tex page mounted as .hoon, and a
//                                        save fed LaTeX to the hoon compiler
//    core.rs's is_scratch missing tex   a real .tex node opened against an
//                                        empty scratch map; a save through
//                                        the mount was accepted and never
//                                        reached the ship
//
//  The third one is why is_scratch no longer hand-copies its own extension
//  list: it now asks projection.rs's kind_for_ext directly. That still
//  leaves three independent COPIES of the table itself: EXT_KIND in
//  30-tree.js, KMAP in vault.js (served alone to Settings, no bundle
//  around it, so it cannot read the bundle's copy), and kind_for_ext's
//  match arms in projection.rs, in a different language across the process
//  line. This checks the three agree, so the next kind added anywhere has
//  to land in all three or fail here first.
//
//  EXT_KIND is the reference. projection.rs backs a mounted filesystem, not
//  a browser file picker, so it is not required to be a perfect mirror.
//  See ACCEPTED_EXCEPTIONS below for the named, deliberate divergences.
//
//  Usage: node scripts/kind-parity.mjs
import { readFileSync } from 'fs';
import { dirname, join } from 'path';
import { fileURLToPath } from 'url';
import { makeCheck } from './lib/check.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');

const check = makeCheck();

//  pull a `const NAME = { ext: 'kind', ... };` object literal's entries out
//  of a JS source file, by name
function jsExtKindTable(src, constName) {
  const m = src.match(new RegExp(`const ${constName} = \\{([\\s\\S]*?)\\};`));
  if (!m) return null;
  const out = {};
  for (const [, ext, kind] of m[1].matchAll(/(\w+)\s*:\s*'([^']+)'/g)) out[ext] = kind;
  return out;
}

const treePath = join(root, 'ui-src/lattice/30-tree.js');
const vaultPath = join(root, 'code/nex/lattice/ui-app/vault.js');
const projPath = join(root, 'lattice-fs-rs/src/projection.rs');

const extKind = jsExtKindTable(readFileSync(treePath, 'utf8'), 'EXT_KIND');
if (!extKind) {
  console.log('  FAIL - could not find EXT_KIND in 30-tree.js');
  process.exit(1);
}

const kmap = jsExtKindTable(readFileSync(vaultPath, 'utf8'), 'KMAP');
if (!kmap) {
  console.log('  FAIL - could not find KMAP in vault.js');
  process.exit(1);
}

//  kind_for_ext's explicit match arms, between "match ext {" (or its
//  lowercased form) and the
//  ".to_string()" chained onto its closing brace. The wildcard arm
//  (`_ => "hoon"`) is deliberately not captured here: see hoon in
//  ACCEPTED_EXCEPTIONS below.
const rs = readFileSync(projPath, 'utf8');
const fn = rs.match(
  /fn kind_for_ext\(&self, ext: &str\) -> String \{\s*match ext(?:\.to_ascii_lowercase\(\)\.as_str\(\))? \{([\s\S]*?)\}\s*\.to_string\(\)/
);
if (!fn) {
  console.log('  FAIL - could not find kind_for_ext in projection.rs');
  process.exit(1);
}
const kindForExt = {};
for (const [, ext, kind] of fn[1].matchAll(/"(\w+)"\s*=>\s*"(\w+)"/g)) kindForExt[ext] = kind;

console.log(
  'EXT_KIND: %d   KMAP: %d   kind_for_ext: %d\n',
  Object.keys(extKind).length,
  Object.keys(kmap).length,
  Object.keys(kindForExt).length
);

//  KMAP and EXT_KIND are twins in the same language, duplicated only
//  because vault.js is served alone to Settings with no bundle around it.
//  Nothing excuses a difference between these two.
//  An upload-only alias is read as bytes by the browser's uploader (an .odt
//  goes to writer.js's importer), so every place that reads a file as text
//  must NOT know it: vault.js's restore, the mount and the desktop picker.
//  Each is named here and checked absent below.
const BYTES_ONLY = {
  odt: 'zipped ODF: 70-upload.js hands it to writer.js as an ArrayBuffer',
  ods: 'zipped ODF: a spreadsheet, for sheet.js to import the same way',
};
const kmapKeys = new Set([...Object.keys(extKind), ...Object.keys(kmap)]);
const kmapDrift = [...kmapKeys].filter((e) => !(e in BYTES_ONLY) && kmap[e] !== extKind[e]);
check(
  'KMAP (vault.js) matches EXT_KIND (30-tree.js)',
  kmapDrift.length === 0,
  'drifted: ' + JSON.stringify(kmapDrift.map((e) => `${e}: EXT_KIND=${extKind[e]} KMAP=${kmap[e]}`))
);

//  projection.rs backs a mounted filesystem, not a browser file picker, so
//  it does not have to carry every browser-only inbound alias. Each entry
//  here is a real, named, deliberate divergence: an unexplained one is
//  exactly how the is_scratch bug started.
const ACCEPTED_EXCEPTIONS = {
  htm: 'browser-only inbound alias for html; the mount never writes a .htm file',
  text: "legacy inbound-only alias predating the .txt convention, read by vault.js's own restore, never written by the mount",
  odt: 'upload-only, read as bytes (BYTES_ONLY): the mount keeps a .odt as scratch (kind_for_ext answers hoon), so it never reaches the ship as text',
  ods: 'upload-only, read as bytes (BYTES_ONLY), as odt is: the mount keeps a .ods as scratch',
  hoon: 'kind_for_ext has no literal "hoon" arm because hoon IS the match\'s own wildcard fallback (every unclaimed extension already becomes hoon). Correct, just invisible to a regex over literal arms',
};

const projDrift = Object.keys(extKind)
  .filter((e) => !(e in ACCEPTED_EXCEPTIONS))
  .filter((e) => kindForExt[e] !== extKind[e]);
check(
  'projection.rs kind_for_ext matches EXT_KIND (accepted exceptions aside)',
  projDrift.length === 0,
  'drifted: ' +
    JSON.stringify(projDrift.map((e) => `${e}: EXT_KIND=${extKind[e]} kind_for_ext=${kindForExt[e]}`))
);

//  the reverse direction is a typo detector: an extension projection.rs
//  answers for that the browser has never heard of is also a drift, just
//  the other way round, and an accepted exception can't excuse it. An
//  exception says projection may KNOW LESS than EXT_KIND, never more.
const projOrphans = Object.keys(kindForExt).filter((e) => !(e in extKind));
check(
  'projection.rs kind_for_ext names no extension EXT_KIND lacks',
  projOrphans.length === 0,
  'in kind_for_ext but not EXT_KIND: ' + JSON.stringify(projOrphans)
);

//  desktop's pick_upload cuts the page's extension list down to PAGE_EXTS,
//  so a kind missing there can be picked in a browser but never in the app
const cmdsPath = join(root, 'desktop/src/commands.rs');
const pe = readFileSync(cmdsPath, 'utf8').match(/const PAGE_EXTS: &\[&str\] = &\[([^\]]*)\];/);
const pageExts = pe ? [...pe[1].matchAll(/"(\w+)"/g)].map((m) => m[1]) : [];
const peDrift = [...new Set([...Object.keys(extKind), ...pageExts])].filter(
  (e) => !(e in BYTES_ONLY) && (!(e in extKind) || !pageExts.includes(e))
);
check(
  'desktop PAGE_EXTS (commands.rs) matches EXT_KIND',
  pe && peDrift.length === 0,
  pe ? 'drifted: ' + JSON.stringify(peDrift) : 'could not find PAGE_EXTS in commands.rs'
);

//  and the bytes-only aliases are in none of the places that read text
for (const [e, why] of Object.entries(BYTES_ONLY)) {
  check(`.${e} is in EXT_KIND (${why})`, e in extKind, 'missing from EXT_KIND');
  check(`vault.js restore never reads a .${e} as text`, !(e in kmap), 'KMAP has ' + e);
  check(`the mount never takes a .${e} as a page`, !(e in kindForExt), 'kind_for_ext has ' + e);
  check(`the desktop picker never hands over a .${e} as text`, pe && !pageExts.includes(e), 'PAGE_EXTS has ' + e);
}

//  agent keys may write every supported page kind (page-type-ok in lattice-keys.hoon)
const keysPath = join(root, 'code/lib/lattice-keys.hoon');
const keysSrc = readFileSync(keysPath, 'utf8');
const pto = keysSrc.match(/\+\+\s+page-type-ok[\s\S]*?~\[\s*([^\]]+)\]/);
const keyTypes = new Set(pto ? [...pto[1].matchAll(/'([^']+)'/g)].map((m) => m[1]) : []);
const allKinds = new Set([...Object.values(extKind), 'index']);
const missingKeyTypes = [...allKinds].filter((k) => !keyTypes.has(k));
const extraKeyTypes = [...keyTypes].filter((k) => !allKinds.has(k));
check(
  'lattice-keys.hoon page-type-ok covers every supported page kind',
  pto && missingKeyTypes.length === 0 && extraKeyTypes.length === 0,
  !pto
    ? 'could not find page-type-ok in lattice-keys.hoon'
    : `missing=${JSON.stringify(missingKeyTypes)} extra=${JSON.stringify(extraKeyTypes)}`
);

check.done();
