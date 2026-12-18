  // ── in-app dialogs, NEVER browser-native prompt/confirm/alert ────────────
  // <lat-dialog> owns the dialog's markup AND wiring. The shell only carries
  // the tag, so the served HTML can never be missing an element this file
  // expects (the old cache-skew guards existed exactly for that gap).
  let dlg, dlgMsg, dlgIn, dlgSel, dlgOpts, dlgKind;
  let dlgDone = null;
  let dlgFrom = null;   // focus to hand back on close
  const dlgClose = (v) => {
    if (!dlgDone) return;
    dlg.hidden = true;
    //  hand focus back to where it was before the dialog took it. Hiding the
    //  focused element drops focus to body, which loses a keyboard or screen
    //  reader user's place. The element may have been removed meanwhile
    //  (a tree re-render replaces its rows), hence the isConnected guard.
    const f = dlgFrom; dlgFrom = null;
    if (f && f.isConnected) f.focus();
    const d = dlgDone; dlgDone = null; d(v);
  };
  const dlgOpen = (msg, okLabel) => {
    dlgFrom = document.activeElement;
    dlgMsg.textContent = msg;
    $('dlgok').textContent = okLabel || 'ok';
    dlg.hidden = false;
    return new Promise((res) => { dlgDone = res; });
  };
  // ask: text-input dialog → string | null (cancel). `selectLeaf` selects
  // only the title segment after the last `/` so renaming feels like editing
  // a document title while preserving its folder prefix.
  const ask = (msg, value, okLabel, selectLeaf = false) => {
    dlgSel.hidden = true;
    dlgIn.hidden = false;
    dlgKind.hidden = true;
    dlgIn.value = value || '';
    const p = dlgOpen(msg, okLabel);
    dlgIn.focus();
    const len = dlgIn.value.length;
    if (selectLeaf && len) {
      const cut = dlgIn.value.lastIndexOf('/');
      dlgIn.setSelectionRange(cut >= 0 ? cut + 1 : 0, len);
    } else {
      dlgIn.setSelectionRange(len, len);
    }
    return p;
  };
  //  what a name that slugs to nothing is told (realName, 10-shell.js), here
  //  and in quick open's Create (26-palette.js)
  const NO_NAME = 'that name has nothing to go by — use at least one letter or digit.';
  //  askNameKind: a name AND the kind to save it as, in one dialog.
  //
  //  The kind used to be reachable only from the bar, which the desktop shell
  //  hides. So the one place a desktop user names a file was also the one
  //  place they could not say what it was, and everything arrived as md.
  //
  //  Options are cloned from the hidden kind picker (#pkind, 23-tabhead.js)
  //  rather than restated, so a kind added there (tex was) appears here with
  //  no second edit. `fixed` shows the kind without letting it change: a new
  //  memory is always md. `optional`: an empty name is an answer, the
  //  name '' (a new page in a folder, 35-pages.js), and only a cancel is null.
  const askNameKind = async (msg, value, okLabel, kind, fixed, optional) => {
    dlgKind.textContent = '';
    const src = $('pkind');
    if (src) for (const o of src.options) dlgKind.appendChild(o.cloneNode(true));
    dlgKind.value = kind || (src && src.value) || 'md';
    dlgKind.disabled = !!fixed;
    let seed = value || '';
    let note = '';
    for (;;) {
      dlgSel.hidden = true;
      dlgIn.hidden = false;
      dlgKind.hidden = false;
      dlgIn.value = seed;
      const p = dlgOpen(note + msg, okLabel);
      dlgIn.focus();
      dlgIn.setSelectionRange(dlgIn.value.length, dlgIn.value.length);
      const raw = await p;
      const picked = dlgKind.value;
      dlgKind.hidden = true;
      if (raw === null) return null;
      const name = raw.replace(/^[\s/]+|[\s/]+$/g, '');
      if (!name) return optional ? { name, kind: picked } : null;
      if (realName(name)) return { name: name.split('/').map((s) => s.trim()).filter(Boolean).join('/'), kind: picked };
      seed = name;
      note = NO_NAME + ' ';
    }
  };
  // askName: ask() for a path-like name, re-prompting until the server would
  // accept it. Every one of these prompts feeds a route that enforces
  // +valid-name, and a rejection came back as a bare status code ("folder
  // failed 400") that never said what was wrong. Returns the CLEANED name,
  // so callers do not each re-implement the trim and slash strip. The name
  // is what was TYPED: callers put it through realName() for the path the
  // ship gets and the display name (if any) that goes with it.
  const askName = async (msg, value, okLabel, selectLeaf = false) => {
    let seed = value || '';
    let note = '';
    for (;;) {
      const raw = await ask(note + msg, seed, okLabel, selectLeaf);
      if (raw === null) return null;
      const name = raw.replace(/^[\s/]+|[\s/]+$/g, '');
      if (!name) return null;
      if (realName(name)) return name.split('/').map((s) => s.trim()).filter(Boolean).join('/');
      seed = name;
      note = NO_NAME + ' ';
    }
  };
  // askConfirm: yes/no dialog → boolean
  const askConfirm = (msg, okLabel) => {
    dlgSel.hidden = true;
    dlgKind.hidden = true;
    dlgIn.hidden = true;
    const p = dlgOpen(msg, okLabel);
    $('dlgok').focus();
    return p.then((v) => v !== null);
  };
  //  askDanger: askConfirm for what cannot be undone. Cancel holds the
  //  focus, so Enter (a key a user leans on to dismiss things) cancels,
  //  and the destructive button is reached only on purpose: a click, or
  //  Tab then Enter. The button is painted as destructive while it shows.
  const askDanger = (msg, okLabel) => {
    dlgSel.hidden = true;
    dlgKind.hidden = true;
    dlgIn.hidden = true;
    const ok = $('dlgok');
    const p = dlgOpen(msg, okLabel);
    ok.classList.add('danger');
    $('dlgcancel').focus();
    return p.then((v) => { ok.classList.remove('danger'); return v !== null; });
  };
  // askPublish: publishing cannot be fully taken back. Once a peer has
  // read a page, its copy and the network's cached answer can outlive an
  // unpublish or a delete. -> true to publish. "don't ask again" is kept
  // in localStorage, and only a publish sets it: ticking it and aborting
  // must not turn the next click into a silent publish.
  const askPublish = async () => {
    try { if (localStorage.latPubOk === '1') return true; } catch {}
    dlgSel.hidden = true;
    dlgKind.hidden = true;
    dlgIn.hidden = true;
    const row = $('dlgchkrow'), chk = $('dlgchk'), no = $('dlgcancel');
    chk.checked = false;
    row.hidden = false;
    const p = dlgOpen('Once published, deletion is not assured. Anyone who has read '
      + 'this page can keep a copy, and the network may go on serving it after '
      + 'you unpublish or delete it.', 'publish');
    no.textContent = 'abort';
    no.focus();
    const ok = (await p) !== null;
    row.hidden = true;
    no.textContent = 'cancel';
    if (ok && chk.checked) try { localStorage.latPubOk = '1'; } catch {}
    return ok;
  };
  // askChoice: pick one of a list -> the chosen value, or null on cancel.
  // Rendered as real buttons in the app's own style, NEVER a <select>. A
  // select opens an OS-drawn list, which is a browser-native popup, and this
  // UI does not use those anywhere.
  const askChoice = (msg, options, okLabel) => {
    dlgIn.hidden = true;
    dlgSel.hidden = true;
    dlgKind.hidden = true;
    dlgOpts.textContent = '';
    dlgOpts.hidden = false;
    $('dlgok').hidden = true;          // each option is its own commit button
    const p = dlgOpen(msg, okLabel);
    const btns = options.map((o, i) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'dlgopt' + (i === 0 ? ' on' : '');
      b.textContent = o;
      b.dataset.val = o;
      b.onclick = () => dlgClose(o);
      dlgOpts.appendChild(b);
      return b;
    });
    if (btns[0]) btns[0].focus();
    // arrow keys move between options. Enter takes the focused one
    dlgOpts.onkeydown = (e) => {
      const i = btns.indexOf(document.activeElement);
      if (i < 0) return;
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        const n = (i + (e.key === 'ArrowDown' ? 1 : btns.length - 1)) % btns.length;
        for (const b of btns) b.classList.remove('on');
        btns[n].classList.add('on');
        btns[n].focus();
      }
    };
    return p.then((v) => {
      dlgOpts.hidden = true;
      $('dlgok').hidden = false;
      return v;
    });
  };
  customElements.define('lat-dialog', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<!-- labelled by the prompt itself: dlgmsg carries the question, so it is
     the accessible name, like the aria-label on the overlay siblings -->
<div class="dlg" id="dlg" role="dialog" aria-modal="true" aria-labelledby="dlgmsg" hidden>
  <form class="dlgbox" id="dlgform">
    <div id="dlgmsg"></div>
    <div id="dlgopts" class="dlgopts" hidden></div>
    <select id="dlgsel" hidden></select>
    <!-- every prompt that shows this asks for a name of some kind -->
    <input id="dlginput" aria-label="name" autocomplete="off" spellcheck="false">
    <!-- the kind to save as. Only askNameKind shows it. -->
    <select id="dlgkind" class="dlgkind" aria-label="page kind" hidden></select>
    <!-- only askPublish shows it -->
    <label id="dlgchkrow" class="dlgchk" hidden><input type="checkbox" id="dlgchk"> don't ask again</label>
    <div class="dlgbtns">
      <button type="button" id="dlgcancel">cancel</button>
      <button type="submit" id="dlgok">ok</button>
    </div>
  </form>
</div>`;
      dlg = $('dlg'); dlgMsg = $('dlgmsg'); dlgIn = $('dlginput');
      dlgSel = $('dlgsel'); dlgOpts = $('dlgopts'); dlgKind = $('dlgkind');
      $('dlgform').onsubmit = (e) => {
        e.preventDefault();
        dlgClose(!dlgSel.hidden ? dlgSel.value : dlgIn.hidden ? '' : dlgIn.value);
      };
      $('dlgcancel').onclick = () => dlgClose(null);
      dlg.onclick = (e) => { if (e.target === dlg) dlgClose(null); };
      window.addEventListener('keydown', (e) => {
        if (e.key === 'Escape' && !dlg.hidden) dlgClose(null);
      });
    }
  });
