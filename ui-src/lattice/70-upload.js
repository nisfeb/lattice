  // ── upload (pickers + drag-and-drop, progress panel) ─────────────────────
  //  Known page extensions arrive as their EXT_KIND (30-tree.js); unknown
  //  media and binary files (MP3, audio, video, images, archives) route to
  //  the ship's configured %storage S3 bucket (69z-s3.js) and create Markdown
  //  reference pages. Each path segment is slugged by slugSeg (10-shell.js),
  //  the same rule a typed page name gets.
  const upPanel = $('uppanel'), upMsg = $('upmsg'), upFill = $('upfill'), upErr = $('uperr');

  const upShow = () => { upPanel.hidden = false; upErr.textContent = ''; upFill.style.width = '0%'; };
  const upProg = (done, total, name, verb) => {
    upMsg.textContent = `${verb || 'uploading'} ${done}/${total}${name ? ': ' + name : ''}`;
    upFill.style.width = Math.round(done * 100 / Math.max(total, 1)) + '%';
  };

  async function uploadItems(items, opts = {}) {
    if (degraded || offCount) {
      upShow();
      upMsg.textContent = 'offline — uploads need the ship (queued edits will sync first)';
      return;
    }
    const textList = [];
    const s3Raw = [];
    //  names, not just a count: a batch of thirty dropped files that skips
    //  three leaves the user guessing which three without this
    const skippedNames = [];
    //  S3 reference pages never silently overwrite an existing page in `nodes`
    //  or another item in the same batch; text uploads still overwrite as before.
    const usedNames = new Set();
    for (const n of nodes) if (n.page && n.path) usedNames.add(n.path);
    for (const { file, rel } of items) {
      const slash = rel.lastIndexOf('/');
      const dot = rel.lastIndexOf('.');
      const hasExt = dot > slash + 1;
      const ext = hasExt ? rel.slice(dot + 1) : '';
      //  a .csv comes in as a spreadsheet page (sheet.js reads it)
      const csv = hasExt && /^csv$/i.test(ext);
      const kind = csv ? 'fods' : hasExt ? extKind(ext) : null;
      if (!kind) {
        //  skip hidden binary/system dotfiles (e.g. .DS_Store, .git/*) for S3
        //  uploads without changing how hidden text pages are handled
        const segs = String(rel || '').split('/');
        if (segs.some((s) => s.startsWith('.'))) { skippedNames.push(rel); continue; }
      }
      const stem = hasExt ? rel.slice(0, dot) : rel;
      const parts = stem.split('/').map(slugSeg).filter(Boolean);
      if (folderCtx) parts.unshift(...folderCtx.split('/'));
      const baseName = parts.join('/');
      if (!baseName) { skippedNames.push(rel); continue; }
      if (kind) {
        usedNames.add(baseName);
        textList.push({ file, name: baseName, kind, odt: /\.(odt|ods)$/i.test(rel), csv });
      } else {
        const filename = rel.slice(slash + 1);
        s3Raw.push({ file, rel, filename, baseName, ext: ext.toLowerCase() });
      }
    }
    const s3List = [];
    for (const it of s3Raw) {
      let name = it.baseName;
      if (usedNames.has(name)) {
        const suf = slugSeg(it.ext) || 'file';
        let cand = name + '-' + suf;
        let n = 2;
        while (usedNames.has(cand)) cand = name + '-' + suf + '-' + (n++);
        name = cand;
      }
      usedNames.add(name);
      s3List.push({ file: it.file, rel: it.rel, filename: it.filename, name, kind: 'md', s3: true });
    }
    if (!textList.length && !s3List.length) {
      upShow();
      // EXT_KIND (30-tree.js) is the one table the picker filter and this
      // message both have to agree with, so read it instead of hand-listing
      // extensions that drift the moment a new kind is added.
      upMsg.textContent = 'no supported files (' + Object.keys(EXT_KIND).join(' ') + ')';
      return;
    }
    upShow();
    if (skippedNames.length) {
      const shown = skippedNames.length > 6
        ? skippedNames.slice(0, 6).join(', ') + ', and ' + (skippedNames.length - 6) + ' more'
        : skippedNames.join(', ');
      upErr.textContent = `skipped ${skippedNames.length} hidden/unsupported\n  ${shown}\n`;
    }

    let fails = 0;
    let s3Skipped = 0;
    const s3ReadyItems = [];
    let activeS3 = s3List;
    if (activeS3.length) {
      const s3BytesTotal = activeS3.reduce((acc, it) => acc + (it.file && typeof it.file.size === 'number' ? it.file.size : 0), 0);
      const bulkWarn = activeS3.length > 25 || (activeS3.length > 1 && s3BytesTotal > 100 * 1024 * 1024);
      const fromFolder = !!opts.fromFolder || activeS3.some((it) => String(it.rel || '').includes('/'));
      const hasNonMedia = activeS3.some((it) => s3MediaKind(s3Ext(it.filename)) === 'file');
      if ((bulkWarn || fromFolder || hasNonMedia) && typeof confirm === 'function') {
        const sizeNote = s3BytesTotal ? ' (' + s3FormatBytes(s3BytesTotal) + ')' : '';
        const names = activeS3.slice(0, 4).map((it) => it.filename).join(', ')
          + (activeS3.length > 4 ? `, and ${activeS3.length - 4} more` : '');
        const what = activeS3.length === 1
          ? `Upload "${activeS3[0].filename}"${sizeNote}`
          : `Upload ${activeS3.length} non-page files${sizeNote} (${names})`;
        if (!confirm(`${what} to your S3 bucket? Files uploaded to S3 may be readable by anyone with the link.`)) {
          if (!textList.length) {
            upMsg.textContent = 'upload cancelled';
            return;
          }
          s3Skipped = activeS3.length;
          upErr.textContent += `cancelled ${activeS3.length} S3 upload(s)\n`;
          activeS3 = [];
        }
      }
    }
    const totalFiles = textList.length + activeS3.length;
    if (activeS3.length) {
      upProg(0, totalFiles, '', 'checking storage');
      const s3cfg = await s3LoadConfig();
      if (!s3cfg) {
        if (!textList.length) {
          upMsg.textContent = 'S3 storage is not configured on this ship';
          upErr.textContent = 'configure %storage to upload media/binary files, or upload page files ('
            + Object.keys(EXT_KIND).join(' ') + ')';
          return;
        }
        s3Skipped += activeS3.length;
        const names = activeS3.map((it) => it.rel);
        const shown = names.length > 6
          ? names.slice(0, 6).join(', ') + ', and ' + (names.length - 6) + ' more'
          : names.join(', ');
        upErr.textContent += `skipped ${activeS3.length} media/binary file(s) — S3 storage is not configured on this ship\n  ${shown}\n`;
      } else {
        let s3Done = 0;
        for (const it of activeS3) {
          upProg(s3Done, totalFiles, it.filename, 'uploading to S3');
          try {
            const put = await s3PutFile(it.file, it.rel, s3cfg);
            const body = s3RefMarkdown({
              filename: it.filename,
              url: put.url,
              contentType: put.contentType,
              size: put.size,
              mediaKind: put.mediaKind,
            });
            s3ReadyItems.push({ name: it.name, kind: 'md', body, s3: true });
          } catch (e) {
            fails++;
            upErr.textContent += it.filename + ': ' + (e && e.message ? e.message : 'S3 upload failed') + '\n';
          }
          s3Done++;
        }
      }
    }

    const list = [...textList, ...s3ReadyItems];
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
    let done = 0, saved = 0;
    if (list.length) upProg(0, list.length, '');
    for (let i = 0; i < list.length; i += CHUNK) {
      const part = list.slice(i, i + CHUNK);
      let r = null;
      const payload = [];
      const s3Names = new Set();
      let readFails = 0;
      try {
        for (const it of part) {
          // an .odt goes through writer.js, an .ods or a .csv through sheet.js,
          // and an S3 media item already carries its generated reference page
          let c;
          if (it.s3) c = { text: it.body };
          else if (it.odt) { const L = await writerReady(it.kind); c = await (L.importOds || L.importOdt)(await it.file.arrayBuffer()); }
          else if (it.csv) c = (await writerReady('fods')).importCsv(await it.file.text());
          else c = { text: await it.file.text() };
          if (c.error || c.note) upErr.textContent += it.name + ': ' + (c.error || c.note) + '\n';
          if (c.error) { fails++; readFails++; continue; }
          payload.push({ name: it.name, type: it.kind, body: c.text || '\n' });
          if (it.s3) s3Names.add(it.name);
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
        const s3Note = s3Names.size ? ' (S3 object(s) already uploaded to bucket)' : '';
        upErr.textContent += `failed: ${lost} file(s) — ${msg}${s3Note}\n  ${held}\n`;
      } else {
        // an upload can OVERWRITE an existing page, and the batch's targets
        // live in the POST body where mutate() can't see them — so every
        // session tier must be told by hand, or openPage's pageCache hit
        // serves the pre-upload body with zero requests and the next
        // autosave buries the uploaded content under it.
        for (const it of payload) {
          pageCache.delete(it.name);
          const nd = nodes.find((n) => n.page && n.path === it.name);
          const existed = !!nd;
          if (nd) { nd.body = it.body; nd.kind = it.type; }
          else addTreeNode(it.name, it.type);
          if (!existed && s3Names.has(it.name) && typeof outsideAllow === 'function') outsideAllow(it.name);
        }
        saved += payload.length;
        // and the SW pages cache, blind to POST bodies the same way
        bustAll();
      }
      done += part.length;
    }
    upProg(Math.max(list.length, 1), Math.max(list.length, 1), '');
    upMsg.textContent = fails
      ? `done with ${fails} failures`
      : s3Skipped
        ? `uploaded ${saved} files (${s3Skipped} skipped)`
        : `uploaded ${saved} files`;
    snapTree();
    renderTree();
    if (!fails && !s3Skipped) setTimeout(() => { upPanel.hidden = true; }, 2500);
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
        uploadItems(picked.map((p) => ({ file: { text: async () => p.text }, rel: p.rel })), { fromFolder: !!dir });
    } catch (e) {
      upShow(); upMsg.textContent = ''; upErr.textContent = 'native picker failed: ' + e;
    }
  });
  $('upfiles').onclick = deskPick ? () => deskPick(false) : () => $('fpick').click();
  $('updir').onclick = deskPick ? () => deskPick(true) : () => $('dpick').click();
  $('fpick').onchange = () => {
    const f = $('fpick');
    if (f.files.length) { const items = fromFileList(f.files); f.value = ''; uploadItems(items); }
  };
  $('dpick').onchange = () => {
    const f = $('dpick');
    if (f.files.length) { const items = fromFileList(f.files); f.value = ''; uploadItems(items, { fromFolder: true }); }
  };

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
    let droppedDir = false;
    for (const it of its) {
      const en = it.webkitGetAsEntry && it.webkitGetAsEntry();
      if (en) {
        if (en.isDirectory) droppedDir = true;
        ps.push(walkEntry(en, '', out));
      }
    }
    Promise.all(ps).then(() => { if (out.length) uploadItems(out, { fromFolder: droppedDir }); });
  });
