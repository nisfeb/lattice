  // ── live refresh (beacon keep-SSE + focus + idle poll) ───────────────────
  // The writer bumps /beacon/rev on every mutation. On a real change refresh
  // the tree AND the open page. So an edit made on another device shows up
  // here without a reload. Local unsaved edits always win: `dirty` blocks the
  // content swap, and the change made elsewhere merges into them (mergeOpen).
  async function refreshOpen() {
    if (!current || curFolder || document.hidden || viewingRev !== null) return;
    if (wrLive() && wr.editing && wr.editing()) return;
    //  unsaved text here is merged with, never replaced (mergeOpen): a
    //  memory, a rich view and a page held as a conflict wait for the save
    if (dirty && (mode === 'know' || wrLive() || casHold.has(current))) return;
    // remember WHAT we are fetching. By the time it lands the user may have opened
    // another page, switched mode, selected a folder, or entered history view.
    // Applying a stale body then would show the wrong content or, across modes,
    // autosave a page body over a memory.
    const wasCurrent = current, wasMode = mode;
    //  and what the editor held when the read left. `dirty` cannot stand in
    //  for it: text typed and saved while the read was out is clean again.
    const shown = src.value;
    // a queued edit outranks the ship's copy. Reconciling now would paint
    // the stale server body over work that has not synced yet
    if (await offGet(mode === 'know' ? 'know:' + current : current)) return;
    const url = mode === 'know'
      ? api + '/know-read?key=' + encodeURIComponent(current)
      : api + '/page-source?name=' + encodeURIComponent(current);
    let d = null;
    let notFound = false;
    try {
      const r = await fetch(url);
      if (r.status === 404) notFound = true;
      else if (!r.ok) return;
      else d = await r.json();
    } catch { return; }
    if (current !== wasCurrent || mode !== wasMode) return;
    if (curFolder || viewingRev !== null || (wrLive() && wr.editing && wr.editing())) return;
    if (dirty) { if (mode !== 'know' && !notFound) await mergeOpen(wasCurrent, d); return; }
    //  An answer from before a save of ours must not be painted: it holds
    //  the text from before the edit, the editor would show that as clean,
    //  and the next keystroke would save it over the edit. Answers do come
    //  back out of order (two connections, a proxy, a link read from its
    //  host). So an editor that has moved on since the read left keeps its
    //  text, and so does one at a newer rev than the answer's. The next
    //  refresh reads again.
    if (src.value !== shown) return;
    if (mode !== 'know' && d && isRev(d.rev) && d.rev < baseFor(wasCurrent, curRev)) return;
    if (notFound) {
      // the ship no longer has what this fetch is FOR (the staleness checks
      // above already ruled out "the user moved on" as the explanation), so
      // it was deleted elsewhere. Pages only: memories are meant to come
      // back on the next save (know-save's own doc calls re-saving a
      // deleted key a restore), so an autosave recreating one there is by
      // design, not this bug. A page has no such route. Keep the buffer,
      // never destroy what was typed, but stop autosave from writing it
      // back over the delete. Clearing `current` alone no longer does
      // that, since autosave makes a page never saved (a capture), so the
      // buffer is marked (deletedHere, 20-state.js): autosave and a parked
      // tab's save stand down for it until a save on purpose. The name
      // field reopens the way a brand-new page gets one.
      if (mode !== 'know') {
        const doomed = current;
        current = null;
        deletedHere = doomed;
        pname.readOnly = false;
        // the tree row and the page cache still remember this page from
        // before the delete. Left alone, the still-highlighted row (or a
        // wikilink, or a search hit) repaints the dead body from cache with
        // zero network calls, the exact resurrection this branch exists to
        // stop. Clear them the way the explicit delete path does (65-ctl.js).
        dropTreeNodes(doomed);
        pageCache.delete(doomed);
        snapTree();
        renderTree();
        resetPanels();
        st(DELETED_NOTE, false);
      }
      return;
    }
    // a link shown from its last-known copy, read live again: open it
    // properly, which lifts the lock and the badge
    if (d.link && linkStale.has(wasCurrent)) { openPage(wasCurrent, false, 1); return; }
    // A KIND change with an UNCHANGED body still needs handling. Retagging a
    // page (gmi -> md, say) leaves the text byte-identical, so the body check
    // below returns early and the preview keeps rendering with the old builder.
    // That lasts forever, because the boot snapshot caches the rendered html
    // too. This request has no &render=1, so re-open the page properly rather
    // than trying to patch the preview from a response that does not contain
    // one.
    if (mode !== 'know' && d.kind && d.kind !== curKind) { openPage(wasCurrent, false, 1); return; }
    // track the rev even when the BODY is unchanged. A save from elsewhere
    // that landed the same text still moved the revision, and a stale curRev
    // makes the next save carry a stale base, manufacturing a false
    // conflict (and a conflicts/ page) out of nothing
    //  never back: a read sent before our own save landed answers older
    if (mode !== 'know' && isRev(d.rev) && (!isRev(curRev) || d.rev >= curRev)) {
      curRev = d.rev; shipText.set(wasCurrent, d.body); freshPending.delete(wasCurrent);
    }
    if (d.body === src.value) return;
    // the ship's copy moved under us. This page's cached render is stale
    if (mode !== 'know') { pageCache.delete(wasCurrent); ownSent.delete(wasCurrent); }
    const top = src.scrollTop;
    src.value = d.body;
    render();
    src.scrollTop = top;
    sync();
    if (mode === 'know') {
      renderKnowTags(d.tags || []);
      st('memory updated from ship');
    } else {
      snapPage(current, d);
      showShare(d.share || 'private');
      if (typeof d.comments === 'boolean') cmtShow(current, d.comments);
      refreshPreview();
      st('updated from ship \u00b7 rev ' + d.rev);
    }
  }
  // whether the dump just applied says the open page is not what the
  // editor holds: gone, a link, a rev or kind other than the editor's
  const openMoved = () => {
    if (!current || curFolder) return false;
    const n = nodes.find((x) => x.page && x.path === current);
    return !n || !!n.link || typeof n.rev !== 'number' || n.rev !== curRev ||
      (!!n.kind && n.kind !== curKind);
  };
  const refreshAll = () => {
    if (document.hidden) return;
    // replay WINS the reconnect race. loadTree would repaint queued pages
    // from the server dump before their edits landed (design doc, gap 4)
    if (degraded || offCount) { replayQueue(); return; }
    // a sensitive toggle made elsewhere moves no page rev, so the dump
    // cannot say which flag moved: the next open reads them afresh
    sensKnown.clear();
    // NB: stale cached renders are dropped by loadTree, which prunes against
    // the revs in the fresh dump. Clearing the whole cache here instead meant
    // one page's edit cost every other page its cache.
    // Files and Knowledge both stay painted in their tabs, so neither is
    // skipped for the other: the one the front document works on always
    // reloads, the other when its beacon moved since it loaded
    const tree = (mode !== 'know' || !revFresh(treeAt)) ? loadTree() : null;
    if (mode === 'know' || (knowLive() && !knowFresh(knowAt))) loadKnow();
    // the open page re-reads only when the fresh dump says it moved: a save
    // of some other page then costs this tab one small since-dump and
    // nothing else. A memory, a link (read live from its host) and a dump
    // that failed still re-read as before.
    if (mode === 'know' || !tree) refreshOpen();
    else tree.then((ok) => { if (!ok || openMoved()) refreshOpen(); });
    // a catch-up call, not the primary path: the stream now wakes the badge
    // directly on its own /comments event (see commentBumped below). This
    // covers the tab that was HIDDEN while a comment landed, since the SSE
    // loop pauses entirely on document.hidden and only reconnects here, on
    // focus. Cheap either way: it counts, it does not render, and it is
    // skipped entirely while the pane is open.
    refreshCommentBadge();
  };
  // ── the beacon stream, read raw ──────────────────────────────────────────
  // Not an EventSource: the stream's INITIAL event is named "old <path>" (a
  // dynamic name EventSource cannot subscribe to), and that event is the one
  // that matters most. It is the pier's proof of REGISTRATION — the keep is
  // a queued pier event of its own, so headers (and EventSource's onopen)
  // arrive long before the fiber actually watches, and any bump in that
  // window is missed with no replay. The old-event carries the CURRENT rev,
  // so the gap closes by comparison, not by clocks: remember the last rev
  // this client saw; if registration shows a different one, something
  // happened while nobody was watching — refresh. Bumps after registration
  // arrive as upd events, exactly as before.
  let streamLive = false;
  let lastShares = '';
  let lastFolds = '';
  let beaconTimer = null;
  // a share stamps /beacon/shares and then /rev, the file this keep wakes
  // on (+bump-shares). Its payload names that /rev, so a debounce window
  // whose live /rev bumps all came from shares refetches shared with me
  // (69-shared.js) and skips the tree. Either may arrive first, hence the
  // window. Any other bump in it, or any other caller of bumped, refreshes.
  const digits = (s) => String(s || '').replace(/\D/g, '');
  // a held comment or an activity item stamps /beacon/notify and then /rev
  // (+notify-stamp). Its /rev joins this set too: a window of only those
  // bumps recounts the inbox badge and skips the tree.
  const sharesRevs = new Set();
  let lastNotify = '';
  let liveRevs = [];
  const revBumped = (data) => {
    liveRevs.push(digits(data));
    clearTimeout(beaconTimer);
    beaconTimer = setTimeout(() => {
      const all = liveRevs.length && liveRevs.every((r) => r && sharesRevs.has(r));
      liveRevs = [];
      sharesRevs.clear();
      if (!all) refreshAll();
    }, 300);
  };
  const bumped = () => revBumped('');
  const knowBumped = () => {
    if (knowLive()) bumped();
    else if (!knowShown()) {
      fetch(api + '/know-status').then((r) => (r.ok ? r.json() : null))
        .then((d) => { if (d && typeof d.has_know === 'boolean') setKnowPopulated(d.has_know); })
        .catch(() => {});
    }
  };
  // comments never bump /rev (apply-comment stamps only /beacon/comments), so
  // a foreign comment used to reach the badge only by accident, on whatever
  // next refreshAll a focus or poll happened to trigger. Give it the same
  // debounced path bumped() gives /rev, straight to the badge check.
  let cmBeaconTimer = null;
  const commentBumped = () => {
    clearTimeout(cmBeaconTimer);
    cmBeaconTimer = setTimeout(() => {
      refreshCommentBadge();
    }, 300);
  };
  let notifyTimer = null;
  const inboxOpen = () => toolShown === 'inbox' || !!($('cmwrap') && !$('cmwrap').hidden);
  const notifyBumped = () => {
    refreshInboxBadge(true);
    if (!inboxOpen()) return;
    clearTimeout(notifyTimer);
    notifyTimer = setTimeout(() => { if (inboxOpen()) cmLoad(); }, 300);
  };
  let lastRev = '';
  try { lastRev = localStorage.latBeaconRev || ''; } catch {}
  const noteRev = (rev) => {
    if (!rev) return;
    lastRev = rev;
    try { localStorage.latBeaconRev = rev; } catch {}
  };
  // whether a listing fetched when the beacon stood at `at` is still the
  // ship's truth. Every write on the ship bumps /rev, so while a stream is
  // registered an unmoved rev means nothing changed. With the stream down
  // nothing moves lastRev at all, so nothing counts as fresh then.
  const revFresh = (at) => streamLive && !!at && at === lastRev;
  // memories have their own beacon, /beacon/know (a memory write never
  // bumps /rev), with the same bookkeeping
  let lastKnow = '';
  try { lastKnow = localStorage.latBeaconKnow || ''; } catch {}
  const noteKnow = (rev) => {
    if (!rev) return;
    lastKnow = rev;
    try { localStorage.latBeaconKnow = rev; } catch {}
  };
  const knowFresh = (at) => streamLive && !!at && at === lastKnow;
  // a load that spans pages and memories (Search) is fresh while neither moved
  const bothAt = () => lastRev + '|' + lastKnow;
  let dropStream = null;
  // consecutive attempts that failed. A stream that registers, then lives
  // a minute or carries a live bump, and then ends is the NORMAL cycle: the
  // keep closes itself after ~80s (measured against ~ricsul-bilwyt), so
  // every open editor reconnects about once a minute and must do so
  // promptly. A stream that registers and breaks sooner is a failure: a
  // saturated ricsul breaks streams mid-body ("invalid chunked response"),
  // and treating that as the normal cycle reconnected every 1.5 to 4.5 s
  // into the load, 179 times in one afternoon from one client.
  let fail = 0;
  const streamFail = (fail, registered, livedMs, bumpedLive) =>
    (registered && (livedMs >= 60000 || bumpedLive)) ? 0 : Math.min(fail + 1, 5);
  (async () => {
    // off app.js's top level before the first request (boot, 99-boot.js)
    await null;
    for (;;) {
      // a HIDDEN editor holds no stream: vere is HTTP/1.1 and the browser
      // caps the origin at six connections, so parked tabs' never-ending
      // streams starved every live request (and tripped false offline mode
      // at six open tabs). The registration rev-compare on reconnect —
      // plus the visibilitychange refreshAll below — covers the gap.
      if (document.hidden) {
        await new Promise((r) => setTimeout(r, 1000));
        continue;
      }
      // did this attempt get as far as the ship's registration event, when,
      // and did it carry a live bump after it?
      let registered = false, registeredAt = 0, bumpedLive = false;
      try {
        const ac = new AbortController();
        dropStream = () => ac.abort();
        const resp = await fetch('/grubbery/api/keep' + await latBase() + '/beacon/rev',
          { headers: { Accept: 'text/event-stream' }, signal: ac.signal });
        if (!resp.ok) forgetBase();
        const rd = resp.body.getReader();
        const dec = new TextDecoder();
        let buf = '';
        for (;;) {
          const { value, done } = await rd.read();
          if (done) break;
          buf += dec.decode(value, { stream: true });
          const evs = buf.split('\n\n');
          buf = evs.pop();
          for (const ev of evs) {
            let name = '', data = '';
            for (const ln of ev.split('\n')) {
              if (ln.startsWith('event: ')) name = ln.slice(7).trim();
              else if (ln.startsWith('data: ')) data = ln.slice(6).trim();
            }
            if (!name) continue;
            // this keep streams the whole /beacon directory: events arrive
            // as "old /rev", "old /comments", "upd /rev", ... — the name
            // carries the grub's sub-path. /rev is the content beacon and
            // drives lastRev below; folding a comment bump into that same
            // bookkeeping corrupted lastRev and fired spurious refreshes, so
            // /comments gets its own path straight to commentBumped instead,
            // never touching lastRev. (Historical note: the pre-raw
            // EventSource listened for a literal 'upd' event, which never
            // existed — live refresh was ALWAYS the 30s poll.)
            // /know: a memory changed. A listing loaded into the Knowledge
            // tab (knowLive) refreshes. One never loaded only needs the moved
            // beacon, which marks it stale for when it is first shown.
            if (name.slice(-6) === ' /know') {
              if (name.slice(0, 3) === 'old') {
                echoes.know.n = 0;
                if (lastKnow && data && data !== lastKnow && knowLive()) bumped();
                noteKnow(data);
                continue;
              }
              noteKnow(data);
              if (echoSeen(echoes.know, knowBumped)) continue;
              knowBumped();
              continue;
            }
            // /shares: shared with me changed (69-shared.js). Registration
            // reports the stamp as it stood. One that moved since the last
            // registration, or a non-zero stamp on first registration, is a
            // change this client may have missed.
            if (name.slice(-8) === ' /shares') {
              if (data === lastShares) continue;
              const was = lastShares;
              lastShares = data;
              const sr = /"rev"\s*:\s*"?(\d+)/.exec(data);
              if (sr) sharesRevs.add(sr[1]);
              if (name.slice(0, 3) !== 'old') sharesBumped(data);
              else if (was || (data && data !== '0')) loadShared(true);
              continue;
            }
            // /notify: the inbox moved (73-comments.js). Registration
            // reports the stamp as it stood; a move since, or a non-zero
            // stamp on first registration, is news.
            if (name.slice(-8) === ' /notify') {
              if (data === lastNotify) continue;
              const was = lastNotify;
              lastNotify = data;
              const nr = /"rev"\s*:\s*"?(\d+)/.exec(data);
              if (nr) sharesRevs.add(nr[1]);
              if (name.slice(0, 3) !== 'old' || was) notifyBumped();
              else if (data && data !== '0') {
                refreshInboxBadge();
                if (inboxOpen()) cmLoad();
              }
              continue;
            }
            // /folds: a followed folder changed, or a share notice landed
            // under one (69x-follow.js). Its /rev is quiet, as a share's.
            if (name.slice(-7) === ' /folds') {
              if (data === lastFolds) continue;
              const was = lastFolds;
              lastFolds = data;
              const fr = /"rev"\s*:\s*"?(\d+)/.exec(data);
              if (fr) sharesRevs.add(fr[1]);
              if (name.slice(0, 3) !== 'old') foldsBumped(data);
              else if (was || (data && data !== '0')) loadFolds(true);
              continue;
            }
            if (name.slice(-5) !== ' /rev') {
              // registration ("old /comments") just reports the stamp as it
              // already stood, nothing to react to. A live bump is the
              // event worth waking the badge for.
              if (name.slice(-10) === ' /comments' && name.slice(0, 3) !== 'old') commentBumped();
              continue;
            }
            if (name.slice(0, 3) === 'old') {
              // registration. The stream is authoritative from HERE on;
              // a rev that moved since we last looked is a missed change.
              // Echoes still pending were emitted BEFORE this point and
              // will never arrive as upd — left counted, each would
              // swallow one real remote bump later.
              echoes.rev.n = 0;
              streamLive = true;
              registered = true;
              registeredAt = Date.now();
              if (lastRev && data && data !== lastRev) bumped();
              noteRev(data);
              continue;
            }
            // a live bump. Our own save bumps the beacon too: refetching
            // tree + source to learn what this client just wrote was ~4s
            // of pier time per save, so our own expected echoes are
            // consumed by count (see echoes, 20-state.js).
            bumpedLive = true;
            noteRev(data);
            if (echoSeen(echoes.rev, bumped)) continue;
            revBumped(data);
          }
        }
      } catch {}
      // stream severed: pier restart or proxy hiccup. The rev comparison at
      // the NEXT registration covers whatever happens in this gap.
      //
      // An attempt that registered and lived (+streamFail above) is the keep
      // expiring on schedule, so go straight back and reset the count. Any
      // other attempt failed: never registered (ship down, proxy refusing,
      // 502) or broke soon after. Retrying that every 3s forever is how one
      // outage becomes a steady drum on a pier that is already struggling.
      // Double up to 30s.
      //
      // Jitter BOTH cases. A pier restart drops every client at the same
      // instant, and tabs opened together expire their keeps together, so a
      // fixed delay brings them all back on the same tick. Half to one and a
      // half of the delay spreads them out and costs nothing when it is one
      // tab. (Reconnect itself is cheap by design: registration replays the
      // current rev and the client does nothing unless it moved.)
      streamLive = false;
      fail = streamFail(fail, registered, registered ? Date.now() - registeredAt : 0, bumpedLive);
      const base = Math.min(3000 * (1 << Math.max(0, fail - 1)), 30000);
      const wait = Math.min(Math.round(base * (0.5 + Math.random())), 30000);
      await new Promise((r) => setTimeout(r, wait));
    }
  })();
  // coming back to the tab/window is the moment staleness shows. Catch it
  // directly. The 30s poll exists for a stream that is DOWN — while one is
  // registered it would have said so, and polling anyway cost one pier
  // request per open editor per 30s, forever (the same clock-vs-stream
  // trust the mount fixed in #160).
  //
  // Both events go through bumped()'s debounce: un-hiding a tab fires
  // visibilitychange AND focus, and refreshAll has no in-flight guard, so
  // each pair was two full tree-and-page refreshes. And while the stream
  // is live it has already reported any change, so a focus refresh is a
  // floor, not news: at most one per 30s, however often the window is
  // clicked back into. An un-hidden tab dropped its stream, so it is not
  // live and always refreshes.
  //
  // Except around our own writes. The stream can merge two quick bumps into
  // one event, so an echo count still owed after one of ours swallows the
  // next real bump: a page another device made right after our autosave
  // never appeared (ui-boot's "created during a save" case). Only our own
  // writes create that debt, so within 30s of one a focus always refreshes,
  // the floor that catches it.
  let focusAt = 0;
  const refocused = () => {
    const wroteLately = Date.now() - Math.max(echoes.rev.at, echoes.know.at) < 30000;
    if (streamLive && !wroteLately && Date.now() - focusAt < 30000) return;
    focusAt = Date.now();
    bumped();
  };
  window.addEventListener('focus', refocused);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) { if (dropStream) dropStream(); return; }
    refocused();
  });
  //  the poll covers a DOWN stream — but a hidden tab's stream is down on
  //  purpose, and polling for it would spend the pier request the parking
  //  just saved
  setInterval(() => { if (!streamLive && !document.hidden) refreshOpen(); }, 30000);
