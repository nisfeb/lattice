  // ── upload (pickers + drag-and-drop, progress panel) ─────────────────────
  //  which extensions arrive as which kind is EXT_KIND, in 30-tree.js. Each
  //  path segment is slugged by slugSeg (10-shell.js), the same rule a typed
  //  page name gets.
  const upPanel = $('uppanel'), upMsg = $('upmsg'), upFill = $('upfill'), upErr = $('uperr');

  const upShow = () => { upPanel.hidden = false; upErr.textContent = ''; upFill.style.width = '0%'; };
  const upProg = (done, total, name, verb) => {
    upMsg.textContent = `${verb || 'uploading'} ${done}/${total}${name ? ': ' + name : ''}`;
    upFill.style.width = Math.round(done * 100 / Math.max(total, 1)) + '%';
  };

  async function uploadItems(items) {
    if (degraded || offCount) {
      upShow();
      upMsg.textContent = 'offline — uploads need the ship (queued edits will sync first)';
      return;
    }
    const list = [];
    //  names, not just a count: a batch of thirty dropped files that skips
    //  three leaves the user guessing which three without this
    const skippedNames = [];
    for (const { file, rel } of items) {
      const dot = rel.lastIndexOf('.');
      //  a .csv comes in as a spreadsheet page (sheet.js reads it)
      const csv = dot > 0 && /^csv$/i.test(rel.slice(dot + 1));
      const kind = csv ? 'fods' : dot > 0 ? extKind(rel.slice(dot + 1)) : null;
      if (!kind) { skippedNames.push(rel); continue; }
      const stem = rel.slice(0, dot);
      const parts = stem.split('/').map(slugSeg).filter(Boolean);
      if (folderCtx) parts.unshift(...folderCtx.split('/'));
      const name = parts.join('/');
      if (!name) { skippedNames.push(rel); continue; }
      list.push({ file, name, kind, odt: /\.(odt|ods)$/i.test(rel), csv });
    }
    if (!list.length) {
      upShow();
      // EXT_KIND (30-tree.js) is the one table the picker filter and this
      // message both have to agree with, so read it instead of hand-listing
      // extensions that drift the moment a new kind is added.
      upMsg.textContent = 'no supported files (' + Object.keys(EXT_KIND).join(' ') + ')';
      return;
    }
    upShow();
    upProg(0, list.length, '');
    if (skippedNames.length) {
      const shown = skippedNames.length > 6
        ? skippedNames.slice(0, 6).join(', ') + ', and ' + (skippedNames.length - 6) + ' more'
        : skippedNames.join(', ');
      upErr.textContent = `skipped ${skippedNames.length} unsupported\n  ${shown}\n`;
    }
    // No folder-new first: every name in the batch is a full path, and the
    // ship's %make-many creates each page's missing parent folders itself
    // (make-page, ensure-dirs), the way a single save does. A folder-new per
    // directory was a ~2s writer round-trip apiece for nothing.
    //
    // ONE request per chunk, not one per file: every request pays the pier's
    // ~0.5s floor serially, so a 20-file drop used to be ~20 round-trips of
    // pure overhead doing work the server can batch. Chunked because the
    // route bounds a single transaction (200) and a whole folder should not
    // become one unbounded write.
    const CHUNK = 50;
    let fails = 0, done = 0;
    for (let i = 0; i < list.length; i += CHUNK) {
      const part = list.slice(i, i + CHUNK);
      let r = null;
      const payload = [];
      let readFails = 0;
      try {
        for (const it of part) {
          // an .odt goes through writer.js, an .ods or a .csv through sheet.js
          let c;
          if (it.odt) { const L = await writerReady(it.kind); c = await (L.importOds || L.importOdt)(await it.file.arrayBuffer()); }
          else if (it.csv) c = (await writerReady('fods')).importCsv(await it.file.text());
          else c = { text: await it.file.text() };
          if (c.error || c.note) upErr.textContent += it.name + ': ' + (c.error || c.note) + '\n';
          if (c.error) { fails++; readFails++; continue; }
          payload.push({ name: it.name, type: it.kind, body: c.text || '\n' });
          // the read is awaited one file at a time, so the bar can move with
          // it instead of sitting at 0% for the whole chunk and then jumping
          upProg(done + payload.length, list.length, it.name, 'reading');
        }
        if (!payload.length) { done += part.length; continue; }
        r = await mutate(api + '/page-save-batch',
          { method: 'POST', body: JSON.stringify(payload) });
      } catch {}
      if (!r || !r.ok) {
        // the batch is all-or-nothing, so report the files in the failed batch
        // rather than double-counting read failures
        const lost = payload.length || (part.length - readFails);
        fails += lost;
        let msg = r ? r.status : 'network';
        if (r) { try { const j = await r.json(); if (j.error) msg = j.error; } catch {} }
        const names = (payload.length ? payload : part).map((it) => it.name);
        const held = names.length > 6
          ? names.slice(0, 6).join(', ') + ', and ' + (names.length - 6) + ' more'
          : names.join(', ');
        upErr.textContent += `failed: ${lost} file(s) — ${msg}\n  ${held}\n`;
      } else {
        // an upload can OVERWRITE an existing page, and the batch's targets
        // live in the POST body where mutate() can't see them — so every
        // session tier must be told by hand, or openPage's pageCache hit
        // serves the pre-upload body with zero requests and the next
        // autosave buries the uploaded content under it.
        for (const it of payload) {
          pageCache.delete(it.name);
          const nd = nodes.find((n) => n.page && n.path === it.name);
          if (nd) { nd.body = it.body; nd.kind = it.type; }
          else addTreeNode(it.name, it.type);
        }
        // and the SW pages cache, blind to POST bodies the same way
        bustAll();
      }
      done += part.length;
    }
    upProg(list.length, list.length, '');
    upMsg.textContent = fails ? `done with ${fails} failures` : `uploaded ${list.length} files`;
    snapTree();
    renderTree();
    if (!fails) setTimeout(() => { upPanel.hidden = true; }, 2500);
  }

  const fromFileList = (fl) =>
    [...fl].map((f) => ({ file: f, rel: f.webkitRelativePath || f.name }));

  // desktop shell: webkit2gtk has no webkitdirectory (folder picks are dead
  // on Linux), so the tauri pick_upload command opens the native dialog and
  // hands back {rel, text} for user-picked files. Browsers keep the inputs.
  const deskPick = window.__TAURI__ && (async (dir) => {
    try {
      const picked = await window.__TAURI__.core.invoke('pick_upload',
        { dir, exts: Object.keys(EXT_KIND) });
      if (picked.length)
        uploadItems(picked.map((p) => ({ file: { text: async () => p.text }, rel: p.rel })));
    } catch (e) {
      upShow(); upMsg.textContent = ''; upErr.textContent = 'native picker failed: ' + e;
    }
  });
  $('upfiles').onclick = deskPick ? () => deskPick(false) : () => $('fpick').click();
  $('updir').onclick = deskPick ? () => deskPick(true) : () => $('dpick').click();
  $('fpick').onchange = () => { if ($('fpick').files.length) uploadItems(fromFileList($('fpick').files)); };
  $('dpick').onchange = () => { if ($('dpick').files.length) uploadItems(fromFileList($('dpick').files)); };

  // single Upload button popover: chooses files or a whole folder
  let upMenuEl = null;
  let upMenuAnchor = null;
  function closeUploadMenu(refocus = false) {
    if (!upMenuEl) return;
    upMenuEl.remove();
    upMenuEl = null;
    const a = upMenuAnchor;
    upMenuAnchor = null;
    if (a) {
      a.setAttribute('aria-expanded', 'false');
      if (refocus && a.isConnected) a.focus();
    }
  }
  function openUploadMenu(anchor) {
    if (typeof closeNewMenu === 'function') closeNewMenu(false);
    if (upMenuEl && upMenuAnchor === anchor) { closeUploadMenu(true); return; }
    closeUploadMenu(false);
    const m = document.createElement('div');
    m.id = 'upmenu';
    m.className = 'dtmenu newpop uppop';
    m.setAttribute('role', 'menu');
    m.setAttribute('aria-label', 'Upload');
    for (const [act, icon, name, targetId] of [
      ['files', 'upload', 'Upload files\u2026', 'upfiles'],
      ['folder', 'updir', 'Upload folder\u2026', 'updir'],
    ]) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'newopt newact';
      b.setAttribute('role', 'menuitem');
      b.dataset.upAct = act;
      const ic = document.createElement('span');
      ic.className = 'newic';
      ic.innerHTML = ico(icon);
      const nm = document.createElement('span');
      nm.className = 'newname';
      nm.textContent = name;
      b.append(ic, nm);
      b.onclick = () => { closeUploadMenu(false); const t = $(targetId); if (t) t.click(); };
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
        closeUploadMenu(true);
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
    upMenuEl = m;
    upMenuAnchor = anchor || null;
    if (anchor) anchor.setAttribute('aria-expanded', 'true');
    const first = m.querySelector('button[role=menuitem]');
    if (first) first.focus();
  }
  if ($('upbtn')) $('upbtn').onclick = () => openUploadMenu($('upbtn'));
  addEventListener('mousedown', (e) => {
    if (upMenuEl && !upMenuEl.contains(e.target)
      && (!upMenuAnchor || !upMenuAnchor.contains(e.target))) closeUploadMenu(false);
  }, true);
  addEventListener('keydown', (e) => {
    if (upMenuEl && e.key === 'Escape') { e.preventDefault(); closeUploadMenu(true); }
  });

  // drag-and-drop (files or whole directories via entry walking)
  const walkEntry = (entry, path, out) => new Promise((res) => {
    if (entry.isFile) entry.file((f) => { out.push({ file: f, rel: path + f.name }); res(); }, res);
    else if (entry.isDirectory) {
      const rd = entry.createReader();
      const subs = [];
      const step = () => rd.readEntries((es) => {
        if (!es.length) { Promise.all(subs).then(res); return; }
        for (const e of es) subs.push(walkEntry(e, path + entry.name + '/', out));
        step();
      }, res);
      step();
    } else res();
  });
  const treePane = $('tree');
  // A drag carries files, or it carries something else entirely, most often
  // a text selection dragged around inside the editor. window used to
  // preventDefault on every drag without asking which, which also cancels
  // the browser's native text drop and paints the tree as a target for a
  // drop it was never going to accept. types is populated the moment the
  // drag starts, well before any drop, so the two handlers below check the
  // same thing at two different points in the same gesture.
  const dragHasFiles = (e) => !!(e.dataTransfer && [...e.dataTransfer.types].includes('Files'));
  window.addEventListener('dragover', (e) => {
    if (!dragHasFiles(e)) return;
    e.preventDefault();
    treePane.classList.add('dragover');
  });
  window.addEventListener('dragleave', (e) => { if (!e.relatedTarget) treePane.classList.remove('dragover'); });
  window.addEventListener('drop', (e) => {
    if (!dragHasFiles(e)) return;
    e.preventDefault();
    treePane.classList.remove('dragover');
    const its = e.dataTransfer && e.dataTransfer.items;
    if (!its || !its.length) return;
    const out = [];
    const ps = [];
    for (const it of its) {
      const en = it.webkitGetAsEntry && it.webkitGetAsEntry();
      if (en) ps.push(walkEntry(en, '', out));
    }
    Promise.all(ps).then(() => { if (out.length) uploadItems(out); });
  });
