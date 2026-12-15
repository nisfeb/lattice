  // ── state ────────────────────────────────────────────────────────────────
  let current = null;      // name of the open page, null = unsaved new page
  let dirty = false;       // unsaved local edits. Auto-refresh never clobbers them
  // the page the unsaved buffer in front was, deleted elsewhere (90-sync.js):
  // autosave stands down until a save on purpose (35-pages.js). setOpen
  // ends it, since any other document, or a new name, is not that page.
  let deletedHere = null;
  const DELETED_NOTE = 'this page was deleted elsewhere — save to recreate it';
  let mode = 'pages';      // 'know' while a memory is in front (95-know.js)
  // read by the service-worker registration script, which lives in its own
  // inline <script> and cannot see this scope. It reloads the page when a new
  // worker takes over, and must never do that over typed work.
  // A parked tab (21-tabs.js) holds its own dirty buffer, so the live flag
  // alone misses work typed into any tab that is not in front, in any group.
  // A SKILL.md being edited in the Skills tab (95s-skills.js) counts too.
  // A cell or field typed and not yet written is in no buffer: the view
  // writes it first, and one it cannot write counts as unsaved.
  window.__latUnsaved = () => (wrLive() && wr.editing && wr.editing())
    || !writerSync() || dirty === true
    || allTabs().some((t) => t !== activeTab && t.snap && t.snap.dirty)
    || skUnsaved();
  // Whether the user has typed since the current editor view was established.
  // Cleared by applyPage/newFile (a fresh view), NEVER by autosave — and that
  // is the point: `dirty` cannot answer "did the user do something while
  // boot's dump was in flight", because autosave clears it. The sequence
  // type -> autosave -> dump-lands then looked untouched, and boot's reconcile
  // called openPage, which repainted the editor from the PRE-edit dump copy.
  // The next autosave wrote that stale body back over the good save: the
  // editor visibly ate work the ship already had.
  let everTyped = false;
  // guardDirty: the ONE place navigation asks "may I paint over what's here?"
  // Rounds two and three answered that per call site (a guard bolted onto
  // openKnow, another onto openPage, another onto openRev) and this round
  // found three MORE unguarded paths to the same loss: the pages/knowledge
  // toggle pill, a quick-open result crossing modes, and a same-mode page
  // click landing inside the autosave debounce window. Three guards missed
  // three doors. One chokepoint, called from every entry a user can click,
  // closes all of them at once.
  //
  // A dirty grub has nowhere else to go until Save is pressed, so it only
  // ever gets the dialog. A dirty page or memory usually CAN save itself in
  // the time it takes to click somewhere else, so try that first, using the
  // save path this mode already owns, and stay silent when it lands. Only a
  // flush that leaves the buffer dirty anyway (the offline queue refused it,
  // the ship rejected the write) falls back to naming what would be lost.
  //
  // With Settings > Editor > Autosave off, pages and memories save only when
  // asked to, so nothing here writes on its own: after any save already in
  // flight, unsaved text gets the question, with save as one answer.
  async function guardDirty() {
    //  a cell or a field being typed is in no buffer yet, and dirty says so
    //  only after the view writes it. Written first. One it refuses is asked
    //  about here, unless dirty makes the flush below ask for it too.
    const synced = writerSync();
    if (!dirty) {
      return synced || askConfirm('the last edit to ' + (current || pname.value.trim() || 'this')
        + ' could not be written. discard it?', 'discard');
    }
    if (grubPath)
      return askConfirm('discard unsaved changes to ' + grubPath + '?', 'discard');
    const label = current || pname.value.trim() || 'this';
    if (await flushNoAsk()) return true;
    if (autosaveOn())
      return askConfirm('discard unsaved changes to ' + label + '?', 'discard');
    const pick = await askChoice('unsaved changes to ' + label + '. save them?',
      ['save', 'discard']);
    if (pick === 'discard') return true;
    if (pick !== 'save') return false;
    return saveNow();
  }
  // saveNow: the save an answer of "save" asks for. A save already in
  // flight is waited out first (it may be this very text), then the front
  // document's own explicit save runs. Answers whether the buffer is clean.
  // Never a silent no-op: a failed save has said why, and a flight still
  // running past the cap says so here.
  async function saveNow() {
    await waitSave();
    if (!dirty) return true;
    if (saving) { st('a save is still running, try again', false); return false; }
    if (grubPath) await saveGrub(); else if (mode === 'know') await saveKnow(); else await save();
    await waitSave();
    return !dirty;
  }
  // flushNoAsk: guardDirty's flush without its question, answering whether
  // the buffer is clean afterwards. A tab switch (21-tabs.js) uses it on its
  // own: the tab it leaves keeps whatever is still unsaved, so there is
  // nothing to ask about. A dirty grub has no flush (explicit save only) and
  // answers false at once, and so does everything with autosave off, after
  // waiting out a save already in flight (an explicit one, still landing).
  async function flushNoAsk() {
    const synced = writerSync();
    if (!dirty) return synced;
    if (grubPath) return false;
    // save() coalesces concurrent calls by design. A save already in flight
    // just arms savePending and returns on the spot, so calling save() here
    // answered nothing while dirty stayed set. That read like a flush that
    // failed, when the real save was actually about to land. Wait for the
    // flight already under way instead. The cap keeps a hung request from
    // trapping navigation forever, and it must OUTLAST the save's own
    // timeout or the wait gives up on a flight that is still legal: tfetch
    // defaults to 30s (08-offline.js, widened deliberately for a queued
    // pier), so a shorter cap here reintroduced the false discard prompt
    // for any save landing past it. 30s of flight plus a beat to settle.
    //  a loop, not one wait: the save that lands can start the one that
    //  waited behind it (flushPending), and that one is this document's.
    //  And `saving` itself, not only the request: the request settles a
    //  few microtasks before the save that sent it clears `saving` and
    //  `dirty`, and waking in that gap offered to discard a save that was
    //  about to succeed. Capped past tfetch's 30s, since a grub save holds
    //  `saving` with no timeout of its own.
    await waitSave();
    if (!dirty) return synced;
    // still dirty and nothing is in flight: the wait either never started or
    // timed out with the buffer untouched. Only now is a flush worth trying.
    if (!saving && autosaveOn()) {
      if (mode === 'know') await saveKnow(); else await save();
    }
    return synced && !dirty;
  }
  async function waitSave() {
    const t0 = Date.now();
    while (saving && Date.now() - t0 < 35000)
      await (saveFlight || new Promise((r) => setTimeout(r, 50)));
  }
  // setOpen: what the tab header says is open, set in one place. `name` becomes
  // `current`, the open page or memory, or null when nothing named is open
  // (a new page, a folder, a grub, a fresh mode). The name field shows
  // `name` unless `shown` says otherwise (a folder's path, a grub's road, a
  // new page's folder prefix, a typed name slugged mid-save) and is locked
  // when readOnly. `kind` moves the kind picker when it has that option.
  // `url`, when given, replaces the address. Assigning .value fires no
  // event, so this ends by dispatching 'input' on the field: the desktop
  // and phone labels (96-deskmenu.js, 97-mobar.js) repaint on it. Then the
  // active document tab learns what it now shows (tabFollow, 21-tabs.js).
  // `folder` is a memory folder picked to share (pickKnowFolder, 95-know.js),
  // and no other call names one, so every other road lets it go. In know
  // mode the share panel then follows what is open (showShare, 66-share.js):
  // a memory opened, made, renamed or deleted, or a blank memory tab. None
  // of them leaves it on the memory or folder before.
  function setOpen(name, { shown, readOnly = false, kind, url, folder = null } = {}) {
    current = name;
    knowFolder = folder;             // before tabFollow, which reads it
    deletedHere = null;              // another document, or this one renamed
    if (name === null) curRev = null;   // a new buffer claims no page's rev
    pname.value = shown === undefined ? (name || '') : shown;
    pname.readOnly = readOnly;
    if (kind && [...pkind.options].some((o) => o.value === kind)) pkind.value = kind;
    if (url) history.replaceState(null, '', url);
    pname.dispatchEvent(new Event('input'));
    tabFollow();
    editLock(mode !== 'know' && !grubPath ? name : null);   // 36-editlock.js
    if (mode === 'know') showShare();
  }
  let viewingRev = null;   // non-null: a read-only historical revision is shown
  let curKind = null;      // the OPEN page's server kind; 'index' has no select
                           // option, so pkind.value would silently convert it
  //  the open page's server revision (offline baseRev), null when unknown.
  //  0 is a real rev, a page's first: a save claims it like any other
  let curRev = null;
  const isRev = (r) => typeof r === 'number';
  let curFolder = null;    // selected folder path. Right-pane ops target it
  // a memory folder picked to share (95-know.js). Its own state, never
  // curFolder: page code reads that as a page folder (move, uploads, ?into=)
  let knowFolder = null;
  let folderCtx = '';      // folder uploads land in (last into / open page's dir)
  let nodes = [];          // last page-tree
  // display name of a page or folder node at `path`, or '' when none is set.
  // Also checks `newRn` for a page not yet in `nodes` (started from a link or
  // named before its first save).
  function nodeDname(path) {
    if (!path) return '';
    const n = nodes.find((x) => x.path === path);
    if (n && n.dname) return n.dname;
    if (typeof newRn === 'object' && newRn && newRn.dnames) {
      const segs = newRn.name.split('/');
      const per = newRn.dnames.split('/');
      for (let i = 0; i < segs.length; i++)
        if (per[i] && segs.slice(0, i + 1).join('/') === path) return per[i];
    }
    return '';
  }
  const displayLeaf = (path) => (!path ? '' : nodeDname(path) || path.split('/').pop());
  function displayPath(path) {
    if (!path) return '';
    const segs = path.split('/');
    return segs.map((s, i) => nodeDname(segs.slice(0, i + 1).join('/')) || s).join('/');
  }
  // whether renaming `path` with `rn` leaves every display name unchanged
  function sameDnames(path, rn) {
    const segs = path.split('/');
    const per = rn && rn.dnames ? rn.dnames.split('/') : [];
    for (let i = 0; i < segs.length; i++) {
      const p = segs.slice(0, i + 1).join('/');
      const cur = nodeDname(p);
      if (i + 1 === segs.length) {
        if (((rn && rn.dname) || '') !== cur) return false;
      } else if (per[i] && per[i] !== cur) {
        return false;
      }
    }
    return true;
  }
  let saving = false;      // a save round-trip is in flight. Never overlap them.
  let moving = 0;          // a move or rename is in flight (75-move.js): a
                           // save of the old name would land in the folder
                           // being deleted, so autosave waits it out
  let savePending = false; // The pier serializes, so a second save just queues
                           // 3.7s of stale-body work behind the first
  //  every successful mutation of ours produces exactly one beacon bump,
  //  eventually — and on a queued pier "eventually" outlives any time
  //  window (measured: 14s behind the background lane's own traffic). So
  //  count them: each expected echo swallows one 'upd'. A pier-side
  //  coalesce or an untracked mutation can make this swallow a real remote
  //  update; the 30s poll / focus refresh is the floor that catches it,
  //  the same tradeoff the time window has always accepted.
  //
  //  Two beacons, so two of each: a page write bumps /beacon/rev and a
  //  memory write /beacon/know. One shared count let a memory save's echo
  //  swallow a real page bump that arrived first. `n` is the bumps still
  //  owed to us, `until` the window while a write is in flight and after.
  //  Without them every save triggers a tree+source refetch of content
  //  this client just wrote (~4s of pier time each).
  //
  //  `early` counts bumps the window swallowed that no landed write has
  //  claimed yet. The ship can send our bump BEFORE the write's answer (a
  //  page-del's arrives with it), and counting that write's echo on landing
  //  as well left one owed forever: it swallowed the next real remote bump,
  //  and a page made elsewhere after a delete never showed. So a landing
  //  write claims an early bump first and only counts one when none came.
  //  Early bumps still unclaimed when the window shuts were someone else's,
  //  and `wake` refreshes for them then.
  //
  //  `fly` counts writes still in flight on the beacon and `tail` is the
  //  latest tail a landed one asked for. One write landing must not shut
  //  the window on another still flying (an autosave under a folder move):
  //  that one's early bump would then refresh, and its landing would count
  //  the bump again, leaving one owed.
  const echoes = {
    rev: { n: 0, until: 0, at: 0, early: 0, fly: 0, tail: 0, timer: 0, wake: null },
    know: { n: 0, until: 0, at: 0, early: 0, fly: 0, tail: 0, timer: 0, wake: null },
  };
  const echoArm = (echo) => {
    clearTimeout(echo.timer);
    if (!echo.early || !echo.wake) return;
    echo.timer = setTimeout(() => {
      if (Date.now() < echo.until) { echoArm(echo); return; }
      echo.early = 0;
      echo.wake();
    }, Math.max(0, echo.until - Date.now()) + 50);
  };
  // a bump arrived on this beacon: true when it is (or may be) our own echo
  const echoSeen = (echo, wake) => {
    if (echo.n > 0) { echo.n--; return true; }
    if (Date.now() >= echo.until) return false;
    echo.early++;
    echo.wake = wake;
    echoArm(echo);
    return true;
  };
  // a write set off: hold the window open while it flies
  const echoSent = (echo) => {
    echo.fly++;
    echo.until = Math.max(echo.until, Date.now() + 60000);
    echo.at = Date.now();             // when we last wrote (see refocused)
  };
  // a write answered (or failed), sent at `sentAt`. The window stays open
  // for twice the round trip, and while any other write still flies.
  // `ok`: it changed the ship, so one bump is ours.
  const echoLanded = (echo, ok, sentAt) => {
    const now = Date.now();
    const tail = now + Math.max(4000, 2 * (now - sentAt));
    echo.fly = Math.max(0, echo.fly - 1);
    echo.tail = Math.max(echo.tail, tail);
    echo.until = echo.fly ? Math.max(echo.until, tail) : echo.tail;
    if (ok) { if (echo.early > 0) echo.early--; else echo.n++; }
    echoArm(echo);
  };
  // the beacon a write route bumps: the memory routes bump /know, all the
  // rest /rev (know-publish too, since it publishes a page)
  const echoOf = (url) => {
    let p = '';
    try { p = new URL(url, location.href).pathname; } catch {}
    return /\/know-(?!publish$)[a-z-]+$/.test(p) ? echoes.know : echoes.rev;
  };
  const qs = new URLSearchParams(location.search);

  // every request to the ship costs ~2s and they serialize (single-threaded
  // pier), so the rules here are: never re-fetch what this client already
  // knows, patch `nodes`/`knowKeys` locally after our own writes, and snapshot
  // to localStorage so the next boot paints before the network answers.
  // generation counters: a list fetch issued BEFORE a local patch must not
  // land AFTER it and clobber newer local state with a stale server snapshot
  // (the own-write echo is suppressed, so nothing would correct it until the
  // 30s poll). Bumped on every local mutation. Stale responses are dropped.
  let treeGen = 0, knowGen = 0;
  // persistTree: save the tree WITHOUT bumping the generation. The counter
  // exists so a STRUCTURAL local patch (a page created, moved, deleted) is not
  // overwritten by a list fetch that was issued before it. A body-only update
  // changes no structure, so bumping for one just discards a legitimate
  // in-flight refresh, which silently lost pages created while an autosave
  // was in flight.
  const persistTree = () => {
    // IDB, not localStorage (phase 3): the tree carries every page BODY via
    // page-dump, so a growing vault was marching toward the ~5MB quota.
    // Stringifying the whole tree on every save was main-thread work paid at
    // the worst time. The structured clone goes straight in. The PAGE
    // snapshot (appPage) stays in localStorage on purpose. It is small and
    // synchronous, which is what keeps resume painting at 0ms.
    kvPut('tree', nodes);
  };
  // rendered page-source answers, by name. The tree dump already carries every
  // body, so this only adds what the dump lacks (`share` and the rendered
  // `html`), which makes re-opening a page cost ZERO requests instead of a
  // ~0.5s round-trip. Dropped whenever the ship reports a change (the beacon
  // clears it) or when this client writes the page.
  const pageCache = new Map();
  // a page's (or folder's) OWN sensitive flag, by name, as the editor's
  // open read it (page-source render=1 carries it) or the checkbox set
  // it. The Page tab's checkbox reads this before it asks GET
  // page-sensitive, so an open costs one request, not three. sensWait
  // names the page whose render=1 read is in flight: its answer brings
  // the flag, and a fresh one always replaces the kept one.
  //
  // Cleared on a change from elsewhere (refreshAll), which is how another
  // device's toggle reaches this one, and on every write of ours that can
  // move, delete or create a page (sensForget): a move or delete culls
  // the marker, and a new page under the old name must not inherit the
  // old page's flag. sensGen counts our writes, so a read sent before
  // one never overwrites what the write made true.
  const sensKnown = new Map();
  // whether orrery keeps a page (the ship's `kept` on the render=1 open
  // of orrery/map): the map editor follows it (26-writer.js)
  const keptKnown = new Map();
  let sensWait = null;
  let sensGen = 0;
  //  `url`: the write. A plain save of an existing page keeps the flags,
  //  anything else (a create, a move, a delete, a folder job, an upload)
  //  forgets them all. Unknown flags cost one GET page-sensitive each.
  const sensForget = (url) => {
    sensGen++;
    if (!url || !/\/(page-save|know-save)\?/.test(url) || /[?&]new=1/.test(url)) sensKnown.clear();
  };
  // the open's render=1 page-source read, shared while in flight: a tab
  // switched away from and back before the ship answered asks once, not
  // twice. Each caller gets its own clone of the one answer. A write of
  // the page drops the entry as it starts (shipWrite), so no read is
  // ever shared across a save: a read made after it waits for its own.
  const srcFlight = new Map();
  const srcRead = (name) => {
    let p = srcFlight.get(name);
    if (!p) {
      p = fetch(api + '/page-source?name=' + encodeURIComponent(name) + '&render=1');
      srcFlight.set(name, p);
      const done = () => { if (srcFlight.get(name) === p) srcFlight.delete(name); };
      p.then(done, done);
    }
    return p.then((r) => r.clone());
  };
  const snapTree = () => {
    treeGen++;                 // structural change: supersede in-flight fetches
    persistTree();
  };
  const snapPage = (name, d) => {
    try {
      localStorage.appPage = JSON.stringify(
        { name, body: d.body, kind: d.kind, share: d.share || 'private',
          rev: d.rev, html: typeof d.html === 'string' ? d.html : undefined });
    } catch {}
  };

  // every client-initiated write bumps the change beacon. Hold the echo window
  // open while the request is in flight (a folder move pokes the writer many
  // times) plus a short tail, so the SSE handler never refetches what this
  // client just did itself.
  // Deletes and moves that can be queued. Sharing and the ACL routes are
  // deliberately NOT here. A grant that appears to work offline and is refused
  // an hour later is a security surprise, and there is no version of that
  // which is better than saying so now.
  const offlineOp = (url) => {
    let u = null;
    try { u = new globalThis.URL(url, location.origin); } catch { return null; }
    const p = u.searchParams;
    if (u.pathname.endsWith('/page-del') && p.get('name'))
      //  `tree` is what the user agreed to: the ship deletes a page alone
      //  unless it is asked for the pages under it too
      return { op: 'del', name: p.get('name'), ...(p.has('tree') && { tree: true }) };
    if (u.pathname.endsWith('/page-move') && p.get('from') && p.get('to'))
      return { op: 'move', from: p.get('from'), to: p.get('to') };
    // folder-new carries no content, so it is a structural op like del/move,
    // not a save. Idempotent on the ship (folder-new over an existing folder
    // is a no-op), so a replayed mkdir can never conflict.
    if (u.pathname.endsWith('/folder-new') && p.get('name'))
      return { op: 'mkdir', name: p.get('name') };
    return null;
  };

  // shipWrite: the one way a write reaches the ship, so what every write
  // needs is done the same way each time. The echo it causes is expected on
  // the right beacon (echoOf), held open while it flies and then for twice
  // the round trip (our own bump arrives a queue-length late on a slow
  // pier), and counted once it lands. The renders it touches are busted.
  // It answers {r}, or {gone: true} when the ship is unreachable (no
  // answer, or a bridge 502/504), and the caller queues what it can.
  //
  // `ms` is the timeout: 30s for a save (tfetch's own reasoning), 0 for none.
  // A folder move pokes the writer for every page, and timing that out would
  // read as offline and queue a second move. `save` marks a document save,
  // the flight guardDirty waits for.
  let saveFlight = null;
  async function shipWrite(url, init, { ms = 30000, save = false } = {}) {
    srcFlight.clear();    // a read from before this write is shared no more
    sensForget(url);
    const echo = echoOf(url);
    echoSent(echo);
    lastAction = Date.now();          // a write is user activity (see bgFetch)
    const sentAt = Date.now();
    const req = (ms ? tfetch(url, init, ms) : fetch(url, init)).catch(() => null);
    if (save) saveFlight = req;
    // a move, a share, a delete and the rest show the loading line while
    // they fly (busy, 10-shell.js). A save does not: it runs on its own as
    // the user types, and its status already says saving and saved.
    const end = save ? null : busy();
    let r = null;
    try { r = await req; }
    finally {
      if (end) end();
      if (saveFlight === req) saveFlight = null;
    }
    // `r` too: a 504 can be a link's host (35-pages.js), not this ship
    const gone = shipGone(r);
    echoLanded(echo, !gone && r.ok, sentAt);    // one bump is ours (see echoes)
    if (gone) return { gone: true, r };
    if (r.ok) {
      // every write names its target the same way; a move dirties both ends
      try {
        const q = new URL(url, location.href).searchParams;
        bustPages(q.get('name') || q.get('from') || q.get('key'));
        if (q.get('to')) bustPages(q.get('to'));
      } catch {}
    }
    return { r };
  }

  async function mutate(url, opts) {
    // Saves coalesce in a map, structural ops go in an ordered log, and both
    // drain together. Everything else (sharing, tagging, the legacy migration)
    // still refuses honestly rather than pretending.
    const offline = async () => {
      sensForget(url);      // a queued delete or move culls the flag too
      const q = offlineOp(url);
      if (q) {
        await enqueueOp(q);
        //  the caller now does exactly the local tree work it does when the
        //  ship answers: drop the nodes, or remap their paths. The flag sits
        //  on the object itself so the success message can say the change is
        //  queued without spending the body's single read
        return { ok: true, offline: true, status: 200,
                 json: async () => ({ offline: true }) };
      }
      st('offline — edits are queued, but this change needs the ship', false);
      return { ok: false, status: 'offline', json: async () => ({ error: 'offline' }) };
    };
    if (degraded || offCount) return offline();
    const w = await shipWrite(url, opts || { method: 'POST' }, { ms: 0 });
    // an unreachable ship: queue what can be queued and ENGAGE degraded.
    // The old path only queued when degraded was already true, so the FIRST
    // offline action being structural threw past every caller and did
    // nothing at all
    if (w.gone) { setDegraded(true); return offline(); }
    return w.r;
  }

  // where this install lives in the tree: /apps/lattice.lattice_app for the
  // ball-era instance, under /apps/shell/desks/ for a desk install (under
  // /apps/shell.shell/desks/ on an older kernel). Grubbery's own endpoints
  // (the beacon keep) and grant roads on our pages
  // spell it out. Asked of /streams once and remembered. forgetBase() when a
  // keep under it fails, so a moved install is found again.
  let basePr = null;
  const latBase = () => basePr || (basePr = (async () => {
    try { if (localStorage.latBase) return localStorage.latBase; } catch {}
    const r = await fetch(api + '/streams');
    const b = r.ok ? (await r.json()).base : null;
    if (!b) throw new Error('no base');
    try { localStorage.latBase = b; } catch {}
    return b;
  })().catch((e) => { basePr = null; throw e; }));
  const forgetBase = () => { basePr = null; try { delete localStorage.latBase; } catch {} };

  // a tree's folded folders, remembered under one localStorage key: get()
  // reads the list, flip(key) folds or unfolds one folder in it, set(list)
  // replaces it (collapse all). The files tree (with its shared-with-me
  // folder) keeps appColl; memories keep knowColl (95-know.js) and
  // bookmarks marksColl (31-marks.js).
  const collStore = (k) => {
    const get = () => {
      try { return JSON.parse(localStorage[k] || '[]'); } catch { return []; }
    };
    const flip = (key) => {
      const c = get();
      const i = c.indexOf(key);
      if (i >= 0) c.splice(i, 1); else c.push(key);
      localStorage[k] = JSON.stringify(c);
    };
    const set = (list) => { localStorage[k] = JSON.stringify(list); };
    return { get, flip, set };
  };
  const paneColl = collStore('appColl');
