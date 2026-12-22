  // ── sharing panel: <lat-share> (pages and folder trees share it) ─────────
  let cwurl;
  customElements.define('lat-share', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<style>
.grow-row { flex-wrap: wrap; }
.eff-access { flex: 1 0 100%; font-size: .76rem; color: var(--muted); line-height: 1.3; padding: 1px 0 2px; }
.eff-access.eff-up { color: var(--green); }
</style>
<div id="sharesec">
<div id="sharetop">
<h3>sharing</h3>
<div class="share" id="share">
  <button data-m="private" data-action="share-private">private</button>
  <button data-m="shared" data-action="share-shared">shared</button>
  <button data-m="clearweb" data-action="share-clearweb">clearweb</button>
</div>
<div id="sharewhat" class="muted sharewhat"></div>
<div id="shvia" class="muted" hidden></div>
<div class="row"><button id="shcopy" type="button" data-action="share-copylink">copy link</button></div>
<div id="cwurl" class="muted"></div>
</div>
<h3>give a ship access</h3>
<div class="row"><input id="shwith" placeholder="~ship" autocomplete="off"><button id="shread">read</button><button id="shedit">edit</button></div>
<div id="shres" class="muted"></div>
<div id="knowhold" hidden></div>
<h3 class="grouphead">give a group access <a id="aclopen" data-action="aclopen" title="create and edit groups">manage &rarr;</a></h3>
<div id="grouplist" class="muted"></div>
<div id="senssec">
<h3>sensitive</h3>
<!-- only the box toggles: the words beside it are plain text, not a label
     around both, so a click on them changes nothing. They describe it. -->
<div class="chk"><input type="checkbox" id="shsens" data-action="shsens" aria-label="Mark sensitive" aria-describedby="shsensd">
<span id="shsensd" class="muted">mark sensitive: agents without clearance can't see or write it</span></div>
<div id="shsensres" class="muted"></div>
</div>
</div>
<div id="orrsec" hidden><h3>orrery</h3><div id="orr"></div></div>`;
      cwurl = $('cwurl');
    }
  });
  // ── what each mode does, said where it is picked ─────────────────────────
  // The three read as a set, and each says who can read the page and where
  // (apply-share in app.hoon): private is in no published copy at all;
  // shared puts a copy under /pub, which is publicly granted, so any ship
  // reads it over ames at its urb:// address; clearweb is shared plus the
  // unauthenticated /c/ route. A ship or group granted below reads a
  // private page too (share-file grants the code grub itself), so private
  // says so.
  //
  // The addresses are the real ones for the target. cwUrl is the one the
  // public link below shows and the Published pages list (72-acl.js)
  // copies, so the two can never disagree. A folder's setting is folder
  // sharing (app.hoon %share-dir): its pages take it, and its address is
  // its index, urb://<ship>/<folder>/.
  const cwUrl = (target) => location.origin + api + '/c/' + target;
  // our own ship, for the urb:// address: Eyre's /~/host, asked once. ''
  // while it is on its way, null if it failed. Until then there is no
  // address, never a made-up one: nothing shows or copies a placeholder.
  let ourShip = '';
  const urbUrl = (target) => (ourShip ? 'urb://' + ourShip + '/' + target : null);
  const urbMissing = () => (ourShip === null ? 'address unavailable' : 'loading address');
  // ── copy link: a page's urb:// address on the clipboard ─────────────────
  // navigator.clipboard first. It can be missing or refuse (a page that is
  // not a secure context, an older WebKitGTK in the desktop app), so the
  // fallback copies from a hidden textarea with execCommand, which works
  // inside the click that asked. Neither needs a Tauri permission: only
  // the clipboard-manager plugin does, and this uses no plugin.
  async function copyText(t) {
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(t);
        return true;
      }
    } catch {}
    const ta = document.createElement('textarea');
    ta.value = t;
    ta.setAttribute('readonly', '');
    ta.style.cssText = 'position:fixed;top:0;left:0;width:1px;height:1px;opacity:0';
    const back = document.activeElement;
    document.body.append(ta);
    ta.select();
    let ok = false;
    try { ok = document.execCommand('copy'); } catch {}
    ta.remove();
    if (back && back.focus) back.focus();
    return ok;
  }
  // The address a page answers at: mine at urb://<our ship>/<name>, a page
  // linked in from another ship at the host's own address (linkFrom), and
  // a shared with me entry at urb://<host>/<name>. A private page answers
  // only to the ships it is shared with.
  const pageUrb = (name) => {
    const lk = linkOf(name);
    return lk ? 'urb://' + linkFrom(lk) : urbUrl(name);
  };
  const swmUrb = (it) => (it.kind === 'know' ? knowUrb(it) : 'urb://' + linkFrom(it));
  // a grub open from another ship is a shared page when it is a page's code
  const grubUrb = () => {
    const m = grubShip && /\/page\/(.+)\/code$/.exec(grubPath || '');
    return m ? 'urb://' + grubShip + '/' + m[1] : null;
  };
  async function copyLink(u) {
    if (!u) { st('no link to copy: ' + urbMissing(), false); return false; }
    if (await copyText(u)) { st('link copied: ' + u); return true; }
    st('could not copy ' + u, false);
    return false;
  }
  let shareShown = null;
  // (asked from a microtask, off app.js's top level: see boot, 99-boot.js)
  queueMicrotask(() => fetch('/~/host').then((r) => (r.ok ? r.text() : '')).catch(() => '').then((t) => {
    ourShip = t.trim() || null;
    if (shareShown) paintShareCopy(shareShown);
    renderPublished();
  }));
  const at = (u) => (u ? 'at ' + u : '(' + urbMissing() + ')');
  const SHARE_COPY = {
    private: () => 'Private: only you, and any ship or group you give access below. '
      + 'Not published anywhere.',
    shared: (u) => 'Shared: any ship can read it over Urbit ' + at(u) + '. Not on the web.',
    clearweb: (u, w) => 'Clearweb: anyone with the link can read it on the web at '
      + w + ', no login needed. Any ship can also read it over Urbit ' + at(u) + '.',
  };
  const KEEP = ' Pages added or moved in later are shared too. A page with its own '
    + 'setting, or marked sensitive, keeps its own.';
  const FOLDER_COPY = {
    private: () => 'Private: the folder shares nothing. Its pages keep their own settings.',
    shared: (u) => 'Shared: any ship can read every page in it over Urbit, with an index '
      + at(u) + '. Not on the web.' + KEEP,
    clearweb: (u, w) => 'Clearweb: anyone with the link can read every page in it on the web at '
      + w + ', no login needed, and any ship over Urbit ' + at(u) + '.' + KEEP,
  };
  function paintShareCopy(m) {
    shareShown = m;
    const target = curFolder || current;
    const copy = curFolder ? FOLDER_COPY : SHARE_COPY;
    const t = target ? target + (curFolder ? '/' : '') : 'this-page';
    const u = urbUrl(t), w = cwUrl(t);
    for (const b of document.querySelectorAll('.share button')) b.title = copy[b.dataset.m](u, w);
    $('sharewhat').textContent = copy[m] ? copy[m](u, w) : '';
    // a folder answers at its index once it is shared, and an unsaved page
    // has no address yet
    $('shcopy').hidden = curFolder ? m === 'private' : !current;
  }
  $('shcopy').onclick = () => copyLink(curFolder ? urbUrl(curFolder + '/')
    : current ? pageUrb(current) : null);

  // ── shared via folder ────────────────────────────────────────────────────
  // A page with no setting of its own takes its nearest folder's (the
  // tree's `via`); one with its own setting under a shared folder may go
  // back to the folder's. Either way the folder's settings are a click.
  const folderOf = (path) => {
    for (let p = path; p.includes('/');) {
      p = p.slice(0, p.lastIndexOf('/'));
      const f = nodes.find((x) => !x.page && x.path === p);
      if (f && f.dshare) return f;
    }
    return null;
  };
  function paintVia() {
    const el = $('shvia');
    el.textContent = '';
    const n = !curFolder && current ? nodes.find((x) => x.page && x.path === current) : null;
    const f = n ? (n.via ? nodes.find((x) => !x.page && x.path === n.via) || { path: n.via }
      : folderOf(n.path)) : null;
    el.hidden = !f;
    if (!f) return;
    const a = document.createElement('a');
    a.href = '#';
    a.textContent = f.path + '/';
    a.title = 'Open the folder\u2019s settings';
    a.onclick = (e) => { e.preventDefault(); pickFolder(f.path); };
    if (n.via) {
      el.append('Shared via folder ', a, '. Pick a mode above to give this page its own.');
      return;
    }
    el.append('Its own setting. Folder ', a, ' is ' + f.dshare + '. ');
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = 'use folder setting';
    b.onclick = async () => {
      const name = current;
      const r = await mutate(api + '/page-share-clear?name=' + encodeURIComponent(name));
      if (!r.ok) { st('share failed' + await errText(r), false); return; }
      st('sharing: from folder ' + f.path);
      await loadTree();
      const m = nodes.find((x) => x.page && x.path === name);
      if (name === current) showShare((m && m.share) || 'private');
    };
    el.append(b);
  }

  function showShare(m) {
    // a memory or a memory folder shares through the same panel, with its
    // own holders and none of the page modes (know share, below)
    if (mode === 'know') { knowShareShow(); return; }
    knowChrome(false);
    knowHold = null;         // no memory target outside the know mode
    // the grant result names "this page", so it MUST NOT outlive the page it
    // was about. Every target change (page open, new file, folder select,
    // beacon sync) routes through here. A fuzz run caught it claiming
    // "~nec can now edit this page" while a different page was open, which
    // is a permissions UI telling the user something false.
    const shres = $('shres');
    if (shres.classList) shres.classList.remove('busy');
    shres.textContent = '';
    for (const b of document.querySelectorAll('.share button'))
      b.className = b.dataset.m === m ? 'on' : '';
    // the group toggles are about THIS file, so they follow the same
    // every-target-change hook the grant message does
    renderGroupAccess();
    paintShareCopy(m);
    paintVia();
    orreryShow();
    refreshSensitive(curFolder || current);
    const target = curFolder || current;
    const suffix = curFolder ? '/' : '';
    // Build the public link as DOM, never innerHTML: a page/folder name is
    // content (the codebase rule everywhere else), and interpolating it into
    // markup makes this sink depend on every name source staying sane-%ta.
    cwurl.textContent = '';
    if (m === 'clearweb' && target) {
      const url = cwUrl(target + suffix);
      cwurl.appendChild(document.createTextNode('public: '));
      const a = document.createElement('a');
      a.href = url;
      a.target = '_blank';
      a.rel = 'noopener';
      a.textContent = '/c/' + target + suffix;   // textContent: names are content
      cwurl.appendChild(a);
    } else if (m === 'mixed') {
      cwurl.textContent = 'mixed: pages under this folder differ';
    }
    // tmplPaint is absent when ui-know-share.mjs evaluates showShare in isolation
    if (typeof tmplPaint === 'function') tmplPaint();
  }
  for (const b of document.querySelectorAll('.share button')) {
    b.onclick = async () => {
      const m = b.dataset.m;
      // going public from private (or from a folder, which may be mixed)
      // asks first; moving between the two public modes does not
      const was = curFolder ? (nodes.find((x) => !x.page && x.path === curFolder) || {}).dshare
        : (nodes.find((x) => x.page && x.path === current) || {}).share;
      const pub = (x) => x === 'shared' || x === 'clearweb';
      if (pub(m) && !pub(was) && !(await askPublish())) return;
      // a share write is a real round trip (0.3-2s), and all three buttons
      // stayed clickable through it — enough time for a second click to fire
      // a second mutation against the same target. Freeze the row for the
      // duration; the st() calls below already end the spin either way.
      const btns = document.querySelectorAll('.share button');
      for (const x of btns) x.disabled = true;
      stWork('setting ' + m + '…');
      try {
        if (curFolder) {
          // the folder's own setting (folder sharing): its pages take it,
          // later ones too, and which do is the server's to say, so the
          // tree is fetched again rather than guessed
          const f = curFolder;
          const r = await mutate(api + '/page-share-dir?name=' + encodeURIComponent(f) +
            '&mode=' + m);
          if (!r.ok) { st('share failed' + await errText(r), false); return; }
          const fn = nodes.find((x) => !x.page && x.path === f);
          if (fn) { if (m === 'private') delete fn.dshare; else fn.dshare = m; }
          if (curFolder === f) showShare(m);
          st(m === 'private' ? 'folder ' + f + ' shares nothing'
            : m === 'clearweb' ? 'folder shared at /c/' + f + '/' : 'folder ' + f + ' shared');
          await loadTree();
          return;
        }
        // the page this was asked for: another may be open by the answer
        const name = current;
        if (!name) { st('save the page first', false); return; }
        const r = await mutate(api + '/page-share?name=' + encodeURIComponent(name) +
          '&mode=' + m);
        if (!r.ok) { st('share failed' + await errText(r), false); return; }
        if (current === name && !curFolder) showShare(m);
        st('sharing: ' + m);
        const n = nodes.find((x) => x.page && x.path === name);
        if (n) { n.share = m; delete n.via; }
        paintVia();
        snapTree();
        renderTree();
      } finally {
        for (const x of btns) x.disabled = false;
      }
    };
  }

  // ── per-file share-with: grant one ship read/edit on the OPEN page ───────
  // Writes through the same usergroups as the peers panel (an auto-group named
  // after the ship), then notifies them. The response says whether the notice
  // arrived. The grant is durable either way.
  // `md` and not `mode`, which would hide the global the know check reads
  // Normalize a typed ship name (including 128-bit Groundwire comet @p names):
  // trim whitespace, lowercase, and add a leading ~ if omitted.
  const normShip = (v) => {
    const t = String(v || '').trim().toLowerCase();
    if (!t) return '';
    return t.startsWith('~') ? t : '~' + t;
  };
  const setGranting = (on) => {
    const res = $('shres');
    if (res) {
      if (res.classList) res.classList.toggle('busy', !!on);
      if (on) res.textContent = 'granting…';
    }
    for (const id of ['shread', 'shedit']) {
      const b = $(id);
      if (b) b.disabled = !!on;
    }
  };
  const shareWith = async (md) => {
    if (mode === 'know') { knowShareWith(md); return; }
    const shp = normShip($('shwith').value);
    const target = (typeof curFolder !== 'undefined' && curFolder) || current;
    if (!target) { st('open a page or folder first', false); return; }
    if (!shp) { st('enter a ship', false); return; }
    // NAME the target rather than saying "this page". The editor's target can
    // change from eleven places (mode toggle, grub mode, memory open, rename,
    // …) and only four of them route through showShare, so a clear-on-change
    // hook is whack-a-mole. A fuzz run caught the message surviving the
    // pages/knowledge toggle. A message that names its own subject cannot go
    // false no matter what the editor does next, which is the property that
    // actually matters for a permissions UI.
    setGranting(true);
    let r = null;
    try {
      r = await mutate(api + '/share-file?name=' + encodeURIComponent(target) +
        '&ship=' + encodeURIComponent(shp) + '&mode=' + md);
    } finally {
      setGranting(false);
    }
    if (!r || !r.ok) {
      $('shres').textContent = '';
      st('share failed' + await errText(r), false);
      return;
    }
    const j = await r.json();
    $('shres').textContent = shp + ' can now ' + md + ' ' + target +
      (j.notified ? ', notified.' : j.folder ? ', and they are told of the folder.'
        : ', queued to notify when reachable; the grant holds.');
    loadPerms();          // the peers panel shows the auto-group
  };
  $('shread').onclick = () => shareWith('read');
  $('shedit').onclick = () => shareWith('edit');

  // ── mark-sensitive: the OPEN page or folder's OWN sensitive flag ─────────
  // A sensitive page (or folder, inherited by its pages) is invisible to an
  // agent key without the sensitive clearance, and such a key cannot write it.
  // The checkbox shows and sets this page's own marker; refreshed on every
  // target change through showShare, like the grant row above.
  // the target whose toggle is on the wire: the box shows the ask until
  // the answer, and no refresh meanwhile paints the flag from before it
  let sensSetting = null;
  const refreshSensitive = async (target) => {
    const cb = $('shsens');
    if (!cb) return;
    if (target && target === sensSetting) return;
    $('shsensres').textContent = '';
    if (!target) { cb.checked = false; cb.disabled = true; return; }
    cb.disabled = false;
    // known: no request. In flight with the open's page-source: that
    // answer brings it and comes back here (openPage).
    if (sensKnown.has(target)) { cb.checked = sensKnown.get(target); return; }
    if (sensWait === target) { cb.checked = false; return; }
    const gen = sensGen;
    try {
      const r = await fetch(api + '/page-sensitive?name=' + encodeURIComponent(target));
      const on = r.ok && (await r.json()).on === true;
      if (r.ok && gen === sensGen) sensKnown.set(target, on);
      // the target can change while this GET is in flight (same bug class the
      // showShare comment documents): only apply if it is still current.
      if ((curFolder || current) !== target) return;
      cb.checked = on;
      if (on) renderGroupAccess();
    } catch { if ((curFolder || current) === target) cb.checked = false; }
  };
  $('shsens').onchange = async () => {
    const target = curFolder || current;
    const cb = $('shsens');
    if (!target) { st('open a page first', false); cb.checked = false; return; }
    cb.disabled = true;
    // what was asked for, not what the box says when the answer lands
    const want = cb.checked;
    sensSetting = target;
    let r = null;
    try {
      r = await mutate(api + '/page-sensitive?name=' + encodeURIComponent(target) +
        '&on=' + (want ? '1' : '0'));
    } finally { sensSetting = null; }
    const here = (curFolder || current) === target;
    if (here) cb.disabled = false;
    if (!r || !r.ok) {
      if (here) cb.checked = !want;
      st('sensitive failed' + await errText(r), false);
      return;
    }
    sensKnown.set(target, want);
    // marking takes back folder and group grants, but the page's own share
    // stays: say so, since it still leaves this ship
    let shared = false;
    try { shared = (await r.json()).shared === true; } catch {}
    if (!here) return;
    cb.checked = want;
    renderGroupAccess();
    $('shsensres').textContent = !want
      ? target + ' is no longer sensitive'
      : shared
        ? target + ' is sensitive, but still shared on its own: unshare it to keep it here'
        : target + ' is sensitive';
  };

  // ── per-file group access ────────────────────────────────────────────────
  // The same read/edit grant as the ship row above, but pointed at a group
  // rather than one ship. This pane only SETS existing groups on this file.
  // Creating and editing the groups themselves is the ACL pane's job (there is
  // a link), which is what took the busy chip editor out of this narrow
  // column. Grants go through permSave, so both surfaces agree.
  //
  // A group's grant on a page is the page's own ball path in its peek/make,
  // exactly what the server's share-file writes, so a per-ship grant and a
  // per-group grant are the same kind of rule and read back the same way.
  // selfBase is set before permsLoaded, and nothing here runs before that.
  const pagePath = (name) => selfBase + '/page/' + name;
  // ── effective access and inherited sources (Feature #13) ─────────────────
  // A direct Read (or None) on a page or memory can sit under an ancestor
  // folder or group grant that gives Read or Edit. Compute effective access
  // and its sources so the Share UI shows e.g. "Can edit through folder X"
  // beside the direct controls.
  const MODE_RANK = { none: 0, read: 1, edit: 2 };
  const ancestorFolders = (p) => {
    const clean = String(p || '').replace(/^\/+|\/+$/g, '');
    const segs = clean.split('/').filter(Boolean);
    const out = [];
    for (let i = 1; i < segs.length; i++) out.push(segs.slice(0, i).join('/'));
    return out;
  };
  const formatAccessSource = (s) => {
    const verb = s.mode === 'edit' ? 'Can edit' : 'Can read';
    const fld = s.folder ? 'folder ' + s.folder : 'root folder';
    if (s.via === 'folder') return verb + ' through ' + fld;
    if (s.via === 'group-folder') return verb + ' through group ' + s.group + ' (' + fld + ')';
    if (s.via === 'group') return verb + ' through group ' + s.group;
    return verb;
  };
  const effectiveSummary = (directMode, sources) => {
    if (!sources || !sources.length) return null;
    const sorted = [...sources].sort((a, b) =>
      (MODE_RANK[b.mode] || 0) - (MODE_RANK[a.mode] || 0)
      || (b.folder || '').length - (a.folder || '').length);
    const top = sorted[0];
    const dirRank = MODE_RANK[directMode || 'none'] || 0;
    const topRank = MODE_RANK[top.mode] || 0;
    const labels = [];
    for (const s of sorted) {
      const lbl = formatAccessSource(s);
      if (!labels.includes(lbl)) labels.push(lbl);
    }
    return {
      mode: topRank >= dirRank ? top.mode : (directMode || 'none'),
      higher: topRank > dirRank,
      text: labels.join(' \u00b7 '),
      sources: sorted,
    };
  };
  function pageFolderMode(g, anc) {
    const ap = pagePath(anc);
    const peek = g.peek || [], make = g.make || [];
    const hasDir = peek.includes(ap + '/dir-index')
      || (peek.includes(ap) && !(typeof nodes !== 'undefined' && Array.isArray(nodes)
        && nodes.some((x) => x.page && x.path === anc)));
    if (!hasDir) return 'none';
    return make.includes(ap) ? 'edit' : 'read';
  }
  function pageDirectMode(g, target, isFolder) {
    const path = pagePath(target);
    const peek = g.peek || [], make = g.make || [];
    const sole = !isFolder && (peek.includes(path + '/dir-index')
      || (typeof nodes !== 'undefined' && Array.isArray(nodes)
        && nodes.some((x) => !x.page && x.path === target)));
    const grant = sole ? path + '/code' : path;
    const names = isFolder ? (x) => x === path : (x) => x === grant || x === path + '/code';
    if (make.some(names)) return 'edit';
    if (peek.some(names)) return 'read';
    return 'none';
  }
  function pageEffectiveSources(g, target, isFolder) {
    const sources = [];
    const isSens = !isFolder && typeof sensKnown !== 'undefined' && sensKnown && sensKnown.get(target) === true;
    const ancs = isSens ? [] : ancestorFolders(target);
    for (const anc of ancs) {
      const fm = pageFolderMode(g, anc);
      if (fm !== 'none') sources.push({ mode: fm, via: 'folder', folder: anc });
    }
    if (g.ship) {
      for (const og of permGroups) {
        if (og === g || !Array.isArray(og.ships) || !og.ships.includes(g.ship)) continue;
        const dm = pageDirectMode(og, target, isFolder);
        if (dm !== 'none') sources.push({ mode: dm, via: 'group', group: og.name });
        for (const anc of ancs) {
          const fm = pageFolderMode(og, anc);
          if (fm !== 'none') sources.push({ mode: fm, via: 'group-folder', group: og.name, folder: anc });
        }
      }
    }
    return sources;
  }
  function appendEffectiveNote(row, eff) {
    if (!eff) return;
    const note = document.createElement('div');
    note.className = 'eff-access' + (eff.higher ? ' eff-up' : '');
    note.dataset.effective = eff.mode;
    note.textContent = eff.text;
    note.title = 'Effective access: ' + eff.mode;
    row.appendChild(note);
  }
  // the group list's failed first load, with a retry. A page and a memory
  // say it the same way.
  function permsFailed(host) {
    host.className = 'muted';
    host.textContent = 'could not load groups (' + permsErr + '). ';
    const b = document.createElement('button');
    b.textContent = 'retry';
    b.onclick = () => {
      permsErr = null;
      renderGroupAccess();          // back to "loading" while it runs
      loadPerms();
    };
    host.appendChild(b);
  }

  function renderGroupAccess() {
    const host = $('grouplist');
    if (!host) return;
    host.textContent = '';
    if (mode === 'know') { knowGroupRows(host); return; }
    const target = curFolder || current;
    if (!target) {
      host.className = 'muted';
      host.textContent = 'open a page to grant access.';
      return;
    }
    if (!permsLoaded && permsErr) { permsFailed(host); return; }
    if (!permsLoaded) {
      host.className = 'muted';
      host.textContent = 'loading groups…';
      return;
    }
    if (!permGroups.length) {
      host.className = 'muted';
      host.textContent = 'no groups yet — use manage → to make one.';
      return;
    }
    host.className = '';
    const path = pagePath(target);
    for (const g of permGroups) {
      const row = document.createElement('div');
      row.className = 'grow-row';
      const nm = document.createElement('span');
      nm.className = 'gname';
      nm.textContent = g.name;
      nm.title = g.name;
      row.appendChild(nm);
      const mk = (label, on, fn) => {
        const b = document.createElement('button');
        b.textContent = label;
        if (on) b.className = 'on';
        b.onclick = fn;
        row.appendChild(b);
      };
      // a grant named by the page's code path (the Rune client's old shape)
      // is listed that way, and is the same grant. A page at a folder's own
      // path is granted by its code path alone: the plain path is that
      // folder's line, and toggling it would share or unshare the folder.
      // The folder's `/dir-index` line stays in the list as it came.
      const sole = !curFolder && (g.peek.includes(path + '/dir-index')
        || nodes.some((x) => !x.page && x.path === target));
      const grant = sole ? path + '/code' : path;
      // a folder grant is only its plain path, never a page-only /code grant
      // at the same path
      const names = curFolder ? (x) => x === path : (x) => x === grant || x === path + '/code';
      const canRead = g.peek.some(names);
      const canEdit = g.make.some(names);
      const directMode = canEdit ? 'edit' : canRead ? 'read' : 'none';
      mk('read', canRead, () => {
        if (canRead) {
          // dropping read drops edit. Edit without read cannot be exercised
          g.peek = g.peek.filter((x) => !names(x) && !(curFolder && x === path + '/dir-index'));
          g.make = g.make.filter((x) => !names(x));
        } else g.peek.push(grant);
        permSave(g);
      });
      mk('edit', canEdit, () => {
        if (canEdit) g.make = g.make.filter((x) => !names(x));
        else {
          if (!g.peek.some(names)) g.peek.push(grant);   // edit implies read
          g.make.push(grant);
        }
        permSave(g);
      });
      appendEffectiveNote(row, effectiveSummary(directMode, pageEffectiveSources(g, target, !!curFolder)));
      host.appendChild(row);
    }
  }
  // ── know share: begin ────────────────────────────────────────────────────
  // A memory, or a memory folder, shares through the same panel. What is
  // shared is one key, sent as spat text with a leading slash, and `dir`
  // says whether it is the memory (0) or the folder under it (1): a key can
  // be both. There are no page modes, no address and no sensitive box here
  // (a memory's own flag is its tags, and the writer counts them). Holders
  // are listed from know-shares and granted through share-file?kind=know,
  // for a ship or a group, each None, Read or Edit.
  //
  // The writer counts the sensitive memories a grant would reach and
  // refuses (409) unless `sens` says the same number. So the grant sends the
  // count it showed, and asks first when it is above 0. A 409 means the
  // count moved: ask again with the new one, resend once, and past that show
  // the writer's own error.
  const knowTarget = () => (mode !== 'know' ? null
    : knowFolder ? { key: '/' + knowFolder.replace(/^\//, ''), dir: 1 }
    : current ? { key: '/' + current.replace(/^\//, ''), dir: 0 } : null);
  const knowQ = (t) => 'kind=know&name=' + encodeURIComponent(t.key) + '&dir=' + t.dir;
  const knowWarn = (t, n) => (t.dir === 0 ? 'This memory is sensitive. Share it anyway?'
    : n === 1 ? 'This folder has 1 sensitive memory. It will be shared too.'
      : 'This folder has ' + n + ' sensitive memories. They will be shared too.');
  // the page-only parts of the panel, hidden for a memory and back for a page
  function knowChrome(on) {
    for (const id of ['sharetop', 'senssec']) { const e = $(id); if (e) e.hidden = on; }
    const o = $('orrsec');
    if (o && on) o.hidden = true;
    const h = $('knowhold');
    if (h) h.hidden = !on;
  }
  let knowHold = null;     // {t, ships, groups, ancestors, sensitive, ready, err} for the open target
  const cleanFolder = (f) => String(f || '').replace(/^\/+|\/+$/g, '');
  // fills `h` from know-shares (preferring server-provided `inherited`, or
  // falling back to ancestor folder queries on older ships) and repaints
  function knowLoad(h) {
    h.err = false;
    h.ready = fetch(api + '/know-shares?key=' + encodeURIComponent(h.t.key) + '&dir=' + h.t.dir)
      .then(async (r) => {
        if (!r.ok) throw new Error(String(r.status));
        const j = await r.json();
        h.ships = j.ships || [];
        h.groups = j.groups || [];
        h.sensitive = j.sensitive | 0;
        if (j.inherited && typeof j.inherited === 'object') {
          const byFolder = new Map();
          const take = (f) => {
            const k = cleanFolder(f);
            if (!byFolder.has(k)) byFolder.set(k, { folder: k, ships: [], groups: [] });
            return byFolder.get(k);
          };
          for (const s of j.inherited.ships || [])
            if (s && s.ship && s.mode && s.from) take(s.from).ships.push({ ship: s.ship, mode: s.mode });
          for (const g of j.inherited.groups || [])
            if (g && g.name && g.mode && g.from) take(g.from).groups.push({ name: g.name, mode: g.mode });
          h.ancestors = [...byFolder.values()];
        } else {
          // On older ships without server-provided `inherited`, skip ancestor
          // folder inference for a sensitive single memory so excluded entries
          // are never falsely reported as inherited.
          const ancs = (h.t.dir === 0 && h.sensitive > 0) ? [] : ancestorFolders(h.t.key);
          h.ancestors = [];
          if (ancs.length) {
            const got = await Promise.all(ancs.map(async (anc) => {
              try {
                const ar = await fetch(api + '/know-shares?key=' + encodeURIComponent('/' + anc) + '&dir=1');
                if (!ar || !ar.ok) return null;
                const aj = await ar.json();
                return { folder: anc, ships: aj.ships || [], groups: aj.groups || [] };
              } catch { return null; }
            }));
            h.ancestors = got.filter(Boolean);
          }
        }
      })
      .catch(() => { h.err = true; })
      .then(() => { if (knowHold === h) { knowHoldRows(); renderGroupAccess(); } });
    return h.ready;
  }
  function knowEffectiveSources(h, kind, name) {
    const sources = [];
    const ancs = h.ancestors || [];
    if (kind === 'ship') {
      for (const a of ancs) {
        const hit = (a.ships || []).find((s) => s.ship === name);
        if (hit && hit.mode && hit.mode !== 'none')
          sources.push({ mode: hit.mode, via: 'folder', folder: a.folder });
      }
      if (permsLoaded) {
        for (const og of permGroups) {
          if (og.ship || og.name.includes('/') || !Array.isArray(og.ships) || !og.ships.includes(name)) continue;
          const dh = (h.groups || []).find((g) => g.name === og.name);
          if (dh && dh.mode && dh.mode !== 'none')
            sources.push({ mode: dh.mode, via: 'group', group: og.name });
          for (const a of ancs) {
            const ah = (a.groups || []).find((g) => g.name === og.name);
            if (ah && ah.mode && ah.mode !== 'none')
              sources.push({ mode: ah.mode, via: 'group-folder', group: og.name, folder: a.folder });
          }
        }
      }
    } else if (kind === 'group') {
      for (const a of ancs) {
        const hit = (a.groups || []).find((g) => g.name === name);
        if (hit && hit.mode && hit.mode !== 'none')
          sources.push({ mode: hit.mode, via: 'folder', folder: a.folder });
      }
    }
    return sources;
  }
  function knowShareShow() {
    knowChrome(true);
    const shres = $('shres');
    if (shres.classList) shres.classList.remove('busy');
    shres.textContent = '';
    const t = knowTarget();
    knowHold = t ? { t, ships: [], groups: [], ancestors: [], sensitive: 0, ready: null, err: false } : null;
    knowHoldRows();
    renderGroupAccess();
    return knowHold ? knowLoad(knowHold) : undefined;
  }
  // a holder's row: its name, None/Read/Edit with the direct one lit, and any
  // inherited folder/group effective-access source right beside it
  function knowRow(host, kind, name, held, eff) {
    const row = document.createElement('div');
    row.className = 'grow-row';
    const nm = document.createElement('span');
    nm.className = 'gname';
    nm.textContent = name;
    nm.title = name;
    row.appendChild(nm);
    for (const md of ['none', 'read', 'edit']) {
      const b = document.createElement('button');
      b.textContent = md === 'none' ? 'None' : md === 'read' ? 'Read' : 'Edit';
      if (md === (held || 'none')) b.className = 'on';
      b.onclick = () => knowPick(kind, name, md);
      row.appendChild(b);
    }
    appendEffectiveNote(row, eff);
    host.appendChild(row);
  }
  function knowHoldRows() {
    const host = $('knowhold');
    if (!host) return;
    host.textContent = '';
    const h = knowHold;
    if (!h) { host.className = 'muted'; host.textContent = 'open a memory to grant access.'; return; }
    if (h.err) { host.className = 'muted'; host.textContent = 'could not read who this is shared with.'; return; }
    host.className = '';
    const shipNames = [...new Set([
      ...(h.ships || []).map((s) => s.ship),
      ...(h.ancestors || []).flatMap((a) => (a.ships || []).map((s) => s.ship)),
    ])];
    for (const ship of shipNames) {
      const direct = ((h.ships || []).find((s) => s.ship === ship) || {}).mode || 'none';
      const eff = effectiveSummary(direct, knowEffectiveSources(h, 'ship', ship));
      knowRow(host, 'ship', ship, direct, eff);
    }
  }
  // every group the ship has, and any the writer lists that it does not.
  // A ship's own group is that ship's row above (/share-groups names its
  // ship), and a nested group (a `/` in its name) is not granted here.
  function knowGroupRows(host) {
    const h = knowHold;
    host.className = 'muted';
    if (!h) { host.textContent = 'open a memory to grant access.'; return; }
    const failed = !permsLoaded && permsErr;
    const own = permGroups.filter((g) => !g.ship && !g.name.includes('/'));
    const names = [...new Set([...(permsLoaded ? own.map((g) => g.name) : []),
      ...h.groups.map((g) => g.name),
      ...(h.ancestors || []).flatMap((a) => (a.groups || []).map((g) => g.name))])];
    if (!names.length && !failed) {
      host.textContent = permsLoaded ? 'no groups yet — use manage → to make one.' : 'loading groups…';
      return;
    }
    host.className = '';
    for (const n of names) {
      const direct = (h.groups.find((g) => g.name === n) || {}).mode || 'none';
      const eff = effectiveSummary(direct, knowEffectiveSources(h, 'group', n));
      knowRow(host, 'group', n, direct, eff);
    }
    // the groups holding it still show, with the error and retry below
    if (failed) permsFailed(host.appendChild(document.createElement('div')));
  }
  // one grant, confirmed when it would share sensitive memories. Returns the
  // parsed JSON response when it landed, or null when not (reason on status).
  async function knowGrant(h, who, md) {
    await h.ready;
    if (h.err) { st('share failed: could not read who this is shared with', false); return null; }
    let n = h.sensitive;
    for (let again = false; ; again = true) {
      if (n > 0 && !(await askConfirm(knowWarn(h.t, n), 'share'))) return null;
      const r = await mutate(api + '/share-file?' + knowQ(h.t) + '&' + who + '&mode=' + md +
        (n > 0 ? '&sens=' + n : ''));
      if (r && r.status === 409 && !again) {
        let j = null;
        try { j = await r.clone().json(); } catch {}
        if (j && j.sensitive > 0) { n = j.sensitive; continue; }
      }
      if (!r || !r.ok) { st('share failed' + await errText(r), false); return null; }
      try { return (await r.json()) || {}; } catch { return {}; }
    }
  }
  // a row's pick. The target is read now: it can change while this runs
  async function knowPick(kind, name, md) {
    const h = knowHold;
    if (!h) return;
    const who = kind + '=' + encodeURIComponent(name);
    let ok;
    if (md === 'none') {
      const r = await mutate(api + '/unshare-file?' + knowQ(h.t) + '&' + who);
      ok = r && r.ok;
      if (!ok) st('share failed' + await errText(r), false);
    } else ok = !!(await knowGrant(h, who, md));
    if (ok) await knowLoad(h);
    return ok;
  }
  async function knowShareWith(md) {
    const h = knowHold;
    const shp = normShip($('shwith').value);
    if (!h) { st('open a memory first', false); return; }
    if (!shp) { st('enter a ship', false); return; }
    setGranting(true);
    let j = null;
    try {
      j = await knowGrant(h, 'ship=' + encodeURIComponent(shp), md);
    } finally {
      setGranting(false);
    }
    $('shres').textContent = j ? shp + ' can now ' + md + ' ' + h.t.key +
      (j.notified ? ', notified.' : j.folder ? ', and they are told of the folder.'
        : ', queued to notify when reachable; the grant holds.') : '';
    if (j) { await knowLoad(h); loadPerms(); }
  }
  // ── know share: end ──────────────────────────────────────────────────────
  $('aclopen').onclick = () => aclOpen();
  // the panel's palette actions. Going public still asks (askPublish),
  // since the action is the button's own click.
  clickAction('share-private', 'Make private', 'Right pane › Sharing');
  clickAction('share-shared', 'Share over Urbit', 'Right pane › Sharing');
  clickAction('share-clearweb', 'Publish to the clearweb', 'Right pane › Sharing');
  clickAction('shsens', 'Mark sensitive', 'Right pane › Sharing');
  clickAction('aclopen', 'Manage groups', 'Right pane › Sharing');
