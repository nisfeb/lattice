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
  <select id="pkind">${KINDS.map((k) => `<option value="${k}">${docTypeLabel(k)}</option>`).join('')}</select>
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
  // Clicking the document title edits it inline right in the tab header,
  // like editing a document title instead of a raw filesystem move dialog.
  // On a phone, tapping opens the name sheet with full wrapped path, Copy,
  // and Rename.
  let titleEditEl = null;
  let titleEditTab = null;
  let titleEditCancel = null;
  let titleEditSame = null;
  function titleEditClose(refocus = false) {
    if (!titleEditEl) return;
    titleEditEl.remove();
    titleEditEl = null;
    titleEditTab = null;
    titleEditCancel = null;
    titleEditSame = null;
    const p = $('tpath');
    p.hidden = false;
    if (refocus && p.isConnected) p.focus();
  }
  function startTitleEdit() {
    if (!docFront() || grubPath || viewingRev !== null) return;
    if (current && mode !== 'know' && linkOf(current)) return;
    const isFolder = curFolder !== null;
    const isUnsaved = !current && !isFolder && nameable();
    const isKnow = mode === 'know' && !!current;
    if (!isFolder && !isUnsaved && !current) return;
    if (titleEditEl) return;
    const t = activeTab;
    const origCurrent = current;
    const origFolder = curFolder;
    const origMode = mode;
    const origGrub = grubPath;
    const origSeq = typeof openSeq === 'number' ? openSeq : null;
    const sameDoc = () => {
      if (activeTab !== t || grubPath !== origGrub || mode !== origMode || viewingRev !== null) return false;
      if (origSeq !== null && openSeq !== origSeq) return false;
      if (isFolder) return curFolder === origFolder;
      if (isUnsaved) return curFolder === null && (current === null || origSeq !== null);
      return curFolder === null && current === origCurrent;
    };
    const p = $('tpath');
    const fullShown = isUnsaved
      ? ((pname.value || '').trim() ? displayPath(pname.value.trim()) : '')
      : isKnow ? origCurrent : displayPath(isFolder ? origFolder : origCurrent);
    const cut = fullShown.lastIndexOf('/');
    const dir = cut > 0 ? fullShown.slice(0, cut) : '';
    const leaf = cut >= 0 ? fullShown.slice(cut + 1) : fullShown;
    if (isUnsaved) clearTimeout(autoTimer);
    const wrap = document.createElement('span');
    wrap.id = 'tpath-edit';
    wrap.className = 'tpathed';
    if (dir) {
      const pre = document.createElement('span');
      pre.className = 'tdir';
      pre.textContent = dir + '/';
      wrap.append(pre);
    }
    const inp = document.createElement('input');
    inp.id = 'tpath-in';
    inp.className = 'tpath-in';
    inp.type = 'text';
    inp.autocomplete = 'off';
    inp.spellcheck = false;
    inp.value = leaf;
    inp.placeholder = isFolder ? 'Folder name' : 'Untitled ' + docType(pkind.value).name.split(' / ')[0];
    inp.setAttribute('aria-label', isFolder ? 'Folder name' : 'Document title');
    wrap.append(inp);
    let done = false;
    const cancel = (refocus = true) => {
      if (done) return;
      done = true;
      titleEditClose(refocus);
      if (isUnsaved && dirty && sameDoc()) autosave();
    };
    const commit = async () => {
      if (done) return;
      done = true;
      const rawTrim = inp.value.trim();
      const rooted = rawTrim.startsWith('/');
      const raw = normPath(rawTrim);
      titleEditClose(false);
      if (!sameDoc()) return;
      if (!raw || (!rooted && raw === leaf)) {
        if (isUnsaved && dirty && sameDoc()) autosave();
        return;
      }
      const typed = rooted || raw.includes('/') ? raw : (dir ? dir + '/' + raw : raw);
      const rn = realName(typed);
      if (!rn) {
        st(NO_NAME, false);
        if (isUnsaved && dirty && sameDoc()) autosave();
        return;
      }
      if (isUnsaved) {
        await nameFirstApply(t, rn);
      } else if (isFolder) {
        if (rn.name !== origFolder || !sameDnames(origFolder, rn)) await renameFolderTo(origFolder, rn);
      } else if (isKnow) {
        if (rn.name !== origCurrent) await renameKnowTo(origCurrent, rn.name);
      } else {
        const from = origCurrent;
        if (rn.name === from && sameDnames(from, rn)) return;
        const mv = await movePage(from, rn.name, rn);
        if (mv) {
          const sameDir = (from.includes('/') ? from.slice(0, from.lastIndexOf('/')) : '')
            === (rn.name.includes('/') ? rn.name.slice(0, rn.name.lastIndexOf('/')) : '');
          st((sameDir ? 'renamed to ' : 'moved to ') + (rn.dname || rn.name) + (mv.offline ? ' offline' : ''));
          if (mode !== 'know' && !grubPath && (current === from || current === rn.name)) openPage(rn.name);
        }
      }
    };
    inp.onkeydown = (e) => {
      if (e.key === 'Enter') { e.preventDefault(); commit(); }
      else if (e.key === 'Escape') { e.preventDefault(); cancel(true); }
    };
    inp.onblur = () => commit();
    p.hidden = true;
    p.after(wrap);
    titleEditEl = wrap;
    titleEditTab = t;
    titleEditCancel = cancel;
    titleEditSame = sameDoc;
    inp.focus();
    inp.select();
  }
  $('tpath').onclick = () => {
    if (!docFront()) return;
    if (isMobile()) nameSheet(); else startTitleEdit();
  };
  clickAction('tback', 'Back', 'Tab header', 'Alt+Left');
  clickAction('tfwd', 'Forward', 'Tab header', 'Alt+Right');
  clickAction('tpath', 'Rename document', 'Tab header');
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
    tmplPaint();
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
    if (titleEditCancel && (titleEditTab !== activeTab || !titleEditSame())) titleEditCancel(false);
    const tool = !docFront();
    const v = tool ? TAB_KINDS[activeTab.kind].label(activeTab) : (pname.value || '').trim();
    const shown = !tool && v && mode !== 'know' && !grubPath && !linkOf(v) ? displayPath(v) : v;
    const p = $('tpath');
    p.disabled = tool;
    if (!tool && !v && !grubPath && mode !== 'know' && curFolder === null) {
      fitStop(p);
      const untitled = 'Untitled ' + docType(pkind.value).name.split(' / ')[0];
      p.textContent = untitled;
      p.classList.add('muted');
      p.title = 'Click to name this document · ' + docTypeLabel(pkind.value);
      return;
    }
    if (!tool && shown && shown.includes('/') && !isMobile()) {
      fitStop(p);
      const cut = shown.lastIndexOf('/');
      p.textContent = '';
      const dir = document.createElement('span');
      dir.className = 'tdir';
      dir.textContent = shown.slice(0, cut + 1);
      const leaf = document.createElement('span');
      leaf.className = 'tname';
      leaf.textContent = shown.slice(cut + 1);
      p.append(dir, leaf);
    } else {
      fitName(p, shown || 'no page open');
    }
    p.classList.toggle('muted', !v);
    p.title = v && !tool
      ? (shown !== v ? shown + ' (' + v + ')' : shown) + ' · ' + docTypeLabel(pkind.value)
      : '';
    if (typeof aiContextChanged === 'function') aiContextChanged();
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
    if (titleEditCancel && (titleEditTab !== activeTab || !titleEditSame())) titleEditCancel(false);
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
      btn('rename', 'Rename', () => $('mv').click());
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
        const d = docType(k);
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'kopt';
        b.setAttribute('role', 'menuitemradio');
        b.setAttribute('aria-checked', k === pkind.value ? 'true' : 'false');
        b.dataset.kind = k;
        b.innerHTML = ico(d.icon) + '<span></span>';
        b.lastChild.textContent = docTypeLabel(k);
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
