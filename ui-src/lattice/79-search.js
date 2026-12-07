  // ── search: <lat-search> ─────────────────────────────────────────────────
  // Grep, not an index.
  //
  // The first version queried /content-search, the term index. Two things were
  // wrong with that and only one was obvious. The obvious one: the index is
  // exact whole words, so "zaphod" does not find "zaphodbeeblebrox" and
  // "markers" does not find "marker". Searching as you type then says "nothing
  // matches" for every keystroke until you finish a word.
  //
  // The one that actually decides it: THE INDEX IS STALE. It is rebuilt by
  // /search-reindex and by nothing else, so a page written a minute ago is not
  // in it. In a tool you write into all day, the material you most want to find
  // is exactly the material the index does not have.
  //
  // The client already holds the corpus. page-dump carries every page body
  // inline and is refetched as the tree changes, so a substring scan over what
  // is already in memory is live, matches partial words and phrases, costs no
  // request per keystroke, and needs no index to maintain. For a personal store
  // this is milliseconds.
  //
  // The dump carries each page's share mode too. A results list that cannot
  // say which hits are published would show private notes and clearweb pages
  // looking identical, on a screen someone may be sharing. That badge is a
  // safety signal, so a tree that may not carry share modes (treeShares,
  // 30-tree.js) still asks /page-scopes rather than call a page private.
  //
  // It is the left pane's Search tab (13-frame.js renders <lat-search> into
  // that section), so results sit beside the document they open rather than
  // over it, and stay there for the next pick.
  customElements.define('lat-search', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<div class="tree qpane" id="qpane" role="search" aria-label="Search">
  <input id="qinput" type="search" placeholder="search your pages and notes" aria-label="Search your pages and notes" autocomplete="off" spellcheck="false">
  <div class="muted" id="qsum"></div>
  <div id="qlist" class="aclempty">type at least two characters</div>
</div>`;
    }
  });

  // Loaded when the tab is shown, not per keystroke: the scopes and the
  // memories are two requests, and then every keystroke is local.
  let qScopes = null;          // path -> 'private' | 'urbit' | 'clearweb'
  let qKnow = [];              // [{key, body}]
  let qKnowFailed = false;     // /know-all never answered this visit
  let qLoading = null;         // in-flight load, shared
  let qAt = '';                // both beacons when both last loaded (bothAt)
  // never-loaded and load-failed are different states. qCtxAttempts counts
  // how many times qLoadContextOnce has actually run since the tab was shown,
  // capped at two: the open-time load and one retry. A failure short of that
  // cap is worth trying again; past it, every keystroke would otherwise fire
  // the same doomed pair of requests forever.
  let qCtxAttempts = 0;
  // last painted hits and their rows, so ArrowUp/Down + Enter can act on
  // what is actually on screen without rescanning
  let qResults = [];
  let qRows = [];
  let qSel = -1;
  //  Showing the tab starts this, and the first keystroke wants it too. The
  //  pier serialises, so letting both fire meant four queued requests and a
  //  wait long enough to look like a hang. One load, both await it.
  function qLoadContext() {
    if (qLoading) return qLoading;
    qLoading = qLoadContextOnce().finally(() => { qLoading = null; });
    return qLoading;
  }
  async function qLoadContextOnce() {
    qCtxAttempts += 1;
    const at = bothAt();
    if (treeShares) {
      const m = new Map();
      for (const n of nodes) {
        if (n.page) m.set(n.path, n.share === 'clearweb' ? 'clearweb' : n.share === 'shared' ? 'urbit' : 'private');
      }
      qScopes = m;
    } else try {
      const r = await fetch(api + '/page-scopes');
      if (r.ok) {
        const m = new Map();
        for (const it of ((await r.json()).items || [])) m.set(it.path, it.scope);
        qScopes = m;
      }
    } catch {}
    try {
      const r = await fetch(api + '/know-all');
      if (r.ok) { qKnow = (await r.json()).items || []; qKnowFailed = false; }
      else qKnowFailed = true;
    } catch { qKnowFailed = true; }
    //  stamped only when BOTH landed, so a half-failed load is retried
    qAt = qScopes && !qKnowFailed ? at : '';
  }

  // non-overlapping occurrence count: split yields pieces-1 = matches. The
  // empty-needle guard stays, since split('') would count every character.
  const qCount = (hay, needle) => needle ? hay.split(needle).length - 1 : 0;
  // a line of context around the hit, the way grep shows it
  const qSnip = (body, at, len) => {
    const from = Math.max(0, at - 40);
    const to = Math.min(body.length, at + len + 40);
    return (from ? '…' : '') + body.slice(from, to).replace(/\s+/g, ' ') + (to < body.length ? '…' : '');
  };

  // fallback word extraction for a map page before map.js has loaded
  const geoFallback = (b) => {
    try {
      const d = JSON.parse(b);
      if (!d || typeof d !== 'object') return '';
      const out = [];
      if (d.lattice && typeof d.lattice.title === 'string') out.push(d.lattice.title);
      for (const f of Array.isArray(d.features) ? d.features : []) {
        const pr = f && f.properties;
        if (!pr || typeof pr !== 'object') continue;
        for (const key of ['name', 'kind', 'note']) if (typeof pr[key] === 'string' && pr[key]) out.push(pr[key]);
      }
      return out.join('\n');
    } catch { return ''; }
  };
  // a Writer page, a spreadsheet or a map is searched as its words, not its markup
  const qTx = new Map();
  const searchText = (k, b, p) => {
    if (!isRich(k)) return b;
    const lib = richLib(k), has = !!lib;
    let m = qTx.get(p);
    if (!m || m[0] !== b || m[2] !== has || m[3] !== k) {
      const tx = lib ? lib.extract.text(b)
        : k === 'geojson' ? geoFallback(b)
        : (b.split('<office:body>')[1] || '')
          .replace(/<\/text:[ph]>|<text:(s|tab|line-break)\b[^>]*>/g, ' ').replace(/<[^>]*>/g, '').replace(/&amp;/g, '&');
      qTx.set(p, m = [b, tx, has, k]);
    }
    return m[1];
  };
  //  one hit builder for both corpora. A page and a memory differ only in
  //  where the key and the body come from, and in what the badge says.
  const qHit = (key, body, q, scope, know, dpath) => {
    const hay = body.toLowerCase();
    const at = hay.indexOf(q);
    const inPath = key.toLowerCase().includes(q) || (!!dpath && dpath.toLowerCase().includes(q));
    if (at < 0 && !inPath) return null;
    return {
      key, dpath: dpath || '', scope, inPath, know,
      hits: at < 0 ? 0 : qCount(hay, q),
      snip: at < 0 ? '' : qSnip(body, at, q.length),
    };
  };

  //  the scan is pure: it reads the corpora already in memory and returns the
  //  ranked hits plus how many pages it could not look inside.
  function qScan(q) {
    const out = [];
    let skipped = 0;
    for (const n of nodes) {
      if (!n.page) continue;
      // A body over the dump's inline cap is not here, only its size. Say so
      // rather than quietly returning a result set that is missing pages.
      if (typeof n.body !== 'string') { skipped += 1; continue; }
      // NOT defaulted to 'private'. If the exposure lookup failed, or the
      // page is newer than it, calling it private would be a false safety
      // signal on a clearweb page: exactly the misread this badge exists to
      // prevent. Unknown says unknown.
      const h = qHit(n.path, searchText(n.kind, n.body, n.path), q, (qScopes && qScopes.get(n.path)) || 'unknown', false, displayPath(n.path));
      if (h) out.push(h);
    }
    for (const k of qKnow) {
      const h = qHit(String(k.key || '').replace(/^\/+/, ''),
        String(k.body || ''), q, 'knowledge', true);
      if (h) out.push(h);
    }
    // a name match is what you meant more often than a body match, then
    // whichever mentions it most
    out.sort((a, b) => (b.inPath - a.inPath) || (b.hits - a.hits) || a.key.localeCompare(b.key));
    return { out, skipped };
  }

  // opening a hit is the same move whether the mouse clicked it or Enter
  // picked it off the highlighted row
  const qOpenResult = (h, ev) => openIn(h.know ? 'know' : 'page', h.key, { ev });

  // the highlighted row alone, no rebuild: an inline background rather than
  // a class, since the app's .on styling is defined per-component and this
  // list has none of its own yet
  function qHighlight() {
    qRows.forEach((a, i) => { a.style.background = i === qSel ? 'var(--surface)' : ''; });
  }

  //  the summary line and the list. Names and bodies are content, so every
  //  string here goes in through textContent.
  function qPaint(host, sum, out, skipped) {
    const parts = [];
    if (out.length) parts.push(out.length + ' result' + (out.length === 1 ? '' : 's'));
    if (skipped) parts.push(skipped + ' large page(s) not scanned');
    if (qKnowFailed) parts.push('memories not searched');
    sum.textContent = parts.join(' · ');
    host.textContent = '';
    // a fresh result set starts with nothing highlighted
    qSel = -1;
    qRows = [];
    if (!out.length) {
      qResults = [];
      host.className = 'aclempty';
      // nodes starts empty and fills once the page-dump lands, seconds away
      // on a cold load. Zero hits against an empty corpus is not the same
      // claim as zero hits against the real one.
      host.textContent = nodes.some((n) => n.page) ? 'nothing matches that' : 'pages still loading…';
      return;
    }
    host.className = '';
    qResults = out.slice(0, 100);
    const ul = document.createElement('ul');
    ul.className = 'qlist';
    for (const h of qResults) {
      const li = document.createElement('li');
      const a = document.createElement('a');
      a.href = '#';
      const b = document.createElement('span');
      b.className = 'qbadge ' + h.scope;
      b.textContent = h.scope;
      const n = document.createElement('span');
      n.className = 'qname';
      const shown = h.dpath || h.key;
      n.textContent = shown;                 // textContent: names are content
      if (h.dpath && h.dpath !== h.key) a.title = h.key;
      a.appendChild(b);
      a.appendChild(n);
      if (h.snip) {
        const s = document.createElement('span');
        s.className = 'qprev muted';
        s.textContent = h.snip;              // and so are bodies
        a.appendChild(s);
      }
      a.onclick = (e) => { e.preventDefault(); qOpenResult(h, e); };
      a.onauxclick = (e) => { if (e.button === 1) { e.preventDefault(); qOpenResult(h, e); } };
      qRows.push(a);
      li.appendChild(a);
      ul.appendChild(li);
    }
    host.appendChild(ul);
  }

  let qSeq = 0;
  async function runSearch(raw) {
    const host = $('qlist');
    const sum = $('qsum');
    const q = String(raw || '').trim().toLowerCase();
    if (q.length < 2) {
      host.className = 'aclempty';
      host.textContent = 'type at least two characters';
      sum.textContent = '';
      return;
    }
    const mine = ++qSeq;
    // qScopes stays null both before the first load and after a failed one,
    // so gate on the attempt count instead: one retry, then search on with
    // scopes unknown rather than firing the same pair of requests every
    // keystroke a slow or unreachable pier ever gets typed at.
    if (!qScopes && qCtxAttempts < 2) {
      //  the exposure map and the memories are fetched once per open, and on a
      //  slow pier that is seconds. Say so, rather than showing an empty list
      //  that reads as "no results".
      host.className = 'aclempty';
      host.textContent = 'searching\u2026';
      const end = busy(null, $('lpane'));
      try { await qLoadContext(); } finally { end(); }
      if (mine !== qSeq) return;
    }
    const { out, skipped } = qScan(q);
    qPaint(host, sum, out, skipped);
  }

  // qPrime: what showing the tab owes, however it was shown (Ctrl+Shift+F, the
  // tab button, the phone sheet). The exposure map and the memories are
  // refetched only when a beacon moved since they loaded (90-sync.js), not
  // on every visit.
  const qPrime = () => {
    if (streamLive && qAt && qAt === bothAt()) return;
    qScopes = null;                          // refresh exposure
    qCtxAttempts = 0;                        // this visit gets its own retry
    qLoadContext();
  };
  document.addEventListener('lat-pane', (e) => {
    if (e.detail.side === 'l' && e.detail.id === 'search') qPrime();
  });
  // the query stays in the box between visits; selected, so typing replaces it
  const qOpen = () => {
    paneOpen('l', true);
    paneTab('l', 'search');
    const i = $('qinput');
    i.focus();
    i.select();
  };

  // Local now, so this can be short. It exists to avoid rescanning on every
  // keystroke of a fast typist, not to avoid requests.
  let qTimer = null;
  $('qinput').oninput = () => {
    clearTimeout(qTimer);
    const v = $('qinput').value;
    qTimer = setTimeout(() => runSearch(v), 80);
  };
  $('qinput').onkeydown = (e) => {
    // the omnibar's pattern: arrows move a highlighted row, Enter opens it.
    // With nothing highlighted, Enter falls through to its old job of
    // re-running the scan.
    if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && qResults.length) {
      e.preventDefault();
      qSel = e.key === 'ArrowDown'
        ? (qSel + 1) % qResults.length
        : (qSel - 1 + qResults.length) % qResults.length;
      qHighlight();
      qRows[qSel].scrollIntoView({ block: 'nearest' });
      return;
    }
    if (e.key === 'Enter') {
      clearTimeout(qTimer);
      if (qSel >= 0 && qResults[qSel]) { e.preventDefault(); qOpenResult(qResults[qSel], e); return; }
      runSearch($('qinput').value);
    }
  };

  // Ctrl/Cmd+Shift+F, find in files (Ctrl/Cmd+K is the palette). By e.key,
  // so it is the F on the keyboard's own layout. CAPTURE phase on window,
  // so nothing downstream can swallow it. Vim mode's handler is capture-
  // phase on the textarea and consumes normal-mode keys whole; being ahead
  // of it is more robust than listing exemptions there, and vim has no
  // Ctrl+Shift chords of its own.
  window.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      e.stopPropagation();
      qOpen();
    }
  }, true);
