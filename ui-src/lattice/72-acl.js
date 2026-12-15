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
    <h2>Access control</h2>
    <span class="muted" id="aclsum"></span>
    <span class="grow"></span>
    <button id="aclreload" class="ico" title="reload from ship">&#8635;</button>
  </div>
  <div class="aclbody">
    <section class="aclreq" id="aclreq" data-action="requests" aria-labelledby="aclreqh">
      <h4 id="aclreqh">requests <span id="aclreqn" class="muted"></span></h4>
      <p class="aclnote">Ships that read a page or folder of yours and ask to edit it.
      Approve shares it with that ship for edit. Its other grants stay as they are.</p>
      <div id="reqlist" class="aclgrid"></div>
    </section>
    <div class="row">
      <input id="aclnew" placeholder="new group name (e.g. friends)" autocomplete="off">
      <button id="aclnewbtn">create group</button>
    </div>
    <div id="aclgrid" class="aclgrid"></div>
    <section class="aclold" id="aclold" hidden aria-labelledby="acloldh">
      <h4 id="acloldh">old sharing groups</h4>
      <p class="aclnote">These groups were made before lattice kept its own, and
      your ship now keeps them in its own settings, which lattice cannot change.
      They still let their ships read what is listed, even after you unshare it
      here. Your shares themselves are already carried into the groups above.
      Remove each one on the Peers page once you no longer need it.</p>
      <div id="acloldlist"></div>
    </section>
    <section class="aclpub" id="aclpub" data-action="published" aria-labelledby="aclpubh">
      <h4 id="aclpubh">published pages</h4>
      <p class="aclnote">Pages anyone can read without a grant. Any ship can read
      a shared page over Urbit at its urb:// address. Anyone can read a clearweb
      page in a browser at its https link.</p>
      <div id="publist"></div>
    </section>
    <div class="aclban">
      <h4>banned ships</h4>
      <p class="aclnote">A banned ship cannot share anything with you and
      cannot be granted access — banning revokes what it already had. It does
      NOT hide pages you have published: those are readable by anyone, so
      unpublish to stop a read.</p>
      <div class="row">
        <input id="banship" placeholder="~ship" autocomplete="off" spellcheck="false">
        <button id="banadd">ban</button>
      </div>
      <div id="banlist" class="chips"></div>
    </div>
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
        const b = tip(document.createElement('button'), 'Copy address');
        b.type = 'button';
        b.className = 'sbtn';
        b.innerHTML = ico('copy');
        // no ship name yet (or none to be had): no address, and nothing to copy
        if (!u) {
          const m = document.createElement('span');
          m.className = 'aclnote';
          m.textContent = n.path + ': ' + urbMissing();
          b.disabled = true;
          row.append(m, b);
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
        b.onclick = () => copyLink(u);
        row.append(a, b);
        host.appendChild(row);
      }
    }
    if (!any) note('nothing is published. Share a page from its Page tab and it shows here.');
  }
  action({ id: 'published', name: 'Published pages', home: 'Ribbon › Access & groups',
    run: async () => { await aclOpen(); $('aclpub').scrollIntoView({ block: 'start' }); } });

  // suggest the grantable paths this client already knows about, so a grant is
  // a pick rather than a hand-typed ball path. Built from the tree we have.
  function aclPathOptions() {
    const dl = $('aclpaths');
    if (!dl) return;
    dl.textContent = '';
    const base = selfBase;
    const seen = new Set([base + '/pub', base + '/page']);
    for (const n of nodes) seen.add(base + '/page/' + n.path);
    for (const p of seen) {
      const o = document.createElement('option');
      o.value = p;
      dl.appendChild(o);
    }
  }

  function aclChips(host, items, onDel, label) {
    const row = document.createElement('div');
    row.className = 'chips';
    if (!items.length) {
      const e = document.createElement('span');
      e.className = 'aclnote';
      e.textContent = 'none';
      row.appendChild(e);
    }
    for (const it of items) {
      const a = document.createElement('a');
      a.textContent = (label ? label(it) : it) + ' ×';
      a.title = 'remove ' + it;
      a.onclick = () => onDel(it);
      row.appendChild(a);
    }
    host.appendChild(row);
  }

  function aclSection(card, label, items, onDel, disp) {
    const h = document.createElement('h4');
    h.textContent = label;
    card.appendChild(h);
    aclChips(card, items, onDel, disp);
  }

  // the card's title bar: the group's name, and the button that removes it
  function aclHead(g) {
    const head = document.createElement('header');
    const b = document.createElement('b');
    b.textContent = g.name;
    const del = document.createElement('button');
    del.textContent = 'delete';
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
    head.appendChild(b); head.appendChild(del);
    return head;
  }

  // who is in the group: the chips, and the row that adds one more
  function aclShips(card, g) {
    aclSection(card, 'ships', g.ships, (v) => {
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
    srow.appendChild(sin); srow.appendChild(sadd);
    card.appendChild(srow);
  }

  // granting a path: one input, and the two buttons that say how far it goes
  function aclPathRow(card, g) {
    const prow = document.createElement('div');
    prow.className = 'row';
    const pin = document.createElement('input');
    pin.placeholder = selfBase + '/pub';
    pin.setAttribute('list', 'aclpaths');
    pin.autocomplete = 'off';
    const radd = document.createElement('button');
    radd.textContent = '+read';
    const eadd = document.createElement('button');
    eadd.textContent = '+edit';
    const addPath = (edit) => {
      const v = pin.value.trim();
      if (!v) { st('enter a path to grant', false); return; }
      if (!g.peek.includes(v)) g.peek.push(v);           // edit implies read
      if (edit && !g.make.includes(v)) g.make.push(v);
      permSave(g);
      pin.value = '';
    };
    radd.onclick = () => addPath(false);
    eadd.onclick = () => addPath(true);
    prow.appendChild(pin); prow.appendChild(radd); prow.appendChild(eadd);
    card.appendChild(prow);
  }

  // the grants this pane carries but will not let you edit
  function aclReadOnlyNote(card, g) {
    if (!(g.poke && g.poke.length) && !g.opaque) return;
    const h = document.createElement('h4');
    h.textContent = 'not editable here';
    card.appendChild(h);
    const m = document.createElement('div');
    m.className = 'aclnote';
    const parts = [];
    if (g.poke && g.poke.length) parts.push(g.poke.length + ' poke grant(s)');
    if (g.opaque) parts.push(g.opaque + ' advanced rule(s)');
    m.textContent = parts.join(' + ') +
      ' — preserved exactly as they are on every save. Poke grants eval' +
      ' power, so they stay a dojo-level act.';
    card.appendChild(m);
    if (g.poke && g.poke.length) {
      const l = document.createElement('div');
      l.className = 'aclnote';
      l.textContent = g.poke.join(', ');
      card.appendChild(l);
    }
  }

  // one card, one group. `disp` shortens a path against the whole pane.
  function aclCard(g, disp) {
    const card = document.createElement('div');
    card.className = 'aclcard';
    card.appendChild(aclHead(g));
    aclShips(card, g);
    //  a folder's `<folder>/dir-index` line is the ship's own bookkeeping of
    //  the folder line beside it: kept in g.peek and sent back, not shown
    aclSection(card, 'read', g.peek.filter((x) => !x.endsWith('/dir-index')), (v) => {
      // dropping read must drop edit too. Edit without read is a grant that
      // cannot be exercised, and it would silently reappear as "read" on the
      // next save because addPath re-adds it.
      //  a folder's index line goes with its folder line
      g.peek = g.peek.filter((x) => x !== v && x !== v + '/dir-index');
      g.make = g.make.filter((x) => x !== v);
      permSave(g);
    }, disp);
    aclSection(card, 'edit', g.make, (v) => {
      g.make = g.make.filter((x) => x !== v); permSave(g);
    }, disp);
    aclPathRow(card, g);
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
    if (!banned.length) {
      const e = document.createElement('span');
      e.className = 'aclnote';
      e.textContent = 'nobody is banned.';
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
