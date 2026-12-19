  // ── page kind <-> extension, once for the whole bundle ───────────────────
  // `kind` is what the ship stores (page-save?type=); `ext` is what a filename
  // shows. They differ for `text`, and `index` is a page the ship generates
  // (+make-folder-index) whose file form is markdown. Everything in the bundle
  // reads these two tables: the tree below, the uploader (70-upload.js) and
  // the desktop File menu (96-deskmenu.js). Those files are numbered after
  // this one and the build concatenates in filename order into one scope, so
  // the names are visible there.
  //
  // Two copies live outside the bundle and have to be kept in step by hand:
  // ui-app/vault.js, which is also served alone to the Settings page with no
  // bundle around it, and lattice-fs-rs/src/projection.rs, another process in
  // another language.
  //
  // `htm` and `text` are INBOUND-ONLY aliases: archives written before the
  // extension was conventionalised named those files `.text`, and a restore
  // has to keep reading archives this app already handed out. `odt` is
  // upload-only, read as bytes by writer.js (70-upload.js), and `ods` is
  // the same for a spreadsheet.
  const KIND_EXT = { md: 'md', gmi: 'gmi', html: 'html', text: 'txt', js: 'js',
                     css: 'css', hoon: 'hoon', index: 'md', tex: 'tex', fodt: 'fodt',
                     fods: 'fods', geojson: 'geojson', scad: 'scad' };
  const EXT_KIND = { md: 'md', gmi: 'gmi', html: 'html', htm: 'html', txt: 'text',
                     text: 'text', js: 'js', css: 'css', hoon: 'hoon', tex: 'tex',
                     latex: 'tex', fodt: 'fodt', odt: 'fodt', fods: 'fods', ods: 'fods',
                     geojson: 'geojson', scad: 'scad' };
  //  an unknown kind shows as hoon, the kind that holds arbitrary source
  const kindExt = (k) => KIND_EXT[k] || 'hoon';
  //  an unknown extension is null, never guessed: the caller skips that file
  const extKind = (e) => EXT_KIND[String(e || '').toLowerCase()] || null;

  // ── tree pane: <lat-tree> ────────────────────────────────────────────────
  // The pane's buttons are wired where their handlers live (45-templates,
  // 70-upload). Those files run after this component upgrades, so their
  // $-lookups find the rendered elements. The prominent + New and Upload
  // buttons sit in .newrow; sort and collapse live on the files heading row.
  // The hidden .newbtns holder keeps #newfolder/#newtmpl/#upfiles/#updir in
  // the DOM for desktop File menu and shortcut clicks (96-deskmenu.js,
  // desktop/src/keys.rs) without drawing a separate button row.
  let treeList;
  // pages other ships shared with us (/shared-with-me), drawn as a folder
  // after the pages. Filled by 69-shared.js.
  let sharedWithMe = [];
  // shared folders this ship follows (/folder-follows), drawn after it.
  // Filled by 69x-follow.js.
  let folds = [];
  customElements.define('lat-tree', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<aside class="tree" id="tree">
  <div class="newrow">
    <button type="button" id="newfile" class="newcta" data-action="newfile" aria-haspopup="menu" aria-expanded="false" title="New document" aria-label="New document">${ico('plus')}<span>New</span>${ico('down')}</button>
    <button type="button" id="upbtn" class="newcta upcta" data-action="upbtn" aria-haspopup="menu" aria-expanded="false" title="Upload files or folder" aria-label="Upload files or folder">${ico('upload')}<span>Upload</span>${ico('down')}</button>
  </div>
  <div class="newbtns" hidden>
    ${sbtn('id="newfolder" data-action="newfolder"', 'fplus', 'New folder')}
    ${sbtn('id="newtmpl" data-action="newtmpl"', 'tpl', 'New from template')}
    ${sbtn('id="upfiles" data-action="upfiles"', 'upload', 'Upload files')}
    ${sbtn('id="updir" data-action="updir"', 'updir', 'Upload a folder')}
  </div>
  <input type="file" id="fpick" multiple hidden>
  <input type="file" id="dpick" webkitdirectory hidden>
  <div id="uppanel" class="uppanel" hidden>
    <div id="upmsg"></div>
    <div class="upbar"><div id="upfill"></div></div>
    <div id="uperr" class="uperr"></div>
  </div>
  <div class="sec secrow" id="treesec">
    <span>files</span>
    <span class="secacts">
      ${sbtn('id="tsort" data-action="tsort"', 'sort', 'Sort: name')}
      ${sbtn('id="tcoll" data-action="tcoll"', 'fold', 'Collapse all')}
    </span>
  </div>
  <div id="treelist"></div>
</aside>`;
      treeList = $('treelist');
      treeKeys(treeList, 'Files');
    }
  });
  // page-dump, not page-tree: it returns the same nodes PLUS every page's body
  // inline from ONE deep peek, and measures FASTER than page-tree (which
  // re-peeks each code grub). Those bodies are what make opening a page cost
  // zero requests. See openPage. Bodies over 256KB are omitted by the server.
  // Such a node has no `body` and falls back to the per-page fetch.
  // ponytail: whole-store payload (~55KB today). If the tree ever grows past
  // a megabyte, page it or go back to page-tree plus a lazy body cache.
  // the beacon rev the last applied dump was fetched at (see revFresh)
  let treeAt = '';
  // true once at least one dump has landed from the ship (so an empty tree
  // is known to be empty rather than not loaded yet)
  let treeLoaded = false;
  // whether `nodes` carries each page's share mode: a dump with a `since`
  // token does (a share-less node is private). A tree an older ship sent,
  // or one restored from before it did, does not, and absent there means
  // unknown, not private.
  let treeShares = false;
  // the `since` token of the last dump this session applied. The next dump
  // hands it back and carries only the bodies written since: every node
  // still comes (so deletes, moves and share modes land), and a node whose
  // body stayed home keeps the one this tab holds when its rev is the same.
  // Not persisted: a session's first dump is whole, so the bodies it keeps
  // are ones this session saw arrive.
  let treeSince = '';
  // Answers whether a dump was applied.
  async function loadTree() {
    const gen = treeGen;
    const at = lastRev;
    const since = treeSince;
    let d = null;
    // this one RESOLVES, always. Boot chains its whole reconcile off it
    // (99-boot.js) with no .catch, so a rejection here would silently cancel
    // loadPanels, the open/reconcile branch and legacyCheck, and show nothing.
    // A dead pier is a reportable condition, the way openPage and loadPerms
    // already report theirs. Offline is a state this app is built for.
    try {
      const r = await fetch(api + '/page-dump' + (since ? '?since=' + since : ''));
      if (!r.ok) {
        if (await sessionGone(r)) return false;
        st('tree failed' + await errText(r), false); return false;
      }
      d = await r.json();
    } catch { st('tree failed (network)', false); return false; }
    if (gen !== treeGen) return false;   // a local patch superseded this response
    // a since-dump left out the bodies this tab already holds: keep each
    // one whose rev did not move. A moved rev without a body (it cannot
    // happen, but a client must not trust a token with text) stays bodiless
    // and opens through page-source like an oversized page.
    if (since) {
      const had = new Map();
      for (const n of nodes) if (n.page && typeof n.body === 'string') had.set(n.path, n);
      for (const n of d.nodes) {
        if (!n.page || n.link || typeof n.body === 'string') continue;
        const o = had.get(n.path);
        if (o && !o.link && o.rev === n.rev && o.size === n.size) n.body = o.body;
      }
    }
    // the dump's beacon rev is the baseline for a FIRST-EVER session: the
    // stream only reports from registration onward, and with nothing
    // remembered the registration comparison had nothing to catch a bump
    // that landed between this snapshot and that registration. Never
    // overwrite a stream-observed rev — the snapshot may already trail it.
    //
    // From `since`, the token string, never `rev`: that is a JSON number near
    // 1.7e38, which JSON.parse rounds, so String(d.rev) read
    // "1.701411845081946e+38" against the stream's exact digits. They never
    // matched, and every first session refetched the whole dump once the
    // stream registered.
    if (!lastRev && typeof d.since === 'string') noteRev(d.since);
    if (typeof d.has_know === 'boolean' && typeof setKnowPopulated === 'function') setKnowPopulated(d.has_know);
    const first = !nodes.length;
    nodes = d.nodes;
    treeLoaded = true;
    // a page deleted and made again elsewhere comes back at an old rev
    if (scadG) scadG.forget();
    treeShares = typeof d.since === 'string';
    treeSince = treeShares ? d.since : '';
    treeAt = at;
    // drop only the cached renders the dump says have moved FORWARD. Blanket-
    // clearing on every change cost every other page its cache. Comparing
    // for mere inequality evicted good entries whenever the dump trailed
    // page-source by a revision, which it does right after a write (the
    // evaluator settles after the writer).
    for (const [name, c] of pageCache) {
      const n = nodes.find((x) => x.page && x.path === name);
      if (!n || (typeof n.rev === 'number' && n.rev > c.rev)) pageCache.delete(name);
    }
    snapTree();
    // always: #treelist holds only the files tree (the memory tree has its
    // own #knowlist), so a memory tab in front is no reason to leave Files
    // stale behind the Knowledge tab
    renderTree();
    paintTabs();
    if (nodes.length) ghostPaint();
    // a link's grant may have moved (an edit request approved): the lock
    // follows it with no reload (36-editlock.js)
    if (current && linkOf(current)) paintLock();
    return true;
  }

  // selection changes only move the `cur` class. Never rebuild the pane's DOM
  // for that. rowByPath is rebuilt by renderTree, knowRows by renderKnowTree
  // (95-know.js). `current` names a page or a memory by the mode, so each
  // tree marks it only in its own mode.
  let rowByPath = new Map();
  let knowRows = new Map();
  function markCurrent() {
    for (const [p, row] of rowByPath)
      row.classList.toggle('cur', row.classList.contains('pg')
        ? mode !== 'know' && p === current : p === curFolder);
    for (const [k, row] of knowRows) row.classList.toggle('cur', mode === 'know' && k === current);
    paintLink();
  }

  // ── links: another ship's page in this tree ─────────────────────────────
  // A node with `link` is a link the owner made from shared with me. It
  // opens as a page tab: page-source and page-save go through it to the
  // host, conflict-checked. linkOf names the open link, or null.
  function linkOf(name) {
    const n = name ? nodes.find((x) => x.page && x.path === name) : null;
    return n && n.link && n.link.host ? n.link : null;
  }
  // where a link points, as ~host/<their page>. The path names the page's
  // code grub under wherever lattice is installed there, so only the tail
  // is read (the same rule as sharedName, 69-shared.js). A folder shared
  // whole names its index, and its address ends in a slash.
  function linkFrom(lk) {
    const m = /\/page\/(.+)\/(code|dir-index)$/.exec(lk.path || '');
    return lk.host + '/' + (m ? m[1] + (m[2] === 'code' ? '' : '/') : String(lk.path || '').replace(/^\/+/, ''));
  }
  // @da (ship UTC) in the viewer's own zone, as the history list shows it
  function daLocal(da) {
    const m = /^~(\d+)\.(\d+)\.(\d+)\.\.(\d+)\.(\d+)\.(\d+)/.exec(da || '');
    return m ? new Date(Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5], +m[6])).toLocaleString(undefined,
      { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', hour12: false }) : '';
  }
  // the badge for a link whose last read failed: {copy, since}, or null.
  // The owner's ship cannot tell a revoke from being offline, so it says
  // both. `at` is when a read first failed, which the ship keeps as is
  // while reads go on failing.
  function linkBadge(lk) {
    if (!lk.seen || lk.seen.ok !== false) return null;
    const at = daLocal(lk.seen.at);
    return { copy: lk.host + ' unreachable or no longer sharing', since: at ? 'since ' + at : '' };
  }
  // the badge as a tree row shows it, on a line of its own under the name
  function linkBadgeEl(bad) {
    const w = document.createElement('span');
    w.className = 'lbadw';
    const b = document.createElement('span');
    b.className = 'lbad';
    b.textContent = bad.copy;
    w.append(b);
    if (bad.since) {
      const s = document.createElement('span');
      s.className = 'lbsince';
      s.textContent = bad.since;
      w.append(' ', s);
    }
    return w;
  }
  // the links this editor must not write to just now: a conflicted one
  // (35-pages.js, its save was refused as stale) and a stale one (its open
  // fell back on the last-known copy). A read grant is locked always.
  const linkCf = new Set();
  const linkStale = new Set();
  function linkRO(name) {
    const lk = linkOf(name);
    return !!lk && (lk.mode === 'read' || linkStale.has(name));
  }
  // what a live read through a link just found. The ship records it too
  // (the badge survives a reload); this repaints without waiting for that.
  function linkSeen(name, ok) {
    const lk = linkOf(name);
    if (!lk || !lk.seen || lk.seen.ok === ok) return;
    const t = new Date();
    const p = (v) => String(v).padStart(2, '0');
    lk.seen = { ok, at: '~' + t.getUTCFullYear() + '.' + (t.getUTCMonth() + 1) + '.' + t.getUTCDate()
      + '..' + p(t.getUTCHours()) + '.' + p(t.getUTCMinutes()) + '.' + p(t.getUTCSeconds()) };
    snapTree();
    renderTree();
  }

  // local `nodes` patching: this client performed the write, so it already
  // knows the outcome. Applying it locally replaces a page-tree refetch.
  // the globe on a clearweb row, page or folder
  const cwBadge = (path) => {
    const cw = document.createElement('span');
    cw.className = 'cw';
    cw.textContent = '\u{1F310}';
    cw.title = path + ' is clearweb public';
    return cw;
  };
  const hasNode = (path) => nodes.some((n) => n.path === path);
  function addFolderNodes(path) {
    const parts = path.split('/');
    for (let i = 1; i <= parts.length; i++) {
      const dir = parts.slice(0, i).join('/');
      if (!hasNode(dir)) nodes.push({ path: dir, page: false });
    }
  }
  function addTreeNode(name, kind, pending) {
    if (name.includes('/')) addFolderNodes(name.slice(0, name.lastIndexOf('/')));
    const n = nodes.find((x) => x.path === name && x.page);
    if (n) { n.kind = kind; if (pending !== undefined) n.pending = pending; }
    else nodes.push({ path: name, page: true, kind, share: 'private', pending: !!pending });
  }
  // the display name of a page or folder node ('' clears it). Mirrors the
  // `dname` the ship sends in page-dump, so a local patch matches a refetch.
  function setNodeDname(path, dname) {
    const n = nodes.find((x) => x.path === path);
    if (!n) return;
    if (dname) n.dname = dname; else delete n.dname;
  }
  // apply a realName() split to the local tree: the leaf follows rn.dname
  // ('' clears, the way a rename to a valid name does on the ship); a parent
  // folder is only ever SET, never cleared, because an existing folder keeps
  // its own name when something is made inside it under the plain slug.
  function applyDnames(rn) {
    if (!rn) return;
    const segs = rn.name.split('/');
    const per = rn.dnames ? rn.dnames.split('/') : [];
    for (let i = 0; i + 1 < segs.length; i++)
      if (per[i]) setNodeDname(segs.slice(0, i + 1).join('/'), per[i]);
    setNodeDname(rn.name, rn.dname);
    if (typeof paintTabs === 'function') paintTabs();
  }
  //  A node added before the ship has confirmed it. The row pulses until the
  //  write lands, so the tree can answer instantly without claiming something
  //  that has not happened yet. Clearing it is the success signal; dropping
  //  the node is the failure one.
  function setTreePending(name, pending) {
    const n = nodes.find((x) => x.path === name && x.page);
    if (!n) return;
    if (pending) n.pending = true; else delete n.pending;
    renderTree();
  }
  function dropTreeNodes(path) {
    nodes = nodes.filter((n) => n.path !== path && !n.path.startsWith(path + '/'));
  }

  // one folder row, the same in all three trees (files, shared with me,
  // memories): the fold arrow, then the folder icon (open when unfolded)
  // and its label, both inside the label span, indented
  // by depth. `fold` folds or unfolds it and repaints. A click anywhere on
  // the row folds, unless the row has a `pick` of its own (the files tree
  // selects the folder): then the row picks and only the arrow folds.
  // `key`, in a tree that treeKeys drives, makes the row one of its items.
  function folderRow(label, depth, folded, fold, pick, key) {
    const row = document.createElement('div');
    row.className = 'fld';
    row.style.marginLeft = (depth * 14) + 'px';
    if (key !== undefined) {
      treeItem(row, depth, key);
      row.setAttribute('aria-expanded', folded ? 'false' : 'true');
      row.latFold = fold;
    }
    const cx = document.createElement('span');
    cx.className = 'cx';
    cx.textContent = folded ? '▸' : '▾';
    const lb = document.createElement('span');
    lb.className = 'fln';
    lb.innerHTML = ico(folded ? 'folder' : 'open');
    lb.append(label);
    row.append(cx, lb);
    if (pick) {
      cx.onclick = (e) => { e.stopPropagation(); fold(); };
      row.onclick = pick;
    } else row.onclick = fold;
    return row;
  }

  // the folders lattice makes or draws itself get a small mark after the
  // name, and the mark's tip says what the folder is and what deleting it
  // does. conflicts/ is a real folder of pages, made by the first save
  // that loses to a newer one (conflict-name in app.hoon, and the offline
  // queue's kept copies in 08-offline.js). Shared with me is drawn from
  // /shared-with-me and is in no one's pages (69-shared.js).
  const SYSF = {
    conflicts: [ico('conflict'), 'Made by lattice: when two edits of a page cross, the one '
      + 'that lost is kept here as a page (Sync conflicts lists them). Safe to delete once '
      + 'read: it is made again on the next conflict.'],
    shared: [ico('inbox'), 'Pages other ships shared with you. Not a folder in your pages: '
      + 'lattice shows it while anything is shared with you, and removing an entry leaves '
      + 'their grant as it is.'],
    following: [ico('inbox'), 'Folders other ships share that you follow, from a folder index\'s '
      + 'Follow button. Not in your pages: the count is what was added or changed since you '
      + 'last opened it, and the \u00d7 unfollows.'],
  };
  function sysFlair(row, which) {
    const [svg, what] = SYSF[which];
    const s = document.createElement('span');
    s.className = 'sysf';
    s.innerHTML = svg;
    s.title = what;
    s.setAttribute('aria-label', what);
    row.append(s);
    return s;
  }

  // ── keyboard: the files and memory trees as ARIA trees ──────────────────
  // The rows are flat siblings indented by depth, so the shape is read from
  // aria-level: a folder's children are the shown rows after it with a
  // deeper level, and its parent the nearest shown row before it with a
  // shallower one. One row at a time is in the tab order (roving tabindex).
  // Enter is the row's own click, with Ctrl/Cmd carried, so a page opens
  // through openIn (tabLink) and Ctrl+Enter gives it a new tab.
  // treeItem marks up one row. `key` names it across a repaint: a fold
  // rebuilds the whole list, and the focus has to land on the same row.
  function treeItem(row, depth, key) {
    row.setAttribute('role', 'treeitem');
    row.setAttribute('aria-level', depth + 1);
    row.tabIndex = -1;
    row.dataset.tk = key;
    return row;
  }
  const treeRows = (list) => [...list.querySelectorAll('[role=treeitem]')]
    .filter((r) => r.style.display !== 'none');
  // after a paint: the row last focused, else the open one, else the first,
  // is the one Tab reaches. `refocus` when the focus was in the list before
  // the paint took its rows away.
  // A list with no rows (loading, or an empty-state note) is not a tree:
  // a tree has to own treeitems, so the role comes and goes with them.
  function treeRove(list, refocus) {
    const rows = treeRows(list);
    if (rows.length) list.setAttribute('role', 'tree'); else list.removeAttribute('role');
    const to = rows.find((r) => r.dataset.tk === list.latKey)
      || rows.find((r) => r.classList.contains('cur')) || rows[0];
    if (!to) return;
    to.tabIndex = 0;
    if (refocus) to.focus();
  }
  const IS_MAC = /Mac|iPhone|iPad|iPod/.test((navigator.userAgentData && navigator.userAgentData.platform)
    || navigator.platform || '');
  function treeKeys(list, label) {
    list.setAttribute('aria-label', label);
    const lv = (r) => +r.getAttribute('aria-level');
    list.addEventListener('focusin', (e) => {
      const row = e.target.closest('[role=treeitem]');
      if (!row) return;
      for (const r of list.querySelectorAll('[role=treeitem][tabindex="0"]')) r.tabIndex = -1;
      row.tabIndex = 0;
      list.latKey = row.dataset.tk;
    });
    list.addEventListener('keydown', (e) => {
      const row = e.target.closest('[role=treeitem]');
      if (!row || e.altKey) return;
      //  Delete, or Backspace (with or without Cmd) on a Mac, where the key
      //  marked delete is Backspace: the list's own handler, which asks first
      //  (34-treemenu.js). A tree without one lets the key through.
      if (list.latDel && !e.shiftKey && ((e.key === 'Delete' && !e.ctrlKey && !e.metaKey)
        || (e.key === 'Backspace' && IS_MAC && !e.ctrlKey))) {
        e.preventDefault();
        list.latDel(row);
        return;
      }
      const rows = treeRows(list);
      const i = rows.indexOf(row);
      const open = row.getAttribute('aria-expanded');
      const mod = e.ctrlKey || e.metaKey;
      let to = null;
      if (e.key === 'Enter') {
        // on a control inside the row (a folder's +), that control acts
        const hit = e.target !== row && e.target.closest('a, button') ? e.target : row;
        hit.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true,
          ctrlKey: e.ctrlKey, metaKey: e.metaKey }));
      } else if (mod || (e.shiftKey && e.key.length > 1)) return;
      else if (e.key === 'ArrowDown') to = rows[i + 1];
      else if (e.key === 'ArrowUp') to = rows[i - 1];
      else if (e.key === 'Home') to = rows[0];
      else if (e.key === 'End') to = rows[rows.length - 1];
      // a fold repaints, and treeRove puts the focus back on this row
      else if (e.key === 'ArrowRight') {
        if (open === 'false') row.latFold();
        else if (open === 'true' && rows[i + 1] && lv(rows[i + 1]) > lv(row)) to = rows[i + 1];
      } else if (e.key === 'ArrowLeft') {
        if (open === 'true') row.latFold();
        else for (let j = i - 1; j >= 0 && !to; j--) if (lv(rows[j]) < lv(row)) to = rows[j];
      } else if (e.key.length === 1 && e.key !== ' ') {
        // type-ahead: the next row whose name starts with the letter. A
        // folder's name is its label, not the fold arrow ahead of it.
        const k = e.key.toLowerCase();
        const name = (r) => (r.querySelector('.fln') || r).textContent.trim().toLowerCase();
        for (let n = 1; n <= rows.length && !to; n++) {
          const r = rows[(i + n) % rows.length];
          if (name(r).startsWith(k)) to = r;
        }
      } else return;
      e.preventDefault();
      if (to) to.focus();
    });
  }
  // Ctrl/Cmd+Shift+L, L for list: the Files tab (the pane opened if shut),
  // its tree focused. By e.code, so it is the same key on every layout.
  // Not Alt+1, which Chrome and Firefox on Linux keep for switching tabs.
  // Not while a dialog or the palette is up: focus behind a modal is lost.
  // Registered on the Files tab's own action (13-frame.js), so the tab's
  // tooltip and the palette both show it.
  function treeFocus() {
    treeRove(treeList, false);
    const r = treeList.querySelector('[role=treeitem][tabindex="0"]');
    if (r) r.focus();
  }
  addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && !e.altKey && e.code === 'KeyL'
      && !document.querySelector('.dlg:not([hidden])')) {
      e.preventDefault();
      e.stopPropagation();
      ACTIONS.find((a) => a.id === 'pt-files').run();
    }
  }, true);

  // ── sort order and collapse all ─────────────────────────────────────────
  // Siblings sort by name, folders first, ascending or descending
  // (localStorage.appSort). The order is per level, so a folder's pages stay
  // under it whichever way its siblings run.
  const SORTS = { name: 'Sort: name', 'name-desc': 'Sort: name, descending' };
  const treeSort = () => (localStorage.appSort === 'name-desc' ? 'name-desc' : 'name');
  // one collator, the order localeCompare gives: localeCompare builds its
  // own on every call, and that was most of an 18 ms sort at boot
  const treeColl = new Intl.Collator();
  // A path sorts as a folder when anything sits under it, a page included:
  // `a/b` can be a page AND the parent of `a/b/c`, and the ship sends no
  // folder node for it then. Deciding by the node alone sorted page `a/b`
  // among the pages while `a/b/c` sorted under a folder `b`. That made the
  // comparator inconsistent (folder < page < child < folder), so where a
  // child landed hung on the array's order, and children rendered at the
  // top of the parent's folder, away from the page they belong under.
  function treeOrder(list) {
    const dir = treeSort() === 'name-desc' ? -1 : 1;
    const dirs = new Set();
    for (const n of list) {
      if (!n.page) dirs.add(n.path);
      for (let i = n.path.indexOf('/'); i > 0; i = n.path.indexOf('/', i + 1))
        dirs.add(n.path.slice(0, i));
    }
    return list.map((n) => ({ n, s: n.path.split('/'), d: dirs.has(n.path) })).sort((a, b) => {
      const m = Math.min(a.s.length, b.s.length);
      for (let i = 0; i < m; i++) {
        if (a.s[i] === b.s[i]) continue;
        const fa = i < a.s.length - 1 || a.d;
        const fb = i < b.s.length - 1 || b.d;
        if (fa !== fb) return fa ? -1 : 1;
        // two names the collator calls equal still differ: break the tie
        // by code unit, or the order would hang on the array's order again
        return dir * (treeColl.compare(a.s[i], b.s[i]) || (a.s[i] < b.s[i] ? -1 : 1));
      }
      return (a.s.length - b.s.length) || (a.n.page - b.n.page);
    }).map((x) => x.n);
  }
  const paintSort = () => tip($('tsort'), SORTS[treeSort()]);
  paintSort();
  $('tsort').onclick = () => {
    try { localStorage.appSort = treeSort() === 'name' ? 'name-desc' : 'name'; } catch {}
    paintSort();
    renderTree();
  };
  $('tcoll').onclick = () => {
    paneColl.set([...new Set([...paneColl.get(),
      ...nodes.filter((n) => !n.page).map((n) => n.path)])]);
    renderTree();
  };
  // the sidebar's palette actions. The create and upload buttons are wired
  // in 45-templates.js and 70-upload.js; a click reaches those handlers.
  for (const [id, name] of [['newfile', 'New document'], ['upbtn', 'Upload files or folder'],
    ['tsort', 'Flip sort order'], ['tcoll', 'Collapse all folders']])
    clickAction(id, name, 'Files');
  for (const [id, name, home] of [
    ['newfolder', 'New folder', 'New menu'],
    ['newtmpl', 'New from template', 'New menu'],
    ['upfiles', 'Upload files', 'Upload menu'],
    ['updir', 'Upload a folder', 'Upload menu'],
  ])
    clickAction(id, name, home, undefined, () => true);
  // quick open and inbox capture: keyboard-shortcut and palette actions with no toolbar button
  action({ id: 'qopen', name: 'Open a page', home: 'Files', keys: 'Ctrl+O',
    when: () => true, run: () => palShow('open') });
  action({ id: 'capture', name: 'Capture a page to the inbox', home: 'Files', keys: 'Ctrl+Alt+N',
    when: () => true, run: () => newBlank() });

  function renderTree() {
    const coll = paneColl.get();
    const byPath = treeOrder(nodes);
    const had = treeList.contains(document.activeElement);
    treeList.textContent = '';
    rowByPath = new Map();
    for (const n of byPath) {
      const depth = n.path.split('/').length - 1;
      const hidden = coll.some((c) => n.path === c ? false : n.path.startsWith(c + '/'));
      let row;
      if (n.page) {
        row = document.createElement('a');
        row.style.marginLeft = (depth * 14) + 'px';
        const lk = n.link && n.link.host ? n.link : null;
        row.className = 'pg' + (lk ? ' lnk' : '') + (mode !== 'know' && n.path === current ? ' cur' : '')
          + (n.pending ? ' pend' : '');
        row.href = '/apps/lattice/app?name=' + encodeURIComponent(n.path);
        // the display name when there is one (a typed name that was not a
        // valid path), the path segment otherwise; the real path in the tip
        row.innerHTML = ico(lk ? 'link' : kindExt(n.kind));
        row.append(document.createTextNode((n.dname || n.path.split('/').pop()) + '.' + kindExt(n.kind)));
        if (n.dname) row.title = n.path;
        // a link to another ship's page: whose it is on hover, and the
        // badge once a read through it has failed
        if (lk) {
          row.dataset.host = lk.host;
          row.dataset.path = n.path;
          row.title = linkFrom(lk);
          const bad = linkBadge(lk);
          if (bad) row.append(linkBadgeEl(bad));
        }
        treeItem(row, depth, 'p:' + n.path);
        if (n.share === 'clearweb') row.append(cwBadge(n.path));
        tabLink(row, 'page', n.path);
        rowMore(row, (n.dname || n.path.split('/').pop()) + '.' + kindExt(n.kind));   // 34-treemenu.js
      } else {
        row = folderRow(n.dname || n.path.split('/').pop(), depth, coll.includes(n.path),
          () => { paneColl.flip(n.path); renderTree(); }, () => pickFolder(n.path), 'f:' + n.path);
        linkDrop(row, n.path);       // a shared-with-me row dropped here (69-shared.js)
        if (n.path === curFolder) row.classList.add('cur');
        if (n.dname) row.lastChild.title = n.path;     // the label's tip
        if (n.path === 'conflicts') sysFlair(row, 'conflicts');
        if (treeShare(n.path) === 'clearweb') row.append(cwBadge(n.path));
        const add = document.createElement('a');
        add.className = 'addf';
        add.textContent = '+';
        add.title = 'new file in ' + n.path;
        add.href = '#';
        add.tabIndex = -1;          // the tree is one tab stop; New page does this
        add.onclick = async (e) => {
          e.preventDefault(); e.stopPropagation();
          if (await guardDirty()) newFile(n.path);
        };
        row.append(add);
        rowMore(row, 'folder ' + (n.dname || n.path.split('/').pop()), n.dname || n.path.split('/').pop());
      }
      if (hidden) row.style.display = 'none';
      rowByPath.set(n.path, row);
      treeList.appendChild(row);
    }
    if (sharedWithMe.length) renderShared(coll);
    if (folds.length) renderFolds(coll);
    treeRove(treeList, had);
    paintLink();                 // the Page tab's link section (65-ctl.js)
    // the Published pages list (72-acl.js) reads these share modes
    const aw = $('aclwrap');
    if (aw && !aw.hidden) renderPublished();
    // the conflict badge is a count of conflicts/ pages in this very tree, so
    // it repaints exactly when the tree does. Defined in 80-conflicts.js.
    renderConfBadge();
  }

  // ── folder selection ─────────────────────────────────────────────────────
  // A folder's share state is derived from its pages: uniform → that mode,
  // differing → 'mixed', empty → 'private'.
  const treeShare = (path) => {
    const f = nodes.find((n) => !n.page && n.path === path);
    if (f && f.dshare) return f.dshare;
    const pages = nodes.filter((n) => n.page && n.path.startsWith(path + '/'));
    if (!pages.length) return 'private';
    const s = pages[0].share || 'private';
    return pages.every((p) => (p.share || 'private') === s) ? s : 'mixed';
  };

  const pageCount = (path) =>
    nodes.filter((n) => n.page && n.path.startsWith(path + '/')).length;

  const setCtlLabels = () => {
    const t = mode === 'know' ? 'memory' : curFolder ? 'folder' : 'page';
    $('del').textContent = 'delete ' + t;
    $('mv').textContent = t === 'page' ? 'rename' : 'rename ' + t;
  };

  // expand `path` and every ancestor folder in Files, bring Files forward on
  // desktop, and scroll the created folder or page row into view.
  function revealFolder(path) {
    const segs = String(path || '').split('/').filter(Boolean);
    if (!segs.length) return;
    const open = new Set();
    for (let i = 1; i <= segs.length; i++) open.add(segs.slice(0, i).join('/'));
    const cur = paneColl.get();
    if (cur.some((c) => open.has(c))) paneColl.set(cur.filter((c) => !open.has(c)));
    if (!isMobile()) { paneTab('l', 'files'); paneOpen('l', true); }
    renderTree();
    const row = rowByPath.get(path);
    if (row && row.scrollIntoView) row.scrollIntoView({ block: 'nearest' });
  }

  // a folder picked by the user: it paints over the editor, so it gets a
  // document tab if a tool is in front, and what is unsaved there goes
  // through guardDirty first, like any other way off a document. `preview`
  // switches to Read mode when the folder has an index page (template flow).
  async function pickFolder(path, { preview = false } = {}) {
    if (!(await docTab()) || !(await guardDirty())) return;
    dirty = false;
    clearTimeout(autoTimer);
    selectFolder(path);
    const idxNode = nodes.find((n) => n.page && n.path === path + '/index');
    if (preview && idxNode && (idxNode.kind === 'index' || idxNode.kind === 'html')) {
      const was = !!(activeTab && activeTab.read);
      setRead(true);
      if (was) refreshPreview();
    }
  }
  function selectFolder(path) {
    // a page folder is pages work: the memory editor and its panel go
    if (mode === 'know') setMode('pages');
    openNext();
    curFolder = path;
    curKind = null;
    exitGrub();
    exitRev();
    folderCtx = path;
    setOpen(null, { shown: path, readOnly: true,
      url: '/apps/lattice/app?into=' + encodeURIComponent(path) });
    src.value = '';
    render();
    prevBlank();
    cerr.textContent = ' '; cerr.className = 'ok';
    markCurrent();
    setCtlLabels();
    // the buttons are the folder's own setting, none when it has none
    showShare((nodes.find((n) => !n.page && n.path === path) || {}).dshare || 'private');
    const c = pageCount(path);
    st('folder · ' + c + ' page' + (c === 1 ? '' : 's'));
  }
