  // ── shell frame: <lat-ribbon>, <lat-lpane>, <lat-rpane>, <lat-statusbar> ──
  // The ribbon down the left edge, a tabbed pane either side of the editor,
  // the status bar along the bottom and a corner toggle above each pane.
  // The panes render the old components (lat-tree, lat-ctl, lat-history,
  // lat-links) as children, so those upgrade into their sections when their
  // own files run, with every id intact.
  //
  // Every icon button is titled "Name (shortcut)" with an identical
  // aria-label: the glyph is its whole content, so the title is its name.
  const tip = (b, name, keys) => {
    const t = keys ? name + ' (' + keys + ')' : name;
    b.title = t;
    b.setAttribute('aria-label', t);
    return b;
  };
  const sbtn = (attrs, icon, name, keys) =>
    `<button type="button" class="sbtn" ${attrs} title="${name}${keys ? ' (' + keys + ')' : ''}"`
    + ` aria-label="${name}${keys ? ' (' + keys + ')' : ''}">${ico(icon)}</button>`;

  // ── actions ─────────────────────────────────────────────────────────────
  // Every command the palette (26-palette.js) lists is registered by the
  // file that builds its home, with the home's element carrying
  // data-action="<id>". The palette is an index over those homes and holds
  // no feature of its own: run does what clicking the home does. Declared
  // here, ahead of every home, since files load in filename order.
  // {id, name, home, keys?, run, when?}: `when`, for a home that exists
  // only while it is open (the page menu), says whether it applies now.
  const ACTIONS = [];
  const action = (a) => { ACTIONS.push(a); };
  const actionHome = (id) => document.querySelector('[data-action="' + CSS.escape(id) + '"]');
  // the common case: the home is one element, and running is clicking it
  const clickAction = (id, name, home, keys, when) => action({ id, name, home, keys, when,
    run: () => { const b = actionHome(id); if (b) b.click(); } });

  // [id, icon, name, keys] per pane tab. Their sections are filled by the
  // components below and, for the empty ones, by later steps.
  const PANES = {
    l: [['files', 'doc', 'Files', 'Ctrl+Shift+L'], ['know', 'know', 'Knowledge'],
      ['search', 'search', 'Search', 'Ctrl+Shift+F'], ['marks', 'mark', 'Bookmarks']],
    r: [['page', 'sliders', 'Sharing'], ['out', 'out', 'Outgoing links'],
      ['back', 'back', 'Backlinks'], ['outline', 'list', 'Outline'],
      ['comments', 'comment', 'Comments'], ['hist', 'hist', 'History']],
  };
  const FILL = {
    files: '<lat-tree></lat-tree>', know: '<lat-know></lat-know>',
    search: '<lat-search></lat-search>', marks: '<lat-marks></lat-marks>',
    page: '<lat-ctl></lat-ctl>',
    back: '<lat-links></lat-links>', hist: '<lat-history></lat-history>',
  };
  const paneHtml = (side, label) => `
<nav id="${side}tabs" class="ptabs" role="tablist" aria-label="${label}">
  ${PANES[side].map(([id, icon, name, keys]) =>
    sbtn(`role="tab" data-pt="${id}" data-action="pt-${id}" aria-selected="false"`, icon, name, keys)).join('\n  ')}
</nav>
<div id="${side}body" class="pbody">
  ${PANES[side].map(([id]) =>
    `<section data-pane="${id}" role="tabpanel" hidden>${FILL[id] || ''}</section>`).join('\n  ')}
</div>`;

  customElements.define('lat-ribbon', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<div class="corner" id="lcorner">${sbtn('id="treet" data-action="treet" aria-pressed="true"', 'pl', 'Left pane')}</div>
<nav class="ribbon" id="ribbon" aria-label="Ribbon">
  <div class="rtop"></div>
  <div class="rbot"></div>
</nav>`;
    }
  });
  customElements.define('lat-lpane', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `<aside class="pane lp" id="lpane">${paneHtml('l', 'Left pane')}</aside>`;
    }
  });
  customElements.define('lat-rpane', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<div class="corner" id="rcorner">${sbtn('id="ctlt" data-action="ctlt" aria-pressed="true"', 'pr', 'Right pane')}</div>
<aside class="pane rp" id="rpane">${paneHtml('r', 'Right pane')}</aside>`;
    }
  });
  customElements.define('lat-statusbar', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<footer class="statusbar" id="statusbar">
  <!-- role=status so "saved" and every failure are announced, not just
       painted onto a line a screen reader never revisits -->
  <span id="spin"></span><span id="status" class="muted" role="status" aria-live="polite"></span>
  <!-- Offline state is a CONDITION, not an event, so it cannot live in the
       status line: the next save, render or refresh overwrites that. This
       badge stays up for as long as the condition holds. -->
  <span id="offbadge" class="offbadge" role="status" aria-live="polite" hidden></span>
  <span class="grow"></span>
  <button type="button" id="errchip" class="errchip" hidden></button>
</footer>`;
      status = $('status'); spinner = $('spin'); offbadge = $('offbadge');
      renderOffline();   // a queue can outlive a session, so show it at boot
    }
  });

  // ── pane tabs and the corner toggles ────────────────────────────────────
  // One section per pane is shown. The choice persists per side, and an id
  // this build does not know (an older or newer layout) falls back to the
  // default rather than leaving the pane blank. Showing a section announces
  // it (lat-pane on document, detail {side, id}), so a section that loads
  // its list lazily (Knowledge, Bookmarks) fetches when it is first seen.
  // Knowledge (agent memory) stays hidden from the initial view for new users
  // until memories exist (page-dump.has_know / know-list / localStorage.latHasKnow),
  // enabled in Settings (localStorage.latShowKnow === '1'), or opened
  // directly (?view=know or a memory tab).
  let knowForced = false;
  let knowPopulated = false;
  try { if (localStorage.latHasKnow === '1') knowPopulated = true; } catch {}
  function knowShown() {
    if (knowForced || knowPopulated) return true;
    try { if (localStorage.latShowKnow === '1') return true; } catch {}
    try { if (new URLSearchParams(location.search).get('view') === 'know') return true; } catch {}
    return false;
  }
  function syncKnowTab() {
    const b = document.querySelector('#ltabs [data-pt="know"]');
    if (!b) return;
    const show = knowShown();
    b.hidden = !show;
    if (!show && paneShows('l', 'know')) paneTab('l', 'files');
  }
  function setKnowPopulated(has) {
    knowPopulated = !!has;
    try { localStorage.latHasKnow = knowPopulated ? '1' : '0'; } catch {}
    syncKnowTab();
  }
  function revealKnow() {
    knowForced = true;
    syncKnowTab();
  }
  // Forum stays hidden from the default ribbon until opted in via Settings
  // (localStorage.latShowForum === '1') or opened directly.
  let forumForced = false;
  function forumShown() {
    if (forumForced) return true;
    try { if (localStorage.latShowForum === '1') return true; } catch {}
    return false;
  }
  function syncForumBtn() {
    const b = $('rb-forum');
    if (b) b.hidden = !forumShown();
  }
  function revealForum() {
    forumForced = true;
    syncForumBtn();
  }
  const TABKEY = { l: 'appLTab', r: 'appRTab' };
  const TABDEF = { l: 'files', r: 'page' };
  function paneTab(side, id) {
    if (!PANES[side].some((p) => p[0] === id)) id = TABDEF[side];
    if (side === 'l' && id === 'know' && !knowShown()) id = TABDEF[side];
    for (const b of document.querySelectorAll('#' + side + 'tabs [data-pt]')) {
      const on = b.dataset.pt === id;
      b.classList.toggle('on', on);
      b.setAttribute('aria-selected', on ? 'true' : 'false');
    }
    for (const s of document.querySelectorAll('#' + side + 'body > section'))
      s.hidden = s.dataset.pane !== id;
    try { localStorage[TABKEY[side]] = id; } catch {}
    document.dispatchEvent(new CustomEvent('lat-pane', { detail: { side, id } }));
  }
  // the section a pane shows right now, for a file whose listener was added
  // after the boot-time paneTab below had already announced it
  const paneShows = (side, id) =>
    !document.querySelector('#' + side + 'body > [data-pane=' + id + ']').hidden;
  // The stored keys still mean HIDDEN ('1'), as they always have, so a
  // layout saved before the frame comes back the same. The buttons say
  // whether the pane is OPEN: pressed means showing.
  //
  // On a phone the panes are drawers over the document instead (97-mobar.js
  // has the scrim and the swipe), one at a time, and the same calls drive
  // them: a corner toggle, a pane tab's action, search. Whether a drawer is
  // open is not kept, and the desktop columns' stored state is left alone.
  const OPENKEY = { l: 'appNT', r: 'appNC' };
  const isMobile = () => matchMedia('(max-width: 820px)').matches;
  function paintPanes() {
    const ws = $('ws');
    const phone = isMobile();
    for (const [side, cls, id] of [['l', 'nt', 'treet'], ['r', 'nc', 'ctlt']]) {
      const shut = localStorage[OPENKEY[side]] === '1';
      ws.classList.toggle(cls, shut);
      const on = phone ? ws.classList.contains(side + 'draw') : !shut;
      const b = $(id);
      b.classList.toggle('on', on);
      b.setAttribute('aria-pressed', on ? 'true' : 'false');
    }
  }
  // counts the times a drawer was opened, so an open that lands late can
  // tell whether the user opened one again while it was loading
  let drawerSeq = 0;
  function drawer(side, open) {
    const ws = $('ws');
    if (open === undefined) open = !ws.classList.contains(side + 'draw');
    if (open && !ws.classList.contains(side + 'draw')) drawerSeq++;
    ws.classList.toggle('ldraw', open && side === 'l');
    ws.classList.toggle('rdraw', open && side === 'r');
    paintPanes();
    return open;
  }
  // opening a document puts both drawers away
  const drawersClose = () => drawer('l', false);
  // ...unless a drawer was opened since the open began (`seq`, drawerSeq
  // then). A link to a host that is down, or an upgrade on a busy pier,
  // lands seconds after the tap, and shutting a drawer opened since then
  // takes it away from under the user's thumb.
  const drawersCloseSince = (seq) => { if (drawerSeq === seq) drawersClose(); };
  function paneOpen(side, open) {
    if (isMobile()) return drawer(side, open);
    if (open === undefined) open = localStorage[OPENKEY[side]] === '1';
    try { localStorage[OPENKEY[side]] = open ? '0' : '1'; } catch {}
    paintPanes();
    return open;
  }
  for (const side of ['l', 'r']) {
    for (const b of document.querySelectorAll('#' + side + 'tabs [data-pt]'))
      b.onclick = () => paneTab(side, b.dataset.pt);
    paneTab(side, localStorage[TABKEY[side]]);
  }
  syncKnowTab();
  window.addEventListener('storage', (e) => {
    if (!e.key || e.key === 'latHasKnow') {
      try { knowPopulated = localStorage.latHasKnow === '1'; } catch {}
    }
    if (!e.key || e.key === 'latShowKnow' || e.key === 'latHasKnow') syncKnowTab();
    if (!e.key || e.key === 'latShowForum') syncForumBtn();
  });
  $('treet').onclick = () => paneOpen('l');
  $('ctlt').onclick = () => paneOpen('r');
  paintPanes();
  clickAction('treet', 'Toggle left pane', 'Top-left corner');
  clickAction('ctlt', 'Toggle right pane', 'Top-right corner');
  // A pane tab's action also opens its pane, which is what reaching the
  // tab takes by hand. Search is Ctrl+Shift+F's qOpen (79-search.js), which
  // does the same and focuses the field.
  for (const side of ['l', 'r']) {
    for (const [id, , name, keys] of PANES[side]) {
      const aid = 'pt-' + id;
      action({ id: aid, name: 'Show ' + name, home: side === 'l' ? 'Left pane' : 'Right pane', keys,
        run: id === 'search' ? () => qOpen()
          : () => {
            paneOpen(side, true);
            const b = actionHome(aid);
            if (b) b.click();
            // Files' shortcut lands in its tree (30-tree.js)
            if (id === 'files') treeFocus();
          } });
    }
  }

  // ── ribbon ──────────────────────────────────────────────────────────────
  // Items are registered here by the feature that owns them, never written
  // into the markup, so each one has exactly one home. bottom puts it in the
  // lower group (settings). Each one is also a palette action.
  function ribbonAdd({ id, icon, name, keys, run, bottom, when }) {
    const b = tip(document.createElement('button'), name, keys);
    b.type = 'button';
    b.className = 'sbtn';
    b.id = 'rb-' + id;
    b.dataset.rb = id;
    b.dataset.action = id;
    action({ id, name, home: 'Ribbon', keys, run, when });
    b.innerHTML = ico(icon);
    b.onclick = (ev) => run(ev);
    document.querySelector('#ribbon ' + (bottom ? '.rbot' : '.rtop')).append(b);
    return b;
  }

  // ── compile error chip ──────────────────────────────────────────────────
  // The error itself lives in the Page tab (#cerr), which may be closed or
  // behind another tab. While it holds an error the status bar says so, and
  // a click brings the Page tab forward. Watched rather than called from
  // each writer, since four files set #cerr. The watch is on the Page
  // section because #cerr does not exist yet: <lat-ctl> upgrades later.
  {
    const chip = $('errchip');
    chip.title = 'Show the error in the Sharing tab';
    const sync = () => {
      const c = $('cerr');
      const t = c && c.className === 'err' ? c.textContent.trim() : '';
      chip.hidden = !t;
      chip.textContent = t.split('\n')[0];
    };
    new MutationObserver(sync).observe(document.querySelector('#rbody > [data-pane=page]'),
      { childList: true, characterData: true, subtree: true, attributes: true });
    chip.onclick = () => { paneOpen('r', true); paneTab('r', 'page'); };
    sync();
  }

  // ── fast floating tooltip for chrome icon buttons ────────────────────────
  // Native title tooltips wait ~1 s and cannot follow keyboard focus. One
  // fixed bubble on document.body stays clear of overflow:hidden on the
  // ribbon and panes while leaving b.title and aria-label untouched.
  {
    const tipEl = document.createElement('div');
    tipEl.id = 'lattip';
    tipEl.className = 'lattip';
    tipEl.setAttribute('role', 'tooltip');
    tipEl.hidden = true;
    document.body.append(tipEl);
    let tipTimer = 0;
    let tipFor = null;
    const tipHide = () => { clearTimeout(tipTimer); tipFor = null; tipEl.hidden = true; };
    const tipPlace = (el) => {
      const txt = el.getAttribute('data-tip') || el.title;
      if (!txt || !el.isConnected) { tipHide(); return; }
      tipEl.textContent = txt;
      tipEl.hidden = false;
      const r = el.getBoundingClientRect();
      const tw = tipEl.offsetWidth, th = tipEl.offsetHeight;
      const inRib = !!el.closest('#ribbon');
      let x = inRib ? r.right + 8 : r.left + (r.width - tw) / 2;
      let y = inRib ? r.top + (r.height - th) / 2 : r.bottom + 6;
      if (!inRib && y + th > innerHeight - 4) y = r.top - th - 6;
      x = Math.max(6, Math.min(x, innerWidth - tw - 6));
      y = Math.max(6, Math.min(y, innerHeight - th - 6));
      tipEl.style.left = Math.round(x) + 'px';
      tipEl.style.top = Math.round(y) + 'px';
    };
    const tipTarget = (e) => e.target && e.target.closest
      && e.target.closest('.sbtn[title], .newcta[title], .tpath[title]');
    document.addEventListener('pointerover', (e) => {
      if (e.pointerType === 'touch') return;
      const el = tipTarget(e);
      if (!el || el === tipFor) return;
      tipHide();
      tipFor = el;
      tipTimer = setTimeout(() => { if (tipFor === el) tipPlace(el); }, 160);
    });
    document.addEventListener('pointerout', (e) => {
      if (tipFor && (!e.relatedTarget || !tipFor.contains(e.relatedTarget))) tipHide();
    });
    document.addEventListener('focusin', (e) => {
      const el = tipTarget(e);
      if (el && el.matches && el.matches(':focus-visible')) { tipFor = el; tipPlace(el); }
    });
    for (const ev of ['focusout', 'pointerdown', 'keydown', 'scroll'])
      addEventListener(ev, tipHide, true);
  }

  // for the browser suites, which cannot reach this scope
  window.latShell = {
    paneTab, paneOpen, ribbonAdd, drawer,
    knowShown, syncKnowTab, setKnowPopulated, revealKnow,
    forumShown, syncForumBtn, revealForum,
  };
