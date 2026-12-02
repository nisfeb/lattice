#!/usr/bin/env node
//  merge-unit.mjs: the page editor's three-way merge (merge3, 35-pages.js),
//  in pure node. No ship, no browser. The web client is one concatenated
//  file with no modules, so the merge is read out of its source between
//  the merge:begin and merge:end lines.
//
//  Usage: node scripts/merge-unit.mjs
import { readFileSync } from 'fs';
import { dirname, join } from 'path';
import { fileURLToPath } from 'url';

const here = dirname(fileURLToPath(import.meta.url));
const src = readFileSync(join(here, '..', 'ui-src', 'lattice', '35-pages.js'), 'utf8');
const cut = src.slice(src.indexOf('// merge:begin'), src.indexOf('// merge:end'));
if (cut.length < 100) { console.error('merge-unit: no merge:begin to merge:end in 35-pages.js'); process.exit(1); }
const { merge3, looseKind } = new Function(cut + '\nreturn { merge3, looseKind };')();

let bad = 0, n = 0;
const is = (what, got, want) => {
  n++;
  if (got === want) return;
  bad++;
  console.error('FAIL ' + what + '\n  got  ' + JSON.stringify(got) + '\n  want ' + JSON.stringify(want));
};
const m = (b, o, t) => merge3(b, o, t, true);

//  1. the cases every kind had
is('ours alone', merge3('a b c', 'a X c', 'a b c'), 'a X c');
is('theirs alone', merge3('a b c', 'a b c', 'a Y c'), 'a Y c');
is('the same on both', merge3('a b c', 'a X c', 'a X c'), 'a X c');
is('apart, strict', merge3('one two three four', 'ONE two three four', 'one two three FOUR'), 'ONE two three FOUR');
is('meeting, strict', merge3('ab', 'Xb', 'aY'), null);
is('one place, strict', merge3('a\n', 'a\nmine\n', 'a\ntheirs\n'), null);

//  2. one person, two machines: text added at the same place
is('both add at the end', m('a\n', 'a\nmine\n', 'a\ntheirs\n'), 'a\ntheirs\nmine\n');
is('both add to an empty page', m('\n', 'mine\n', 'theirs\n'), 'theirs\nmine\n');
is('two ways to go on with one line', m('buy milk\n', 'buy milk and eggs\n', 'buy milk today\n'), null);
is('both go on from the same line', m('- one\n', '- one\n- three\n', '- one\n- two\n'), '- one\n- two\n- three\n');
is('ours holds theirs already', m('a\n', 'a\nb\nc\n', 'a\nb\n'), 'a\nb\nc\n');
is('theirs holds ours already', m('a\n', 'a\nb\n', 'a\nb\nc\n'), 'a\nb\nc\n');
is('same word typed on', m('hello', 'hello wor', 'hello world'), 'hello world');

//  3. changes on lines that meet
is('lines next to each other', m('a\nb\nc\n', 'A\nb\nc\n', 'a\nB\nc\n'), 'A\nB\nc\n');
is('a line changed, a line added after it', m('a\nb\n', 'A\nb\n', 'a\nnew\nb\n'), 'A\nnew\nb\n');
is('stretches of one line that meet', m('ab\n', 'Xb\n', 'aY\n'), 'XY\n');

//  4. many changes on one side (a window that sat a long while)
const base = 'one\ntwo\nthree\nfour\nfive\nsix\n';
is('theirs in three places, ours in a fourth',
  m(base, 'one\ntwo\nthree\nfour\nFIVE\nsix\n', 'ONE\ntwo\nTHREE\nfour\nfive\nSIX\n'),
  'ONE\ntwo\nTHREE\nfour\nFIVE\nSIX\n');
is('both in several places', m(base, 'one\n2\nthree\nfour\n5\nsix\n', '1\ntwo\nthree\n4\nfive\nsix\nseven\n'),
  '1\n2\nthree\n4\n5\nsix\nseven\n');
is('theirs took a line out, ours changed another', m(base, 'one\ntwo\nthree\nfour\nfive\nSIX\n', 'one\nthree\nfour\nfive\nsix\n'),
  'one\nthree\nfour\nfive\nSIX\n');

//  5. what must not merge
is('the same words changed two ways', m('a b c\n', 'a X c\n', 'a Y c\n'), null);
is('ours changed a line theirs took out', m('a\nb\nc\n', 'a\nB!\nc\n', 'a\nc\n'), null);
is('one over the other', m('abcdef\n', 'aXXef\n', 'abYYf\n'), null);

//  6. nothing is lost or made up: a merge holds each side's own text
for (const [b, o, t] of [
  [base, base.replace('two', 'TWO'), base + 'seven\n'],
  [base, 'zero\n' + base, base.replace('six', 'SIX')],
  ['# t\n\ntext\n', '# t\n\ntext\n\n- [x] a\n', '# title\n\ntext\n'],
]) {
  const r = m(b, o, t);
  is('merges both ways the same', r, m(b, t, o));
  is('a merge with nothing changed since is ours', m(t, r, t), r);
}

//  7. kinds with a structure of their own keep the old rule
is('fodt is frail', looseKind('fodt'), false);
is('geojson is frail', looseKind('geojson'), false);
is('md is loose', looseKind('md'), true);

//  8. a page too long to compare by lines falls back to one stretch a side
const big = Array.from({ length: 3000 }, (_, i) => 'line ' + i + '\n');
const bo = big.slice(); bo[10] = 'ours\n';
const bt = big.slice(); bt[2900] = 'theirs\n';
const br = big.slice(); br[10] = 'ours\n'; br[2900] = 'theirs\n';
is('a long page', m(big.join(''), bo.join(''), bt.join('')), br.join(''));

console.log(bad ? 'merge-unit: ' + bad + ' of ' + n + ' FAILED' : 'merge-unit: ' + n + ' passed');
process.exit(bad ? 1 : 0);
