#!/usr/bin/env node
// Unit tests for sharing a memory or a memory folder from the web Knowledge
// tab (the know branch of <lat-share>, ui-src/lattice/66-share.js). The
// section between its two marker comments runs in a vm with a stub DOM, a
// stub fetch and a stub confirm, so this needs no browser and no ship.
//
// Usage:  node scripts/ui-know-share.mjs
import vm from 'vm';
import { makeCheck, read, cut } from './lib/check.mjs';

const L = 'ui-src/lattice/';
const src = cut(L + '66-share.js',
  /\/\/ ── know share: begin[\s\S]*?\/\/ ── know share: end[^\n]*/, 'the know share section');
const check = makeCheck();

function El(id) {
  this.id = id; this.kids = []; this.className = ''; this.hidden = false; this.text = '';
  this.dataset = {}; this.style = {};
}
Object.defineProperty(El.prototype, 'textContent', {
  get() { return this.text + this.kids.map((k) => k.textContent).join(''); },
  set(v) { this.text = v; this.kids = []; },
});
El.prototype.appendChild = function (k) { this.kids.push(k); return k; };
El.prototype.append = El.prototype.appendChild;

const json = (status, body) => ({
  ok: status < 300, status, json: async () => body, clone() { return this; },
});

// `shares` is what know-shares answers; `grants` what each share-file answers
function boot({ shares, grants, confirms = [true, true], cur = {} }) {
  const els = {};
  const calls = [], asked = [], said = [];
  const ctx = {
    mode: 'know', current: null, curFolder: 'a', api: '/apps/lattice', ...cur,
    $: (id) => (els[id] = els[id] || new El(id)),
    document: { createElement: (t) => new El(t) },
    permsLoaded: true, permGroups: [{ name: 'crew', peek: [], make: [] }],
    permsErr: null,
    st: (m, ok) => said.push([m, ok]),
    errText: async (r) => (r ? ': ' + (await r.json()).error : ''),
    askConfirm: async (m) => { asked.push(m); return confirms.length ? confirms.shift() : true; },
    fetch: async (u) => { calls.push(['GET', u]); return json(200, shares); },
    mutate: async (u) => { calls.push(['POST', u]); return grants.length ? grants.shift() : json(200, {}); },
    loadPerms() {},
    // the real one is the page's too; its know branch is this
    renderGroupAccess() { const h = ctx.$('grouplist'); h.textContent = ''; ctx.knowGroupRows(h); },
  };
  vm.runInNewContext(src + '\nthis.__t = { knowShareShow, knowShareWith, knowPick };', ctx);
  return { ctx, els, calls, asked, said, t: ctx.__t };
}
const posts = (c) => c.filter((x) => x[0] === 'POST').map((x) => x[1]);
const SHARES = { ships: [{ ship: '~bus', mode: 'read' }], groups: [{ name: 'crew', mode: 'edit' }], sensitive: 2 };

{ // a folder with sensitive memories: confirm, then grant with sens
  const b = boot({ shares: SHARES, grants: [] });
  await b.t.knowShareShow();
  check('know-shares is asked for the folder',
    b.calls[0][1] === '/apps/lattice/know-shares?key=%2Fa&dir=1', b.calls[0][1]);
  check('the mode buttons, address row and sensitive box are hidden',
    b.els.sharetop.hidden === true && b.els.senssec.hidden === true);
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('read');
  check('folder confirm copy', b.asked[0] === 'This folder has 2 sensitive memories. They will be shared too.', b.asked[0]);
  check('grant url', posts(b.calls)[0] === '/apps/lattice/share-file?kind=know&name=%2Fa&dir=1&ship=~nec&mode=read&sens=2', posts(b.calls)[0]);
  const grp = b.els.grouplist.kids.map((r) => r.kids[0].textContent + ':' + r.kids.filter((k) => k.className === 'on').map((k) => k.textContent));
  check('group rows show the held mode', JSON.stringify(grp) === '["crew:Edit"]', JSON.stringify(grp));
  const rows = b.els.knowhold.kids.map((r) => r.kids[0].textContent);
  check('holders listed', rows.includes('~bus'), JSON.stringify(rows));
}
{ // a 409 with a new count: confirm again, resend with it
  const b = boot({ shares: SHARES, grants: [json(409, { error: 'sens', sensitive: 3 })] });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('read');
  check('second confirm names the new count', b.asked.length === 2
    && b.asked[1] === 'This folder has 3 sensitive memories. They will be shared too.', JSON.stringify(b.asked));
  check('resend carries sens=3', posts(b.calls)[1].endsWith('&mode=read&sens=3'), posts(b.calls)[1]);
}
{ // a cancelled confirm grants nothing
  const b = boot({ shares: SHARES, grants: [], confirms: [false] });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('read');
  check('cancel grants nothing', posts(b.calls).length === 0);
}
{ // a second 409 shows the error and does not loop
  const e = { error: 'sensitive changed', sensitive: 3 };
  const b = boot({ shares: SHARES, grants: [json(409, e), json(409, e), json(409, e)] });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('read');
  check('one resend only', posts(b.calls).length === 2, String(posts(b.calls).length));
  check('the error is shown', b.said.some((s) => s[0].includes('sensitive changed') && s[1] === false), JSON.stringify(b.said));
}
{ // one sensitive memory in a folder, singular copy
  const b = boot({ shares: { ...SHARES, sensitive: 1 }, grants: [] });
  await b.t.knowShareShow();
  await b.t.knowPick('group', 'crew', 'read');
  check('singular folder copy', b.asked[0] === 'This folder has 1 sensitive memory. It will be shared too.', b.asked[0]);
  check('group grant url', posts(b.calls)[0] === '/apps/lattice/share-file?kind=know&name=%2Fa&dir=1&group=crew&mode=read&sens=1', posts(b.calls)[0]);
}
{ // a memory: its own copy, dir=0, a leading slash added
  const b = boot({ shares: { ships: [], groups: [], sensitive: 1 }, grants: [], cur: { curFolder: null, current: 'x/y' } });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('edit');
  check('memory confirm copy', b.asked[0] === 'This memory is sensitive. Share it anyway?', b.asked[0]);
  check('memory grant url', posts(b.calls)[0] === '/apps/lattice/share-file?kind=know&name=%2Fx%2Fy&dir=0&ship=~nec&mode=edit&sens=1', posts(b.calls)[0]);
}
{ // no sensitive memories: no confirm, no sens. None removes the holder
  const b = boot({ shares: { ...SHARES, sensitive: 0 }, grants: [] });
  await b.t.knowShareShow();
  b.els.shwith = new El('shwith'); b.els.shwith.value = '~nec';
  await b.t.knowShareWith('read');
  check('no confirm at zero', b.asked.length === 0);
  check('no sens at zero', posts(b.calls)[0] === '/apps/lattice/share-file?kind=know&name=%2Fa&dir=1&ship=~nec&mode=read', posts(b.calls)[0]);
  await b.t.knowPick('ship', '~bus', 'none');
  check('None unshares', posts(b.calls)[1] === '/apps/lattice/unshare-file?kind=know&name=%2Fa&dir=1&ship=~bus', posts(b.calls)[1]);
}
check.done();
