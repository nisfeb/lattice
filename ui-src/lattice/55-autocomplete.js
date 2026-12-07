  // ── wikilink autocomplete ────────────────────────────────────────────────
  // Typing `[[` opens a list of pages from the tree we already hold (no
  // request, no index). Wikilink names are absolute page paths, so a sibling
  // still has to be written in full. Ranking exists to make that cheap.
  const acEl = $('ac'), acMirror = $('acmirror');
  let ac = { open: false, start: -1, items: [], sel: 0 };

  const dirOf = (p) => (p.includes('/') ? p.slice(0, p.lastIndexOf('/')) : '');
  const segOf = (p) => p.slice(p.lastIndexOf('/') + 1);

  // rank: the last segment (or display name) matching beats the path matching,
  // a sibling of the page being edited beats a stranger, shallower and shorter
  // break ties.
  function acRank(q) {
    const here = current ? dirOf(current) : folderCtx || '';
    const ql = q.replace(/^\/+/, '').toLowerCase();
    const dmap = new Map();
    for (const n of nodes) if (n.dname) dmap.set(n.path, n.dname);
    const out = [];
    const seen = new Set();
    const add = (path, isMem, dn) => {
      if (seen.has(path)) return;
      seen.add(path);
      const seg = segOf(path).toLowerCase(), pl = path.toLowerCase();
      const dl = dn ? dn.toLowerCase() : '';
      const dp = !isMem && dmap.size
        ? path.split('/').map((s, i, a) => dmap.get(a.slice(0, i + 1).join('/')) || s).join('/').toLowerCase() : '';
      let sc;
      if (!ql) sc = isMem ? 8 : 10;
      else if (seg === ql || (dl && dl === ql)) sc = 130;
      else if (seg.startsWith(ql) || (dl && dl.startsWith(ql))) sc = 100;
      else if (pl.startsWith(ql) || (dp && dp.startsWith(ql))) sc = 80;
      else if (seg.includes(ql) || (dl && dl.includes(ql))) sc = 55;
      else if (pl.includes(ql) || (dp && dp.includes(ql))) sc = 30;
      else return;
      const d = dirOf(path);
      if (d === here) sc += 40;                      // sibling of what you are editing
      else if (here && d.startsWith(here + '/')) sc += 20;   // below you
      if (isMem === (mode === 'know')) sc += 5;
      sc -= (path.split('/').length - 1) * 2;        // prefer shallower
      sc -= path.length * 0.02;                      // prefer shorter
      out.push({ path, isMem, sc });
    };
    for (const n of nodes) {
      if (!n.page || (mode !== 'know' && n.path === current)) continue;
      add(n.path, false, n.dname || '');
    }
    for (const k of knowKeys) {
      const p = String(k.key || '').replace(/^\/+/, '');
      if (!p || (mode === 'know' && p === current)) continue;
      add(p, true, '');
    }
    return out.sort((a, b) => b.sc - a.sc).slice(0, 8);
  }

  // a typed YYYY-MM-DD the calendar has: that day's journal page, under
  // the older dotted name when the day is kept there (briefKey, 24-tools.js)
  const acDay = (q) => {
    const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(q);
    if (!m) return null;
    const d = new Date(+m[1], m[2] - 1, +m[3]);
    return d.getFullYear() === +m[1] && d.getMonth() === m[2] - 1 && d.getDate() === +m[3]
      ? briefKey(d) : null;
  };

  // caret position, measured through a mirror that shares the textarea's
  // geometry, correct on wrapped lines, where a column calculation is not.
  let acAnchor = null;   // {start, left, top, lh} - raw mirror offsets at ac.start
  const acCtx = document.createElement('canvas').getContext('2d');
  function acMeasureAnchor(pos) {
    const cs = getComputedStyle(src);
    for (const k of ['fontFamily', 'fontSize', 'lineHeight', 'padding', 'letterSpacing',
                     'whiteSpace', 'overflowWrap', 'tabSize'])
      acMirror.style[k] = cs[k];
    acMirror.style.width = src.clientWidth + 'px';
    acMirror.textContent = src.value.slice(0, pos);
    const mark = document.createElement('span');
    mark.textContent = '\u200b';
    acMirror.appendChild(mark);
    const a = { start: pos, left: mark.offsetLeft, top: mark.offsetTop,
                lh: parseFloat(cs.lineHeight || '18') };
    acMirror.textContent = '';
    acCtx.font = cs.fontStyle + ' ' + cs.fontWeight + ' ' + cs.fontSize + ' ' + cs.fontFamily;
    return a;
  }
  // the full-prefix mirror layout is expensive on large documents, so it runs
  // once per [[ site. While the dropdown stays open only the short query after
  // the anchor changes, and its width comes from measureText, not a relayout.
  function caretXY() {
    if (!acAnchor || acAnchor.start !== ac.start) acAnchor = acMeasureAnchor(ac.start);
    const q = src.value.slice(ac.start, src.selectionStart);
    const x = acAnchor.left + acCtx.measureText(q).width - src.scrollLeft;
    const y = acAnchor.top - src.scrollTop + acAnchor.lh;
    return [x, y];
  }

  const acClose = () => { ac.open = false; acEl.hidden = true; acAnchor = null; };

  function acRender() {
    acEl.textContent = '';
    const hint = document.createElement('div');
    hint.className = 'hint';
    hint.textContent = 'Tab to complete \u00b7 \u2191\u2193 to choose \u00b7 Esc to dismiss';
    acEl.appendChild(hint);
    ac.items.forEach((item, i) => {
      const path = typeof item === 'string' ? item : item.path;
      const isMem = typeof item === 'object' && !!item.isMem;
      const row = document.createElement('div');
      row.className = 'row' + (i === ac.sel ? ' on' : '');
      const nm = document.createElement('span');
      const dp = isMem ? path : displayPath(path);
      nm.className = 'nm'; nm.textContent = isMem ? segOf(path) : displayLeaf(path);
      const dir = document.createElement('span');
      dir.className = 'dir'; dir.textContent = (isMem ? 'memory · ' : '') + (dirOf(dp) || '/');
      if (!isMem && dp !== path) row.title = path;
      row.append(nm, dir);
      if (path === ac.ghost) {
        const nw = document.createElement('span');
        nw.className = 'new muted'; nw.textContent = 'not written yet';
        row.append(nw);
      }
      row.onmousedown = (e) => { e.preventDefault(); acAccept(i); };
      acEl.appendChild(row);
    });
    const [x, y] = caretXY();
    acEl.hidden = false;
    // keep it inside the editor pane
    const w = src.clientWidth, h = src.clientHeight;
    acEl.style.left = Math.max(4, Math.min(x, w - acEl.offsetWidth - 8)) + 'px';
    acEl.style.top = (y + acEl.offsetHeight > h ? Math.max(4, y - acEl.offsetHeight - 20) : y) + 'px';
  }

  // open only inside an UNCLOSED [[ on the caret's own line
  function acScan() {
    if (src.readOnly || (mode !== 'know' && isRich(pkind.value))) return acClose();
    const upto = src.value.slice(0, src.selectionStart);
    const line = upto.slice(upto.lastIndexOf('\n') + 1);
    const i = line.lastIndexOf('[[');
    if (i < 0) return acClose();
    const q = line.slice(i + 2);
    if (q.includes(']') || q.includes('[') || q.includes('|')) return acClose();
    let items = acRank(q);
    // a whole date lists its journal day first, written or not
    const day = acDay(q);
    if (day && (mode === 'know' || day !== current))
      items = [{ path: day, isMem: false }, ...items.filter((x) => x.path !== day)].slice(0, 8);
    if (!items.length) return acClose();
    ac = { open: true, start: src.selectionStart - q.length, items, sel: 0,
      ghost: day && nodes.length && !hasPage(day) ? day : null };
    acRender();
  }

  function acAccept(i) {
    if (!ac.open) return;
    const item = ac.items[i === undefined ? ac.sel : i];
    const path = typeof item === 'string' ? item : item && item.path;
    if (!path) return;
    // through applyEdit, never src.value assignment: the latter wipes the
    // textarea's entire undo stack (45-templates documents this exact sin)
    const to = src.selectionStart +
      (src.value.slice(src.selectionStart).startsWith(']]') ? 2 : 0);
    const caret = ac.start + path.length + 2;
    applyEdit({ from: ac.start, to, text: path + ']]', caret });
    acClose();
  }

  src.addEventListener('input', acScan);
  src.addEventListener('click', acClose);
  src.addEventListener('blur', acClose);
