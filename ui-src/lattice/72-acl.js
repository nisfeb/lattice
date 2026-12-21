  // ── access control pane: <lat-acl>, the peers panel with room to work ────
  // Same data and same endpoints as the narrow editor panel (67-perms.js).
  // This is a tool tab for organising it (24-tools.js). Deliberately NOT a
  // third setMode branch. setMode is wired into the tree/editor lifecycle and
  // access control has nothing to do with either (same reasoning as 40-grub.js).
  //
  // Costs no boot requests. It renders permGroups, which boot already loads
  // off the critical path, and only fetches if the pane is opened before that
  // landed. Every mutation goes through permSave, so the narrow panel and this
  // one can never disagree.
  //
  // POKE GRANTS ARE READ-ONLY HERE, deliberately. The server preserves them
  // verbatim on save and refuses to set them from the editor ("the editor has
  // no business granting eval power"). A grant of eval capability stays a
  // dojo-level act. They are shown so this pane never hides live rules.
  customElements.define('lat-acl', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<div class="aclwrap" id="aclwrap" hidden role="region" aria-label="access control">
  <div class="aclbar">
    <h2>Access &amp; sharing</h2>
    <span class="muted" id="aclsum"></span>
    <span class="grow"></span>
    <button id="aclreload" class="ico" title="reload from ship">&#8635;</button>
  </div>
  <div class="aclbody acl-page">
    <section class="aclreq aclsec" id="aclreq" hidden data-action="requests" aria-labelledby="aclreqh">
      <div class="aclsec-h">
        <h3 id="aclreqh">Edit requests <span id="aclreqn" class="aclbadge"></span></h3>
        <p class="aclnote">Ships asking to edit a page or folder you shared read-only.</p>
      </div>
      <div id="reqlist" class="aclstack"></div>
    </section>
    <section class="aclsec" aria-labelledby="aclgrph">
      <div class="aclsec-h">
        <h3 id="aclgrph">Sharing groups</h3>
        <p class="aclnote">Group ships together to share pages and folders with read or edit access.</p>
      </div>
      <div class="row aclcreate">
        <input id="aclnew" placeholder="New group name (e.g. family, team)" autocomplete="off">
        <button id="aclnewbtn">Create group</button>
      </div>
      <div id="aclgrid" class="aclstack"></div>
    </section>
    <section class="aclold aclsec" id="aclold" hidden aria-labelledby="acloldh">
      <div class="aclsec-h">
        <h3 id="acloldh">Legacy sharing groups</h3>
        <p class="aclnote">Older ship-level groups that lattice cannot edit. Your shares are already in the groups above. Remove these on the Peers page when no longer needed.</p>
      </div>
      <div id="acloldlist"></div>
    </section>
    <section class="aclpub aclsec" id="aclpub" data-action="published" aria-labelledby="aclpubh">
      <div class="aclsec-h">
        <h3 id="aclpubh">Published pages</h3>
        <p class="aclnote">Pages readable without a private grant (over Urbit or on the web).</p>
      </div>
      <div id="publist"></div>
    </section>
    <details class="aclban aclsec" id="aclbans">
      <summary class="aclban-sum">Banned ships <span id="aclbann" class="aclbadge" hidden></span></summary>
      <p class="aclnote">Banning a ship revokes all private group access and blocks future shares. Published pages remain public until unpublished.</p>
      <div class="row">
        <input id="banship" placeholder="~ship or comets" autocomplete="off" spellcheck="false">
        <button id="banadd">Ban ship</button>
      </div>
      <div id="banlist" class="chips"></div>
    </details>
  </div>
  <datalist id="aclpaths"></datalist>
</div>`;
    }
  });

  // every way in (#aclopen in the Page tab, the ribbon, the phone's sheet)
  // lands on the one Access & groups tab, and its coming forward loads it
  const aclOpen = () => toolOpen('access');
  const aclLoad = () => {
    // permGroups is populated by boot's deferred load. Only pay a request if
    // the pane was opened before that landed. Guard on permsLoaded, not the
    // array's length: a ship with zero groups is a real, load-complete
    // answer, and checking length alone paid a live round trip on every open
    // forever for exactly that ship. 66-share.js already made this call.
    if (!permsLoaded) loadPerms(); else renderAcl();
    loadBans();
    renderPublished();
    loadAsks().then(renderAsks);
  };

  // ── published pages: every address worth handing out ─────────────────────
  // Each shared page by its urb:// address and each clearweb page by its
  // https link, the very strings the Page tab gives (urbUrl and cwUrl,
  // 66-share.js), each with a copy button. Read off the tree's share modes,
  // which page-dump already carries: no request of its own. renderTree
  // repaints it while this tab is in front, so a page shared or made
  // private elsewhere comes and goes here too.
  function renderPublished() {
    const host = $('publist');
    if (!host) return;
    host.textContent = '';
    const note = (t) => {
      const e = document.createElement('div');
      e.className = 'aclnote';
      e.textContent = t;
      host.appendChild(e);
    };
    if (!treeShares) { note('share modes are not known yet: they come with the file tree.'); return; }
    const pages = nodes.filter((n) => n.page).sort((a, b) => a.path.localeCompare(b.path));
    const groups = [['shared over Urbit', 'shared', urbUrl], ['clearweb', 'clearweb', cwUrl]];
    let any = false;
    for (const [title, mode, addr] of groups) {
      const mine = pages.filter((n) => n.share === mode);
      if (!mine.length) continue;
      any = true;
      const h = document.createElement('h5');
      h.textContent = title + ' (' + mine.length + ')';
      host.appendChild(h);
      for (const n of mine) {
        const u = addr(n.path);
        const row = document.createElement('div');
        row.className = 'pubrow';
        row.dataset.share = mode;
        row.dataset.page = n.path;
        const tag = document.createElement('span');
        tag.className = 'acl-pill ' + (mode === 'clearweb' ? 'acl-pill-web' : 'acl-pill-urb');
        tag.textContent = mode === 'clearweb' ? 'Web' : 'Urbit';
        const b = tip(document.createElement('button'), 'Copy address');
        b.type = 'button';
        b.className = 'sbtn';
        b.innerHTML = ico('copy');
        // no ship name yet (or none to be had): no address, and nothing to copy
        if (!u) {
          const m = document.createElement('span');
          m.className = 'aclnote pubmeta';
          m.textContent = n.path + ': ' + urbMissing();
          b.disabled = true;
          row.append(tag, m, b);
          host.appendChild(row);
          continue;
        }
        // a clearweb link opens in a new window. A urb:// address opens in
        // the reader (/apps/lattice?url=), in a browser tab of the shell as
        // the ribbon's Browser does (browseIn, 24-tools.js). A new-tab click
        // goes to a browser window as it is.
        const a = document.createElement('a');
        a.textContent = u;
        if (mode === 'clearweb') { a.href = u; a.target = '_blank'; a.rel = 'noopener'; }
        else {
          a.href = api + '?url=' + encodeURIComponent(u);
          a.onclick = (e) => {
            if (e.ctrlKey || e.metaKey || e.shiftKey || e.button) return;
            e.preventDefault();
            browseIn(api + '?url=' + encodeURIComponent(u));
          };
        }
        const info = document.createElement('div');
        info.className = 'pubmeta';
        const nm = document.createElement('div');
        nm.className = 'pubname';
        nm.textContent = n.path;
        info.append(nm, a);
        b.onclick = () => copyLink(u);
        row.append(tag, info, b);
        host.appendChild(row);
      }
    }
    if (!any) note('nothing is published. Share a page from its Sharing tab and it shows here.');
  }
  action({ id: 'published', name: 'Published pages', home: 'Ribbon › Access & groups',
    run: async () => { await aclOpen(); $('aclpub').scrollIntoView({ block: 'start' }); } });

  // suggest friendly page and folder names this client knows about, rather
  // than raw ball paths. aclResolvePath turns a relative name into a ball path.
  function aclPathOptions() {
    const dl = $('aclpaths');
    if (!dl) return;
    dl.textContent = '';
    const seen = new Set();
    for (const n of nodes) seen.add(n.path);
    for (const p of [...seen].sort()) {
      const o = document.createElement('option');
      o.value = p;
      dl.appendChild(o);
    }
  }
  function aclResolvePath(raw) {
    const v = String(raw || '').trim();
    if (!v) return '';
    if (v.startsWith('/') || !selfBase) return v;
    return selfBase + '/page/' + v.replace(/^\/+/, '');
  }
  // merge peek (minus bookkeeping /dir-index) and make into one entry per
  // granted path, with edit=true when it is in make.
  function aclMergedGrants(g) {
    const peeks = (g.peek || []).filter((x) => !x.endsWith('/dir-index'));
    const makes = new Set(g.make || []);
    const seen = new Set();
    const out = [];
    for (const p of [...peeks, ...(g.make || [])]) {
      if (seen.has(p)) continue;
      seen.add(p);
      out.push({ path: p, edit: makes.has(p) });
    }
    return out;
  }

  function aclChips(host, items, onDel, label) {
    const row = document.createElement('div');
    row.className = 'chips';
    if (!items.length) {
      const e = document.createElement('span');
      e.className = 'aclnote';
      e.textContent = 'No members yet';
      row.appendChild(e);
    }
    for (const it of items) {
      const a = document.createElement('a');
      a.textContent = (label ? label(it) : it) + ' \u00d7';
      a.title = 'remove ' + it;
      a.onclick = () => onDel(it);
      row.appendChild(a);
    }
    host.appendChild(row);
  }

  // the card's title bar: group name, member/grant summary, and delete button
  function aclHead(g, grants) {
    const head = document.createElement('header');
    const title = document.createElement('div');
    title.className = 'aclhead-t';
    const b = document.createElement('b');
    b.textContent = g.name;
    const meta = document.createElement('span');
    meta.className = 'aclnote';
    const sm = g.ships.length ? g.ships.length + ' ship' + (g.ships.length === 1 ? '' : 's') : 'no ships';
    const gm = grants.length ? grants.length + ' shared item' + (grants.length === 1 ? '' : 's') : 'no pages shared';
    meta.textContent = sm + ' \u00b7 ' + gm;
    title.append(b, meta);
    const del = document.createElement('button');
    del.textContent = 'Delete';
    del.className = 'acl-del';
    del.onclick = async () => {
      if (!(await askDanger('delete group ' + g.name + ' and every grant it carries?', 'delete'))) return;
      const r = await busyFetch(api + '/share-group-del?name=' + encodeURIComponent(g.name),
        { method: 'POST' }).catch(() => null);
      // loadPerms repaints from the ship either way, so a delete that failed
      // and a group that came back on its own look identical. Say which it
      // was, the rule permSave and the ban handler already follow.
      if (!r || !r.ok) st('could not delete ' + g.name + await errText(r), false);
      loadPerms();
    };
    head.append(title, del);
    return head;
  }

  // who is in the group: member chips and inline add input
  function aclShips(card, g) {
    const sec = document.createElement('div');
    sec.className = 'acl-block';
    const h = document.createElement('h4');
    h.textContent = 'Members';
    sec.appendChild(h);
    aclChips(sec, g.ships, (v) => {
      g.ships = g.ships.filter((x) => x !== v); permSave(g);
    });
    const srow = document.createElement('div');
    srow.className = 'row';
    const sin = document.createElement('input');
    sin.placeholder = '~ship';
    sin.autocomplete = 'off';
    const sadd = document.createElement('button');
    sadd.textContent = 'add ship';
    const addShip = () => {
      const v = normShip(sin.value);
      if (!v) return;
      if (!g.ships.includes(v)) { g.ships.push(v); permSave(g); }
      sin.value = '';
    };
    sadd.onclick = addShip;
    sin.onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); addShip(); } };
    srow.append(sin, sadd);
    sec.appendChild(srow);
    card.appendChild(sec);
  }

  // unified read/edit grants list: one row per item with a clickable
  // Read/Edit toggle and a remove link, plus a collapsible grant form
  function aclGrants(card, g, grants, disp) {
    const sec = document.createElement('div');
    sec.className = 'acl-block';
    const h = document.createElement('h4');
    h.textContent = 'Shared access';
    sec.appendChild(h);
    const list = document.createElement('div');
    list.className = 'chips acl-grants';
    if (!grants.length) {
      const e = document.createElement('span');
      e.className = 'aclnote';
      e.textContent = 'Nothing shared with this group yet. Share a page from its Sharing tab, or grant one below.';
      list.appendChild(e);
    }
    for (const gr of grants) {
      const pill = document.createElement('span');
      pill.className = 'acl-grant-chip';
      const perm = document.createElement('button');
      perm.type = 'button';
      perm.className = 'acl-perm ' + (gr.edit ? 'is-edit' : 'is-read');
      perm.textContent = gr.edit ? 'Edit' : 'Read';
      const labelName = disp(gr.path);
      perm.title = gr.edit ? 'Switch to read-only' : 'Allow editing';
      perm.setAttribute('aria-label', (gr.edit ? 'Edit access to ' : 'Read access to ') + labelName);
      perm.setAttribute('aria-pressed', String(gr.edit));
      perm.onclick = () => {
        if (gr.edit) {
          // Ensure peek holds the path so downgrading a make-only rule keeps read access.
          if (!g.peek.includes(gr.path)) g.peek.push(gr.path);
          g.make = g.make.filter((x) => x !== gr.path);
        } else {
          if (!g.peek.includes(gr.path)) g.peek.push(gr.path);
          if (!g.make.includes(gr.path)) g.make.push(gr.path);
        }
        permSave(g);
      };
      const a = document.createElement('a');
      a.textContent = disp(gr.path) + ' \u00d7';
      a.title = 'remove ' + gr.path;
      a.onclick = () => {
        // dropping read drops edit and any folder /dir-index bookkeeping line
        g.peek = g.peek.filter((x) => x !== gr.path && x !== gr.path + '/dir-index');
        g.make = g.make.filter((x) => x !== gr.path);
        permSave(g);
      };
      pill.append(perm, a);
      list.appendChild(pill);
    }
    sec.appendChild(list);
    aclPathRow(sec, g);
    card.appendChild(sec);
  }

  // granting a path: tucked in a clean disclosure so cards stay uncluttered
  function aclPathRow(host, g) {
    const det = document.createElement('details');
    det.className = 'acl-add';
    const sum = document.createElement('summary');
    sum.textContent = '+ Grant a page or folder';
    det.appendChild(sum);
    const prow = document.createElement('div');
    prow.className = 'row';
    const pin = document.createElement('input');
    pin.placeholder = 'Page or folder name (e.g. notes/todo)';
    pin.setAttribute('list', 'aclpaths');
    pin.autocomplete = 'off';
    const radd = document.createElement('button');
    radd.textContent = 'Add read';
    const eadd = document.createElement('button');
    eadd.textContent = 'Add edit';
    const addPath = (edit) => {
      const v = aclResolvePath(pin.value);
      if (!v) { st('enter a page or folder to grant', false); return; }
      if (!g.peek.includes(v)) g.peek.push(v);           // edit implies read
      if (edit && !g.make.includes(v)) g.make.push(v);
      permSave(g);
      pin.value = '';
    };
    radd.onclick = () => addPath(false);
    eadd.onclick = () => addPath(true);
    pin.onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); addPath(false); } };
    prow.append(pin, radd, eadd);
    det.appendChild(prow);
    host.appendChild(det);
  }

  // the grants this pane carries but will not let you edit
  function aclReadOnlyNote(card, g) {
    if (!(g.poke && g.poke.length) && !g.opaque) return;
    const parts = [];
    if (g.poke && g.poke.length) parts.push(g.poke.length + ' poke grant(s)');
    if (g.opaque) parts.push(g.opaque + ' advanced rule(s)');
    const det = document.createElement('details');
    det.className = 'acl-ro';
    const sum = document.createElement('summary');
    sum.className = 'aclnote';
    sum.textContent = 'Advanced ship rules: ' + parts.join(' + ') + ' (preserved automatically)';
    det.appendChild(sum);
    const m = document.createElement('div');
    m.className = 'aclnote';
    m.textContent = 'Preserved verbatim on every save. Poke grants eval power, so they stay a dojo-level act.';
    det.appendChild(m);
    if (g.poke && g.poke.length) {
      const l = document.createElement('div');
      l.className = 'aclnote';
      l.textContent = g.poke.join(', ');
      det.appendChild(l);
    }
    card.appendChild(det);
  }

  // one card, one group. `disp` shortens a path against the whole pane.
  function aclCard(g, disp) {
    const card = document.createElement('div');
    card.className = 'aclcard';
    const grants = aclMergedGrants(g);
    card.appendChild(aclHead(g, grants));
    aclShips(card, g);
    aclGrants(card, g, grants, disp);
    aclReadOnlyNote(card, g);
    return card;
  }

  function renderAcl() {
    const grid = $('aclgrid');
    if (!grid) return;
    aclPathOptions();             // after a load, so selfBase is known
    grid.textContent = '';
    $('aclsum').textContent = permGroups.length
      ? permGroups.length + ' group' + (permGroups.length === 1 ? '' : 's')
      : '';
    if (!permGroups.length) {
      const e = document.createElement('div');
      e.className = 'aclempty';
      e.textContent = 'No groups yet. A group names ships and what they may read or edit.';
      grid.appendChild(e);
      return;
    }
    // one disambiguation scope for the whole pane, so the same page shows
    // the same short name in every card
    const allPaths = permGroups.flatMap((x) => [...x.peek.filter((p) => !p.endsWith('/dir-index')), ...x.make]);
    const disp = (v) => shortPath(v, allPaths);
    for (const g of permGroups) grid.appendChild(aclCard(g, disp));
  }
  // the groups from before lattice kept its own (/legacy-groups): listed so
  // the owner can remove them on the Peers page, since lattice may not
  function renderLegacy() {
    const box = $('aclold'), list = $('acloldlist');
    if (!box || !list) return;
    list.textContent = '';
    box.hidden = !permLegacy.length;
    for (const g of permLegacy) {
      const row = document.createElement('div');
      row.className = 'acloldrow';
      const what = document.createElement('span');
      what.textContent = g.name + ': ' + (g.ships.join(' ') || 'no ships') + ' can read '
        + g.roads.length + ' item' + (g.roads.length === 1 ? '' : 's');
      what.title = g.roads.join('\n');
      const a = document.createElement('a');
      a.href = g.peers;
      a.target = '_blank';
      a.rel = 'noopener';
      a.textContent = 'remove on Peers page';
      row.append(what, ' ', a);
      list.appendChild(row);
    }
  }

  // ── banlist ──────────────────────────────────────────────────────────────
  // Deny is not something a weir can say, so it is the app's own list. Banning
  // revokes group membership server-side. The response says how many groups
  // changed, because "banned" with grants still live would be a lie.
  let banned = [];
  let bansAutoOpened = false;
  async function loadBans() {
    try {
      const r = await fetch(api + '/banlist');
      if (!r.ok) return;
      banned = await r.json();
    } catch { return; }
    renderBans();
  }
  function renderBans() {
    const host = $('banlist');
    if (!host) return;
    host.textContent = '';
    const bn = $('aclbann');
    if (bn) { bn.textContent = String(banned.length); bn.hidden = !banned.length; }
    const det = $('aclbans');
    if (det && banned.length && !bansAutoOpened) { det.open = true; bansAutoOpened = true; }
    if (!banned.length) {
      const e = document.createElement('span');
      e.className = 'aclnote';
      e.textContent = 'No ships are banned.';
      host.appendChild(e);
      return;
    }
    for (const w of banned) {
      const a = document.createElement('a');
      a.textContent = w + ' ×';
      a.title = 'unban ' + w;
      a.onclick = async () => {
        const r = await busyFetch(api + '/unban?ship=' + encodeURIComponent(w), { method: 'POST' })
          .catch(() => null);
        // announce the unban only once the ship has agreed to it
        if (!r || !r.ok) st('could not unban ' + w + await errText(r), false);
        else st('unbanned ' + w + ' — it holds no access until you grant it again');
        loadBans();
      };
      host.appendChild(a);
    }
  }
  $('banadd').onclick = async () => {
    const raw = $('banship').value.trim();
    if (!raw) return;
    const w = raw.toLowerCase() === 'comets' ? 'comets' : normShip(raw);
    // banning revokes every grant the ship holds right now, and unban does
    // not bring them back (the nexus is explicit about that) — a mistyped
    // ship name is a permanent loss with no online undo, so ask first the
    // way delete already does.
    if (!(await askDanger('ban ' + w + '? this revokes every grant it holds, and unban will not restore them', 'ban'))) return;
    const r = await busyFetch(api + '/ban?ship=' + encodeURIComponent(w), { method: 'POST' })
      .catch(() => null);
    if (!r || !r.ok) { st('could not ban ' + w + await errText(r), false); return; }
    const j = await r.json().catch(() => ({}));
    st('banned ' + w + (j.revoked ? ' — revoked from ' + j.revoked + ' group(s)' : ''));
    $('banship').value = '';
    loadBans();
    loadPerms();          // membership changed server-side. Repaint the groups
  };
  $('banship').onkeydown = (e) => {
    if (e.key === 'Enter') { e.preventDefault(); $('banadd').click(); }
  };

  $('aclreload').onclick = () => { loadPerms(); loadBans(); };
  $('aclnewbtn').onclick = async () => {
    const v = $('aclnew').value.trim();
    if (!v) return;
    await permSave({ name: v, ships: [], peek: [], make: [] });
    $('aclnew').value = '';
  };
  $('aclnew').onkeydown = (e) => {
    if (e.key === 'Enter') { e.preventDefault(); $('aclnewbtn').click(); }
  };
