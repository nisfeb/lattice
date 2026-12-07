  // ── command palette: Ctrl/Cmd+K (or +P) and the ribbon ──────────────────
  // An index over the homes, never a home itself (spec, principle 3). It
  // lists the actions their homes registered (13-frame.js, action()), then
  // pages and memories by name. An action row names its home and shortcut,
  // so the palette also teaches where a thing lives. Running a row does what
  // its home does: an action's run, or openIn for a document, which replaces
  // the front tab or, with Ctrl/Cmd held, opens a new one.
  //
  // Every action must have a home in the DOM: its element carries
  // data-action="<id>" (the suite checks each one). A home that is built
  // on demand is checked while its when() says it applies. PALETTE_ONLY
  // names the exceptions: an action whose home is in a framed page, outside
  // this document. The one is Explorer, at Settings > Advanced (24-tools.js).
  //
  // Quick open (Ctrl/Cmd+O, the Files toolbar's Open) is the same box in
  // its second mode, 'open': pages and memories only, never an action.
  // With nothing typed it lists the documents opened last on this device
  // (recentsGet, 21-tabs.js). With a query it ranks as the palette does,
  // and ends on a Create row when no page has exactly the typed name.
  //
  // With nothing typed the command palette lists the actions run last
  // first (localStorage.latActUse, action id to the time it ran), then the
  // rest as registered. The order is read once, as the box opens. With a
  // query the score decides and recent use only breaks a tie. A run is
  // noted here, or at its home: a click on a control that carries data-action.
  const PALETTE_ONLY = ['explorer'];
  const pal = document.createElement('div');
  pal.id = 'palette';
  pal.className = 'dlg palette';
  pal.hidden = true;
  pal.setAttribute('role', 'dialog');
  pal.setAttribute('aria-modal', 'true');
  pal.setAttribute('aria-label', 'Command palette');
  pal.innerHTML = '<div class="dlgbox palbox">'
    + '<input id="palin" type="text" role="combobox" aria-expanded="true" aria-controls="pallist"'
    + ' aria-autocomplete="list" aria-label="Command palette" placeholder="run an action or open a page"'
    + ' autocomplete="off" spellcheck="false">'
    + '<div id="pallist" class="pallist" role="listbox" aria-label="Results"></div></div>';
  document.body.append(pal);
  const palIn = $('palin'), palList = $('pallist');
  let palRows = [];      // what is on screen: {kind, a?, key?}
  let palSel = 0;
  let palFrom = null;    // focus to hand back on close
  let palMode = 'cmd';   // 'cmd', or 'open' for quick open
  const PAL_MODES = {
    cmd: { label: 'Command palette', ph: 'run an action or open a page' },
    open: { label: 'Open a page', ph: 'open a page' },
  };

  // Subsequence match, case-insensitive. Lower is better: the query as a
  // word start, then anywhere as one run, then spread out (tighter first).
  // null is no match.
  function palScore(q, s) {
    const t = s.toLowerCase();
    const at = t.indexOf(q);
    if (at === 0 || (at > 0 && /[^a-z0-9]/.test(t[at - 1]))) return at / 1e4;
    if (at > 0) return 1 + at / 1e4;
    let i = 0, first = -1, last = -1;
    for (let j = 0; j < t.length && i < q.length; j++) {
      if (t[j] !== q[i]) continue;
      if (first < 0) first = j;
      last = j;
      i++;
    }
    return i === q.length ? 2 + (last - first) / 1e4 : null;
  }
  // an action is listed while its home is there to use: present, not
  // hidden (a pane tab's own section does not count), not disabled. A home
  // built only while open says so itself (when).
  const palUsable = (a) => {
    if (PALETTE_ONLY.includes(a.id)) return true;
    if (a.when) return a.when();
    const el = actionHome(a.id);
    return !!el && !el.disabled && !el.closest('[hidden]:not([data-pane])');
  };
  let palUse = {};       // latActUse as the box opened
  const palUseGet = () => {
    let v = null;
    try { v = JSON.parse(localStorage.latActUse || '{}'); } catch {}
    return v && typeof v === 'object' && !Array.isArray(v) ? v : {};
  };
  const palTime = (a) => (palUse[a.id] > 0 && typeof palUse[a.id] === 'number' ? palUse[a.id] : 0);
  let palRunning = false;  // a palette run's own click on a home is not a second run
  function palNote(id) {
    if (palRunning || !ACTIONS.some((a) => a.id === id)) return;
    try { localStorage.latActUse = JSON.stringify({ ...palUseGet(), [id]: Date.now() }); } catch {}
  }
  document.addEventListener('click', (e) => {
    // only a control that is itself a home; a container home (a section)
    // is not run by a click on something inside it
    const h = e.target.closest && e.target.closest('button, a, input, [role=tab]');
    if (h && h.dataset.action) palNote(h.dataset.action);
  }, true);
  const palScoreAny = (q, names) => {
    let best = null;
    for (const s of names) {
      if (!s) continue;
      const sc = palScore(q, s);
      if (sc !== null && (best === null || sc < best)) best = sc;
    }
    return best;
  };
  const ranked = (q, items, name, tie = () => 0) => items
    .map((x, i) => {
      const v = name(x);
      return { x, i, s: Array.isArray(v) ? palScoreAny(q, v) : palScore(q, v) };
    })
    .filter((r) => r.s !== null)
    .sort((a, b) => a.s - b.s || tie(b.x) - tie(a.x) || a.i - b.i)
    .map((r) => r.x);

  const palDocs = () => nodes.filter((n) => n.page).map((n) => ({ kind: 'page', key: n.path, label: displayPath(n.path) }))
    .concat(knowKeys.map((k) => ({ kind: 'know', key: k.key.replace(/^\//, '') })));
  // the 10 newest recents still there, without the document in front. A
  // tree or memory list not loaded yet cannot say a document is gone.
  function palRecent() {
    const docs = palDocs();
    const f = activeTab && !activeTab.ship ? activeTab : {};
    return recentsGet().filter((r) => !(r.kind === f.kind && r.key === f.key)
      && ((r.kind === 'page' ? !nodes.length : !knowHave)
        || docs.some((d) => d.kind === r.kind && d.key === r.key))).slice(0, 10)
      .map((r) => (r.kind === 'page' ? { ...r, label: displayPath(r.key) } : r));
  }
  // the Create row's page: the typed name, when it names something and
  // no page has exactly that name (typedPage, 35-pages.js)
  function palNew() {
    const raw = palIn.value.trim();
    const tp = typedPage(raw);
    if (!tp || nodes.some((n) => n.page && n.path === tp.rn.name)) return null;
    return { key: tp.rn.name, label: tp.rn.dname || tp.rn.dnames ? raw : tp.rn.name };
  }

  function palPaint() {
    const q = palIn.value.trim().toLowerCase();
    const docNames = (d) => (d.label && d.label !== d.key ? [d.label, d.key] : d.key);
    if (palMode === 'open') {
      palRows = q ? ranked(q, palDocs(), docNames).slice(0, 50) : palRecent();
      const made = q && palNew();
      if (made) palRows.push({ kind: 'create', key: made.key, label: made.label });
    } else {
      const acts = ACTIONS.filter(palUsable);
      palRows = (q ? ranked(q, acts, (a) => a.name, palTime)
        : acts.sort((a, b) => palTime(b) - palTime(a))).map((a) => ({ kind: 'action', a }));
      if (q) palRows = palRows.concat(ranked(q, palDocs(), docNames).slice(0, 50));
    }
    palSel = 0;
    palList.textContent = '';
    palRows.forEach((r, i) => {
      const row = document.createElement('div');
      row.className = 'palrow';
      row.id = 'palr' + i;
      row.setAttribute('role', 'option');
      row.dataset.kind = r.kind;
      const name = document.createElement('span');
      name.className = 'palname';
      const home = document.createElement('span');
      home.className = 'palhome muted';
      if (r.kind === 'action') {
        name.textContent = r.a.name;
        home.textContent = r.a.home;
      } else {
        row.dataset.key = r.key;
        const shown = r.label || r.key;
        name.textContent = r.kind === 'create' ? 'Create ' + shown : shown;
        if (r.label && r.label !== r.key) row.title = r.key;
        home.textContent = { page: 'Page', know: 'Memory', create: 'New page' }[r.kind];
      }
      row.append(name, home);
      if (r.kind === 'action' && r.a.keys) {
        const k = document.createElement('kbd');
        k.className = 'palkeys';
        k.textContent = r.a.keys;
        row.append(k);
      }
      // mousedown, so the input keeps focus until the row runs
      row.onmousedown = (e) => e.preventDefault();
      row.onclick = (e) => palRun(i, e);
      palList.append(row);
    });
    if (!palRows.length) {
      const none = document.createElement('div');
      none.className = 'muted palnone';
      none.textContent = palMode === 'open' && !q ? 'no recent pages' : 'nothing matches';
      palList.append(none);
    }
    palMark();
  }
  function palMark() {
    palRows.forEach((_, i) => {
      const row = $('palr' + i);
      const on = i === palSel;
      row.classList.toggle('on', on);
      row.setAttribute('aria-selected', on ? 'true' : 'false');
      if (on) row.scrollIntoView({ block: 'nearest' });
    });
    if (palRows.length) palIn.setAttribute('aria-activedescendant', 'palr' + palSel);
    else palIn.removeAttribute('aria-activedescendant');
  }

  // the memory list loads when its tab is first shown (95-know.js), and
  // the palette lists memories too. Quick open asks for it only once a
  // query is typed, so opening it sends nothing to the ship.
  let palKnowing = false;
  function palKnow() {
    if (knowHave || palKnowing) return;
    palKnowing = true;
    loadKnow().then(() => { palKnowing = false; if (!pal.hidden) palPaint(); });
  }
  function palShow(mode = 'cmd') {
    if (!pal.hidden && mode === palMode) { palIn.select(); return; }
    if (pal.hidden) palFrom = document.activeElement;
    palMode = mode;
    pal.setAttribute('aria-label', PAL_MODES[mode].label);
    palIn.setAttribute('aria-label', PAL_MODES[mode].label);
    palIn.placeholder = PAL_MODES[mode].ph;
    pal.hidden = false;
    palIn.value = '';
    palUse = palUseGet();
    palPaint();
    palIn.focus();
    if (mode === 'cmd') palKnow();
  }
  function palClose() {
    if (pal.hidden) return;
    pal.hidden = true;
    const f = palFrom; palFrom = null;
    if (f && f.isConnected) f.focus();
  }
  // closed first, so what the row opens (a menu, a dialog, a tab) gets
  // the focus, not the palette's leftover
  function palRun(i, ev) {
    const r = palRows[i];
    if (!r) return;
    if (r.kind === 'create') { palCreate(); return; }
    palClose();
    if (r.kind === 'action') {
      palNote(r.a.id);
      palRunning = true;
      try { r.a.run(ev); } finally { palRunning = false; }
      return;
    }
    openIn(r.kind, r.key, { ev });
    drawersClose();
  }
  // quick open's Create: the typed name, through the road a named page
  // takes (createNamed, 35-pages.js), so unsaved text in front is saved
  // or asked about first. Never a page with no name, never the Inbox.
  // A name a page already has opens that page (Shift+Enter on it).
  function palCreate(ev) {
    const typed = palIn.value.trim();
    if (!typed) return;
    const tp = typedPage(typed);
    if (!tp) { st(NO_NAME, false); return; }
    const made = palNew();
    palClose();
    if (made) createNamed(typed);
    else openIn('page', tp.rn.name, { ev });
    drawersClose();
  }
  paletteOpen = () => palShow();   // the ribbon's button (24-tools.js)

  palIn.oninput = () => {
    palPaint();
    if (palMode === 'open' && palIn.value.trim()) palKnow();
  };
  palIn.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!palRows.length) return;
      palSel = (palSel + (e.key === 'ArrowDown' ? 1 : -1) + palRows.length) % palRows.length;
      palMark();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (palMode === 'open' && e.shiftKey) palCreate(e);
      else palRun(palSel, e);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      palClose();
    }
  });
  // a click on the backdrop, outside the box, closes it
  pal.addEventListener('mousedown', (e) => { if (e.target === pal) palClose(); });

  // Ctrl/Cmd+K, and Ctrl/Cmd+P as its alias, which never reaches the print
  // dialog. K is the app's own chord in vim too (27-vim.js hands it back),
  // so it opens the palette from anywhere. Vim keeps P while the editor has
  // focus, the rule Ctrl+E follows (23-tabhead.js). Ctrl/Cmd+O, quick open,
  // goes where K goes: vim binds no O chord. An open dialog is left to
  // finish first. Capture phase on window, ahead of vim's handler on the
  // textarea.
  addEventListener('keydown', (e) => {
    if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey) return;
    const k = e.key.toLowerCase();
    if (k !== 'k' && k !== 'p' && k !== 'o') return;
    e.preventDefault();
    if (k === 'p' && localStorage.edVim === '1' && document.activeElement === src) return;
    if (!$('dlg').hidden) return;
    palShow(k === 'o' ? 'open' : 'cmd');
  }, true);

  // for the browser suites, which cannot reach this scope
  //  `applies`: a home built on demand (a page menu item, a row's own
  //  control) says by its when() whether it is there to be found now
  window.latPalette = { ids: () => ACTIONS.map((a) => a.id), only: PALETTE_ONLY,
    applies: (id) => { const a = ACTIONS.find((x) => x.id === id); return !!a && (!a.when || !!a.when()); } };
