  // ── history + backlinks panels: <lat-history>, <lat-links> ───────────────
  // Defined here (before this file's own $-lookups). They upgrade inside
  // their right pane tabs (13-frame.js), which load them when shown and
  // when the document changes under them (76-outline.js, rpPaint).
  customElements.define('lat-history', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<style>
#histlist.chips { flex-direction: column; flex-wrap: nowrap; }
#histlist a { display: flex; flex-wrap: wrap; align-items: baseline; gap: 3px 6px; border-radius: 7px; padding: 5px 9px; }
#histlist .hist-when { font-weight: 500; }
#histlist .hist-meta { font-size: .74rem; color: var(--muted); overflow-wrap: anywhere; }
</style>
<div id="histsec" hidden>
  <h3 id="histh">history</h3>
  <div id="histview" class="row" hidden>
    <button id="hrestore">restore</button>
    <button id="hback">back to latest</button>
  </div>
  <div id="histlist" class="chips"></div>
</div>`;
    }
  });
  customElements.define('lat-links', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<div id="linksec" hidden>
  <h3 id="linkh">linked from</h3>
  <div id="linklist" class="chips"></div>
  <div id="klinksec" hidden>
    <h3 id="klinkh">memories</h3>
    <div id="klinklist" class="chips"></div>
  </div>
</div>`;
    }
  });

  // ── backlinks: pages and memories that wikilink [[this document]] ────────
  // fetched ONLY while the Backlinks tab is in front.
  const linkList = $('linklist'), klinkSec = $('klinksec'), klinkList = $('klinklist');
  async function loadBacklinks() {
    linkList.textContent = '';
    klinkList.textContent = '';
    klinkSec.hidden = true;
    if (!current) return;
    const want = current, wantMode = mode;
    let j = null;
    // a panel nobody can see is not worth a rejection: an unreachable ship
    // leaves the list empty, the same as a refused request already does
    try {
      const url = wantMode === 'know'
        ? api + '/know-backlinks?key=' + encodeURIComponent(want)
        : api + '/page-backlinks?name=' + encodeURIComponent(want);
      const r = await busyFetch(url, undefined, 'rp:back', $('rpane'));
      if (!r.ok) return;
      j = await r.json();
    } catch { return; }
    // the document changed while this was in flight: its own load follows
    if (current !== want || mode !== wantMode) return;
    const pages = (j.links || []).filter((p) => wantMode === 'know' || p !== want);
    const mems = (j.memories || []).map((k) => String(k).replace(/^\/+/, ''))
      .filter((k) => k && (wantMode !== 'know' || k !== want));
    if (!pages.length && !mems.length) {
      const d = document.createElement('div');
      d.className = 'muted';
      d.textContent = 'nothing links here yet';
      linkList.appendChild(d);
      return;
    }
    for (const pth of pages) {
      const a = document.createElement('a');
      const disp = displayPath(pth);
      a.textContent = disp;
      if (disp !== pth) a.title = pth;
      a.href = '/apps/lattice/app?name=' + encodeURIComponent(pth);
      tabLink(a, 'page', pth);
      linkList.appendChild(a);
    }
    if (mems.length) {
      klinkSec.hidden = false;
      for (const k of mems) {
        const a = document.createElement('a');
        a.textContent = k;
        a.dataset.kind = 'know';
        a.href = '/apps/lattice/app?view=know&key=' + encodeURIComponent(k);
        tabLink(a, 'know', k);
        klinkList.appendChild(a);
      }
    }
  }

  // A page or memory was painted fresh. rpPaint reloads whichever of these
  // tabs is in front if it was about another document, and the other one
  // when it is next shown. The same document painted again (the upgrade
  // after a quiet open) costs nothing. Both History and Backlinks cover
  // pages and memories alike (rpApplies).
  function resetPanels() {
    histView.hidden = true;
    rpSoon();
  }

  // ── version history (born keeps every save; autosave makes it dense) ────
  const histList = $('histlist'), histView = $('histview');
  let revKind = null;
  const exitRev = () => {
    viewingRev = null;
    revKind = null;
    src.readOnly = false;
    histView.hidden = true;
  };
  const HIST_OP_LABELS = {
    create: 'created',
    save: 'saved',
    'conflict-save': 'conflict save',
    'remote-save': 'remote edit',
    move: 'moved',
    'link-rewrite': 'links updated',
    verify: 'verified',
    supersede: 'superseded',
    tag: 'tagged',
    untag: 'untagged',
    restore: 'restored',
    keep: 'kept',
    import: 'imported',
  };
  // Format optional writer / writer_kind / op metadata returned by
  // /page-history and /know-history. Legacy revisions omit these fields.
  function formatHistAttribution(v) {
    const parts = [];
    const writer = v && typeof v.writer === 'string' ? v.writer.trim() : '';
    const wkind = v && typeof v.writer_kind === 'string' ? v.writer_kind.trim() : '';
    const op = v && typeof v.op === 'string' ? v.op.trim() : '';
    if (writer) {
      if (wkind === 'owner' || (!wkind && writer === 'owner')) parts.push('you');
      else if (wkind === 'agent') parts.push(writer + ' (agent)');
      else parts.push(writer);
    }
    if (op) parts.push(HIST_OP_LABELS[op] || op);
    return {
      text: parts.join(' \u00b7 '),
      writer,
      writerKind: wkind,
      op,
    };
  }
  async function loadHistory() {
    histList.textContent = '';
    if (!current) return;
    const want = current;
    let j = null;
    // same rules as loadBacklinks: an unreachable ship leaves the panel
    // empty, and an answer about a document no longer open is dropped
    try {
      const r = await busyFetch(mode === 'know'
        ? api + '/know-history?key=' + encodeURIComponent(want)
        : api + '/page-history?name=' + encodeURIComponent(want), undefined, 'rp:hist', $('rpane'));
      if (!r.ok) return;
      j = await r.json();
    } catch { return; }
    if (current !== want) return;
    const revs = j.revisions || [];
    if (revs.length < 2) {               // a single revision is just "now"
      const d = document.createElement('div');
      d.className = 'muted';
      d.textContent = 'no history yet';
      histList.appendChild(d);
      return;
    }
    for (const v of revs.slice(0, 30)) {
      const a = document.createElement('a');
      // @da is always ship UTC. daToUnix (vault.js) runs the same fields
      // through Date.UTC for the export mtime; do the same here so a chip
      // reads in the viewer's own zone instead of bare, unlabeled ship time.
      const m = /^~(\d+)\.(\d+)\.(\d+)\.\.(\d+)\.(\d+)\.(\d+)/.exec(v.updated || '');
      const when = m && new Date(Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5], +m[6]));
      const label = when && when.toLocaleString(undefined,
        { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', hour12: false });
      const whenText = label || ('rev ' + v.rev);
      const attr = formatHistAttribution(v);
      // label by timestamp, not the raw clay revision id. prune-hist thins
      // keystroke-scale autosaves, so the id skips (1, 2, 16) and the gaps
      // read as missing versions. The id lives on dataset.rev for restore.
      const wh = document.createElement('span');
      wh.className = 'hist-when';
      wh.textContent = whenText;
      a.appendChild(wh);
      if (attr.text) {
        const meta = document.createElement('span');
        meta.className = 'hist-meta';
        meta.textContent = attr.text;
        a.appendChild(meta);
        if (attr.writer) a.dataset.writer = attr.writer;
        if (attr.writerKind) a.dataset.writerKind = attr.writerKind;
        if (attr.op) a.dataset.op = attr.op;
      }
      const fullLbl = attr.text ? whenText + ' \u00b7 ' + attr.text : whenText;
      a.title = 'rev ' + v.rev + ' \u00b7 ' + fullLbl;
      a.dataset.rev = v.rev;
      a.className = v.rev === viewingRev ? 'on' : '';
      a.onclick = () => openRev(v.rev, fullLbl);
      histList.appendChild(a);
    }
  }
  async function openRev(rev, lbl) {
    // guardDirty covers a dirty grub, page, or memory in one place (see
    // 20-state.js): it flushes what it can and only asks when the flush
    // still leaves something unsaved.
    if (!(await guardDirty())) return;
    const want = current, wasMode = mode, my = openNext();
    if (!want) return;
    let d = null;
    try {
      const r = await busyFetch(wasMode === 'know'
        ? api + '/know-read-at?key=' + encodeURIComponent(want) + '&rev=' + rev
        : api + '/page-source-at?name=' + encodeURIComponent(want) + '&rev=' + rev);
      if (my !== openSeq || current !== want || mode !== wasMode) return;
      if (!r.ok) {
        st('revision load failed' + await errText(r), false);
        // prune-hist coalesces revisions inside its window on every save, so
        // a chip the pane still lists can genuinely be gone. Resync the list
        // instead of leaving a chip that will fail forever.
        if (r.status === 404) loadHistory();
        return;
      }
      d = await r.json();
    } catch {
      if (my === openSeq && current === want && mode === wasMode) st('revision load failed (network)', false);
      return;
    }
    if (my !== openSeq || current !== want || mode !== wasMode) return;
    viewingRev = rev;
    // restore under the REVISION's own kind. Memories carry no kind at all
    revKind = wasMode === 'know' ? null : (d.kind === 'index' ? 'md' : d.kind);
    dirty = false;
    src.value = d.body;
    src.readOnly = true;
    render(); sync();
    histView.hidden = false;
    for (const a of histList.children)
      a.className = +a.dataset.rev === rev ? 'on' : '';
    st('viewing ' + (lbl || 'an earlier version') + ' \u00b7 read-only');
    if (wasMode !== 'know' && CONTENT()) refreshPreview();
  }
  $('hback').onclick = () => {
    exitRev();
    if (mode === 'know') openKnow(current); else openPage(current);
  };
  $('hrestore').onclick = async () => {
    if (viewingRev === null) return;
    const rev = viewingRev;
    if (mode === 'know') {
      exitRev();
      // the dedicated restore route re-imports the revision's OWN tags via
      // %import, so the tag set that rev actually held comes back with it
      const r = await mutate(api + '/know-restore-rev?key=' + encodeURIComponent(current) +
        '&rev=' + rev);
      if (!r.ok) { st('restore failed' + await errText(r), false); return; }
      knowGen++;
      await openKnow(current);   // repaints body + tags from the restored entry
      st('restored that version as the newest revision');
      loadHistory();
      return;
    }
    const kind = revKind;
    exitRev();
    dirty = true;          // the historical body is now an unsaved local edit
    await save(kind);      // under the revision's OWN kind, not the current select
    // save() reports its own failures and leaves dirty SET on every path
    // that did not durably hold the body — do not paint success over that
    if (!dirty) st('restored that version as the newest revision');
    loadHistory();
  };

  async function renameKnowTo(from, newName) {
    const r = await mutate(api + '/know-move?from=' + encodeURIComponent(from) +
      '&to=' + encodeURIComponent(newName));
    if (!(r.ok || r.offline)) {
      st('rename failed' + await errText(r), false);
      return false;
    }
    // the body is already in the editor. Rename in place, no refetch
    knowGen++;
    const k = knowKeys.find((x) => x.key.replace(/^\//, '') === from);
    if (k) k.key = newName;
    tabsRemap('know', from, newName);
    if (mode === 'know' && current === from) setOpen(newName, { readOnly: true });
    renderKnowChips();
    renderKnowTree();
    st('renamed to ' + newName);
    return true;
  }

  $('mv').onclick = async () => {
    if (viewingRev !== null) { st('viewing rev ' + viewingRev + ' — use restore', false); return; }
    if (curFolder) { moveFolder(curFolder); return; }
    if (nameable()) { nameFirst(); return; }
    if (!current) { st('open something first', false); return; }
    if (mode !== 'know') { askMovePage(current); return; }
    let seed = current;
    for (;;) {
      const typed = await askName('Rename memory', seed, 'Rename', true);
      if (!typed) return;
      const newName = realName(typed).name;
      if (newName === current) return;
      if (await renameKnowTo(current, newName)) return;
      // the server refused this name — loop back into askName seeded with
      // it, so the retry is an edit, not a full retype
      seed = newName;
    }
  };
  //  move or rename a page, open or not: the page menu (#mv) for the open
  //  one, the tree's menu (34-treemenu.js) for any. Only the page in front
  //  reopens, under its new name, and only when it is the one that moved.
  // Move or rename on a page not saved yet: the name its first save will
  // use, a name the user gave, so the page does not go to the Inbox. Its
  // autosave waits while the question is open. A save already on the wire
  // is let land first: under an Inbox name it is then moved, never made a
  // second time under the typed one.
  //  Only a page that can be written: the locked tab of a failed open
  //  (tabBlank, 21-tabs.js) shows a name and no page, and gets nothing.
  const nameable = () => !current && mode !== 'know' && !grubPath && docFront() && !pname.readOnly;
  async function nameFirstApply(t, rn) {
    await savesSettled(false);
    if (activeTab === t && pageHere()) {
      if (current === null) {
        drawnNames.delete(pname.value.trim());
        newRn = rn;
        if (t) t.startRn = rn;
        setOpen(null, { shown: rn.name });
        //  a page started from its name (tabStart) is known by it in the
        //  strip, the address and the saved tabs: they follow at once
        if (t.start) {
          t.start = rn.name;
          history.replaceState(null, '', '/apps/lattice/app?name=' + encodeURIComponent(rn.name));
        }
        tabsChanged();
        st('named ' + (rn.dname || rn.name));
      } else if (rn.name !== current || !sameDnames(current, rn)) {
        const mv = await movePage(current, rn.name, rn);
        if (mv) st('renamed to ' + (rn.dname || rn.name) + (mv.offline ? ' offline' : ''));
      }
    }
    if (dirty && activeTab === t) autosave();
  }
  async function nameFirst() {
    const t = activeTab;
    clearTimeout(autoTimer);
    const curVal = pname.value.trim();
    const typed = await askName('Document title', curVal ? displayPath(curVal) : '', 'Rename', true);
    if (typed) {
      await nameFirstApply(t, realName(typed));
      return;
    }
    if (dirty && activeTab === t) autosave();
  }
  async function askMovePage(from) {
    const shown = displayPath(from);
    let seed = shown;
    for (;;) {
      const typed = await askName('Rename document', seed, 'Rename', true);
      if (!typed) return;
      const rn = realName(typed);
      const newName = rn.name;
      // same path with a display name change (or clearing one) is still a rename
      if (newName === from && sameDnames(from, rn)) return;
      const mv = await movePage(from, newName, rn);
      if (mv) {
        const sameDir = (from.includes('/') ? from.slice(0, from.lastIndexOf('/')) : '')
          === (newName.includes('/') ? newName.slice(0, newName.lastIndexOf('/')) : '');
        st((sameDir ? 'renamed to ' : 'moved to ') + (rn.dname || newName) + (mv.offline ? ' offline' : ''));
        if (mode !== 'know' && !grubPath && (current === from || current === newName))
          openPage(newName);
        return;
      }
      // movePage already reported the cause: loop back into askName seeded
      // with the rejected name
      seed = typed;
    }
  }
