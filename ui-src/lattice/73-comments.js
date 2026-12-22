  // ── comments inbox: <lat-comments> ───────────────────────────────────────
  // Comments arrive from OTHER ships, and until now the workspace had no view
  // of them. The reader rendered a thread per page, so finding out anyone had
  // replied meant visiting each published page. This is the owner's side: what
  // came in, across every page, newest first, with a way to remove one.
  //
  // Reuses the .aclwrap/.aclbar/.aclbody styles rather than growing a second
  // set that would drift from them. It shows in a tool tab (24-tools.js).
  customElements.define('lat-comments', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<div class="aclwrap" id="cmwrap" hidden role="region" aria-label="inbox">
  <div class="aclbar">
    <h2>Inbox</h2>
    <span class="ibtabs" role="tablist">
      <button id="ibtab-held" role="tab" data-ib="held">Held</button>
      <button id="ibtab-act" role="tab" data-ib="act">Activity</button>
      <button id="ibtab-cm" role="tab" data-ib="cm">Comments</button>
    </span>
    <span class="muted" id="cmsum"></span>
    <span class="grow"></span>
    <button id="ibreadall" hidden>mark all read</button>
    <button id="cmreload" class="ico" title="reload from ship">&#8635;</button>
  </div>
  <div class="aclbody">
    <div id="ibheld" hidden></div>
    <div id="ibact" hidden></div>
    <div id="cmlist" hidden></div>
  </div>
</div>`;
    }
  });

  let inbox = [];
  let cmGen = 0;
  let cmLoaded = false;
  let cmCommentsLoaded = false;
  let cmCommentsGen = 0;
  let cmCommentsFly = null;
  async function loadComments(force = false) {
    if (!force && cmCommentsFly) return cmCommentsFly;
    const gen = ++cmCommentsGen;
    const host = $('cmlist');
    if (host && !host.childElementCount) {
      host.className = 'aclempty';
      host.textContent = 'loading\u2026';
    }
    const p = (async () => {
      let d = null;
      try {
        const r = await busyFetch(api + '/comments-inbox');
        if (gen !== cmCommentsGen) return;
        if (!r.ok) { st('comments failed' + await errText(r), false); return; }
        d = await r.json();
      } catch { if (gen === cmCommentsGen) st('comments failed', false); return; }
      if (gen !== cmCommentsGen) return;
      inbox = d.items || [];
      cmCommentsLoaded = true;
      renderComments(d.total || inbox.length);
    })().finally(() => { if (cmCommentsFly === p) cmCommentsFly = null; });
    cmCommentsFly = p;
    return p;
  }

  // The inbox by default. The Comments tab (76-outline.js) passes one
  // page's share of it, its own host and empty line, and its own reload,
  // and leaves out the page link, which would only point at itself.
  function renderComments(total, {
    host = $('cmlist'), items = inbox, sum = $('cmsum'), reload = () => loadComments(true),
    // say WHY it might be empty. Comments are opt-in per page, so "none yet"
    // and "never enabled anywhere" look identical and mean different things
    empty = 'No comments. They are opt-in per page: switch them on in a '
      + 'page\'s Sharing tab.',
    pageLink = true,
  } = {}) {
    if (!host) return;
    host.textContent = '';
    host.className = '';
    if (sum) {
      sum.textContent = items.length
        ? items.length + (total > items.length ? ' of ' + total : '') + ' comment'
          + (total === 1 ? '' : 's')
        : '';
    }
    if (!items.length) {
      host.className = 'aclempty';
      host.textContent = empty;
      return;
    }
    const grid = document.createElement('div');
    grid.className = 'aclgrid';
    for (const c of items) {
      const card = document.createElement('div');
      card.className = 'aclcard';
      const head = document.createElement('header');
      const who = document.createElement('b');
      who.textContent = c.author;
      const del = document.createElement('button');
      del.textContent = 'remove';
      del.className = 'acl-del';
      del.onclick = async () => {
        if (!(await askDanger('remove this comment by ' + c.author + '?', 'remove'))) return;
        const r = await busyFetch(api + '/comment-del?page=' + encodeURIComponent(c.page) +
          '&id=' + encodeURIComponent(c.id), { method: 'POST' }).catch(() => null);
        if (!r || !r.ok) { st('remove failed' + await errText(r), false); return; }
        st('comment removed');
        reload();
      };
      head.appendChild(who); head.appendChild(del);
      card.appendChild(head);

      // the page it landed on, clickable. The point of an inbox is getting
      // to the thing being talked about
      if (pageLink) {
        const on = document.createElement('a');
        on.className = 'gname';
        on.textContent = c.page;
        on.style.cursor = 'pointer';
        on.onclick = (e) => openIn('page', c.page, { ev: e });
        card.appendChild(on);
      }

      const body = document.createElement('div');
      body.style.whiteSpace = 'pre-wrap';
      body.style.overflowWrap = 'anywhere';
      body.textContent = c.body;
      card.appendChild(body);

      const when = document.createElement('div');
      when.className = 'aclnote';
      when.textContent = c.when;
      card.appendChild(when);
      grid.appendChild(card);
    }
    host.appendChild(grid);
  }

  // ── held and activity ────────────────────────────────────────────────────
  // The inbox has three tabs. Held: comet comments waiting on a page set to
  // held, across every page (GET /held-comments), approved or rejected here
  // as in a page's Page tab. Activity: what happened to the owner, a comment
  // from another ship on one of their pages, a reply to their post or
  // comment on a board they host, and a reply on another ship's board its
  // host told this ship about (GET /notify). Each item is read or unread on
  // the ship, so every tab and device agrees. Comments: every comment, with
  // remove, as before.
  let ibTab = null;
  let ibPickGen = 0;
  let held = [];
  let acts = [];
  const ago = (ms) => new Date(ms).toLocaleString();

  // Suppress self-generated comment or reply notifications even if an older
  // ship or stale payload included one. Comments, replies, shares, asks, and
  // followed-folder updates from other ships are always preserved.
  function isSelfCommentActivity(a) {
    if (!a) return false;
    const who = typeof a.who === 'string' ? a.who.trim().toLowerCase() : '';
    if (!who) return false;
    const host = typeof a.host === 'string' ? a.host.trim().toLowerCase() : '';
    const self = typeof ourShip === 'string' ? ourShip.trim().toLowerCase() : '';
    if (a.kind === 'comment' || a.kind === 'reply') {
      return (!!self && who === self) || (!!host && who === host);
    }
    if (a.kind === 'remote') {
      return !!self && who === self;
    }
    return false;
  }
  function filterActivity(items) {
    return (Array.isArray(items) ? items : []).filter((a) => !isSelfCommentActivity(a));
  }

  function ibShow(tab, { fetchCm = true } = {}) {
    ibTab = tab;
    for (const b of document.querySelectorAll('#cmwrap .ibtabs button')) {
      b.setAttribute('aria-selected', String(b.dataset.ib === tab));
    }
    $('ibheld').hidden = tab !== 'held';
    $('ibact').hidden = tab !== 'act';
    $('cmlist').hidden = tab !== 'cm';
    $('ibreadall').hidden = tab !== 'act' || !acts.some((a) => !a.read);
    const sum = $('cmsum');
    if (tab === 'held') sum.textContent = held.length ? held.length + ' held' : '';
    else if (tab === 'act') {
      const n = acts.filter((a) => !a.read).length;
      sum.textContent = n ? n + ' unread' : '';
    } else if (!cmCommentsLoaded) {
      const host = $('cmlist');
      if (host && !host.childElementCount) ibEmpty(host, 'loading\u2026');
      sum.textContent = '';
      if (fetchCm && !cmCommentsFly) loadComments();
    } else renderComments(inbox.length);
  }
  for (const b of document.querySelectorAll('#cmwrap .ibtabs button')) {
    b.onclick = () => { ibPickGen++; ibShow(b.dataset.ib); };
  }

  function ibCard(author, label, onLabel, body, when) {
    const card = document.createElement('div');
    card.className = 'aclcard';
    const head = document.createElement('header');
    const who = document.createElement('b');
    who.textContent = author;
    head.appendChild(who);
    card.appendChild(head);
    if (label) {
      const on = document.createElement('a');
      on.className = 'gname';
      on.textContent = label;
      on.style.cursor = 'pointer';
      on.onclick = onLabel;
      card.appendChild(on);
    }
    const b = document.createElement('div');
    b.style.whiteSpace = 'pre-wrap';
    b.style.overflowWrap = 'anywhere';
    b.textContent = body;               // text, never HTML
    card.appendChild(b);
    const w = document.createElement('div');
    w.className = 'aclnote';
    w.textContent = ago(when);
    card.appendChild(w);
    return card;
  }
  const ibButton = (card, label, run) => {
    const b = document.createElement('button');
    b.textContent = label;
    b.onclick = async () => { b.disabled = true; await run(); b.disabled = false; };
    card.querySelector('header').appendChild(b);
    return b;
  };
  function ibEmpty(host, text) {
    host.className = 'aclempty';
    host.textContent = text;
  }

  function renderHeld() {
    const host = $('ibheld');
    if (!host) return;
    host.textContent = '';
    host.className = '';
    if (!held.length) {
      ibEmpty(host, 'Nothing held. Comet comments wait here when a page\'s comet '
        + 'comments are set to held in its Sharing tab.');
      return;
    }
    const grid = document.createElement('div');
    grid.className = 'aclgrid';
    for (const c of held) {
      const card = ibCard(c.author, c.page, (e) => openIn('page', c.page, { ev: e }), c.body, c.when);
      for (const act of ['approve', 'reject']) {
        ibButton(card, act, async () => {
          const r = await mutate(api + '/comet-pending?page=' + encodeURIComponent(c.page)
            + '&id=' + encodeURIComponent(c.id) + '&do=' + act);
          if (!r || !r.ok) { st(act + ' failed' + await errText(r), false); return; }
          st(act === 'approve' ? 'comment approved' : 'comment rejected');
          await loadHeld();
          ibShow(ibTab);
          refreshInboxBadge(true);
        });
      }
      grid.appendChild(card);
    }
    host.appendChild(grid);
  }

  async function loadHeld() {
    try {
      const r = await busyFetch(api + '/held-comments');
      if (!r.ok) { st('held comments failed' + await errText(r), false); return false; }
      held = (await r.json()).items || [];
    } catch { st('held comments failed', false); return false; }
    renderHeld();
    return true;
  }

  // where an activity item points: a page of ours, a thread on a board we
  // host, or a thread on another ship's board read through this ship
  const actLabel = (a) => {
    if (a.kind === 'comment') return 'comment on ' + a.where;
    // a share, its answer, or an ask (73r-access.js)
    if (SHARE_KINDS.has(a.kind) || a.kind === 'ask') return shareLabel(a);
    const t = a.title ? ': ' + a.title : '';
    if (a.kind === 'remote') return 'reply on ' + a.host + '/' + a.where + t;
    if (a.kind === 'reply') return 'reply on ' + a.where + t;
    // a followed folder's new pages: the ship words it, "N new pages in
    // <folder> from ~ship", one item per folder
    if (a.kind === 'folder') return a.title || a.where;
    return a.where;
  };
  const actOpen = (a, e) => {
    if (SHARE_KINDS.has(a.kind) || a.kind === 'ask') return shareOpen(a, e);
    if (a.kind === 'folder') return browseIn(api + '?url=' + encodeURIComponent('urb://' + a.host + a.where + '/'));
    if (a.kind === 'comment') return openIn('page', a.where, { ev: e });
    const tail = encodeURIComponent(a.where) + '/' + a.post;
    return browseIn(a.kind === 'remote'
      ? '/apps/lattice/forum-remote/' + a.host + '/' + tail
      : '/apps/lattice/forum/' + tail);
  };
  async function markRead(q) {
    const r = await mutate(api + '/notify-read?' + q);
    if (!r || !r.ok) { st('mark read failed' + await errText(r), false); return false; }
    return true;
  }

  function renderActivity() {
    const host = $('ibact');
    if (!host) return;
    host.textContent = '';
    host.className = '';
    if (!acts.length) {
      ibEmpty(host, 'No activity yet. Comments from other ships on your pages, '
        + 'replies to your forum posts and comments, shares and edit requests show here.');
      return;
    }
    const grid = document.createElement('div');
    grid.className = 'aclgrid';
    for (const a of acts) {
      const read = async () => {
        if (a.read || !(await markRead('id=' + encodeURIComponent(a.id)))) return;
        a.read = true;
        card.classList.remove('unread');
        if (mk) mk.remove();
        ibShow(ibTab);
        refreshInboxBadge(true);
      };
      const card = ibCard(a.who, actLabel(a), (e) => { read(); actOpen(a, e); }, a.body, a.when);
      card.classList.toggle('unread', !a.read);
      const mk = a.read ? null : ibButton(card, 'mark read', read);
      ibButton(card, 'open', async () => { read(); await actOpen(a); });
      const w = a.kind === 'ask' && askOf(a.who, a.where);
      if (w) askButtons(card, w, async () => { await loadActivity(); ibShow(ibTab); });
      grid.appendChild(card);
    }
    host.appendChild(grid);
  }

  async function loadActivity() {
    try {
      // Fetch asks alongside activity on the foreground lane so an ask card
      // offers approve and deny only while it waits.
      const [r] = await Promise.all([busyFetch(api + '/notify'), loadAsks()]);
      if (!r.ok) { st('activity failed' + await errText(r), false); return false; }
      acts = filterActivity((await r.json()).items || []);
    } catch { st('activity failed', false); return false; }
    renderActivity();
    return true;
  }
  $('ibreadall').onclick = async () => {
    if (!(await markRead('all=1'))) return;
    st('all activity marked read');
    await loadActivity();
    ibShow('act');
    refreshInboxBadge(true);
  };

  // ── the badge ────────────────────────────────────────────────────────────
  // On the ribbon's inbox button: held comet comments plus unread activity,
  // with the count in its name so a screen reader hears it too (title and
  // label stay identical). No sound and no OS notification, by design.
  function paintUnread(n) {
    const b = $('rb-inbox');
    if (!b) return;
    if (n > 0) { b.dataset.n = n > 99 ? '99+' : String(n); b.classList.add('has-unread'); }
    else { delete b.dataset.n; b.classList.remove('has-unread'); }
    tip(b, n > 0 ? 'Inbox, ' + b.dataset.n + ' unread' : 'Inbox');
  }

  // GET /notify-count is two directory reads and no bodies. It runs on a
  // refresh, throttled to once a minute, and at once (`now`) when the
  // /beacon/notify stamp moves (90-sync.js) or the user acted here.
  const BADGE_MS = 60000;
  let badgeAt = 0;
  async function refreshInboxBadge(now) {
    if (!now && Date.now() - badgeAt < BADGE_MS) return;
    badgeAt = Date.now();
    let d = null;
    try {
      // bgFetch: a badge must never queue ahead of something the user asked
      // for (this call is why page opens measured 6s+, see 10-shell.js)
      const r = await bgFetch(api + '/notify-count');
      if (!r.ok) return;                 // a failed count is not worth reporting
      d = await r.json();
    } catch { return; }
    paintUnread((d.held || 0) + (d.unread || 0));
  }
  // the old name, which the refresh paths call
  const refreshCommentBadge = () => refreshInboxBadge(false);
  // A followed folder's new pages arrive as one activity item of kind
  // %folder per folder (lib/lattice-notify +folder-item): the ship files it
  // when a read finds more new pages, and marks it read when they are all
  // opened (69x-follow.js), stamping /beacon/notify both times.

  // the inbox's tab came forward (24-tools.js): show the active tab at once
  // (never blank behind slow fetches), load held + activity + asks in one
  // fast /inbox round-trip (falling back to the split routes on older ships),
  // update the badge from that answer, and fetch /comments-inbox afterward
  // so it never blocks Activity or Held on the single-threaded pier.
  async function cmLoad() {
    const gen = ++cmGen;
    const prevTab = ibTab;
    const pickAt = ibPickGen;
    if (!cmLoaded) {
      for (const id of ['ibheld', 'ibact']) {
        const el = $(id);
        if (el && !el.childElementCount) ibEmpty(el, 'loading\u2026');
      }
    }
    ibShow(prevTab || (held.length ? 'held' : 'act'), { fetchCm: false });
    let ok = false;
    let fallback = false;
    let inboxErr = null;
    try {
      const r = await busyFetch(api + '/inbox');
      if (r && r.ok) {
        let d = null;
        try { d = await r.json(); } catch {}
        if (gen !== cmGen) return;
        if (d && Array.isArray(d.held) && Array.isArray(d.items)) {
          held = d.held;
          acts = filterActivity(d.items);
          if (d.asks) {
            askPend = d.asks.pending || [];
            askSent = d.asks.sent || [];
          }
          renderHeld();
          renderActivity();
          renderAsks();
          ok = true;
        } else {
          fallback = true;
        }
      } else if (r && r.status === 404) {
        fallback = true;
      } else {
        inboxErr = r;
      }
    } catch { inboxErr = null; }
    if (fallback) {
      const [heldOk, actOk] = await Promise.all([loadHeld(), loadActivity()]);
      if (gen !== cmGen) return;
      ok = heldOk && actOk;
    } else if (!ok) {
      if (gen !== cmGen) return;
      st('inbox failed' + await errText(inboxErr), false);
      if (!cmLoaded) {
        for (const id of ['ibheld', 'ibact']) {
          const el = $(id);
          if (el && !el.childElementCount) ibEmpty(el, 'Could not load inbox.');
        }
      }
    }
    if (ok) {
      cmLoaded = true;
      paintUnread(held.length + acts.filter((a) => !a.read).length);
      badgeAt = Date.now();
    }
    const targetTab = ibPickGen !== pickAt ? ibTab : (prevTab || (held.length ? 'held' : 'act'));
    ibShow(targetTab, { fetchCm: false });
    // Fetch all-page comments after the fast primary views have painted,
    // unless clicking the Comments tab already started one.
    if (!cmCommentsFly) loadComments(true);
  }
  $('cmreload').onclick = () => { cmCommentsLoaded = false; cmLoad(); };
