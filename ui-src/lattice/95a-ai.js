  // ── floating AI chat sidebar: ui-app/ai.js, loaded on first open ────────
  // var bindings avoid TDZ if paintPath fires aiContextChanged during early boot.
  var aiLoad = null, aiCtrl = null, aiMountP = null, aiTimer = 0;

  const aiFab = document.createElement('button');
  aiFab.type = 'button';
  aiFab.id = 'aichat-fab';
  aiFab.className = 'aichat-fab';
  aiFab.dataset.action = 'aichat';
  aiFab.setAttribute('aria-controls', 'aichat-panel');
  aiFab.setAttribute('aria-expanded', 'false');
  aiFab.title = 'AI chat (Ctrl+Shift+A)';
  aiFab.setAttribute('aria-label', 'AI chat (Ctrl+Shift+A)');
  aiFab.innerHTML = ico('ai') + '<span class="aichat-fab-lbl">AI</span>';
  document.body.append(aiFab);

  function aiReady() {
    if (window.LatAi) return Promise.resolve(window.LatAi);
    return aiLoad || (aiLoad = new Promise((ok, no) => {
      const s = document.createElement('script');
      const fail = () => { aiLoad = null; s.remove(); no(); };
      s.src = '/apps/lattice/app/ai.js?h=' + AI_H;
      s.onload = () => (window.LatAi ? ok(window.LatAi) : fail());
      s.onerror = fail;
      document.head.append(s);
    }));
  }

  function aiDocContext(opts) {
    const tabId = activeTab && activeTab.id ? String(activeTab.id) : '';
    if (!docFront())
      return { hasDoc: false, mode: 'tool', tabId, path: '', title: activeTab ? TAB_KINDS[activeTab.kind].label(activeTab) : '', kind: '', content: '', rawContent: '', editable: false, editableReason: 'Switch to a document tab to apply edits' };
    if (curFolder !== null)
      return { hasDoc: false, mode: 'folder', tabId, path: curFolder, title: displayPath(curFolder), kind: 'folder', content: '', rawContent: '', editable: false, editableReason: 'Open a document rather than a folder to apply edits' };
    if (grubLoading)
      return { hasDoc: false, mode: 'grub', tabId, path: grubPath || '', title: grubPath || '', kind: '', content: '', rawContent: '', editable: false, editableReason: 'Document is still loading' };
    const kind = curKind || pkind.value || 'md';
    const rich = richHere();
    const visualRich = !!rich && !writerSourceOn() && (rich === 'fodt' || rich === 'fods');
    if (opts && opts.sync && wrLive()) { try { writerSync(); } catch {} }
    const raw = src ? src.value : '';
    let content = raw;
    if (visualRich) {
      const lib = richLib(rich);
      if (lib && lib.extract && typeof lib.extract.text === 'function') {
        try { content = lib.extract.text(raw) || ''; } catch { content = ''; }
      } else {
        content = raw.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
      }
    }
    const isKnow = mode === 'know', isGrub = !!grubPath;
    const path = isGrub ? grubPath : (current || (pname.value || '').trim() || '');
    const title = isGrub ? grubLabel(grubPath, grubShip)
      : isKnow ? (path || 'Untitled memory')
      : (path ? displayLeaf(path) : ('Untitled ' + docType(kind).name.split(' / ')[0]));
    let editable = true, editableReason = '';
    if (viewingRev !== null) { editable = false; editableReason = 'Viewing a historical revision (read-only)'; }
    else if (src && src.readOnly) { editable = false; editableReason = grubShip ? 'Shared document is read-only' : 'Document is read-only'; }
    else if (visualRich) { editable = false; editableReason = 'Visual ' + RICH[rich].ed + ' documents cannot be overwritten directly. Copy the edit or switch to XML source.'; }
    else if (rich === 'geojson' && current === 'orrery/map' && keptKnown.get(current) !== false) { editable = false; editableReason = 'Orrery-managed map is read-only'; }
    let selection = null;
    if (editable && !visualRich && src && typeof src.selectionStart === 'number' && typeof src.selectionEnd === 'number') {
      const a = Math.min(src.selectionStart, src.selectionEnd), b = Math.max(src.selectionStart, src.selectionEnd);
      if (b > a) selection = { start: a, end: b, text: raw.slice(a, b) };
    }
    // sensKnown holds the page's OWN mark. Off there still leaves the folders
    // above, so only a page marked itself is settled without asking. A new
    // page has no mark yet, but the folder its name puts it in may.
    const sensUnknown = !isGrub && !isKnow && !!path && sensKnown.get(current) !== true;
    const sensitive = !!(current && sensKnown.get(current) === true)
      || (isKnow && typeof knowFront === 'function' && knowFront(raw).meta.some(([k, v]) => k === 'sensitive' && /^(true|yes|1)$/i.test(v)));
    return {
      hasDoc: true, mode: isGrub ? 'grub' : isKnow ? 'know' : 'page', tabId,
      path, title, kind, kindLabel: docTypeLabel(kind), content, rawContent: raw,
      selection, editable, editableReason, isRich: visualRich, sensitive,
      sensitiveUnknown: sensUnknown,
      revision: isRev(curRev) ? curRev : null, ship: grubShip || null,
    };
  }

  // Is this page sensitive, by its own mark or a folder's above it? Asked
  // before each send, and anything but a plain no counts as yes. The answer
  // stays out of sensKnown, which the share panel's checkbox reads.
  async function aiCheckSensitive(path) {
    if (!path) return false;
    if (sensKnown.get(path) === true) return true;
    // the name a new page would be saved under, not the one typed
    const rn = realName(path);
    if (!rn) return true;
    try {
      const r = await fetch(api + '/page-sensitive?name=' + encodeURIComponent(rn.name));
      if (!r.ok) return true;
      const d = await r.json();
      return !d || d.any !== false;
    } catch {
      return true;
    }
  }

  function aiApplyEdit(proposedText, opts = {}) {
    const ctx = aiDocContext({ sync: true });
    if (!ctx.hasDoc || !ctx.editable) return { ok: false, error: ctx.editableReason || 'Document is read-only' };
    const util = window.LatAi && window.LatAi._util;
    if (!util || typeof util.applyTextEdit !== 'function') return { ok: false, error: 'AI editor helper unavailable' };
    const sel = opts.selection || (src ? { start: src.selectionStart || 0, end: src.selectionEnd || 0 } : null);
    const out = util.applyTextEdit(src.value, proposedText, opts.mode || 'replace', sel);
    if (out.text === src.value) return { ok: true, text: out.text };
    let fired = false;
    const onIn = () => { fired = true; };
    src.addEventListener('input', onIn, { once: true });
    const applied = srcExec(() => {
      src.setSelectionRange(0, src.value.length);
      return document.execCommand(out.text ? 'insertText' : 'delete', false, out.text);
    });
    src.removeEventListener('input', onIn);
    if (!applied || src.value !== out.text) { src.value = out.text; edited(); }
    else if (!fired) edited();
    try { src.setSelectionRange(out.selStart, out.selEnd); } catch {}
    if (activeTab && activeTab.read) showPreview();
    st(grubPath ? 'applied AI edit, Ctrl+S to save' : 'applied AI edit');
    return { ok: true, text: src.value };
  }

  function aiContextChanged() {
    if (!aiCtrl) return;
    clearTimeout(aiTimer);
    aiTimer = setTimeout(() => { if (aiCtrl) aiCtrl.notifyContext(); }, 80);
  }

  function aiEnsureMounted() {
    if (aiCtrl) return Promise.resolve(aiCtrl);
    if (!aiMountP) {
      aiFab.disabled = true;
      aiMountP = aiReady().then((lib) => {
        if (!aiCtrl) {
          aiCtrl = lib.mount({
            getContext: aiDocContext, applyEdit: aiApplyEdit, askConfirm, st,
            checkSensitive: aiCheckSensitive,
            onOpenChange: (open) => {
              aiFab.classList.toggle('is-open', !!open);
              aiFab.setAttribute('aria-expanded', open ? 'true' : 'false');
            },
            focusTrigger: () => { if (aiFab.isConnected) aiFab.focus(); },
          });
        }
        return aiCtrl;
      }).catch((err) => {
        aiMountP = null;
        throw err;
      }).finally(() => {
        aiFab.disabled = false;
      });
    }
    return aiMountP;
  }

  async function aiToggle(force) {
    let ctrl;
    try { ctrl = await aiEnsureMounted(); }
    catch { st('ai.js did not load', false); return; }
    if (force === true) ctrl.open();
    else if (force === false) ctrl.close();
    else ctrl.toggle();
  }

  aiFab.onclick = () => aiToggle();
  action({ id: 'aichat', name: 'Toggle AI chat', home: 'Floating button', keys: 'Ctrl+Shift+A', run: () => aiToggle() });
  src.addEventListener('input', aiContextChanged);
  document.addEventListener('selectionchange', () => { if (document.activeElement === src) aiContextChanged(); });
  window.addEventListener('keydown', (e) => {
    if (e && (e.ctrlKey || e.metaKey) && e.shiftKey && !e.altKey && typeof e.key === 'string' && e.key.toLowerCase() === 'a') {
      e.preventDefault(); e.stopPropagation(); aiToggle();
    }
  }, true);
  window.latAi = { toggle: aiToggle, getContext: aiDocContext };
