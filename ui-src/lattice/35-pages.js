  // ── open / new / save ────────────────────────────────────────────────────
  const setFolderCtx = (name) =>
    { folderCtx = name.includes('/') ? name.slice(0, name.lastIndexOf('/')) : ''; };

  // Opening a page should cost nothing. Three tiers, cheapest first:
  //   1. seen this session -> pageCache has the rendered answer: 0 requests.
  //   2. body came with the tree dump -> paint the editor NOW, then fetch
  //      render=1 only to fill in `share` and the preview.
  //   3. no body (oversized page, or a tree we never loaded) -> render=1.
  //      A page the tree lists without a body (the dump leaves out bodies
  //      over 256 KB) reads the body alone first (plain page-source) and
  //      paints it as in 2, then render=1.
  // History and backlinks stay lazy on panel expand. They were 2 more ~2s
  // round-trips paid on every open whether or not anyone looked at them.
  // Which open is current. Opening a page is an explicit user act, so the ONLY
  // reason to discard a landed response is that the user opened something else
  // while it was in flight, not that the editor was dirty, and not that
  // `current` had not been set yet. Guarding on those meant an explicit open
  // was silently dropped. After an unsaved edit, clicking another file did
  // nothing, and a page absent from the local tree never applied at all.
  // openKnow and openGrub take a number from the same sequence, and so does
  // a tab switch (21-tabs.js), so any later open supersedes this one.
  //
  // Answers false when the open failed with nothing painted, which the tab
  // model tells apart from an open that a later one superseded.
  let openSeq = 0;
  // drawerSeq (13-frame.js) when the latest open began: applyPage puts the
  // drawers away only if none was opened since
  let openDrawers = 0;
  // the next open's number. Whatever an open before it still owed the
  // loading line (busy, 10-shell.js) is let go with it: a later open, a
  // tab switch and a blank page all supersede it.
  // `bg`: an open the user did not ask for (a refresh found the page
  // changed) leaves the drawers as they are, or it shuts one just opened
  function openNext(bg) { busyEnd('open'); openDrawers = bg ? -1 : drawerSeq; return ++openSeq; }
  //  `start`: the open is the user going to a name (a link, an Outgoing
  //  row, the address, quick open, the tree), so a page not written yet
  //  is started (tabStart). A same-tab reopen of the page already shown
  //  (History's back, Show theirs, the edit lock) starts nothing, and a
  //  page that vanished elsewhere fails to open as it always has.
  async function openPage(name, start = false, bg, startRn = null) {
    if (!linkOf(name) && !validName(name)) {
      const w = wikiTarget(name);
      if (w) {
        name = w.name;
        if (!startRn && (w.dname || w.dnames)) startRn = w;
      }
    }
    // guardDirty covers a dirty grub, page, or memory in one place (see
    // 20-state.js): it flushes what it can and only asks when the flush
    // still leaves something unsaved.
    if (!(await guardDirty())) return false;
    const my = openNext(bg);
    // leaving grub mode: clear the flag or the save button would keep writing
    // to the grub while the editor shows a page
    grubPath = null; grubShip = null; grubRev = null; grubUnsure = null; grubLoading = false;
    // and knowledge mode: search results and the comments inbox open pages
    // from know mode, and a stale mode routed the next save to /know-save —
    // a new memory named after the page, while the page kept its old body
    if (mode === 'know') setMode('pages');
    src.readOnly = false;
    setFolderCtx(name);
    // the queue outranks every other tier. A queued edit is the newest truth
    // for this page whether or not the ship is reachable right now
    const q = await offGet(name);
    if (q) {
      const d = { body: q.body, kind: q.kind, rev: qBase(q), share: 'private' };
      applyPage(name, d, true);
      snapPage(name, d);
      return true;
    }
    // a link reads live from its host every time (the spec's rule), so the
    // session cache never answers for one
    const hit = !linkOf(name) && pageCache.get(name);
    if (hit) {
      // a content page's preview paints locally, as a painted open's does
      // first. The ship's render in the cache is a whole reader document,
      // and loading it into the frame was most of a tab switch: 50 ms
      // against 25 for the local paint.
      const local = ['md', 'gmi', 'html', 'text'].includes(hit.kind);
      applyPage(name, local ? { ...hit, html: undefined } : hit, local);
      //  this window's own cache: its rev is the one its text was read or
      //  saved at, so saves may claim it. That read is the one a painted
      //  open waits for, so it ends the wait: an open left behind by a
      //  quicker one caches its read without getting there, and saves
      //  then sat out the whole 15 s.
      curRev = isRev(hit.rev) ? hit.rev : null;
      shipText.set(name, hit.body);
      freshPending.delete(name);
      snapPage(name, hit);
      return true;
    }
    const node = nodes.find((n) => n.page && n.path === name);
    const painted = !!node && typeof node.body === 'string';
    // the render=1 read below brings the page's sensitive flag, so the
    // Page tab's checkbox waits for it rather than asking on its own
    // (66-share.js refreshSensitive). Whatever way the read ends, the
    // checkbox is settled once it has.
    if (!linkOf(name)) sensWait = name;
    try { return await openRead(name, my, node, painted, start, startRn); }
    finally {
      if (sensWait === name) {
        sensWait = null;
        if (current === name && !curFolder) refreshSensitive(name);
      }
    }
  }
  // The loading line runs while the ship's answer is still owed to the
  // eye: an open with nothing painted, or a painted one whose preview only
  // the ship renders (hoon, noun and the other computed kinds). A painted
  // content page already shows all of itself, so its upgrade fetch runs
  // unmarked. The status names an unpainted open only once it is slow, so
  // a quick one does not flash the spinner either.
  async function openRead(name, my, node, painted, start, startRn) {
    const owed = !painted || !['md', 'gmi', 'html', 'text'].includes(node.kind);
    const end = owed ? busy('open') : null;
    const late = painted ? 0
      : setTimeout(() => { if (my === openSeq) stWork('opening ' + name + '\u2026'); }, BUSY_MS);
    // a big page's plain read paints the body before render=1 lands. For
    // a content kind that paint is the whole page, so the wait the user
    // sees is over there, as it is for a painted open
    const bodyShown = (kind) => {
      clearTimeout(late);
      if (end && ['md', 'gmi', 'html', 'text'].includes(kind)) end();
    };
    try { return await openReadRun(name, my, node, painted, bodyShown, start, startRn); }
    finally { if (end) end(); clearTimeout(late); }
  }
  async function openReadRun(name, my, node, painted, bodyShown, start, startRn) {
    // `quiet`: the render=1 request below carries the preview and the error
    // report, so painting must not also fire refreshPreview/checkErrors.
    if (painted) {
      applyPage(name, node, true);
      //  the tree dump's copy may be older than the ship's: saves wait for
      //  the read below before they claim a rev (freshPending)
      freshPending.set(name, { body: node.body, at: Date.now() });
      // snapshot NOW, not only after the render fetch below. The snapshot is
      // what a bare launch (the PWA) resumes from, and a session that ends
      // during the fetch would otherwise remember nothing. The fetch's
      // snapPage upgrades this with the rendered html when it lands.
      snapPage(name, node);
    }
    // What the editor shows as the fetch leaves. When `painted`, the open has
    // already visibly happened and the fetch below is an UPGRADE (share, the
    // rendered html) — not the open itself.
    //
    // When NOT painted (a body the dump did not carry), the user just clicked
    // and nothing changed on screen — on a slow pier that silence lasts
    // seconds and reads as a dead click. openRead says the open is
    // happening once it is slow; every exit below replaces that status.
    let fromUrl = null;
    if (!painted) {
      // commit the address NOW, before the fetch. A reload mid-open (the
      // service-worker takeover) must resume THIS page. Painted opens already
      // set the address synchronously via applyPage; this fetch lands seconds
      // later on a slow pier, and until it did the address still named the
      // page open before the click, so a reload resumed the wrong document.
      // Remember the old address so a FAILED open puts it back: without that,
      // a reload after a 404 would strand on the bad name instead of resuming
      // the document the editor is still showing.
      fromUrl = location.pathname + location.search;
      history.replaceState(null, '', '/apps/lattice/app?name=' + encodeURIComponent(name));
      // An oversized page (the dump leaves out bodies over 256 KB) waited
      // for render=1 before the editor showed anything, and the ship's
      // render is most of that answer: about 7 s of 8 for a 1.5 MB md
      // page, against 1 s for its plain read. So read the body alone first
      // and paint it as a painted open does. render=1 below is then the
      // same upgrade it is there. A link reads from its host, and a failed
      // plain read leaves the open to render=1 as before. So does a page
      // the tree does not list (a tree not loaded yet, a page made
      // elsewhere): its size is unknown, and a small page must keep
      // costing one request.
      if (node && !linkOf(name)) {
        const b = await bodyRead(name);
        if (my !== openSeq) return;
        if (b) {
          // the upgrade's read goes out before the paint, whose layout of
          // the big body holds the main thread for a second or so. srcRead
          // shares it with the await below.
          srcRead(name).catch(() => {});
          painted = true;
          applyPage(name, b, true);
          curRev = isRev(b.rev) ? b.rev : null;   // a fresh read: its rev may be claimed
          shipText.set(name, b.body);
          snapPage(name, b);
          bodyShown(b.kind || node.kind);
        }
      }
    }
    //  undo the speculative address on a failed open, but only if no later
    //  open has run meanwhile (that one owns the address now, so leave it).
    const unwind = () => { if (fromUrl && my === openSeq) history.replaceState(null, '', fromUrl); };
    const shown = src.value;
    let d = null, gen = -1;
    try {
      gen = sensGen;
      const r = await srcRead(name);
      // a link whose host did not answer: its badge from now, and the last
      // copy read, which the ship sends its owner along with the failure.
      // Shown locked (linkStale): a save from it would claim a rev the host
      // may have moved past, and there is no host to save to anyway.
      if (r.status === 504 && linkOf(name)) {
        linkSeen(name, false);
        let j = null;
        try { j = await r.json(); } catch {}
        if (my !== openSeq) return;
        const why = (j && j.error) || linkOf(name).host + ' is unreachable or no longer shares this page';
        if (j && j.cached && typeof j.cached.body === 'string') {
          linkStale.add(name);
          applyPage(name, j.cached);
          st(why + '. Showing the last copy read, read-only', false);
          return true;
        }
        if (painted) return true;
        st('open failed: ' + why, false); unwind();
        return false;
      }
      if (!r.ok) {
        //  no fresh read is coming: saves stop waiting for one
        freshPending.delete(name);
        if (painted) return true;
        //  not written yet: a page of this ship the ship has no page for
        if (start && r.status === 404 && my === openSeq && await startable(name) && my === openSeq && tabStart(name, startRn))
          return true;
        st('open failed' + await errText(r), false); unwind();
        return my === openSeq ? false : undefined;
      }
      d = await r.json();
    } catch {
      freshPending.delete(name);
      if (painted) return true;
      st('open failed', false); unwind();
      return my === openSeq ? false : undefined;
    }
    // the ship's flag as of this read replaces the kept one, unless a
    // write of ours (a toggle, a move, a delete) went out since it was sent
    if (typeof d.sensitive === 'boolean' && sensGen === gen) sensKnown.set(name, d.sensitive);
    if (typeof d.kept === 'boolean') keptKnown.set(name, d.kept);
    // a later openPage supersedes this one. Anything else still applies
    if (my !== openSeq) {
      // ...but it is still the ship's answer for this page, so a switch
      // back to it need not ask again. Remembered only when it holds the
      // body the tree holds, the text a painted open would show anyway:
      // a save from here since then patched the tree (patchLocal), and
      // this older answer then stays out of the cache.
      const nd = nodes.find((n) => n.page && n.path === name);
      if (!d.link && !pageCache.has(name) && nd && !nd.link && nd.body === d.body
          && !(typeof nd.rev === 'number' && nd.rev > d.rev)) pageCache.set(name, d);
      return;
    }
    // a live read: the badge, the lock on a last-known copy and a conflict
    // latched on this link all end here
    if (d.link) { linkSeen(name, true); linkStale.delete(name); linkCf.delete(name); }
    // An upgrade of an ALREADY-PAINTED open must never clobber keystrokes
    // typed while it was in flight. On a busy pier this fetch lands many
    // seconds after the paint, and it carries the PRE-edit body: applying it
    // replaced what you just typed, and the next autosave wrote that stale
    // text back over the good save. The editor ate work the ship had.
    //
    // Compared by TEXT, not by `dirty`: autosave clears dirty inside this very
    // window, which is how the old dirty-guards kept failing to catch it.
    // The !painted arm stays unconditional on purpose — there the fetch IS the
    // open, and an explicit open must always land (see the head comment).
    // The flag is not the body, though: the comments switch takes it from
    // this answer whatever was typed meanwhile, or it stays unknown.
    const wrEd = wrLive() && wr.editing && wr.editing();
    if (painted && (src.value !== shown || dirty || wrEd)) {
      if (current === name && typeof d.comments === 'boolean') cmtShow(name, d.comments);
      //  typed on the paint, or actively editing a cell: settle without remounting
      reconcileFresh(name, shown, d);
      return true;
    }
    // Cache and snapshot BELOW the guards, not above. A stale or superseded
    // response that reached the cache here poisoned it with the pre-edit body:
    // the guard protected the editor but not the cache, so switching away and
    // back repainted the old text — the same data loss through a different
    // door. Only a response that is actually applied may be remembered.
    if (!d.link) pageCache.set(name, d);
    snapPage(name, d);
    const keepErr = painted && current === name && d.body === shown && d.kind === curKind && !!status.style.color;
    applyPage(name, d, false, keepErr);
    return true;
  }
  // a page's body without the render (page-source, no render=1): what a
  // painted open shows, or null
  //  `o.gone` is set when the ship did not answer, as against one that
  //  said no (a page deleted elsewhere)
  const bodyRead = async (name, o = {}) => {
    try {
      const r = await tfetch(api + '/page-source?name=' + encodeURIComponent(name), {}, o.ms || 20000);
      if (shipGone(r)) { o.gone = true; return null; }
      if (!r.ok) return null;
      const d = await r.json();
      if (typeof d.body !== 'string' || d.link) return null;
      return { body: d.body, kind: d.kind, rev: d.rev, share: d.share, comments: d.comments };
    } catch { o.gone = true; return null; }
  };
  function applyPage(name, d, quiet, keepErr) {
    if (name !== current) writerNewDoc();
    shipDoc = null;      // the ship's render on show was another document's
    curFolder = null;
    setCtlLabels();
    setOpen(name, { readOnly: true, kind: d.kind,
      url: '/apps/lattice/app?name=' + encodeURIComponent(name) });
    curKind = d.kind;
    //  a quiet paint comes from a cache or a tab's snapshot, whose rev may
    //  be older than its text: no claim is made from it. The read that
    //  follows (or the next save's answer) sets the rev saves claim.
    curRev = quiet || !isRev(d.rev) ? null : d.rev;
    //  the offline queue may claim it all the same (paintRev)
    //  a paint with no rev (a tab's snapshot of a page not read fresh yet)
    //  leaves what was known: that rev may be a little old for this text,
    //  and the queue's claim only costs a kept copy for it, not their edit
    if (isRev(d.rev)) paintRev.set(name, d.rev);
    if (quiet) shipText.delete(name); else { shipText.set(name, d.body); freshPending.delete(name); }
    refreshTexButton();
    src.value = d.body;
    dirty = false;
    // A fresh editor state begins here. everTyped answers "did the user type
    // since this view was established?" for boot's reconcile guard; carrying
    // it across a navigation would mark every later untouched page as touched.
    everTyped = false;
    render(); syncSoon();
    markCurrent();
    if (!keepErr) st(d.kind + ' · rev ' + d.rev);
    exitRev();
    // after exitRev, which unlocks: a link with a read grant, or one shown
    // from its last-known copy, stays locked (30-tree.js linkRO). The tab
    // restore comes through here too.
    src.readOnly = linkRO(name);
    paintLock();         // and read-only while another window edits it
    paintCas();
    resetPanels();
    showShare(d.share || 'private');
    cmtShow(name, d.comments);
    cerr.textContent = '\u00a0'; cerr.className = 'ok';
    //  a tex page's server render is its SOURCE as escaped text, because the
    //  ship has no LaTeX and is not getting one. The local conversion is the
    //  only true render, and it arrives first, so letting the ship's answer
    //  land here would overwrite a rendered document with its own source.
    //  ...and through the same fit wrapper the local paint uses: the frame
    //  is sized to its content by a reporter inside the document, and the
    //  ship's render has none. Written verbatim it replaced the fitted local
    //  paint a moment later, and the frame scrolled itself again with the
    //  engine's native (light) bar. Every screenshot taken before this answer
    //  landed looked fixed; the one the user looks at is after it.
    //  ...except an md page with task boxes this viewer may tick: the
    //  ship renders its boxes disabled, and this answer lands after the
    //  local paint, so a page opened in Read (the daily journal from its
    //  button) showed dead boxes. The local paint carries their lines.
    //  A link to a page not written yet is marked in it (shipPaint).
    if (typeof d.html === 'string' && d.kind !== 'tex' && !(taskLive() && hasTask(d.body)) && !(d.kind === 'md' && outsideOn(name))) shipPaint(d);
    else if (!quiet) refreshPreview();
    // A quiet open is the COMMON one: the tree dump already carried the body,
    // so the editor painted instantly and the render=1 fetch is an upgrade.
    // refreshPreview is suppressed there to avoid a second render — but that
    // left the PREVIEW alone on the pier, still showing the document you just
    // navigated away from until the fetch landed. That is the "previews are
    // slow" report: the editor was never slow, the pane beside it was.
    // Paint locally now; the fetch still corrects it when it arrives.
    else paintLocal();
    if (!CONTENT() && !quiet) checkErrors();
    drawersCloseSince(openDrawers);
  }

  // blankPage: the editor reset a new page starts from. Nothing named is
  // open, the field (where shown) is editable, and `into` is the folder an
  // upload or a save lands in. A page is never written in memory mode: the
  // autosave there goes to /know-save, so a memory in front leaves it first.
  // A new page is markdown, whatever kind was open before: save() takes
  // the picker's kind for a page that has none yet.
  function blankPage(into) {
    if (mode === 'know') setMode('pages');
    openNext();          // an open still in flight must not land over this
    writerNewDoc();
    folderCtx = into || '';
    curFolder = null;
    curKind = null;
    pkind.value = 'md';
    refreshTexButton();
    exitGrub();
    exitRev();
    setCtlLabels();
    setOpen(null, { shown: into ? into + '/' : '', url: '/apps/lattice/app' });
    src.value = '';
    dirty = false;
    everTyped = false;   // a new file is a fresh editor state, like applyPage
    render();
    renderTree();
    st('new page, just write');
    prevBlank();
    showShare('private');
    cerr.textContent = '\u00a0'; cerr.className = 'ok';
  }

  // ── new page ─────────────────────────────────────────────────────────────
  //  A new page asks nothing. It has no name until its first save, which
  //  draws one in the Inbox (inboxName, save()). An empty one is never
  //  written. A name the user types always wins.
  const inboxName = (d = new Date()) => {
    const p = (n, w = 2) => String(n).padStart(w, '0');
    return 'inbox/' + d.getFullYear() + '-' + p(d.getMonth() + 1) + '-' + p(d.getDate())
      + '-' + p(Math.floor(Math.random() * 10000), 4);
  };
  //  newBlank: the strip's + and a group's + (newTab, a tab of its own),
  //  the Files toolbar, the phone bar and the desktop's Ctrl+N (the front
  //  document, after guardDirty). The cursor goes to the body. `kind` is
  //  the folder dialog's pick when its name was left empty (newFile).
  async function newBlank({ newTab = false, kind = 'md', into = '' } = {}) {
    if (newTab) await openIn('page', '', { newTab: true });
    else if (!(await docTab()) || !(await guardDirty())) return;
    else blankPage(into);
    if (!activeTab || activeTab.kind !== 'page' || activeTab.key || current !== null) return;
    if (kind !== 'md') {
      pkind.value = kind;
      paintPath();
      refreshTexButton();
      if (isRich(kind)) { if (!(await writerBlank(kind))) return; }
      else if (kind === 'scad') { if (!(await scadBlank())) return; }
      else render();
    }
    if (!isRich(kind)) src.focus();
  }

  // ── visual + New document-type popover ───────────────────────────────────
  // Prominent Google-style popover anchored to the + New button: lists every
  // document type with its icon, human-readable name, and extension in
  // parentheses, plus folder and template creation.
  let newMenuEl = null;
  let newMenuAnchor = null;
  function closeNewMenu(refocus = false) {
    if (!newMenuEl) return;
    newMenuEl.remove();
    newMenuEl = null;
    const a = newMenuAnchor;
    newMenuAnchor = null;
    if (a) {
      a.setAttribute('aria-expanded', 'false');
      if (refocus && a.isConnected) a.focus();
    }
  }
  function openNewMenu(anchor, { newTab = false, into = '' } = {}) {
    if (typeof closeUploadMenu === 'function') closeUploadMenu(false);
    if (newMenuEl && newMenuAnchor === anchor) { closeNewMenu(true); return; }
    closeNewMenu(false);
    const m = document.createElement('div');
    m.id = 'newmenu';
    m.className = 'dtmenu newpop';
    m.setAttribute('role', 'menu');
    m.setAttribute('aria-label', 'Create new');
    let lastGroup = '';
    for (const d of DOC_TYPES) {
      if (d.group !== lastGroup) {
        lastGroup = d.group;
        const g = document.createElement('div');
        g.className = 'newgrp';
        g.setAttribute('role', 'presentation');
        g.textContent = d.group;
        m.append(g);
      }
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'newopt';
      b.setAttribute('role', 'menuitem');
      b.dataset.newKind = d.kind;
      const ic = document.createElement('span');
      ic.className = 'newic newic-' + d.icon;
      ic.innerHTML = ico(d.icon);
      const lbl = document.createElement('span');
      lbl.className = 'newlbl';
      const nm = document.createElement('span');
      nm.className = 'newname';
      nm.textContent = d.name;
      const ext = document.createElement('span');
      ext.className = 'newext';
      ext.textContent = '(.' + d.ext + ')';
      lbl.append(nm, ' ', ext);
      b.append(ic, lbl);
      b.onclick = () => { closeNewMenu(false); newBlank({ newTab, kind: d.kind, into }); };
      m.append(b);
    }
    const sep = document.createElement('div');
    sep.className = 'newsep';
    sep.setAttribute('role', 'separator');
    m.append(sep);
    for (const [act, icon, name, run] of [
      ['folder', 'fplus', 'New Folder', () => newFolder()],
      ['template', 'tpl', 'From Template\u2026', () => newFromTemplate()],
    ]) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'newopt newact';
      b.setAttribute('role', 'menuitem');
      b.dataset.newAct = act;
      const ic = document.createElement('span');
      ic.className = 'newic';
      ic.innerHTML = ico(icon);
      const nm = document.createElement('span');
      nm.className = 'newname';
      nm.textContent = name;
      b.append(ic, nm);
      b.onclick = () => { closeNewMenu(false); run(); };
      m.append(b);
    }
    m.onkeydown = (e) => {
      const bs = [...m.querySelectorAll('button[role=menuitem]')];
      const i = bs.indexOf(document.activeElement);
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        bs[(i + (e.key === 'ArrowDown' ? 1 : bs.length - 1)) % bs.length].focus();
      } else if (e.key === 'Home') {
        e.preventDefault();
        if (bs[0]) bs[0].focus();
      } else if (e.key === 'End') {
        e.preventDefault();
        if (bs.length) bs[bs.length - 1].focus();
      } else if (e.key === 'Escape' || e.key === 'Tab') {
        e.preventDefault();
        closeNewMenu(true);
      }
    };
    m.style.visibility = 'hidden';
    document.body.append(m);
    const r = anchor ? anchor.getBoundingClientRect() : { left: 16, bottom: 48, top: 12 };
    const w = m.offsetWidth, h = m.offsetHeight;
    let top = r.bottom + 6;
    if (top + h > innerHeight - 8) top = Math.max(8, r.top - h - 6);
    const left = Math.max(8, Math.min(r.left, innerWidth - w - 8));
    m.style.left = Math.round(left) + 'px';
    m.style.top = Math.round(top) + 'px';
    m.style.visibility = '';
    newMenuEl = m;
    newMenuAnchor = anchor || null;
    if (anchor) anchor.setAttribute('aria-expanded', 'true');
    const first = m.querySelector('button[role=menuitem]');
    if (first) first.focus();
  }
  addEventListener('mousedown', (e) => {
    if (newMenuEl && !newMenuEl.contains(e.target)
      && (!newMenuAnchor || !newMenuAnchor.contains(e.target))) closeNewMenu(false);
  }, true);
  addEventListener('keydown', (e) => {
    if (newMenuEl && e.key === 'Escape') { e.preventDefault(); closeNewMenu(true); }
  });
  // Ctrl+Alt+N (Cmd+Option+N on macOS): capture a blank markdown page straight
  // to the inbox. Capture phase on window so vim/editors do not swallow it;
  // e.code catches macOS Option+N which otherwise reports a dead-key character.
  addEventListener('keydown', (e) => {
    if (!(e.ctrlKey || e.metaKey) || !e.altKey || e.shiftKey) return;
    if (e.code !== 'KeyN' && String(e.key || '').toLowerCase() !== 'n') return;
    e.preventDefault();
    closeNewMenu(false);
    if (typeof closeUploadMenu === 'function') closeUploadMenu(false);
    newBlank();
  }, true);
  //  a name a page can be started under when the ship answers 404 for it
  //  (tabStart): one it takes as it is, so the page made is exactly the
  //  linked name, no folder or link, and never a memory's key. The memory
  //  list is read first when it has not been (a request at the click,
  //  none at start). Unread, nothing is started.
  const startable = async (name) => {
    if (!validName(name) || linkOf(name) || nodes.some((n) => !n.page && n.path === name)) return false;
    if (!knowHave) await loadKnow();
    return knowHave && !knowEntry(name);
  };
  //  startNamed: a blank page with its name already set and nothing
  //  written, as a missing journal day starts. Its first save makes it.
  function startNamed(name, rn = null) {
    blankPage('');
    newRn = rn && (rn.dname || rn.dnames) ? rn : null;
    setFolderCtx(name);
    setOpen(null, { shown: name });
  }

  //  newFile: the + on a tree folder and the tree menu's New page here.
  //  Choosing a folder is a decision already, so these keep the one name
  //  and kind dialog, seeded with the folder. Its name is optional: left
  //  empty, or as the untouched folder, the page is a capture of the kind
  //  picked there, and lands in the Inbox when it has text.
  //
  //  focusName false is boot and the tab model landing on an empty page.
  //  That must not be interrupted by a dialog, and they are the callers that
  //  say so: a plain reset, nothing asked.
  function newFile(into, focusName = true) {
    if (!focusName) return blankPage(into);
    (async () => {
      //  a folder's + pre-fills that folder. The toolbar's New page has no
      //  dialog any more (newBlank), so an empty `into` seeds nothing.
      const seed = into ? into.replace(/\/+$/, '') + '/' : '';
      const picked = await askNameKind('page name (e.g. notes/todo)', seed,
        'create', pkind.value, false, true);
      if (!picked) return;
      if (!picked.name || picked.name + '/' === seed) return newBlank({ kind: picked.kind });
      return createPage(picked.name, picked.kind);
    })();
  }
  //  typedPage: the page a typed name makes, {rn, kind}, or null when it
  //  has nothing to go by. The outer slashes go. A typed extension still
  //  wins, because typing notes/todo.md and being given a page called
  //  "todo.md" would be absurd. The table is EXT_KIND in 30-tree.js, the
  //  same one the uploader files by. Quick open's Create row asks it too.
  function typedPage(typed, kind = 'md') {
    let name = String(typed || '').trim().replace(/^\/+|\/+$/g, '');
    const dot = name.lastIndexOf('.');
    const ext = dot > 0 ? extKind(name.slice(dot + 1)) : null;
    if (ext) { kind = ext; name = name.slice(0, dot); }
    const rn = realName(name);
    return rn && { rn, kind };
  }
  //  createPage: a page with a name the user gave, written at once. Quick
  //  open's Create row (26-palette.js) makes its page here too.
  async function createPage(typed, kind = 'md') {
    const tp = typedPage(typed, kind);
    if (!tp) return;
    //  reset the editor only once the create is confirmed, so a cancel
    //  leaves the open page exactly as it was. Under a tool tab the page
    //  gets a document tab of its own first (docTab, 21-tabs.js).
    if (!(await docTab())) return;
    //  the field is seeded with the REAL path; the typed leaf, when it was
    //  not a valid path, rides to save() as the display name
    const { rn } = tp;
    const name = rn.name;
    kind = tp.kind;
    blankPage(name.includes('/') ? name.slice(0, name.lastIndexOf('/')) : '');
    newRn = rn;
    pkind.value = kind;
    if (isRich(kind) && !(await writerBlank(kind))) return;
    if (kind === 'scad' && !src.value.trim() && !(await scadBlank())) return;
    //  blankPage above left nothing open; this names the buffer, and
    //  setOpen's event repaints the labels
    setOpen(null, { shown: name });
    //  Show it in the tree NOW, pulsing, before the ship has agreed. The
    //  write is a pier round trip and the tree sitting unchanged through it
    //  reads as nothing having happened. The pulse is the honest part: it
    //  says recorded, not yet confirmed. Cleared on success, and the row is
    //  dropped on failure so a page that does not exist is never left there.
    const already = nodes.some((n) => n.page && n.path === name);
    if (!already) { addTreeNode(name, kind, true); applyDnames(rn); snapTree(); renderTree(); }
    //  the button says create, so write the page here. Naming the buffer
    //  and leaving it unwritten read as a create that did nothing. save()
    //  owns the whole create: 409, the offline queue, the tree patch and
    //  the url, so this must not reimplement any of it.
    //  queued behind another save, the create has not happened yet: the
    //  row keeps pulsing, and save() settles it when the create runs
    const queued = (await save()) === 'queued';
    if (!already && !queued) {
      //  save() sets `current` on any outcome it considers a success,
      //  including a queued offline write, which IS a success here.
      if (current === name) setTreePending(name, false);
      else { dropTreeNodes(name); snapTree(); renderTree(); }
    }
    src.focus();
  }
  //  createNamed: createPage after guardDirty, for a road that has not
  //  asked already (quick open's Create, 26-palette.js). Unsaved text in
  //  front is saved first, or asked about, never dropped.
  async function createNamed(name, kind) { if (await guardDirty()) return createPage(name, kind); }
  //  for the browser suites, which cannot reach this scope: a named page
  //  made at once, as the folder dialog makes it, and one started as the
  //  brief button starts a journal day, after the same guard
  window.latCreate = createNamed;
  window.latStartNamed = async (name) => {
    if ((await docTab()) && (await guardDirty())) startNamed(name);
  };

  async function newFolder() {
    // a server-side rejection (colliding with an existing page, say) used to
    // leave nothing to retype into: the dialog already closed the moment the
    // typed name passed client-side validName(). Loop back into askName
    // instead, seeded with the name that just failed, so the fix is an edit
    // rather than a full restart.
    let seed = folderCtx ? folderCtx + '/' : '';
    for (;;) {
      const typed = await askName('folder name (e.g. notes or notes/sub)', seed, 'create');
      if (!typed) return;
      const rn = realName(typed);
      const name = rn.name;
      const r = await mutate(api + '/folder-new?name=' + encodeURIComponent(name) + dnameQ(rn));
      if (r.ok || r.offline) {
        st(r.offline ? 'folder created offline' : 'folder created');
        addFolderNodes(name);
        applyDnames(rn);
        snapTree();
        renderTree();
        return;
      }
      st('folder failed' + await errText(r), false);
      seed = typed;
    }
  }

  //  The three steps save() and autosave() both owe. They are two policies
  //  over one protocol: what genuinely differs (a name to validate, 409 and
  //  the create branch on one side, the debounce and the know branch on the
  //  other) stays in each arm, and the bookkeeping that must never drift
  //  between them lives here.

  //  a save arriving mid-flight only set savePending: the save itself, to
  //  run again (an explicit save with the kindOverride it wanted, or a
  //  memory save), or bare `true` for an autosave. A re-run that forgot the
  //  kind and fell back to autosave's curKind/pkind guess is how a
  //  restore's revision kind used to vanish. And `true` for an explicit
  //  save made it an autosave, which does nothing for a page or memory not
  //  yet named: a Save clicked while another save was in flight on a slow
  //  pier was simply lost. Take the trailing save now, only if the text
  //  really is still unsaved.
  const flushPending = () => {
    if (!savePending) return;
    const pending = savePending;
    savePending = false;
    if (!dirty && !pending.create) return;
    if (typeof pending === 'function') pending(); else autosave();
  };
  //  queue `fn` behind the save in flight, replacing what waits there,
  //  except a create: that is a page the user asked for and nothing else
  //  would write it, so it is kept and runs first. `create` runs even on a
  //  clean buffer (flushPending).
  const queueSave = (fn, create) => {
    const prev = savePending;
    const keep = typeof prev === 'function' && prev.create;
    savePending = Object.assign(keep
      ? async () => { await prev(); if (create || dirty) return fn(); } : fn,
    { create: !!create || keep });
  };
  //  we know exactly what we just wrote. Patch the local copies so reopening
  //  this page paints the saved text, not the dump's pre-save body. The
  //  cached render is stale by definition. A content page's preview is
  //  the local paint, so its cached answer is kept with the saved text and
  //  rev and without the html: reopening it costs no page-source read.
  //  Any other kind's render is the ship's: drop it and let it re-render.
  //  Only a save that can change the kind passes one.
  const patchLocal = (name, kind, sent, rev) => {
    //  an empty save is stored as one newline, and every copy here holds
    //  what the ship holds: a paint of '' then read fresh as '\n' looked
    //  like a change made elsewhere (reconcileFresh), and typing on a new
    //  page was kept aside as a conflict
    sent = sent || '\n';
    shipText.set(name, sent);
    //  and the boot snapshot, when it names this page: left at an older
    //  rev, the next launch painted old text and claimed its rev
    try {
      const sp = JSON.parse(localStorage.appPage || 'null');
      if (sp && sp.name === name && rev) snapPage(name, { ...sp, body: sent, rev, html: undefined });
    } catch {}
    const c = pageCache.get(name);
    const k = kind || (c && c.kind);
    if (c && rev && ['md', 'gmi', 'html', 'text', 'tex'].includes(k)) {
      pageCache.set(name, { ...c, body: sent, kind: k, rev, html: undefined });
    } else pageCache.delete(name);
    // the scad pane's copy of this page as an include (scad/shell.js): the
    // tree's rev moves only with the next dump
    if (scadG) scadG.forget(name);
    const nd = nodes.find((n) => n.page && n.path === name);
    // not a link's: its text is the host's, read live, and the rev beside
    // a body here would be a base the next save claims falsely
    //  with the rev it was saved at, so the copy painted from it later
    //  claims the rev of its text and not an older one
    if (nd && !nd.link) { nd.body = sent; if (kind) nd.kind = kind; if (isRev(rev)) nd.rev = rev; persistTree(); }
    ownStashed.delete(name);
  };
  // an accidental tab close is the same data-loss shape as the grub-discard
  // guard up in openPage: a dirty edit, grub or page, exists only here
  // until it is saved. That guard catches deliberate in-app navigation. This
  // one catches the close and reload that never go through openPage at all.
  // A parked tab's buffer counts too (__latUnsaved, 20-state.js).
  window.addEventListener('beforeunload', (e) => {
    if (!window.__latUnsaved()) return;
    e.preventDefault();
    e.returnValue = '';
  });

  //  A save through a link (30-tree.js) claims the owner's rev this editor
  //  read, as ?base=. Unlike a page of our own, a link has nowhere to keep
  //  a replaced body, so a stale claim is refused (409) and nothing is
  //  written. linkBase is that claim for a save of `name`, '' for a page
  //  (and for a link with no rev read yet: the ship then claims its cached
  //  rev, never nothing).
  const linkBase = (name) => (linkOf(name) && isRev(curRev) ? '&base=' + curRev : '');
  //  a save through a link that did not land: the host's page moved on past
  //  what this editor read, or the host did not answer (a 502 or 504 the
  //  ship itself sent, never queued: the queue is for this ship being
  //  away). The text stays here, unsaved. -> true when it was one of those.
  //  And a link save is NEVER queued for later, also when this ship is the
  //  one away: a replay could only claim a base the host may have moved
  //  past, and the queue drops what is refused. The text stays here.
  async function linkSaveFail(name, w) {
    const lk = linkOf(name);
    const r = w.r;
    if (!lk) return false;
    if (r && r.status === 409) {
      linkCf.add(name);           // autosave stands down; the bar offers the ways out
      st('not saved: ' + lk.host + ' changed this page since you opened it', false);
    } else if (w.gone) {
      if (r && r.status === 504) linkSeen(name, false);
      st('not saved: ' + lk.host + ' is unreachable or no longer shares this page', false);
    } else return false;
    if (current === name) { cerr.textContent = 'NOT saved'; cerr.className = 'err'; }
    paintLinkCf(current);
    return true;
  }

  // the realName() split the create dialog (newFile) made before seeding
  // #pname with the real path; save() consumes it on create
  let newRn = null;
  //  newRn for a create of `name` (as typed), or null. It belongs to the
  //  page it was made for: one left by a page named and never written
  //  (nameFirst, 77-history.js) is no other page's display name.
  const rnOf = (name) => {
    const rn = realName(name);
    return newRn && rn && newRn.name === rn.name ? newRn : null;
  };
  // a create that lands with nothing else opened meanwhile: nothing is
  // named yet and the name field still names this page. Not the body:
  // text typed during the round trip changes it, which left the page
  // unnamed and its typing never autosaved (autosave needs `current`), and
  // two empty pages have the same one, so a create landing under a second
  // New took the second page's blank buffer for its own.
  const createdHere = (creating, name) => creating && current === null && pname.value === name;
  //  the editor holds a page: a group brought to the front during a save
  //  (28-splits.js) can hold a memory or a grub of the same name
  const pageHere = () => mode !== 'know' && !grubPath;
  //  the Inbox names this editor drew for pages not made yet. A save of
  //  one is a capture still, which draws again on a 409, until it lands or
  //  the user names the page (nameFirst, 77-history.js)
  const drawnNames = new Set();
  //  the creates this window queued offline (save() below). The queue
  //  itself is read only asynchronously, and a draw must not wait.
  const queuedNames = new Set();
  //  autosave's creates of a named page that got no answer, by name: the
  //  bodies sent. One may have landed all the same (save() below).
  const triedCreates = new Map();
  //  An Inbox name for a capture. A name this device already knows (a
  //  page in the tree, a name drawn and not landed, a create queued here)
  //  is drawn again, up to five times, and then taken as it is: the ship
  //  refuses it online (409, drawn again below), and offline nothing else
  //  would tell, so the queue would write over that page's local copy.
  const drawName = () => {
    let name = inboxName();
    for (let i = 1; i < 5 && (drawnNames.has(name) || queuedNames.has(name)
      || nodes.some((n) => n.path === name)); i++) name = inboxName();
    return name;
  };
  //  a drawn Inbox name refused: the unnamed tab `tabId`, showing `from`,
  //  shows `to` instead, in front or parked, so tabAdopt still knows it
  const reshow = (tabId, from, to) => {
    const t = allTabs().find((x) => x.id === tabId);
    if (!t || t.kind !== 'page' || t.key) return false;
    if (t === activeTab) {
      if (!pageHere() || current !== null || pname.value.trim() !== from) return false;
      setOpen(null, { shown: to });
    } else if (t.snap && (t.snap.shown || '').trim() === from) t.snap.shown = to;
    else return false;
    return true;
  };
  //  the page `name` (as typed) is on the ship, or queued for it, and not
  //  a create's pulsing row still waiting for its answer
  const madePage = (name) => {
    const rn = realName(name);
    return !!rn && nodes.some((n) => n.page && n.path === rn.name && !n.pending);
  };
  //  `fixed`: a queued create whose page the editor no longer shows (see
  //  below). It names what to write, and the editor is left alone.
  //  `drawn`: how many Inbox names this create has drawn so far (below).
  //  `auto`: autosave asked (the table at autosave() says what that changes).
  async function save(kindOverride, fixed, drawn = 0, auto = false) {
    //  a rich page's text into src.value. Refused, src.value lacks the
    //  edit in progress and nothing is sent (writerSync has said so)
    if (!fixed && !writerSync()) return;
    if (!fixed && current && mode !== 'know' && !grubPath
        && (freshReconciling.has(current) || (freshPending.get(current) && freshPending.get(current).d))) {
      const name0 = current, hadHold = casHold.has(name0);
      await flushFresh(name0, true);
      if (current !== name0 || (!hadHold && casHold.has(name0))) return;
    }
    if (!fixed && curFolder) { st('folder selected — open a page to edit', false); return; }
    if (!fixed && viewingRev !== null) { st('viewing rev ' + viewingRev + ' — use restore', false); return; }
    //  a field holding only a folder (a new page started in one) names
    //  no page yet
    const typed = pname.value.trim();
    let name = fixed ? fixed.name : /\/$/.test(typed) ? '' : typed.replace(/^\/+|\/+$/g, '');
    //  a page deleted elsewhere is made again only by a save on purpose,
    //  which this is: autosave stands down for it (deletedHere)
    if (!fixed) deletedHere = null;
    //  a page with no name is a capture: its first save draws one in the
    //  Inbox, shown in the field from here on so the create below treats it
    //  as any named create. With no text there is nothing to keep, and
    //  nothing is written.
    //  A Writer page or a spreadsheet nobody touched holds only the blank
    //  document, which is nothing to keep either.
    if (!name) {
      if (fixed || current !== null) { st('name required', false); return; }
      if (!src.value.trim() || (isRich(kindOverride || curKind || pkind.value) && !everTyped)) {
        dirty = false; st('new page, just write'); return;
      }
      name = drawName();
      drawnNames.add(name);
      setOpen(null, { shown: name });
    }
    if (fixed) drawn = fixed.drawn || 0;
    const creating = !!fixed || current === null;
    //  a name this editor drew stays drawn, not typed, until it lands
    if (creating && !drawn && drawnNames.has(name)) drawn = 1;
    // carry kindOverride into the re-arm: a bare `true` here forgot which
    // kind THIS call wanted, and the trailing run picked whatever the
    // picker happened to show by the time it fired
    //  a create queued here runs even when the buffer is clean by then (an
    //  empty new page is clean from the start): flushPending sees `create`
    //  It is queued for THIS document. By the time it runs the editor may
    //  show another, and save() writes whatever name and buffer it finds
    //  then, so it runs from the editor only if the editor still shows
    //  this one. A create carries what it creates (name, body, kind, the
    //  dialog's split), so a second New during the round trip still gets
    //  the first page written. 'queued' tells newFile it has not run yet.
    //  A create also waits behind the create before it for the same page (a
    //  second Ctrl+S during the round trip). Once that one has made the page
    //  it skips itself: a second create is a 409 about our own page. A page
    //  that was already there when it was queued still gets its honest 409.
    if (saving) {
      const doc = current, shown = pname.value;
      const own = fixed || (creating ? { name, body: src.value,
        kind: kindOverride || curKind || pkind.value, rn: rnOf(name),
        existed: madePage(name), tab: activeTab && activeTab.id, drawn } : null);
      if (creating && !fixed && own.rn) newRn = null;
      queueSave(() => {
        if (own && !own.existed && madePage(own.name)) {
          const rn = realName(own.name);
          if (!fixed && mode !== 'know' && !grubPath && rn && current === rn.name && dirty)
            return save(kindOverride);
          return;
        }
        const here = !fixed && mode !== 'know' && !grubPath && current === doc
          && (doc !== null || pname.value === shown);
        if (here) { if (own && own.rn) newRn = own.rn; return save(kindOverride, undefined, drawn, auto); }
        if (own) return save(kindOverride, own);
      }, creating);
      return 'queued';
    }
    //  From here to the send nothing awaits, so no other save can start.
    //  `saving` is set at the send itself, where a finally clears it: set
    //  here, a return or a throw on the way there left it set for good,
    //  and no save left the window again.
    st('saving…');
    // capture the exact body being sent: keystrokes landing during the round-trip
    // must NOT be marked clean, or the next refresh swaps the stale server copy
    // in and the typed text is lost (same guard autosave has always had).
    let sent = fixed ? fixed.body : src.value;
    const kind = fixed ? fixed.kind : kindOverride || curKind || pkind.value;
    // A live save claims the rev the editor read and asks to be refused
    // when the page moved past it (casQ): two windows, or the mount or an
    // agent, can no longer write over each other unseen. A claim that is
    // only behind (a refresh that found the same text) settles in
    // staleSave without a copy: same text is a landing, and an edit apart
    // from the other merges.
    const rn = realName(name);
    if (!rn) {
      st('bad name — use at least one letter or digit', false);
      return;
    }
    // a typed name that is not a valid path saves under its slug and keeps
    // the typed text as display names (the tree shows those, the name
    // field shows the real path). newRn is the create dialog's copy of
    // the same split, made before it seeded the field with the slug.
    const rnc = !creating ? null : rn.dnames ? rn : fixed ? fixed.rn : rnOf(name);
    if (!fixed && rnc && rnc === newRn) newRn = null;
    const dname = rnc ? rnc.dname : '';
    //  the field shows the slug from here on; nothing else about what is
    //  open changes, so `current` and the lock are passed through as they are
    if (rn.name !== name) {
      name = rn.name;
      if (!fixed) setOpen(current, { shown: name, readOnly: pname.readOnly });
    }
    //  a write that did not land: a create's pulsing row goes (newFile put
    //  it there, and a create that ran from the queue settles its own row),
    //  and the save queued behind this one still runs. It checks what it
    //  was queued for, so it never writes another document.
    const failed = () => {
      if (creating && nodes.some((n) => n.page && n.path === name && n.pending)) {
        dropTreeNodes(name); snapTree(); renderTree();
      }
      flushPending();
    };
    if (!fixed && editLocked()) { st(LOCK_NOTE, false); return failed(); }
    if (tooBig(sent)) { st(TOO_BIG, false); return failed(); }
    const base = creating ? null : baseFor(name, curRev);
    const url = api + '/page-save?name=' + encodeURIComponent(name) +
      '&type=' + kind + (creating ? '&new=1&by=' + winId : casQ(name, base)) + dnameQ(rnc)
      + (creating ? '' : linkBase(name));
    let w = { gone: true };
    //  behind a folder job a save would only wait out its timeout and land
    //  after the queued ones: it joins the queue, which keeps the newest
    const sentSeq = offSeq();
    casHold.delete(name);       // a save on purpose tries again
    paintCas();
    noteSent(name, sent);
    saving = true;
    try {
      if (!(jobWait && !creating && !linkOf(name)))
        w = await shipWrite(url, { method: 'POST', body: sent || '\n' }, { save: true });
      await takeRev(name, w);
    } finally { saving = false; }
    const r = w.r;
    if (await linkSaveFail(name, w)) return failed();
    if (w.gone) {
      //  autosave's create of a page under a name the user gave (a journal
      //  day, a linked page started, a page named before its first save)
      //  is not queued: typing alone never queued one. The text stays
      //  here, unsaved, and autosave tries again until the ship answers.
      //  A save on purpose, or the flush on leaving the page, queues it.
      if (auto && creating && !drawn && !fixed) {
        if (rnc) newRn = rnc;
        if (!triedCreates.has(name)) triedCreates.set(name, new Set());
        triedCreates.get(name).add(sent || '\n');
        st(UNREACHED_NOTE, false);
        cerr.textContent = 'NOT saved'; cerr.className = 'err';
        clearTimeout(autoTimer);
        autoTimer = setTimeout(autosave, AUTO_RETRY);
        return failed();
      }
      // the ship is unreachable. Queue the edit and complete the save's
      // LOCAL bookkeeping exactly as a successful save would, so the editor
      // does not care which kind it got
      // A failed queue write means this edit exists ONLY in the textarea.
      // Clearing dirty there would tell the editor the work is safe and let
      // the next navigation drop it, so the bookkeeping stays untouched and
      // the page keeps behaving as unsaved. enqueueSave has already said so.
      const queued = await enqueueSave(name, kind, sent, creating, rnc, undefined, creating && !!drawn);
      if (!queued) {
        cerr.textContent = 'NOT saved'; cerr.className = 'err';
        return failed();
      }
      if (creating) {
        queuedNames.add(name);
        addTreeNode(name, kind, false); applyDnames(rnc); snapTree(); renderTree();
      }
      // same stillHere guard as the online path: only touch live editor state
      // if the editor has not moved to another document during the round-trip.
      const stillHere = fixed ? tabAdopt(fixed, name)
        : pageHere() && (current === name || createdHere(creating, name));
      if (!stillHere) tabLanded('page', name, sent);
      if (stillHere) {
        current = name;
        drawnNames.delete(name);
        tabFollow();         // a new page's tab is named now (21-tabs.js)
        curKind = kind;
        if (creating) curRev = null;
        pname.readOnly = true;
        if (src.value === sent) dirty = false;
        else if (!savePending) savePending = true;
        history.replaceState(null, '', '/apps/lattice/app?name=' + encodeURIComponent(name));
        cerr.textContent = queued === 'job' ? 'saves after the folder job' : 'saved offline';
        cerr.className = 'ok';
      }
      flushPending();
      return;
    }
    let mine = null;
    if (r && r.status === 409) {
      //  the ship refuses a save into a folder being moved, or onto a page
      //  that moved away, and says where it went
      const why = await errText(r);
      if (!creating && /^: stale/.test(why)) {
        await settleStale(name, kind, sent, base,
          () => !fixed && pageHere() && current === name);
        flushPending();
        return;
      }
      //  an Inbox name someone already has: draw another, a few times
      if (creating && drawn && drawn < 5 && !/ moved to /.test(why)) {
        const next = drawName();
        drawnNames.add(next);
        if (fixed && reshow(fixed.tab, name, next))
          return save(kindOverride, { ...fixed, name: next, drawn: drawn + 1 });
        if (!fixed && createdHere(creating, name)) {
          setOpen(null, { shown: next });
          return save(kindOverride, undefined, drawn + 1, auto);
        }
      }
      //  autosave's create of this page went out before and got no answer,
      //  so it may have landed. The page holding a body this editor sent
      //  is ours: the save goes on as an edit of it. Other text is not.
      if (creating && !fixed && !drawn && triedCreates.has(name) && !/ moved to /.test(why)) {
        try {
          const sr = await tfetch(api + '/page-source?name=' + encodeURIComponent(name), {}, 20000);
          const d = sr && sr.ok ? await sr.json() : null;
          if (d && triedCreates.get(name).has(d.body)) mine = d;
        } catch {}
      }
      if (!mine) {
        st(/ moved to /.test(why) ? 'not saved' + why : 'that page already exists', false);
        return failed();
      }
      sent = mine.body;
    }
    if (!mine && !r.ok) { st('save failed' + await errText(r), false); return failed(); }
    // the response carries the new revision and whether this save landed
    // on top of a revision made elsewhere; parse it regardless of focus.
    let vr = mine && { rev: mine.rev };
    if (!mine) try { vr = await r.json(); } catch {}
    // saved-document bookkeeping, applied whether or not the editor still
    // shows it, so a New clicked mid-save keeps both documents. Only a
    // CREATE changes the tree, and it confirms a row newFile left pulsing.
    if (creating) { addTreeNode(name, kind, false); applyDnames(rnc); snapTree(); renderTree(); triedCreates.delete(name); }
    patchLocal(name, kind, sent, vr && vr.rev);
    await dropQueued(name, sentSeq);
    // live-editor state ONLY if the editor still shows the saved document.
    // A New or open during the round-trip moved it; rewriting current, the
    // name field, dirty or the URL here would brand the new page as this save.
    //  A create run from the queue (`fixed`) is still here only when its
    //  own tab came back to the front, unnamed, during the round trip;
    //  in the background that tab is named for it instead (tabAdopt).
    const stillHere = fixed ? tabAdopt(fixed, name)
      : pageHere() && (current === name || createdHere(creating, name));
    if (!stillHere) tabLanded('page', name, sent, vr && vr.rev);
    if (stillHere) {
      current = name;
      drawnNames.delete(name);
      tabFollow();           // a new page's tab is named now (21-tabs.js)
      curKind = kind;
      pname.readOnly = true;
      if (src.value === sent) dirty = false;
      else if (!savePending) savePending = true;   // flushPending below saves it
      //  a create's first rev can be 0, and curRev until now was the page
      //  shown before this new one: never a claim to carry over
      if (vr && isRev(vr.rev)) curRev = vr.rev;
      else if (creating) curRev = null;
      if (linkCf.delete(name)) paintLinkCf(name);   // a retried link save landed
      if (vr && vr.conflicted) {
        st('saved — replaced an edit from elsewhere; it is kept at ' + vr.kept, false);
      } else if (dname) st('saved as ' + name + ' (shown as ' + dname + ')');
      else st(CONTENT() ? 'saved' : 'compiling\u2026');
      history.replaceState(null, '', '/apps/lattice/app?name=' + encodeURIComponent(name));
      if (CONTENT()) { cerr.textContent = 'saved'; cerr.className = 'ok'; }
      else { setTimeout(checkErrors, 800); setTimeout(checkErrors, 2200); }
    }
    flushPending();
    if (offCount) replayQueue(true);     // back online: drain the backlog
  }

  // ── two writers on one page ─────────────────────────────────────────────
  // casQ: a live save's claim, the rev the editor read, refused by the ship
  // (409 "stale") when the page moved past it. Not for a link, which claims
  // its host's rev already (linkBase). Every save names this window (?by=).
  //  The base is the newest rev this window knows for the page: a save's
  //  answer is recorded (pageRevs) before the next save may start, so a save
  //  sent right behind our own never claims the rev from before it.
  const pageRevs = new Map();
  //  the texts this window last sent as saves of a page, newest last. A
  //  save can land after its wait ran out, and the ship then holds our
  //  own text at a rev no answer told us of. Forgotten when a change made
  //  elsewhere is taken into the editor: from then on the page's text is
  //  not this window's alone.
  const ownSent = new Map();
  const noteSent = (name, text) => {
    const l = (ownSent.get(name) || []).filter((x) => x !== text);
    l.push(text || '\n');
    ownSent.set(name, l.slice(-4));
  };
  const wasSent = (name, text) => (ownSent.get(name) || []).includes(text);
  //  a rev is a number, 0 included (a page's first); null or none is no claim
  const knowRev = (name, rev) => {
    if (isRev(rev) && !(pageRevs.get(name) >= rev)) pageRevs.set(name, rev);
  };
  const baseFor = (name, rev) => {
    const k = pageRevs.get(name);
    if (!isRev(rev)) return isRev(k) ? k : null;
    return isRev(k) ? Math.max(rev, k) : rev;
  };
  //  With no rev of its own the save claims what the queued edit of the
  //  page claims, else the rev of the copy painted, and asks for no refusal:
  //  the page may have moved on since that copy (a read that failed while
  //  the ship was away), and the ship then keeps the other text where it
  //  would have written over it.
  const casQ = (name, rev) => {
    if (linkOf(name)) return '';
    const b = baseFor(name, rev);
    if (isRev(b)) return '&by=' + winId + '&base=' + b + '&cas=1';
    const soft = isRev(qClaim.get(name)) ? qClaim.get(name) : paintRev.get(name);
    return '&by=' + winId + (isRev(soft) ? '&base=' + soft : '');
  };
  //  a page-save's answer, read while the save still holds the writer slot
  const takeRev = async (name, w) => {
    if (!w || !w.r || !w.r.ok) return;
    try { const j = await w.r.clone().json(); knowRev(name, j && j.rev); } catch {}
  };
  // pages refused as stale, to the rev the ship was at: autosave stands
  // down for them until the bar's choice or a save on purpose
  const casHold = new Map();
  const casBar = document.createElement('div');
  casBar.id = 'casbar';
  casBar.className = 'lnkcf';
  casBar.hidden = true;
  casBar.setAttribute('role', 'alert');
  casBar.innerHTML = '<span>This page changed elsewhere. Your text here is not saved on it.</span> '
    + '<button type="button" id="castheirs">Show theirs</button> '
    + '<button type="button" id="casmine">Save mine over theirs</button>';
  function paintCas() {
    const d = $('docarea');
    if (d && !casBar.isConnected) d.before(casBar);
    casBar.hidden = !(current && mode !== 'know' && casHold.has(current));
  }
  casBar.querySelector('#castheirs').onclick = async () => {
    const name = current;
    //  text typed since the copy was kept is in no copy
    if (editorText() !== cfKept.get(name) && editorText() !== (shipText.get(name) || '\n')
        && !(await askConfirm('some of your text is in no copy. show theirs and drop it?', 'drop it'))) return;
    cfKept.delete(name);
    casHold.delete(name);
    dirty = false;
    paintCas();
    await openPage(name);
  };
  casBar.querySelector('#casmine').onclick = () => {
    const name = current;
    if (!casHold.has(name)) return;
    curRev = casHold.get(name);
    casHold.delete(name);
    paintCas();
    save();
  };
  // the text the ship held at the rev the editor read, per page (patchLocal
  // and applyPage): the merge base when the ship moved on, without asking
  // for an old revision
  const shipText = new Map();
  // pages painted from a copy that may be older than the ship's (the tree
  // dump, the boot snapshot, a tab's snapshot), to what was painted, until
  // the fresh read lands. Autosave waits for it (up to 15 s); the rev to
  // claim only ever comes from a fresh answer.
  const freshPending = new Map();
  // the rev of the copy last painted for a page, fresh or not, for the
  // offline queue alone (queueEdit, 08-offline.js). A live save never
  // claims it. A queued edit does when the editor read no rev: its claim
  // is not refused, it only tells the ship to keep the other text if the
  // page has moved, and a rev that is a little old costs a kept copy
  // where one that is missing costs their edit.
  const paintRev = new Map();
  // The fresh answer `d` for `name`, painted as `painted`. Its rev is now
  // the one to claim. Text typed on the paint meanwhile is an edit of
  // `painted`: a change made elsewhere since merges into it if it can, or
  // else the typed text is kept as a conflicts/ page, held in the editor.
  // When a cell edit or an unflushed rich edit is active, the answer is
  // stashed on freshPending and re-run by flushFresh once editing closes.
  const freshReconciling = new Map();
  function flushFresh(name = current, flushed = false) {
    if (!name || current !== name || mode === 'know' || grubPath) return Promise.resolve();
    if (freshReconciling.has(name)) return freshReconciling.get(name);
    const fp = freshPending.get(name);
    if (!fp || !fp.d) return Promise.resolve();
    if (wrLive() && wr.editing && wr.editing()) return Promise.resolve();
    if (!flushed && dirty && src.value === fp.body) return Promise.resolve();
    const p = reconcileFresh(name, fp.body, fp.d, flushed).finally(() => {
      if (freshReconciling.get(name) === p) freshReconciling.delete(name);
    });
    freshReconciling.set(name, p);
    return p;
  }
  async function reconcileFresh(name, painted, d, flushed = false) {
    freshPending.delete(name);
    // a queued or stashed edit in IndexedDB outranks a boot read from the ship
    if (await offGet(name)) return;
    if (!d || typeof d.body !== 'string' || typeof painted !== 'string') return;
    if (current !== name || mode === 'know' || grubPath) return;
    if (wrLive() && wr.editing && wr.editing()) {
      if (d.body === (painted || '\n')) {
        curRev = isRev(d.rev) ? d.rev : null;
        shipText.set(name, d.body);
      } else {
        freshPending.set(name, { body: painted, at: Date.now(), d });
      }
      return;
    }
    if (!flushed && dirty && src.value === painted && d.body !== (painted || '\n')) {
      freshPending.set(name, { body: painted, at: Date.now(), d });
      return;
    }
    curRev = isRev(d.rev) ? d.rev : null;
    shipText.set(name, d.body);
    if (d.body === (painted || '\n')) return;   // an empty paint is the ship's one newline
    ownSent.delete(name);
    if (src.value === painted) {
      if (!dirty || flushed) { dirty = false; src.value = d.body; render(); refreshPreview(); }
      return;
    }
    const mb = merge3(painted, src.value, d.body, looseKind(curKind || pkind.value));
    if (typeof mb === 'string') {
      src.value = mb;
      dirty = true;
      render();
      st('merged with a change made elsewhere');
      return;
    }
    const kind = curKind || pkind.value, mine = src.value;
    casHold.set(name, isRev(d.rev) ? d.rev : null);
    paintCas();
    keepAside({ name, kind, body: mine }, keptName('mine', name)).then((alt) => {
      if (alt) { addTreeNode(alt, kind, false); snapTree(); renderTree(); renderConfBadge(); cfKept.set(name, mine); }
      st(name + ' changed elsewhere, so your text was not saved over it. '
        + (alt ? 'A copy is kept at ' + alt : 'Copy your text somewhere safe'), false);
    });
  }
  // merge:begin (scripts/merge-unit.mjs reads the lines down to merge:end)
  // A three-way merge of two edits of `b`, ours `o` and the ship's `t`,
  // else null. `loose` is for kinds read as lines of text. A kind with a
  // structure of its own (FRAIL) merges only two single stretches with
  // text between them, as every kind did before.
  const FRAIL = new Set(['fodt', 'fods', 'geojson']);
  const looseKind = (kind) => !FRAIL.has(kind);
  // one stretch of `b` changed on each side
  function spanMerge(b, o, t, loose) {
    if (o === b || t === o) return t;
    if (t === b) return o;
    const span = (x) => {
      const n = Math.min(b.length, x.length);
      let p = 0, q = 0;
      while (p < n && b[p] === x[p]) p++;
      while (q < n - p && b[b.length - 1 - q] === x[x.length - 1 - q]) q++;
      return { p, e: b.length - q, txt: x.slice(p, x.length - q) };
    };
    const [a, c] = [span(o), span(t)];
    const join = (x, y) => b.slice(0, x.p) + x.txt + b.slice(x.e, y.p) + y.txt + b.slice(y.e);
    if (a.e < c.p) return join(a, c);
    if (c.e < a.p) return join(c, a);
    if (!loose) return null;
    // both put text in at one place and took none out. One that begins
    // with the other holds it already (a save of ours that landed, typed
    // on since). Else, at the start of a line, the ship's lines go first:
    // they were saved first. Two ways to go on in the middle of a line
    // are not put one after the other.
    if (a.p === a.e && c.p === c.e && a.p === c.p) {
      if (a.txt.startsWith(c.txt)) return o;
      if (c.txt.startsWith(a.txt)) return t;
      if (a.p && b[a.p - 1] !== '\n') return null;
      return b.slice(0, a.p) + c.txt + (c.txt.endsWith('\n') ? '' : '\n') + a.txt + b.slice(a.p);
    }
    // the stretches meet and share no text of `b`
    if (a.e === c.p && a.p < c.p) return join(a, c);
    if (c.e === a.p && c.p < a.p) return join(c, a);
    if (a.p === a.e && a.p === c.p) return join(a, c);
    if (c.p === c.e && c.p === a.p) return join(c, a);
    return null;
  }
  // the lines of `b` that `x` changed, in order: [from, to, the new lines]
  const MERGE_CELLS = 4e6;
  function lineHunks(b, x) {
    let p = 0, q = 0;
    const n = Math.min(b.length, x.length);
    while (p < n && b[p] === x[p]) p++;
    while (q < n - p && b[b.length - 1 - q] === x[x.length - 1 - q]) q++;
    const B = b.slice(p, b.length - q), X = x.slice(p, x.length - q);
    if (!B.length || !X.length) return (B.length || X.length) ? [[p, p + B.length, X]] : [];
    if (B.length * X.length > MERGE_CELLS) return null;
    const w = X.length + 1, lcs = new Uint32Array((B.length + 1) * w);
    for (let i = B.length - 1; i >= 0; i--) {
      for (let j = X.length - 1; j >= 0; j--) {
        lcs[i * w + j] = B[i] === X[j] ? lcs[(i + 1) * w + j + 1] + 1
          : Math.max(lcs[(i + 1) * w + j], lcs[i * w + j + 1]);
      }
    }
    const out = [];
    let i = 0, j = 0, hi = -1, hj = -1;
    const shut = () => { if (hi >= 0) { out.push([p + hi, p + i, X.slice(hj, j)]); hi = -1; } };
    while (i < B.length || j < X.length) {
      if (i < B.length && j < X.length && B[i] === X[j]) { shut(); i++; j++; continue; }
      if (hi < 0) { hi = i; hj = j; }
      if (j < X.length && (i === B.length || lcs[i * w + j + 1] >= lcs[(i + 1) * w + j])) j++; else i++;
    }
    shut();
    return out;
  }
  function merge3(b, o, t, loose = false) {
    if (o === b || t === o) return t;
    if (t === b) return o;
    if (!loose) return spanMerge(b, o, t, false);
    //  each line with its newline. No lookbehind: an older WebKit refuses
    //  to parse one, and would refuse the whole file with it
    const lines = (x) => x.match(/[^\n]*\n|[^\n]+$/g) || [];
    const [B, O, T] = [lines(b), lines(o), lines(t)];
    const [ho, ht] = [lineHunks(B, O), lineHunks(B, T)];
    if (!ho || !ht) return spanMerge(b, o, t, true);
    // hunks that share or meet on a line of `b` are settled together,
    // by the stretch each side changed in those lines
    let out = '', at = 0, i = 0, j = 0;
    while (i < ho.length || j < ht.length) {
      const first = j >= ht.length || (i < ho.length && ho[i][0] <= ht[j][0]) ? ho[i] : ht[j];
      let from = first[0], to = first[1];
      const mine = [], theirs = [];
      for (let grew = true; grew;) {
        grew = false;
        while (i < ho.length && ho[i][0] <= to) { mine.push(ho[i]); to = Math.max(to, ho[i][1]); i++; grew = true; }
        while (j < ht.length && ht[j][0] <= to) { theirs.push(ht[j]); to = Math.max(to, ht[j][1]); j++; grew = true; }
      }
      const put = (hs) => {
        let s = '', k = from;
        for (const h of hs) { s += B.slice(k, h[0]).join('') + h[2].join(''); k = h[1]; }
        return s + B.slice(k, to).join('');
      };
      const part = spanMerge(B.slice(from, to).join(''), put(mine), put(theirs), true);
      if (typeof part !== 'string') return null;
      out += B.slice(at, from).join('') + part;
      at = to;
    }
    return out + B.slice(at).join('');
  }
  // merge:end
  // The open page moved on the ship while text typed here is unsaved
  // (refreshOpen, 90-sync.js, read `d`). The change made elsewhere merges
  // into the editor and the next save claims its rev. This is one person
  // going from one machine to another and typing before this window
  // caught up: left alone, that save claimed the old rev, was refused, and
  // more often than not kept a conflicts/ copy. A change that does not
  // merge is left to the save, which keeps the copy as before.
  async function mergeOpen(name, d) {
    if (!d || typeof d.body !== 'string' || !isRev(d.rev) || d.link) return;
    //  a save or a settle in flight reads the base this moves: after it
    while (saving) await new Promise((r) => setTimeout(r, 50));
    if (!dirty || current !== name || mode === 'know' || grubPath || curFolder || viewingRev !== null) return;
    if (wrLive() || document.hidden) return;
    if (casHold.has(name) || linkOf(name) || freshPending.has(name) || deletedHere) return;
    const kind = curKind || pkind.value;
    if (d.kind && d.kind !== kind) return;
    const at = baseFor(name, curRev), bt = shipText.get(name);
    if (!isRev(at) || d.rev <= at || typeof bt !== 'string') return;
    if (d.body === bt) { curRev = d.rev; return; }
    const mine = src.value;
    const mb = d.body === mine ? mine : merge3(bt, mine, d.body, looseKind(kind));
    if (typeof mb !== 'string') return;
    curRev = d.rev;
    shipText.set(name, d.body);
    ownSent.delete(name);
    pageCache.delete(name);
    if (mb !== mine) { srcSwap(mb); render(); }
    st('merged with a change made elsewhere');
  }
  // The page moved past `base` while this window wrote `sent`. Read it
  // again: our text already there is a landing (a save of ours the answer
  // of which was lost); an edit apart from theirs merges and is saved on
  // their rev; anything else keeps our text as a page of its own under
  // conflicts/ and shows theirs. `here`: the editor still shows it.
  // `base` is the rev the refused save claimed, as it was sent.
  //  A settle reads, merges and saves, and it holds the writer's turn for
  //  all of it. An autosave of text typed meanwhile used to go out beside
  //  it, be refused on the old rev, and settle against the merged text as
  //  its base, which put the typed buffer over the other writer's edit.
  //  Now that autosave waits, and is sent when the settle ends.
  async function settleStale(name, kind, sent, base, here) {
    while (saving) await new Promise((r) => setTimeout(r, 50));
    saving = true;
    try { await settleRun(name, kind, sent, base, here); } finally { saving = false; }
  }
  //  the editor's text replaced with the caret kept on the text it was in:
  //  a change before it moves it along, one after it leaves it alone
  const srcSwap = (text) => {
    const old = src.value, a = src.selectionStart, b = src.selectionEnd, d = text.length - old.length;
    let p = 0;
    while (p < old.length && p < text.length && old[p] === text[p]) p++;
    src.value = text;
    src.setSelectionRange(a > p ? Math.max(p, a + d) : a, b > p ? Math.max(p, b + d) : b);
  };
  //  A settle is bounded: its three requests share SETTLE_MS, and one that
  //  gets no answer in time ends it with the text queued, as a save does
  //  when the ship is gone. It holds the writer's turn, so a request left
  //  hanging would stop every save, Ctrl+S and flush until the tab ended.
  const SETTLE_MS = 30000;
  //  the text this editor holds for the page, written from its view first
  const editorText = () => { writerSync(); return src.value; };
  //  what the conflicts/ copies hold, per page: the bar's "Show theirs"
  //  asks before it drops text no copy has
  const cfKept = new Map();
  async function settleRun(name, kind, sent, base, here, until = Date.now() + SETTLE_MS, tries = 0) {
    const left = () => Math.max(1, until - Date.now());
    //  the ship did not answer: what was refused is queued on the rev it
    //  claimed, and the replay keeps their text if the page moved on
    const gone = async () => {
      if (!(await enqueueSave(name, kind, sent, false, null, base))) return;
      if (here() && src.value === sent) dirty = false;
      else tabLanded('page', name, sent);
    };
    const nog = { ms: left() };
    const th = await bodyRead(name, nog);
    if (!th && nog.gone) return gone();
    //  shipText is the text at the newest rev this window knows. That is
    //  the claimed rev, unless another save or settle of this page landed
    //  after the claim was sent: then the base text is asked for by rev
    const known = pageRevs.get(name);
    const moved = isRev(known) && isRev(base) && known > base;
    //  the ship's head now outranks any rev this window had for the page:
    //  a save answer's rev can be a guess, and a claim past the head (a
    //  page deleted elsewhere is at 0) is refused for ever, retries and
    //  "Save mine over theirs" included
    pageRevs.delete(name);
    let res = null;
    if (th && th.body === (sent || '\n')) { knowRev(name, th.rev); res = { rev: th.rev, body: sent, how: 'saved' }; }
    if (th && !res && isRev(base)) {
      let mb = null;
      let bt = moved ? null : shipText.get(name);
      //  the head is this window's own stash, replayed by another window:
      //  the text the editor built on, and no one else's change
      if (th.body === ownStashed.get(name)) bt = th.body;
      //  or a save of this window's that landed with its answer lost (the
      //  wait ran out): what was typed since is an edit of that text
      if (wasSent(name, th.body)) bt = th.body;
      if (typeof bt !== 'string') {
        try {
          const r = await tfetch(api + '/page-source-at?name=' + encodeURIComponent(name) + '&rev=' + base, {}, left());
          if (shipGone(r)) return gone();
          if (r.ok) bt = (await r.json()).body;
        } catch { return gone(); }
      }
      if (typeof bt === 'string') mb = merge3(bt, sent, th.body, looseKind(kind));
      if (typeof mb === 'string') {
        let r = null, j = null;
        try {
          r = await tfetch(api + '/page-save?name=' + encodeURIComponent(name) + '&type=' + kind
            + casQ(name, th.rev), { method: 'POST', body: mb || '\n' }, left());
        } catch { return gone(); }
        if (shipGone(r)) return gone();
        if (r.ok) { try { j = await r.json(); } catch {} }
        //  the page moved again while this ran: read it once more and
        //  merge onto that, a few times at most
        if (r.status === 409 && tries < 3 && /^: stale/.test(await errText(r))) {
          return settleRun(name, kind, sent, base, here, until, tries + 1);
        }
        //  the ship still holding what this window last knew is no change
        //  made elsewhere: the claim was only behind
        if (j && isRev(j.rev)) {
          knowRev(name, j.rev);
          if (bt !== th.body) ownSent.delete(name);
          res = { rev: j.rev, body: mb, how: bt === th.body ? 'saved' : 'saved, merged with a change made elsewhere' };
        }
      }
    }
    //  a real conflict: our text is kept as a page of its own, and stays
    //  in the editor too (unsaved edits are never replaced), with autosave
    //  standing down and a bar offering theirs or ours over theirs
    const hold = async (text, rev, keep) => {
      let alt = null;
      if (keep) {
        alt = await keepAside({ name, kind, body: text }, keptName('mine', name));
        if (alt) { addTreeNode(alt, kind, false); snapTree(); renderTree(); renderConfBadge(); cfKept.set(name, text); }
      }
      casHold.set(name, rev);
      st(name + ' changed elsewhere, so your text was not saved over it. '
        + (alt ? 'A copy is kept at ' + alt : 'Copy your text somewhere safe'), false);
      if (here()) { cerr.textContent = 'NOT saved'; cerr.className = 'err'; }
      paintCas();
    };
    //  the copy holds what the editor holds now, which is more than was
    //  sent when text was typed while this ran
    if (!res) { await hold(here() ? editorText() : sent, th && isRev(th.rev) ? th.rev : null, !!th); return; }
    patchLocal(name, null, res.body, res.rev);
    //  The page's buffer, the editor's or a parked tab's, held `sent` when
    //  the save left. Still holding it, it takes what was saved. Typed
    //  into since, it lacks a change merged in from elsewhere, and its
    //  next save would claim the new rev and write over that change. So
    //  it is rebased onto the merged text. Where that cannot be done (it
    //  now touches what they changed) it is a conflict like any other:
    //  kept aside, and held from saving until the bar is answered.
    const rebase = (text) => (text === sent ? res.body : res.body === sent ? text : merge3(sent, text, res.body, looseKind(kind)));
    const apart = [];
    for (const t of allTabs()) {
      if (t.kind !== 'page' || t.key !== name || !t.snap) continue;
      const nb = rebase(t.snap.body);
      if (typeof nb !== 'string') { apart.push(t.snap.body); continue; }
      Object.assign(t.snap, t.snap.body === sent ? { dirty: false } : {}, { body: nb, rev: res.rev });
    }
    if (here()) {
      //  a rich view holds keystrokes its buffer lacks, and its remount
      //  below would drop them: written first. What it refuses cannot be
      //  rebased, so it is kept as a conflict.
      const ok = writerSync();
      const was = src.value, nb = rebase(was);
      if (!ok || typeof nb !== 'string') apart.push(was);
      else {
        if (nb !== was) { srcSwap(nb); render(); refreshPreview(); }
        curRev = res.rev;
        if (was === sent) { dirty = false; cerr.textContent = 'saved'; cerr.className = 'ok'; }
        //  a rebuilt rich view re-arms nothing: the rebased text still waits
        else if (dirty && autosaveOn()) { clearTimeout(autoTimer); autoTimer = setTimeout(autosave, 2000); }
      }
    }
    for (const text of apart) await hold(text, res.rev, true);
    if (!apart.length) st(res.how, res.how === 'saved');
  }

  let autoTimer = null;
  const autosaveOn = () => { try { return localStorage.latAutosave !== '0'; } catch { return true; } };
  //  a named page not made yet, with the ship unreachable (save() above):
  //  how soon autosave tries again, and what the status says meanwhile
  const AUTO_RETRY = 5000;
  const UNREACHED_NOTE = 'not saved yet: the ship is unreachable. It saves when the ship answers';
  //  A page hidden (a phone locked, another app in front) or let go may
  //  never run the debounce: what waits on it is written now, through
  //  autosave and every rule it has.
  //  A save that waits for its page's fresh read sends nothing, and the
  //  tab may never run again to send it: the text goes into the offline
  //  queue instead (autosave(true), stashSave in 08-offline.js). Back in
  //  front, the editor owns it again and that copy is dropped.
  const flushHidden = (e) => {
    if (e.type === 'visibilitychange' && !document.hidden) { unstash(); return; }
    writerSync();
    if (!dirty) return;
    clearTimeout(autoTimer);
    autosave(true);
  };
  document.addEventListener('visibilitychange', flushHidden);
  window.addEventListener('pagehide', flushHidden);
  // turned back on in Settings (another document) while text waits unsaved:
  // it goes out on the usual debounce, as if just typed
  window.addEventListener('storage', (e) => {
    if (e.key !== 'latAutosave' || !autosaveOn() || !dirty) return;
    clearTimeout(autoTimer);
    autoTimer = setTimeout(autosave, 2000);
  });
  //  `hiding`: true from flushHidden alone (a timer passes nothing)
  async function autosave(hiding) {
    // GRUB MODE IS EXPLICIT-SAVE ONLY. Autosaving a lattice page is fine. It is
    // your own note and the editor has always worked that way. Autosaving
    // another app's source is not. A half-typed edit to calendar.html would go
    // live 2s after you paused, and the 5-minute history window may not have
    // kept a revision fine-grained enough to step back to. Save/Cmd+S only.
    // The 2s debounce still fires. It just reports instead of writing, so the
    // moment you stop typing you can see the edit is not yet on the ship.
    if (grubPath) { if (dirty) st('unsaved, Ctrl+S to save'); return; }
    //  Do not force-commit and clear a cell the user is actively typing in.
    //  Defer background autosave until the cell edit finishes.
    if (hiding !== true && wrLive() && wr.editing && wr.editing()) {
      if (dirty) { clearTimeout(autoTimer); autoTimer = setTimeout(autosave, 2000); }
      return;
    }
    //  Refused: the buffer lacks the edit in progress, but holds every edit
    //  already written, and those must not wait on a field that is in use
    //  (a phone may end the tab). So it goes out, or into the queue, as it
    //  stands, and the page stays unsaved with the reason shown (`whole`).
    const whole = writerSync();
    if (mode !== 'know' && !grubPath && current
        && (freshReconciling.has(current) || (whole && freshPending.get(current) && freshPending.get(current).d))) {
      await flushFresh(current, whole);
    }
    if (curFolder || !dirty || viewingRev !== null) return;
    if (!current && mode === 'know') return;
    // a move in flight may be carrying this page away: the save goes to
    // its new name once the move has renamed the editor (75-move.js)
    if (moving) { clearTimeout(autoTimer); autoTimer = setTimeout(autosave, 1000); return; }
    // A page never saved. Its first save is a create, which save() owns,
    // so this only decides whether autosave may ask for it now:
    //   deleted elsewhere (deletedHere)   nothing, until a save on purpose
    //   autosave off                      nothing, until Ctrl+S
    //   empty                             nothing (save() writes nothing)
    //   no name: a capture                save(): an Inbox name drawn, made
    //                                     online, queued offline (never lost)
    //   a name the user gave: a journal   save(): made only when the ship
    //   day, a linked page, a page named  answers. Unreachable, the text
    //   before its first save             stays here unsaved and this tries
    //                                     again (AUTO_RETRY); nothing queued
    // A save on purpose and the flush on leaving (flushNoAsk) call save()
    // themselves, and queue offline as they always have. A page already
    // saved goes on below.
    if (!current) {
      if (deletedHere) { st(DELETED_NOTE, false); return; }
      if (!autosaveOn()) { st('unsaved, Ctrl+S to save'); return; }
      return save(undefined, undefined, 0, true);
    }
    // painted from an older copy and not yet read fresh: wait for that read
    // (it may find a change made elsewhere), then save on its rev
    const fp = mode !== 'know' && freshPending.get(current);
    if (fp && Date.now() - fp.at < 15000) {
      if (hiding === true && autosaveOn() && !linkOf(current) && !editLocked() && !casHold.has(current))
        stashSave(current, curKind || pkind.value, src.value, curRev);
      clearTimeout(autoTimer); autoTimer = setTimeout(autosave, 500);
      return;
    }
    if (fp) freshPending.delete(current);
    // a link whose save was refused as stale: no more writes until the
    // user picks one of the bar's ways out, or saves on purpose (Ctrl+S)
    if (mode !== 'know' && linkCf.has(current) && linkOf(current)) {
      st('not saved: ' + linkOf(current).host + ' changed this page since you opened it', false);
      return;
    }
    // Settings > Editor > Autosave pages, off: manual only. This debounce
    // stops, and so do the flushes a tab switch or a navigation makes
    // (flushNoAsk and guardDirty, 20-state.js, which ask instead). Only
    // Ctrl+S, the save button and :w write.
    if (!autosaveOn()) { st('unsaved, Ctrl+S to save'); return; }
    // open for editing in another window, or refused as stale with no copy
    // kept: no writes until that is settled
    if (mode !== 'know' && (editLocked() || casHold.has(current))) return;
    if (tooBig(src.value)) { st(TOO_BIG, false); return; }
    // never overlap saves. The pier serializes, so a second in-flight save is
    // 3.7s of stale-body work queued behind the first, delaying every preview
    // behind it. Coalesce to one trailing save instead.
    //  never over an explicit save already waiting: that one names its kind
    if (saving) { if (!savePending) savePending = true; return; }
    // the document this autosave owns. If the user navigates mid-flight,
    // `current` moves; everything below acts on `target`, not the new current.
    //  and what it is: a group coming to the front (28-splits.js) can
    //  change the mode and the kind in the editor while this flies
    const target = current;
    const sent = src.value;
    const know = mode === 'know';
    const tkind = curKind || pkind.value;
    const trev = curRev;
    const here = () => current === target && (mode === 'know') === know && !grubPath;
    const url = know
      ? api + '/know-save?key=' + encodeURIComponent(target)
      : api + '/page-save?name=' + encodeURIComponent(target) +
        '&type=' + tkind + linkBase(target) + casQ(target, trev);
    let w = { gone: true };
    const sentSeq = offSeq();
    const tbase = baseFor(target, trev);     // the rev this save claims
    if (!know) noteSent(target, sent);
    saving = true;     // at the send, as in save(): nothing awaits before it
    try {
      if (!(jobWait && !know && !linkOf(target)))
        w = await shipWrite(url, { method: 'POST', body: sent || '\n' }, { save: true });
      if (!know) await takeRev(target, w);
    } finally { saving = false; }
    const r = w.r;
    if (!know && await linkSaveFail(target, w)) { flushPending(); return; }
    //  a document parked meanwhile keeps its own copy (21-tabs.js), which
    //  is what was sent unless it was typed into after
    const tk = know ? 'know' : 'page';
    if (w.gone) {
      //  same rule on the autosave path: if it did not queue, it is not saved,
      //  so the editor stays dirty and keeps the text under the cursor
      if (!(await (know ? enqueueKnow(target, sent) : enqueueSave(target, tkind, sent, false, null, trev)))) {
        flushPending();
        return;
      }
      if (here() && src.value === sent) { if (whole) dirty = false; else st(wrWhy, false); }
      else tabLanded(tk, target, sent);
      flushPending();
      return;
    }
    if (!know && r.status === 409) {
      const why = await errText(r);
      if (/^: stale/.test(why)) await settleStale(target, tkind, sent, tbase, here);
      else st('autosave failed' + why, false);
      flushPending();
      return;
    }
    if (!r.ok) { st('autosave failed' + await errText(r), false); flushPending(); return; }
    let vr = null;
    if (!know) { try { vr = await r.json(); } catch {} }
    //  patch the saved doc's local cache regardless of focus. No kind: an
    //  autosave writes the page's existing kind, it never sets one.
    if (!know) { patchLocal(target, null, sent, vr && vr.rev); await dropQueued(target, sentSeq); }
    if (!here()) tabLanded(tk, target, sent, vr && vr.rev);
    // live-editor state only if the editor is still on the doc we autosaved
    if (here()) {
      if (src.value === sent && whole) dirty = false;   // typed during the request? stay dirty
      if (!know && vr && isRev(vr.rev)) curRev = vr.rev;
      // the conflict verdict must be the LAST word, not clobbered by the
      // ordinary confirmation a line later
      if (vr && vr.conflicted)
        st('autosaved — replaced an edit from elsewhere; it is kept at ' + vr.kept, false);
      else if (whole) st('autosaved');
      else st(wrWhy, false);
      if (!know && !CONTENT()) setTimeout(checkErrors, 800);
    }
    flushPending();
    if (offCount) replayQueue(true);     // this autosave proves the ship is back too
  }

  // ── saving a parked buffer ──────────────────────────────────────────────
  // A group that leaves the front (gRelease, 21-tabs.js) does not wait for
  // its flush: its tab's unsaved text goes into the tab's snap, and this
  // writes it from there, on autosave's terms. Pages and memories only,
  // with a name, autosave on, and never a link autosave stands down for.
  // A page never saved has no tab key, and never parks here: gRelease
  // sends it the slow way, whose flush (parkDoc) makes it with save().
  // It takes its turn behind any save in flight (one write at a time) and
  // gives up once the tab is not parked any more, since then the live
  // editor's own autosave owns the text. What lands marks the snap clean
  // only if it still holds what was sent; a tab that came back to the
  // front meanwhile is marked clean live, by the same rule.
  async function saveParked(t) {
    const s = t.snap;
    //  a page deleted elsewhere (s.gone) waits for a save on purpose
    if (!s || !s.dirty || !t.key || s.gone || !autosaveOn() || moving) return;
    if (t.kind !== 'page' && t.kind !== 'know') return;
    const know = t.kind === 'know';
    if (!know && linkCf.has(t.key) && linkOf(t.key)) return;
    parkedRun++;
    try { await parkedSave(t, s, know); } finally { parkedRun--; }
  }
  async function parkedSave(t, s, know) {
    // settled, not only off the wire: a save clears `saving` before its
    // bookkeeping (tabLanded) marks this snap clean and gives it the new
    // rev, and a write from the gap was a duplicate, on a link one that
    // claimed the old rev and drew a false conflict
    await savesSettled(false);
    if (!know && linkCf.has(t.key) && linkOf(t.key)) return;
    if (t.snap !== s || !s.dirty || !allTabs().includes(t)) return;
    const name = t.key;
    const sent = s.body;
    const kind = s.kind || s.pkind;
    if (!know && (casHold.has(name) || tooBig(sent))) return;
    const url = know ? api + '/know-save?key=' + encodeURIComponent(name)
      : api + '/page-save?name=' + encodeURIComponent(name) + '&type=' + kind
        + (linkOf(name) && isRev(s.rev) ? '&base=' + s.rev : '') + casQ(name, s.rev);
    let w = { gone: true };
    //  behind a folder job a page's save queues instead of going out, as
    //  the live editor's does (jobWait, 08-offline.js)
    const sentSeq = offSeq();
    const sbase = baseFor(name, s.rev);     // the rev this save claims
    //  set at the send, as in save(). Set above the stand-down for a held
    //  or oversized page, that return left it set for good.
    saving = true;
    try {
      if (!(jobWait && !know && !linkOf(name)))
        w = await shipWrite(url, { method: 'POST', body: sent || '\n' }, { save: true });
      if (!know) await takeRev(name, w);
    } finally { saving = false; }
    const landed = (rev) => {
      tabLanded(t.kind, name, sent, rev);
      // back in front by now: the live editor holds it
      if (t === activeTab && current === name && (mode === 'know') === know && !grubPath) {
        if (src.value === sent) dirty = false;
        if (!know && isRev(rev)) curRev = rev;
      }
    };
    if (!know && await linkSaveFail(name, w)) { flushPending(); return; }
    if (w.gone) {
      if (await (know ? enqueueKnow(name, sent) : enqueueSave(name, kind, sent, false, null, s.rev)))
        landed(null);
      flushPending();
      return;
    }
    if (!know && w.r.status === 409) {
      const why = await errText(w.r);
      if (/^: stale/.test(why)) {
        await settleStale(name, kind, sent, sbase,
          () => t === activeTab && current === name && mode !== 'know' && !grubPath);
      } else st('autosave of ' + name + ' failed' + why, false);
      flushPending();
      return;
    }
    if (!w.r.ok) {
      st('autosave of ' + name + ' failed' + await errText(w.r), false);
      flushPending();
      return;
    }
    let vr = null;
    //  and a queued edit older than this save is superseded by it
    if (!know) {
      try { vr = await w.r.json(); } catch {}
      patchLocal(name, null, sent, vr && vr.rev);
      await dropQueued(name, sentSeq);
    }
    else knowGen++;
    landed(vr && vr.rev);
    st('autosaved ' + name);
    flushPending();
    if (offCount) replayQueue(true);
  }

  // Every save is counted from its start to the end of its bookkeeping
  // (saveTail), and every background save of a parked tab while it runs
  // (parkedRun). savesSettled waits until none is left, `parked` saying
  // whether the parked ones count, capped past a save's own timeout.
  let saveTail = 0, parkedRun = 0;
  const tailed = (fn) => async (...a) => {
    saveTail++;
    try { return await fn(...a); } finally { saveTail--; }
  };
  autosave = tailed(autosave);
  save = tailed(save);
  saveKnow = tailed(saveKnow);
  saveGrub = tailed(saveGrub);
  async function savesSettled(parked = true) {
    const t0 = Date.now();
    while ((saving || saveTail || (parked && parkedRun)) && Date.now() - t0 < 35000)
      await new Promise((r) => setTimeout(r, 50));
  }

  // ── a link whose save was refused as stale ──────────────────────────────
  // The host's page moved on past the rev this editor read, so the text
  // here was not written and is the only copy. A bar over the document
  // offers the two ways out; until one is taken autosave stands down for
  // that link (linkCf, 30-tree.js) and only Ctrl+S tries again.
  const lcfBar = document.createElement('div');
  lcfBar.id = 'lnkcf';
  lcfBar.className = 'lnkcf';
  lcfBar.hidden = true;
  lcfBar.setAttribute('role', 'alert');
  lcfBar.innerHTML = '<span id="lnkcfmsg"></span>' +
    '<button type="button" id="lnkcfre">Reload theirs</button>' +
    '<button type="button" id="lnkcfkeep">Keep mine as a copy</button>';
  $('docarea').before(lcfBar);
  //  by id, not lcfBar: paintLink (65-ctl.js) can run before this file has
  function paintLinkCf(name) {
    const bar = $('lnkcf');
    if (!bar) return;
    const lk = name && name === current && linkCf.has(name) ? linkOf(name) : null;
    bar.hidden = !lk;
    if (lk) $('lnkcfmsg').textContent = lk.host + ' changed this page since you opened it. ' +
      'Your text here is not saved.';
  }
  // drop what is here and read theirs again
  async function linkReload() {
    const name = current;
    if (!linkOf(name)) return;
    dirty = false;
    clearTimeout(autoTimer);
    linkCf.delete(name);
    paintLinkCf(name);
    await openPage(name);
  }
  // what is here becomes a page of my own beside the link (<name>-mine, or
  // -mine-2 and on when that is taken), then theirs is read again
  async function linkKeepMine() {
    const name = current;
    const lk = linkOf(name);
    if (!lk) return;
    const body = src.value;
    const kind = curKind || pkind.value;
    for (let i = 1; i < 100; i++) {
      const copy = name + '-mine' + (i > 1 ? '-' + i : '');
      if (nodes.some((n) => n.path === copy)) continue;
      const r = await fetch(api + '/page-save?name=' + encodeURIComponent(copy) + '&type=' + kind +
        '&new=1', { method: 'POST', body: body || '\n' }).catch(() => null);
      if (r && r.status === 409) continue;
      if (!r || !r.ok) { st('copy failed' + await errText(r) + ', your text is still here', false); return; }
      if (current !== name) return;
      addTreeNode(copy, kind, false);
      snapTree();
      renderTree();
      await linkReload();
      st('your text is kept at ' + copy + '; ' + name + ' shows ' + lk.host + '\u2019s again');
      return;
    }
  }
  $('lnkcfre').onclick = linkReload;
  $('lnkcfkeep').onclick = linkKeepMine;
