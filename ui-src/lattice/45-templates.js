  // Save, the button and Cmd+S alike. Nothing while the tab in front is not
  // a document (a tool tab): what the editor holds then is a parked tab's
  // buffer, and writing it from a screen that does not show it would leave
  // that tab's snap claiming unsaved work the ship already has.
  // grubPath first: it is the only mode with no `current`, and page save()
  // would write to the wrong place (or nowhere) while a grub is open.
  // Cmd+S matters more there than elsewhere, since grub mode has no autosave.
  const saveFront = () => {
    if (!docFront()) return;
    if (grubPath) saveGrub();
    else if (mode === 'know') saveKnow();
    else save();
  };
  $('save').onclick = saveFront;
  // ── post-creation guide bar for folder templates (such as `site`) ────────
  // Shown right above #docarea while viewing the created folder or any page
  // inside it, so the user sees the folder contents, can switch between the
  // rendered site preview and editing, and can publish the whole folder in
  // one action (or open the folder's full Sharing panel).
  let tmplBanner = null;
  let tmplPublishing = false;
  const tmplBar = document.createElement('div');
  tmplBar.id = 'tmplbar';
  tmplBar.className = 'lnkcf tmplbar';
  tmplBar.hidden = true;
  tmplBar.setAttribute('role', 'status');
  const tmplBtn = (label, fn, cls) => {
    const b = document.createElement('button');
    b.type = 'button';
    if (cls) b.className = cls;
    b.textContent = label;
    b.onclick = fn;
    return b;
  };
  async function publishTemplateFolder(folder) {
    if (tmplPublishing) return;
    if (treeShare(folder) !== 'clearweb' && !(await askPublish())) return;
    tmplPublishing = true;
    tmplPaint();
    stWork('publishing ' + folder + '\u2026');
    let r = null;
    try {
      r = await mutate(api + '/page-share-dir?name=' + encodeURIComponent(folder) + '&mode=clearweb');
      if (!r || !r.ok) { st('publish failed' + await errText(r), false); return; }
      await loadTree();
      const fn = nodes.find((n) => !n.page && n.path === folder);
      if (fn && fn.dshare !== 'clearweb') fn.dshare = 'clearweb';
      if (curFolder === folder) showShare('clearweb');
      st('published ' + displayPath(folder) + ' at /c/' + folder + '/');
    } finally {
      tmplPublishing = false;
      tmplPaint();
    }
  }
  function tmplPaint() {
    if (!tmplBanner) { tmplBar.hidden = true; return; }
    const { folder, tmpl } = tmplBanner;
    const exists = nodes.some((n) => n.path === folder || n.path.startsWith(folder + '/'));
    if (!exists) { tmplBanner = null; tmplBar.hidden = true; return; }
    const active = mode !== 'know' && !grubPath
      && (curFolder === folder || (current && (current === folder || current.startsWith(folder + '/'))));
    if (!active) { tmplBar.hidden = true; return; }
    const d = $('docarea');
    if (d && !tmplBar.isConnected) d.before(tmplBar);
    const pages = nodes.filter((n) => n.page && n.path.startsWith(folder + '/'));
    const leaves = pages.map((p) => p.dname || p.path.slice(folder.length + 1)).sort();
    const shown = displayPath(folder);
    const share = treeShare(folder);
    const hasIndex = nodes.some((n) => n.page && n.path === folder + '/index');
    const hasWelcome = nodes.some((n) => n.page && n.path === folder + '/welcome');
    const onIndex = curFolder === folder || current === folder + '/index';
    const reading = !!(activeTab && activeTab.read);
    tmplBar.textContent = '';
    const msg = document.createElement('span');
    if (share === 'clearweb') {
      msg.append('Published "', shown, '/" to the web at ');
      const a = document.createElement('a');
      a.href = cwUrl(folder + '/');
      a.target = '_blank';
      a.rel = 'noopener';
      a.textContent = '/c/' + folder + '/';
      msg.append(a, '.');
    } else if (share === 'shared') {
      msg.textContent = 'Shared "' + shown + '/" over Urbit. Choose clearweb in Folder sharing to also put it on the web.';
    } else {
      const list = leaves.length
        ? ' (' + pages.length + ' page' + (pages.length === 1 ? '' : 's') + ': '
          + leaves.slice(0, 5).join(', ') + (leaves.length > 5 ? ', \u2026' : '') + ')'
        : '';
      msg.textContent = 'Created ' + tmpl + ' folder "' + shown + '/"' + list
        + '. Preview the site below, edit pages in Files, or publish the whole folder when ready.';
    }
    tmplBar.append(msg);
    if (hasIndex && (!onIndex || !reading)) {
      tmplBar.append(tmplBtn('Preview site', async () => {
        if (current !== folder + '/index') await openIn('page', folder + '/index');
        setRead(true);
      }));
    }
    if (hasWelcome && current !== folder + '/welcome') {
      tmplBar.append(tmplBtn('Edit welcome', async () => {
        await openIn('page', folder + '/welcome');
        setRead(false);
      }));
    }
    if (share !== 'clearweb') {
      const pb = tmplBtn(tmplPublishing ? 'Publishing\u2026' : 'Publish to web',
        () => publishTemplateFolder(folder), 'primary');
      pb.disabled = tmplPublishing;
      tmplBar.append(pb);
    } else {
      tmplBar.append(tmplBtn('Copy web link', () => copyLink(cwUrl(folder + '/'))));
    }
    tmplBar.append(tmplBtn('Folder sharing', async () => {
      await pickFolder(folder, { preview: true });
      paneTab('r', 'page');
      paneOpen('r', true);
    }));
    const close = tmplBtn('\u00d7', () => { tmplBanner = null; tmplBar.hidden = true; });
    close.setAttribute('aria-label', 'Dismiss');
    close.title = 'Dismiss';
    tmplBar.append(close);
    tmplBar.hidden = false;
  }
  const tmplShow = (folder, tmpl) => { tmplBanner = { folder, tmpl }; tmplPaint(); };
  if (pname) pname.addEventListener('input', tmplPaint);

  // ── new page-tree from a template ────────────────────────────────────────
  // Templates stamp out a whole tree (the `site` template is four pages), and
  // each page is its own writer round-trip, so this is deliberately slow and
  // says so. Instantiation rewrites the template's self-references to the name
  // you choose.
  async function newFromTemplate() {
    let names = [];
    try {
      const r = await busyFetch(api + '/template-list');
      if (r.ok) names = (await r.json()).templates || [];
    } catch {}
    if (!names.length) { st('no templates available', false); return; }
    const tmpl = await askChoice('start from which template?', names, 'next');
    if (!tmpl) return;
    const baseDir = folderCtx && folderCtx !== 'inbox' ? folderCtx : '';
    let seed = baseDir ? baseDir + '/' + tmpl : tmpl;
    let err = '';
    for (;;) {
      const typed = await askName(err + 'name for the new ' + tmpl, seed, 'create', true);
      if (!typed) return;
      const rn = realName(typed);
      if (!rn) { err = NO_NAME + ' '; seed = typed; continue; }
      const name = rn.name;
      stWork('creating ' + name + ' from ' + tmpl + '\u2026 (one save per page)');
      let r = null;
      try {
        r = await mutate(api + '/template-new?template=' + encodeURIComponent(tmpl) +
          '&name=' + encodeURIComponent(name) + dnameQ(rn));
      } catch {}
      if (r && (r.ok || r.offline)) {
        await loadTree();
        revealFolder(name);
        // a multi-page template lands as a folder. Open its index in Read mode
        // so the rendered site appears immediately, else the page itself, else
        // select the new folder.
        const has = (p) => nodes.some((n) => n.page && n.path === p);
        const isDir = !has(name) && nodes.some((n) => n.page && n.path.startsWith(name + '/'));
        if (has(name)) {
          await openIn('page', name);
          const nd = nodes.find((n) => n.page && n.path === name);
          if (nd && nd.kind === 'hoon') setRead(true);
        } else if (has(name + '/index')) {
          await openIn('page', name + '/index');
          setRead(true);
          tmplShow(name, tmpl);
        } else if (nodes.some((n) => !n.page && n.path === name)) {
          await pickFolder(name, { preview: true });
          if (isDir) tmplShow(name, tmpl);
        }
        st('created ' + (rn.dname || name) + ' from ' + tmpl);
        return;
      }
      // the server refused this name: loop back into askName seeded with what
      // the user typed (keeping the template pick), showing the reason in the
      // dialog so the retry is an edit not a redo
      const why = r && r.status === 409 ? 'a page or folder by that name exists'
        : 'template failed' + await errText(r);
      st(why, false);
      err = why + '. ';
      seed = typed;
    }
  }
  $('newtmpl').onclick = newFromTemplate;
  // Prominent + New button opens the visual document-type popover.
  $('newfile').onclick = () => openNewMenu($('newfile'));
  $('newfolder').onclick = newFolder;
  window.addEventListener('keydown', (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key === 's') {
      e.preventDefault();
      saveFront();
    }
  });
  // Applies the list-continuation edit if the caret is in a list. Shared by
  // the keydown path and the beforeinput path below, which is the ONLY one a
  // phone reliably takes.
  // prose kinds get list behaviour; anything else is code, where "- " and
  // "1." are just characters. know memories are prose, so markdown rules.
  const proseFlavor = () => {
    if (mode === 'know') return 'md';
    return ['md', 'text', 'gmi'].includes(pkind.value) ? pkind.value : null;
  };
  // Apply a {from, to, text, caret} edit from the pure list functions.
  // execCommand keeps the textarea's OWN undo stack, so Ctrl+Z steps back
  // through these edits like any typing. Assigning src.value wipes that
  // stack outright (the old Tab handler's sin). Deprecated, not gone, and
  // there is no replacement that preserves undo; setRangeText is the
  // fallback when an engine refuses.
  const applyEdit = (r) => {
    src.setSelectionRange(r.from, r.to);
    let ok = false;
    try { ok = document.execCommand('insertText', false, r.text); } catch {}
    if (!ok) src.setRangeText(r.text, r.from, r.to, 'end');
    src.setSelectionRange(r.caret, r.caretEnd == null ? r.caret : r.caretEnd);
    edited();
  };
  const continueList = () => {
    if (src.readOnly) return false;
    const flavor = proseFlavor();
    if (!flavor) return false;
    const r = listEnter(src.value, src.selectionStart, src.selectionEnd, flavor);
    if (!r) return false;
    applyEdit(r);
    return true;
  };
  let plainBreak = false;
  // A soft keyboard usually does NOT report Enter as a keydown. Android and
  // GBoard send keyCode 229 (or key "Unidentified") because the IME owns the
  // composition, so the keydown branch below never matched and lists simply
  // did not continue on a phone. beforeinput carries insertLineBreak on every
  // engine that matters, which is why the real handler hangs off it too.
  //
  // On a desktop press keydown gets there first and calls preventDefault,
  // which cancels beforeinput, so exactly one of these two ever fires.
  src.addEventListener('beforeinput', (e) => {
    if (e.inputType !== 'insertLineBreak' && e.inputType !== 'insertParagraph') return;
    // the autocomplete owns Enter while it is open, as on the keydown path
    if (ac.open) return;
    if (plainBreak) { plainBreak = false; return; }
    if (continueList()) e.preventDefault();
  });
  src.addEventListener('keydown', (e) => {
    // autocomplete owns these keys while it is open
    if (ac.open) {
      if (e.key === 'Tab' || e.key === 'Enter') { e.preventDefault(); acAccept(); return; }
      if (e.key === 'ArrowDown') {
        e.preventDefault(); ac.sel = (ac.sel + 1) % ac.items.length; acRender(); return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault(); ac.sel = (ac.sel - 1 + ac.items.length) % ac.items.length; acRender(); return;
      }
      if (e.key === 'Escape') { e.preventDefault(); acClose(); return; }
    }
    // Smart list continuation. Prose kinds only: a "- " in a hoon or js file is
    // not a list item. Shift+Enter is the deliberate escape hatch, and it is
    // also what the browser gives a user who wants a plain newline.
    //
    // A modifier here means "just break the line", and the beforeinput handler
    // below has no modifier state of its own, so record the decision for it.
    if (e.key === 'Enter') plainBreak = e.shiftKey || e.metaKey || e.ctrlKey || e.altKey;
    if (e.key === 'Enter' && !plainBreak && continueList()) {
      e.preventDefault();
      return;
    }
    if (e.key === 'Tab') {
      e.preventDefault();
      if (src.readOnly) return;   // readOnly blocks typing, not scripted edits
      // On a list line, Tab is structure, not whitespace: indent the item a
      // level, Shift-Tab brings it back out. A multi-line selection moves
      // every list line in it together.
      const flavor = proseFlavor();
      if (flavor) {
        const r = listTab(src.value, src.selectionStart, src.selectionEnd,
          flavor, e.shiftKey ? -1 : 1);
        if (r) { applyEdit(r); return; }
      }
      // Shift-Tab outside a list has nothing to take back
      if (e.shiftKey) return;
      applyEdit({ from: src.selectionStart, to: src.selectionEnd,
        text: '  ', caret: src.selectionStart + 2 });
    }
  });

  // ── the same two moves, reachable by thumb ────────────────────────────────
  // A soft keyboard has no Tab key at all — the keydown branch above simply
  // never fires on a phone, the same hole Enter had before beforeinput. There
  // is no beforeinput for Tab, so mobile gets buttons: a small floating pair
  // that exists only while the caret sits somewhere listTab
  // would actually act. The predicate IS listTab: the cluster shows exactly
  // when a tap would do something, fences and gemtext included, because it
  // asks the same function the tap will call.
  const ltab = (dir) => {
    if (src.readOnly) return;
    const flavor = proseFlavor();
    if (!flavor) return;
    const r = listTab(src.value, src.selectionStart, src.selectionEnd, flavor, dir);
    if (r) applyEdit(r);
  };
  const lbtns = document.createElement('div');
  lbtns.id = 'lbtns';
  for (const [id, glyph, title, dir] of [
    ['loutd', '\u21e4', 'list item out a level', -1],
    ['lind', '\u21e5', 'list item in a level', 1],
  ]) {
    const b = document.createElement('button');
    b.id = id; b.type = 'button'; b.textContent = glyph;
    b.title = title; b.setAttribute('aria-label', title);
    // pointerdown + preventDefault: the tap must NOT move focus off the
    // textarea, or the keyboard drops and the caret (the thing the edit is
    // FOR) is gone before the handler runs.
    b.addEventListener('pointerdown', (e) => { e.preventDefault(); ltab(dir); });
    lbtns.appendChild(b);
  }
  // inside .ws, not body: at phone width it is a grid item laid over the
  // center's bottom corner (the 820px block). By id,
  // not the `ws` binding — that const lives in 85-layout.js, which
  // evaluates AFTER this file (TDZ: reaching it here killed the bundle).
  $('ws').appendChild(lbtns);
  // shown while either direction would act. selectionchange covers taps and
  // caret movement; input covers typing a marker into existence. Debounced:
  // listTab scans fences over the whole document, which is nothing for the
  // documents phones edit but not worth running per keystroke.
  let lbTimer = null;
  const lbPaint = () => {
    clearTimeout(lbTimer);
    lbTimer = setTimeout(() => {
      const flavor = document.activeElement === src && !src.readOnly && proseFlavor();
      const on = !!flavor && !!(
        listTab(src.value, src.selectionStart, src.selectionEnd, flavor, 1) ||
        listTab(src.value, src.selectionStart, src.selectionEnd, flavor, -1));
      lbtns.classList.toggle('on', on);
    }, 120);
  };
  document.addEventListener('selectionchange', lbPaint);
  src.addEventListener('input', lbPaint);
  src.addEventListener('blur', lbPaint);
