  // ── tab header ───────────────────────────────────────────────────────────
  // Between the tab strip and the document: Back and Forward, the path of
  // what is open, Edit / Read, Save and the page menu. The name field, the
  // kind picker and the LaTeX convert button sit here in a hidden holder:
  // nothing shows them, but they are the stores and the handlers these
  // buttons call (#pname, #pkind, #texconv), as #mv and #del in the Page tab
  // are.
  //
  // Save is an icon on a phone while a grub is in front, the one document
  // with no autosave and, there, no keyboard for Ctrl+S. Everywhere else it
  // is hidden: pages and memories autosave, and the desktop has Ctrl+S and
  // the File menu, which clicks #save, as vim's :w does.
  //
  // Edit and Read are one choice per tab, kept on the tab (`read`, which
  // 21-tabs.js persists). There is no split: Edit hides the preview, Read
  // hides the editor.

  // the page kinds: the hidden picker's options and the page menu's Kind list
  const KINDS = ['md', 'gmi', 'html', 'text', 'js', 'css', 'tex', 'fodt', 'fods', 'geojson', 'scad', 'hoon'];
  const tabHead = document.createElement('div');
  tabHead.id = 'tabhead';
  tabHead.className = 'tabhead';
  tabHead.innerHTML =
    sbtn('id="tback" data-action="tback"', 'left', 'Back', 'Alt+Left') +
    sbtn('id="tfwd" data-action="tfwd"', 'right', 'Forward', 'Alt+Right') +
    '<button type="button" id="tpath" class="tpath" data-action="tpath"></button>' +
    '<div id="tread" class="tread" role="group" aria-label="Edit or Read">' +
      '<button type="button" data-r="0" data-action="edit">' + ico('pen') + '<span>Edit</span></button>' +
      '<button type="button" data-r="1" data-action="read">' + ico('eye') + '<span>Read</span></button>' +
    '</div>' +
    sbtn('id="save"', 'save', 'Save', 'Ctrl+S') +
    sbtn('id="tmenu" data-action="tmenu" aria-haspopup="menu"', 'dots', 'Page menu') +
    `<span id="tholder" hidden>
  <input id="pname" autocomplete="off" spellcheck="false">
  <select id="pkind">${KINDS.map((k) => `<option value="${k}">${k}</option>`).join('')}</select>
  <!-- LaTeX conversion runs on the user's own machine (71-latex.js); the
       page menu's Convert to HTML clicks this -->
  <button type="button" id="texconv" hidden>convert to html</button>
</span>`;
  $('docarea').before(tabHead);
  pname = $('pname'); pkind = $('pkind');
  // a phone shows the two as icons only, for the path's room
  for (const b of $('tread').children) {
    b.title = 'Edit / Read (Ctrl+E)';
    b.setAttribute('aria-label', b.textContent);
  }
  $('tback').onclick = () => tabBack();
  $('tfwd').onclick = () => tabFwd();
  // the move / rename flow of the controls pane, unchanged. A tab that is
  // not a document shows only its title there. On a phone the path is
  // cut from the front to fit (fitName), so a tap shows the whole name
  // first, with Copy and Rename (the same flow) under it.
  $('tpath').onclick = () => {
    if (!docFront()) return;
    if (isMobile()) nameSheet(); else $('mv').click();
  };
  clickAction('tback', 'Back', 'Tab header', 'Alt+Left');
  clickAction('tfwd', 'Forward', 'Tab header', 'Alt+Right');
  clickAction('tpath', 'Move or rename', 'Tab header');
  clickAction('edit', 'Edit', 'Tab header', 'Ctrl+E');
  clickAction('read', 'Read', 'Tab header', 'Ctrl+E');
  clickAction('tmenu', 'Page menu', 'Tab header');

  // Read for the tab in front. Entering it shows the preview, which skipped
  // its renders while off screen (60-preview.js)
  function applyRead() {
    const on = !!(activeTab && activeTab.read);
    const was = ws.classList.contains('ve');
    ws.classList.toggle('ve', !on);
    ws.classList.toggle('vp', on);
    for (const b of $('tread').children) {
      const p = (b.dataset.r === '1') === on;
      b.classList.toggle('on', p);
      b.setAttribute('aria-pressed', p ? 'true' : 'false');
    }
    if (on && was) showPreview();
    // a scad page's 3D pane shows in Read, and beside the editor in Edit
    scadFollow();
    // the vim indicator reads PREVIEW in Read
    if (window.latVimSetInd) window.latVimSetInd();
  }
  function setRead(on) {
    if (!activeTab || !docFront()) return;
    activeTab.read = !!on;
    tabsSave();
    applyRead();
  }
  for (const b of $('tread').children) b.onclick = () => setRead(b.dataset.r === '1');
  const toggleRead = () => setRead(!(activeTab && activeTab.read));
  // the desktop View menu evals these (desktop/src/main.rs)
  window.latSetRead = setRead;
  addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && (e.key === 'e' || e.key === 'E')
      // vim keeps Ctrl+E (scroll) while the editor has focus
      && !(localStorage.edVim === '1' && document.activeElement === src)) {
      e.preventDefault();
      toggleRead();
    }
  }, true);

  function paintPath() {
    const tool = !docFront();
    const v = tool ? TAB_KINDS[activeTab.kind].label(activeTab) : (pname.value || '').trim();
    const shown = !tool && v && mode !== 'know' && !grubPath && !linkOf(v) ? displayPath(v) : v;
    const p = $('tpath');
    p.disabled = tool;
    fitName(p, shown || 'no page open');
    p.classList.toggle('muted', !v);
    p.title = v && !tool ? (shown !== v ? shown + ' (' + v + ')' : v) + ' · ' + (pkind.value || '') : '';
  }
  // every writer of the name goes through setOpen (20-state.js), which fires
  // 'input' on the field, and typing fires it natively
  pname.addEventListener('input', paintPath);
  pkind.addEventListener('change', paintPath);

  // called by paintTabs: the tab in front changed, or its stacks did. A tab
  // that is not a document (a tool, 24-tools.js) has no Edit / Read and no
  // page menu.
  function paintHead() {
    const tool = !docFront();
    $('tread').hidden = tool;
    $('tmenu').hidden = tool;
    // Save's one showing, on a phone (the 820px block): a grub in front
    $('ws').classList.toggle('grubfront', !!activeTab && activeTab.kind === 'grub');
    if (pmenuEl && pmenuTab !== activeTab) pmenuClose();
    if (nsheet && nsheetTab !== activeTab) nsheetClose();
    for (const [id, st_] of [['tback', 'back'], ['tfwd', 'fwd']]) {
      const off = !activeTab || !activeTab[st_].length;
      const b = $(id);
      b.disabled = off;
      b.setAttribute('aria-disabled', off ? 'true' : 'false');
    }
    paintPath();
    applyRead();
    toolSync();
    paintLink();      // the Page tab's link section follows the tab in front
  }

  // the name sheet: the open page's whole name, wrapped and selectable
  let nsheet = null;
  let nsheetTab = null;   // the tab it was opened for
  const nsheetClose = () => { if (nsheet) { nsheet.remove(); nsheet = null; } };
  function nameSheet() {
    if (nsheet) { nsheetClose(); return; }
    const name = (pname.value || '').trim();
    const shown = name && mode !== 'know' && !grubPath && !linkOf(name) ? displayPath(name) : name;
    const m = document.createElement('div');
    m.id = 'nsheet';
    m.className = 'dtmenu nsheet';
    m.setAttribute('role', 'dialog');
    m.setAttribute('aria-label', 'Page name');
    const full = document.createElement('div');
    full.className = 'nsfull';
    full.textContent = shown ? (shown !== name ? shown + ' (' + name + ')' : shown) : 'not named yet';
    m.append(full);
    const btn = (id, label, run) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.dataset.ns = id;
      b.textContent = label;
      b.onclick = () => { nsheetClose(); run(); };
      m.append(b);
    };
    if (name) btn('copy', 'Copy name', async () => {
      const ok = await copyText(name);
      st(ok ? 'name copied: ' + name : 'could not copy ' + name, ok);
    });
    //  a page not saved yet gets its name here (77-history.js)
    if (current || curFolder || nameable())
      btn('rename', 'Move or rename', () => $('mv').click());
    const r = $('tpath').getBoundingClientRect();
    m.style.top = r.bottom + 4 + 'px';
    document.body.append(m);
    nsheet = m;
    nsheetTab = activeTab;
  }
  addEventListener('mousedown', (e) => {
    if (nsheet && !nsheet.contains(e.target) && !$('tpath').contains(e.target)) nsheetClose();
  }, true);
  addEventListener('keydown', (e) => { if (nsheet && e.key === 'Escape') nsheetClose(); });

  // ── the page menu ────────────────────────────────────────────────────────
  // Each item calls the handler that already exists. An item that does not
  // apply to what is open is left out, not greyed: a grub has no kind, a
  // memory has no raw source.
  let pmenuEl = null;
  let pmenuTab = null;   // the tab the open menu was made for
  const pmenuClose = () => { if (pmenuEl) { pmenuEl.remove(); pmenuEl = null; } };

  // Duplicate: a new page beside this one, same kind and body, named
  // <name>-copy until the user says otherwise
  async function dupPage() {
    if (!current || grubPath || mode === 'know' || curFolder !== null) return;
    writerSync();
    const body = src.value;
    const kind = pkind.value;
    const dp = displayPath(current);
    const seed = dp !== current ? dp + ' copy' : current + '-copy';
    const picked = await askName('duplicate ' + dp + ' as:', seed, 'create');
    if (!picked) return;
    const rn = realName(picked);
    if (!rn) { st('bad name — use at least one letter or digit', false); return; }
    if (!(await guardDirty())) return;
    newFile('', false);
    newRn = rn;
    pkind.value = kind;
    setOpen(null, { shown: rn.name });
    src.value = body;
    render();
    await save();
  }

  // Download: what is in the editor now, as a file named for the last path
  // segment. A memory is markdown.
  const DLEXT = { text: 'txt' };
  function downloadDoc() {
    if (!current || grubPath || curFolder !== null) return;
    writerSync();
    const kind = mode === 'know' ? 'md' : (pkind.value || 'md');
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([src.value], { type: 'text/plain' }));
    a.download = current.split('/').pop() + '.' + (DLEXT[kind] || kind);
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  }

  // which items apply to what is open. The menu shows these and the
  // palette lists these, so the two never disagree.
  function pmenuHas() {
    const doc = !grubPath && curFolder === null;       // a page or a memory
    const page = doc && mode !== 'know';
    const has = new Set(['wrap']);
    if (page) has.add('kind');
    if (page && current) { has.add('dup'); has.add('raw'); has.add('link'); }
    if (grubUrb()) has.add('link');
    if (doc && current) { has.add('download'); has.add('del'); }
    if (doc && current && PDF_KINDS.includes(mode === 'know' ? 'md' : pkind.value)) has.add('pdf');
    if (page && linkOf(current)) has.add('linkback');
    if (askHere()) has.add('askedit');
    // a folder view: Delete is #del's folder branch, its own confirm and all
    if (!grubPath && curFolder !== null) has.add('del');
    if (page && window.__TAURI__ && (curKind === 'tex' || pkind.value === 'tex')) has.add('tex');
    if (richHere()) { has.add('source'); if (wr && wr.macros) has.add('macros'); }
    return has;
  }
  function pageMenu() {
    if (pmenuEl) { pmenuClose(); return; }
    const t = activeTab;
    if (!t) return;
    const has = pmenuHas();
    const m = document.createElement('div');
    m.className = 'dtmenu tmenu';
    m.setAttribute('role', 'menu');
    const item = (id, label, run, checked) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.setAttribute('role', checked === undefined ? 'menuitem' : 'menuitemcheckbox');
      if (checked !== undefined) b.setAttribute('aria-checked', checked ? 'true' : 'false');
      b.dataset.mi = id;
      b.dataset.action = 'pm-' + id;
      b.textContent = label;
      b.onclick = () => run(b);
      m.append(b);
      return b;
    };
    const done = (fn) => () => { pmenuClose(); fn(); };
    if (has.has('kind')) {
      const sub = document.createElement('div');
      sub.className = 'tsub';
      sub.hidden = true;
      for (const k of KINDS) {
        const b = document.createElement('button');
        b.type = 'button';
        b.setAttribute('role', 'menuitemradio');
        b.setAttribute('aria-checked', k === pkind.value ? 'true' : 'false');
        b.dataset.kind = k;
        b.textContent = k;
        b.onclick = () => {
          pmenuClose();
          if (pkind.value === k) return;
          if (!kindSwitchOk(k)) return;
          pkind.value = k;
          pkind.dispatchEvent(new Event('change'));
        };
        sub.append(b);
      }
      item('kind', 'Kind ▸', () => { sub.hidden = !sub.hidden; });
      m.append(sub);
    }
    item('wrap', 'Line wrap', done(() => flip('appWrap')), localStorage.appWrap === '1');
    if (has.has('source')) item('source', 'Source', done(() => writerSource(!writerSourceOn())), writerSourceOn());
    if (has.has('macros')) item('macros', 'Contains macros, never run here', () => {}).disabled = true;
    if (has.has('link')) item('link', 'Copy link', done(() => copyLink(grubUrb() || pageUrb(current))));
    if (has.has('dup')) item('dup', 'Duplicate', done(dupPage));
    if (has.has('download')) item('download', 'Download', done(downloadDoc));
    if (has.has('pdf')) item('pdf', 'Export PDF', done(exportOpenPdf));
    // the hidden button's title says whether pandoc is there (71-latex.js)
    if (has.has('tex')) item('tex', 'Convert to HTML', done(() => $('texconv').click())).title =
      $('texconv').title;
    if (has.has('raw')) item('raw', 'Open raw', done(() =>
      window.open(api + '/page-source?name=' + encodeURIComponent(current), '_blank', 'noopener')));
    if (has.has('linkback'))
      item('linkback', 'Move back to shared with me', done(() => linkBack(current)));
    if (has.has('askedit'))
      item('askedit', 'Request edit access', done(() => { const a = askHere(); if (a) askEdit(a.host, a.path); }));
    if (has.has('del')) item('del', 'Delete', done(() => $('del').click()));
    const r = $('tmenu').getBoundingClientRect();
    m.style.top = r.bottom + 4 + 'px';
    m.style.right = Math.max(4, innerWidth - r.right) + 'px';
    document.body.append(m);
    pmenuEl = m;
    pmenuTab = t;
    m.querySelector('button').focus();
  }
  $('tmenu').onclick = pageMenu;
  // The items are built when the menu opens, so a palette action opens it
  // and clicks the item, which is the menu's own path. Kind opens the menu
  // with its list unfolded, as clicking Kind does. Convert to HTML exists
  // only in the desktop app.
  for (const [id, name] of [['kind', 'Change page kind'], ['wrap', 'Line wrap'], ['source', 'Source view'],
    ['link', 'Copy link'], ['dup', 'Duplicate page'], ['download', 'Download'], ['pdf', 'Export PDF'], ['tex', 'Convert to HTML'],
    ['raw', 'Open raw'], ['linkback', 'Move back to shared with me'], ['askedit', 'Request edit access'], ['del', 'Delete']]) {
    if (id === 'tex' && !window.__TAURI__) continue;
    action({ id: 'pm-' + id, name, home: 'Page menu',
      when: () => docFront() && pmenuHas().has(id),
      run: () => {
        pmenuClose();
        pageMenu();
        const b = pmenuEl && pmenuEl.querySelector('[data-mi="' + id + '"]');
        if (b) b.click();
      } });
  }
  addEventListener('mousedown', (e) => {
    if (pmenuEl && !pmenuEl.contains(e.target) && !$('tmenu').contains(e.target)) pmenuClose();
  }, true);
  addEventListener('keydown', (e) => {
    if (pmenuEl && e.key === 'Escape') { pmenuClose(); $('tmenu').focus(); }
  });
