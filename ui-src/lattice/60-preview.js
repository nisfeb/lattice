  // ── preview pane: <lat-preview> ──────────────────────────────────────────
  // Content kinds render locally (srcdoc). Computed kinds (hoon,
  // js, css) show the page's live DATA via /f/<name>, refreshed after save/cmd.
  // fit state for the document currently in the frame (see the message
  // handler below). fitCur is the seq previewFit stamped into that document;
  // null forces the next report to start a new document.
  let fitCur = null, fitH = 0, fitOff = false;
  customElements.define('lat-preview', class extends HTMLElement {
    connectedCallback() {
      // built once: the live editor moves between groups (28-splits.js)
      if (this.built) return;
      this.built = true;
      this.innerHTML = '<div class="prevwrap"></div>';
      // The frame is made now, so everything that writes to `prev` can, but
      // goes into the page a task later. A sandboxed frame is a frame of its
      // own to the engine, and making one inside boot's task cost about
      // 33 ms on the first load after the worker installs (no spare frame
      // yet), the larger part of the one long task boot had. Its srcdoc,
      // set meanwhile, loads as it goes in.
      prev = document.createElement('iframe');
      prev.className = 'prev';
      prev.id = 'prev';
      prev.title = 'live preview';
      // SANDBOXED, and this is load-bearing rather than defensive.
      //
      // The pane renders page content, and an html page is served into it as
      // its own document — including its scripts. Pages are not all
      // hand-written: the clipper archives arbitrary web pages verbatim. On
      // a same-origin frame, opening one of those in the editor ran its
      // JavaScript with this session, which is read every page, rewrite the
      // ACLs, exfiltrate the store. Verified before this line existed: a
      // page containing <script>parent.__PWNED=1</script> set that global on
      // the app and rewrote its title.
      //
      // allow-scripts WITHOUT allow-same-origin is the pair that matters.
      // Scripts still run, so the footnote-anchor handler the ship injects
      // into every server render keeps working, but the frame gets an opaque
      // origin: no parent, no cookies, no session. The two together would
      // hand the sandbox straight back.
      //
      // allow-top-navigation-by-user-activation is a narrower third token,
      // added for a different reason: a wikilink is a plain <a> pointing at
      // the app's own route, and clicking one used to navigate the frame
      // itself, straight into the opaque origin's missing cookies, a live
      // 403 in place of the page. This token opens exactly one door out of
      // the sandbox, and only on an actual click. Nothing running inside
      // the frame can drive the top page anywhere on its own; the click has
      // to be real. The base target below is what points those clicks
      // upward instead of at the frame.
      // The frame sits in a scrolling DIV and is sized to its own content
      // (see previewFit), so the frame's document never scrolls and never
      // shows the engine's native scrollbar. That bar is the one WebKitGTK
      // paints light no matter what: measured on 2.50, a sub-frame's bar
      // ignores color-scheme, ::-webkit-scrollbar, scrollbar-color, the
      // GTK dark variant and gtk-application-prefer-dark-theme alike.
      // The div scrolls with the app's own styled bars instead.
      prev.setAttribute('sandbox', 'allow-scripts allow-top-navigation-by-user-activation');
      // Whatever frame is `prev` by then goes in, not the one made here:
      // a tab restored in Read runs showPreview inside boot, which swaps
      // in a new frame before this task, and the old one has no parent to
      // be replaced in. Inserting the first frame left every later write
      // going to a frame that was never in the page, a blank pane for good.
      const wrap = this.querySelector('.prevwrap');
      setTimeout(() => { if (!prev.parentNode) { wrap.append(prev); prevBusy(); } }, 0);
      // the frame reports its content height once its document has loaded;
      // the wrap scrolls. The FIRST report per document wins, measured with
      // the frame at pane height (previewFit clears min-height before every
      // write). If the content then grows in response to the frame growing,
      // the document is viewport-relative (a 100vh slide deck) and fitting
      // can never settle: drop the fit and let it scroll inside the frame,
      // whose own bars are hidden. A late image load trips the same rule and
      // degrades the same way, which beats a frame that grows without bound.
      window.addEventListener('message', (e) => {
        if (e.source !== prev.contentWindow) return;
        const m = e.data;
        if (!m || typeof m.latPrev !== 'number' || !(m.latPrev > 0)) return;
        if (m.seq !== fitCur) { fitCur = m.seq; fitH = 0; fitOff = false; }
        if (fitOff) return;
        if (!fitH) { fitH = m.latPrev; prev.style.minHeight = fitH + 'px'; scrollRelease(); return; }
        if (m.latPrev > fitH + 2) { fitOff = true; prev.style.minHeight = ''; }
      });
      // blank it NOW, not when the first page opens. An iframe with no srcdoc
      // is an opaque white canvas, and the first thing that used to call
      // prevBlank was boot's trailing newFile(). So the pane sat white for
      // the whole load and then popped to the theme background.
      prevBlank();
    }
  });
  //  tex is here for the same reason html is: the ship cannot render it, so
  //  the local paint IS the preview and there is no server answer to wait
  //  for. It differs in one way, that its renderer is a subprocess and
  //  therefore async, which is what texPreviewHtml in 71-latex.js handles.
  //  a memory has no kind picker: it is markdown (proseFlavor in 45-templates
  //  says the same), so knowledge mode previews like an md page
  const kindNow = () => (mode === 'know' ? 'md' : pkind.value);
  //  a rich kind paints locally once its editor's asset is here, else the
  //  ship renders it
  const CONTENT = () => ['md', 'gmi', 'html', 'text', 'tex', 'scad'].includes(kindNow())
    || !!richLib(kindNow());

  // Paint locally NOW, and let the ship's answer replace it when it arrives.
  //
  // The server render is the source of truth and stays that way. What changed
  // is that it is no longer the ONLY thing that ever fills this pane, because
  // it costs a pier round trip every time: measured against a real ship, 1.36s
  // for an eight byte document and 3.0s for 106 KB. The floor is the pier, not
  // the rendering, so the wait did not shrink with the document and a one line
  // note took as long as a long one.
  //
  // All four content kinds paint locally now. md and gmi run the hand-written
  // renderers (59-md.js) that the ship's answer then corrects. html is its own
  // output, so it srcdocs directly — the one case where local IS authoritative.
  // text is an escaped <pre>. Only the computed kinds (hoon, js, css) still
  // wait on the ship, because their preview is the page's live DATA, not text.
  const localHtml = (kind, body, tasks) => {
    if (kind === 'md') return mdToHtml(body, tasks);
    if (kind === 'gmi') return gmiToHtml(body);
    if (kind === 'text') return '<pre>' + mdEsc(body) + '</pre>';
    //  scad without the runtime: its source, as the ship shows it
    if (kind === 'scad') return '<pre><code class="language-openscad">' + mdEsc(body) + '</code></pre>';
    //  pandoc is a subprocess, so it cannot answer inside this synchronous
    //  call. It returns whatever the last conversion produced and schedules
    //  another, which repaints when it lands. Same contract as a cache.
    if (kind === 'tex') return texPreviewHtml(body);
    return body;   // html: the document is already its own rendering
  };
  // color-scheme first: WebKit picks its NATIVE scrollbar colours from the
  // document's colour scheme, and older WebKitGTK builds honour nothing else
  // below. A document that declares none is light, whatever the app is, so
  // its bars stayed white in a dark editor even with these rules present.
  // The rules that follow style them where the engine supports that.
  // WebKitGTK paints a sub-frame's OWN scrollbar light whatever the theme or
  // the document's colour scheme say, so the frame's bar is hidden outright
  // and the pane scrolls instead. Two things measured in a bare WebKit view:
  // html::-webkit-scrollbar{display:none} does hide it, and ANY standard
  // scrollbar-width / scrollbar-color on the document switches every
  // ::-webkit-scrollbar rule off, so neither may appear in a preview
  // document. Scoped to html so an inner scroll box (a wide <pre>) keeps its
  // own styled bar.
  // html:root, so a forced scheme outranks the document's own :root rule
  const previewScrollbars = () => '<style>html:root{color-scheme:'
    + (document.documentElement.style.colorScheme || 'light dark') + '}html::-webkit-scrollbar{display:none}</style>';
  // the height reporter the wrap listens for: posts once the document has
  // loaded, and again when its body resizes. Each call stamps a fresh seq so
  // the parent can tell a new document from a resize of the old one. Mirrored
  // (without the seq) in app.hoon (+preview-scrollbar-css) for the /f/
  // computed-kind preview. Clearing min-height here is deliberate: every
  // srcdoc write goes through this, and the first measurement must be taken
  // with the frame at pane height, not at the previous document's.
  let fitSeq = 0;
  //  Clearing min-height shrinks the frame to pane height, and the wrap
  //  clamps its scroll to the top. A repaint of the page already shown (a
  //  task box ticked in Read, a save's echo) jumped the reader back up to
  //  the first line. So while the new document loads, a spacer keeps the
  //  wrap as tall as it was, and the first height report lets it go. A
  //  different page still opens at the top. The timer frees a document
  //  that never reports.
  let fitPage = null, holdT = 0;
  const holdEl = document.createElement('div');
  holdEl.style.cssText = 'position:absolute;top:0;left:0;width:1px;visibility:hidden;pointer-events:none';
  const scrollRelease = () => { clearTimeout(holdT); holdEl.remove(); };
  const scrollHold = () => {
    const w = prev.parentNode, same = fitPage === current;
    fitPage = current;
    if (!w || !same || !w.scrollTop) return scrollRelease();
    if (getComputedStyle(w).position === 'static') w.style.position = 'relative';
    holdEl.style.height = w.scrollHeight + 'px';
    if (holdEl.parentNode !== w) w.append(holdEl);
    clearTimeout(holdT);
    holdT = setTimeout(scrollRelease, 3000);
  };
  // A content page's preview loads nothing from another host (an image
  // there learns your IP address) until "Load outside content" is pressed
  // for that page: the local paint draws a placeholder (59-md.js), and
  // this policy holds the ship's render to the same. A refusal is said to
  // the editor, which shows the button. html pages are their own author's.
  const outsideGuard = () => {
    if (!['md', 'gmi', 'text'].includes(kindNow()) || outsideOn(current)) return '';
    const o = location.origin;
    return '<meta http-equiv="Content-Security-Policy" content="img-src data: blob: ' + o
      + ';media-src data: blob: ' + o + '">'
      + '<script>addEventListener("securitypolicyviolation",function(){parent.postMessage({latOutside:1},"*")})</script>';
  };
  const outBar = document.createElement('div');
  outBar.id = 'outbar';
  outBar.className = 'lnkcf';
  outBar.hidden = true;
  outBar.innerHTML = '<span>This page has media from other sites. It was not loaded, '
    + 'because loading it would show those sites your IP address.</span> '
    + '<button type="button" id="outload">Load outside content for this page</button>';
  const outShow = (on) => {
    const w = document.querySelector('.prevwrap');
    if (w && outBar.parentNode !== w.parentNode) w.before(outBar);
    outBar.hidden = !on || outsideOn(current);
  };
  outBar.querySelector('button').onclick = () => {
    if (!current) return;
    outsideAllow(current);
    outShow(false);
    refreshPreview();
  };
  const previewFit = () => {
    if (prev) { scrollHold(); prev.style.minHeight = ''; }
    return outsideGuard() + previewScrollbars()
      + '<script>(function(){var S=' + (++fitSeq) + ';function s(){var d=document.documentElement,b=document.body;parent.postMessage({latPrev:Math.max(d.scrollHeight,b?b.scrollHeight:0),seq:S},"*")}addEventListener("load",function(){s();if(document.body)new ResizeObserver(s).observe(document.body)});addEventListener("message",function(e){if(e.source!==parent)return;var m=e.data;if(!m||typeof m.latHeading!=="number")return;var h=document.querySelectorAll("h1,h2,h3,h4,h5,h6")[m.latHeading];if(!h)return;h.scrollIntoView({block:"start"});parent.postMessage({latHeadingY:Math.max(0,h.getBoundingClientRect().top+scrollY)},"*")})})()</script>';
  };
  // `ours`: the document is lattice's own render (the ship's reader css), so
  // it takes the theme's colours too. A user's html page keeps its own.
  const withPreviewScrollbars = (html, ours) => {
    const head = /<head\b[^>]*>/i.exec(html);
    const fit = previewFit() + (ours && themeRoot() ? '<style>' + themeRoot() + '</style>' : '');
    if (head) return html.slice(0, head.index + head[0].length) + fit + html.slice(head.index + head[0].length);
    const root = /<html\b[^>]*>/i.exec(html);
    if (root) return html.slice(0, root.index + root[0].length) + fit + html.slice(root.index + root[0].length);
    return fit + html;
  };
  // nobody sees the preview in Edit (23-tabhead.js), on a phone or not;
  // Read refreshes it on the way back
  const previewHidden = () => ws.classList.contains('ve');
  const paintLocal = () => {
    if (!CONTENT() || document.hidden) return;
    if (previewHidden()) return;
    //  the 3D pane covers the frame (26-scad.js)
    if (scadOn()) return;
    try {
      // html pages own their whole document, chrome and all. The content kinds
      // get the same bare shell the markdown preview always used.
      // ...but a document that styles no scrollbars gets the engine's NATIVE
      // ones, which on WebKitGTK follow the window theme and drew white in a
      // dark editor. Slip the same flat scrollbar rules the rest of the
      // editor uses into the preview copy only: after <head> when there is
      // one, else after <html>, else in front. The rules touch nothing but
      // scrollbars (an alpha grey that reads on both schemes), so the
      // document's own colour scheme is left exactly as written.
      if (pkind.value === 'html') { prevDoc(withPreviewScrollbars(src.value)); return; }
      if (isRich(kindNow())) {
        const activeCell = wrLive() && wr.editing && wr.editing();
        if (!activeCell) writerSync();
        const body = activeCell && wr.text ? wr.text() : src.value;
        prevDoc(withPreviewScrollbars(richLib(kindNow()).show(body)));
        return;
      }
      // color-scheme belongs on :root, not body — on body it does not reach the
      // canvas, so the frame painted opaque WHITE in dark theme. That was true
      // of every local paint since it landed and went unseen because only the
      // BLANK pane was ever checked for theme; wiring this into the open path
      // is what finally put it on screen. Backgrounds match prevBlank exactly,
      // so a document appearing cannot flash a different colour than the empty
      // pane it replaces.
      // <base target="_top"> sends every plain link in this shell to the real
      // top-level page instead of the sandboxed frame it is written into. A
      // wikilink used to navigate the frame itself and land on an
      // authenticated route the opaque origin has no cookies for; escaping
      // to the top page is what the sandbox token above actually permits.
      const tasks = taskLive();
      const body = localBody(tasks);
      prevDoc(localShell(previewFit()) + body + (tasks ? TASK_JS : ''));
      prevShown = body;
      outShow(mdBlocked);
    } catch {}
  };
  //  whether the live editor is showing a memory (local Knowledge entry, or a
  //  remote shared memory opened in grub mode). In Read mode, memory front
  //  matter (author, source, verified dates, etc.) moves to the details panel
  //  instead of rendering above the heading, while raw text and exports keep it.
  const isKnowView = () => {
    if (mode === 'know' && !knowFolder) return true;
    const k = grubPath && typeof knowOf === 'function' ? knowOf(grubPath) : null;
    return !!(k && !k.dir);
  };
  //  the local render of the text in front, a link to a page not written
  //  yet marked in it once the tree has come (mdGhosts)
  const localBody = (tasks) => {
    mdBlocked = false;
    mdOutside = outsideOn(current);
    mdGhosts = ghostTest();
    mdKnow = knowTest();
    mdDname = dnameLookup();
    try {
      if (kindNow() === 'md' && isKnowView()) {
        const fm = knowFront(src.value);
        if (fm.lines) return mdToHtml(fm.rest, tasks, fm.lines);
      }
      return localHtml(kindNow(), src.value, tasks);
    } finally { mdGhosts = null; mdKnow = null; mdDname = null; mdOutside = false; }
  };
  // ── links to pages not written yet ──────────────────────────────────────
  // A wikilink is dimmed when it names a page this ship could have and has
  // not: a valid name no tree row has (a page, a folder or a link) and no
  // known memory. Only once the tree has loaded, and only in a document of
  // this ship: a link's or a grub's wikilinks name pages elsewhere. The
  // memory list loads lazily, so a memory's key is dimmed until it has.
  // The sets are made once per tree, not per link.
  let gtKey = [], gtFn = null, knFn = null, dnFn = null;
  const ghostTest = () => {
    if (!nodes.length || grubPath || linkOf(current)) return null;
    const k = [nodes, nodes.length, treeGen, knowKeys];
    if (!gtFn || k.some((v, i) => v !== gtKey[i])) {
      const all = new Set(nodes.map((n) => n.path));
      const mem = new Set(knowKeys.map((x) => x.key.replace(/^\/+/, '')));
      const dmap = new Map();
      for (const n of nodes) if (n.page && n.dname) dmap.set(n.path, n.dname);
      gtFn = (t) => validName(t) && !all.has(t) && !mem.has(t);
      knFn = (t) => { const n = String(t || '').trim().replace(/^\/+/, ''); return !!n && !all.has(n) && mem.has(n); };
      dnFn = (t) => dmap.get(t) || '';
      gtKey = k;
    }
    return gtFn;
  };
  const knowTest = () => (ghostTest() ? knFn : null);
  const dnameLookup = () => (ghostTest() ? dnFn : null);
  const GHOST_CSS = 'a.ghost{opacity:.55}';
  // the ship's render of an md page, its links to pages not written yet
  // marked as the local paint marks them
  const markGhosts = (html) => {
    const test = html.includes('/apps/lattice/app?name=') && ghostTest();
    if (!test) return html;
    const doc = new DOMParser().parseFromString(html, 'text/html');
    let n = 0;
    for (const a of doc.querySelectorAll('a[href^="/apps/lattice/app?name="]')) {
      const m = /\?name=([^&#]*)(?:&|$)/.exec(a.getAttribute('href'));
      let t = null;
      try { t = decodeURIComponent(m[1]).trim(); } catch {}
      const w = t && typeof wikiTarget === 'function' ? wikiTarget(t) : null;
      const slug = w ? w.name : t;
      if (slug && test(slug)) { a.classList.add('ghost'); a.title = (w && w.dname ? t : slug) + ' does not exist yet'; n++; }
    }
    if (!n) return html;
    const s = doc.createElement('style');
    s.textContent = GHOST_CSS;
    doc.head.append(s);
    return '<!doctype html>' + doc.documentElement.outerHTML;
  };
  //  the ship's render of `d` into the frame, kept for ghostPaint. Marking
  //  that fails leaves the render as the ship sent it.
  const shipPaint = (d) => {
    let h = d.html;
    if (d.kind === 'md') { try { h = markGhosts(h); } catch {} }
    prev.removeAttribute('src');
    prevDoc(withPreviewScrollbars(h, true));
    if (d.kind === 'md') { shipDoc = d.html; prevShown = h; }
  };
  // ── task boxes: a click in the preview edits the source ──────────────────
  // only an md page this viewer may write (not linkRO, a foreign grub, a
  // folder or a revision); gmi has no task syntax and render-gmi no lists
  const taskLive = () => kindNow() === 'md' && !src.readOnly && viewingRev === null && !curFolder;
  // the frame's origin is opaque: it can only say which line
  const TASK_JS = '<script>addEventListener("click",function(e){var t=e.target;'
    + 'if(t&&t.matches&&t.matches("input[data-line]"))parent.postMessage({latTask:+t.dataset.line,on:t.checked,h:t.dataset.h},"*")})</script>';
  // execCommand keeps native undo and fires the input event (dirty,
  // autosave, repaint). In Read the textarea is display:none, so it is shown
  // off screen for this one task. Selection and scroll go back as they were.
  //  `h`: the painted line's hash (lineHash, 59-md.js). The line must
  //  still hold what was drawn, or the box ticked is another line's, so a
  //  mismatch repaints and refuses.
  function taskFlip(line, on, h) {
    if (!taskLive()) return paintLocal();
    const now = lineAt(src.value, line);
    if (typeof h !== 'string' || now === undefined || lineHash(now) !== h) {
      st('that list changed since it was drawn, so nothing was ticked', false);
      return paintLocal();
    }
    const r = taskToggle(src.value, line, on);
    if (!r) return paintLocal();
    const wrap = src.closest('.edwrap'), hid = !!wrap && !src.offsetParent;
    const keep = wrap ? wrap.style.cssText : '';
    const had = document.activeElement === src;
    const a = src.selectionStart, b = src.selectionEnd, dir = src.selectionDirection;
    const top = src.scrollTop, left = src.scrollLeft;
    if (hid) wrap.style.cssText = keep + ';display:block;position:fixed;left:-10000px;top:0;width:400px;height:200px';
    let ok = false;
    try {
      src.focus({ preventScroll: true });
      src.setSelectionRange(r.at, r.at + 1);
      ok = document.activeElement === src && document.execCommand('insertText', false, r.ch);
    } catch {}
    if (!ok) src.setRangeText(r.ch, r.at, r.at + 1, 'preserve');
    src.setSelectionRange(a, b, dir);
    src.scrollTop = top; src.scrollLeft = left;
    if (hid) wrap.style.cssText = keep;
    if (!had) src.blur();
    if (!ok) edited();
  }
  window.addEventListener('message', (e) => {
    if (!prev || e.source !== prev.contentWindow) return;
    const m = e.data;
    if (m && m.latOutside) outShow(true);
    if (m && Number.isInteger(m.latTask) && m.latTask >= 0) taskFlip(m.latTask, !!m.on, m.h);
    if (m && typeof m.latHeadingY === 'number' && prev.parentNode) prev.parentNode.scrollTop = m.latHeadingY;
    if (m && typeof m.latOpenPage === 'string' && !grubPath && mode !== 'know'
      && (!current || !linkOf(current))
      && (curKind === 'index' || (curFolder && !current))) {
      const p = normPath(m.latOpenPage);
      if (validName(p)) {
        if (nodes.some((n) => n.page && n.path === p)) openIn('page', p);
        else if (nodes.some((n) => n.page && n.path === p + '/index')) openIn('page', p + '/index');
      }
    }
  });
  // the bare document a content kind's local render goes into. `fit` is
  // the height reporter, which only the live preview has.
  const localShell = (fit) => '<!doctype html><meta charset="utf-8"><base target="_top">'
        + '<style>:root{color-scheme:light dark}'
        + 'body{margin:0;padding:14px;font:15px/1.6 var(--font,system-ui,sans-serif);background:var(--bg,#fafafa);color:var(--text)}'
        + '@media(prefers-color-scheme:dark){body{background:var(--bg,#1a1a1a)}}' + themeRoot()
        // NO scrollbar-width / scrollbar-color here: either one switches the
        // ::-webkit-scrollbar rules off, including the html-level hide that
        // previewFit appends. Inner scroll boxes (a wide <pre>) keep flat bars.
        + 'pre::-webkit-scrollbar{width:10px;height:10px}'
        + 'pre::-webkit-scrollbar-thumb{background:#8886;border-radius:5px;border:2px solid transparent;background-clip:padding-box}'
        + 'img{max-width:100%}audio{width:100%;max-width:100%}video{max-width:100%;height:auto;border-radius:6px}pre{overflow-x:auto}'
        + 'table{border-collapse:collapse}td,th{border:1px solid #8886;padding:.3em .5em}'
        + GHOST_CSS
        + '</style>' + fit;
  // the tree has just come: a link to a page not written yet dims now, in
  // the ship's render when that is on show, else in the local paint. The
  // frame is written again only when the marks change what it shows, and
  // not at all while nobody sees it (Read paints it on the way back).
  const ghostPaint = () => {
    if (previewHidden() || document.hidden) return;
    let h = null;
    if (shipDoc) {
      try { h = markGhosts(shipDoc); } catch { h = shipDoc; }
      if (h !== prevShown) shipPaint({ kind: 'md', html: shipDoc });
      return;
    }
    if (!CONTENT() || kindNow() !== 'md') return;
    try { h = localBody(taskLive()); } catch { return; }
    if (h !== prevShown) paintLocal();
  };
  // a parked group's Read (28-splits.js): the same local render of its
  // text, no fit, or null for a kind only the ship renders
  const ghostDoc = (kind, body, isKnow = false) => {
    if (isRich(kind)) return richLib(kind) ? previewScrollbars() + richLib(kind).show(body) : null;
    if (!['md', 'gmi', 'html', 'text', 'scad'].includes(kind)) return null;
    try {
      let text = body;
      if (kind === 'md' && isKnow) {
        const fm = knowFront(body);
        if (fm.lines) text = fm.rest;
      }
      return kind === 'html' ? previewScrollbars() + text : localShell('') + localHtml(kind, text);
    } catch { return null; }
  };

  // A grub of a kind no client renderer knows (hoon, js, css, a binary
  // file) has no preview: it is no page, so the /f/ route that shows a
  // computed page's live data has nothing to serve. The pane says so, in
  // the blank pane's colours, rather than keep the page that was there.
  const prevNone = () => {
    prev.removeAttribute('src');
    prev.style.minHeight = '';
    prevDoc(localShell('') + '<p style="opacity:.6;text-align:center;margin-top:3em">'
      + 'No preview for this file</p>');
  };
  // a theme that lands after the frame was painted (theme.js runs after
  // this bundle, and the ship or another tab can change it later) repaints
  // it: the local render of a content page (an unsaved new one too), or
  // blank with nothing open. A computed page's frame is the ship's, and
  // refetching it costs a request.
  window.addEventListener('lattheme', () => {
    if (CONTENT() && (current || src.value)) paintLocal();
    else if (grubPath && !CONTENT()) prevNone();
    else if (!current) prevBlank();
  });
  async function refreshPreview() {
    outShow(false);
    // a hidden pane renders to nobody, but the POST still costs ~2s of pier
    // time and delays the autosave queued behind it (worst on mobile, where
    // the code tab hides the preview entirely).
    if (document.hidden) return;
    if (previewHidden()) return;
    if (curFolder && !current) {
      const idxNode = nodes.find((n) => n.page && n.path === curFolder + '/index');
      if (idxNode && (idxNode.kind === 'index' || idxNode.kind === 'html')) {
        fitCur = null; prev.style.minHeight = '';
        prevUrl(api + '/f/' + curFolder + '/index?preview=1&t=' + Date.now());
      } else {
        prevBlank();
      }
    } else if (CONTENT()) {
      // Paint locally FIRST, on every path into this function, not just while
      // typing. The local render used to hang off the input event alone, so
      // typing was instant and everything else — opening a page, switching to
      // the preview pane, restoring a revision, a sync — still sat on the pier
      // for its first frame. That is the slow case people actually report,
      // because you open a document far more often than you type the first
      // character into one. src.value is already the new body at every call
      // site (applyPage sets it well before it calls here), so this paints the
      // document that is about to be rendered, not the one leaving the screen.
      // ...and the local paint IS the preview. The pier's "correcting"
      // render is gone: every content kind here (CONTENT ≡ md/gmi/html/text)
      // has a client renderer, and posting the whole document so the ship's
      // renderer could overrule ours cost ~2s of serial pier time per save
      // to fix divergence that would be a renderer BUG, not a runtime
      // condition — the boot snapshot has always trusted the local render.
      // Computed kinds (hoon, js, css) take the /f/ branch below: their
      // preview is the page's live data, which no client renderer can know.
      paintLocal();
    } else if (grubPath) {
      if (isRich(kindNow()) && !grubLoading) {
        const k = kindNow(), p = grubPath, s = grubShip;
        prevDoc(localShell('') + '<p style="opacity:.6;text-align:center;margin-top:3em">Loading preview…</p>');
        writerReady(k).then(() => {
          if (grubPath === p && grubShip === s && kindNow() === k && !previewHidden()) refreshPreview();
        }, () => {
          if (grubPath === p && grubShip === s && kindNow() === k && !previewHidden()) prevNone();
        });
      } else {
        prevNone();
      }
    } else if (current) {
      fitCur = null; prev.style.minHeight = '';
      // preview=1: the ship adds the editor's scrollbar rules to an html
      // answer, so a computed page's live document scrolls like the rest of
      // the editor instead of with the engine's native, theme-following bars
      prevUrl(api + '/f/' + current + '?preview=1&t=' + Date.now());
    }
  }
  // The way back into view for the pane (the phone's preview tab, or a
  // desktop view that shows it again). Chromium never paints a sandboxed
  // frame whose first document loaded while its pane was display:none, or
  // was replaced by a second write before it painted. Later documents, even
  // written back to back, paint fine once one has. A phone hides the pane
  // from boot (the tree tab comes first), so the preview tab stayed blank.
  // So: a fresh frame, written exactly once while the pane is visible.
  function showPreview() {
    const n = prev.cloneNode(false);
    n.removeAttribute('srcdoc'); n.removeAttribute('src'); n.style.minHeight = '';
    prev.replaceWith(n); prev = n; fitCur = null;
    if (CONTENT() || current || curFolder || grubPath) refreshPreview(); else prevBlank();
  }
  let localTimer = null;
  src.addEventListener('input', () => {
    if (!CONTENT()) return;
    // Typing sends nothing to the ship. The local render IS the preview for
    // every content kind (md/gmi/html/text), with no second authoritative
    // render behind it to wait for. refreshPreview says why. Computed kinds
    // (hoon, js, css) return above; their preview is the page's live data and
    // arrives from refreshPreview's /f/ branch after a save.
    //
    // local first, on a delay short enough to feel like typing
    clearTimeout(localTimer);
    localTimer = setTimeout(paintLocal, 60);
  });

  // ── compile errors (hoon pages) ──────────────────────────────────────────
  async function checkErrors() {
    if (!current) return;
    let t = '';
    try { t = await (await fetch(api + '/page-errors?name=' + encodeURIComponent(current))).text(); } catch {}
    if (t.trim()) {
      cerr.textContent = t;
      cerr.className = 'err';
      st('error', false);
    } else {
      cerr.textContent = CONTENT() ? 'saved' : 'compiled ok';
      cerr.className = 'ok';
      // clear the STATUS too, not just the error box. save() sets
      // 'compiling…' for computed kinds and only checkErrors can resolve it,
      // so without this every hoon/js/css page sat at "compiling…" forever
      // and looked wedged when it had in fact compiled fine.
      if (!CONTENT()) st('compiled ok');
      refreshPreview();
    }
  }
