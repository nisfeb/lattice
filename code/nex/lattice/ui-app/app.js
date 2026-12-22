/* BUILT FILE — do not edit. Source: ui-src/lattice/, build: scripts/build-ui.mjs */
(function () {
'use strict';
// the served writer.js's hash (build-ui.mjs, 26-writer.js)
const WRITER_H = '0v3.3adb0.jqs4e.g173t.rh8gq.ohvaj';
// and sheet.js's, the spreadsheet editor (26-writer.js)
const SHEET_H = '0v2.0tcad.o0071.vhf6k.1ndb0.qmdrm';
// and map.js's, the map view (26-writer.js)
const MAP_H = '0v2.qvi4q.9l1pi.jq76v.0pi55.tqmdd';
// and scad.js's, the 3D pane of scad pages (26-scad.js)
const SCAD_H = '0v2.jvmp9.sc5oq.dmbr0.9kj45.4b8p0';
// and pdf.js's (78-pdf.js)
const PDF_H = '0vsfmrl.oc0ab.tuss5.vl8kv.smcmm';
// and skills.js's (95s-skills.js)
const SKILLS_H = '0v1.odpvm.jimpq.7kd3f.gus5t.agtuh';
// and ai.js's (95a-ai.js)
const AI_H = '0v3.9idqs.dngt6.77hfp.pvjbp.6rta2';

// ── src/00-framed.js ──────────────────────────────────────────────────────
  if (window.top !== window) {
    let sent = false;
    let fe = null;
    try { fe = window.frameElement; } catch {}
    if (fe && fe.dataset.latEd === location.href) sent = true;
    else {
      try { sent = !!(window.top.latFrameEditor && window.top.latFrameEditor(location.href, window)); } catch {}
      if (sent && fe) fe.dataset.latEd = location.href;
    }
    const p = document.createElement('p');
    p.style.cssText = 'font:15px system-ui,sans-serif;margin:2rem;color:var(--text,inherit)';
    p.textContent = sent ? 'Opened in the editor. ' : 'The editor runs in a window of its own. ';
    const a = document.createElement('a');
    if (sent) {
      a.href = '#';
      a.textContent = 'Back';
      a.onclick = (e) => { e.preventDefault(); history.back(); };
    } else {
      a.href = location.href;
      a.target = '_blank';
      a.rel = 'noopener';
      a.textContent = 'Open the editor';
    }
    p.append(a);
    document.title = 'Lattice';
    document.body.replaceChildren(p);
    return;
  }

// ── src/05-prefs.js ───────────────────────────────────────────────────────
  const FONTS = {
    mono: 'ui-monospace, Menlo, Consolas, monospace',
    system: 'system-ui, sans-serif',
    serif: 'Georgia, "Times New Roman", serif',
    humanist: '"Iosevka", "JetBrains Mono", "Fira Code", ui-monospace, monospace',
  };
  function applyPrefs() {
    const r = document.documentElement.style;
    let f = null, s = null;
    try { f = localStorage.latFont; s = localStorage.latFontSize; } catch {}
    if (f && FONTS[f]) r.setProperty('--ed-font', FONTS[f]);
    else r.removeProperty('--ed-font');
    const n = parseInt(s, 10);
    if (n >= 9 && n <= 32) r.setProperty('--ed-size', n + 'px');
    else r.removeProperty('--ed-size');
  }
  applyPrefs();
  window.addEventListener('storage', (e) => {
    if (!e.key || e.key === 'latFont' || e.key === 'latFontSize') applyPrefs();
  });

// ── src/08-offline.js ─────────────────────────────────────────────────────
  let degraded = false;      // a save failed like the ship was unreachable
  const winId = Math.random().toString(36).slice(2, 10);
  let offSeqN = 0;
  const offSeq = () => ++offSeqN;
  const qStamp = () => { const n = offSeq(); return { id: winId + '-' + n, win: winId, seq: n }; };
  const SAVE_MAX = 25 * 1024 * 1024;
  const bodyBytes = (b) => {
    const t = String(b || '');
    return t.length * 3 < SAVE_MAX ? t.length : new TextEncoder().encode(t).length;
  };
  const tooBig = (b) => bodyBytes(b) > SAVE_MAX;
  const TOO_BIG = 'NOT saved: this page is over the 25 MB one save can send. Split it into '
    + 'smaller pages, or copy the text somewhere safe.';
  let offCount = 0;          // queued page edits, drives the status text
  let offbadge = null;       // assigned by <lat-statusbar> (13-frame.js)
  let jobWait = false;
  const JOB_NOTE = 'a folder job is running, your save will land when it finishes';
  const NOT_SAVED = 'NOT SAVED — this device cannot store offline edits. Copy your text '
    + 'somewhere safe before closing this page.';
  const renderOffline = () => {
    if (!offbadge) return;
    const q = offCount ? offCount + ' queued' : '';
    if (!degraded && !offCount) { offbadge.hidden = true; return; }
    offbadge.hidden = false;
    offbadge.textContent = degraded ? (q ? 'offline \u00b7 ' + q : 'offline')
      : jobWait ? (q ? 'folder job \u00b7 ' + q : 'folder job') : q;
    offbadge.title = degraded
      ? 'the ship is not answering. Edits are saved on this device and sent when it returns.'
      : jobWait ? JOB_NOTE : 'edits saved on this device, syncing now.';
    offbadge.classList.toggle('syncing', !degraded);
  };
  let offDb = null;
  const offOpen = () => new Promise((res) => {
    if (offDb) return res(offDb);
    let rq = null;
    try { rq = indexedDB.open('lattice-offline', 3); } catch { return res(null); }
    rq.onupgradeneeded = () => {
      const d = rq.result;
      if (!d.objectStoreNames.contains('saves'))
        d.createObjectStore('saves', { keyPath: 'name' });
      if (!d.objectStoreNames.contains('ops'))
        d.createObjectStore('ops', { autoIncrement: true });
      if (!d.objectStoreNames.contains('kv'))
        d.createObjectStore('kv', { keyPath: 'k' });
    };
    rq.onsuccess = () => { offDb = rq.result; res(offDb); };
    rq.onerror = () => res(null);   // no idb: the queue is off, saves fail loudly as before
  });
  const offReq = (rq) => new Promise((res) => {
    if (!rq) return res(null);
    rq.onsuccess = () => res(rq.result);
    rq.onerror = () => res(null);
  });
  const idbStore = async (name, mode) => {
    const d = await offOpen();
    try { return d && d.transaction(name, mode).objectStore(name); } catch { return null; }
  };
  const idbGet = async (name) => {
    const s = await idbStore('saves', 'readonly'); return s ? offReq(s.get(name)) : null;
  };
  const idbAll = async () => {
    const s = await idbStore('saves', 'readonly'); return (s && await offReq(s.getAll())) || [];
  };
  const idbCount = async (name) => {
    const s = await idbStore(name, 'readonly'); return (s && await offReq(s.count())) || 0;
  };
  const idbOpAll = async () => {
    const s = await idbStore('ops', 'readonly');
    if (!s) return [];
    const vp = offReq(s.getAll());
    const kp = offReq(s.getAllKeys());
    const vals = (await vp) || [];
    const keys = (await kp) || [];
    return vals.map((v, i) => ({ ...v, _k: keys[i] }));
  };
  const idbOpPut = async (rec) => {
    const s = await idbStore('ops', 'readwrite'); if (s) await offReq(s.add(rec));
    await offRecount();
  };
  const idbOpDel = async (k) => {
    const s = await idbStore('ops', 'readwrite'); if (s) await offReq(s.delete(k));
    await offRecount();
  };
  const qrust = () => (window.__TAURI__ && window.__TAURI__.core) || null;
  const qcall = async (cmd, args) => {
    const d = qrust();
    if (!d) return null;
    return d.invoke(cmd, args || {});
  };

  const qClaim = new Map();
  const qSee = (q) => {
    if (q && q.name && !q.op && q.kind !== 'know' && !q.isNew && isRev(qBase(q))) qClaim.set(q.name, qBase(q));
    return q;
  };
  const offGet = async (name) => {
    if (!qrust()) return qSee(await idbGet(name));
    try { return qSee((await qcall('queue_get', { name })) || null); } catch { return null; }
  };
  const offAll = async () => {
    if (!qrust()) return (await idbAll()).map(qSee);
    try { return ((await qcall('queue_list')) || []).map(qSee); } catch { return []; }
  };
  const offPut = async (rec) => {
    let ok = false;
    if (!qrust()) ok = await idbPut(rec);
    else { try { await qcall('queue_put', { rec }); ok = true; } catch { ok = false; } }
    await offRecount();
    return ok;
  };
  const offDel = async (name) => {
    qClaim.delete(name);
    if (!qrust()) await idbDel(name);
    else { try { await qcall('queue_del', { name }); } catch {} }
    bustPages(name);
    await offRecount();
  };
  const sameRec = (a, b) => (a.id || b.id ? a.id === b.id : a.queuedAt === b.queuedAt && a.body === b.body);
  let offKept = false;
  const offDone = async (q) => {
    if (!qrust()) await idbDelSent(q);
    else {
      try { await qcall('queue_del', { name: q.name, sent: { queuedAt: q.queuedAt, body: q.body } }); }
      catch {}
    }
    let v = null;
    try { v = await offGet(q.name); } catch {}
    const kept = !!v && !sameRec(v, q);
    if (!v) qClaim.delete(q.name);
    if (kept && v.isNew) await offPut({ ...v, isNew: false, baseRev: null, bv: 1 });
    if (kept) offKept = true;
    bustPages(q.name);
    await offRecount();
  };
  const opAll = async () => {
    if (!qrust()) return idbOpAll();
    try { return (await qcall('queue_ops')) || []; } catch { return []; }
  };
  const opPut = async (rec) => {
    if (!qrust()) return idbOpPut(rec);
    try { await qcall('queue_op_put', { rec }); } catch {}
    await offRecount();
  };
  const opDel = async (k) => {
    if (!qrust()) return idbOpDel(k);
    try { await qcall('queue_op_del', { seq: k }); } catch {}
    await offRecount();
  };

  async function adoptIdbQueue() {
    if (!qrust()) return;
    let mine = [];
    try { mine = await idbAll(); } catch { mine = []; }
    for (const rec of mine) {
      try { await qcall('queue_put', { rec }); await idbDel(rec.name); } catch {}
    }
    let ops = [];
    try { ops = await idbOpAll(); } catch { ops = []; }
    for (const o of ops) {
      const rec = { ...o };
      delete rec._k;
      try { await qcall('queue_op_put', { rec }); await idbOpDel(o._k); } catch {}
    }
    const n = mine.length + ops.length;
    if (n) st('recovered ' + n + ' offline change(s) from this device');
    await offRecount();
  }

  const offRecount = async () => {
    offCount = qrust()
      ? (await offAll()).length + (await opAll()).length
      : (await idbCount('saves')) + (await idbCount('ops'));
    renderOffline();
  };
  const offOk = (rq) => new Promise((res) => {
    if (!rq) return res(false);
    rq.onsuccess = () => res(true);
    rq.onerror = () => res(false);
  });
  const idbPut = async (rec) => {
    const s = await idbStore('saves', 'readwrite');
    let ok = false;
    if (s) { try { ok = await offOk(s.put(rec)); } catch { ok = false; } }
    return ok;
  };
  const idbDel = async (name) => {
    const s = await idbStore('saves', 'readwrite'); if (s) await offReq(s.delete(name));
  };
  const idbDelSent = async (q) => {
    const s = await idbStore('saves', 'readwrite');
    if (!s) return;
    return new Promise((res) => {
      const g = s.get(q.name);
      g.onsuccess = () => {
        const v = g.result;
        if (!v || !sameRec(v, q)) return res();
        const d = s.delete(q.name);
        d.onsuccess = d.onerror = () => res();
      };
      g.onerror = () => res();
    });
  };
  offRecount();
  const kvGet = async (k) => {
    const st = await idbStore('kv', 'readonly');
    const r = st && await offReq(st.get(k));
    return r ? r.v : null;
  };
  const kvPut = async (k, v) => {
    const st = await idbStore('kv', 'readwrite');
    if (st) await offReq(st.put({ k, v }));
  };

  const tfetch = (url, opts = {}, ms = 30000) => {
    const ac = new AbortController();
    const t = setTimeout(() => ac.abort(), ms);
    return fetch(url, { ...opts, signal: ac.signal }).finally(() => clearTimeout(t));
  };
  const shipGone = (r) => !r || r.status === 502 || r.status === 504;
  const REPLAY_DROP = [400, 404, 409, 410, 413, 422];
  const replayDrop = (r) => !!r && REPLAY_DROP.includes(r.status);

  const treeJob = async () => {
    try {
      const r = await tfetch(api + '/tree-job', {}, 5000);
      if (r && r.ok) return (await r.json()).job || null;
    } catch {}
    return null;
  };
  let jobTimer = null;
  function waitJob() {
    jobWait = true;
    renderOffline();
    if (jobTimer) return;
    jobTimer = setInterval(async () => {
      if (await treeJob()) return;
      clearInterval(jobTimer); jobTimer = null;
      jobWait = false;
      renderOffline();
      replayQueue(true);
    }, 5000);
  }
  function saveStalled() {
    if (jobWait) return true;
    const was = degraded;
    setDegraded(true);
    if (!was) {
      treeJob().then((job) => {
        if (!job || !degraded) return;
        setDegraded(false);
        waitJob();
        st(JOB_NOTE);
        if (cerr && cerr.textContent === 'saved offline') cerr.textContent = 'saves after the folder job';
      });
    }
    return false;
  }
  setTimeout(async () => {
    let d = null;
    try {
      const r = await tfetch(api + '/tree-job', {}, 10000);
      if (r && r.ok) d = (await r.json()).dropped;
    } catch {}
    if (!d || !d.at) return;
    try {
      if (localStorage.latJobDropped === String(d.at)) return;
      localStorage.latJobDropped = String(d.at);
    } catch {}
    st('a folder ' + d.job + ' of ' + (d.path || 'your pages') + ' stopped part way and was '
      + 'dropped: some of its pages may still be published. Run it again.', false);
  }, 15000);
  async function dropQueued(name, seq) {
    let q = null;
    try { q = await offGet(name); } catch {}
    if (q && !q.isNew && q.win === winId && q.seq < seq) await offDone(q);
  }

  let probeTimer = null;
  function setDegraded(on) {
    if (degraded === on) return;
    degraded = on;
    renderOffline();
    if (on) st('ship unreachable — edits are queued locally', false);
    if (on && !probeTimer) {
      probeTimer = setInterval(async () => {
        let r = null;
        try { r = await tfetch(api + '/legacy-status', {}, 5000); } catch {}
        if (r && r.ok) {
          clearInterval(probeTimer); probeTimer = null;
          degraded = false;
          renderOffline();   // ship is back; the badge now reports the drain
          replayQueue();
        }
      }, 20000);
    }
    if (!on && probeTimer) { clearInterval(probeTimer); probeTimer = null; }
  }

  const qBase = (q) => (isRev(q.baseRev) && (q.bv || q.baseRev) ? q.baseRev : null);
  async function queueEdit(name, kind, body, isNew, rn, rev, drawn, stash) {
    let prev = null;
    try { prev = await offGet(name); } catch {}
    const create = !!isNew || !!(prev && prev.isNew);
    const none = jobWait || (replaying && !!prev);
    const from = isRev(rev) ? baseFor(name, rev)
      : prev && !prev.isNew && isRev(qBase(prev)) ? qBase(prev) : baseFor(name, paintRev.get(name));
    const base = none || !isRev(from) ? null : from;
    const queued = await offPut({ name, kind, body, baseRev: base, bv: 1,
      ...(base === null && !none && !create && !(prev && !prev.isNew && !prev.blind) && { blind: 1 }),
      ...(stash && (!prev || prev.stash) && { stash: 1 }),
      isNew: create, queuedAt: Date.now(), ...qStamp(),
      drawn: !!drawn || !!(prev && prev.drawn),
      dname: (rn && rn.dname) || (prev && prev.dname) || '',
      dnames: (rn && rn.dnames) || (prev && prev.dnames) || '' });
    if (queued) { if (isRev(base)) qClaim.set(name, base); else qClaim.delete(name); }
    return { queued, base };
  }
  let stashed = false;
  const ownStashed = new Map();
  const ownStash = (q) => !!q.stash && q.win === winId;
  async function stashSave(name, kind, body, rev) {
    if (tooBig(body)) return;
    stashed = true;
    ownStashed.set(name, body);
    const { queued, base } = await queueEdit(name, kind, body, false, null, rev, false, true);
    if (queued) snapPage(name, { body, kind, rev: base });
  }
  async function unstash() {
    if (!stashed) return;
    stashed = false;
    for (const q of await offAll()) if (ownStash(q)) await offDone(q);
  }
  async function enqueueSave(name, kind, body, isNew, rn, rev = curRev, drawn = false) {
    if (tooBig(body)) { st(TOO_BIG, false); return false; }
    const { queued, base } = await queueEdit(name, kind, body, isNew, rn, rev, drawn, false);
    const job = saveStalled();
    if (!queued) {
      st(NOT_SAVED, false);
      return false;
    }
    pageCache.delete(name);
    const nd = nodes.find((n) => n.page && n.path === name);
    if (nd) { nd.body = body; nd.kind = kind; persistTree(); }
    snapPage(name, { body, kind, rev: base });
    st(job ? JOB_NOTE : 'saved offline — ' + offCount + ' waiting to sync');
    return job ? 'job' : true;
  }
  const under = (name, p) => name === p || name.startsWith(p + '/');
  function rwRoot(hay, from, to) {
    let out = '', bef = null;
    for (;;) {
      const i = hay.indexOf(from);
      if (i < 0) return out + hay;
      const pre = hay.slice(0, i), aft = hay.slice(i + from.length);
      const bnd = !aft || aft[0] <= ' ' || '/)([]",'.includes(aft[0]);
      const pc = pre ? pre[pre.length - 1] : bef;
      const seg = pre + (bnd && (pc === null || pc <= ' ' || '([",'.includes(pc)) ? to : from);
      out += seg;
      if (seg) bef = seg[seg.length - 1];
      hay = aft;
    }
  }
  function rwWiki(hay, from, to) {
    const ndl = '[[' + from;
    let out = '';
    for (;;) {
      const i = hay.indexOf(ndl);
      if (i < 0) return out + hay;
      const nx = hay[i + ndl.length];
      out += hay.slice(0, i) + (nx === undefined || ']/|'.includes(nx) ? '[[' + to : ndl);
      hay = hay.slice(i + ndl.length);
    }
  }
  const PROSE = new Set(['md', 'gmi', 'html', 'text', 'js', 'css', 'tex', 'fodt', 'fods', 'geojson', 'scad']);
  const moveBody = (b, from, to, kind) => (from
    ? rwWiki(PROSE.has(kind) ? b : rwRoot(b, '/' + from, '/' + to), from, to) : b);
  async function enqueueOp(rec) {
    const stamp = qStamp();
    if (rec.op !== 'mkdir') {
      for (const q of await offAll()) {
        if (q.kind === 'know') continue;
        if (rec.op === 'del' && (rec.tree ? under(q.name, rec.name) : q.name === rec.name)) await offDel(q.name);
        if (rec.op === 'move' && under(q.name, rec.from)) {
          await offDel(q.name);
          await offPut({ ...q, name: rec.to + q.name.slice(rec.from.length), baseRev: null, bv: 1,
            body: moveBody(q.body || '', rec.from, rec.to, q.kind), via: stamp.id, from: q.name, drawn: false });
        }
      }
      for (const k of [...pageCache.keys()])
        if (rec.op === 'del' && !rec.tree ? k === rec.name : under(k, rec.op === 'del' ? rec.name : rec.from)) pageCache.delete(k);
      try {
        const p = JSON.parse(localStorage.appPage || 'null');
        if (p && p.name && (rec.op === 'del' && !rec.tree ? p.name === rec.name : under(p.name, rec.op === 'del' ? rec.name : rec.from)))
          localStorage.removeItem('appPage');
      } catch {}
    }
    await opPut({ ...rec, queuedAt: Date.now(), ...stamp });
    setDegraded(true);
    st(({ del: 'deleted', mkdir: 'folder created' }[rec.op] || 'moved')
      + ' offline — ' + offCount + ' waiting to sync');
  }

  async function enqueueKnow(key, body) {
    const queued = await offPut({ name: 'know:' + key, kind: 'know', body, queuedAt: Date.now(), ...qStamp() });
    const job = saveStalled();
    if (!queued) {
      st(NOT_SAVED, false);
      return false;
    }
    knowGen++;
    const k = knowEntry(key);
    if (k) k.bytes = body.length;
    else knowKeys.push({ key, tags: [], updated: '', bytes: body.length });
    renderKnowChips();
    renderKnowTree();
    st(job ? JOB_NOTE : 'saved offline — ' + offCount + ' waiting to sync');
    return job ? 'job' : true;
  }

  let replaying = false;
  async function replayQueue(proven) {
    if (replaying || jobWait) return;
    replaying = true;
    srcFlight.clear();    // replayed writes: no open read from before is shared
    sensForget();         // and a replayed move or delete culls flags
    offKept = false;
    const drain = () => drainQueue(proven);
    try {
      if (navigator.locks) await navigator.locks.request('lat-drain', { ifAvailable: true }, (l) => (l ? drain() : null));
      else await drain();
    } finally { replaying = false; }
    if (offKept && !degraded) setTimeout(() => replayQueue(true), 0);
  }


  const cfEnc = (n) => n.replace(/~/g, '~~').replace(/-/g, '~d').replace(/\//g, '-');
  const keptName = (tag, name) => {
    const d = new Date(), p = (n) => String(n).padStart(2, '0');
    return 'conflicts/' + tag + '-' + cfEnc(name) + '-' + d.getFullYear() + p(d.getMonth() + 1)
      + p(d.getDate()) + '-' + p(d.getHours()) + p(d.getMinutes()) + p(d.getSeconds());
  };
  const keepAside = async (q, base) => {
    for (let i = 1; i < 30; i++) {
      const alt = base + (i > 1 ? '-' + i : '');
      let r = null;
      try {
        r = await tfetch(api + '/page-save?name=' + encodeURIComponent(alt) + '&type='
          + (q.kind === 'know' ? 'md' : q.kind) + '&new=1', { method: 'POST', body: q.body || '\n' }, 20000);
      } catch {}
      if (r && r.ok) return alt;
      if (shipGone(r)) return false;
      if (r.status !== 409) return null;
    }
    return null;
  };
  const RECOVER = 'recover:';
  const recoverPut = async (q, why) => {
    const s = await idbStore('kv', 'readwrite');
    if (!s) return false;
    try {
      return await offOk(s.put({ k: RECOVER + (q.id || q.name + '@' + q.queuedAt),
        v: { name: q.name, kind: q.kind, body: q.body || '', why, at: Date.now() } }));
    } catch { return false; }
  };
  const recoverAll = async () => {
    const s = await idbStore('kv', 'readonly');
    const all = (s && await offReq(s.getAll())) || [];
    return all.filter((r) => typeof r.k === 'string' && r.k.startsWith(RECOVER));
  };
  async function keepSafe(q, why, tag, conflicts) {
    if (why !== 413 && !tooBig(q.body)) {
      const alt = await keepAside(q, keptName('offline-' + tag, q.name));
      if (alt === false) return false;
      if (alt) {
        conflicts.push(alt);
        st('offline ' + tag + ' refused (' + why + '): ' + q.name + ', your version is kept at ' + alt, false);
        return true;
      }
    }
    if (!await recoverPut(q, why)) return false;
    st('offline ' + tag + ' of ' + q.name + ' could not be sent (' + (why === 413 ? 'too large' : why)
      + '). It is kept on this device, in the bar above the editor', false);
    stuckRender();
    return true;
  }
  const stuckTries = new Map();     // record id -> 5xx answers this session
  const stuckRec = new Map();       // record id -> the record, once stuck
  const recId = (q) => (q.op && q._k !== undefined ? 'op' + q._k : q.id || q.name + '@' + q.queuedAt);
  const isStuck = (q) => stuckRec.has(recId(q));
  function failTry(q) {
    const k = recId(q), n = (stuckTries.get(k) || 0) + 1;
    stuckTries.set(k, n);
    if (n < 3) return false;
    stuckRec.set(k, q);
    stuckRender();
    return true;
  }
  const stuckBar = document.createElement('div');
  stuckBar.className = 'lnkcf';
  stuckBar.id = 'qstuck';
  stuckBar.hidden = true;
  stuckBar.setAttribute('role', 'alert');
  const stuckRow = (text, btns) => {
    const row = document.createElement('div');
    row.textContent = text;
    for (const [label, fn] of btns) {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = label;
      b.onclick = fn;
      row.append(' ', b);
    }
    stuckBar.append(row);
  };
  async function stuckRender() {
    const d = $('docarea');
    if (d && !stuckBar.isConnected) d.before(stuckBar);
    const recs = await recoverAll();
    stuckBar.textContent = '';
    for (const [k, q] of stuckRec) {
      stuckRow('stuck in the queue: ' + (q.op ? q.op + ' ' + (q.name || q.from) : 'save of ' + q.name), [
        ['Retry', () => { stuckRec.delete(k); stuckTries.delete(k); stuckRender(); replayQueue(true); }],
        ['Clear', async () => {
          if (!q.op && !await recoverPut(q, 'cleared')) { st('could not keep a copy, so nothing was cleared', false); return; }
          if (q.op) await opDel(q._k); else await offDone(q);
          stuckRec.delete(k);
          stuckRender();
        }]]);
    }
    for (const r of recs) {
      stuckRow('kept on this device, not on the ship: ' + r.v.name + ' (' + r.v.why + ')', [
        ['Download', () => {
          const a = document.createElement('a');
          a.href = URL.createObjectURL(new Blob([r.v.body], { type: 'text/plain' }));
          a.download = r.v.name.replace(/[/:]/g, '-') + '.' + (r.v.kind === 'know' ? 'md' : r.v.kind || 'txt');
          a.click();
          setTimeout(() => URL.revokeObjectURL(a.href), 1000);
        }],
        ['Discard', async () => {
          if (!(await askDanger('Discard the kept copy of ' + r.v.name + '? It is not on the ship.', 'discard'))) return;
          const s = await idbStore('kv', 'readwrite');
          if (s) await offReq(s.delete(r.k));
          stuckRender();
        }]]);
    }
    stuckBar.hidden = !stuckBar.childNodes.length;
  }
  setTimeout(stuckRender, 0);
  const verdict = (q, r) => (r && r.ok ? 'ok' : replayDrop(r) ? 'refused'
    : r && !shipGone(r) && r.status >= 500 && failTry(q) ? 'skip' : 'stop');

  async function drainOps(ops, saves, conflicts) {
    for (const o of ops) {
      if (o.op !== 'del' && o.op !== 'move' && o.op !== 'mkdir') { await opDel(o._k); continue; }
      const u = o.op === 'del'
        ? api + '/page-del?name=' + encodeURIComponent(o.name) + (o.tree ? '&tree=1' : '')
        : o.op === 'mkdir'
          ? api + '/folder-new?name=' + encodeURIComponent(o.name)
          : api + '/page-move?from=' + encodeURIComponent(o.from) +
            '&to=' + encodeURIComponent(o.to);
      let r = null;
      try { r = await tfetch(u, { method: 'POST' }, 30000); } catch {}
      const v = verdict(o, r);
      if (v === 'skip') continue;
      if (v === 'stop') return false;
      if (v === 'refused') {
        st('offline ' + o.op + ' no longer applies: ' + (o.name || o.from) + ' (skipped)', false);
        for (const q of saves) {
          if (!o.id || q.via !== o.id) continue;
          if (!await keepSafe({ ...q, name: q.from || q.name }, r.status, 'edit', conflicts)) return false;
          await offDone(q);
        }
      } else {
        bustPages(o.name || o.from);
        if (o.to) bustPages(o.to);
      }
      await opDel(o._k);
    }
    return true;
  }

  async function drainCreates(creates, conflicts) {
    for (const q of creates) if (!(await drainCreate(q, conflicts))) return false;
    return true;
  }
  async function drainCreate(q, conflicts) {
    for (;;) {
      let one = null;
      if (tooBig(q.body)) one = { status: 413 };
      else {
        try {
          one = await tfetch(api + '/page-save?name=' + encodeURIComponent(q.name) +
            '&type=' + q.kind + '&new=1' + dnameQ(q),
            { method: 'POST', body: q.body || '\n' }, 20000);
        } catch {}
      }
      const v = verdict(q, one);
      if (v === 'skip') return true;
      if (v === 'stop') return false;
      if (v === 'refused' && one.status === 409) {
        try {
          const sr = await tfetch(api + '/page-source?name=' +
            encodeURIComponent(q.name), {}, 20000);
          if (sr && sr.ok && ((await sr.json()).body || '') === (q.body || '\n')) {
            await offDone(q);
            return true;
          }
        } catch {}
        if (q.drawn && (q.redrawn || 0) < 4) {
          let v = null;
          try { v = await offGet(q.name); } catch {}
          const nv = !!v && !sameRec(v, q);
          const nq = { ...q, ...(nv && { body: v.body, kind: v.kind }),
            name: inboxName(), redrawn: (q.redrawn || 0) + 1 };
          if (!(await offPut(nq))) return false;
          if (nv) await offDone(v);
          await offDone(q);
          redrawFollow(q.name, nq.name);
          q = nq;
          continue;
        }
      }
      if (v === 'refused' && !await keepSafe(q, one.status, 'create', conflicts)) return false;
      await offDone(q);
      return true;
    }
  }
  function redrawFollow(from, to) {
    let snap = null;
    try { snap = JSON.parse(localStorage.appPage || 'null'); } catch {}
    remapMoved(from, to);
    snapTree();
    renderTree();
    if (snap && snap.name === from) snapPage(to, snap);
  }

  const BATCH_MAX = 4 * 1024 * 1024;
  async function blindClaim(q) {
    let r = null;
    try { r = await tfetch(api + '/page-source?name=' + encodeURIComponent(q.name), {}, 20000); } catch {}
    if (shipGone(r)) return false;
    let d = null;
    if (r.ok) { try { d = await r.json(); } catch {} }
    if (d && isRev(d.rev) && !d.link) { q.baseRev = d.rev > 0 ? d.rev - 1 : d.rev + 1; q.bv = 1; }
    return true;
  }
  const landedRev = (q, it) => { if (q && it && q.win === winId) knowRev(q.name, it.rev); };
  async function drainEdits(edits, conflicts) {
    for (const q of edits) if (q.blind && !(await blindClaim(q))) return false;
    const parts = [];
    let cur = [], bytes = 0;
    for (const q of edits) {
      const b = bodyBytes(q.body);
      if (cur.length && (cur.length >= 50 || bytes + b > BATCH_MAX)) { parts.push(cur); cur = []; bytes = 0; }
      cur.push(q);
      bytes += b;
    }
    if (cur.length) parts.push(cur);
    for (const part of parts) {
      let r = null;
      if (part.length > 1 || !tooBig(part[0].body)) {
        try {
          r = await tfetch(api + '/page-save-batch?report=1', {
            method: 'POST',
            body: JSON.stringify(part.map((q) =>
              ({ name: q.name, type: q.kind, body: q.body || '\n', base: qBase(q) }))),
          }, 120000);
        } catch {}
      } else r = { status: 413 };
      if (r && r.ok) {
        try {
          ((await r.json()).items || []).forEach((it) => {
            if (it.conflicted) conflicts.push(it.kept || it.name);
            landedRev(part.find((q) => q.name === it.name), it);
          });
        } catch {}
        for (const q of part) await offDone(q);
        continue;
      }
      if (!(r && !shipGone(r) && (r.status >= 500 || replayDrop(r)))) return false;
      for (const q of part) {
        let one = null;
        if (tooBig(q.body)) one = { status: 413 };
        else {
          try {
            one = await tfetch(api + '/page-save?name=' + encodeURIComponent(q.name) +
              '&type=' + q.kind + (isRev(qBase(q)) ? '&base=' + qBase(q) : '') + '&by=' + (q.win || winId),
              { method: 'POST', body: q.body || '\n' }, 20000);
          } catch {}
        }
        const v = verdict(q, one);
        if (v === 'skip') continue;
        if (v === 'stop') return false;
        if (v === 'ok') {
          try {
            const j = await one.json();
            if (j.conflicted) conflicts.push(j.kept || q.name);
            landedRev(q, j);
          } catch {}
        } else if (!await keepSafe(q, one.status, 'edit', conflicts)) return false;
        await offDone(q);
      }
    }
    return true;
  }

  async function drainKnows(knows, conflicts) {
    for (const q of knows) {
      let one = null;
      if (tooBig(q.body)) one = { status: 413 };
      else {
        try {
          one = await tfetch(api + '/know-save?key=' + encodeURIComponent(q.name.slice(5)),
            { method: 'POST', body: q.body || '\n' }, 20000);
        } catch {}
      }
      const v = verdict(q, one);
      if (v === 'skip') continue;
      if (v === 'stop') return false;
      if (v === 'refused' && !await keepSafe(q, one.status, 'memory', conflicts)) return false;
      await offDone(q);
    }
    return true;
  }

  async function drainQueue(proven) {
    const ops = (await opAll()).filter((o) => !isStuck(o));
    const first = (await offAll()).filter((q) => !isStuck(q) && !ownStash(q));
    if (!first.length && !ops.length) return;
    if (proven && degraded) { degraded = false; renderOffline(); }
    const total = first.length + ops.length;
    stWork('syncing ' + total + ' offline edit' + (total === 1 ? '' : 's') + '…');
    const conflicts = [];
    let knows = [];
    const saves = async () => {
      const wait = new Set((await opAll()).map((o) => o.id).filter(Boolean));
      return (await offAll()).filter((q) => !isStuck(q) && !ownStash(q) && !(q.via && wait.has(q.via)));
    };
    const landed = await drainOps(ops, first, conflicts)
      && await (async () => {
        const whole = await saves();
        const all = whole.filter((q) => q.kind !== 'know');
        knows = whole.filter((q) => q.kind === 'know');
        return await drainCreates(all.filter((q) => q.isNew), conflicts)
          && await drainEdits(all.filter((q) => !q.isNew), conflicts)
          && await drainKnows(knows, conflicts);
      })();
    if (!landed) {
      setDegraded(true);
      st(offCount + ' offline edit' + (offCount === 1 ? '' : 's') + ' still waiting', false);
      return;
    }
    setDegraded(false);
    if (conflicts.length) {
      st('synced — ' + conflicts.length + ' conflict(s): your offline version won; '
        + 'the other is saved at ' + conflicts.join(', '), false);
    } else st('offline edits synced');
    if (knows.length && knowLive()) loadKnow();
    loadTree();
  }

// ── src/10-shell.js ───────────────────────────────────────────────────────
  const $ = (id) => document.getElementById(id);
  const api = '/apps/lattice';
  const ICON = {
    folder: ['0 0 16 16', 'M1.75 1A1.75 1.75 0 0 0 0 2.75v10.5C0 14.216.784 15 1.75 15h12.5A1.75 1.75 0 0 0 16 13.25v-8.5A1.75 1.75 0 0 0 14.25 3H7.5a.25.25 0 0 1-.2-.1l-.9-1.2C6.07 1.26 5.55 1 5 1H1.75Z'],
    open: ['0 0 16 16', 'M.513 1.513A1.75 1.75 0 0 1 1.75 1h3.5c.55 0 1.07.26 1.4.7l.9 1.2a.25.25 0 0 0 .2.1H13a1 1 0 0 1 1 1v.5H2.75a.75.75 0 0 0 0 1.5h11.978a1 1 0 0 1 .994 1.117L15 13.25A1.75 1.75 0 0 1 13.25 15H1.75A1.75 1.75 0 0 1 0 13.25V2.75c0-.464.184-.91.513-1.237Z'],
    search: ['0 0 16 16', 'M10.68 11.74a6 6 0 0 1-7.922-8.982 6 6 0 0 1 8.982 7.922l3.04 3.04a.749.749 0 0 1-.326 1.275.749.749 0 0 1-.734-.215ZM11.5 7a4.499 4.499 0 1 0-8.997 0A4.499 4.499 0 0 0 11.5 7Z'],
    comment: ['0 0 16 16', 'M1 2.75C1 1.784 1.784 1 2.75 1h10.5c.966 0 1.75.784 1.75 1.75v7.5A1.75 1.75 0 0 1 13.25 12H9.06l-2.573 2.573A1.458 1.458 0 0 1 4 13.543V12H2.75A1.75 1.75 0 0 1 1 10.25Zm1.75-.25a.25.25 0 0 0-.25.25v7.5c0 .138.112.25.25.25h2a.75.75 0 0 1 .75.75v2.19l2.72-2.72a.749.749 0 0 1 .53-.22h4.5a.25.25 0 0 0 .25-.25v-7.5a.25.25 0 0 0-.25-.25Z'],
    pl: ['0 0 24 24', 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM9 4v16', 'stroke'],
    pr: ['0 0 24 24', 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM15 4v16', 'stroke'],
    cal: ['0 0 24 24', 'M5 5h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2zM8 3v4M16 3v4M3 10h18', 'stroke'],
    globe: ['0 0 24 24', 'M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18', 'stroke'],
    forum: ['0 0 24 24', 'M3 4h12v8H8l-3 3v-3H3zM18 9h3v8h-2v3l-3-3h-6v-2', 'stroke'],
    inbox: ['0 0 24 24', 'M3 13l3-8h12l3 8v6H3zM3 13h5l1 3h6l1-3h5', 'stroke'],
    key: ['0 0 24 24', 'M7 11V7a5 5 0 0 1 10 0v4M5 11h14a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2zM12 15v2', 'stroke'],
    sliders: ['0 0 24 24', 'M4 7h16M4 17h16M9 4v6M15 14v6', 'stroke'],
    down: ['0 0 24 24', 'M6 9l6 6 6-6', 'stroke'],
    tree: ['0 0 24 24', 'M4 5h6M4 5v14M4 12h5M4 19h5M12 12h8M12 19h8', 'stroke'],
    conflict: ['0 0 24 24', 'M12 3l10 18H2zM12 10v5M12 18h.01', 'stroke'],
    term: ['0 0 24 24', 'M4 17l6-5-6-5M12 19h8', 'stroke'],
    gear: ['0 0 24 24', 'M9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z', 'stroke'],
    pen: ['0 0 24 24', 'M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z', 'stroke'],
    fplus: ['0 0 24 24', 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM12 10v6M9 13h6', 'stroke'],
    tpl: ['0 0 24 24', 'M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM3 9h18M9 9v12', 'stroke'],
    upload: ['0 0 24 24', 'M12 16V4M7 9l5-5 5 5M4 20h16', 'stroke'],
    updir: ['0 0 24 24', 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM12 16v-6M9 13l3-3 3 3', 'stroke'],
    trash: ['0 0 24 24', 'M4 7h16M10 11v6M14 11v6M5 7l1 12a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2l1-12M9 7V4h6v3', 'stroke'],
    tidy: ['0 0 24 24', 'M12 3l1.8 4.7L18.5 9.5l-4.7 1.8L12 16l-1.8-4.7L5.5 9.5l4.7-1.8zM19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z', 'stroke'],
    ai: ['0 0 24 24', 'M12 3l2.1 6.1L20 11.2l-5.9 2.1L12 19.4l-2.1-6.1L4 11.2l5.9-2.1zM19 3v3M17.5 4.5h3M5 18v2M4 19h2', 'stroke'],
    sort: ['0 0 24 24', 'M7 4v16M3 16l4 4 4-4M17 20V4M13 8l4-4 4 4', 'stroke'],
    fold: ['0 0 24 24', 'M7 15l5 5 5-5M7 9l5-5 5 5', 'stroke'],
    out: ['0 0 24 24', 'M7 17L17 7M8 7h9v9', 'stroke'],
    back: ['0 0 24 24', 'M17 7L7 17M16 17H7V8', 'stroke'],
    list: ['0 0 24 24', 'M4 6h16M8 11h12M12 16h8M8 20h12', 'stroke'],
    hist: ['0 0 24 24', 'M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 3', 'stroke'],
    eye: ['0 0 24 24', 'M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0', 'stroke'],
    x: ['0 0 24 24', 'M6 6l12 12M18 6L6 18', 'stroke'],
    left: ['0 0 24 24', 'M15 6l-6 6 6 6', 'stroke'],
    right: ['0 0 24 24', 'M9 6l6 6-6 6', 'stroke'],
    dots: ['0 0 24 24', 'M12 5h.01M12 12h.01M12 19h.01', 'stroke'],
    more: ['0 0 24 24', 'M5 12h.01M12 12h.01M19 12h.01', 'stroke'],
    menu: ['0 0 24 24', 'M4 6h16M4 12h16M4 18h16', 'stroke'],
    plus: ['0 0 24 24', 'M12 5v14M5 12h14', 'stroke'],
    qopen: ['0 0 24 24', 'M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h4M14 3l5 5v3M14 3v5h5M13 16a3 3 0 1 0 6 0a3 3 0 1 0-6 0M18.2 18.2L21 21', 'stroke'],
    save: ['0 0 24 24', 'M5 3h11l5 5v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM8 3v5h7V3M7 21v-7h10v7', 'stroke'],
    pin: ['0 0 24 24', 'M9 3h6l-1 6 3 4H7l3-4zM12 13v8', 'stroke'],
    tabs: ['0 0 24 24', 'M8 8h12v12H8zM4 16V4h12', 'stroke'],
    splitr: ['0 0 24 24', 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM12 4v16', 'stroke'],
    splitd: ['0 0 24 24', 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM3 12h18', 'stroke'],
    copy: ['0 0 24 24', 'M9 9h11v11H9zM5 15H4V4h11v1', 'stroke'],
    mark: ['0 0 24 24', 'M6 3h12v18l-6-4-6 4z', 'stroke'],
    know: ['0 0 24 24', 'M2 5h6a4 4 0 0 1 4 4v11a3 3 0 0 0-3-3H2zM22 5h-6a4 4 0 0 0-4 4v11a3 3 0 0 1 3-3h7z', 'stroke'],
    skill: ['0 0 24 24', 'M13 3L5 13h6l-1 8 8-10h-6z', 'stroke'],
    doc: ['0 0 24 24', 'M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5', 'stroke'],
    link: ['0 0 24 24', 'M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5', 'stroke'],
    fodt: ['0 0 24 24', 'M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5M8 11h8M8 14.5h8M8 18h5', 'stroke'],
    fods: ['0 0 24 24', 'M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM3 9h18M3 15h18M9 9v12', 'stroke'],
    md: ['0 0 24 24', 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM7 15V9l3 3 3-3v6M17 9v6m-2-2l2 2 2-2', 'stroke'],
    txt: ['0 0 24 24', 'M6 4h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM8 9h8M8 13h8M8 17h5', 'stroke'],
    geojson: ['0 0 24 24', 'M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2zM9 4v14M15 6v14', 'stroke'],
    gmi: ['0 0 24 24', 'M12 3l2.5 6.5L21 12l-6.5 2.5L12 21l-2.5-6.5L3 12l6.5-2.5z', 'stroke'],
    hoon: ['0 0 24 24', 'M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16', 'stroke'],
    tex: ['4 4 24 24', 'M7.9 17.5H6.5v1.3h4.4v-1.3H9.6V11h.4c1.2 0 1.4.1 1.6 1h1.2l-.2-2.3H4.8l-.3 3.6h1.2v-.5c.2-1.7.3-1.8 1.8-1.8h.4v6.5zM15.8 21.1h-1.7v-2.8h.6c.7 0 .7 0 .7.9v.5h1.2v-4.1h-1.2v.5c0 .9 0 .9-.7.9h-.6v-2.4h1.6c1.5 0 1.6.4 1.7 1.8h1.2l-.3-3.2h-7v1.3h1v6.4h-1v1.3h7.1l.4-2.6h-1.3c0 1.1-.4 1.5-1.7 1.5zM21.7 17.6h-.5l1.5-2.2 1.5 2.2h-.3v1.1h3.6v-1.2H27c-.6 0-.6 0-.7-.2l-2.4-3.5 1.6-2.3c.2-.2.4-.6 1.1-.6h.5V9.6H24v1.2h.5l-.1.1-1.2 1.7-1.3-1.6h.3V9.6h-3.6V11h.5c.6 0 .6 0 .7.2l2.1 3.1-1.8 2.7-.3.3c-.2.2-.5.3-.8.3h-.5v1.2h3.2v-1.2z'],
    scad: ['0 0 24 24', 'M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5', 'stroke'],
    html: ['4 4 24 24', 'M8 15l6-5.6V12l-4.5 4 4.5 4v2.6L8 17v-2zm16 2.1l-6 5.6V20l4.6-4-4.6-4V9.3l6 5.6v2.2z'],
    css: ['4 4 24 24', 'M10.3 23.3l.8-4H8.6v-2.1h3l.5-2.5H9.5v-2.1h3.1l.8-3.9h2.8l-.8 3.9h2.8l.8-3.9h2.8l-.8 3.9h2.5v2.1h-2.9l-.6 2.5h2.6v2.1h-3l-.8 4H16l.8-4H14l-.8 4h-2.9zm6.9-6.1l.5-2.5h-2.8l-.5 2.5h2.8z'],
    js: ['4 4 24 24', 'M11.4 10h2.7v7.6c0 3.4-1.6 4.6-4.3 4.6-.6 0-1.5-.1-2-.3l.3-2.2c.4.2.9.3 1.4.3 1.1 0 1.9-.5 1.9-2.4V10zm5.1 9.2c.7.4 1.9.8 3 .8 1.3 0 1.9-.5 1.9-1.3s-.6-1.2-2-1.7c-2-.7-3.3-1.8-3.3-3.6 0-2.1 1.7-3.6 4.6-3.6 1.4 0 2.4.3 3.1.6l-.6 2.2c-.5-.2-1.3-.6-2.5-.6s-1.8.5-1.8 1.2c0 .8.7 1.1 2.2 1.7 2.1.8 3.1 1.9 3.1 3.6 0 2-1.6 3.7-4.9 3.7-1.4 0-2.7-.4-3.4-.7l.6-2.3z'],
    file: ['250 150 700 700', 'M394.1 537.8h411.7v54.7H394.1v-54.7zm0-130.3H624v54.7H394.1v-54.7zm0-130.3h411.7v54.7H394.1v-54.7zm0 390.9H700v54.7H394.1v-54.7z'],
  };
  const DOC_TYPES = [
    { kind: 'fodt',    ext: 'fodt',    name: 'Document',        icon: 'fodt',    group: 'Documents' },
    { kind: 'fods',    ext: 'fods',    name: 'Spreadsheet',     icon: 'fods',    group: 'Documents' },
    { kind: 'md',      ext: 'md',      name: 'Note / Markdown', icon: 'md',      group: 'Documents' },
    { kind: 'text',    ext: 'txt',     name: 'Plain Text',      icon: 'txt',     group: 'Documents' },
    { kind: 'geojson', ext: 'geojson', name: 'Map',             icon: 'geojson', group: 'Visual & Structured' },
    { kind: 'scad',    ext: 'scad',    name: '3D Model',        icon: 'scad',    group: 'Visual & Structured' },
    { kind: 'tex',     ext: 'tex',     name: 'LaTeX',           icon: 'tex',     group: 'Visual & Structured' },
    { kind: 'gmi',     ext: 'gmi',     name: 'Gemtext',         icon: 'gmi',     group: 'Visual & Structured' },
    { kind: 'html',    ext: 'html',    name: 'Web Page',        icon: 'html',    group: 'Web & Code' },
    { kind: 'css',     ext: 'css',     name: 'Stylesheet',      icon: 'css',     group: 'Web & Code' },
    { kind: 'js',      ext: 'js',      name: 'Script',          icon: 'js',      group: 'Web & Code' },
    { kind: 'hoon',    ext: 'hoon',    name: 'Hoon Source',     icon: 'hoon',    group: 'Web & Code' },
  ];
  const docType = (k) => DOC_TYPES.find((d) => d.kind === k) || DOC_TYPES[2];
  const docTypeLabel = (k) => { const d = docType(k); return d.name + ' (.' + d.ext + ')'; };
  const ico = (name) => {
    const k = ICON[name] ? name : 'file';
    if (ICON[k][2] === 'stroke')
      return `<svg class="ic ic-${k}" viewBox="${ICON[k][0]}" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${ICON[k][1]}"/></svg>`;
    return `<svg class="ic ic-${k}" viewBox="${ICON[k][0]}" fill="currentColor" aria-hidden="true"><path d="${ICON[k][1]}"/></svg>`;
  };
  let lastAction = Date.now();
  const bgBusy = () => { lastAction = Date.now(); };
  for (const t of ['pointerdown', 'keydown', 'input', 'click']) addEventListener(t, bgBusy, true);
  const BG_IDLE_MS = 4000;
  const BG_HOLD_MS = 15000;
  const saveDue = () => saving || (dirty && autosaveOn());
  let bgChain = Promise.resolve();
  const bgFetch = (url, opts) => {
    const run = async () => {
      const t0 = Date.now();
      for (;;) {
        let wait = BG_IDLE_MS - (Date.now() - lastAction);
        if (wait <= 0 && saveDue() && Date.now() - t0 < BG_HOLD_MS) wait = 250;
        if (wait <= 0) break;
        await new Promise((r) => setTimeout(r, Math.max(wait, 250)));
      }
      return fetch(url, opts);
    };
    const p = bgChain.then(run);
    bgChain = p.catch(() => {});
    return p;
  };
  const bustPages = (name) => {
    try { if (scadG) scadG.forget(String(name || '').replace(/^\/+/, '')); } catch {}
    if (!('caches' in window)) return;
    name = String(name || '').replace(/^\/+/, '') || null;
    caches.open('lattice-pages').then(async (c) => {
      const home = location.origin + '/apps/lattice';
      for (const k of await c.keys()) {
        let d = k.url;
        try { d = decodeURIComponent(k.url); } catch {}
        if (k.url === home || (name && d.indexOf('/' + name) >= 0)) c.delete(k.url);
      }
    }).catch(() => {});
  };
  const validName = (n) => String(n || '').split('/').every(
    (s) => s.length && s !== '.' && s !== '..' && /^[a-z0-9._~-]+$/.test(s));
  const slugSeg = (s) => s.toLowerCase().replace(/[^a-z0-9._~-]+/g, '-').replace(/^[-.]+|[-.]+$/g, '');
  const normPath = (s) => String(s || '').replace(/^[\s/]+|[\s/]+$/g, '')
    .split('/').map((x) => x.trim()).filter(Boolean).join('/');
  const realName = (typed) => {
    const t = normPath(typed);
    if (!t) return null;
    if (validName(t)) return { name: t, dname: '', dnames: '' };
    const segs = t.split('/');
    const slugs = segs.map((s) => (validName(s) ? s : slugSeg(s)));
    const name = slugs.join('/');
    if (!validName(name)) return null;
    const per = segs.map((s, i) => (s === slugs[i] ? '' : s));
    return { name, dname: per[per.length - 1], dnames: per.some(Boolean) ? per.join('/') : '' };
  };
  const dnameQ = (rn) => (!rn ? '' :
    (rn.dname ? '&dname=' + encodeURIComponent(rn.dname) : '') +
    (rn.dnames ? '&dnames=' + encodeURIComponent(rn.dnames) : ''));
  const wikiTarget = (raw) => {
    const t = String(raw || '').trim();
    if (!t || t.startsWith('/') || t.endsWith('/') || t.includes('://')) return null;
    if (validName(t)) return { name: t, dname: '', dnames: '' };
    if (t.split('/').some((s) => !s.trim())) return null;
    return realName(t);
  };
  const errText = async (r) => {
    let msg = r ? ' ' + r.status : '';
    if (r) { try { const j = await r.json(); if (j && j.error) msg = ': ' + j.error; } catch {} }
    return msg;
  };
  const sessionGone = async (r) => {
    if (!r || (r.status !== 401 && r.status !== 403)) return false;
    if (r.status === 403) {
      let e = '';
      try { e = (await r.clone().json()).error; } catch {}
      if (e !== 'forbidden') return false;
    }
    try { localStorage.removeItem('appPage'); } catch {}
    try { await kvPut('tree', []); } catch {}
    try { if ('caches' in window) { await caches.delete('lattice-pages'); await caches.delete('lattice-tiles'); } } catch {}
    try { indexedDB.deleteDatabase('lattice-lru'); } catch {}
    nodes = []; pageCache.clear(); renderTree();
    st('the session has ended: log in to the ship again', false);
    return true;
  };
  const bustAll = () => {
    if (!('caches' in window)) return;
    caches.open('lattice-pages').then(async (c) => {
      const hit = await c.match('/__pv');
      const pv = hit ? await hit.text() : null;
      await caches.delete('lattice-pages');
      if (pv !== null)
        await (await caches.open('lattice-pages')).put('/__pv', new Response(pv));
    }).catch(() => {});
  };
  let pname, pkind;                    // assigned by the tab header (23-tabhead.js)
  let status, spinner;                 // assigned by <lat-statusbar> (13-frame.js)
  let prev;                            // assigned by <lat-preview> (60-preview.js)
  const themeRoot = () => {
    const s = document.documentElement.style;
    if (!s.colorScheme && !s.getPropertyValue('--font')) return '';
    return 'html:root{' + s.cssText + '}'
      + (s.getPropertyValue('--link') ? 'a{color:var(--link)}' : '')
      + (s.getPropertyValue('--selection') ? '::selection{background:var(--selection)}' : '');
  };
  const prevWK = /AppleWebKit/.test(navigator.userAgent) && !/Chrome|Chromium/.test(navigator.userAgent);
  const navBusy = (f) => {
    if (!prevWK || !f || !f.isConnected) return;
    if (!f.latNav) {
      f.latNav = { busy: false, again: false };
      f.addEventListener('load', () => {
        const n = f.latNav;
        n.busy = false;
        if (!n.again || !f.isConnected) return;
        n.again = false;
        n.busy = true;
        if (f.hasAttribute('srcdoc')) f.srcdoc = f.getAttribute('srcdoc');
        else if (f.hasAttribute('src')) f.src = f.getAttribute('src');
        else n.busy = false;
      });
    }
    if (f.latNav.busy) f.latNav.again = true;
    f.latNav.busy = true;
  };
  const navDoc = (f, html) => { f.srcdoc = html; navBusy(f); };
  const navUrl = (f, url) => { f.removeAttribute('srcdoc'); f.src = url; navBusy(f); };
  const prevBusy = () => navBusy(prev);
  let shipDoc = null, prevShown = null;
  const prevDoc = (html) => { shipDoc = null; prevShown = null; navDoc(prev, html); };
  const prevUrl = (url) => { shipDoc = null; prevShown = null; navUrl(prev, url); };
  const prevBlank = () => {
    prev.removeAttribute('src');
    prev.style.minHeight = '';
    prevDoc('<style>:root{color-scheme:light dark}' +
      'body{margin:0;background:var(--bg,#fafafa)}' +
      '@media(prefers-color-scheme:dark){body{background:var(--bg,#1a1a1a)}}' + themeRoot() + '</style>');
  };
  const shortPath = (p, all) => {
    const strip = (x) => x.replace(/^.*?\/lattice\.lattice_app\/(page\/)?/, '');
    const label = (x) => {
      const me = strip(x);
      if (!me) return x;
      const segs = me.split('/');
      let n = 1;
      const tail = () => segs.slice(-n).join('/');
      const clashes = () =>
        all.some((q) => q !== x && strip(q).split('/').slice(-n).join('/') === tail());
      while (n < segs.length && clashes()) n++;
      if (clashes()) return x.replace(/^.*?\/lattice\.lattice_app\//, '');
      return (n < segs.length ? '\u2026/' : '') + tail();
    };
    const me = label(p);
    const leaf = (x) => x.slice(x.lastIndexOf('/') + 1);
    const near = all.filter((q) => q !== p && leaf(q) === leaf(p));
    if (near.some((q) => label(q) === me)) return p;
    return me;
  };
  const fitQ = new Set();
  let fitRaf = 0;
  const fitKick = () => { if (!fitRaf) fitRaf = requestAnimationFrame(fitRun); };
  const fitRo = new ResizeObserver((es) => { for (const e of es) fitQ.add(e.target); fitKick(); });
  function fitRun() {
    fitRaf = 0;
    const els = [];
    for (const el of fitQ) {
      if (!el.isConnected) fitRo.unobserve(el);
      else { el.textContent = el.dataset.full; els.push(el); }
    }
    fitQ.clear();
    for (const el of els.filter((e) => e.clientWidth && e.scrollWidth > e.clientWidth)) {
      const full = el.dataset.full;
      const head = (/^~[\w-]+: /.exec(full) || [''])[0];
      const segs = full.slice(head.length).split('/');
      for (let i = 1; i < segs.length; i++) {
        el.textContent = head + '…/' + segs.slice(i).join('/');
        if (el.scrollWidth <= el.clientWidth) break;
      }
    }
  }
  const fitName = (el, full) => {
    el.dataset.full = full;
    el.textContent = full;
    fitRo.observe(el);
    fitQ.add(el);
    fitKick();
  };
  const fitStop = (el) => {
    fitRo.unobserve(el);
    fitQ.delete(el);
    delete el.dataset.full;
  };
  const st = (msg, ok = true) => {
    spinner.classList.remove('on');          // any plain status ends the spin
    status.textContent = msg;
    status.title = msg;                      // in full, when the bar cuts it short
    status.style.color = ok ? '' : '#c0392b';
  };
  const stWork = (msg) => { st(msg); spinner.classList.add('on'); };
  const BUSY_MS = 180;
  const BUSY_MAX = 60000;
  const busyKeys = new Map();          // key -> the end of its wait
  const busyOn = new Map();            // region -> waits running in it
  const busyHome = () => {
    const ws = $('ws');
    return ws.classList.contains('ldraw') ? $('lpane')
      : ws.classList.contains('rdraw') ? $('rpane') : $('center');
  };
  function busy(key, region) {
    const el = region || busyHome();
    if (key) busyEnd(key);
    let live = true;
    busyOn.set(el, (busyOn.get(el) || 0) + 1);
    const show = setTimeout(() => { if (live) el.classList.add('lbusy'); }, BUSY_MS);
    const end = () => {
      if (!live) return;
      live = false;
      clearTimeout(show); clearTimeout(cap);
      if (key && busyKeys.get(key) === end) busyKeys.delete(key);
      const left = busyOn.get(el) - 1;
      busyOn.set(el, left);
      if (!left) el.classList.remove('lbusy');
    };
    const cap = setTimeout(end, BUSY_MAX);
    if (key) busyKeys.set(key, end);
    return end;
  }
  const busyEnd = (key) => { const end = busyKeys.get(key); if (end) end(); };
  const busyFetch = (url, opts, key, region) => {
    const end = busy(key, region);
    return fetch(url, opts).finally(end);
  };
  if (window.__TAURI__)
    document.addEventListener('click', (e) => {
      const a = e.target.closest && e.target.closest('a[target="_blank"]');
      if (!a || !a.href) return;
      e.preventDefault();
      const ext = /^https?:/.test(a.href) && new URL(a.href).origin !== location.origin;
      if (ext) window.__TAURI__.core.invoke('open_external_url', { url: a.href });
      else location.href = a.href;
    });

// ── src/13-frame.js ───────────────────────────────────────────────────────
  const tip = (b, name, keys) => {
    const t = keys ? name + ' (' + keys + ')' : name;
    b.title = t;
    b.setAttribute('aria-label', t);
    return b;
  };
  const sbtn = (attrs, icon, name, keys) =>
    `<button type="button" class="sbtn" ${attrs} title="${name}${keys ? ' (' + keys + ')' : ''}"`
    + ` aria-label="${name}${keys ? ' (' + keys + ')' : ''}">${ico(icon)}</button>`;

  const ACTIONS = [];
  const action = (a) => { ACTIONS.push(a); };
  const actionHome = (id) => document.querySelector('[data-action="' + CSS.escape(id) + '"]');
  const clickAction = (id, name, home, keys, when) => action({ id, name, home, keys, when,
    run: () => { const b = actionHome(id); if (b) b.click(); } });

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
  const paneShows = (side, id) =>
    !document.querySelector('#' + side + 'body > [data-pane=' + id + ']').hidden;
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
  const drawersClose = () => drawer('l', false);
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
  for (const side of ['l', 'r']) {
    for (const [id, , name, keys] of PANES[side]) {
      const aid = 'pt-' + id;
      action({ id: aid, name: 'Show ' + name, home: side === 'l' ? 'Left pane' : 'Right pane', keys,
        run: id === 'search' ? () => qOpen()
          : () => {
            paneOpen(side, true);
            const b = actionHome(aid);
            if (b) b.click();
            if (id === 'files') treeFocus();
          } });
    }
  }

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

  window.latShell = {
    paneTab, paneOpen, ribbonAdd, drawer,
    knowShown, syncKnowTab, setKnowPopulated, revealKnow,
    forumShown, syncForumBtn, revealForum,
  };

// ── src/15-dialog.js ──────────────────────────────────────────────────────
  let dlg, dlgMsg, dlgIn, dlgSel, dlgOpts, dlgKind;
  let dlgDone = null;
  let dlgFrom = null;   // focus to hand back on close
  const dlgClose = (v) => {
    if (!dlgDone) return;
    dlg.hidden = true;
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
  const NO_NAME = 'that name has nothing to go by — use at least one letter or digit.';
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
      const name = normPath(raw);
      if (!name) return optional ? { name, kind: picked } : null;
      if (realName(name)) return { name, kind: picked };
      seed = name;
      note = NO_NAME + ' ';
    }
  };
  const askName = async (msg, value, okLabel, selectLeaf = false) => {
    let seed = value || '';
    let note = '';
    for (;;) {
      const raw = await ask(note + msg, seed, okLabel, selectLeaf);
      if (raw === null) return null;
      const name = normPath(raw);
      if (!name) return null;
      if (realName(name)) return name;
      seed = name;
      note = NO_NAME + ' ';
    }
  };
  const askConfirm = (msg, okLabel) => {
    dlgSel.hidden = true;
    dlgKind.hidden = true;
    dlgIn.hidden = true;
    const p = dlgOpen(msg, okLabel);
    $('dlgok').focus();
    return p.then((v) => v !== null);
  };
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

// ── src/20-state.js ───────────────────────────────────────────────────────
  let current = null;      // name of the open page, null = unsaved new page
  let dirty = false;       // unsaved local edits. Auto-refresh never clobbers them
  let deletedHere = null;
  const DELETED_NOTE = 'this page was deleted elsewhere — save to recreate it';
  let mode = 'pages';      // 'know' while a memory is in front (95-know.js)
  window.__latUnsaved = () => (wrLive() && wr.editing && wr.editing())
    || !writerSync() || dirty === true
    || allTabs().some((t) => t !== activeTab && t.snap && t.snap.dirty)
    || skUnsaved();
  let everTyped = false;
  async function guardDirty() {
    const synced = writerSync();
    if (!dirty) {
      return synced || askConfirm('the last edit to ' + (current || pname.value.trim() || 'this')
        + ' could not be written. discard it?', 'discard');
    }
    if (grubPath)
      return askConfirm('discard unsaved changes to ' + grubPath + '?', 'discard');
    const label = current || pname.value.trim() || 'this';
    if (await flushNoAsk()) return true;
    if (autosaveOn())
      return askConfirm('discard unsaved changes to ' + label + '?', 'discard');
    const pick = await askChoice('unsaved changes to ' + label + '. save them?',
      ['save', 'discard']);
    if (pick === 'discard') return true;
    if (pick !== 'save') return false;
    return saveNow();
  }
  async function saveNow() {
    await waitSave();
    if (!dirty) return true;
    if (saving) { st('a save is still running, try again', false); return false; }
    if (grubPath) await saveGrub(); else if (mode === 'know') await saveKnow(); else await save();
    await waitSave();
    return !dirty;
  }
  async function flushNoAsk() {
    const synced = writerSync();
    if (!dirty) return synced;
    if (grubPath) return false;
    await waitSave();
    if (!dirty) return synced;
    if (!saving && autosaveOn()) {
      if (mode === 'know') await saveKnow(); else await save();
    }
    return synced && !dirty;
  }
  async function waitSave() {
    const t0 = Date.now();
    while (saving && Date.now() - t0 < 35000)
      await (saveFlight || new Promise((r) => setTimeout(r, 50)));
  }
  function setOpen(name, { shown, readOnly = false, kind, url, folder = null } = {}) {
    current = name;
    knowFolder = folder;             // before tabFollow, which reads it
    deletedHere = null;              // another document, or this one renamed
    if (name === null) curRev = null;   // a new buffer claims no page's rev
    pname.value = shown === undefined ? (name || '') : shown;
    pname.readOnly = readOnly;
    if (kind && [...pkind.options].some((o) => o.value === kind)) pkind.value = kind;
    if (url) history.replaceState(null, '', url);
    pname.dispatchEvent(new Event('input'));
    tabFollow();
    editLock(mode !== 'know' && !grubPath ? name : null);   // 36-editlock.js
    if (mode === 'know') showShare();
  }
  let viewingRev = null;   // non-null: a read-only historical revision is shown
  let curKind = null;      // the OPEN page's server kind; 'index' has no select
  let curRev = null;
  const isRev = (r) => typeof r === 'number';
  let curFolder = null;    // selected folder path. Right-pane ops target it
  let knowFolder = null;
  let folderCtx = '';      // folder uploads land in (last into / open page's dir)
  let nodes = [];          // last page-tree
  function nodeDname(path) {
    if (!path) return '';
    const n = nodes.find((x) => x.path === path);
    if (n && n.dname) return n.dname;
    if (typeof newRn === 'object' && newRn && newRn.dnames) {
      const segs = newRn.name.split('/');
      const per = newRn.dnames.split('/');
      for (let i = 0; i < segs.length; i++)
        if (per[i] && segs.slice(0, i + 1).join('/') === path) return per[i];
    }
    return '';
  }
  const displayLeaf = (path) => (!path ? '' : nodeDname(path) || path.split('/').pop());
  function displayPath(path) {
    if (!path) return '';
    const segs = path.split('/');
    return segs.map((s, i) => nodeDname(segs.slice(0, i + 1).join('/')) || s).join('/');
  }
  function sameDnames(path, rn) {
    const segs = path.split('/');
    const per = rn && rn.dnames ? rn.dnames.split('/') : [];
    for (let i = 0; i < segs.length; i++) {
      const p = segs.slice(0, i + 1).join('/');
      const cur = nodeDname(p);
      if (i + 1 === segs.length) {
        if (((rn && rn.dname) || '') !== cur) return false;
      } else if (per[i] && per[i] !== cur) {
        return false;
      }
    }
    return true;
  }
  let saving = false;      // a save round-trip is in flight. Never overlap them.
  let moving = 0;          // a move or rename is in flight (75-move.js): a
  let savePending = false; // The pier serializes, so a second save just queues
  const echoes = {
    rev: { n: 0, until: 0, at: 0, early: 0, fly: 0, tail: 0, timer: 0, wake: null },
    know: { n: 0, until: 0, at: 0, early: 0, fly: 0, tail: 0, timer: 0, wake: null },
  };
  const echoArm = (echo) => {
    clearTimeout(echo.timer);
    if (!echo.early || !echo.wake) return;
    echo.timer = setTimeout(() => {
      if (Date.now() < echo.until) { echoArm(echo); return; }
      echo.early = 0;
      echo.wake();
    }, Math.max(0, echo.until - Date.now()) + 50);
  };
  const echoSeen = (echo, wake) => {
    if (echo.n > 0) { echo.n--; return true; }
    if (Date.now() >= echo.until) return false;
    echo.early++;
    echo.wake = wake;
    echoArm(echo);
    return true;
  };
  const echoSent = (echo) => {
    echo.fly++;
    echo.until = Math.max(echo.until, Date.now() + 60000);
    echo.at = Date.now();             // when we last wrote (see refocused)
  };
  const echoLanded = (echo, ok, sentAt) => {
    const now = Date.now();
    const tail = now + Math.max(4000, 2 * (now - sentAt));
    echo.fly = Math.max(0, echo.fly - 1);
    echo.tail = Math.max(echo.tail, tail);
    echo.until = echo.fly ? Math.max(echo.until, tail) : echo.tail;
    if (ok) { if (echo.early > 0) echo.early--; else echo.n++; }
    echoArm(echo);
  };
  const echoOf = (url) => {
    let p = '';
    try { p = new URL(url, location.href).pathname; } catch {}
    return /\/know-(?!publish$)[a-z-]+$/.test(p) ? echoes.know : echoes.rev;
  };
  const qs = new URLSearchParams(location.search);

  let treeGen = 0, knowGen = 0;
  const persistTree = () => {
    kvPut('tree', nodes);
  };
  const pageCache = new Map();
  const sensKnown = new Map();
  const keptKnown = new Map();
  let sensWait = null;
  let sensGen = 0;
  const sensForget = (url) => {
    sensGen++;
    if (!url || !/\/(page-save|know-save)\?/.test(url) || /[?&]new=1/.test(url)) sensKnown.clear();
  };
  const srcFlight = new Map();
  const srcRead = (name) => {
    let p = srcFlight.get(name);
    if (!p) {
      p = fetch(api + '/page-source?name=' + encodeURIComponent(name) + '&render=1');
      srcFlight.set(name, p);
      const done = () => { if (srcFlight.get(name) === p) srcFlight.delete(name); };
      p.then(done, done);
    }
    return p.then((r) => r.clone());
  };
  const snapTree = () => {
    treeGen++;                 // structural change: supersede in-flight fetches
    persistTree();
  };
  const snapPage = (name, d) => {
    try {
      localStorage.appPage = JSON.stringify(
        { name, body: d.body, kind: d.kind, share: d.share || 'private',
          rev: d.rev, html: typeof d.html === 'string' ? d.html : undefined });
    } catch {}
  };

  const offlineOp = (url) => {
    let u = null;
    try { u = new globalThis.URL(url, location.origin); } catch { return null; }
    const p = u.searchParams;
    if (u.pathname.endsWith('/page-del') && p.get('name'))
      return { op: 'del', name: p.get('name'), ...(p.has('tree') && { tree: true }) };
    if (u.pathname.endsWith('/page-move') && p.get('from') && p.get('to'))
      return { op: 'move', from: p.get('from'), to: p.get('to') };
    if (u.pathname.endsWith('/folder-new') && p.get('name'))
      return { op: 'mkdir', name: p.get('name') };
    return null;
  };

  let saveFlight = null;
  async function shipWrite(url, init, { ms = 30000, save = false } = {}) {
    srcFlight.clear();    // a read from before this write is shared no more
    sensForget(url);
    const echo = echoOf(url);
    echoSent(echo);
    lastAction = Date.now();          // a write is user activity (see bgFetch)
    const sentAt = Date.now();
    const req = (ms ? tfetch(url, init, ms) : fetch(url, init)).catch(() => null);
    if (save) saveFlight = req;
    const end = save ? null : busy();
    let r = null;
    try { r = await req; }
    finally {
      if (end) end();
      if (saveFlight === req) saveFlight = null;
    }
    const gone = shipGone(r);
    echoLanded(echo, !gone && r.ok, sentAt);    // one bump is ours (see echoes)
    if (gone) return { gone: true, r };
    if (r.ok) {
      try {
        const q = new URL(url, location.href).searchParams;
        bustPages(q.get('name') || q.get('from') || q.get('key'));
        if (q.get('to')) bustPages(q.get('to'));
      } catch {}
    }
    return { r };
  }

  async function mutate(url, opts) {
    const offline = async () => {
      sensForget(url);      // a queued delete or move culls the flag too
      const q = offlineOp(url);
      if (q) {
        await enqueueOp(q);
        return { ok: true, offline: true, status: 200,
                 json: async () => ({ offline: true }) };
      }
      st('offline — edits are queued, but this change needs the ship', false);
      return { ok: false, status: 'offline', json: async () => ({ error: 'offline' }) };
    };
    if (degraded || offCount) return offline();
    const w = await shipWrite(url, opts || { method: 'POST' }, { ms: 0 });
    if (w.gone) { setDegraded(true); return offline(); }
    return w.r;
  }

  let basePr = null;
  const latBase = () => basePr || (basePr = (async () => {
    try { if (localStorage.latBase) return localStorage.latBase; } catch {}
    const r = await fetch(api + '/streams');
    const b = r.ok ? (await r.json()).base : null;
    if (!b) throw new Error('no base');
    try { localStorage.latBase = b; } catch {}
    return b;
  })().catch((e) => { basePr = null; throw e; }));
  const forgetBase = () => { basePr = null; try { delete localStorage.latBase; } catch {} };

  const collStore = (k) => {
    const get = () => {
      try { return JSON.parse(localStorage[k] || '[]'); } catch { return []; }
    };
    const flip = (key) => {
      const c = get();
      const i = c.indexOf(key);
      if (i >= 0) c.splice(i, 1); else c.push(key);
      localStorage[k] = JSON.stringify(c);
    };
    const set = (list) => { localStorage[k] = JSON.stringify(list); };
    return { get, flip, set };
  };
  const paneColl = collStore('appColl');

// ── src/21-tabs.js ────────────────────────────────────────────────────────
  let tabs = [];
  let activeTab = null;
  let tabSeq = 0;
  let groups = [];          // every group, in the order they were made
  let focusG = null;        // the group in front
  const gFront = (g) => (g === focusG ? activeTab : g.active);
  const allTabs = () => groups.flatMap((g) => g.tabs);
  const groupOf = (t) => groups.find((g) => g.tabs.includes(t)) || null;
  let tabRunning = 0;
  let tabNav = 0;
  let tabLoading = null;

  const mkTab = (kind, key, ship, { pinned = false, read = false } = {}) =>
    ({ id: 't' + (++tabSeq), kind, key, ship: ship || null, pinned, read,
       back: [], fwd: [], snap: null });
  let gSeq = 0;
  const mkGroup = () => ({ id: 'g' + (++gSeq), tabs: [], active: null });
  const sameDoc = (t, d) =>
    t.kind === d.kind && t.key === d.key && (t.ship || null) === (d.ship || null);
  const retarget = (t, d) => {
    Object.assign(t, d);
    t.start = null;
    t.startRn = null;
    t.ghost = null;
    t.gbody = undefined;
    t.gkind = undefined;
    t.gfetch = false;
  };
  const tabKey = (t) => t.key || t.start || '';
  const tabEnc = (t) => JSON.stringify([t.kind, tabKey(t), t.ship || null]);
  const tabDec = (s) => { const [kind, key, ship] = JSON.parse(s); return { kind, key, ship }; };

  const liveDoc = () => {
    for (const [kind, k] of Object.entries(TAB_KINDS)) {
      const d = k.live && k.live();
      if (d) return { kind, key: d.key, ship: d.ship || null };
    }
    return null;
  };
  const docFront = () => !activeTab || !!TAB_KINDS[activeTab.kind].live;
  const showsLive = (t) => { const d = liveDoc(); return !!d && sameDoc(t, d); };

  const snapNow = () => (writerSync(), {
    body: src.value, dirty, everTyped,
    sel: [src.selectionStart, src.selectionEnd], scroll: src.scrollTop,
    kind: curKind, pkind: pkind.value, rev: curRev, shown: pname.value,
    hist: viewingRev !== null, gone: deletedHere,
    ro: src.readOnly, grubRev, grubUnsure,
  });
  async function parkDoc(t) {
    const label = current || pname.value.trim() || 'this';
    await flushNoAsk();
    const mine = TAB_KINDS[t.kind].shows(t);
    if (dirty && !mine &&
        !(await askConfirm('discard unsaved changes to ' + label + '?', 'discard')))
      return false;
    if (mine && !writerSync() &&
        !(await askConfirm('the last edit to ' + label + ' could not be written. discard it?', 'discard')))
      return false;
    t.snap = mine ? snapNow() : null;
    if (mine) gGhostKeep(t);
    dirty = false;
    clearTimeout(autoTimer);
    return true;
  }
  const TAB_KINDS = {
    page: {
      icon: (t) => (linkOf(t.key) ? 'link' : 'doc'),
      label: (t) => {
        const k = tabKey(t);
        if (!k) return 'new page';
        if (linkOf(k)) return k;
        if (t.startRn && t.startRn.name === k && t.startRn.dname) return t.startRn.dname;
        return displayLeaf(k);
      },
      open: async (t) => {
        if (tabKey(t)) return openPage(tabKey(t), true, undefined, t.startRn);
        exitRev();
        newFile('', false);
        return true;
      },
      restore: (t, s) => {
        exitRev();
        if (!t.key) {
          newFile('', false);
          setOpen(null, { shown: s.shown,
            url: t.start ? '/apps/lattice/app?name=' + encodeURIComponent(t.start) : undefined });
          if (s.pkind) pkind.value = s.pkind;
          src.value = s.body;
          render();
          return;
        }
        exitGrub();
        if (mode === 'know') setMode('pages');
        setFolderCtx(t.key);
        const n = nodes.find((x) => x.page && x.path === t.key);
        applyPage(t.key, { body: s.body, kind: s.kind || s.pkind, rev: s.rev,
          share: (n && n.share) || 'private' }, true);
        if (!s.hist) { curRev = isRev(s.rev) ? s.rev : null; if (!s.dirty) shipText.set(t.key, s.body); }
        if (!CONTENT()) refreshPreview();
      },
      park: parkDoc,
      shows: showsLive,
      live: () => (!grubPath && mode !== 'know' && curFolder === null
        ? { key: current || '' } : null),
    },
    know: {
      icon: 'know',
      label: (t) => t.key ? t.key.split('/').pop() : 'new memory',
      open: async (t) => {
        if (t.key) return openKnow(t.key);
        setMode('know');
        return true;
      },
      restore: (t, s) => {
        if (mode !== 'know') setMode('know');
        if (!t.key) {
          setOpen(null, { shown: s.shown });
          src.value = s.body;
          render();
          return;
        }
        const e = knowEntry(t.key) || { tags: [] };
        applyKnow(t.key, { body: s.body, tags: e.tags,
          updated: s.dirty ? 'unsaved here' : e.updated || '' });
      },
      park: parkDoc,
      shows: showsLive,
      live: () => (!grubPath && mode === 'know' && knowFolder === null
        ? { key: current || '' } : null),
    },
    grub: {
      icon: 'file',
      label: (t) => {
        const pg = /\/page\/(.+)\/code$/.exec(t.key);
        const kn = t.ship && knowOf(t.key);
        const n = pg ? pg[1] : kn ? kn.key : t.key.split('/').pop();
        return t.ship ? t.ship + ': ' + n : n;
      },
      open: async (t) => {
        if (mode === 'know') setMode('pages');
        exitRev();
        return openGrub(t.key, t.ship);
      },
      restore: (t, s) => {
        if (mode === 'know') setMode('pages');
        exitRev();
        enterGrub(t.key, t.ship);
        src.value = s.body;
        src.readOnly = !!s.ro;
        if (typeof s.grubRev === 'number') grubRev = s.grubRev;
        grubUnsure = s.grubUnsure ?? null;
        if (s.pkind) pkind.value = s.pkind;
        curKind = s.kind;
        grubLoading = false;
        render();
        pname.dispatchEvent(new Event('input'));
        refreshPreview();
        if (s.dirty) st('unsaved, Ctrl+S to save');
      },
      park: parkDoc,
      shows: showsLive,
      live: () => (grubPath ? { key: grubPath, ship: grubShip } : null),
    },
  };


  const tabRec = (t) => ({ kind: t.kind, key: tabKey(t), ship: t.ship, pinned: t.pinned, read: t.read });
  const tabsSave = () => {
    try {
      localStorage.appTabs = JSON.stringify({
        v: 2,
        groups: groups.map((g) => ({ tabs: g.tabs.map(tabRec), active: g.tabs.indexOf(gFront(g)) })),
        focus: groups.indexOf(focusG),
        tree: splitSave(),
        tabs: tabs.map(tabRec),
        active: tabs.indexOf(activeTab),
      });
    } catch {}
  };
  const tabsChanged = () => { tabsSave(); paintTabs(); };

  let tabQ = Promise.resolve();
  let tabShown = 0;         // counts showTab calls, so a late landing knows it is late
  const tabSerial = (fn) => {
    const go = async () => {
      tabRunning++;
      try { return await fn(); } finally { tabRunning--; }
    };
    const run = tabQ.then(go, go);
    tabQ = run.catch(() => {});
    return run;
  };

  function showTab(t, { snapOk = false } = {}) {
    const k = TAB_KINDS[t.kind];
    const s = t.snap;
    t.snap = null;          // in front, the live editor is its state
    st('');
    const gen = ++tabShown;
    src.readOnly = false;   // a blank or a binary grub left it locked
    openNext();             // an open still loading for the tab left behind may not land
    shipDoc = null;         // the ship's render kept for ghostPaint was the last tab's
    const quick = snapOk && !!s && !s.hist && !!t.key && (t.kind === 'page' || t.kind === 'know');
    if (s && (s.dirty || (!t.key && s.shown) || quick)) {
      tabLoading = null;
      tabNav++;
      try {
        k.restore(t, s);
        dirty = s.dirty;
        everTyped = s.everTyped;
        clearTimeout(autoTimer);
        if (dirty) autoTimer = setTimeout(autosave, 2000);
        tabCaret(s);
      } finally { tabNav--; }
      paintTabs();
      tabSeen(t);
      if (quick && !s.dirty) refreshOpen();
      return Promise.resolve(true);
    }
    tabLoading = t;
    const settle = () => { if (gen === tabShown && tabLoading === t) tabLoading = null; };
    let p;
    try { p = Promise.resolve(k.open(t)); } catch (e) { p = Promise.reject(e); }
    return p.then((ok) => {
      settle();
      if (activeTab !== t || gen !== tabShown) return ok;
      if (ok === false && !k.shows(t)) tabBlank(t);
      else if (!k.shows(t)) tabFollow();   // something else opened over it
      else if (s && !dirty) tabCaret(s);
      if (ok !== false && k.shows(t)) tabSeen(t);
      paintTabs();
      return ok;
    }, (e) => { settle(); throw e; });
  }
  const tabCaret = (s) => {
    try { src.setSelectionRange(s.sel[0], s.sel[1]); } catch {}
    src.scrollTop = s.scroll;
    sync();
  };
  const tabPend = (name, rn) => {
    const t = activeTab;
    if (!t || t.kind !== 'page' || tabKey(t) !== name) return false;
    t.key = '';
    t.start = name;
    t.startRn = rn || t.startRn || null;
    return true;
  };
  function tabStart(name, rn) {
    if (!tabPend(name, rn)) return false;
    activeTab.read = false;
    startNamed(name, activeTab.startRn);
    history.replaceState(null, '', '/apps/lattice/app?name=' + encodeURIComponent(name));
    tabsChanged();
    return true;
  }
  function tabBlank(t) {
    tabNav++;
    try {
      exitGrub();
      setOpen(null, { shown: TAB_KINDS[t.kind].label(t), readOnly: true });
      src.value = '';
      src.readOnly = true;
      dirty = false;
      render();
      prevBlank();
    } finally { tabNav--; }
  }

  async function tabTo(t) {
    const g = groupOf(t);
    if (g && g !== focusG && !(await gTo(g))) return false;
    const from = activeTab;
    if (from === t) {
      if (!TAB_KINDS[t.kind].shows(t) && tabLoading !== t) showTab(t);
      return;
    }
    if (from && tabs.includes(from) && (await TAB_KINDS[from.kind].park(from)) === false)
      return false;
    activeTab = t;
    tabsChanged();
    showTab(t);
  }

  function gRelease() {
    const t = activeTab;
    if (!t) return true;
    const k = TAB_KINDS[t.kind];
    if (!k.live) return true;          // a tool stays in its own group's host
    const mine = k.shows(t);
    if (dirty && !mine) return false;
    if (saving && !t.key) return false;
    if (dirty && mine && !t.key && t.kind === 'page') return false;
    if (mine && !writerSync()) return false;
    if (mine) { t.snap = snapNow(); gGhostKeep(t); }
    dirty = false;
    clearTimeout(autoTimer);
    openNext();                        // an open in flight lands nowhere now
    if (tabLoading === t) tabLoading = null;
    if (t.snap && t.snap.dirty) saveParked(t);
    return true;
  }
  function gTake(g) {
    if (focusG && groups.includes(focusG)) focusG.active = activeTab;
    focusG = g;
    tabs = g.tabs;
    activeTab = g.active && g.tabs.includes(g.active) ? g.active : g.tabs[0] || null;
    if (!activeTab) { activeTab = mkTab('page', ''); tabs.push(activeTab); }
    g.active = activeTab;
    splitPaint();
    tabsChanged();
    showTab(activeTab, { snapOk: true });
    rpSoon();
  }
  async function gTo(g) {
    if (g === focusG) return true;
    if (!gRelease()) {
      const t = activeTab;
      if ((await TAB_KINDS[t.kind].park(t)) === false) return false;
    }
    gTake(g);
    return true;
  }
  function gFocus(g) {
    if (!g || g === focusG || !groups.includes(g)) return true;
    if (!tabRunning && gRelease()) { gTake(g); return true; }
    tabSerial(() => gTo(g));
    return false;
  }
  function gDropTab(x) {
    const g = groupOf(x);
    if (!g) return;
    const i = g.tabs.indexOf(x);
    g.tabs.splice(i, 1);
    if (g === focusG) return;
    if (!g.tabs.length) { gDrop(g); return; }
    if (g.active === x) g.active = g.tabs[i] || g.tabs[i - 1];
  }
  const gMove = (t, g, at = null) => tabSerial(async () => {
    const from = groupOf(t);
    if (!from || !groups.includes(g)) return false;
    if (from === g) {
      const i = g.tabs.indexOf(t);
      let j = at === null ? g.tabs.length : at;
      g.tabs.splice(i, 1);
      if (j > i) j--;
      g.tabs.splice(Math.max(0, Math.min(j, g.tabs.length)), 0, t);
      tabsChanged();
      return true;
    }
    if (t === activeTab && !gRelease()
      && (await TAB_KINDS[t.kind].park(t)) === false) return false;
    const i = from.tabs.indexOf(t);
    from.tabs.splice(i, 1);
    if (gFront(from) === t) {
      const next = from.tabs[i] || from.tabs[i - 1] || null;
      from.active = next;
      if (from === focusG) activeTab = next;   // parked, not shown: nothing is live
    }
    const j = at === null ? g.tabs.length : Math.max(0, Math.min(at, g.tabs.length));
    g.tabs.splice(j, 0, t);
    if (!from.tabs.length) gDrop(from);
    if (g === focusG) return (await tabTo(t)) !== false;
    g.active = t;
    if (groups.includes(focusG) && focusG.tabs.length && !gRelease()
      && (await TAB_KINDS[activeTab.kind].park(activeTab)) === false) {
      tabsChanged();
      splitPaint();
      return false;
    }
    gTake(g);
    return true;
  });

  function openIn(kind, key, { ev, ship, newTab, rn } = {}) {
    if (kind === 'page' && !ship && key && !linkOf(key) && !validName(key)) {
      const w = wikiTarget(key);
      if (w) { key = w.name; if (!rn && (w.dname || w.dnames)) rn = w; }
    }
    return tabSerial(async () => {
      const want = { kind, key, ship: ship || null };
      const hit = key ? allTabs().find((t) => sameDoc(t, want)
        || (kind === 'page' && !ship && !t.key && t.start === key)) : null;
      if (hit) return tabTo(hit);
      const fresh = newTab || (ev && (ev.ctrlKey || ev.metaKey || ev.button === 1))
        || !activeTab || activeTab.pinned;
      if (fresh) {
        const carryRead = !!(key && TAB_KINDS[kind] && TAB_KINDS[kind].live
          && activeTab && activeTab.read);
        const t = mkTab(kind, key, ship, { read: carryRead });
        if (rn) t.startRn = rn;
        tabs.splice(activeTab ? tabs.indexOf(activeTab) + 1 : tabs.length, 0, t);
        if ((await tabTo(t)) === false) { tabs.splice(tabs.indexOf(t), 1); tabsChanged(); return false; }
        return;
      }
      if (!(await guardDirty())) return false;
      dirty = false;
      const t = activeTab;
      if (tabKey(t)) { t.back.push(tabEnc(t)); t.fwd = []; }
      retarget(t, want);
      if (!key) t.read = false;
      if (rn) t.startRn = rn;
      t.snap = null;
      tabsChanged();
      showTab(t);
    });
  }
  const switchTab = (id) => tabSerial(async () => {
    const t = allTabs().find((x) => x.id === id);
    return t ? tabTo(t) : false;
  });
  const closeTab = (id) => tabSerial(async () => {
    const t = allTabs().find((x) => x.id === id);
    if (!t) return false;
    const g = groupOf(t);
    const k0 = TAB_KINDS[t.kind];
    if (g !== focusG && !(t.snap && t.snap.dirty) && !(k0.held && k0.held(t))) {
      const i = g.tabs.indexOf(t);
      g.tabs.splice(i, 1);
      if (!g.tabs.length) gDrop(g);
      else if (g.active === t) g.active = g.tabs[i] || g.tabs[i - 1];
      tabsChanged();
      return true;
    }
    if (g !== focusG && !(await gTo(g))) return false;
    if (t !== activeTab && t.snap && t.snap.dirty && (await tabTo(t)) === false) return false;
    const k = TAB_KINDS[t.kind];
    if (k.held && k.held(t)) {
      if (t !== activeTab && (await tabTo(t)) === false) return false;
      if (!(await askConfirm('discard what you typed in ' + k.label(t) + '?', 'discard'))) return false;
    }
    if (t === activeTab) {
      if (!(await guardDirty())) return false;
      dirty = false;
      clearTimeout(autoTimer);
    }
    const i = tabs.indexOf(t);
    tabs.splice(i, 1);
    if (t !== activeTab) { tabsChanged(); return true; }
    activeTab = null;
    let next = tabs[i] || tabs[i - 1];
    if (!next && groups.length > 1) {
      const nb = gNeighbor(focusG);
      gDrop(focusG);
      gTake(nb);
      return true;
    }
    if (!next) { next = mkTab('page', ''); tabs.push(next); }
    activeTab = next;
    tabsChanged();
    showTab(next);
    return true;
  });
  const tabStep = (from, to) => tabSerial(async () => {
    const t = activeTab;
    if (!t || !t[from].length) return;
    if (!(await guardDirty())) return;
    dirty = false;
    const d = tabDec(t[from].pop());
    const twin = d.key && allTabs().find((x) => x !== t && sameDoc(x, d));
    if (twin) { tabsChanged(); return tabTo(twin); }
    if (tabKey(t)) t[to].push(tabEnc(t));
    retarget(t, d);
    t.snap = null;
    tabsChanged();
    showTab(t);
  });
  const tabBack = () => tabStep('back', 'fwd');
  const tabFwd = () => tabStep('fwd', 'back');
  const tabCycle = (dir) => {
    if (tabs.length < 2) return;
    const i = tabs.indexOf(activeTab);
    switchTab(tabs[(i + dir + tabs.length) % tabs.length].id);
  };
  const tabNew = () => newBlank({ newTab: true });
  const docTab = async () => {
    if (docFront()) return true;
    await openIn('page', '', { newTab: true });
    return docFront() && !!activeTab && activeTab.kind === 'page' && !activeTab.key;
  };

  function tabFollow() {
    if (tabNav || !activeTab) return;
    const t = activeTab;
    if (!TAB_KINDS[t.kind].live) return;
    if (tabLoading === t) {
      if (TAB_KINDS[t.kind].shows(t)) { tabLoading = null; tabSeen(t); }
      return;
    }
    const d = liveDoc();
    if (!d || sameDoc(t, d)) return;
    if (t.key) { t.back.push(tabEnc(t)); t.fwd = []; }
    retarget(t, d);
    t.snap = null;
    const twin = d.key && allTabs().find((x) => x !== t && sameDoc(x, d) && !(x.snap && x.snap.dirty));
    if (twin) gDropTab(twin);
    tabsChanged();
    tabSeen(t);              // opened in place: a new page's create, a link
  }
  function tabAdopt(own, name) {
    const trim = (v) => v.trim().replace(/^\/+|\/+$/g, '');
    const t = allTabs().find((x) => x.id === own.tab);
    if (!t || t.kind !== 'page' || t.key) return false;
    if (t === activeTab)
      return showsLive(t) && current === null && trim(pname.value) === own.name;
    if (!t.snap || trim(t.snap.shown || '') !== own.name) return false;
    t.key = name;
    t.snap.shown = name;
    tabsChanged();
    return false;
  }
  function tabsRemap(kind, from, to) {
    for (const t of allTabs()) {
      if (t.kind !== kind || !t.key) continue;
      if (t.key === from) t.key = to;
      else if (t.key.startsWith(from + '/')) t.key = to + t.key.slice(from.length);
    }
    tabsChanged();
    recentsPut(recentsGet().map((r) => (r.kind !== kind ? r
      : r.key === from ? { kind, key: to }
      : r.key.startsWith(from + '/') ? { kind, key: to + r.key.slice(from.length) } : r)));
  }
  function remapMovedPath(p, oldPath, newPath) {
    if (p === oldPath) return newPath;
    if (oldPath.endsWith('/dir-index') && newPath.endsWith('/dir-index')) {
      const od = oldPath.slice(0, -'/dir-index'.length);
      const nd = newPath.slice(0, -'/dir-index'.length);
      if (p.startsWith(od + '/')) return nd + p.slice(od.length);
    }
    return null;
  }
  function tabsRemapGrub(ship, oldPath, newPath) {
    let hit = false;
    for (const t of allTabs()) {
      if (t.kind !== 'grub' || t.ship !== ship || !t.key) continue;
      const np = remapMovedPath(t.key, oldPath, newPath);
      if (np) { t.key = np; hit = true; }
    }
    if (hit) tabsChanged();
  }

  function recentsGet() {
    let v = null;
    try { v = JSON.parse(localStorage.latRecents || '[]'); } catch {}
    return Array.isArray(v) ? v.filter((r) => r && (r.kind === 'page' || r.kind === 'know')
      && typeof r.key === 'string' && r.key) : [];
  }
  function recentsPut(list) {
    const out = [];
    for (const r of list)
      if (out.length < 30 && !out.some((x) => x.kind === r.kind && x.key === r.key)) out.push(r);
    try { localStorage.latRecents = JSON.stringify(out); } catch {}
  }
  function noteRecent(kind, key) {
    if ((kind === 'page' || kind === 'know') && key) recentsPut([{ kind, key }, ...recentsGet()]);
  }
  function recentsDrop(kind, path) {
    recentsPut(recentsGet().filter((r) => r.kind !== kind
      || (r.key !== path && !(kind === 'page' && r.key.startsWith(path + '/')))));
  }
  function tabSeen(t) { if (!t.ship) noteRecent(t.kind, t.key); }
  function tabLanded(kind, name, sent, rev, ship = null) {
    for (const t of allTabs()) {
      if (t.kind !== kind || t.key !== name || (t.ship || null) !== ship || !t.snap) continue;
      if (t.snap.body === sent && t.snap.dirty) t.snap.dirty = false;
      if (isRev(rev)) {
        if (kind === 'grub') t.snap.grubRev = rev;
        else t.snap.rev = rev;
      }
      if (kind === 'grub' && t.snap.grubUnsure === sent) t.snap.grubUnsure = null;
    }
  }
  function tabGrubUnsure(name, ship, sent) {
    for (const t of allTabs()) {
      if (t.kind !== 'grub' || t.key !== name || (t.ship || null) !== (ship || null) || !t.snap) continue;
      t.snap.grubUnsure = sent;
    }
  }

  function tabsBoot() {
    let saved = null;
    try { saved = JSON.parse(localStorage.appTabs || 'null'); } catch {}
    if (!saved || typeof saved !== 'object') saved = null;
    const lists = saved && Array.isArray(saved.groups) && saved.groups.length ? saved.groups
      : saved && Array.isArray(saved.tabs) ? [{ tabs: saved.tabs, active: saved.active }] : [];
    const seen = [];
    let made = lists.map((e) => {
      const g = mkGroup();
      for (const r of (e && Array.isArray(e.tabs) ? e.tabs : [])) {
        if (!r || !TAB_KINDS[r.kind] || typeof r.key !== 'string') continue;
        if (r.ship != null && typeof r.ship !== 'string') continue;
        if (r.key && seen.some((t) => sameDoc(t, r))) continue;
        const t = mkTab(r.kind, r.key, r.ship, { pinned: r.pinned === true, read: r.read === true });
        g.tabs.push(t);
        seen.push(t);
      }
      g.active = (e && Number.isInteger(e.active) && g.tabs[e.active]) || g.tabs[0] || null;
      return g;
    });
    let fi = saved && Number.isInteger(saved.focus) && made[saved.focus] ? saved.focus : 0;
    if (made.length > 1 && (made.some((g) => !g.tabs.length) || !splitLoad(saved.tree, made))) {
      const one = mkGroup();
      one.tabs = made.flatMap((g) => g.tabs);
      one.active = (made[fi] && made[fi].active) || one.tabs[0] || null;
      made = [one];
      fi = 0;
    }
    if (!made.length) made = [mkGroup()];
    if (made.length === 1) splitLoad(0, made);
    for (const g of made) gAdd(g);
    focusG = made[fi];
    tabs = focusG.tabs;
    activeTab = focusG.active;
    let bootRn = null;
    let qName = qs.get('name');
    if (qName && !qs.get('grub') && qs.get('view') !== 'know') {
      const w = wikiTarget(qName);
      if (w) {
        qName = w.name;
        if (w.dname || w.dnames) bootRn = w;
      }
      const qd = qs.get('dname') || '', qds = qs.get('dnames') || '';
      if (!bootRn && (qd || qds) && validName(qName)) bootRn = { name: qName, dname: qd, dnames: qds };
    }
    const want = qs.get('grub') ? { kind: 'grub', key: qs.get('grub'), ship: qs.get('ship') || null }
      : qs.get('view') === 'know' ? { kind: 'know', key: (qs.get('key') || qs.get('name') || '').replace(/^\/+/, ''), ship: null }
      : qName ? { kind: 'page', key: qName, ship: null } : null;
    if (want) {
      const prevActive = activeTab;
      const fromRead = !!(prevActive && prevActive.read && want.key);
      const hit = prevActive && sameDoc(prevActive, want) ? prevActive
        : allTabs().find((t) => sameDoc(t, want));
      if (hit) {
        focusG = groupOf(hit);
        tabs = focusG.tabs;
        activeTab = hit;
      } else {
        const t = mkTab(want.kind, want.key, want.ship, { read: fromRead });
        tabs.splice(activeTab ? tabs.indexOf(activeTab) + 1 : 0, 0, t);
        activeTab = t;
      }
      if (bootRn && activeTab.kind === 'page') activeTab.startRn = bootRn;
    }
    const fresh = !activeTab && allTabs().length === 0;
    if (!activeTab) { activeTab = mkTab('page', ''); tabs.push(activeTab); }
    focusG.active = activeTab;
    splitPaint();
    tabsChanged();
    return { tab: activeTab, fresh };
  }
  const tabShowBoot = (t) => tabSerial(() => showTab(t));

  function paintStrip(g) {
    const front = gFront(g);
    g.list.textContent = '';
    for (const t of g.tabs) {
      const k = TAB_KINDS[t.kind];
      const name = k.label(t);
      const w = document.createElement('div');
      w.setAttribute('role', 'presentation');
      w.draggable = true;
      w.dataset.id = t.id;
      const b = document.createElement('button');
      b.type = 'button';
      for (const [el, base] of [[w, 'dtw'], [b, 'dtab']])
        el.className = base + (t === front ? ' on' : '') + (t.pinned ? ' pinned' : '');
      b.setAttribute('role', 'tab');
      b.setAttribute('aria-selected', t === front ? 'true' : 'false');
      b.dataset.id = t.id;
      b.dataset.kind = t.kind;
      b.dataset.key = t.key;
      if (t.kind === 'tool' && frameSlow(t.key)) b.classList.add('lload');
      b.title = (t.ship ? t.ship + ' ' : '') + (tabKey(t) || name);
      b.innerHTML = ico(t.pinned ? 'pin' : typeof k.icon === 'function' ? k.icon(t) : k.icon)
        + '<span class="dtn"></span>'
        + '<span class="dtdot" aria-hidden="true"></span>';
      fitName(b.querySelector('.dtn'), name);
      b.onclick = () => switchTab(t.id);
      const x = tip(document.createElement('button'), 'Close ' + name);
      x.type = 'button';
      x.className = 'dtx';
      x.innerHTML = ico('x');
      x.onclick = () => closeTab(t.id);
      w.onmousedown = (e) => { if (e.button === 1) e.preventDefault(); };
      w.onauxclick = (e) => { if (e.button === 1) { e.preventDefault(); closeTab(t.id); } };
      w.oncontextmenu = (e) => { e.preventDefault(); tabMenu(t, e.clientX, e.clientY); };
      w.append(b, x);
      g.list.append(w);
    }
    if (!g.scrollRaf) g.scrollRaf = requestAnimationFrame(() => {
      g.scrollRaf = 0;
      const on = g.list.querySelector('.dtw.on');
      if (on) on.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    });
  }
  function paintTabs() {
    for (const g of groups) paintStrip(g);
    paintTabDirty();
    if (!focusG) return;
    paintHead();   // the header under the strip (23-tabhead.js)
    gPaintAll();   // the other groups' parked fronts (28-splits.js)
    document.dispatchEvent(new Event('lat-tabs'));
  }
  function paintTabDirty() {
    for (const g of groups) {
      for (const w of g.list.children) {
        const b = w.firstChild;
        const t = g.tabs.find((x) => x.id === b.dataset.id);
        const on = !!t && (t === activeTab ? dirty === true : !!(t.snap && t.snap.dirty));
        w.classList.toggle('dirty', on);
        b.classList.toggle('dirty', on);
      }
    }
  }
  setInterval(paintTabDirty, 400);
  clickAction('tabnew', 'New page in a new tab', 'Tab strip');

  let tabMenuEl = null;
  const tabMenuClose = () => { if (tabMenuEl) { tabMenuEl.remove(); tabMenuEl = null; } };
  function tabMenu(t, x, y) {
    tabMenuClose();
    const m = document.createElement('div');
    m.className = 'dtmenu';
    m.setAttribute('role', 'menu');
    const item = (label, run, why) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.setAttribute('role', 'menuitem');
      b.textContent = label;
      if (why) { b.disabled = true; b.title = why; }
      b.onclick = () => { tabMenuClose(); run(); };
      m.append(b);
    };
    const g = groupOf(t);
    item(t.pinned ? 'Unpin' : 'Pin', () => { t.pinned = !t.pinned; tabsChanged(); });
    item('Close', () => closeTab(t.id));
    item('Close others', async () => {
      for (const o of g.tabs.filter((x) => x !== t)) await closeTab(o.id);
    });
    item('Move to new group right', () => gSplitWith(g, 'r', t), splitWhy(g, 'r'));
    item('Move to new group below', () => gSplitWith(g, 'd', t), splitWhy(g, 'd'));
    m.style.left = x + 'px';
    m.style.top = y + 'px';
    document.body.append(m);
    tabMenuEl = m;
    m.querySelector('button').focus();
  }
  addEventListener('mousedown', (e) => {
    if (tabMenuEl && !tabMenuEl.contains(e.target)) tabMenuClose();
  }, true);
  addEventListener('keydown', (e) => {
    if (tabMenuEl && e.key === 'Escape') { tabMenuClose(); return; }
    const mod = e.ctrlKey || e.metaKey;
    if (mod && !e.shiftKey && !e.altKey && (e.key === 'w' || e.key === 'W')) {
      e.preventDefault();
      if (activeTab) closeTab(activeTab.id);
    } else if (e.ctrlKey && e.key === 'Tab') {
      e.preventDefault();
      tabCycle(e.shiftKey ? -1 : 1);
    } else if (e.altKey && !mod && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')
      && !(e.target.closest && e.target.closest('input, textarea, select, [contenteditable]'))) {
      e.preventDefault();
      if (e.key === 'ArrowLeft') tabBack(); else tabFwd();
    }
  });
  const tabLink = (el, kind, key, opts = {}) => {
    const go = (e) => { e.preventDefault(); openIn(kind, key, { ...opts, ev: e }); };
    el.onclick = go;
    el.onauxclick = (e) => { if (e.button === 1) go(e); };
  };

  window.latTabs = {
    openIn, switchTab, closeTab, tabBack, tabFwd,
    list: () => tabs.map(({ id, kind, key, ship, pinned }) => ({ id, kind, key, ship, pinned })),
    state: () => ({
      tabs: tabs.map(({ id, kind, key, ship, pinned, read, snap }) =>
        ({ id, kind, key, ship, pinned, read: !!read, dirty: !!(snap && snap.dirty) })),
      active: tabs.indexOf(activeTab),
      shows: !!activeTab && TAB_KINDS[activeTab.kind].shows(activeTab),
    }),
    groups: () => groups.map((g) => ({
      id: g.id,
      focus: g === focusG,
      active: g.tabs.indexOf(gFront(g)),
      tabs: g.tabs.map((t) => ({ id: t.id, kind: t.kind, key: t.key,
        dirty: t === activeTab ? dirty === true : !!(t.snap && t.snap.dirty) })),
    })),
    focus: (i) => gFocus(groups[i]),
    move: (id, i, at = null) => {
      const t = allTabs().find((x) => x.id === id);
      return t && groups[i] ? gMove(t, groups[i], at) : Promise.resolve(false);
    },
  };

// ── src/22-listedit.js ────────────────────────────────────────────────────
  const listEnter = (value, selStart, selEnd, flavor) => {
    const TAB = 4;
    const width = (s) => s.replace(/\t/g, ' '.repeat(TAB)).length;
    const ITEM = /^([ \t]*)(?:([-*+])|(\d+)([.)]))([ \t]+)(\[[ xX]\][ \t]+)?/;
    const parse = (ln) => {
      const m = ln.match(ITEM);
      if (!m) return null;
      return {
        len: m[0].length, indent: m[1], bullet: m[2] || '',
        num: m[3] ? parseInt(m[3], 10) : null, delim: m[4] || '',
        gap: m[5], task: m[6] || '', w: width(m[1]),
      };
    };
    const before = value.slice(0, selStart);
    const fences = before.match(/^[ \t]*(?:```|~~~)/gm);
    if (fences && fences.length % 2 === 1) return null;

    if (flavor === 'gmi') {
      const gLineStart = before.lastIndexOf('\n') + 1;
      let gLineEnd = value.indexOf('\n', selEnd);
      if (gLineEnd === -1) gLineEnd = value.length;
      const g = value.slice(gLineStart, gLineEnd).match(/^\* +/);
      if (!g) return null;
      if (selStart < gLineStart + g[0].length) return null;   // caret in the marker
      if (!value.slice(gLineStart, gLineEnd).slice(g[0].length).trim()) {
        return { from: gLineStart, to: gLineEnd, text: '', caret: gLineStart };
      }
      const gText = '\n' + g[0];
      return { from: selStart, to: selEnd, text: gText, caret: selStart + gText.length };
    }

    const lineStart = before.lastIndexOf('\n') + 1;
    let lineEnd = value.indexOf('\n', selEnd);
    if (lineEnd === -1) lineEnd = value.length;
    const cur = parse(value.slice(lineStart, lineEnd));
    if (!cur) return null;
    if (selStart < lineStart + cur.len) return null;

    const lines = value.split('\n');
    const curIdx = before.split('\n').length - 1;

    let lastIdx = curIdx;
    for (let i = curIdx + 1; i < lines.length; i++) {
      const ln = lines[i];
      if (!ln.trim()) continue;                 // blank: might be a loose list
      const p = parse(ln);
      const lead = width(ln.match(/^[ \t]*/)[0]);
      if (!p && lead <= cur.w) break;           // ordinary paragraph, list over
      if (p && p.w < cur.w) break;              // stepped out to a parent level
      lastIdx = i;
    }

    const content = value.slice(lineStart, lineEnd).slice(cur.len);
    if (!content.trim()) {
      for (let i = curIdx - 1; i >= 0 && cur.w > 0; i--) {
        const p = parse(lines[i]);
        if (!p || p.w >= cur.w) continue;
        const marker = p.bullet
          ? p.bullet + ' '
          : String((p.num || 0) + 1) + p.delim + ' ';
        const text = p.indent + marker + (p.task ? '[ ] ' : '');
        return { from: lineStart, to: lineEnd, text, caret: lineStart + text.length };
      }
      return { from: lineStart, to: lineEnd, text: '', caret: lineStart };
    }

    if (cur.bullet) {
      const text = '\n' + cur.indent + cur.bullet + cur.gap + (cur.task ? '[ ] ' : '');
      return { from: selStart, to: selEnd, text, caret: selStart + text.length };
    }

    const sibs = [];
    for (let i = curIdx; i >= 0; i--) {
      const p = parse(lines[i]);
      if (!p) { if (lines[i].trim() && width(lines[i].match(/^[ \t]*/)[0]) <= cur.w) break; continue; }
      if (p.w < cur.w) break;
      if (p.w === cur.w) { if (!p.num) break; sibs.unshift(p.num); }
    }
    for (let i = curIdx + 1; i <= lastIdx; i++) {
      const p = parse(lines[i]);
      if (!p) continue;
      if (p.w === cur.w) { if (!p.num) break; sibs.push(p.num); }
    }
    const lazy = sibs.length > 1 && sibs.every((n) => n === sibs[0]);
    const nextNum = lazy ? cur.num : cur.num + 1;
    const marker = cur.indent + nextNum + cur.delim + cur.gap + (cur.task ? '[ ] ' : '');

    const blockEnd = Math.max(selEnd, lines.slice(0, lastIdx + 1).join('\n').length);
    const tail = value.slice(selEnd, blockEnd).split('\n');
    if (!lazy) {
      let n = nextNum;
      for (let i = 1; i < tail.length; i++) {
        const p = parse(tail[i]);
        if (!p) continue;
        if (p.w < cur.w) break;
        if (p.w > cur.w) continue;              // a sub-list numbers itself
        if (!p.num) break;                      // marker changed, new list
        n += 1;
        tail[i] = p.indent + n + p.delim + p.gap + p.task + tail[i].slice(p.len);
      }
    }
    const text = '\n' + marker + tail.join('\n');
    return { from: selStart, to: blockEnd, text, caret: selStart + 1 + marker.length };
  };

  const listTab = (value, selStart, selEnd, flavor, dir) => {
    if (flavor === 'gmi') return null;
    const ITEM = /^([ \t]*)(?:([-*+])|(\d+)([.)]))([ \t]+)/;
    const lineStart = value.slice(0, selStart).lastIndexOf('\n') + 1;
    const fences = value.slice(0, lineStart).match(/^[ \t]*(?:```|~~~)/gm);
    if (fences && fences.length % 2 === 1) return null;

    const effEnd = selEnd > selStart && value[selEnd - 1] === '\n' ? selEnd - 1 : selEnd;
    let spanEnd = value.indexOf('\n', Math.max(effEnd, selStart));
    if (spanEnd === -1) spanEnd = value.length;
    const span = value.slice(lineStart, spanEnd).split('\n');

    if (!span.some((ln) => ITEM.test(ln))) return null;

    let firstDelta = 0;   // how the FIRST line's start moved, for the caret
    const out = span.map((ln, i) => {
      if (!ITEM.test(ln)) return ln;
      if (dir > 0) {
        if (i === 0) firstDelta = 2;
        return '  ' + ln;
      }
      const cut = ln.startsWith('\t') ? 1 : Math.min(2, (ln.match(/^ */) || [''])[0].length);
      if (i === 0) firstDelta = -cut;
      return ln.slice(cut);
    });
    const text = out.join('\n');
    if (text === value.slice(lineStart, spanEnd)) return null;   // nothing to take out

    if (selStart === selEnd) {
      const caret = Math.max(lineStart, selStart + firstDelta);
      return { from: lineStart, to: spanEnd, text, caret };
    }
    return { from: lineStart, to: spanEnd, text, caret: lineStart, caretEnd: lineStart + text.length };
  };

// ── src/23-tabhead.js ─────────────────────────────────────────────────────

  const KINDS = ['md', 'gmi', 'html', 'text', 'js', 'css', 'tex', 'fodt', 'fods', 'geojson', 'scad', 'hoon'];
  const tabHead = document.createElement('div');
  tabHead.id = 'tabhead';
  tabHead.className = 'tabhead';
  tabHead.innerHTML =
    sbtn('id="tback" data-action="tback"', 'left', 'Back', 'Alt+Left') +
    sbtn('id="tfwd" data-action="tfwd"', 'right', 'Forward', 'Alt+Right') +
    '<button type="button" id="tpath" class="tpath" data-action="tpath"></button>' +
    '<div id="tread" class="tread" role="group" aria-label="Edit or Read">' +
      '<button type="button" data-r="0" data-action="edit">' + ico('pen') + '<span>Edit</span></button>' +
      '<button type="button" data-r="1" data-action="read">' + ico('eye') + '<span>Read</span></button>' +
    '</div>' +
    sbtn('id="save"', 'save', 'Save', 'Ctrl+S') +
    sbtn('id="tmenu" data-action="tmenu" aria-haspopup="menu"', 'dots', 'Page menu') +
    `<span id="tholder" hidden>
  <input id="pname" autocomplete="off" spellcheck="false">
  <select id="pkind">${KINDS.map((k) => `<option value="${k}">${docTypeLabel(k)}</option>`).join('')}</select>
  <!-- LaTeX conversion runs on the user's own machine (71-latex.js); the
       page menu's Convert to HTML clicks this -->
  <button type="button" id="texconv" hidden>convert to html</button>
</span>`;
  $('docarea').before(tabHead);
  pname = $('pname'); pkind = $('pkind');
  for (const b of $('tread').children) {
    b.title = 'Edit / Read (Ctrl+E)';
    b.setAttribute('aria-label', b.textContent);
  }
  $('tback').onclick = () => tabBack();
  $('tfwd').onclick = () => tabFwd();
  let titleEditEl = null;
  let titleEditTab = null;
  let titleEditCancel = null;
  let titleEditSame = null;
  function titleEditClose(refocus = false) {
    if (!titleEditEl) return;
    titleEditEl.remove();
    titleEditEl = null;
    titleEditTab = null;
    titleEditCancel = null;
    titleEditSame = null;
    const p = $('tpath');
    p.hidden = false;
    if (refocus && p.isConnected) p.focus();
  }
  function startTitleEdit() {
    if (!docFront() || grubPath || viewingRev !== null) return;
    if (current && mode !== 'know' && linkOf(current)) return;
    const isFolder = curFolder !== null;
    const isUnsaved = !current && !isFolder && nameable();
    const isKnow = mode === 'know' && !!current;
    if (!isFolder && !isUnsaved && !current) return;
    if (titleEditEl) return;
    const t = activeTab;
    const origCurrent = current;
    const origFolder = curFolder;
    const origMode = mode;
    const origGrub = grubPath;
    const origSeq = typeof openSeq === 'number' ? openSeq : null;
    const sameDoc = () => {
      if (activeTab !== t || grubPath !== origGrub || mode !== origMode || viewingRev !== null) return false;
      if (origSeq !== null && openSeq !== origSeq) return false;
      if (isFolder) return curFolder === origFolder;
      if (isUnsaved) return curFolder === null && (current === null || origSeq !== null);
      return curFolder === null && current === origCurrent;
    };
    const p = $('tpath');
    const fullShown = isUnsaved
      ? ((pname.value || '').trim() ? displayPath(pname.value.trim()) : '')
      : isKnow ? origCurrent : displayPath(isFolder ? origFolder : origCurrent);
    const cut = fullShown.lastIndexOf('/');
    const dir = cut > 0 ? fullShown.slice(0, cut) : '';
    const leaf = cut >= 0 ? fullShown.slice(cut + 1) : fullShown;
    if (isUnsaved) clearTimeout(autoTimer);
    const wrap = document.createElement('span');
    wrap.id = 'tpath-edit';
    wrap.className = 'tpathed';
    if (dir) {
      const pre = document.createElement('span');
      pre.className = 'tdir';
      pre.textContent = dir + '/';
      wrap.append(pre);
    }
    const inp = document.createElement('input');
    inp.id = 'tpath-in';
    inp.className = 'tpath-in';
    inp.type = 'text';
    inp.autocomplete = 'off';
    inp.spellcheck = false;
    inp.value = leaf;
    inp.placeholder = isFolder ? 'Folder name' : 'Untitled ' + docType(pkind.value).name.split(' / ')[0];
    inp.setAttribute('aria-label', isFolder ? 'Folder name' : 'Document title');
    wrap.append(inp);
    let done = false;
    const cancel = (refocus = true) => {
      if (done) return;
      done = true;
      titleEditClose(refocus);
      if (isUnsaved && dirty && sameDoc()) autosave();
    };
    const commit = async () => {
      if (done) return;
      done = true;
      const rawTrim = inp.value.trim();
      const rooted = rawTrim.startsWith('/');
      const raw = normPath(rawTrim);
      titleEditClose(false);
      if (!sameDoc()) return;
      if (!raw || (!rooted && raw === leaf)) {
        if (isUnsaved && dirty && sameDoc()) autosave();
        return;
      }
      const typed = rooted || raw.includes('/') ? raw : (dir ? dir + '/' + raw : raw);
      const rn = realName(typed);
      if (!rn) {
        st(NO_NAME, false);
        if (isUnsaved && dirty && sameDoc()) autosave();
        return;
      }
      if (isUnsaved) {
        await nameFirstApply(t, rn);
      } else if (isFolder) {
        if (rn.name !== origFolder || !sameDnames(origFolder, rn)) await renameFolderTo(origFolder, rn);
      } else if (isKnow) {
        if (rn.name !== origCurrent) await renameKnowTo(origCurrent, rn.name);
      } else {
        const from = origCurrent;
        if (rn.name === from && sameDnames(from, rn)) return;
        const mv = await movePage(from, rn.name, rn);
        if (mv) {
          const sameDir = (from.includes('/') ? from.slice(0, from.lastIndexOf('/')) : '')
            === (rn.name.includes('/') ? rn.name.slice(0, rn.name.lastIndexOf('/')) : '');
          st((sameDir ? 'renamed to ' : 'moved to ') + (rn.dname || rn.name) + (mv.offline ? ' offline' : ''));
          if (mode !== 'know' && !grubPath && (current === from || current === rn.name)) openPage(rn.name);
        }
      }
    };
    inp.onkeydown = (e) => {
      if (e.key === 'Enter') { e.preventDefault(); commit(); }
      else if (e.key === 'Escape') { e.preventDefault(); cancel(true); }
    };
    inp.onblur = () => commit();
    p.hidden = true;
    p.after(wrap);
    titleEditEl = wrap;
    titleEditTab = t;
    titleEditCancel = cancel;
    titleEditSame = sameDoc;
    inp.focus();
    inp.select();
  }
  $('tpath').onclick = () => {
    if (!docFront()) return;
    if (isMobile()) nameSheet(); else startTitleEdit();
  };
  clickAction('tback', 'Back', 'Tab header', 'Alt+Left');
  clickAction('tfwd', 'Forward', 'Tab header', 'Alt+Right');
  clickAction('tpath', 'Rename document', 'Tab header');
  clickAction('edit', 'Edit', 'Tab header', 'Ctrl+E');
  clickAction('read', 'Read', 'Tab header', 'Ctrl+E');
  clickAction('tmenu', 'Page menu', 'Tab header');

  function applyRead() {
    const on = !!(activeTab && activeTab.read);
    const was = ws.classList.contains('ve');
    ws.classList.toggle('ve', !on);
    ws.classList.toggle('vp', on);
    for (const b of $('tread').children) {
      const p = (b.dataset.r === '1') === on;
      b.classList.toggle('on', p);
      b.setAttribute('aria-pressed', p ? 'true' : 'false');
    }
    if (on && was) showPreview();
    scadFollow();
    if (window.latVimSetInd) window.latVimSetInd();
    tmplPaint();
  }
  function setRead(on) {
    if (!activeTab || !docFront()) return;
    activeTab.read = !!on;
    tabsSave();
    applyRead();
  }
  for (const b of $('tread').children) b.onclick = () => setRead(b.dataset.r === '1');
  const toggleRead = () => setRead(!(activeTab && activeTab.read));
  window.latSetRead = setRead;
  addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && (e.key === 'e' || e.key === 'E')
      && !(localStorage.edVim === '1' && document.activeElement === src)) {
      e.preventDefault();
      toggleRead();
    }
  }, true);

  function paintPath() {
    if (titleEditCancel && (titleEditTab !== activeTab || !titleEditSame())) titleEditCancel(false);
    const tool = !docFront();
    const v = tool ? TAB_KINDS[activeTab.kind].label(activeTab) : (pname.value || '').trim();
    const shown = !tool && v && mode !== 'know' && !grubPath && !linkOf(v) ? displayPath(v) : v;
    const p = $('tpath');
    p.disabled = tool;
    if (!tool && !v && !grubPath && mode !== 'know' && curFolder === null) {
      fitStop(p);
      const untitled = 'Untitled ' + docType(pkind.value).name.split(' / ')[0];
      p.textContent = untitled;
      p.classList.add('muted');
      p.title = 'Click to name this document · ' + docTypeLabel(pkind.value);
      return;
    }
    if (!tool && shown && shown.includes('/') && !isMobile()) {
      fitStop(p);
      const cut = shown.lastIndexOf('/');
      p.textContent = '';
      const dir = document.createElement('span');
      dir.className = 'tdir';
      dir.textContent = shown.slice(0, cut + 1);
      const leaf = document.createElement('span');
      leaf.className = 'tname';
      leaf.textContent = shown.slice(cut + 1);
      p.append(dir, leaf);
    } else {
      fitName(p, shown || 'no page open');
    }
    p.classList.toggle('muted', !v);
    p.title = v && !tool
      ? (shown !== v ? shown + ' (' + v + ')' : shown) + ' · ' + docTypeLabel(pkind.value)
      : '';
    if (typeof aiContextChanged === 'function') aiContextChanged();
  }
  pname.addEventListener('input', paintPath);
  pkind.addEventListener('change', paintPath);

  function paintHead() {
    const tool = !docFront();
    $('tread').hidden = tool;
    $('tmenu').hidden = tool;
    $('ws').classList.toggle('grubfront', !!activeTab && activeTab.kind === 'grub');
    if (pmenuEl && pmenuTab !== activeTab) pmenuClose();
    if (nsheet && nsheetTab !== activeTab) nsheetClose();
    if (titleEditCancel && (titleEditTab !== activeTab || !titleEditSame())) titleEditCancel(false);
    for (const [id, st_] of [['tback', 'back'], ['tfwd', 'fwd']]) {
      const off = !activeTab || !activeTab[st_].length;
      const b = $(id);
      b.disabled = off;
      b.setAttribute('aria-disabled', off ? 'true' : 'false');
    }
    paintPath();
    applyRead();
    toolSync();
    paintLink();      // the Page tab's link section follows the tab in front
  }

  let nsheet = null;
  let nsheetTab = null;   // the tab it was opened for
  const nsheetClose = () => { if (nsheet) { nsheet.remove(); nsheet = null; } };
  function nameSheet() {
    if (nsheet) { nsheetClose(); return; }
    const name = (pname.value || '').trim();
    const shown = name && mode !== 'know' && !grubPath && !linkOf(name) ? displayPath(name) : name;
    const m = document.createElement('div');
    m.id = 'nsheet';
    m.className = 'dtmenu nsheet';
    m.setAttribute('role', 'dialog');
    m.setAttribute('aria-label', 'Page name');
    const full = document.createElement('div');
    full.className = 'nsfull';
    full.textContent = shown ? (shown !== name ? shown + ' (' + name + ')' : shown) : 'not named yet';
    m.append(full);
    const btn = (id, label, run) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.dataset.ns = id;
      b.textContent = label;
      b.onclick = () => { nsheetClose(); run(); };
      m.append(b);
    };
    if (name) btn('copy', 'Copy name', async () => {
      const ok = await copyText(name);
      st(ok ? 'name copied: ' + name : 'could not copy ' + name, ok);
    });
    if (current || curFolder || nameable())
      btn('rename', 'Rename', () => $('mv').click());
    const r = $('tpath').getBoundingClientRect();
    m.style.top = r.bottom + 4 + 'px';
    document.body.append(m);
    nsheet = m;
    nsheetTab = activeTab;
  }
  addEventListener('mousedown', (e) => {
    if (nsheet && !nsheet.contains(e.target) && !$('tpath').contains(e.target)) nsheetClose();
  }, true);
  addEventListener('keydown', (e) => { if (nsheet && e.key === 'Escape') nsheetClose(); });

  let pmenuEl = null;
  let pmenuTab = null;   // the tab the open menu was made for
  const pmenuClose = () => { if (pmenuEl) { pmenuEl.remove(); pmenuEl = null; } };

  async function dupPage() {
    if (!current || grubPath || mode === 'know' || curFolder !== null) return;
    writerSync();
    const body = src.value;
    const kind = pkind.value;
    const dp = displayPath(current);
    const seed = dp !== current ? dp + ' copy' : current + '-copy';
    const picked = await askName('duplicate ' + dp + ' as:', seed, 'create');
    if (!picked) return;
    const rn = realName(picked);
    if (!rn) { st('bad name — use at least one letter or digit', false); return; }
    if (!(await guardDirty())) return;
    newFile('', false);
    newRn = rn;
    pkind.value = kind;
    setOpen(null, { shown: rn.name });
    src.value = body;
    render();
    await save();
  }

  const DLEXT = { text: 'txt' };
  function downloadDoc() {
    if (!current || grubPath || curFolder !== null) return;
    writerSync();
    const kind = mode === 'know' ? 'md' : (pkind.value || 'md');
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([src.value], { type: 'text/plain' }));
    a.download = current.split('/').pop() + '.' + (DLEXT[kind] || kind);
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  }

  function pmenuHas() {
    const doc = !grubPath && curFolder === null;       // a page or a memory
    const page = doc && mode !== 'know';
    const has = new Set(['wrap']);
    if (page) has.add('kind');
    if (page && current) { has.add('dup'); has.add('raw'); has.add('link'); }
    if (grubUrb()) has.add('link');
    if (doc && current) { has.add('download'); has.add('del'); }
    if (doc && current && PDF_KINDS.includes(mode === 'know' ? 'md' : pkind.value)) has.add('pdf');
    if (page && linkOf(current)) has.add('linkback');
    if (askHere()) has.add('askedit');
    if (!grubPath && curFolder !== null) has.add('del');
    if (page && window.__TAURI__ && (curKind === 'tex' || pkind.value === 'tex')) has.add('tex');
    if (richHere()) { has.add('source'); if (wr && wr.macros) has.add('macros'); }
    return has;
  }
  function pageMenu() {
    if (pmenuEl) { pmenuClose(); return; }
    const t = activeTab;
    if (!t) return;
    const has = pmenuHas();
    const m = document.createElement('div');
    m.className = 'dtmenu tmenu';
    m.setAttribute('role', 'menu');
    const item = (id, label, run, checked) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.setAttribute('role', checked === undefined ? 'menuitem' : 'menuitemcheckbox');
      if (checked !== undefined) b.setAttribute('aria-checked', checked ? 'true' : 'false');
      b.dataset.mi = id;
      b.dataset.action = 'pm-' + id;
      b.textContent = label;
      b.onclick = () => run(b);
      m.append(b);
      return b;
    };
    const done = (fn) => () => { pmenuClose(); fn(); };
    if (has.has('kind')) {
      const sub = document.createElement('div');
      sub.className = 'tsub';
      sub.hidden = true;
      for (const k of KINDS) {
        const d = docType(k);
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'kopt';
        b.setAttribute('role', 'menuitemradio');
        b.setAttribute('aria-checked', k === pkind.value ? 'true' : 'false');
        b.dataset.kind = k;
        b.innerHTML = ico(d.icon) + '<span></span>';
        b.lastChild.textContent = docTypeLabel(k);
        b.onclick = () => {
          pmenuClose();
          if (pkind.value === k) return;
          if (!kindSwitchOk(k)) return;
          pkind.value = k;
          pkind.dispatchEvent(new Event('change'));
        };
        sub.append(b);
      }
      item('kind', 'Kind ▸', () => { sub.hidden = !sub.hidden; });
      m.append(sub);
    }
    item('wrap', 'Line wrap', done(() => flip('appWrap')), localStorage.appWrap === '1');
    if (has.has('source')) item('source', 'Source', done(() => writerSource(!writerSourceOn())), writerSourceOn());
    if (has.has('macros')) item('macros', 'Contains macros, never run here', () => {}).disabled = true;
    if (has.has('link')) item('link', 'Copy link', done(() => copyLink(grubUrb() || pageUrb(current))));
    if (has.has('dup')) item('dup', 'Duplicate', done(dupPage));
    if (has.has('download')) item('download', 'Download', done(downloadDoc));
    if (has.has('pdf')) item('pdf', 'Export PDF', done(exportOpenPdf));
    if (has.has('tex')) item('tex', 'Convert to HTML', done(() => $('texconv').click())).title =
      $('texconv').title;
    if (has.has('raw')) item('raw', 'Open raw', done(() =>
      window.open(api + '/page-source?name=' + encodeURIComponent(current), '_blank', 'noopener')));
    if (has.has('linkback'))
      item('linkback', 'Move back to shared with me', done(() => linkBack(current)));
    if (has.has('askedit'))
      item('askedit', 'Request edit access', done(() => { const a = askHere(); if (a) askEdit(a.host, a.path); }));
    if (has.has('del')) item('del', 'Delete', done(() => $('del').click()));
    const r = $('tmenu').getBoundingClientRect();
    m.style.top = r.bottom + 4 + 'px';
    m.style.right = Math.max(4, innerWidth - r.right) + 'px';
    document.body.append(m);
    pmenuEl = m;
    pmenuTab = t;
    m.querySelector('button').focus();
  }
  $('tmenu').onclick = pageMenu;
  for (const [id, name] of [['kind', 'Change page kind'], ['wrap', 'Line wrap'], ['source', 'Source view'],
    ['link', 'Copy link'], ['dup', 'Duplicate page'], ['download', 'Download'], ['pdf', 'Export PDF'], ['tex', 'Convert to HTML'],
    ['raw', 'Open raw'], ['linkback', 'Move back to shared with me'], ['askedit', 'Request edit access'], ['del', 'Delete']]) {
    if (id === 'tex' && !window.__TAURI__) continue;
    action({ id: 'pm-' + id, name, home: 'Page menu',
      when: () => docFront() && pmenuHas().has(id),
      run: () => {
        pmenuClose();
        pageMenu();
        const b = pmenuEl && pmenuEl.querySelector('[data-mi="' + id + '"]');
        if (b) b.click();
      } });
  }
  addEventListener('mousedown', (e) => {
    if (pmenuEl && !pmenuEl.contains(e.target) && !$('tmenu').contains(e.target)) pmenuClose();
  }, true);
  addEventListener('keydown', (e) => {
    if (pmenuEl && e.key === 'Escape') { pmenuClose(); $('tmenu').focus(); }
  });

// ── src/24-tools.js ───────────────────────────────────────────────────────
  const allFrames = () => [...document.querySelectorAll('.toolhost iframe[data-tool]')];
  const frameOf = (key) => allFrames().find((f) => f.dataset.tool === key);
  const toolStash = document.createElement('div');
  toolStash.hidden = true;
  document.body.append(toolStash);

  const TOOLS = {
    inbox: { name: 'Inbox', icon: 'inbox', wrap: 'cmwrap', load: () => cmLoad() },
    access: { name: 'Access & groups', icon: 'key', wrap: 'aclwrap', load: () => aclLoad() },
    conflicts: { name: 'Sync conflicts', icon: 'conflict', wrap: 'cfwrap', load: () => renderConflicts() },
  };
  const FRAMES = {
    '/apps/lattice/settings': ['Settings', 'gear'],
    '/apps/lattice/know?lint=1': ['Memory review', 'tidy'],
    '/apps/lattice': ['Browser', 'globe'],
    '/apps/lattice/forum': ['Forum', 'forum'],
    '/apps/lattice/x': ['Explorer', 'tree'],
  };
  const FRAME_KEYS = {
    settings: 'frame:/apps/lattice/settings',
    forum: 'frame:/apps/lattice/forum',
    explorer: 'frame:/apps/lattice/x',
  };
  const SETTINGS = FRAME_KEYS.settings;
  const frameUrl = (key) => {
    if (!key.startsWith('frame:')) return null;
    let u;
    try { u = new URL(key.slice(6), location.origin); } catch { return null; }
    if (u.origin !== location.origin || !/^\/apps\/lattice(\/|$)/.test(u.pathname)) return null;
    return u.pathname + u.search;
  };
  const SINGLE = ['/apps/lattice/settings', '/apps/lattice/know?lint=1'];
  const browsing = (key) => { const u = frameUrl(key); return !!u && !SINGLE.includes(u); };
  const toolMeta = (key) => {
    if (TOOLS[key]) return [TOOLS[key].name, TOOLS[key].icon];
    const u = frameUrl(key);
    return u ? FRAMES[u] || ['Browser', 'globe'] : [key, 'gear'];
  };
  const toolOpen = async (id) => {
    await openIn('tool', FRAME_KEYS[id] || id, { newTab: true });
    drawersClose();
  };
  const browseIn = async (url = '/apps/lattice') => {
    await openIn('tool', 'frame:' + url + '#b' + Date.now().toString(36)
      + (++browseSeq), { newTab: true });
    drawersClose();
  };
  let browseSeq = 0;

  let toolShown = null;
  const frameTitles = {};
  const frameSeenAll = new Set();
  TAB_KINDS.tool = {
    icon: (t) => toolMeta(t.key)[1],
    label: (t) => (browsing(t.key) && frameTitles[t.key]) || toolMeta(t.key)[0],
    open: async (t) => {
      toolSync();
      if (TOOLS[t.key]) TOOLS[t.key].load();
      return true;
    },
    restore: () => {},
    park: async () => true,
    shows: (t) => t === activeTab && toolShown === t.key,
    held: (t) => frameTyped(t.key) || (t.key === 'skills' && skUnsaved()),
  };
  const TEXTY = ['text', 'search', 'url', 'email', 'tel', 'number'];
  function frameTyped(key) {
    const f = frameOf(key);
    let d = null;
    try { d = f && f.contentDocument; } catch {}
    if (!d) return false;
    const docs = [d];
    for (const i of d.querySelectorAll('iframe')) {
      try { if (i.contentDocument) docs.push(i.contentDocument); } catch {}
    }
    return docs.some((doc) => [...doc.querySelectorAll('textarea, input')].some((el) =>
      !el.closest('form.bar') && !el.disabled && !el.readOnly
      && (el.tagName === 'TEXTAREA' || TEXTY.includes(el.type))
      && el.value.trim() !== '' && el.value !== el.defaultValue));
  }

  function toolSync() {
    const t = activeTab && activeTab.kind === 'tool' ? activeTab : null;
    const was = toolShown;
    toolShown = t ? t.key : null;
    $('docarea').hidden = !!t;
    const open = allTabs();
    if (open.some((x) => x.kind === 'tool' && x.key === FRAME_KEYS.forum)) revealForum();
    for (const f of allFrames())
      if (!open.some((x) => x.kind === 'tool' && x.key === f.dataset.tool)) {
        delete frameTitles[f.dataset.tool];
        delete fnav[f.dataset.tool];
        f.remove();
      }
    if (document.querySelector('.toolhost iframe[data-kept]')) fkeepTrim();
    for (const f of frameSeenAll)
      if (!f.isConnected) { frameSeen.unobserve(f); frameSeenAll.delete(f); }
    for (const g of groups) {
      const f = gFront(g);
      const key = f && f.kind === 'tool' ? f.key : null;
      g.host.hidden = !key;
      if (key) toolMount(key, g.host);
      for (const c of g.host.children) c.hidden = c.dataset.tool !== key;
      frameBusySync(g.host);
      fhSync(g, key);
    }
    $('tabhead').hidden = !!t && browsing(t.key);
    for (const c of [...document.querySelectorAll('.toolhost > .intab')])
      if (!groups.some((g) => c.parentNode === g.host && !c.hidden)) { c.hidden = true; toolStash.append(c); }
    if (was !== toolShown) rpSoon();
  }
  const frameSeen = new ResizeObserver((es) => {
    for (const { target: f } of es) frameSeenOne(f);
  });
  function frameSeenOne(f) {
    const on = f.isConnected && f.getClientRects().length > 0;
    if (f.latOn === on) return;
    const wait = on ? (f.latQuiet || 0) - Date.now() : 0;
    if (wait > 0) { clearTimeout(f.latQuietT); f.latQuietT = setTimeout(() => frameSeenOne(f), wait); return; }
    f.latOn = on;
    try { f.contentWindow.dispatchEvent(new f.contentWindow.Event(on ? 'latshown' : 'lathidden')); }
    catch {}
  }
  function toolMount(key, toolHost) {
    if (TOOLS[key]) {
      const w = $(TOOLS[key].wrap);
      if (!w) return;
      w.classList.add('intab');
      w.dataset.tool = key;
      if (w.parentNode !== toolHost) toolHost.append(w);
      return;
    }
    const url = frameUrl(key);
    const had = frameOf(key);
    if (had) {
      if (had.parentNode !== toolHost) { fkeepDropKey(key); frameLoading(had, true); toolHost.append(had); }
      return;
    }
    if (!url) return;
    toolHost.append(frameMake(key, url));
  }
  function frameMake(key, url) {
    const f = document.createElement('iframe');
    f.className = 'toolframe';
    f.dataset.tool = key;
    f.title = toolMeta(key)[0];
    f.name = 'latframe' + (++frameSeq);
    f.setAttribute('sandbox', 'allow-scripts allow-same-origin allow-forms allow-popups '
      + 'allow-popups-to-escape-sandbox allow-modals allow-downloads');
    f.onload = () => {
      frameLoading(f, false);
      if (Date.now() - (f.latAct || 0) < 10000) bgBusy();
      fnavLoad(f); frameDress(f);
    };
    frameLoading(f, true);
    f.src = url;
    frameSeen.observe(f);
    frameSeenAll.add(f);
    return f;
  }
  let frameSeq = 0;
  function frameLoading(f, on) {
    clearTimeout(f.latLoadT); clearTimeout(f.latLoadCap);
    f.latLoadAt = on ? Date.now() : 0;
    if (on) {
      f.latLoadT = setTimeout(() => { frameBusySync(f.parentNode); frameTabSync(f.dataset.tool); }, BUSY_MS);
      f.latLoadCap = setTimeout(() => frameLoading(f, false), BUSY_MAX);
    }
    frameBusySync(f.parentNode);
    frameTabSync(f.dataset.tool);
  }
  const frameSlow = (key) => {
    const f = frameOf(key);
    return !!(f && f.latLoadAt && Date.now() - f.latLoadAt >= BUSY_MS - 10);
  };
  function frameTabSync(key) {
    if (!key) return;
    const on = frameSlow(key);
    for (const b of document.querySelectorAll('.dtab[data-kind="tool"]'))
      if (b.dataset.key === key) b.classList.toggle('lload', on);
  }
  const linkLeaves = (a, target, e) => e.button === 0 && !e.ctrlKey && !e.metaKey
    && !e.shiftKey && !e.altKey && !a.hasAttribute('download')
    && !/^_blank$/i.test(target || '') && /^https?:/.test(a.href)
    && !(a.hash && a.href.split('#')[0] === a.ownerDocument.URL.split('#')[0]);
  function frameBusySync(host) {
    if (!host || !host.classList || !host.classList.contains('toolhost')) return;
    const now = Date.now();
    const on = [...host.children].some((c) => c.tagName === 'IFRAME' && c.dataset.tool
      && !c.hidden && c.latLoadAt && now - c.latLoadAt >= BUSY_MS - 10);
    host.classList.toggle('lbusy', on);
  }
  function frameDress(f) {
    let d = null;
    try { d = f.contentDocument; } catch {}
    if (!d || !d.head) return;
    const key = f.dataset.tool || f.dataset.kept;
    if (!editorGo(d.URL)) delete f.dataset.latEd;
    frameTheme(f);
    new MutationObserver(() => frameTheme(f))
      .observe(d.documentElement, { attributes: true, attributeFilter: ['style'] });
    const s = d.createElement('style');
    s.textContent = 'form.bar,form.cbar,.gtb-host,grubbery-topbar{display:none}';
    d.head.append(s);
    if (browsing(key)) {
      const title = () => {
        if (f.dataset.tool !== key) return;
        const t = d.title.trim();
        if (!t || frameTitles[key] === t) return;
        frameTitles[key] = t;
        paintTabs();
      };
      title();
      new MutationObserver(title).observe(d.head, { childList: true, subtree: true, characterData: true });
    }
    const topish = (el, at) => !!el && /^_(top|parent)$/i.test(el.getAttribute(at) || '');
    const upward = (el, at) => topish(el, at) || (!!el && el.getAttribute(at) === f.name);
    const aimTop = (doc, inner) => {
      if (doc.latAimed) return;
      doc.latAimed = true;
      const act = () => { f.latAct = Date.now(); bgBusy(); };
      for (const t of ['pointerdown', 'keydown', 'input', 'click']) doc.addEventListener(t, act, true);
      for (const el of doc.querySelectorAll('[target=_top], [target=_parent]')) el.target = f.name;
      const on = inner ? (doc.defaultView || doc) : doc;
      on.addEventListener('click', (e) => {
        const a = e.target.closest && e.target.closest('a[href], area[href]');
        if (!a) return;
        if (inner && !e.defaultPrevented) {
          const go = editorGo(a.href);
          if (go) { e.preventDefault(); editorOpen(go); return; }
          if (upward(a, 'target')) {
            e.preventDefault();
            if (/^https?:/.test(a.href)) { frameLoading(f, true); f.contentWindow.location.assign(a.href); }
          }
          return;
        }
        if (topish(a, 'target')) a.target = f.name;
      }, !inner);
      on.addEventListener('submit', (e) => {
        const form = e.target;
        const sub = e.submitter;
        if (inner) {
          const up = sub && sub.hasAttribute('formtarget') ? upward(sub, 'formtarget') : upward(form, 'target');
          if (!up || e.defaultPrevented) return;
          e.preventDefault();
          if (commentSend(f, form, sub)) return;
          frameLoading(f, true);
          formAgain(form, sub, f.name);
          return;
        }
        if (upward(form, 'target') && commentSend(f, form, sub)) { e.preventDefault(); return; }
        if (topish(form, 'target')) form.target = f.name;
        if (topish(sub, 'formtarget')) sub.formTarget = f.name;
      }, !inner);
    };
    aimTop(d, false);
    if (browsing(key)) fkeepWatch(f, d, key);
    const nav = d.defaultView && d.defaultView.navigation;
    if (nav) {
      nav.addEventListener('navigate', (e) => {
        if (e.defaultPrevented || e.destination.sameDocument || e.downloadRequest !== null) return;
        if (f.dataset.tool) frameLoading(f, true);
      });
      nav.addEventListener('navigateerror', () => frameLoading(f, false));
    } else if (d.defaultView) {
      d.defaultView.addEventListener('click', (e) => {
        const a = e.target.closest && e.target.closest('a[href]');
        if (a && !e.defaultPrevented && linkLeaves(a, a.target, e)) frameLoading(f, true);
      });
      d.defaultView.addEventListener('submit', (e) => {
        if (!e.defaultPrevented && !/^_blank$/i.test(e.target.getAttribute('target') || '')) frameLoading(f, true);
      });
      d.defaultView.addEventListener('beforeunload', () => { if (f.dataset.tool) frameLoading(f, true); });
    }
    for (const i of d.querySelectorAll('iframe')) {
      const inner = () => { try { if (i.contentDocument) aimTop(i.contentDocument, true); } catch {} };
      inner();
      i.addEventListener('load', inner);
    }
    d.addEventListener('keydown', (e) => {
      const mod = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();
      const ours = (mod && !e.altKey && !e.shiftKey && (k === 'k' || k === 'p' || k === 'o' || k === ','))
        || (mod && e.shiftKey && !e.altKey && (k === 'f' || e.code === 'KeyL'))
        || (mod && e.altKey && !e.shiftKey && (e.code === 'KeyN' || k === 'n'));
      if (!ours) return;
      const up = new KeyboardEvent('keydown', { key: e.key, code: e.code, ctrlKey: e.ctrlKey,
        metaKey: e.metaKey, shiftKey: e.shiftKey, altKey: e.altKey, bubbles: true, cancelable: true });
      dispatchEvent(up);
      if (up.defaultPrevented) e.preventDefault();
    });
    d.addEventListener('click', (e) => {
      const a = e.target.closest && e.target.closest('a[href]');
      if (!a || e.defaultPrevented) return;
      if (a.dataset.latTool && FRAME_KEYS[a.dataset.latTool]) {
        e.preventDefault();
        toolOpen(a.dataset.latTool);
        return;
      }
      const set = settingsAt(a.href);
      if (set !== null && key !== SETTINGS) {
        e.preventDefault();
        latOpenSettings(set || undefined);
        return;
      }
      const go = editorGo(a.href);
      if (!go) return;
      e.preventDefault();
      editorOpen(go);
    });
  }
  function settingsAt(href) {
    let u;
    try { u = new URL(href, location.href); } catch { return null; }
    if (u.origin !== location.origin || !/^\/apps\/lattice\/settings\/?$/.test(u.pathname)) return null;
    return decodeURIComponent(u.hash.slice(1));
  }
  function editorGo(href) {
    let u;
    try { u = new URL(href, location.href); } catch { return null; }
    if (u.origin !== location.origin || !/^\/apps\/lattice\/(app|edit|rune)\/?$/.test(u.pathname)) return null;
    const q = u.searchParams;
    if (/^\/apps\/lattice\/rune\/?$/.test(u.pathname) && q.get('ui') === 'rune') return ['top', u.href];
    return q.get('grub') ? ['grub', q.get('grub'), q.get('ship') || null]
      : q.get('view') === 'know' ? ['know', q.get('key') || '', null]
        : q.get('name') ? ['page', q.get('name'), null]
          : q.get('into') ? ['into', q.get('into')] : ['shell'];
  }
  async function editorOpen(go) {
    if (go[0] === 'top') { location.assign(go[1]); return; }
    if (go[0] === 'into') {
      if (!(await docTab())) return;
      if (nodes.some((n) => !n.page && n.path === go[1])) selectFolder(go[1]);
      else newFile(go[1], false);
      return;
    }
    if (go[0] === 'shell') {
      const i = tabs.indexOf(activeTab);
      const docs = tabs.filter((t) => t.kind !== 'tool');
      const near = docs.filter((t) => tabs.indexOf(t) < i).pop() || docs[0];
      if (near) await switchTab(near.id);
      else await docTab();
      return;
    }
    await openIn(go[0], go[1], { ship: go[2], newTab: true });
  }
  window.latFrameEditor = (href, from) => {
    let w = from;
    try { while (w && w.parent !== window) w = w === w.parent ? null : w.parent; } catch { w = null; }
    const f = w && allFrames().find((x) => x.contentWindow === w);
    if (!f || f.hidden || f.closest('.toolhost').hidden) return false;
    const go = editorGo(href);
    if (!go) return false;
    editorOpen(go);
    return true;
  };
  function commentSend(f, form, sub) {
    const attr = (k, fk) => (sub && sub.hasAttribute(fk) ? sub.getAttribute(fk) : form.getAttribute(k)) || '';
    if (!form.matches('form.cbox') || !/^post$/i.test(attr('method', 'formmethod'))
      || /multipart/i.test(attr('enctype', 'formenctype'))) return false;
    let url;
    try { url = new URL(attr('action', 'formaction') || form.ownerDocument.URL, form.baseURI); } catch { return false; }
    if (url.origin !== location.origin || !/^\/apps\/lattice\/comment(-remote)?$/.test(url.pathname)) return false;
    const d = form.ownerDocument;
    if (form.latSending) return true;
    form.latSending = true;
    let fd;
    try { fd = new FormData(form, sub || undefined); }
    catch { fd = new FormData(form); if (sub && sub.name) fd.append(sub.name, sub.value); }
    const body = new URLSearchParams();
    for (const [k, v] of fd) if (typeof v === 'string') body.append(k, v);
    form.setAttribute('aria-busy', 'true');
    const btns = [...form.querySelectorAll('button:not([type=button]), input[type=submit]')].filter((b) => !b.disabled);
    for (const b of btns) { b.disabled = true; b.setAttribute('data-lat-off', ''); }
    const old = d.getElementById('latcerr');
    if (old) old.remove();
    frameLoading(f, true);
    const done = (why) => {
      form.latSending = false;
      form.removeAttribute('aria-busy');
      form.removeAttribute('data-lat-sent');
      for (const b of form.querySelectorAll('[data-lat-off]')) { b.disabled = false; b.removeAttribute('data-lat-off'); }
      if (f.dataset.tool) frameLoading(f, false);
      if (!why) return;
      const p = d.createElement('p');
      p.id = 'latcerr';
      p.setAttribute('role', 'alert');
      p.style.cssText = 'margin:.4rem 0 0;color:var(--error,#b3261e);font-size:.9em';
      p.textContent = why;
      form.after(p);
    };
    fetch(url.href, { method: 'POST', body, redirect: 'manual', credentials: 'same-origin' }).then((r) => {
      if (r.type === 'opaqueredirect' || r.ok) {
        for (const t of form.querySelectorAll('textarea')) t.value = '';
        try { f.contentWindow.location.reload(); } catch { done(null); }
        return;
      }
      const said = (j) => (j && typeof j.error === 'string' && j.error.length < 200 ? ': ' + j.error : '');
      r.json().catch(() => null).then((j) => done('Not posted (the ship answered ' + r.status + said(j)
        + '). Your comment is still here.'));
    }, () => done('Not posted: no answer from the ship. Your comment is still here.'));
    return true;
  }
  function formAgain(form, sub, name) {
    const g = document.createElement('form');
    const attr = (k, fk) => (sub && sub.hasAttribute(fk) ? sub.getAttribute(fk) : form.getAttribute(k));
    g.hidden = true;
    g.method = attr('method', 'formmethod') || 'get';
    if (/^dialog$/i.test(g.getAttribute('method'))) return;
    g.enctype = attr('enctype', 'formenctype') || 'application/x-www-form-urlencoded';
    const act = attr('action', 'formaction');
    g.action = act ? new URL(act, form.baseURI).href : form.ownerDocument.URL;
    if (!/^https?:/.test(g.action)) return;
    const cs = form.getAttribute('accept-charset');
    if (cs) g.acceptCharset = cs;
    if (form.hasAttribute('novalidate') || (sub && sub.hasAttribute('formnovalidate'))) g.noValidate = true;
    g.target = name;
    const files = {};
    let fd;
    try { fd = new FormData(form, sub || undefined); }
    catch { fd = new FormData(form); if (sub && sub.name) fd.append(sub.name, sub.value); }
    for (const [k, v] of fd) {
      if (typeof v === 'string') {
        const i = document.createElement('input');
        i.type = 'hidden';
        i.name = k;
        i.value = v;
        g.append(i);
      } else (files[k] = files[k] || []).push(v);
    }
    for (const [k, vs] of Object.entries(files)) {
      const dt = new DataTransfer();
      for (const v of vs) if (v.name || v.size) dt.items.add(v);
      const i = document.createElement('input');
      i.type = 'file';
      i.name = k;
      i.multiple = true;
      i.files = dt.files;
      g.append(i);
    }
    document.body.append(g);
    g.submit();
    g.remove();
  }
  const THEME_KEYS = ['color-scheme', '--bg', '--text', '--muted', '--pop', '--accent',
    '--accent-deep', '--on-accent', '--accent-tint', '--secondary', '--tertiary', '--link',
    '--raised', '--error', '--selection', '--border', '--border-soft', '--font'];
  const darkMq = matchMedia('(prefers-color-scheme: dark)');
  function frameTheme(f) {
    let d = null;
    try { d = f.contentDocument; } catch {}
    if (!d || !d.documentElement) return;
    const hs = document.documentElement.style;
    const cs = getComputedStyle(document.documentElement);
    const fs = d.documentElement.style;
    const shown = {
      'color-scheme': /dark/.test(cs.colorScheme) && (darkMq.matches || !/light/.test(cs.colorScheme))
        ? 'dark' : 'light',
      '--bg': cs.getPropertyValue('--bg').trim(),
      '--text': cs.getPropertyValue('--text').trim(),
    };
    for (const k of THEME_KEYS) {
      const v = hs.getPropertyValue(k).trim() || shown[k] || '';
      if (v && fs.getPropertyValue(k).trim() !== v) fs.setProperty(k, v);
      else if (!v && fs.getPropertyValue(k)) fs.removeProperty(k);
    }
  }
  const framesTheme = () => {
    for (const f of document.querySelectorAll('.toolhost iframe')) frameTheme(f);
  };
  addEventListener('lattheme', framesTheme);
  darkMq.addEventListener('change', framesTheme);
  new MutationObserver(framesTheme)
    .observe(document.documentElement, { attributes: true, attributeFilter: ['style'] });

  addEventListener('keydown', (e) => {
    const a = document.activeElement;
    if (e.key === 'Escape' && a && a !== document.body && a.closest && a.closest('.toolhost')) a.blur();
  });

  const briefForms = (d) => {
    const y = d.getFullYear(), m = d.getMonth() + 1, day = d.getDate();
    const p2 = (n) => String(n).padStart(2, '0');
    return ['journal/' + y + '-' + p2(m) + '-' + p2(day),
      'journal/' + y + '.' + m + '.' + day, 'journal/' + y + '.' + p2(m) + '.' + p2(day)];
  };
  const hasPage = (k) => nodes.some((n) => n.page && n.path === k);
  function briefKey(d) {
    const forms = briefForms(d);
    return forms.find(hasPage) || forms[0];
  }
  async function openBrief(ev) {
    const d = new Date();
    let key = briefKey(d);
    let found = hasPage(key);
    if (!nodes.length && !treeLoaded) {
      for (const k of briefForms(d)) {
        const r = await fetch(api + '/page-source?name=' + encodeURIComponent(k)).catch(() => null);
        if (r && r.ok) { key = k; found = true; break; }
      }
    }
    if (found) return openIn('page', key, { ev });
    const existing = allTabs().find((t) => t.kind === 'page' && !t.key && t.start === key);
    if (existing) {
      const ok = await switchTab(existing.id);
      if (ok !== false && src && src.focus) src.focus();
      return;
    }
    const ok = await openIn('page', '', { ev });
    if (ok === false) return;
    if (activeTab && activeTab.kind === 'page' && !activeTab.key && current === null) {
      activeTab.start = key;
      startNamed(key);
      history.replaceState(null, '', '/apps/lattice/app?name=' + encodeURIComponent(key));
      tabsChanged();
      st("Today's note: " + key + (autosaveOn() ? ' (saves as you write)' : ' (Ctrl+S to save)'));
      if (src && src.focus) src.focus();
    }
  }

  const leaveThen = (go) => tabSerial(async () => {
    if (!(await guardDirty())) return;
    await savesSettled();
    const bg = allTabs().filter((t) => t !== activeTab && t.snap && t.snap.dirty);
    const names = bg.map((t) => TAB_KINDS[t.kind].label(t)).join(', ');
    if (bg.length && autosaveOn()) {
      if (!(await askConfirm('discard unsaved changes to ' + names + '?', 'discard'))) return;
    } else if (bg.length) {
      const pick = await askChoice('unsaved changes to ' + names + '. save them?',
        ['save all', 'discard']);
      if (pick === null) return;
      if (pick === 'save all') {
        for (const t of bg) {
          if ((await tabTo(t)) === false) return;
          if (!(await saveNow())) return;
        }
      }
    }
    dirty = false;
    clearTimeout(autoTimer);
    for (const t of bg) if (t.snap) t.snap.dirty = false;
    await go();
  });
  window.latLeaveThen = (go) => leaveThen(go);
  window.latOpenManager = async (section) => {
    const inv = window.__TAURI__.core.invoke;
    if (await inv('status').then(() => true, () => false))
      return latOpenSettings(section || 'connection');
    return leaveThen(async () => {
      const go = (s) => inv('open_manager', { section: s });
      try { await go(section || null).catch(() => go(null)); }
      catch (e) { st('could not open the desktop settings: ' + e, false); }
    });
  };

  let urbTaking = null, urbAgain = false;
  window.latUrbArrived = () => {
    if (!window.__TAURI__) return Promise.resolve();
    if (urbTaking) { urbAgain = true; return urbTaking; }
    urbTaking = (async () => {
      do {
        urbAgain = false;
        let links = [];
        try { links = await window.__TAURI__.core.invoke('take_urb_links'); } catch { return; }
        for (const u of Array.isArray(links) ? links : [])
          if (typeof u === 'string' && /^urb:\/\/~[a-z-]+\/[^\s?#]+$/.test(u))
            await browseIn('/apps/lattice?url=' + encodeURIComponent(u));
      } while (urbAgain);
    })().finally(() => { urbTaking = null; });
    return urbTaking;
  };

  function frameScroll(f, anchor) {
    let d = null;
    try { d = f.contentDocument; } catch {}
    const e = d && d.getElementById(anchor);
    if (!e) return false;
    e.scrollIntoView({ block: 'start' });
    const ro = new f.contentWindow.ResizeObserver(() => e.scrollIntoView({ block: 'start' }));
    ro.observe(d.body);
    const stop = () => ro.disconnect();
    setTimeout(stop, 2000);
    for (const t of ['wheel', 'keydown', 'pointerdown', 'touchstart'])
      d.addEventListener(t, stop, { once: true });
    return true;
  }
  window.latOpenSettings = async (anchor) => {
    await toolOpen('settings');
    const f = frameOf(SETTINGS);
    if (!f || !anchor) return;
    let ready = false;
    try { ready = f.contentDocument.readyState === 'complete' && f.contentDocument.URL !== 'about:blank'; } catch {}
    if (ready && frameScroll(f, anchor)) return;
    f.addEventListener('load', () => frameScroll(f, anchor), { once: true });
  };

  let paletteOpen = () => {};

  ribbonAdd({ id: 'brief', icon: 'cal', name: "Today's page", run: (ev) => openBrief(ev) });
  ribbonAdd({ id: 'browser', icon: 'globe', name: 'Browser', run: async () => {
    await browseIn();
    const i = focusG && focusG.fhead && focusG.fhead.querySelector('.fhin');
    if (i) i.focus();
  } });
  ribbonAdd({ id: 'forum', icon: 'forum', name: 'Forum', run: () => toolOpen('forum'), when: forumShown });
  syncForumBtn();
  ribbonAdd({ id: 'inbox', icon: 'inbox', name: 'Inbox', run: () => toolOpen('inbox') });
  ribbonAdd({ id: 'access', icon: 'key', name: 'Access & groups', run: () => toolOpen('access') });
  ribbonAdd({ id: 'conflicts', icon: 'conflict', name: 'Sync conflicts', run: () => toolOpen('conflicts') })
    .hidden = true;
  ribbonAdd({ id: 'palette', icon: 'term', name: 'Command palette', keys: 'Ctrl+K', run: () => paletteOpen() });
  ribbonAdd({ id: 'settings', icon: 'gear', name: 'Settings', keys: 'Ctrl+,', bottom: true,
    run: () => toolOpen('settings') });
  addEventListener('keydown', (e) => {
    if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey || e.key !== ',') return;
    if (!$('dlg').hidden) return;
    e.preventDefault();
    toolOpen('settings');
  }, true);
  action({ id: 'explorer', name: 'Explorer', home: 'Settings › Advanced',
    run: () => toolOpen('explorer') });

// ── src/25-editor.js ──────────────────────────────────────────────────────
  let src, hl;   // assigned when <lat-editor> upgrades (below, synchronously)
  const LMAP = { md: 'markdown', gmi: 'gemtext', html: 'markup',
                 js: 'javascript', css: 'css', hoon: 'hoon', tex: 'latex', scad: 'openscad' };
  const esc = (t) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  const HL_PLAIN = 50, HL_DEADLINE = 1500, HL_STARTUP = 10000;
  let hlWorker = null, hlFresh = false, hlCur = null, hlNext = null, hlPlain = 0, hlKill = 0;
  const hlDone = () => {
    clearTimeout(hlPlain); clearTimeout(hlKill); hlCur = null;
    if (hlNext) { const j = hlNext; hlNext = null; hlRun(j); }
  };
  let hlPainted = () => {};
  const hlPaint = (body) => { hl.innerHTML = esc(body) + '\n'; sync(); hlPainted(); };
  const hlSplice = () => {
    const old = hl.textContent, now = src.value;
    if (!old.endsWith('\n') || old === now + '\n') return;
    const ol = old.length - 1, nl = now.length, m = Math.min(ol, nl);
    let a = 0; while (a < m && old.charCodeAt(a) === now.charCodeAt(a)) a++;
    let z = 0; while (z < m - a && old.charCodeAt(ol - 1 - z) === now.charCodeAt(nl - 1 - z)) z++;
    if (a && (old.charCodeAt(a - 1) & 0xfc00) === 0xd800) a--;
    if (z && (old.charCodeAt(ol - z) & 0xfc00) === 0xdc00) z--;
    const w = document.createTreeWalker(hl, NodeFilter.SHOW_TEXT);
    let n, at = 0, rest = ol - z - a, host = null, hostAt = 0;
    while ((n = w.nextNode())) {
      const len = n.length, end = at + len;
      if (!host && a <= end) { host = n; hostAt = a - at; }
      if (rest > 0 && end > a) {
        const from = Math.max(0, a - at), k = Math.min(rest, len - from);
        if (k > 0) { n.deleteData(from, k); rest -= k; }
      }
      if (host && rest <= 0) break;
      at = end;
    }
    if (host) host.insertData(hostAt, now.slice(a, nl - z));
    hlPainted();
  };
  const hlRun = (job) => {
    if (hlCur) { hlNext = job; hlPaint(job.body); return; }
    if (!hlWorker) {
      try { hlWorker = new Worker('/apps/lattice/prism.js'); } catch { hlPaint(job.body); return; }
      hlFresh = true;
      hlWorker.onmessage = (e) => {
        hlFresh = false;
        const j = hlCur;
        if (j && j.body === src.value && j.lang === LMAP[pkind.value]) {
          hl.innerHTML = e.data + '\n'; sync(); hlPainted();
        } else if (j && !hlNext) {
          hlPaint(src.value);
          scheduleRender();
        }
        hlDone();
      };
      hlWorker.onerror = () => { hlWorker = null; hlDone(); };
    }
    hlCur = job;
    hlPlain = setTimeout(() => { if (job.body === src.value) hlPaint(job.body); }, HL_PLAIN);
    hlKill = setTimeout(() => {
      if (hlWorker) hlWorker.terminate();
      hlWorker = null; hlDone();
    }, HL_DEADLINE + (hlFresh ? HL_STARTUP : 0));
    hlWorker.postMessage(JSON.stringify({ language: job.lang, code: job.body }));
  };
  let rpHook = null;
  const render = () => {
    if (rpHook) rpHook();
    writerFollow();
    scadFollow();
    if (richHere() && !writerSourceOn()) { hl.textContent = ''; return; }
    const lang = LMAP[pkind.value];
    const g = lang && (!window.Prism || Prism.languages[lang]);
    if (!g || typeof Worker === 'undefined') { hl.innerHTML = esc(src.value) + '\n'; hlPainted(); return; }
    hlRun({ body: src.value, lang });
  };
  const sync = () => { hl.scrollTop = src.scrollTop; hl.scrollLeft = src.scrollLeft; };
  let syncRaf = 0;
  const syncSoon = () => {
    if (!syncRaf) syncRaf = requestAnimationFrame(() => { syncRaf = 0; sync(); });
  };
  let hlRaf = 0, hlTimer = 0;
  const scheduleRender = () => {
    if (src.value.length > 60000) {
      clearTimeout(hlTimer);
      hlTimer = setTimeout(() => { render(); sync(); }, 120);
    } else if (!hlRaf) {
      hlRaf = requestAnimationFrame(() => { hlRaf = 0; render(); sync(); });
    }
  };
  const edited = () => src.dispatchEvent(new Event('input'));
  customElements.define('lat-editor', class extends HTMLElement {
    connectedCallback() {
      if (this.built) return;
      this.built = true;
      if (this.hasAttribute('ghost')) {
        this.innerHTML = '<div class="edwrap"><pre class="ehl" aria-hidden="true"></pre>'
          + '<textarea class="esrc" spellcheck="false" readonly></textarea></div>';
        return;
      }
      this.innerHTML = `
<div class="edwrap">
  <div id="acmirror" aria-hidden="true"></div>
  <div id="ac" class="ac" hidden role="listbox" aria-label="page suggestions"></div>
  <pre id="hl" class="ehl" aria-hidden="true"></pre>
  <textarea id="src" class="esrc" spellcheck="false" placeholder="open a page from the tree, or just start typing"></textarea>
</div>`;
      src = $('src'); hl = $('hl');
      src.addEventListener('input', () => {
        dirty = true;
        everTyped = true;      // never cleared: see 20-state.js
        hlSplice();
        scheduleRender();
        clearTimeout(autoTimer);
        autoTimer = setTimeout(autosave, 2000);
      });
      src.addEventListener('scroll', sync);
    }
  });
  pkind.addEventListener('change', () => {
    if (!kindSwitchOk(pkind.value)) { pkind.value = kindBack(); return; }
    curKind = pkind.value;
    if (isRich(curKind) && !src.value.trim()) writerBlank(curKind);
    else if (curKind === 'scad' && !src.value.trim()) scadBlank();
    else render();
    if (current) edited();
    refreshTexButton();
  });

// ── src/26-palette.js ─────────────────────────────────────────────────────
  const PALETTE_ONLY = ['explorer', 'qopen', 'capture'];
  const pal = document.createElement('div');
  pal.id = 'palette';
  pal.className = 'dlg palette';
  pal.hidden = true;
  pal.setAttribute('role', 'dialog');
  pal.setAttribute('aria-modal', 'true');
  pal.setAttribute('aria-label', 'Command palette');
  pal.innerHTML = '<div class="dlgbox palbox">'
    + '<input id="palin" type="text" role="combobox" aria-expanded="true" aria-controls="pallist"'
    + ' aria-autocomplete="list" aria-label="Command palette" placeholder="run an action or open a page"'
    + ' autocomplete="off" spellcheck="false">'
    + '<div id="pallist" class="pallist" role="listbox" aria-label="Results"></div></div>';
  document.body.append(pal);
  const palIn = $('palin'), palList = $('pallist');
  let palRows = [];      // what is on screen: {kind, a?, key?}
  let palSel = 0;
  let palFrom = null;    // focus to hand back on close
  let palMode = 'cmd';   // 'cmd', or 'open' for quick open
  const PAL_MODES = {
    cmd: { label: 'Command palette', ph: 'run an action or open a page' },
    open: { label: 'Open a page', ph: 'open a page' },
  };

  function palScore(q, s) {
    const t = s.toLowerCase();
    const at = t.indexOf(q);
    if (at === 0 || (at > 0 && /[^a-z0-9]/.test(t[at - 1]))) return at / 1e4;
    if (at > 0) return 1 + at / 1e4;
    let i = 0, first = -1, last = -1;
    for (let j = 0; j < t.length && i < q.length; j++) {
      if (t[j] !== q[i]) continue;
      if (first < 0) first = j;
      last = j;
      i++;
    }
    return i === q.length ? 2 + (last - first) / 1e4 : null;
  }
  const palUsable = (a) => {
    if (PALETTE_ONLY.includes(a.id)) return true;
    if (a.when) return a.when();
    const el = actionHome(a.id);
    return !!el && !el.disabled && !el.closest('[hidden]:not([data-pane])');
  };
  let palUse = {};       // latActUse as the box opened
  const palUseGet = () => {
    let v = null;
    try { v = JSON.parse(localStorage.latActUse || '{}'); } catch {}
    return v && typeof v === 'object' && !Array.isArray(v) ? v : {};
  };
  const palTime = (a) => (palUse[a.id] > 0 && typeof palUse[a.id] === 'number' ? palUse[a.id] : 0);
  let palRunning = false;  // a palette run's own click on a home is not a second run
  function palNote(id) {
    if (palRunning || !ACTIONS.some((a) => a.id === id)) return;
    try { localStorage.latActUse = JSON.stringify({ ...palUseGet(), [id]: Date.now() }); } catch {}
  }
  document.addEventListener('click', (e) => {
    const h = e.target.closest && e.target.closest('button, a, input, [role=tab]');
    if (h && h.dataset.action) palNote(h.dataset.action);
  }, true);
  const palScoreAny = (q, names) => {
    let best = null;
    for (const s of names) {
      if (!s) continue;
      const sc = palScore(q, s);
      if (sc !== null && (best === null || sc < best)) best = sc;
    }
    return best;
  };
  const ranked = (q, items, name, tie = () => 0) => items
    .map((x, i) => {
      const v = name(x);
      return { x, i, s: Array.isArray(v) ? palScoreAny(q, v) : palScore(q, v) };
    })
    .filter((r) => r.s !== null)
    .sort((a, b) => a.s - b.s || tie(b.x) - tie(a.x) || a.i - b.i)
    .map((r) => r.x);

  const palDocs = () => nodes.filter((n) => n.page).map((n) => ({ kind: 'page', key: n.path, label: displayPath(n.path) }))
    .concat(knowKeys.map((k) => ({ kind: 'know', key: k.key.replace(/^\//, '') })));
  function palRecent() {
    const docs = palDocs();
    const f = activeTab && !activeTab.ship ? activeTab : {};
    return recentsGet().filter((r) => !(r.kind === f.kind && r.key === f.key)
      && ((r.kind === 'page' ? !nodes.length : !knowHave)
        || docs.some((d) => d.kind === r.kind && d.key === r.key))).slice(0, 10)
      .map((r) => (r.kind === 'page' ? { ...r, label: displayPath(r.key) } : r));
  }
  function palNew() {
    const raw = palIn.value.trim();
    const tp = typedPage(raw);
    if (!tp || nodes.some((n) => n.page && n.path === tp.rn.name)) return null;
    return { key: tp.rn.name, label: tp.rn.dname || tp.rn.dnames ? raw : tp.rn.name };
  }

  function palPaint() {
    const q = palIn.value.trim().toLowerCase();
    const docNames = (d) => (d.label && d.label !== d.key ? [d.label, d.key] : d.key);
    if (palMode === 'open') {
      palRows = q ? ranked(q, palDocs(), docNames).slice(0, 50) : palRecent();
      const made = q && palNew();
      if (made) palRows.push({ kind: 'create', key: made.key, label: made.label });
    } else {
      const acts = ACTIONS.filter(palUsable);
      palRows = (q ? ranked(q, acts, (a) => a.name, palTime)
        : acts.sort((a, b) => palTime(b) - palTime(a))).map((a) => ({ kind: 'action', a }));
      if (q) palRows = palRows.concat(ranked(q, palDocs(), docNames).slice(0, 50));
    }
    palSel = 0;
    palList.textContent = '';
    palRows.forEach((r, i) => {
      const row = document.createElement('div');
      row.className = 'palrow';
      row.id = 'palr' + i;
      row.setAttribute('role', 'option');
      row.dataset.kind = r.kind;
      const name = document.createElement('span');
      name.className = 'palname';
      const home = document.createElement('span');
      home.className = 'palhome muted';
      if (r.kind === 'action') {
        name.textContent = r.a.name;
        home.textContent = r.a.home;
      } else {
        row.dataset.key = r.key;
        const shown = r.label || r.key;
        name.textContent = r.kind === 'create' ? 'Create ' + shown : shown;
        if (r.label && r.label !== r.key) row.title = r.key;
        home.textContent = { page: 'Page', know: 'Memory', create: 'New page' }[r.kind];
      }
      row.append(name, home);
      if (r.kind === 'action' && r.a.keys) {
        const k = document.createElement('kbd');
        k.className = 'palkeys';
        k.textContent = r.a.keys;
        row.append(k);
      }
      row.onmousedown = (e) => e.preventDefault();
      row.onclick = (e) => palRun(i, e);
      palList.append(row);
    });
    if (!palRows.length) {
      const none = document.createElement('div');
      none.className = 'muted palnone';
      none.textContent = palMode === 'open' && !q ? 'no recent pages' : 'nothing matches';
      palList.append(none);
    }
    palMark();
  }
  function palMark() {
    palRows.forEach((_, i) => {
      const row = $('palr' + i);
      const on = i === palSel;
      row.classList.toggle('on', on);
      row.setAttribute('aria-selected', on ? 'true' : 'false');
      if (on) row.scrollIntoView({ block: 'nearest' });
    });
    if (palRows.length) palIn.setAttribute('aria-activedescendant', 'palr' + palSel);
    else palIn.removeAttribute('aria-activedescendant');
  }

  let palKnowing = false;
  function palKnow() {
    if (knowHave || palKnowing) return;
    palKnowing = true;
    loadKnow().then(() => { palKnowing = false; if (!pal.hidden) palPaint(); });
  }
  function palShow(mode = 'cmd') {
    if (!pal.hidden && mode === palMode) { palIn.select(); return; }
    if (pal.hidden) palFrom = document.activeElement;
    palMode = mode;
    pal.setAttribute('aria-label', PAL_MODES[mode].label);
    palIn.setAttribute('aria-label', PAL_MODES[mode].label);
    palIn.placeholder = PAL_MODES[mode].ph;
    pal.hidden = false;
    palIn.value = '';
    palUse = palUseGet();
    palPaint();
    palIn.focus();
    if (mode === 'cmd') palKnow();
  }
  function palClose() {
    if (pal.hidden) return;
    pal.hidden = true;
    const f = palFrom; palFrom = null;
    if (f && f.isConnected) f.focus();
  }
  function palRun(i, ev) {
    const r = palRows[i];
    if (!r) return;
    if (r.kind === 'create') { palCreate(); return; }
    palClose();
    if (r.kind === 'action') {
      palNote(r.a.id);
      palRunning = true;
      try { r.a.run(ev); } finally { palRunning = false; }
      return;
    }
    openIn(r.kind, r.key, { ev });
    drawersClose();
  }
  function palCreate(ev) {
    const typed = palIn.value.trim();
    if (!typed) return;
    const tp = typedPage(typed);
    if (!tp) { st(NO_NAME, false); return; }
    const made = palNew();
    palClose();
    if (made) createNamed(typed);
    else openIn('page', tp.rn.name, { ev });
    drawersClose();
  }
  paletteOpen = () => palShow();   // the ribbon's button (24-tools.js)

  palIn.oninput = () => {
    palPaint();
    if (palMode === 'open' && palIn.value.trim()) palKnow();
  };
  palIn.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!palRows.length) return;
      palSel = (palSel + (e.key === 'ArrowDown' ? 1 : -1) + palRows.length) % palRows.length;
      palMark();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (palMode === 'open' && e.shiftKey) palCreate(e);
      else palRun(palSel, e);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      palClose();
    }
  });
  pal.addEventListener('mousedown', (e) => { if (e.target === pal) palClose(); });

  addEventListener('keydown', (e) => {
    if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey) return;
    const k = e.key.toLowerCase();
    if (k !== 'k' && k !== 'p' && k !== 'o') return;
    e.preventDefault();
    if (k === 'p' && localStorage.edVim === '1' && document.activeElement === src) return;
    if (!$('dlg').hidden) return;
    palShow(k === 'o' ? 'open' : 'cmd');
  }, true);

  window.latPalette = { ids: () => ACTIONS.map((a) => a.id), only: PALETTE_ONLY,
    applies: (id) => { const a = ACTIONS.find((x) => x.id === id); return !!a && (!a.when || !!a.when()); } };

// ── src/26-scad.js ────────────────────────────────────────────────────────

  let scadG = null, scadQ = false, scadLoad = null, scadLive = false;
  const scadHere = () => mode !== 'know' && !grubLoading && curFolder === null && pkind.value === 'scad';
  const scadOn = () => scadLive && scadHere();
  const scadReady = () => (window.LatScad ? Promise.resolve(window.LatScad)
    : scadLoad || (scadLoad = new Promise((ok, no) => {
      const s = document.createElement('script');
      const fail = () => { scadLoad = null; s.remove(); no(); };
      s.src = '/apps/lattice/app/scad.js?h=' + SCAD_H;
      s.onload = () => (window.LatScad ? ok(window.LatScad) : fail());
      s.onerror = fail;
      document.head.append(s);
    })));
  async function scadBlank() {
    let L;
    try { L = await scadReady(); } catch { st('the OpenSCAD template did not load', false); return false; }
    if (!src.value.trim()) { src.value = L.blank; render(); }
    return true;
  }
  function scadFollow() {
    if (!scadQ && (scadG || scadHere())) { scadQ = true; queueMicrotask(scadApply); }
  }
  async function scadApply() {
    scadQ = false;
    if (!scadHere()) { if (scadG) scadG.off(); return; }
    let L;
    try { L = await scadReady(); } catch { st('the OpenSCAD pane did not load', false); return; }
    if (!scadG) {
      scadG = L.shell({
        api, $, st, stWork, errText, isMobile, pageCache, edited,
        here: scadHere,
        src: () => src,
        current: () => current,
        docKey: () => current || (grubPath ? (grubShip || '') + ':' + grubPath : ''),
        remote: () => !!grubShip || !!(current && typeof linkOf === 'function' && linkOf(current)),
        name: () => current || (grubPath ? (typeof sharedName === 'function' ? sharedName(grubPath) : grubPath) : (pname.value || '').trim() || 'untitled'),
        revOf: (name) => { const n = nodes.find((x) => x.page && x.path === name); return n ? n.rev : null; },
        editable: () => !src.readOnly && viewingRev === null && (!!current || !!grubPath),
        live: () => scadLive,
        setLive: (on) => { scadLive = !!on; },
        refresh: () => refreshPreview(),
        toEdit: () => { if (activeTab && activeTab.read) setRead(false); },
        savePage: async (name, kind, body, fresh) => {
          const known = nodes.some((n) => n.page && n.path === name);
          const url = api + '/page-save?name=' + encodeURIComponent(name) + '&type=' + kind;
          const r = await mutate(url + (fresh ? '&new=1' : ''), { method: 'POST', body });
          if (r && r.ok) {
            if (!known) { addTreeNode(name, kind); snapTree(); renderTree(); }
            bustPages(name);
          }
          return r;
        },
      });
    }
    scadG.follow();
  }
  addEventListener('lattheme', () => { if (scadG) scadG.retheme(); });

// ── src/26-writer.js ──────────────────────────────────────────────────────
  const RICH = {
    fodt: { lib: 'LatWriter', js: 'writer.js', h: WRITER_H, tag: 'lat-writer', ed: 'Writer editor', a: 'a Writer document' },
    fods: { lib: 'LatSheet', js: 'sheet.js', h: SHEET_H, tag: 'lat-sheet', ed: 'spreadsheet editor', a: 'a spreadsheet' },
    geojson: { lib: 'LatMap', js: 'map.js', h: MAP_H, tag: 'lat-map', ed: 'map view', a: 'a map' },
  };
  const isRich = (k) => Object.prototype.hasOwnProperty.call(RICH, k);
  const richLib = (k) => (isRich(k) && window[RICH[k].lib]) || null;
  const richOf = (t) => (/^\{/.test(t) && /"type"\s*:\s*"FeatureCollection"/.test(t.slice(0, 65536)) ? 'geojson'
    : !/^(<\?xml[^>]*>\s*)?<office:document[\s/>]/.test(t) ? ''
    : /office:mimetype="application\/vnd\.oasis\.opendocument\.spreadsheet/.test(t.slice(0, 8192)) || /<office:spreadsheet[\s>]/.test(t) ? 'fods' : 'fodt');
  let wr = null, wrSeq = 0, wrQ = false;
  const wrLoad = {}, wrHosts = {};
  let wrDoc = 0, wrFor = null, wrFocusNext = null;
  const wrFocusMatches = (doc) => !!wrFocusNext && wrFocusNext.tab === doc.tab && wrFocusNext.n === doc.n && wrFocusNext.k === doc.k;
  const writerNewDoc = () => { wrDoc++; wrFocusNext = null; };
  const wrSrc = new Map();     // page -> why it shows as XML
  const wrKey = () => current || (grubPath ? (grubShip || '') + ':' + grubPath : '');
  const richHere = () => (mode !== 'know' && !grubLoading && curFolder === null && isRich(pkind.value) ? pkind.value : '');
  const writerSourceOn = () => !!richHere() && wrSrc.has(wrKey());
  const writerReady = (k = 'fodt') => (richLib(k) ? Promise.resolve(richLib(k))
    : wrLoad[k] || (wrLoad[k] = new Promise((ok, no) => {
      const s = document.createElement('script');
      const fail = () => { wrLoad[k] = null; s.remove(); no(); };
      s.src = '/apps/lattice/app/' + RICH[k].js + '?h=' + RICH[k].h;
      s.onload = () => (richLib(k) ? ok(richLib(k)) : fail());
      s.onerror = fail;
      document.head.append(s);
    })));
  const wrX = (f, b, k = 'fodt') => (richLib(k) ? richLib(k).extract[f](b) : (writerReady(k).then(() => rpSoon(), () => {}), []));
  const wrNote = document.createElement('div');
  wrNote.className = 'lnkcf';
  wrNote.hidden = true;
  $('docarea').before(wrNote);
  function wrBox(k, msg) {
    const wrHost = wrHosts[k] || (wrHosts[k] = document.createElement(RICH[k].tag));
    for (const o of Object.keys(wrHosts)) if (o !== k) wrHosts[o].hidden = true;
    wrHost.hidden = false;
    if (wrHost.parentNode !== src.parentNode) src.parentNode.append(wrHost);
    if (msg) {
      wrHost.replaceChildren($('wrload').content.cloneNode(true));
      const c = current && pageCache.get(current);
      wrHost.firstChild.textContent = msg;
      wrHost.lastChild.srcdoc = (c && c.html) || '';
    }
    return wrHost;
  }
  function wrShow(on) {
    if (!on) for (const o of Object.keys(wrHosts)) wrHosts[o].hidden = true;
    src.style.visibility = hl.style.visibility = on ? 'hidden' : '';
  }
  function srcExec(fn) {
    const had = document.activeElement, vis = src.style.visibility;
    src.style.visibility = '';
    let ok = false;
    try { src.focus({ preventScroll: true }); ok = document.activeElement === src && fn(); } catch {}
    src.style.visibility = vis;
    src.blur();
    if (had && had !== src && had.focus) try { had.focus({ preventScroll: true }); } catch {}
    return ok;
  }
  function mapWrite(t) {
    const old = src.value;
    if (t === old) return;
    const n = Math.min(old.length, t.length);
    let a = 0, b = 0;
    while (a < n && old.charCodeAt(a) === t.charCodeAt(a)) a++;
    while (b < n - a && old.charCodeAt(old.length - 1 - b) === t.charCodeAt(t.length - 1 - b)) b++;
    const ins = t.slice(a, t.length - b);
    const ok = srcExec(() => {
      src.setSelectionRange(a, old.length - b);
      return document.execCommand(ins ? 'insertText' : 'delete', false, ins);
    });
    if (!ok || src.value !== t) { src.value = t; edited(); }
  }
  const mapUndo = (redo) => srcExec(() => document.execCommand(redo ? 'redo' : 'undo'));
  let tileSt = null;
  const tileLast = () => { try { return JSON.parse(localStorage.latTiles || 'null'); } catch { return null; } };
  const tileDesk = () => {
    const d = window.__TAURI__ && window.__TAURI__.core;
    return d ? d.invoke('map_token_status').then((on) => !!on, () => false) : false;
  };
  const tileStatus = () => tileSt || (tileSt = Promise.all([
    fetch(api + '/tile-status').then((r) => (r.ok ? r.json() : Promise.reject(new Error('tile-status ' + r.status)))),
    tileDesk(),
  ]).then(([j, desk]) => {
    const t = { token: !!j.token || desk, max: +j.max || 17, styles: j.styles, url: '/apps/lattice/tile/{s}/{z}/{x}/{y}' };
    try { localStorage.latTiles = JSON.stringify(t); } catch {}
    return t;
  }).catch(() => { tileSt = null; return tileLast(); }));
  addEventListener('storage', (e) => {
    if (e.key !== 'latTilesAt') return;
    tileSt = null;
    if (wrFor && wrFor.k === 'geojson') wrFor = null;
    if (!$('docarea').hidden) writerFollow();
  });
  const isRemoteDoc = () => !!grubShip || !!(current && typeof linkOf === 'function' && linkOf(current));
  const mapLayer = async (name) => {
    if (isRemoteDoc()) return null;
    const d = await bodyRead(String(name));
    return d && d.kind === 'geojson' ? d.body : null;
  };
  function writerFollow() {
    if (!wrQ) { wrQ = true; queueMicrotask(writerApply); }
  }
  function writerApply() {
    wrQ = false;
    const why = writerSourceOn() && wrSrc.get(wrKey());
    wrNote.hidden = !why;
    wrNote.textContent = why;
    const k = richHere();
    if (!k || writerSourceOn()) return writerOff();
    const kept = k === 'geojson' && current === 'orrery/map' && keptKnown.get(current) !== false;
    const body = src.value, ed = !src.readOnly && viewingRev === null && !kept;
    const docName = current || (grubPath ? (typeof sharedName === 'function' ? sharedName(grubPath) : grubPath) : '');
    const docKey = wrKey();
    const remoteDoc = isRemoteDoc();
    wrShow(true);
    const doc = { tab: activeTab, n: wrDoc, k };
    if (wr && wrFor && wrFor.tab === doc.tab && wrFor.n === doc.n && wrFor.k === k && wr.base() === body) {
      wrBox(k);
      const r = wr.setEditable(ed);
      if (wrFocusNext) { const f = wrFocusMatches(doc); wrFocusNext = null; if (f && wr.focus) wr.focus(); }
      return r;
    }
    if (wr && wrFor && wrFor.tab === doc.tab && wrFor.n === doc.n && wrFor.k === k && wr.update && wr.update(body) !== false) {
      wrBox(k);
      return wr.setEditable(ed);
    }
    writerDrop();
    if (!richLib(k)) wrBox(k, 'Loading the ' + RICH[k].ed + '…');
    const my = wrSeq;
    Promise.all([writerReady(k), k === 'geojson' ? tileStatus() : null]).then(([LW, tiles]) => {
      if (my !== wrSeq || src.value !== body || richHere() !== k || writerSourceOn()) return;
      const opts = { text: body, editable: ed, name: docName, docKey, cur: () => src.value, onChange: writerChanged,
        onText: (t) => { src.value = t; edited(); flushFresh(); }, onEditEnd: () => flushFresh(),
        onRefuse: (e) => { wrSaid = true; wrWhy = 'not saved: ' + e; st(wrWhy, false); } };
      if (k === 'geojson') Object.assign(opts, { onText: mapWrite, undo: () => mapUndo(false), redo: () => mapUndo(true),
        tiles, layer: mapLayer, md: (t) => mdToHtml(String(t)), openSettings: () => latOpenSettings('maps'),
        openPage: remoteDoc ? null : (n) => openPage(String(n)) });
      const c = LW.mount(wrBox(k), opts);
      if (c.error) { wrFocusNext = null; wrSrc.set(wrKey(), c.error); writerApply(); } else {
        wr = c; wrFor = doc;
        const wantFocus = wrFocusMatches(doc);
        wrFocusNext = null;
        if (wantFocus && c.focus) c.focus();
      }
    }, () => { if (my === wrSeq) { wrFocusNext = null; wrBox(k, 'The ' + RICH[k].ed + ' did not load. Source in the page menu shows the XML.'); } });
  }
  function writerChanged() {
    dirty = everTyped = true;
    clearTimeout(autoTimer);
  }
  let wrSaid = false, wrWhy = '';
  const wrLive = () => !!wr && !!wrFor && wrFor.tab === activeTab && wrFor.n === wrDoc;
  function writerSync() {
    if (!wrLive()) return true;
    wrSaid = false;
    if (wr.sync() !== false) return true;
    if (!wrSaid) {
      wrWhy = 'not saved: the edit in progress could not be written. Finish or undo it, then save';
      st(wrWhy, false);
    }
    return false;
  }
  function writerDrop() {
    wrSeq++;
    if (wr) wr.destroy();
    wr = null;
  }
  function writerOff() {
    wrFocusNext = null;
    writerSync();
    writerDrop();
    for (const o of Object.keys(wrHosts)) wrHosts[o].replaceChildren();
    wrShow(false);
  }
  function writerSource(on) {
    writerSync();
    if (on) wrSrc.set(wrKey(), ''); else wrSrc.delete(wrKey());
    writerApply();
    flushFresh();
  }
  function kindSwitchOk(to) {
    const t = src.value.trim();
    const from = current ? curKind : !t ? to : richOf(t) || 'text';
    if (from === to || (!isRich(from) && !isRich(to))) return true;
    st(isRich(from) ? RICH[from].a + ' cannot change kind' : 'a page with text cannot become ' + RICH[to].a, false);
    return false;
  }
  const kindBack = () => curKind || richOf(src.value.trim()) || 'md';
  async function writerBlank(k = 'fodt') {
    const tab = activeTab, n = wrDoc;
    let LW;
    try { LW = await writerReady(k); } catch { st('the ' + RICH[k].ed + ' did not load', false); return false; }
    if (activeTab !== tab || wrDoc !== n || richHere() !== k) return false;
    src.value = LW.blank;
    wrSrc.delete(wrKey());
    wrFocusNext = { tab, n, k };
    render();
    return true;
  }

// ── src/27-vim.js ─────────────────────────────────────────────────────────
/* ============================================================================
   VIM MODE for the lattice code editor.
   Self-contained vanilla JS, no dependencies. Operates on <textarea id="src">.
   ============================================================================ */
(function vimMode(){
  "use strict";

  var ta = document.getElementById("src");
  if(!ta) return;

  /* ---- persisted on/off flag (same pattern as edNT / edNC) ---- */
  var LS = "edVim";
  function vimOn(){ return localStorage.getItem(LS) === "1" && !isRich(pkind.value); }   // default OFF

  /* ---- mode indicator element (created once, lives by the status bar) ---- */
  var ind = document.createElement("span");
  ind.id = "vimInd";
  ind.style.cssText =
    "display:none;margin-left:8px;padding:1px 6px;border-radius:3px;"+
    "font:11px/1.6 monospace;font-weight:bold;letter-spacing:.5px;"+
    "color:#fff;background:#666;vertical-align:middle;";
  var stEl = document.getElementById("status");
  if(stEl && stEl.parentNode) stEl.parentNode.insertBefore(ind, stEl.nextSibling);
  else document.body.appendChild(ind);

  /* ---- state ---- */
  var MODE = "normal";        // "normal" | "insert" | "visual"
  var pending = "";           // pending operator/prefix: d c y g r f F t T
  var count = "";             // numeric count prefix (digits as a string)
  var reg = "";               // single unnamed register contents
  var regLinewise = false;    // was the register captured linewise?
  var visAnchor = 0;          // selection anchor index for visual mode
  var visCaret = 0;           // moving head of the visual selection
  var cmdActive = false;      // ex command-line (:) active?
  var cmdBuf = "";            // the typed ex command (without the leading :)

  /* ---- fire input so the live content preview refreshes ---- */
  function fireInput(){ ta.dispatchEvent(new Event("input", { bubbles:true })); }

  /* ---- indicator ---- */
  function setInd(){
    if(!vimOn()){ ind.style.display = "none"; drawCur(); return; }
    ind.style.display = "inline-block";
    var pv = document.getElementById("ws");
    if(pv && pv.classList.contains("vp")){
      ind.textContent = "-- PREVIEW --"; ind.style.background = "#607d8b"; drawCur(); return;
    }
    if(cmdActive){ ind.textContent = ":" + cmdBuf; ind.style.background = "#455a64"; return; }
    var label, bg;
    if(MODE === "insert"){ label = "-- INSERT --"; bg = "#2e7d32"; }
    else if(MODE === "visual"){ label = "-- VISUAL --"; bg = "#8e24aa"; }
    else { label = "-- NORMAL --"; bg = "#1565c0"; }
    if(pending || count) label += " " + count + pending;
    ind.textContent = label;
    ind.style.background = bg;
    drawCur();
  }

  /* ============================================================================
     THE CURSOR'S SHAPE: a block over the character in normal, visual and
     operator-pending (the : line too, which leaves the cursor where it was),
     an underline while r waits for its character, and the textarea's own bar
     in insert and with vim off. A textarea draws only a bar, so the block is
     an element over the editor, placed on the character as the highlight
     overlay (#hl) lays it out: that is the text on screen, and since the
     overlay is kept in step with every keystroke (hlSplice, 25-editor.js)
     and draws with the textarea's metrics, it is where a typed character
     lands. Redrawn at once on every key (setInd), and on the overlay's
     repaints, scroll, focus, clicks, resizes and font loads.
     ============================================================================ */
  var cur = document.createElement("div");
  cur.className = "vimcur";
  cur.setAttribute("aria-hidden", "true");
  cur.hidden = true;
  function curShape(){
    if(!vimOn() || MODE === "insert" || document.activeElement !== ta) return "";
    var ws = document.getElementById("ws");
    if(ws && ws.classList.contains("vp")) return "";
    return pending === "r" ? "under" : "block";
  }
  function hlAt(i){
    var w = document.createTreeWalker(hl, NodeFilter.SHOW_TEXT), n, last = null;
    while((n = w.nextNode())){ if(i < n.length) return [n, i]; i -= n.length; last = n; }
    return last ? [last, last.length] : null;
  }
  function drawCur(){
    var shape = curShape(), v = val();
    var ok = shape && hl && hl.textContent === v + "\n";
    ta.classList.toggle("vim-block", !!ok);
    if(!ok){ cur.hidden = true; return; }
    var box = ta.parentNode;
    if(cur.parentNode !== box) box.appendChild(cur);
    var p = MODE === "visual" ? visCaret : pos();
    var two = (v.charCodeAt(p) & 0xfc00) === 0xd800;
    var a = hlAt(p), b = hlAt(p + (two ? 2 : 1));
    if(!a || !b){ cur.hidden = true; return; }
    var r = document.createRange();
    r.setStart(a[0], a[1]); r.setEnd(b[0], b[1]);
    var rs = r.getClientRects(), rc = null;
    for(var i = rs.length - 1; i >= 0 && !rc; i--) if(rs[i].width > 0) rc = rs[i];
    var ch = v.slice(p, p + (two ? 2 : 1));
    if(!rc){
      var mk = document.createElement("span"), par;
      mk.textContent = "\u200b";
      r.collapse(true); r.insertNode(mk);
      rs = mk.getClientRects(); rc = rs[rs.length - 1];
      par = mk.parentNode; mk.remove(); par.normalize();
    }
    if(!rc){ cur.hidden = true; return; }
    var tb = ta.getBoundingClientRect(), bb = box.getBoundingClientRect();
    var mid = rc.top + rc.height / 2;
    if(mid < tb.top + ta.clientTop || mid > tb.top + ta.clientTop + ta.clientHeight
       || rc.left < tb.left || rc.left >= tb.left + ta.clientLeft + ta.clientWidth){
      cur.hidden = true; return;
    }
    cur.className = "vimcur" + (shape === "under" ? " under" : "");
    cur.textContent = (ch === "" || ch === "\n" || ch === "\t") ? " " : ch;
    cur.hidden = false;
    var lh = parseFloat(getComputedStyle(hl).lineHeight) || rc.height;
    cur.style.left = (rc.left - bb.left - box.clientLeft) + "px";
    cur.style.top = (mid - lh / 2 - bb.top - box.clientTop) + "px";
    cur.style.height = lh + "px";
    cur.style.width = rc.width > 0 ? rc.width + "px" : "";
  }
  var curRaf = 0;
  function curSoon(){ if(!curRaf) curRaf = requestAnimationFrame(function(){ curRaf = 0; drawCur(); }); }
  hlPainted = drawCur;
  ta.addEventListener("scroll", drawCur);
  ta.addEventListener("focus", curSoon);
  ta.addEventListener("blur", drawCur);
  document.addEventListener("selectionchange", function(){ if(vimOn()) curSoon(); });
  window.addEventListener("resize", curSoon);
  if(window.ResizeObserver) new ResizeObserver(curSoon).observe(ta);
  if(document.fonts && document.fonts.addEventListener) document.fonts.addEventListener("loadingdone", curSoon);
  window.addEventListener("storage", curSoon);

  /* ---- caret / buffer helpers ---- */
  function val(){ return ta.value; }
  function pos(){ return ta.selectionStart; }
  function setPos(p){ p = clamp(p, 0, val().length); ta.selectionStart = ta.selectionEnd = p; }
  function setSel(a, b){ ta.selectionStart = a; ta.selectionEnd = b; }
  function clamp(n, lo, hi){ return n < lo ? lo : (n > hi ? hi : n); }

  function pairAt(v, i){ return (v.charCodeAt(i) & 0xfc00) === 0xd800 && (v.charCodeAt(i + 1) & 0xfc00) === 0xdc00; }
  function oneChar(k){ return k.length === 1 || (k.length === 2 && pairAt(k, 0)); }
  function nextCh(p){ return p + (pairAt(val(), p) ? 2 : 1); }
  function prevCh(p){ return p - (p >= 2 && pairAt(val(), p - 2) ? 2 : 1); }
  function fwdCh(p, n, hi){ while(n-- > 0 && p < hi) p = nextCh(p); return p < hi ? p : hi; }
  function backCh(p, n, lo){ while(n-- > 0 && p > lo) p = prevCh(p); return p > lo ? p : lo; }
  function snapCh(p){ return p > 0 && pairAt(val(), p - 1) ? p - 1 : p; }

  function lineStart(p){ if(p <= 0) return 0; var i = val().lastIndexOf("\n", p - 1); return i + 1; }
  function lineEnd(p){ var v = val(); var i = v.indexOf("\n", p); return i < 0 ? v.length : i; }
  function lineText(p){ return val().slice(lineStart(p), lineEnd(p)); }
  function col(p){ return p - lineStart(p); }
  function lineLastCol(p){ var s = lineStart(p), e = lineEnd(p); return e > s ? prevCh(e) : s; }
  function normClamp(p){
    var ls = lineStart(p), le = lineEnd(p);
    if(le === ls) return ls;              // empty line
    return snapCh(clamp(p, ls, le - 1));
  }
  function firstNonBlank(p){
    var ls = lineStart(p), le = lineEnd(p), v = val(), i = ls;
    while(i < le && (v[i] === " " || v[i] === "\t")) i++;
    return i < le ? i : ls;
  }
  function fixCaret(){
    if(MODE === "insert") return;
    var p = pos(), last = lineLastCol(p);
    if(p > last) setPos(last);
    else if(snapCh(p) !== p) setPos(snapCh(p));
  }

  /* ============================================================================
     EDIT PRIMITIVES — use execCommand so native undo + preview both work.
     ============================================================================ */
  function tryExec(cmd, arg){
    try{
      if(cmd === "insertText") return document.execCommand("insertText", false, arg);
      if(cmd === "delete") return document.execCommand("delete", false, null);
    }catch(e){}
    return false;
  }
  function replaceRange(a, b, text, caret){
    if(ta.readOnly) return false;
    a = clamp(a, 0, val().length);
    b = clamp(b, 0, val().length);
    if(a > b){ var t = a; a = b; b = t; }
    ta.focus();
    setSel(a, b);
    var ok = false;
    if(a === b){
      if(text.length) ok = tryExec("insertText", text) || ta.setRangeText(text, a, b, "end") === undefined;
      else ok = true;
    } else if(text.length === 0){
      ok = tryExec("delete") || (ta.setRangeText("", a, b, "end") === undefined);
    } else {
      ok = tryExec("insertText", text) || (ta.setRangeText(text, a, b, "end") === undefined);
    }
    if(typeof caret === "number") setPos(caret);
    fireInput();
    return ok;
  }
  function insertAt(p, text){ replaceRange(p, p, text, p + text.length); }
  function deleteRange(a, b, caret){ replaceRange(a, b, "", typeof caret === "number" ? caret : Math.min(a, b)); }

  /* ---- register ---- */
  function yank(a, b, linewise){
    var v = val(); a = clamp(a, 0, v.length); b = clamp(b, 0, v.length);
    if(a > b){ var t = a; a = b; b = t; }
    var text = v.slice(a, b);
    if(linewise && text.charAt(text.length - 1) !== "\n") text += "\n";
    reg = text; regLinewise = !!linewise;
  }

  /* ============================================================================
     MODE SWITCHING
     ============================================================================ */
  function toInsert(){ MODE = "insert"; pending = ""; count = ""; setInd(); }
  function toNormal(){
    if(MODE === "insert"){                 // vim steps caret left when leaving insert
      var p = pos(), ls = lineStart(p);
      if(p > ls) setPos(prevCh(p));
    }
    MODE = "normal"; pending = ""; count = ""; fixCaret(); setInd();
  }
  function toVisual(){ MODE = "visual"; visAnchor = pos(); visCaret = pos(); pending = ""; count = ""; visSync(); setInd(); }

  /* ============================================================================
     VISUAL selection helpers (charwise, inclusive of char under caret)
     ============================================================================ */
  function visRange(){
    var a = visAnchor, b = visCaret;
    var lo = Math.min(a, b), hi = nextCh(Math.max(a, b));
    return [lo, clamp(hi, 0, val().length)];
  }
  function visSync(){
    if(MODE !== "visual") return;
    var r = visRange();
    setSel(r[0], r[1]);
  }

  /* ============================================================================
     MOTIONS
     ============================================================================ */
  function charClass(c){
    if(c === undefined || c === "\n") return "nl";
    if(c === " " || c === "\t") return "sp";
    if(/[A-Za-z0-9_]/.test(c)) return "w";
    return "p";                            // punctuation
  }
  function wordFwd(p, n){
    var v = val(), len = v.length;
    for(var k = 0; k < n; k++){
      if(p >= len) break;
      var cls = charClass(v[p]);
      if(cls !== "sp" && cls !== "nl") while(p < len && charClass(v[p]) === cls) p++;
      while(p < len && (charClass(v[p]) === "sp" || charClass(v[p]) === "nl")) p++;
    }
    return clamp(p, 0, len);
  }
  function wordBack(p, n){
    var v = val();
    for(var k = 0; k < n; k++){
      if(p <= 0) break;
      p--;
      while(p > 0 && (charClass(v[p]) === "sp" || charClass(v[p]) === "nl")) p--;
      if(p <= 0){ p = 0; break; }
      var cls = charClass(v[p]);
      while(p > 0 && charClass(v[p - 1]) === cls) p--;
    }
    return clamp(p, 0, v.length);
  }
  function wordEnd(p, n){
    var v = val(), len = v.length;
    for(var k = 0; k < n; k++){
      if(p >= len - 1){ p = len - 1 < 0 ? 0 : len - 1; break; }
      p = nextCh(p);
      while(p < len && (charClass(v[p]) === "sp" || charClass(v[p]) === "nl")) p++;
      if(p >= len){ p = len - 1; break; }
      var cls = charClass(v[p]);
      while(p + 1 < len && charClass(v[p + 1]) === cls) p++;
    }
    return snapCh(clamp(p, 0, len));
  }
  function changeWordEnd(p, n){
    var v = val();
    if(charClass(v[p]) === "sp" || charClass(v[p]) === "nl") return wordFwd(p, n);
    return clamp(nextCh(wordEnd(p, n)), p, v.length);
  }
  function vertical(p, delta){
    var v = val(), c = col(p), cur = p;
    if(delta > 0){
      for(var i = 0; i < delta; i++){
        var e = lineEnd(cur);
        if(e >= v.length) break;          // last line
        cur = e + 1;
      }
    } else {
      for(var j = 0; j < -delta; j++){
        var s = lineStart(cur);
        if(s === 0) break;                // first line
        cur = lineStart(s - 1);
      }
    }
    var ns = lineStart(cur), maxc = MODE === "visual" ? lineEnd(cur) : lineLastCol(cur);
    return snapCh(clamp(ns + c, ns, maxc));
  }
  function paraFwd(p, n){
    var v = val(), len = v.length, i = p;
    for(var k = 0; k < n; k++){
      var e = lineEnd(i); i = e >= len ? len : e + 1;
      while(i < len){
        var ls = lineStart(i), le = lineEnd(i);
        if(le === ls) break;              // blank line
        i = le >= len ? len : le + 1;
      }
    }
    return clamp(i, 0, len);
  }
  function paraBack(p, n){
    var i = p;
    for(var k = 0; k < n; k++){
      var s = lineStart(i);
      i = s > 0 ? s - 1 : 0;
      i = lineStart(i);
      while(i > 0){
        var ls = lineStart(i), le = lineEnd(i);
        if(le === ls) break;              // blank line
        i = lineStart(i - 1);
      }
    }
    return clamp(i, 0, val().length);
  }
  function findChar(p, ch, forward, till){
    var v = val(), ls = lineStart(p), le = lineEnd(p);
    if(forward){
      for(var i = nextCh(p); i < le; i++) if(v.startsWith(ch, i)) return till ? prevCh(i) : i;
    } else {
      for(var j = p - 1; j >= ls; j--) if(v.startsWith(ch, j)) return till ? j + ch.length : j;
    }
    return -1;
  }
  function lastLineStart(){ var v = val(); var i = v.lastIndexOf("\n"); return i === -1 ? 0 : i + 1; }
  function gotoLine(lineNo){
    var v = val(), idx = 0, cur = 1;
    if(lineNo <= 1) return firstNonBlank(0);
    while(cur < lineNo){
      var nl = v.indexOf("\n", idx);
      if(nl === -1) return firstNonBlank(lineStart(v.length));
      idx = nl + 1; cur++;
    }
    return firstNonBlank(idx);
  }

  /* ============================================================================
     LINEWISE span helpers (for dd/cc/yy/dj/dk and operator linewise motions)
     ============================================================================ */
  function lineSpan(p, cnt){
    var start = lineStart(p), end = start, v = val();
    for(var k = 0; k < cnt; k++){
      var le = lineEnd(end);
      if(le < v.length) end = le + 1;     // include the newline
      else { end = le; break; }
    }
    return [start, end];
  }
  function linewiseYank(p, cnt){
    var sp = lineSpan(p, cnt);
    yank(sp[0], sp[1], true);
  }
  function linewiseDelete(p, cnt){
    var v = val(), sp = lineSpan(p, cnt), a = sp[0], b = sp[1];
    yank(a, b, true);
    if(b >= v.length && a > 0 && v[a - 1] === "\n") a = a - 1;   // last line: eat preceding \n
    deleteRange(a, b, 0);
    setPos(firstNonBlank(clamp(a, 0, val().length)));
  }
  function linewiseChange(p, cnt){
    var sp = lineSpan(p, cnt), a = sp[0], b = sp[1], v = val();
    yank(a, b, true);
    var delTo = (b > a && v[b - 1] === "\n") ? b - 1 : b;
    deleteRange(a, delTo, a);
    setPos(a);
    toInsert();
  }

  /* ============================================================================
     PASTE
     ============================================================================ */
  function paste(after){
    if(reg === "") return;
    var p = pos(), v = val();
    if(regLinewise){
      var text = reg;
      if(text.charAt(text.length - 1) !== "\n") text += "\n";
      if(after){
        var le = lineEnd(p);
        if(le >= v.length){
          insertAt(v.length, "\n" + text.replace(/\n$/, ""));
          setPos(firstNonBlank(lineStart(val().length)));
        } else {
          insertAt(le + 1, text);
          setPos(firstNonBlank(le + 1));
        }
      } else {
        var ls = lineStart(p);
        insertAt(ls, text);
        setPos(firstNonBlank(ls));
      }
    } else {
      var at = after ? (v.length === 0 || v[p] === "\n" ? p : nextCh(p)) : p;
      insertAt(at, reg);
      setPos(normClamp(at + reg.length - 1));
    }
  }

  /* ============================================================================
     OPERATOR + MOTION (charwise) — returns {end, linewise} or null.
     ============================================================================ */
  function operatorMotion(op, key, n){
    var p = pos();
    switch(key){
      case "w": return { end: op === "c" ? changeWordEnd(p, n) : wordFwd(p, n), linewise:false };
      case "b": return { end: wordBack(p, n), linewise:false };
      case "e": return { end: nextCh(wordEnd(p, n)), linewise:false };
      case "h": return { end: backCh(p, n, lineStart(p)), linewise:false };
      case "l": case " ": return { end: fwdCh(p, n, lineEnd(p)), linewise:false };
      case "0": return { end: lineStart(p), linewise:false };
      case "^": return { end: firstNonBlank(p), linewise:false };
      case "$": return { end: lineEnd(vertical(p, n - 1)), linewise:false };
      case "j": return { linewiseFrom: p, linewiseCount: n + 1, linewise:true };
      case "k": {
        var top = p;
        for(var i = 0; i < n; i++){ var ls = lineStart(top); if(ls === 0) break; top = lineStart(ls - 1); }
        return { linewiseFrom: top, linewiseCount: countLines(top, p) + 1, linewise:true };
      }
      case "G": {
        var destStart = count ? lineStart(gotoLine(parseInt(count, 10))) : lastLineStart();
        var lo = Math.min(p, destStart);
        return { linewiseFrom: lo, linewiseCount: countLines(lo, Math.max(p, destStart)) + 1, linewise:true };
      }
      default: return null;
    }
  }
  function countLines(a, b){
    var lo = Math.min(a, b), hi = Math.max(a, b), c = 0, v = val();
    for(var i = lo; i < hi; i++) if(v[i] === "\n") c++;
    return c;
  }
  function applyCharOp(op, a, b){
    if(a > b){ var t = a; a = b; b = t; }
    yank(a, b, false);
    if(op === "y"){ setPos(normClamp(a)); return; }
    deleteRange(a, b, a);
    if(op === "c"){ setPos(a); toInsert(); }
    else fixCaret();
  }
  function applyLinewiseOp(op, from, cnt){
    if(op === "y"){ linewiseYank(from, cnt); setPos(firstNonBlank(lineStart(from))); }
    else if(op === "c"){ setPos(from); linewiseChange(from, cnt); }
    else linewiseDelete(from, cnt);   // caret handling inside
  }

  /* ============================================================================
     COUNT helper
     ============================================================================ */
  function eff(){ return count === "" ? 1 : parseInt(count, 10); }
  function reset(){ pending = ""; count = ""; }

  /* ============================================================================
     EX COMMAND LINE  ( :w  :wa  :waq  ... all save the file )
     ============================================================================ */
  function cmdSave(){
    var sb = document.getElementById("save");   // the editor's Save button
    if(!sb) return;
    if(typeof sb.onclick === "function") sb.onclick(); else sb.click();
  }
  function runCmd(raw){
    var c = raw.trim();
    if(c.charAt(c.length - 1) === "!") c = c.slice(0, -1);   // tolerate a force !
    if(c === "w" || c === "wa" || c === "waq" || c === "wq" || c === "x"){ cmdSave(); return; }
    if(c === "") return;
    var st = document.getElementById("status");
    if(st) st.textContent = "not an editor command: :" + c;
  }
  function cmdKey(e){
    var k = e.key;
    if(k === "Escape" || (e.ctrlKey && k === "[")){ cmdActive = false; setInd(); return; }
    if(k === "Enter"){ var c = cmdBuf; cmdActive = false; setInd(); runCmd(c); return; }
    if(k === "Backspace"){
      if(cmdBuf.length === 0) cmdActive = false;   // backspace past the : exits
      else cmdBuf = cmdBuf.slice(0, -1);
      setInd(); return;
    }
    if(k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey){ cmdBuf += k; setInd(); }
  }

  /* ============================================================================
     NORMAL / VISUAL key handling. Returns true if consumed.
     ============================================================================ */
  function handleKey(e){
    var k = e.key;

    if(k === "Shift" || k === "Control" || k === "Alt" || k === "Meta") return true;

    if(k === "Escape" || (e.ctrlKey && k === "[")){
      if(MODE === "visual"){ var c = pos(); MODE = "normal"; setPos(normClamp(c)); }
      reset(); setInd(); return true;
    }
    if(e.ctrlKey && (k === "r" || k === "R")){
      if(!ta.readOnly) try{ document.execCommand("redo"); }catch(x){}
      fireInput(); reset(); fixCaret(); setInd(); return true;
    }

    if(pending === "r"){
      var n0 = eff(); pending = "";
      if(oneChar(k)){
        var p0 = pos(), le0 = lineEnd(p0), e0 = p0, ri;
        for(ri = 0; ri < n0 && e0 < le0; ri++) e0 = nextCh(e0);
        if(ri === n0){
          var rep = ""; for(ri = 0; ri < n0; ri++) rep += k;
          replaceRange(p0, e0, rep, p0 + rep.length - k.length);
        }
      }
      count = ""; setInd(); return true;
    }
    if(pending === "f" || pending === "F" || pending === "t" || pending === "T"){
      var fwd = (pending === "f" || pending === "t");
      var till = (pending === "t" || pending === "T");
      var nF = eff(); pending = "";
      if(oneChar(k)){
        var base = (MODE === "visual") ? visCaret : pos();
        var target = base;
        for(var ci = 0; ci < nF; ci++){
          var r = findChar(target, k, fwd, till);
          if(r === -1){ target = base; break; }
          target = r;
        }
        if(target !== base){
          if(MODE === "visual"){ visCaret = target; visSync(); }
          else { setPos(target); fixCaret(); }
        }
      }
      count = ""; setInd(); return true;
    }
    if(pending === "g"){
      pending = "";
      if(k === "g"){
        var dest = count ? gotoLine(eff()) : firstNonBlank(0);
        if(MODE === "visual"){ visCaret = dest; visSync(); }
        else { setPos(dest); fixCaret(); }
      }
      count = ""; setInd(); return true;
    }

    if(/^[0-9]$/.test(k) && !(k === "0" && count === "")){
      count += k; setInd(); return true;
    }

    var n = eff();

    if(pending === "d" || pending === "c" || pending === "y"){
      var op = pending;
      if((op === "d" && k === "d") || (op === "c" && k === "c") || (op === "y" && k === "y")){
        reset(); applyLinewiseOp(op, pos(), n); setInd(); return true;
      }
      var mv = operatorMotion(op, k, n);
      reset();
      if(mv === null){ setInd(); return true; }        // unknown motion cancels
      if(mv.linewise) applyLinewiseOp(op, mv.linewiseFrom, mv.linewiseCount);
      else applyCharOp(op, pos(), mv.end);
      setInd(); return true;
    }

    if(MODE === "visual"){
      var vc = visCaret, moved = null;
      switch(k){
        case "h": case "ArrowLeft":  moved = backCh(vc, n, 0); break;
        case "l": case "ArrowRight": case " ": moved = fwdCh(vc, n, val().length); break;
        case "j": case "ArrowDown":  moved = vertical(vc, n); break;
        case "k": case "ArrowUp":    moved = vertical(vc, -n); break;
        case "w": moved = wordFwd(vc, n); break;
        case "b": moved = wordBack(vc, n); break;
        case "e": moved = wordEnd(vc, n); break;
        case "0": moved = lineStart(vc); break;
        case "^": moved = firstNonBlank(vc); break;
        case "$": moved = lineLastCol(vc); break;
        case "{": moved = paraBack(vc, n); break;
        case "}": moved = paraFwd(vc, n); break;
        case "G": moved = count ? gotoLine(n) : firstNonBlank(lastLineStart()); break;
        case "g": pending = "g"; setInd(); return true;
        case "f": case "F": case "t": case "T": pending = k; setInd(); return true;
      }
      if(moved !== null){ visCaret = clamp(moved, 0, val().length); visSync(); reset(); setInd(); return true; }

      var r2 = visRange(), a = r2[0], b = r2[1];
      switch(k){
        case "d": case "x": yank(a, b, false); deleteRange(a, b, a); MODE = "normal"; setPos(normClamp(a)); reset(); setInd(); return true;
        case "c": case "s": yank(a, b, false); deleteRange(a, b, a); MODE = "normal"; setPos(a); reset(); toInsert(); return true;
        case "y": yank(a, b, false); MODE = "normal"; setPos(normClamp(a)); reset(); setInd(); return true;
        case "p": {
          var sText = reg, sLine = regLinewise;
          deleteRange(a, b, a);
          reg = sText; regLinewise = sLine;
          MODE = "normal";
          if(sLine){ setPos(a > 0 ? a - 1 : a); paste(true); }
          else { insertAt(a, reg); setPos(normClamp(a + reg.length - 1)); }
          reset(); setInd(); return true;
        }
        case "v": MODE = "normal"; setPos(normClamp(visCaret)); reset(); setInd(); return true;
      }
      if(k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey){ reset(); setInd(); return true; }
      reset(); setInd(); return true;
    }

    var p = pos();
    switch(k){
      case "h": case "ArrowLeft":  setPos(backCh(p, n, lineStart(p))); fixCaret(); break;
      case "l": case "ArrowRight": case " ": setPos(fwdCh(p, n, Math.max(p, lineLastCol(p)))); fixCaret(); break;
      case "j": case "ArrowDown":  setPos(vertical(p, n)); break;
      case "k": case "ArrowUp":    setPos(vertical(p, -n)); break;
      case "w": setPos(normClamp(wordFwd(p, n))); break;
      case "b": setPos(normClamp(wordBack(p, n))); break;
      case "e": setPos(normClamp(wordEnd(p, n))); break;
      case "0": setPos(lineStart(p)); break;
      case "^": setPos(firstNonBlank(p)); break;
      case "$": { var lp = vertical(p, n - 1); setPos(lineLastCol(lp)); break; }
      case "{": setPos(normClamp(paraBack(p, n))); break;
      case "}": setPos(normClamp(paraFwd(p, n))); break;
      case "G": setPos(count ? gotoLine(n) : firstNonBlank(lastLineStart())); break;
      case "g": pending = "g"; setInd(); return true;
      case "f": case "F": case "t": case "T": pending = k; setInd(); return true;

      case "i": toInsert(); break;
      case "a": if(lineText(p).length) setPos(nextCh(p)); toInsert(); break;
      case "I": setPos(firstNonBlank(p)); toInsert(); break;
      case "A": setPos(lineEnd(p)); toInsert(); break;
      case "o": { var le = lineEnd(p); insertAt(le, "\n"); setPos(le + 1); toInsert(); break; }
      case "O": { var ls = lineStart(p); insertAt(ls, "\n"); setPos(ls); toInsert(); break; }

      case "d": pending = "d"; setInd(); return true;
      case "c": pending = "c"; setInd(); return true;
      case "y": pending = "y"; setInd(); return true;
      case "r": pending = "r"; setInd(); return true;

      case "D": { var le2 = lineEnd(p); yank(p, le2, false); deleteRange(p, le2, p); fixCaret(); break; }
      case "C": { var le3 = lineEnd(p); yank(p, le3, false); deleteRange(p, le3, p); setPos(p); toInsert(); break; }
      case "s": {
        var le4 = lineEnd(p), end4 = fwdCh(p, n, le4);
        if(end4 > p) yank(p, end4, false);
        deleteRange(p, end4, p); setPos(p); toInsert();
        break;
      }
      case "S": linewiseChange(p, n); break;

      case "x": {
        var le5 = lineEnd(p), end5 = fwdCh(p, n, le5);
        if(end5 > p){ yank(p, end5, false); deleteRange(p, end5, p); fixCaret(); }
        break;
      }
      case "X": {
        var ls6 = lineStart(p), start6 = backCh(p, n, ls6);
        if(start6 < p){ yank(start6, p, false); deleteRange(start6, p, start6); }
        break;
      }

      case "p": paste(true); break;
      case "P": paste(false); break;

      case "v": toVisual(); break;

      case ":": cmdActive = true; cmdBuf = ""; pending = ""; count = ""; setInd(); return true;

      case "u": if(!ta.readOnly) try{ document.execCommand("undo"); }catch(x){} fireInput(); fixCaret(); break;

      default:
        reset(); setInd(); return true;
    }
    reset(); setInd(); return true;
  }

  /* ============================================================================
     THE TEXTAREA KEYDOWN LISTENER (capture phase — runs before the Tab handler)
     ============================================================================ */
  ta.addEventListener("keydown", function(e){
    if(!vimOn()) return;                    // vim off: native textarea (Tab, typing) unchanged

    if((e.metaKey || e.ctrlKey)
       && (e.key === "s" || e.key === "S" || e.key === "k" || e.key === "K")) return;

    if(MODE === "insert"){
      if(e.key === "Escape" || (e.ctrlKey && e.key === "[")){ e.preventDefault(); toNormal(); }
      return;
    }

    if(cmdActive){
      e.preventDefault();
      e.stopImmediatePropagation();
      cmdKey(e);
      return;
    }

    if((e.ctrlKey || e.metaKey) && !(e.ctrlKey && /^[rR[]$/.test(e.key))) return;

    handleKey(e);
    e.preventDefault();
    e.stopImmediatePropagation();
  }, true);

  ta.addEventListener("focus", function(){ if(vimOn() && MODE !== "insert") fixCaret(); });

  /* ============================================================================
     ON/OFF: localStorage, flipped from the settings page
     ============================================================================ */
  function applyVim(){
    if(vimOn()){
      MODE = (MODE === "insert") ? "insert" : "normal";
      ta.classList.add("vim-on");
      fixCaret();
    } else {
      MODE = "normal"; reset(); cmdActive = false;
      ta.classList.remove("vim-on");
    }
    setInd();
  }

  window.addEventListener("storage", function(e){
    if(!e.key || e.key === LS) applyVim();
  });
  applyVim();
  window.latVimSetInd = setInd;
})();

// ── src/28-splits.js ──────────────────────────────────────────────────────
  const GMIN_W = 360, GMIN_H = 200;
  let sroot = null;
  const groot = $('groot');
  const glive = $('glive');
  const isG = (n) => !!n && Array.isArray(n.tabs);

  function parentOf(x, n = sroot) {
    if (!n || isG(n)) return null;
    for (const c of n.k) {
      if (c === x) return n;
      const p = parentOf(x, c);
      if (p) return p;
    }
    return null;
  }
  function replaceNode(old, nu) {
    if (sroot === old) { sroot = nu; return; }
    const p = parentOf(old);
    if (p) p.k[p.k.indexOf(old)] = nu;
  }
  const leaves = (n = sroot) => (!n ? [] : isG(n) ? [n] : n.k.flatMap((c) => leaves(c)));
  function splitInsert(target, ng, dir, before = false) {
    const p = parentOf(target);
    if (p && p.d === dir) {
      const i = p.k.indexOf(target);
      const half = p.s[i] / 2;
      p.s[i] = half;
      p.k.splice(i + (before ? 0 : 1), 0, ng);
      p.s.splice(i + (before ? 0 : 1), 0, half);
      return;
    }
    replaceNode(target, { d: dir, k: before ? [ng, target] : [target, ng], s: [1, 1] });
  }
  function splitRemove(g) {
    const p = parentOf(g);
    if (!p) { if (sroot === g) sroot = null; return; }
    const i = p.k.indexOf(g);
    const j = i > 0 ? i - 1 : 1;
    p.s[j] += p.s[i];
    p.k.splice(i, 1);
    p.s.splice(i, 1);
    if (p.k.length === 1) replaceNode(p, p.k[0]);
  }
  function gNeighbor(g) {
    const p = parentOf(g);
    if (p) {
      const i = p.k.indexOf(g);
      const sib = p.k[i - 1] || p.k[i + 1];
      const ls = leaves(sib);
      if (ls.length) return i > 0 ? ls[ls.length - 1] : ls[0];
    }
    return groups.find((x) => x !== g) || null;
  }
  const splitSave = () => {
    const enc = (n) => (isG(n) ? groups.indexOf(n)
      : { d: n.d, k: n.k.map(enc), s: n.s.map((v) => Math.round(v * 1e4) / 1e4) });
    return sroot ? enc(sroot) : 0;
  };
  function splitLoad(x, made) {
    const seen = new Set();
    const dec = (n, depth) => {
      if (depth > 40) return null;
      if (Number.isInteger(n)) {
        if (n < 0 || n >= made.length || seen.has(n)) return null;
        seen.add(n);
        return made[n];
      }
      if (!n || typeof n !== 'object' || (n.d !== 'r' && n.d !== 'd')
        || !Array.isArray(n.k) || !Array.isArray(n.s) || n.k.length < 2 || n.s.length !== n.k.length
        || !n.s.every((v) => typeof v === 'number' && isFinite(v) && v > 0)) return null;
      const k = [];
      for (const c of n.k) {
        const d = dec(c, depth + 1);
        if (!d) return null;
        k.push(d);
      }
      return { d: n.d, k, s: n.s.slice() };
    };
    const t = dec(x, 0);
    if (!t || seen.size !== made.length) return false;
    sroot = t;
    return true;
  }

  const gBtn = (sb, icon, name, keys) => {
    const b = tip(document.createElement('button'), name, keys);
    b.type = 'button';
    b.className = 'sbtn';
    b.dataset.sb = sb;
    b.innerHTML = ico(icon);
    return b;
  };
  const SPLIT_NAME = { r: ['Split right', 'Ctrl+\\'], d: ['Split down', 'Ctrl+Shift+\\'] };
  function gAdd(g) {
    if (!groups.includes(g)) groups.push(g);
    const el = document.createElement('section');
    el.className = 'tgroup';
    el.dataset.g = g.id;
    el.setAttribute('aria-label', 'Tab group');
    const strip = document.createElement('div');
    strip.className = 'doctabs';
    const list = document.createElement('div');
    list.className = 'dtlist';
    list.setAttribute('role', 'tablist');
    list.setAttribute('aria-label', 'Open documents');
    const bnew = gBtn('new', 'plus', 'New page');
    const bsr = gBtn('r', 'splitr', ...SPLIT_NAME.r);
    const bsd = gBtn('d', 'splitd', ...SPLIT_NAME.d);
    bsr.classList.add('gsplit');
    bsd.classList.add('gsplit');
    strip.append(list, bnew, bsr, bsd);
    bnew.onclick = () => { gFocus(g); tabNew(); };
    bsr.onclick = () => gSplit(g, 'r');
    bsd.onclick = () => gSplit(g, 'd');

    const ghost = document.createElement('div');
    ghost.className = 'gghost';
    ghost.hidden = true;
    const host = document.createElement('div');
    host.className = 'toolhost';
    host.hidden = true;
    el.append(strip, ghost, host);
    groot.append(el);
    Object.assign(g, { el, strip, list, bnew, bsr, bsd, ghost, host, gmemo: null });
    el.addEventListener('pointerdown', (e) => {
      if (g === focusG || !e.isPrimary) return;
      if (e.target.closest('.gghost, .dtw')) return;
      gFocus(g);
    }, true);
    gDragWire(g);
    return g;
  }
  function gGhostBuild(g) {
    if (g.ghead) return;
    const ghost = g.ghost;
    ghost.innerHTML =
      '<div class="tabhead ghead">'
      + sbtn('data-go="tback"', 'left', 'Back', 'Alt+Left')
      + sbtn('data-go="tfwd"', 'right', 'Forward', 'Alt+Right')
      + '<button type="button" class="tpath" data-go="tpath"></button>'
      + '<div class="tread" role="group" aria-label="Edit or Read">'
      + '<button type="button" data-go="edit" title="Edit / Read (Ctrl+E)">' + ico('pen') + 'Edit</button>'
      + '<button type="button" data-go="read" title="Edit / Read (Ctrl+E)">' + ico('eye') + 'Read</button>'
      + '</div>'
      + sbtn('data-go="tmenu" aria-haspopup="menu"', 'dots', 'Page menu')
      + '</div>'
      + '<div class="gdoc"><lat-editor ghost></lat-editor>'
      + '<div class="prevwrap"><iframe class="prev" title="preview" sandbox="allow-scripts"></iframe></div></div>';
    Object.assign(g, {
      ghead: ghost.querySelector('.ghead'), gdoc: ghost.querySelector('.gdoc'),
      gta: ghost.querySelector('.esrc'), ghl: ghost.querySelector('.ehl'),
      gprev: ghost.querySelector('.prev') });
    const LIVE = { tback: '#tback', tfwd: '#tfwd', tpath: '#tpath', tmenu: '#tmenu',
      edit: '#tread [data-r="0"]', read: '#tread [data-r="1"]' };
    for (const b of ghost.querySelectorAll('[data-go]'))
      b.onclick = () => gThen(g, () => {
        const live = document.querySelector(LIVE[b.dataset.go]);
        if (live && !live.disabled) live.click();
      });
    const ta = g.gta;
    let down = false;
    ta.addEventListener('pointerdown', () => {
      down = true;
      addEventListener('pointerup', () => {
        down = false;
        if (g !== focusG) gCaret(g, ta.selectionStart, ta.selectionEnd, ta.scrollTop);
      }, { once: true });
    });
    ta.addEventListener('focus', () => {
      if (!down && g !== focusG) gCaret(g, ta.selectionStart, ta.selectionEnd, ta.scrollTop);
    });
    ta.addEventListener('scroll', () => {
      g.ghl.scrollTop = ta.scrollTop;
      g.ghl.scrollLeft = ta.scrollLeft;
    });
    g.gdoc.querySelector('.prevwrap').addEventListener('pointerdown', () => gFocus(g));
  }
  const gThen = (g, fn) => {
    if (gFocus(g)) fn();
    else tabSerial(async () => {}).then(() => { if (focusG === g) fn(); });
  };
  function gCaret(g, a, b, top) {
    const body = g.gta.value;
    gThen(g, () => {
      if (!docFront() || src.value !== body) return;
      src.focus({ preventScroll: true });
      try { src.setSelectionRange(a, b); } catch {}
      src.scrollTop = top;
      sync();
    });
  }
  function gDrop(g) {
    splitRemove(g);
    const i = groups.indexOf(g);
    if (i >= 0) groups.splice(i, 1);
    if (glive.parentNode === g.el) liveMove($('center'), null);
    for (const w of [...g.host.querySelectorAll('.intab')]) { w.hidden = true; toolStash.append(w); }
    g.el.remove();
    if (groups.includes(focusG)) splitPaint();
  }

  function liveMove(parent, before) {
    if (parent.moveBefore) {
      try { parent.moveBefore(glive, before); return; } catch {}
    }
    parent.insertBefore(glive, before);
    if (prev && glive.contains(prev)) prevBusy();
  }

  function splitPaint() {
    if (!sroot && groups.length) sroot = groups[0];
    if (focusG && groups.includes(focusG) && glive.parentNode !== focusG.el) {
      const had = document.activeElement === src;
      liveMove(focusG.el, focusG.ghost);
      if (had) src.focus({ preventScroll: true });
    }
    for (const g of groups) {
      const on = g === focusG;
      g.el.classList.toggle('gfocus', on);
      for (const [el, id] of [[g.strip, 'doctabs'], [g.bnew, 'tabnew'], [g.host, 'toolhost']])
        if (on) el.id = id; else el.removeAttribute('id');
      for (const [el, a] of [[g.bnew, 'tabnew'], [g.bsr, 'splitr'], [g.bsd, 'splitd']])
        if (on) el.dataset.action = a; else delete el.dataset.action;
      delete g.el.dataset.action;
      delete g.strip.dataset.action;
    }
    const ls = leaves();
    const at = ls.indexOf(focusG);
    if (ls.length > 1 && at >= 0) {
      ls[(at + 1) % ls.length].strip.dataset.action = 'gnext';
      ls[(at - 1 + ls.length) % ls.length].el.dataset.action = 'gprev';
    }
    groot.classList.toggle('multi', groups.length > 1);
    layout();
    gPaintAll();
  }
  const handles = new Map();     // split node -> its handles
  function layout() {
    const used = new Set();
    const place = (n, x, y, w, h) => {
      if (isG(n)) {
        const s = n.el.style;
        s.left = x * 100 + '%';
        s.top = y * 100 + '%';
        s.width = w * 100 + '%';
        s.height = h * 100 + '%';
        n.fw = w;
        n.fh = h;
        n.el.classList.toggle('gl', x > 1e-6);
        n.el.classList.toggle('gt', y > 1e-6);
        return;
      }
      n.box = { x, y, w, h };
      const tot = n.s.reduce((a, b) => a + b, 0);
      if (!handles.has(n)) handles.set(n, []);
      const hs = handles.get(n);
      let off = 0;
      n.k.forEach((c, i) => {
        const f = n.s[i] / tot;
        if (n.d === 'r') place(c, x + off * w, y, f * w, h);
        else place(c, x, y + off * h, w, f * h);
        off += f;
        if (i === n.k.length - 1) return;
        let r = hs[i];
        if (!r) { r = document.createElement('div'); hs[i] = r; resWire(r, n, i); groot.append(r); }
        r.className = 'gres ' + n.d + (r.classList.contains('drag') ? ' drag' : '');
        const st_ = r.style;
        if (n.d === 'r') {
          Object.assign(st_, { left: (x + off * w) * 100 + '%', top: y * 100 + '%',
            height: h * 100 + '%', width: '' });
        } else {
          Object.assign(st_, { top: (y + off * h) * 100 + '%', left: x * 100 + '%',
            width: w * 100 + '%', height: '' });
        }
        used.add(r);
      });
      hs.length = n.k.length - 1;
    };
    if (sroot) place(sroot, 0, 0, 1, 1);
    for (const [n, hs] of handles) {
      for (const r of hs) if (r && !used.has(r)) r.remove();
      if (!hs.some((r) => r && used.has(r))) handles.delete(n);
    }
    splitButtons();
  }
  const minPx = (n, d) => (isG(n) ? (d === 'r' ? GMIN_W : GMIN_H)
    : n.d === d ? n.k.reduce((a, c) => a + minPx(c, d), 0) : Math.max(...n.k.map((c) => minPx(c, d))));
  function resWire(r, n, i) {
    r.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      r.setPointerCapture(e.pointerId);
      r.classList.add('drag');
      const box = groot.getBoundingClientRect();
      const span = n.d === 'r' ? n.box.w * box.width : n.box.h * box.height;
      const tot = n.s.reduce((a, b) => a + b, 0);
      const a0 = n.s[i], b0 = n.s[i + 1];
      const pair = ((a0 + b0) / tot) * span;
      const minA = minPx(n.k[i], n.d), minB = minPx(n.k[i + 1], n.d);
      const p0 = n.d === 'r' ? e.clientX : e.clientY;
      const move = (ev) => {
        const pa = (a0 / tot) * span + (n.d === 'r' ? ev.clientX : ev.clientY) - p0;
        if (pair < minA + minB) return;
        const ca = Math.max(minA, Math.min(pair - minB, pa));
        n.s[i] = ((a0 + b0) * ca) / pair;
        n.s[i + 1] = a0 + b0 - n.s[i];
        layout();
      };
      const up = () => {
        r.removeEventListener('pointermove', move);
        r.classList.remove('drag');
        tabsSave();
      };
      r.addEventListener('pointermove', move);
      r.addEventListener('pointerup', up, { once: true });
    });
    r.addEventListener('dblclick', () => {
      const v = (n.s[i] + n.s[i + 1]) / 2;
      n.s[i] = v;
      n.s[i + 1] = v;
      layout();
      tabsSave();
    });
  }
  let gsz = null;
  function splitWhy(g, dir) {
    if (!g) return 'no group';
    if (isMobile()) return 'one group at a time on a phone';
    const r = gsz && g.fw != null ? { width: g.fw * gsz.w, height: g.fh * gsz.h }
      : g.el.getBoundingClientRect();
    if (dir === 'r' && r.width < 2 * GMIN_W)
      return 'not enough room, each group needs at least ' + GMIN_W + 'px across';
    if (dir === 'd' && r.height < 2 * GMIN_H)
      return 'not enough room, each group needs at least ' + GMIN_H + 'px of height';
    return '';
  }
  function splitButtons() {
    if (!gsz) return;     // the observer's first report paints them
    for (const g of groups) {
      for (const [b, d] of [[g.bsr, 'r'], [g.bsd, 'd']]) {
        const why = splitWhy(g, d);
        const [name, keys] = SPLIT_NAME[d];
        b.disabled = !!why;
        tip(b, name, keys);
        if (why) b.title = name + ' (' + keys + '): ' + why;
      }
    }
  }
  new ResizeObserver((es) => {
    const r = es[es.length - 1].contentRect;
    gsz = { w: r.width, h: r.height };
    splitButtons();
  }).observe(groot);

  function gGhostKeep(t) {
    t.ghost = { body: src.value, hl: hl.innerHTML,
      prev: prev.getAttribute('srcdoc'), psrc: prev.getAttribute('src') };
  }
  function gCache(t) {
    if (t.kind === 'page') {
      if (!t.key) return '';
      const n = nodes.find((x) => x.page && x.path === t.key);
      if (n && typeof n.body === 'string') return n.body;
    }
    if (t.kind === 'know' && !t.key) return '';
    if (typeof t.gbody === 'string') return t.gbody;
    if (!t.key || t.kind === 'grub' || t.gfetch) return null;
    t.gfetch = true;
    const { key, kind } = t;
    const url = t.kind === 'know' ? api + '/know-read?key=' + encodeURIComponent(t.key)
      : api + '/page-source?name=' + encodeURIComponent(t.key);
    fetch(url).then((r) => (r.ok ? r.json() : null)).then((d) => {
      if (t.key !== key || t.kind !== kind) return;   // the tab took another document
      if (d && typeof d.body === 'string') { t.gbody = d.body; t.gkind = d.kind; gPaintAll(); }
    }).catch(() => {});
    return null;
  }
  const ghostHl = (body, kind) => {
    const lang = LMAP[kind];
    const g = window.Prism && lang && Prism.languages[lang];
    if (g && body.length <= 8000) {
      try { return Prism.highlight(body, g, lang) + '\n'; } catch {}
    }
    return esc(body) + '\n';
  };
  function gPaint(g) {
    const on = g === focusG;
    g.ghost.hidden = on;
    if (on) { g.gmemo = null; return; }
    gGhostBuild(g);
    const t = g.active;
    const k = t && TAB_KINDS[t.kind];
    const doc = !!k && !!k.live;
    g.ghead.hidden = !!t && t.kind === 'tool' && browsing(t.key);
    const s = t && t.snap;
    const body = !doc ? null : s ? s.body : gCache(t);
    const memo = [t, s, body, t && t.read, t && t.ghost, t && t.key, t && t.back.length, t && t.fwd.length,
      t && k.label(t), t && t.key && linkRO(t.key)];
    if (g.gmemo && memo.every((v, i) => v === g.gmemo[i])) return;
    g.gmemo = memo;
    const path = g.ghead.querySelector('.tpath');
    const name = !t ? '' : doc ? ((s && s.shown) || t.key || k.label(t)) : k.label(t);
    fitName(path, name || 'no page open');
    path.classList.toggle('muted', !name);
    path.title = name;
    g.ghead.querySelector('[data-go="tback"]').disabled = !t || !t.back.length;
    g.ghead.querySelector('[data-go="tfwd"]').disabled = !t || !t.fwd.length;
    g.ghead.querySelector('.tread').hidden = !doc;
    g.ghead.querySelector('[data-go="tmenu"]').hidden = !doc;
    for (const b of g.ghead.querySelectorAll('.tread button')) {
      const p = (b.dataset.go === 'read') === !!(t && t.read);
      b.classList.toggle('on', p);
      b.setAttribute('aria-pressed', p ? 'true' : 'false');
    }
    g.gdoc.hidden = !doc;
    if (!doc) return;
    const kind = t.kind === 'know' ? 'md' : (s && (s.kind || s.pkind)) || t.gkind
      || ((nodes.find((x) => x.page && x.path === t.key) || {}).kind) || 'md';
    const ta = g.gta;
    ta.value = body === null ? '' : body;
    ta.placeholder = body === null ? 'click to show ' + k.label(t) : '';
    ta.title = t.kind === 'page' && t.key && linkRO(t.key) ? 'read-only' : '';
    g.ghl.innerHTML = t.ghost && t.ghost.body === ta.value ? t.ghost.hl : ghostHl(ta.value, kind);
    ta.scrollTop = s ? s.scroll : 0;
    g.ghl.scrollTop = ta.scrollTop;
    const fodt = isRich(kind);
    g.gdoc.classList.toggle('gread', !!t.read || fodt);
    if (fodt) {
      const d = ghostDoc(kind, ta.value) || (writerReady(kind).then(gPaintAll, () => {}), '');
      if (g.gprev.getAttribute('srcdoc') !== d) { g.gprev.removeAttribute('src'); navDoc(g.gprev, d); }
    } else if (t.read) {
      const kept = t.ghost && t.ghost.body === ta.value ? t.ghost : null;
      if (kept && kept.psrc && !kept.prev) {
        if (g.gprev.getAttribute('src') !== kept.psrc) navUrl(g.gprev, kept.psrc);
      } else {
        const kn = t.kind === 'grub' && typeof knowOf === 'function' ? knowOf(t.key) : null;
        const isKnow = t.kind === 'know' || !!(kn && !kn.dir);
        const d = (kept && kept.prev) || ghostDoc(kind, ta.value, isKnow) || '';
        if (g.gprev.getAttribute('srcdoc') !== d) { g.gprev.removeAttribute('src'); navDoc(g.gprev, d); }
      }
    }
  }
  const gPaintAll = () => { for (const g of groups) gPaint(g); };

  const gSplit = (g = focusG, dir = 'r') => tabSerial(async () => {
    if (!g || !groups.includes(g)) return false;
    const why = splitWhy(g, dir);
    if (why) { st('cannot split: ' + why, false); return false; }
    const ng = mkGroup();
    ng.tabs.push(mkTab('page', ''));
    ng.active = ng.tabs[0];
    gAdd(ng);
    splitInsert(g, ng, dir);
    if (!(await gTo(ng))) { gDrop(ng); return false; }
    src.focus();
    return true;
  });
  async function gSplitWith(g, dir, t, before = false) {
    const why = splitWhy(g, dir);
    if (why) { st('cannot split: ' + why, false); return false; }
    const ng = mkGroup();
    gAdd(ng);
    splitInsert(g, ng, dir, before);
    splitPaint();
    const ok = await gMove(t, ng, 0);
    if (groups.includes(ng) && !ng.tabs.length) gDrop(ng);
    return ok;
  }
  function gCycle(dir) {
    const ls = leaves();
    if (ls.length < 2 || isMobile()) return;
    const i = ls.indexOf(focusG);
    const g = ls[(i + dir + ls.length) % ls.length];
    gThen(g, () => { if (docFront() && !document.querySelector('.dlg:not([hidden])')) src.focus(); });
  }

  let dragTab = null;
  let dropEl = null;
  const TAB_MIME = 'application/x-lat-tab';
  const tabDrag = (e) => !!dragTab && !!e.dataTransfer
    && [...(e.dataTransfer.types || [])].includes(TAB_MIME);
  const dragDone = () => {
    dragTab = null;
    dropHide();
    for (const w of document.querySelectorAll('.dtw.dragging')) w.classList.remove('dragging');
  };
  for (const ev of ['dragend', 'drop']) document.addEventListener(ev, () => setTimeout(dragDone, 0), true);
  const dropHide = () => { if (dropEl) dropEl.hidden = true; };
  function dropAt(g, e) {
    const sr = g.strip.getBoundingClientRect();
    if (e.clientY <= sr.bottom) {
      const ws_ = [...g.list.children];
      let at = ws_.length;
      for (let i = 0; i < ws_.length; i++) {
        const r = ws_[i].getBoundingClientRect();
        if (e.clientX < r.left + r.width / 2) { at = i; break; }
      }
      return { g, zone: 'strip', at };
    }
    const r = g.el.getBoundingClientRect();
    const fx = (e.clientX - r.left) / r.width, fy = (e.clientY - sr.bottom) / (r.bottom - sr.bottom);
    const edge = fx < 0.25 ? ['r', true] : fx > 0.75 ? ['r', false]
      : fy < 0.25 ? ['d', true] : fy > 0.75 ? ['d', false] : null;
    if (edge && !splitWhy(g, edge[0])) return { g, zone: 'edge', dir: edge[0], before: edge[1] };
    return { g, zone: 'mid' };
  }
  function dropShow(d) {
    if (!dropEl) { dropEl = document.createElement('div'); dropEl.className = 'gdrop'; groot.append(dropEl); }
    const gr = groot.getBoundingClientRect();
    const r = d.g.el.getBoundingClientRect();
    const sr = d.g.strip.getBoundingClientRect();
    let box = { l: r.left, t: sr.bottom, w: r.width, h: r.bottom - sr.bottom };
    if (d.zone === 'strip') box = { l: sr.left, t: sr.top, w: sr.width, h: sr.height };
    else if (d.zone === 'edge') {
      if (d.dir === 'r') box = { ...box, w: box.w / 2, l: d.before ? box.l : box.l + box.w / 2 };
      else box = { ...box, h: box.h / 2, t: d.before ? box.t : box.t + box.h / 2 };
    }
    Object.assign(dropEl.style, { left: box.l - gr.left + 'px', top: box.t - gr.top + 'px',
      width: box.w + 'px', height: box.h + 'px' });
    dropEl.hidden = false;
  }
  function gDragWire(g) {
    g.list.addEventListener('dragstart', (e) => {
      const w = e.target.closest && e.target.closest('.dtw');
      const t = w && allTabs().find((x) => x.id === w.dataset.id);
      if (!t) return;
      dragTab = t;
      w.classList.add('dragging');
      try {
        e.dataTransfer.setData(TAB_MIME, t.id);
        e.dataTransfer.effectAllowed = 'move';
      } catch {}
    });
    g.list.addEventListener('dragend', dragDone);
    g.el.addEventListener('dragover', (e) => {
      if (!tabDrag(e)) return;
      e.preventDefault();
      e.stopPropagation();
      try { e.dataTransfer.dropEffect = 'move'; } catch {}
      dropShow(dropAt(g, e));
    }, true);
    g.el.addEventListener('dragleave', (e) => {
      if (dragTab && !(e.relatedTarget && g.el.contains(e.relatedTarget))) dropHide();
    });
    g.el.addEventListener('drop', (e) => {
      if (!tabDrag(e)) { dragDone(); return; }
      e.preventDefault();
      e.stopPropagation();
      const t = dragTab;
      dragTab = null;
      dropHide();
      const d = dropAt(g, e);
      if (d.zone === 'edge') gSplitWith(g, d.dir, t, d.before);
      else gMove(t, g, d.zone === 'strip' ? d.at : null);
    }, true);
  }

  addEventListener('keydown', (e) => {
    if (!e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.code === 'Backslash') {
      e.preventDefault();
      e.stopPropagation();
      gSplit(focusG, e.shiftKey ? 'd' : 'r');
    } else if (e.shiftKey && (e.code === 'BracketRight' || e.code === 'BracketLeft')) {
      e.preventDefault();
      e.stopPropagation();
      gCycle(e.code === 'BracketRight' ? 1 : -1);
    }
  }, true);
  action({ id: 'splitr', name: 'Split right', home: 'Tab strip', keys: 'Ctrl+\\',
    run: () => gSplit(focusG, 'r'), when: () => !splitWhy(focusG, 'r') });
  action({ id: 'splitd', name: 'Split down', home: 'Tab strip', keys: 'Ctrl+Shift+\\',
    run: () => gSplit(focusG, 'd'), when: () => !splitWhy(focusG, 'd') });
  action({ id: 'gnext', name: 'Next group', home: 'Tab group', keys: 'Ctrl+Shift+]',
    run: () => gCycle(1), when: () => groups.length > 1 && !isMobile() });
  action({ id: 'gprev', name: 'Previous group', home: 'Tab group', keys: 'Ctrl+Shift+[',
    run: () => gCycle(-1), when: () => groups.length > 1 && !isMobile() });
  addEventListener('blur', () => setTimeout(() => {
    const a = document.activeElement;
    const el = a && a.tagName === 'IFRAME' && a.closest('.tgroup');
    const g = el && groups.find((x) => x.el === el);
    if (g && g !== focusG) gFocus(g);
  }, 0));
  matchMedia('(max-width: 820px)').addEventListener('change', () => splitButtons());

  window.latSplits = {
    split: (dir) => gSplit(focusG, dir),
    why: (dir) => splitWhy(focusG, dir),
    tree: splitSave,
    move: (id, gi, dir, before = false) => {
      const t = allTabs().find((x) => x.id === id);
      return t && groups[gi] ? gSplitWith(groups[gi], dir, t, before) : Promise.resolve(false);
    },
  };

// ── src/29-fhead.js ───────────────────────────────────────────────────────
  const fnav = {};   // tab key -> { back, fwd, cur, addr, go, bar, kept }
  const jh = { keys: [], pos: -1 };
  const jhClear = () => { jh.keys = []; jh.pos = -1; };
  const fnavOf = (key) => fnav[key] || (fnav[key] = { back: [], fwd: [], cur: null, addr: '', go: null, bar: null, kept: [] });
  const fnavNorm = (url) => { try { const u = new URL(url); u.searchParams.delete('u'); return u.href; } catch { return url; } };

  function fnavAddr(d) {
    if (!d) return '';
    const i = d.querySelector('form.bar input[name=url], form.cbar input[name=url]');
    if (i && i.value.trim()) return i.value.trim();
    let u;
    try { u = new URL(d.URL); } catch { return ''; }
    if (u.origin !== location.origin) return d.URL;
    u.searchParams.delete('u');
    const r = u.pathname.replace(/^\/apps\/lattice(?=\/|$)/, '') + u.search;
    return r === '' || r === '/' ? '' : r;
  }
  function fnavTarget(v) {
    v = v.trim();
    if (!v) return location.origin + '/apps/lattice';
    if (v.startsWith('/')) {
      const u = frameUrl('frame:' + (v.startsWith('/apps/') ? v : '/apps/lattice' + v));
      if (u) return location.origin + u;
    }
    return location.origin + '/apps/lattice?url=' + encodeURIComponent(v);
  }

  function fnavLoad(f) {
    const key = f.dataset.tool;
    if (!key || !browsing(key)) return;
    const n = fnavOf(key);
    let url = null, d = null;
    try { d = f.contentDocument; url = f.contentWindow.location.href; } catch {}
    if (url === 'about:blank') return;
    url = fnavNorm(url);
    if (f.latStep) f.latStep = false;
    else if (n.go) n.go = null;       // Back or Forward landed: the stacks moved then
    else if (n.cur !== null && url !== n.cur) {
      n.back.push(n.cur); n.fwd = [];
      jh.keys.length = jh.pos + 1; jh.keys.push(key); jh.pos++;
      fkeepTrim();
    }
    fnavShown(f, d, url);
    if (n.bar) new MutationObserver(() => fhPaintKey(key))
      .observe(n.bar, { subtree: true, childList: true, attributes: true, characterData: true });
  }
  function fnavShown(f, d, url) {
    const key = f.dataset.tool;
    const n = fnavOf(key);
    n.cur = url;
    n.addr = fnavAddr(d);
    n.bar = d ? d.querySelector('form.bar, form.cbar') : null;
    fhPaintKey(key);
  }
  function fnavGo(key, how, v, fromTop) {
    const f = frameOf(key);
    if (!f) return false;
    const n = fnavOf(key);
    if (how === 'to') {
      n.addr = v.trim();
      frameLoading(f, true);
      try { f.contentWindow.location.href = fnavTarget(v); } catch {}
      fhPaintKey(key);
      return;
    }
    const from = how === 'back' ? n.back : n.fwd;
    if (!from.length) return false;
    const url = from.pop();
    const was = n.cur;
    if (n.cur !== null) (how === 'back' ? n.fwd : n.back).push(n.cur);
    const e = n.kept.find((x) => x.url === url && x.f.isConnected);
    if (e || fkeepCan(f)) {
      jhClear();
      if (!fromTop) topStep(key, how);
      if (e) fkeepSwap(key, f, e, was);
      else { n.cur = url; fkeepBeside(key, f, url, was); }
      fkeepTrim();
      fhPaintKey(key);
      return true;
    }
    n.go = how;
    frameLoading(f, true);
    const at = how === 'back' ? jh.pos : jh.pos + 1;
    if (!fromTop && jh.keys[at] === key && jh.keys.every((k) => frameOf(k))) {
      jh.pos += how === 'back' ? -1 : 1;
      try { f.contentWindow.history.go(how === 'back' ? -1 : 1); } catch {}
    } else {
      jhClear();
      try { f.contentWindow.location.replace(url); } catch {}
    }
    fhPaintKey(key);
    return true;
  }

  const th = new Map();   // the shell's history entry key -> tab key
  let thPend = [];        // entry keys topStep's traversals will land on
  const topNav = (() => { try { return window.navigation || null; } catch { return null; } })();
  function topPush(key) {
    if (!topNav) return;
    try { history.pushState(history.state, '', location.href); th.set(topNav.currentEntry.key, key); } catch {}
  }
  function topStep(key, how) {
    const c = topNav && topNav.currentEntry;
    if (!c) return;
    const es = topNav.entries();
    const i = thPend.length ? es.findIndex((x) => x.key === thPend[thPend.length - 1]) : c.index;
    const over = es[how === 'back' ? i : i + 1], to = es[how === 'back' ? i - 1 : i + 1];
    if (i >= 0 && over && to && th.get(over.key) === key) {
      thPend.push(to.key);
      try { how === 'back' ? history.back() : history.forward(); } catch { thPend = []; }
      return;
    }
    for (const [k, v] of th) if (v === key) th.delete(k);
  }
  if (topNav) topNav.addEventListener('currententrychange', (ev) => {
    if (ev.navigationType !== 'traverse' || !ev.from) return;
    const c = topNav.currentEntry;
    if (thPend.length && thPend[0] === c.key) { thPend.shift(); return; }
    thPend = [];
    const es = topNav.entries(), a = ev.from.index, b = c.index;
    if (a < 0 || b < 0 || a === b) return;
    let did = false;
    if (b < a) {
      for (let i = a; i > b; i--) if (th.has(es[i].key) && fnavGo(th.get(es[i].key), 'back', null, true)) did = true;
      if (!did && th.has(c.key)) history.back();
    } else {
      for (let i = a + 1; i <= b; i++) if (th.has(es[i].key) && fnavGo(th.get(es[i].key), 'fwd', null, true)) did = true;
      if (!did && es[b + 1] && th.has(es[b + 1].key)) history.forward();
    }
  });

  const KEEP_TAB = 2, KEEP_MS = 5 * 60 * 1000, KEEP_QUIET = 300;
  const KEEP_ALL = (navigator.deviceMemory || 8) <= 2 ? 2 : 6;
  let keepTimer = 0, keepHid = 0;
  const keepMs = () => (+localStorage.latKeepMs) || KEEP_MS;
  const keptAll = () => Object.values(fnav).flatMap((n) => n.kept.map((e) => ({ n, e })));
  const fkeepCan = (f) => { try { return KEEP_ALL > 0 && !!f.contentWindow.navigation; } catch { return false; } };
  const frameGone = (f) => { frameSeen.unobserve(f); frameSeenAll.delete(f); f.remove(); };
  function fkeepDrop(n, e) {
    n.kept = n.kept.filter((x) => x !== e);
    frameGone(e.f);
  }
  function fkeepDropKey(key) {
    const n = fnav[key];
    if (n) for (const e of n.kept.slice()) fkeepDrop(n, e);
  }
  const heapFull = () => {
    try { const m = performance.memory; return !!m && m.usedJSHeapSize > 0.6 * m.jsHeapSizeLimit; }
    catch { return false; }
  };
  const keptSteps = (n, e) => Math.min(...[n.back, n.fwd].map((s) => {
    const i = s.lastIndexOf(e.url);
    return i < 0 ? Infinity : s.length - 1 - i;
  }));
  function fkeepTrim(all) {
    const now = Date.now();
    const full = !all && heapFull();
    for (const n of Object.values(fnav))
      for (const e of n.kept.slice())
        if (all || full || !e.f.isConnected || now - e.at > keepMs() || keptSteps(n, e) === Infinity) fkeepDrop(n, e);
    for (const n of Object.values(fnav)) {
      const ks = n.kept.slice().sort((a, b) => keptSteps(n, b) - keptSteps(n, a));
      while (ks.length > KEEP_TAB) fkeepDrop(n, ks.shift());
    }
    const every = keptAll().sort((a, b) => a.e.at - b.e.at);
    while (every.length > KEEP_ALL) { const x = every.shift(); fkeepDrop(x.n, x.e); }
    const held = new Set(keptAll().map((x) => x.e.f));
    for (const f of document.querySelectorAll('.toolhost iframe[data-kept]')) if (!held.has(f)) frameGone(f);
    clearTimeout(keepTimer);
    keepTimer = held.size ? setTimeout(() => fkeepTrim(), 60000) : 0;
  }
  document.addEventListener('visibilitychange', () => {
    clearTimeout(keepHid);
    if (document.hidden) keepHid = setTimeout(() => fkeepTrim(true), 60000);
  });
  document.addEventListener('freeze', () => fkeepTrim(true));
  const frameName = (f, n) => {
    f.name = n;
    try { f.contentWindow.name = n; } catch {}
  };
  function fkeepPark(key, f, url) {
    frameLoading(f, false);           // a kept page's load is no tab's wait
    delete f.dataset.tool;
    f.dataset.kept = key;
    frameName(f, '');
    if (!url || KEEP_ALL < 1) { frameGone(f); return; }
    fnavOf(key).kept.push({ f, url, at: Date.now() });
  }
  function fkeepBeside(key, f, url, was) {
    const g = frameMake(key, url);
    g.name = f.name;
    g.latAct = f.latAct;
    g.latStep = true;
    f.parentNode.insertBefore(g, f);
    fkeepPark(key, f, was);
    if (!f.isConnected) return g;
    f.classList.add('fcover');
    const un = () => { f.classList.remove('fcover'); if (!f.dataset.tool) f.hidden = true; };
    g.addEventListener('load', un, { once: true });
    setTimeout(un, 3000);
    return g;
  }
  function fkeepSwap(key, f, e, was) {
    const n = fnavOf(key);
    const k = e.f;
    n.kept = n.kept.filter((x) => x !== e);
    const name = f.name;
    fkeepPark(key, f, was);
    frameName(k, name);
    if (f.isConnected) { f.classList.remove('fcover'); f.hidden = true; }
    k.latQuiet = Date.now() + KEEP_QUIET;
    delete k.dataset.kept;
    k.dataset.tool = key;
    k.classList.remove('fcover');
    k.hidden = false;
    let d = null;
    try { d = k.contentDocument; } catch {}
    fnavShown(k, d, e.url);
    const t = d && d.title.trim();
    if (t && frameTitles[key] !== t) { frameTitles[key] = t; paintTabs(); }
    if (k.latStale) {
      const u = k.latStale;
      k.latStale = null;
      frameLoading(k, true);
      try { k.contentWindow.location.replace(u); } catch {}
    }
    frameBusySync(k.parentNode);
  }
  function fkeepWatch(f, d, key) {
    const nav = d.defaultView && d.defaultView.navigation;
    if (!nav || KEEP_ALL < 1) return;
    nav.addEventListener('navigate', (e) => {
      if (f.dataset.tool !== key) {
        if (f.dataset.kept === key && e.cancelable && !e.destination.sameDocument && !e.formData) {
          e.preventDefault();
          const g = f.classList.contains('fcover') && e.navigationType === 'push' && frameOf(key);
          if (g) { try { g.contentWindow.location.href = e.destination.url; } catch {} }
          else f.latStale = e.destination.url;
        }
        return;
      }
      if (e.navigationType !== 'push' || !e.cancelable || e.hashChange
        || e.destination.sameDocument || e.downloadRequest !== null || e.formData) return;
      let u;
      try { u = new URL(e.destination.url); } catch { return; }
      if (u.origin !== location.origin || !/^\/apps\/lattice(\/|$)/.test(u.pathname) || editorGo(u.href)) return;
      const n = fnavOf(key);
      const to = fnavNorm(u.href);
      if (n.cur === null || to === n.cur) return;
      e.preventDefault();
      jhClear();
      const was = n.cur;
      n.back.push(was);
      n.fwd = [];
      n.cur = to;
      fkeepBeside(key, f, u.href, was);
      topPush(key);
      fkeepTrim();
      fhPaintKey(key);
    });
  }
  window.latKept = (trim) => (trim && fkeepTrim(), keptAll()).map(({ e }) => ({ key: e.f.dataset.kept, url: e.url, at: e.at }));

  function omniWire(inp, list, go) {
    let items = [], sel = -1, timer = 0, seq = 0;
    const hide = () => { list.hidden = true; sel = -1; };
    const pick = (i) => { const it = items[i]; hide(); if (it) go(it.url); };
    const draw = () => {
      list.textContent = '';
      if (!items.length) { hide(); return; }
      items.forEach((it, i) => {
        const row = document.createElement('div');
        row.className = 'fhrow' + (i === sel ? ' on' : '');
        row.setAttribute('role', 'option');
        row.setAttribute('aria-selected', i === sel ? 'true' : 'false');
        const s = document.createElement('span');
        s.className = 'fhsrc' + (it.source === 'bookmark' ? ' bookmark' : '');
        s.textContent = it.source === 'bookmark' ? 'saved' : 'visited';
        const t = document.createElement('span');
        t.className = 'fhttl';
        t.textContent = it.title || it.url;
        const u = document.createElement('span');
        u.className = 'fhurl';
        u.textContent = it.url;
        row.append(s, t, u);
        row.addEventListener('mousedown', (e) => e.preventDefault());
        row.addEventListener('click', () => pick(i));
        list.append(row);
      });
      list.hidden = false;
    };
    const fetchSug = async () => {
      const my = ++seq;
      let j = { items: [] };
      try {
        const r = await fetch(api + '/omni-suggest?q=' + encodeURIComponent(inp.value.trim()));
        if (r.ok) j = await r.json();
      } catch {}
      if (my !== seq || document.activeElement !== inp) return;
      items = j.items || [];
      sel = -1;
      draw();
    };
    const soon = () => { clearTimeout(timer); timer = setTimeout(fetchSug, 140); };
    inp.addEventListener('input', soon);
    inp.addEventListener('focus', () => { inp.select(); soon(); });
    inp.addEventListener('blur', () => { clearTimeout(timer); seq++; setTimeout(hide, 120); });
    inp.addEventListener('keydown', (e) => {
      if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && !list.hidden) {
        e.preventDefault();
        sel = e.key === 'ArrowDown' ? Math.min(sel + 1, items.length - 1) : Math.max(sel - 1, -1);
        draw();
      } else if (e.key === 'Enter') {
        e.preventDefault();
        const i = list.hidden ? -1 : sel;
        hide();
        seq++;
        if (i >= 0) pick(i); else go(inp.value);
      } else if (e.key === 'Escape') {
        e.preventDefault();
        hide();
        inp.blur();
      }
    });
    return { hide };
  }

  function fhMake(g) {
    const h = document.createElement('div');
    h.className = 'fhead';
    h.hidden = true;
    h.innerHTML = sbtn('data-fh="back"', 'left', 'Back')
      + sbtn('data-fh="fwd"', 'right', 'Forward')
      + '<div class="fhomni"><input class="fhin" type="text" autocomplete="off" spellcheck="false"'
      + ' autocapitalize="off" enterkeyhint="go" aria-label="Address"'
      + ' placeholder="urb:// address or search your pages">'
      + '<div class="fhlist" role="listbox" aria-label="Suggestions" hidden></div></div>'
      + '<span class="fhx"></span>'
      + '<button type="button" class="sbtn fhbm" data-fh="bm" disabled>' + ico('mark') + '</button>';
    h.key = null;
    const inp = h.querySelector('.fhin');
    h.querySelector('[data-fh=back]').onclick = () => h.key && fnavGo(h.key, 'back');
    h.querySelector('[data-fh=fwd]').onclick = () => h.key && fnavGo(h.key, 'fwd');
    h.omni = omniWire(inp, h.querySelector('.fhlist'), (v) => {
      inp.blur();
      if (h.key) fnavGo(h.key, 'to', v);
    });
    inp.addEventListener('blur', () => setTimeout(() => fhPaint(g), 130));
    return h;
  }
  function fhExtras(h, bar) {
    const x = h.querySelector('.fhx');
    const star = h.querySelector('[data-fh=bm]');
    x.textContent = '';
    const bm = bar && bar.isConnected ? bar.querySelector('.bm') : null;
    const live = !!(bm && !bm.closest('[hidden]') && !bm.hidden && !bm.disabled);
    const on = live && (bm.getAttribute('aria-pressed') === 'true' || /★/.test(bm.textContent));
    star.disabled = !live;
    star.classList.toggle('on', on);
    star.setAttribute('aria-pressed', on ? 'true' : 'false');
    star.style.visibility = live ? '' : 'hidden';
    tip(star, on ? 'Remove bookmark' : 'Bookmark this page');
    star.setAttribute('aria-label', 'Bookmark this page');
    star.onclick = live ? () => bm.click() : null;
    if (!bar || !bar.isConnected) return;
    for (const el of bar.querySelectorAll('#orw button, #orw a, a[href*="forum-notes"]')) {
      if (el.closest('[hidden]')) continue;
      const b = document.createElement('button');
      b.className = 'fhtxt' + (/forum-notes/.test(el.getAttribute('href') || '') ? ' err' : '');
      b.textContent = el.textContent.trim();
      if (el.title) b.title = el.title;
      b.type = 'button';
      b.onclick = () => el.click();
      x.append(b);
    }
  }
  function fhPaint(g) {
    const h = g.fhead;
    if (!h || !h.key) return;
    const n = fnavOf(h.key);
    for (const [k, st_] of [['back', n.back], ['fwd', n.fwd]]) {
      const b = h.querySelector('[data-fh=' + k + ']');
      b.disabled = !st_.length;
      b.setAttribute('aria-disabled', b.disabled ? 'true' : 'false');
    }
    const inp = h.querySelector('.fhin');
    if (document.activeElement !== inp) inp.value = n.addr;
    fhExtras(h, n.bar);
  }
  const fhPaintKey = (key) => {
    for (const g of groups) if (g.fhead && g.fhead.key === key) fhPaint(g);
  };
  function fhSync(g, key) {
    const on = !!key && browsing(key);
    if (!g.fhead) {
      if (!on) return;
      g.fhead = fhMake(g);
      g.el.insertBefore(g.fhead, g.host);
    }
    g.fhead.hidden = !on;
    const k = on ? key : null;
    if (g.fhead.key !== k) {
      g.fhead.key = k;
      g.fhead.omni.hide();
      const inp = g.fhead.querySelector('.fhin');
      if (document.activeElement === inp) inp.blur();
    }
    fhPaint(g);
  }
  window.latFnav = (key) => { const n = fnav[key]; return n && { back: n.back.slice(), fwd: n.fwd.slice(), cur: n.cur, addr: n.addr }; };

// ── src/30-tree.js ────────────────────────────────────────────────────────
  const KIND_EXT = { md: 'md', gmi: 'gmi', html: 'html', text: 'txt', js: 'js',
                     css: 'css', hoon: 'hoon', index: 'md', tex: 'tex', fodt: 'fodt',
                     fods: 'fods', geojson: 'geojson', scad: 'scad' };
  const EXT_KIND = { md: 'md', gmi: 'gmi', html: 'html', htm: 'html', txt: 'text',
                     text: 'text', js: 'js', css: 'css', hoon: 'hoon', tex: 'tex',
                     latex: 'tex', fodt: 'fodt', odt: 'fodt', fods: 'fods', ods: 'fods',
                     geojson: 'geojson', scad: 'scad' };
  const kindExt = (k) => KIND_EXT[k] || 'hoon';
  const extKind = (e) => EXT_KIND[String(e || '').toLowerCase()] || null;

  let treeList;
  let sharedWithMe = [];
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
  let treeAt = '';
  let treeLoaded = false;
  let treeShares = false;
  let treeSince = '';
  async function loadTree() {
    const gen = treeGen;
    const at = lastRev;
    const since = treeSince;
    let d = null;
    try {
      const r = await fetch(api + '/page-dump' + (since ? '?since=' + since : ''));
      if (!r.ok) {
        if (await sessionGone(r)) return false;
        st('tree failed' + await errText(r), false); return false;
      }
      d = await r.json();
    } catch { st('tree failed (network)', false); return false; }
    if (gen !== treeGen) return false;   // a local patch superseded this response
    if (since) {
      const had = new Map();
      for (const n of nodes) if (n.page && typeof n.body === 'string') had.set(n.path, n);
      for (const n of d.nodes) {
        if (!n.page || n.link || typeof n.body === 'string') continue;
        const o = had.get(n.path);
        if (o && !o.link && o.rev === n.rev && o.size === n.size) n.body = o.body;
      }
    }
    if (!lastRev && typeof d.since === 'string') noteRev(d.since);
    if (typeof d.has_know === 'boolean' && typeof setKnowPopulated === 'function') setKnowPopulated(d.has_know);
    const first = !nodes.length;
    nodes = d.nodes;
    treeLoaded = true;
    if (scadG) scadG.forget();
    treeShares = typeof d.since === 'string';
    treeSince = treeShares ? d.since : '';
    treeAt = at;
    for (const [name, c] of pageCache) {
      const n = nodes.find((x) => x.page && x.path === name);
      if (!n || (typeof n.rev === 'number' && n.rev > c.rev)) pageCache.delete(name);
    }
    snapTree();
    renderTree();
    paintTabs();
    if (nodes.length) ghostPaint();
    if (current && linkOf(current)) paintLock();
    return true;
  }

  let rowByPath = new Map();
  let knowRows = new Map();
  function markCurrent() {
    for (const [p, row] of rowByPath)
      row.classList.toggle('cur', row.classList.contains('pg')
        ? mode !== 'know' && p === current : p === curFolder);
    for (const [k, row] of knowRows) row.classList.toggle('cur', mode === 'know' && k === current);
    paintLink();
  }

  function linkOf(name) {
    const n = name ? nodes.find((x) => x.page && x.path === name) : null;
    return n && n.link && n.link.host ? n.link : null;
  }
  function linkFrom(lk) {
    const m = /\/page\/(.+)\/(code|dir-index)$/.exec(lk.path || '');
    return lk.host + '/' + (m ? m[1] + (m[2] === 'code' ? '' : '/') : String(lk.path || '').replace(/^\/+/, ''));
  }
  function daLocal(da) {
    const m = /^~(\d+)\.(\d+)\.(\d+)\.\.(\d+)\.(\d+)\.(\d+)/.exec(da || '');
    return m ? new Date(Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5], +m[6])).toLocaleString(undefined,
      { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', hour12: false }) : '';
  }
  function linkBadge(lk) {
    if (!lk.seen || lk.seen.ok !== false) return null;
    const at = daLocal(lk.seen.at);
    return { copy: lk.host + ' unreachable or no longer sharing', since: at ? 'since ' + at : '' };
  }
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
  const linkCf = new Set();
  const linkStale = new Set();
  function linkRO(name) {
    const lk = linkOf(name);
    return !!lk && (lk.mode === 'read' || linkStale.has(name));
  }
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
  function setNodeDname(path, dname) {
    const n = nodes.find((x) => x.path === path);
    if (!n) return;
    if (dname) n.dname = dname; else delete n.dname;
  }
  function applyDnames(rn) {
    if (!rn) return;
    const segs = rn.name.split('/');
    const per = rn.dnames ? rn.dnames.split('/') : [];
    for (let i = 0; i + 1 < segs.length; i++)
      if (per[i]) setNodeDname(segs.slice(0, i + 1).join('/'), per[i]);
    setNodeDname(rn.name, rn.dname);
    if (typeof paintTabs === 'function') paintTabs();
  }
  function setTreePending(name, pending) {
    const n = nodes.find((x) => x.path === name && x.page);
    if (!n) return;
    if (pending) n.pending = true; else delete n.pending;
    renderTree();
  }
  function dropTreeNodes(path) {
    nodes = nodes.filter((n) => n.path !== path && !n.path.startsWith(path + '/'));
  }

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

  function treeItem(row, depth, key) {
    row.setAttribute('role', 'treeitem');
    row.setAttribute('aria-level', depth + 1);
    row.tabIndex = -1;
    row.dataset.tk = key;
    return row;
  }
  const treeRows = (list) => [...list.querySelectorAll('[role=treeitem]')]
    .filter((r) => r.style.display !== 'none');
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
        const hit = e.target !== row && e.target.closest('a, button') ? e.target : row;
        hit.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true,
          ctrlKey: e.ctrlKey, metaKey: e.metaKey }));
      } else if (mod || (e.shiftKey && e.key.length > 1)) return;
      else if (e.key === 'ArrowDown') to = rows[i + 1];
      else if (e.key === 'ArrowUp') to = rows[i - 1];
      else if (e.key === 'Home') to = rows[0];
      else if (e.key === 'End') to = rows[rows.length - 1];
      else if (e.key === 'ArrowRight') {
        if (open === 'false') row.latFold();
        else if (open === 'true' && rows[i + 1] && lv(rows[i + 1]) > lv(row)) to = rows[i + 1];
      } else if (e.key === 'ArrowLeft') {
        if (open === 'true') row.latFold();
        else for (let j = i - 1; j >= 0 && !to; j--) if (lv(rows[j]) < lv(row)) to = rows[j];
      } else if (e.key.length === 1 && e.key !== ' ') {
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

  const SORTS = { name: 'Sort: name', 'name-desc': 'Sort: name, descending' };
  const treeSort = () => (localStorage.appSort === 'name-desc' ? 'name-desc' : 'name');
  const treeColl = new Intl.Collator();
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
        row.innerHTML = ico(lk ? 'link' : kindExt(n.kind));
        row.append(document.createTextNode((n.dname || n.path.split('/').pop()) + '.' + kindExt(n.kind)));
        if (n.dname) row.title = n.path;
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
    const aw = $('aclwrap');
    if (aw && !aw.hidden) renderPublished();
    renderConfBadge();
  }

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
    showShare((nodes.find((n) => !n.page && n.path === path) || {}).dshare || 'private');
    const c = pageCount(path);
    st('folder · ' + c + ' page' + (c === 1 ? '' : 's'));
  }

// ── src/31-marks.js ───────────────────────────────────────────────────────
  customElements.define('lat-marks', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<aside class="tree" id="markpane">
  <input id="mfilter" type="search" placeholder="filter bookmarks" aria-label="Filter bookmarks" autocomplete="off" spellcheck="false">
  <div id="marklist"><div class="muted kwait">loading bookmarks…</div></div>
</aside>`;
    }
  });
  let marks = null;                      // [{url, title, folder}], null until loaded
  let marksSeq = 0;
  const marksColl = collStore('marksColl');
  const markList = $('marklist');
  const readerUrl = (url) => '/apps/lattice/?q=' + encodeURIComponent(url);

  async function loadMarks() {
    const my = ++marksSeq;
    let d = null;
    try {
      const r = await fetch(api + '/bookmarks-json');
      if (r.ok) d = await r.json();
    } catch {}
    if (my !== marksSeq) return;
    if (!Array.isArray(d)) {
      if (!marks) markList.replaceChildren(marksNote('bookmarks did not load'));
      return;
    }
    marks = d;
    try { localStorage.latBm = JSON.stringify({ t: Date.now(), u: d.map((b) => b.url) }); } catch {}
    renderMarks();
  }
  const marksNote = (t) => {
    const e = document.createElement('div');
    e.className = 'muted';
    e.style.padding = '4px 8px';
    e.textContent = t;
    return e;
  };

  function markGo(e, url) {
    if (e.ctrlKey || e.metaKey || e.shiftKey || e.button !== 0) return;
    e.preventDefault();
    browseIn(readerUrl(url));
  }
  async function markMove(b) {
    const f = await ask('move ' + (b.title || b.url) + ' to folder (empty for none):',
      b.folder, 'move');
    if (f === null) return;
    const r = await mutate(api + '/bookmark-move?url=' + encodeURIComponent(b.url)
      + '&folder=' + encodeURIComponent(f.trim()));
    if (!r.ok) { st('move failed' + await errText(r), false); return; }
    st(f.trim() ? 'moved to ' + f.trim() : 'moved out of its folder');
    loadMarks();
  }
  async function markDrop(b) {
    if (!(await askDanger('remove bookmark ' + (b.title || b.url) + '?', 'remove'))) return;
    const r = await mutate(api + '/unbookmark?url=' + encodeURIComponent(b.url));
    if (!r.ok) { st('remove failed' + await errText(r), false); return; }
    st('bookmark removed');
    loadMarks();
  }

  function markRow(b, depth) {
    const row = document.createElement('div');
    row.className = 'mrow';
    row.style.marginLeft = (depth * 14) + 'px';
    const a = document.createElement('a');
    a.className = 'pg';
    a.href = readerUrl(b.url);
    a.title = b.url;
    a.textContent = b.title || b.url;    // titles are content: textContent
    a.onclick = (e) => markGo(e, b.url);
    const mv = tip(document.createElement('button'), 'Move to folder');
    const rm = tip(document.createElement('button'), 'Remove bookmark');
    for (const [x, icon, run] of [[mv, 'folder', markMove], [rm, 'x', markDrop]]) {
      x.type = 'button';
      x.className = 'sbtn';
      x.innerHTML = ico(icon);
      x.onclick = () => run(b);
    }
    row.append(a, mv, rm);
    return row;
  }

  function renderMarks() {
    if (!marks) return;
    const q = $('mfilter').value.trim().toLowerCase();
    const hit = (b) => !q || [b.title, b.url, b.folder]
      .some((x) => String(x || '').toLowerCase().includes(q));
    const shown = marks.filter(hit);
    markList.textContent = '';
    if (!shown.length) {
      markList.append(marksNote(q ? 'no bookmark matches that'
        : 'no bookmarks yet. The reader’s star keeps one.'));
      return;
    }
    const byFolder = new Map();
    for (const b of shown) {
      const f = b.folder || '';
      if (!byFolder.has(f)) byFolder.set(f, []);
      byFolder.get(f).push(b);
    }
    const coll = marksColl.get();
    for (const f of [...byFolder.keys()].filter(Boolean).sort((a, b) => a.localeCompare(b))) {
      const folded = !q && coll.includes(f);
      markList.append(folderRow(f, 0, folded, () => { marksColl.flip(f); renderMarks(); }));
      if (!folded) for (const b of byFolder.get(f)) markList.append(markRow(b, 1));
    }
    for (const b of byFolder.get('') || []) markList.append(markRow(b, 0));
  }
  $('mfilter').oninput = renderMarks;
  document.addEventListener('lat-pane', (e) => {
    if (e.detail.side === 'l' && e.detail.id === 'marks') loadMarks();
  });
  if (paneShows('l', 'marks')) loadMarks();

// ── src/34-treemenu.js ────────────────────────────────────────────────────
  function treeTarget(row) {
    const tk = (row && row.dataset.tk) || '';
    if (row && row.closest && row.closest('#knowlist')) {
      if (tk.startsWith('p:')) return { kind: 'kmem', path: tk.slice(2) };
      if (tk.startsWith('f:')) return { kind: 'kfolder', path: tk.slice(2) };
      return null;
    }
    if (tk.startsWith('p:')) return { kind: 'page', path: tk.slice(2) };
    if (tk.startsWith('f:')) return { kind: 'folder', path: tk.slice(2) };
    if (tk.startsWith(SWM + '/')) {
      const rest = tk.slice(SWM.length + 1);
      const cut = rest.indexOf('/');
      if (cut < 0) return null;
      const host = rest.slice(0, cut), path = rest.slice(cut + 1);
      const it = sharedWithMe.find((s) => s.host === host && s.path === path);
      return it ? { kind: 'swm', it } : null;
    }
    return null;
  }
  function treeDelete(row) {
    const t = treeTarget(row);
    if (!t) return;
    if (t.kind === 'swm') removeShared(t.it);
    else deletePath(t.path, t.kind === 'folder');
  }
  treeList.latDel = treeDelete;

  async function knowShareOpen(t) {
    if (t.kind === 'kfolder') await pickKnowFolder(t.path); else await openIn('know', t.path);
    if (t.kind === 'kfolder' ? knowFolder !== t.path : current !== t.path) return;
    paneOpen('r', true);
    paneTab('r', 'page');
    const sec = $('sharesec');
    if (sec && sec.scrollIntoView) sec.scrollIntoView({ block: 'nearest' });
  }
  action({ id: 'know-share', name: 'Share memory', home: 'Right pane › Sharing',
    when: () => mode === 'know' && !!current && knowFolder === null,
    run: () => knowShareOpen({ kind: 'kmem', path: current }) });

  let treeMenuEl = null;
  let treeMenuRow = null;
  let treeMenuAt = 0;
  function treeMenuClose(refocus) {
    if (!treeMenuEl) return;
    treeMenuEl.remove();
    treeMenuEl = null;
    const row = treeMenuRow;
    treeMenuRow = null;
    if (refocus && row && row.isConnected) row.focus();
  }
  function treeMenu(row, x, y, right) {
    const t = treeTarget(row);
    if (!t) return false;
    if (treeMenuEl && treeMenuRow === row) return true;
    treeMenuClose(false);
    const m = document.createElement('div');
    m.className = 'dtmenu treemenu';
    m.setAttribute('role', 'menu');
    const item = (id, label, run) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.setAttribute('role', 'menuitem');
      b.dataset.mi = id;
      b.textContent = label;
      b.onclick = () => { treeMenuClose(true); run(); };
      if (id === 'del') b.classList.add('danger');
      m.append(b);
    };
    if (t.kind === 'kmem' || t.kind === 'kfolder') {
      item('share', 'Share\u2026', () => knowShareOpen(t));
    } else if (t.kind === 'page') {
      item('link', 'Copy link', () => copyLink(pageUrb(t.path)));
      item('mv', 'Rename', () => askMovePage(t.path));
      item('pdf', 'Export PDF', () => exportPagePdf(t.path));
      item('del', 'Delete', () => treeDelete(row));
    } else if (t.kind === 'folder') {
      item('new', 'New page here', async () => { if (await guardDirty()) newFile(t.path); });
      item('share', 'Share folder', async () => {
        await pickFolder(t.path);
        if (curFolder !== t.path) return;
        paneOpen('r', true);
        paneTab('r', 'page');
        const sec = $('sharesec');
        if (sec && sec.scrollIntoView) sec.scrollIntoView({ block: 'nearest' });
      });
      item('mv', 'Rename', () => moveFolder(t.path));
      item('del', 'Delete', () => treeDelete(row));
    } else {
      item('link', 'Copy link', () => copyLink(swmUrb(t.it)));
      if (!itDir(t.it) && t.it.kind !== 'know') item('in', 'Move into my pages', () => askMoveIn(t.it));
      if (t.it.mode === 'read' && t.it.kind !== 'know') item('ask', 'Request edit access', () => askEdit(t.it.host, t.it.path));
      item('del', 'Remove from list', () => treeDelete(row));
    }
    m.onkeydown = (e) => {
      const bs = [...m.querySelectorAll('button')];
      const i = bs.indexOf(document.activeElement);
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        bs[(i + (e.key === 'ArrowDown' ? 1 : bs.length - 1)) % bs.length].focus();
      } else if (e.key === 'Escape' || e.key === 'Tab') {
        e.preventDefault();
        treeMenuClose(true);
      }
    };
    m.style.visibility = 'hidden';
    document.body.append(m);
    const w = m.offsetWidth, h = m.offsetHeight;
    m.style.left = Math.max(4, Math.min(right ? x - w : x, innerWidth - w - 4)) + 'px';
    m.style.top = Math.max(4, y + h > innerHeight - 4 ? y - h : y) + 'px';
    m.style.visibility = '';
    treeMenuEl = m;
    treeMenuRow = row;
    treeMenuAt = performance.now();
    m.querySelector('button').focus();
    return true;
  }
  const rowSpot = (row) => {
    const r = row.getBoundingClientRect();
    return [r.left + 16, r.bottom];
  };
  function treeContext(e) {
    const row = e.target.closest('[role=treeitem]');
    if (!row || !treeTarget(row)) return;
    e.preventDefault();
    if (lpDown) { lpFired = true; clearTimeout(lpTimer); }
    const [x, y] = e.clientX || e.clientY ? [e.clientX, e.clientY] : rowSpot(row);
    treeMenu(row, x, y);
  }
  treeList.addEventListener('contextmenu', treeContext);

  function rowMore(row, name, rowName = name) {
    if (!row.hasAttribute('aria-label')) row.setAttribute('aria-label', rowName);
    const b = document.createElement('span');
    b.className = 'rmore';
    b.setAttribute('role', 'button');
    b.tabIndex = -1;
    b.setAttribute('aria-label', 'More actions for ' + name);
    b.title = 'More actions';
    b.innerHTML = ico('more');
    b.addEventListener('pointerdown', (e) => e.stopPropagation());
    b.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (treeMenuEl && treeMenuRow === row) { treeMenuClose(true); return; }
      const r = b.getBoundingClientRect();
      treeMenu(row, r.right, r.bottom + 2, true);
    });
    b.addEventListener('auxclick', (e) => { e.preventDefault(); e.stopPropagation(); });
    row.append(b);
    return b;
  }

  const LP_MS = 500, LP_SLOP = 10;
  let lpTimer = 0, lpDown = null, lpFired = false;
  const lpCancel = () => { clearTimeout(lpTimer); lpDown = null; };
  treeList.addEventListener('pointerdown', (e) => {
    if (e.pointerType === 'mouse') return;
    const row = e.target.closest('[role=treeitem]');
    if (!row || !treeTarget(row)) return;
    lpDown = { row, x: e.clientX, y: e.clientY };
    clearTimeout(lpTimer);
    lpTimer = setTimeout(() => {
      const d = lpDown;
      if (!d || !d.row.isConnected) return;
      lpFired = true;
      if (navigator.vibrate) try { navigator.vibrate(10); } catch {}
      treeMenu(d.row, d.x, d.y);
    }, LP_MS);
  });
  treeList.addEventListener('pointermove', (e) => {
    if (lpDown && Math.hypot(e.clientX - lpDown.x, e.clientY - lpDown.y) > LP_SLOP) lpCancel();
  });
  for (const t of ['pointerup', 'pointercancel', 'pointerleave']) treeList.addEventListener(t, lpCancel);
  treeList.addEventListener('scroll', lpCancel, true);
  treeList.addEventListener('click', (e) => {
    if (!lpFired) return;
    lpFired = false;
    e.preventDefault();
    e.stopPropagation();
  }, true);

  addEventListener('pointerdown', (e) => {
    lpFired = false;
    const more = e.target.closest && e.target.closest('.rmore');
    if (more && treeMenuRow && treeMenuRow.contains(more)) return;
    if (treeMenuEl && !treeMenuEl.contains(e.target)) treeMenuClose(false);
  }, true);
  addEventListener('keydown', () => { lpFired = false; }, true);
  addEventListener('resize', () => treeMenuClose(false));
  addEventListener('scroll', (e) => {
    if (treeMenuEl && !treeMenuEl.contains(e.target)
      && performance.now() - treeMenuAt > 300) treeMenuClose(false);
  }, true);

  window.latTreeMenu = { open: (tk) => {
    const row = [...treeList.querySelectorAll('[role=treeitem]')].find((r) => r.dataset.tk === tk);
    if (!row) return false;
    const [x, y] = rowSpot(row);
    return treeMenu(row, x, y);
  } };

// ── src/35-pages.js ───────────────────────────────────────────────────────
  const setFolderCtx = (name) =>
    { folderCtx = name.includes('/') ? name.slice(0, name.lastIndexOf('/')) : ''; };

  let openSeq = 0;
  let openDrawers = 0;
  function openNext(bg) { busyEnd('open'); openDrawers = bg ? -1 : drawerSeq; return ++openSeq; }
  async function openPage(name, start = false, bg, startRn = null) {
    if (!linkOf(name) && !validName(name)) {
      const w = wikiTarget(name);
      if (w) {
        name = w.name;
        if (!startRn && (w.dname || w.dnames)) startRn = w;
      }
    }
    if (!(await guardDirty())) return false;
    const my = openNext(bg);
    grubPath = null; grubShip = null; grubRev = null; grubUnsure = null; grubLoading = false;
    if (mode === 'know') setMode('pages');
    src.readOnly = false;
    setFolderCtx(name);
    const q = await offGet(name);
    if (q) {
      const d = { body: q.body, kind: q.kind, rev: qBase(q), share: 'private' };
      applyPage(name, d, true);
      snapPage(name, d);
      return true;
    }
    const hit = !linkOf(name) && pageCache.get(name);
    if (hit) {
      const local = ['md', 'gmi', 'html', 'text'].includes(hit.kind);
      applyPage(name, local ? { ...hit, html: undefined } : hit, local);
      curRev = isRev(hit.rev) ? hit.rev : null;
      shipText.set(name, hit.body);
      freshPending.delete(name);
      snapPage(name, hit);
      return true;
    }
    const node = nodes.find((n) => n.page && n.path === name);
    const painted = !!node && typeof node.body === 'string';
    if (!linkOf(name)) sensWait = name;
    try { return await openRead(name, my, node, painted, start, startRn); }
    finally {
      if (sensWait === name) {
        sensWait = null;
        if (current === name && !curFolder) refreshSensitive(name);
      }
    }
  }
  async function openRead(name, my, node, painted, start, startRn) {
    const owed = !painted || !['md', 'gmi', 'html', 'text'].includes(node.kind);
    const end = owed ? busy('open') : null;
    const late = painted ? 0
      : setTimeout(() => { if (my === openSeq) stWork('opening ' + name + '\u2026'); }, BUSY_MS);
    const bodyShown = (kind) => {
      clearTimeout(late);
      if (end && ['md', 'gmi', 'html', 'text'].includes(kind)) end();
    };
    try { return await openReadRun(name, my, node, painted, bodyShown, start, startRn); }
    finally { if (end) end(); clearTimeout(late); }
  }
  async function openReadRun(name, my, node, painted, bodyShown, start, startRn) {
    if (painted) {
      applyPage(name, node, true);
      freshPending.set(name, { body: node.body, at: Date.now() });
      snapPage(name, node);
    }
    let fromUrl = null;
    if (!painted) {
      fromUrl = location.pathname + location.search;
      history.replaceState(null, '', '/apps/lattice/app?name=' + encodeURIComponent(name));
      if (node && !linkOf(name)) {
        const b = await bodyRead(name);
        if (my !== openSeq) return;
        if (b) {
          srcRead(name).catch(() => {});
          painted = true;
          applyPage(name, b, true);
          curRev = isRev(b.rev) ? b.rev : null;   // a fresh read: its rev may be claimed
          shipText.set(name, b.body);
          snapPage(name, b);
          bodyShown(b.kind || node.kind);
        }
      }
    }
    const unwind = () => { if (fromUrl && my === openSeq) history.replaceState(null, '', fromUrl); };
    const shown = src.value;
    let d = null, gen = -1;
    try {
      gen = sensGen;
      const r = await srcRead(name);
      if (r.status === 504 && linkOf(name)) {
        linkSeen(name, false);
        let j = null;
        try { j = await r.json(); } catch {}
        if (my !== openSeq) return;
        const why = (j && j.error) || linkOf(name).host + ' is unreachable or no longer shares this page';
        if (j && j.cached && typeof j.cached.body === 'string') {
          linkStale.add(name);
          applyPage(name, j.cached);
          st(why + '. Showing the last copy read, read-only', false);
          return true;
        }
        if (painted) return true;
        st('open failed: ' + why, false); unwind();
        return false;
      }
      if (!r.ok) {
        freshPending.delete(name);
        if (painted) return true;
        if (start && r.status === 404 && my === openSeq && await startable(name) && my === openSeq && tabStart(name, startRn))
          return true;
        st('open failed' + await errText(r), false); unwind();
        return my === openSeq ? false : undefined;
      }
      d = await r.json();
    } catch {
      freshPending.delete(name);
      if (painted) return true;
      st('open failed', false); unwind();
      return my === openSeq ? false : undefined;
    }
    if (typeof d.sensitive === 'boolean' && sensGen === gen) sensKnown.set(name, d.sensitive);
    if (typeof d.kept === 'boolean') keptKnown.set(name, d.kept);
    if (my !== openSeq) {
      const nd = nodes.find((n) => n.page && n.path === name);
      if (!d.link && !pageCache.has(name) && nd && !nd.link && nd.body === d.body
          && !(typeof nd.rev === 'number' && nd.rev > d.rev)) pageCache.set(name, d);
      return;
    }
    if (d.link) { linkSeen(name, true); linkStale.delete(name); linkCf.delete(name); }
    const wrEd = wrLive() && wr.editing && wr.editing();
    if (painted && (src.value !== shown || dirty || wrEd)) {
      if (current === name && typeof d.comments === 'boolean') cmtShow(name, d.comments);
      reconcileFresh(name, shown, d);
      return true;
    }
    if (!d.link) pageCache.set(name, d);
    snapPage(name, d);
    const keepErr = painted && current === name && d.body === shown && d.kind === curKind && !!status.style.color;
    applyPage(name, d, false, keepErr);
    return true;
  }
  const bodyRead = async (name, o = {}) => {
    try {
      const r = await tfetch(api + '/page-source?name=' + encodeURIComponent(name), {}, o.ms || 20000);
      if (shipGone(r)) { o.gone = true; return null; }
      if (!r.ok) return null;
      const d = await r.json();
      if (typeof d.body !== 'string' || d.link) return null;
      return { body: d.body, kind: d.kind, rev: d.rev, share: d.share, comments: d.comments };
    } catch { o.gone = true; return null; }
  };
  function applyPage(name, d, quiet, keepErr) {
    if (name !== current) writerNewDoc();
    shipDoc = null;      // the ship's render on show was another document's
    curFolder = null;
    setCtlLabels();
    setOpen(name, { readOnly: true, kind: d.kind,
      url: '/apps/lattice/app?name=' + encodeURIComponent(name) });
    curKind = d.kind;
    curRev = quiet || !isRev(d.rev) ? null : d.rev;
    if (isRev(d.rev)) paintRev.set(name, d.rev);
    if (quiet) shipText.delete(name); else { shipText.set(name, d.body); freshPending.delete(name); }
    refreshTexButton();
    src.value = d.body;
    dirty = false;
    everTyped = false;
    render(); syncSoon();
    markCurrent();
    if (!keepErr) st(d.kind + ' · rev ' + d.rev);
    exitRev();
    src.readOnly = linkRO(name);
    paintLock();         // and read-only while another window edits it
    paintCas();
    resetPanels();
    showShare(d.share || 'private');
    cmtShow(name, d.comments);
    cerr.textContent = '\u00a0'; cerr.className = 'ok';
    if (typeof d.html === 'string' && d.kind !== 'tex' && !(taskLive() && hasTask(d.body)) && !(d.kind === 'md' && outsideOn(name))) shipPaint(d);
    else if (!quiet) refreshPreview();
    else paintLocal();
    if (!CONTENT() && !quiet) checkErrors();
    drawersCloseSince(openDrawers);
  }

  function blankPage(into) {
    if (mode === 'know') setMode('pages');
    openNext();          // an open still in flight must not land over this
    writerNewDoc();
    folderCtx = into || '';
    curFolder = null;
    curKind = null;
    pkind.value = 'md';
    refreshTexButton();
    exitGrub();
    exitRev();
    setCtlLabels();
    setOpen(null, { shown: into ? into + '/' : '', url: '/apps/lattice/app' });
    src.value = '';
    dirty = false;
    everTyped = false;   // a new file is a fresh editor state, like applyPage
    render();
    renderTree();
    st('new page, just write');
    prevBlank();
    showShare('private');
    cerr.textContent = '\u00a0'; cerr.className = 'ok';
  }

  const inboxName = (d = new Date()) => {
    const p = (n, w = 2) => String(n).padStart(w, '0');
    return 'inbox/' + d.getFullYear() + '-' + p(d.getMonth() + 1) + '-' + p(d.getDate())
      + '-' + p(Math.floor(Math.random() * 10000), 4);
  };
  async function newBlank({ newTab = false, kind = 'md', into = '' } = {}) {
    if (newTab) await openIn('page', '', { newTab: true });
    else if (!(await docTab()) || !(await guardDirty())) return;
    else blankPage(into);
    if (!activeTab || activeTab.kind !== 'page' || activeTab.key || current !== null) return;
    if (kind !== 'md') {
      pkind.value = kind;
      paintPath();
      refreshTexButton();
      if (isRich(kind)) { if (!(await writerBlank(kind))) return; }
      else if (kind === 'scad') { if (!(await scadBlank())) return; }
      else render();
    }
    if (!isRich(kind)) src.focus();
  }

  let newMenuEl = null;
  let newMenuAnchor = null;
  function closeNewMenu(refocus = false) {
    if (!newMenuEl) return;
    newMenuEl.remove();
    newMenuEl = null;
    const a = newMenuAnchor;
    newMenuAnchor = null;
    if (a) {
      a.setAttribute('aria-expanded', 'false');
      if (refocus && a.isConnected) a.focus();
    }
  }
  function openNewMenu(anchor, { newTab = false, into = '' } = {}) {
    if (typeof closeUploadMenu === 'function') closeUploadMenu(false);
    if (newMenuEl && newMenuAnchor === anchor) { closeNewMenu(true); return; }
    closeNewMenu(false);
    const m = document.createElement('div');
    m.id = 'newmenu';
    m.className = 'dtmenu newpop';
    m.setAttribute('role', 'menu');
    m.setAttribute('aria-label', 'Create new');
    let lastGroup = '';
    for (const d of DOC_TYPES) {
      if (d.group !== lastGroup) {
        lastGroup = d.group;
        const g = document.createElement('div');
        g.className = 'newgrp';
        g.setAttribute('role', 'presentation');
        g.textContent = d.group;
        m.append(g);
      }
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'newopt';
      b.setAttribute('role', 'menuitem');
      b.dataset.newKind = d.kind;
      const ic = document.createElement('span');
      ic.className = 'newic newic-' + d.icon;
      ic.innerHTML = ico(d.icon);
      const lbl = document.createElement('span');
      lbl.className = 'newlbl';
      const nm = document.createElement('span');
      nm.className = 'newname';
      nm.textContent = d.name;
      const ext = document.createElement('span');
      ext.className = 'newext';
      ext.textContent = '(.' + d.ext + ')';
      lbl.append(nm, ' ', ext);
      b.append(ic, lbl);
      b.onclick = () => { closeNewMenu(false); newBlank({ newTab, kind: d.kind, into }); };
      m.append(b);
    }
    const sep = document.createElement('div');
    sep.className = 'newsep';
    sep.setAttribute('role', 'separator');
    m.append(sep);
    for (const [act, icon, name, run] of [
      ['folder', 'fplus', 'New Folder', () => newFolder()],
      ['template', 'tpl', 'From Template\u2026', () => newFromTemplate()],
    ]) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'newopt newact';
      b.setAttribute('role', 'menuitem');
      b.dataset.newAct = act;
      const ic = document.createElement('span');
      ic.className = 'newic';
      ic.innerHTML = ico(icon);
      const nm = document.createElement('span');
      nm.className = 'newname';
      nm.textContent = name;
      b.append(ic, nm);
      b.onclick = () => { closeNewMenu(false); run(); };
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
        closeNewMenu(true);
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
    newMenuEl = m;
    newMenuAnchor = anchor || null;
    if (anchor) anchor.setAttribute('aria-expanded', 'true');
    const first = m.querySelector('button[role=menuitem]');
    if (first) first.focus();
  }
  addEventListener('mousedown', (e) => {
    if (newMenuEl && !newMenuEl.contains(e.target)
      && (!newMenuAnchor || !newMenuAnchor.contains(e.target))) closeNewMenu(false);
  }, true);
  addEventListener('keydown', (e) => {
    if (newMenuEl && e.key === 'Escape') { e.preventDefault(); closeNewMenu(true); }
  });
  addEventListener('keydown', (e) => {
    if (!(e.ctrlKey || e.metaKey) || !e.altKey || e.shiftKey) return;
    if (e.code !== 'KeyN' && String(e.key || '').toLowerCase() !== 'n') return;
    e.preventDefault();
    closeNewMenu(false);
    if (typeof closeUploadMenu === 'function') closeUploadMenu(false);
    newBlank();
  }, true);
  const startable = async (name) => {
    if (!validName(name) || linkOf(name) || nodes.some((n) => !n.page && n.path === name)) return false;
    if (!knowHave) await loadKnow();
    return knowHave && !knowEntry(name);
  };
  function startNamed(name, rn = null) {
    blankPage('');
    newRn = rn && (rn.dname || rn.dnames) ? rn : null;
    setFolderCtx(name);
    setOpen(null, { shown: name });
  }

  function newFile(into, focusName = true) {
    if (!focusName) return blankPage(into);
    (async () => {
      const seed = into ? into.replace(/\/+$/, '') + '/' : '';
      const picked = await askNameKind('page name (e.g. notes/todo)', seed,
        'create', pkind.value, false, true);
      if (!picked) return;
      if (!picked.name || picked.name + '/' === seed) return newBlank({ kind: picked.kind });
      return createPage(picked.name, picked.kind);
    })();
  }
  function typedPage(typed, kind = 'md') {
    let name = String(typed || '').trim().replace(/^\/+|\/+$/g, '');
    const dot = name.lastIndexOf('.');
    const ext = dot > 0 ? extKind(name.slice(dot + 1)) : null;
    if (ext) { kind = ext; name = name.slice(0, dot); }
    const rn = realName(name);
    return rn && { rn, kind };
  }
  async function createPage(typed, kind = 'md') {
    const tp = typedPage(typed, kind);
    if (!tp) return;
    if (!(await docTab())) return;
    const { rn } = tp;
    const name = rn.name;
    kind = tp.kind;
    blankPage(name.includes('/') ? name.slice(0, name.lastIndexOf('/')) : '');
    newRn = rn;
    pkind.value = kind;
    if (isRich(kind) && !(await writerBlank(kind))) return;
    if (kind === 'scad' && !src.value.trim() && !(await scadBlank())) return;
    setOpen(null, { shown: name });
    const already = nodes.some((n) => n.page && n.path === name);
    if (!already) { addTreeNode(name, kind, true); applyDnames(rn); snapTree(); renderTree(); }
    const queued = (await save()) === 'queued';
    if (!already && !queued) {
      if (current === name) setTreePending(name, false);
      else { dropTreeNodes(name); snapTree(); renderTree(); }
    }
    src.focus();
  }
  async function createNamed(name, kind) { if (await guardDirty()) return createPage(name, kind); }
  window.latCreate = createNamed;
  window.latStartNamed = async (name) => {
    if ((await docTab()) && (await guardDirty())) startNamed(name);
  };

  async function newFolder() {
    let seed = folderCtx ? folderCtx + '/' : '';
    for (;;) {
      const typed = await askName('folder name (e.g. notes or notes/sub)', seed, 'create');
      if (!typed) return;
      const rn = realName(typed);
      const name = rn.name;
      const r = await mutate(api + '/folder-new?name=' + encodeURIComponent(name) + dnameQ(rn));
      if (r.ok || r.offline) {
        st(r.offline ? 'folder created offline' : 'folder created');
        addFolderNodes(name);
        applyDnames(rn);
        snapTree();
        renderTree();
        return;
      }
      st('folder failed' + await errText(r), false);
      seed = typed;
    }
  }


  const flushPending = () => {
    if (!savePending) return;
    const pending = savePending;
    savePending = false;
    if (!dirty && !pending.create) return;
    if (typeof pending === 'function') pending(); else autosave();
  };
  const queueSave = (fn, create) => {
    const prev = savePending;
    const keep = typeof prev === 'function' && prev.create;
    savePending = Object.assign(keep
      ? async () => { await prev(); if (create || dirty) return fn(); } : fn,
    { create: !!create || keep });
  };
  const patchLocal = (name, kind, sent, rev) => {
    sent = sent || '\n';
    shipText.set(name, sent);
    try {
      const sp = JSON.parse(localStorage.appPage || 'null');
      if (sp && sp.name === name && rev) snapPage(name, { ...sp, body: sent, rev, html: undefined });
    } catch {}
    const c = pageCache.get(name);
    const k = kind || (c && c.kind);
    if (c && rev && ['md', 'gmi', 'html', 'text', 'tex'].includes(k)) {
      pageCache.set(name, { ...c, body: sent, kind: k, rev, html: undefined });
    } else pageCache.delete(name);
    if (scadG) scadG.forget(name);
    const nd = nodes.find((n) => n.page && n.path === name);
    if (nd && !nd.link) { nd.body = sent; if (kind) nd.kind = kind; if (isRev(rev)) nd.rev = rev; persistTree(); }
    ownStashed.delete(name);
  };
  window.addEventListener('beforeunload', (e) => {
    if (!window.__latUnsaved()) return;
    e.preventDefault();
    e.returnValue = '';
  });

  const linkBase = (name) => (linkOf(name) && isRev(curRev) ? '&base=' + curRev : '');
  async function linkSaveFail(name, w) {
    const lk = linkOf(name);
    const r = w.r;
    if (!lk) return false;
    if (r && r.status === 409) {
      linkCf.add(name);           // autosave stands down; the bar offers the ways out
      st('not saved: ' + lk.host + ' changed this page since you opened it', false);
    } else if (w.gone) {
      if (r && r.status === 504) linkSeen(name, false);
      st('not saved: ' + lk.host + ' is unreachable or no longer shares this page', false);
    } else return false;
    if (current === name) { cerr.textContent = 'NOT saved'; cerr.className = 'err'; }
    paintLinkCf(current);
    return true;
  }

  let newRn = null;
  const rnOf = (name) => {
    const rn = realName(name);
    return newRn && rn && newRn.name === rn.name ? newRn : null;
  };
  const createdHere = (creating, name) => creating && current === null && pname.value === name;
  const pageHere = () => mode !== 'know' && !grubPath;
  const drawnNames = new Set();
  const queuedNames = new Set();
  const triedCreates = new Map();
  const drawName = () => {
    let name = inboxName();
    for (let i = 1; i < 5 && (drawnNames.has(name) || queuedNames.has(name)
      || nodes.some((n) => n.path === name)); i++) name = inboxName();
    return name;
  };
  const reshow = (tabId, from, to) => {
    const t = allTabs().find((x) => x.id === tabId);
    if (!t || t.kind !== 'page' || t.key) return false;
    if (t === activeTab) {
      if (!pageHere() || current !== null || pname.value.trim() !== from) return false;
      setOpen(null, { shown: to });
    } else if (t.snap && (t.snap.shown || '').trim() === from) t.snap.shown = to;
    else return false;
    return true;
  };
  const madePage = (name) => {
    const rn = realName(name);
    return !!rn && nodes.some((n) => n.page && n.path === rn.name && !n.pending);
  };
  async function save(kindOverride, fixed, drawn = 0, auto = false) {
    if (!fixed && !writerSync()) return;
    if (!fixed && current && mode !== 'know' && !grubPath
        && (freshReconciling.has(current) || (freshPending.get(current) && freshPending.get(current).d))) {
      const name0 = current, hadHold = casHold.has(name0);
      await flushFresh(name0, true);
      if (current !== name0 || (!hadHold && casHold.has(name0))) return;
    }
    if (!fixed && curFolder) { st('folder selected — open a page to edit', false); return; }
    if (!fixed && viewingRev !== null) { st('viewing rev ' + viewingRev + ' — use restore', false); return; }
    const typed = pname.value.trim();
    let name = fixed ? fixed.name : /\/$/.test(typed) ? '' : typed.replace(/^\/+|\/+$/g, '');
    if (!fixed) deletedHere = null;
    if (!name) {
      if (fixed || current !== null) { st('name required', false); return; }
      if (!src.value.trim() || (isRich(kindOverride || curKind || pkind.value) && !everTyped)) {
        dirty = false; st('new page, just write'); return;
      }
      name = drawName();
      drawnNames.add(name);
      setOpen(null, { shown: name });
    }
    if (fixed) drawn = fixed.drawn || 0;
    const creating = !!fixed || current === null;
    if (creating && !drawn && drawnNames.has(name)) drawn = 1;
    if (saving) {
      const doc = current, shown = pname.value;
      const own = fixed || (creating ? { name, body: src.value,
        kind: kindOverride || curKind || pkind.value, rn: rnOf(name),
        existed: madePage(name), tab: activeTab && activeTab.id, drawn } : null);
      if (creating && !fixed && own.rn) newRn = null;
      queueSave(() => {
        if (own && !own.existed && madePage(own.name)) {
          const rn = realName(own.name);
          if (!fixed && mode !== 'know' && !grubPath && rn && current === rn.name && dirty)
            return save(kindOverride);
          return;
        }
        const here = !fixed && mode !== 'know' && !grubPath && current === doc
          && (doc !== null || pname.value === shown);
        if (here) { if (own && own.rn) newRn = own.rn; return save(kindOverride, undefined, drawn, auto); }
        if (own) return save(kindOverride, own);
      }, creating);
      return 'queued';
    }
    st('saving…');
    let sent = fixed ? fixed.body : src.value;
    const kind = fixed ? fixed.kind : kindOverride || curKind || pkind.value;
    const rn = realName(name);
    if (!rn) {
      st('bad name — use at least one letter or digit', false);
      return;
    }
    const rnc = !creating ? null : rn.dnames ? rn : fixed ? fixed.rn : rnOf(name);
    if (!fixed && rnc && rnc === newRn) newRn = null;
    const dname = rnc ? rnc.dname : '';
    if (rn.name !== name) {
      name = rn.name;
      if (!fixed) setOpen(current, { shown: name, readOnly: pname.readOnly });
    }
    const failed = () => {
      if (creating && nodes.some((n) => n.page && n.path === name && n.pending)) {
        dropTreeNodes(name); snapTree(); renderTree();
      }
      flushPending();
    };
    if (!fixed && editLocked()) { st(LOCK_NOTE, false); return failed(); }
    if (tooBig(sent)) { st(TOO_BIG, false); return failed(); }
    const base = creating ? null : baseFor(name, curRev);
    const url = api + '/page-save?name=' + encodeURIComponent(name) +
      '&type=' + kind + (creating ? '&new=1&by=' + winId : casQ(name, base)) + dnameQ(rnc)
      + (creating ? '' : linkBase(name));
    let w = { gone: true };
    const sentSeq = offSeq();
    casHold.delete(name);       // a save on purpose tries again
    paintCas();
    noteSent(name, sent);
    saving = true;
    try {
      if (!(jobWait && !creating && !linkOf(name)))
        w = await shipWrite(url, { method: 'POST', body: sent || '\n' }, { save: true });
      await takeRev(name, w);
    } finally { saving = false; }
    const r = w.r;
    if (await linkSaveFail(name, w)) return failed();
    if (w.gone) {
      if (auto && creating && !drawn && !fixed) {
        if (rnc) newRn = rnc;
        if (!triedCreates.has(name)) triedCreates.set(name, new Set());
        triedCreates.get(name).add(sent || '\n');
        st(UNREACHED_NOTE, false);
        cerr.textContent = 'NOT saved'; cerr.className = 'err';
        clearTimeout(autoTimer);
        autoTimer = setTimeout(autosave, AUTO_RETRY);
        return failed();
      }
      const queued = await enqueueSave(name, kind, sent, creating, rnc, undefined, creating && !!drawn);
      if (!queued) {
        cerr.textContent = 'NOT saved'; cerr.className = 'err';
        return failed();
      }
      if (creating) {
        queuedNames.add(name);
        addTreeNode(name, kind, false); applyDnames(rnc); snapTree(); renderTree();
      }
      const stillHere = fixed ? tabAdopt(fixed, name)
        : pageHere() && (current === name || createdHere(creating, name));
      if (!stillHere) tabLanded('page', name, sent);
      if (stillHere) {
        current = name;
        drawnNames.delete(name);
        tabFollow();         // a new page's tab is named now (21-tabs.js)
        curKind = kind;
        if (creating) curRev = null;
        pname.readOnly = true;
        if (src.value === sent) dirty = false;
        else if (!savePending) savePending = true;
        history.replaceState(null, '', '/apps/lattice/app?name=' + encodeURIComponent(name));
        cerr.textContent = queued === 'job' ? 'saves after the folder job' : 'saved offline';
        cerr.className = 'ok';
      }
      flushPending();
      return;
    }
    let mine = null;
    if (r && r.status === 409) {
      const why = await errText(r);
      if (!creating && /^: stale/.test(why)) {
        await settleStale(name, kind, sent, base,
          () => !fixed && pageHere() && current === name);
        flushPending();
        return;
      }
      if (creating && drawn && drawn < 5 && !/ moved to /.test(why)) {
        const next = drawName();
        drawnNames.add(next);
        if (fixed && reshow(fixed.tab, name, next))
          return save(kindOverride, { ...fixed, name: next, drawn: drawn + 1 });
        if (!fixed && createdHere(creating, name)) {
          setOpen(null, { shown: next });
          return save(kindOverride, undefined, drawn + 1, auto);
        }
      }
      if (creating && !fixed && !drawn && triedCreates.has(name) && !/ moved to /.test(why)) {
        try {
          const sr = await tfetch(api + '/page-source?name=' + encodeURIComponent(name), {}, 20000);
          const d = sr && sr.ok ? await sr.json() : null;
          if (d && triedCreates.get(name).has(d.body)) mine = d;
        } catch {}
      }
      if (!mine) {
        st(/ moved to /.test(why) ? 'not saved' + why : 'that page already exists', false);
        return failed();
      }
      sent = mine.body;
    }
    if (!mine && !r.ok) { st('save failed' + await errText(r), false); return failed(); }
    let vr = mine && { rev: mine.rev };
    if (!mine) try { vr = await r.json(); } catch {}
    if (creating) { addTreeNode(name, kind, false); applyDnames(rnc); snapTree(); renderTree(); triedCreates.delete(name); }
    patchLocal(name, kind, sent, vr && vr.rev);
    await dropQueued(name, sentSeq);
    const stillHere = fixed ? tabAdopt(fixed, name)
      : pageHere() && (current === name || createdHere(creating, name));
    if (!stillHere) tabLanded('page', name, sent, vr && vr.rev);
    if (stillHere) {
      current = name;
      drawnNames.delete(name);
      tabFollow();           // a new page's tab is named now (21-tabs.js)
      curKind = kind;
      pname.readOnly = true;
      if (src.value === sent) dirty = false;
      else if (!savePending) savePending = true;   // flushPending below saves it
      if (vr && isRev(vr.rev)) curRev = vr.rev;
      else if (creating) curRev = null;
      if (linkCf.delete(name)) paintLinkCf(name);   // a retried link save landed
      if (vr && vr.conflicted) {
        st('saved — replaced an edit from elsewhere; it is kept at ' + vr.kept, false);
      } else if (dname) st('saved as ' + name + ' (shown as ' + dname + ')');
      else st(CONTENT() ? 'saved' : 'compiling\u2026');
      history.replaceState(null, '', '/apps/lattice/app?name=' + encodeURIComponent(name));
      if (CONTENT()) { cerr.textContent = 'saved'; cerr.className = 'ok'; }
      else { setTimeout(checkErrors, 800); setTimeout(checkErrors, 2200); }
    }
    flushPending();
    if (offCount) replayQueue(true);     // back online: drain the backlog
  }

  const pageRevs = new Map();
  const ownSent = new Map();
  const noteSent = (name, text) => {
    const l = (ownSent.get(name) || []).filter((x) => x !== text);
    l.push(text || '\n');
    ownSent.set(name, l.slice(-4));
  };
  const wasSent = (name, text) => (ownSent.get(name) || []).includes(text);
  const knowRev = (name, rev) => {
    if (isRev(rev) && !(pageRevs.get(name) >= rev)) pageRevs.set(name, rev);
  };
  const baseFor = (name, rev) => {
    const k = pageRevs.get(name);
    if (!isRev(rev)) return isRev(k) ? k : null;
    return isRev(k) ? Math.max(rev, k) : rev;
  };
  const casQ = (name, rev) => {
    if (linkOf(name)) return '';
    const b = baseFor(name, rev);
    if (isRev(b)) return '&by=' + winId + '&base=' + b + '&cas=1';
    const soft = isRev(qClaim.get(name)) ? qClaim.get(name) : paintRev.get(name);
    return '&by=' + winId + (isRev(soft) ? '&base=' + soft : '');
  };
  const takeRev = async (name, w) => {
    if (!w || !w.r || !w.r.ok) return;
    try { const j = await w.r.clone().json(); knowRev(name, j && j.rev); } catch {}
  };
  const casHold = new Map();
  const casBar = document.createElement('div');
  casBar.id = 'casbar';
  casBar.className = 'lnkcf';
  casBar.hidden = true;
  casBar.setAttribute('role', 'alert');
  casBar.innerHTML = '<span>This page changed elsewhere. Your text here is not saved on it.</span> '
    + '<button type="button" id="castheirs">Show theirs</button> '
    + '<button type="button" id="casmine">Save mine over theirs</button>';
  function paintCas() {
    const d = $('docarea');
    if (d && !casBar.isConnected) d.before(casBar);
    casBar.hidden = !(current && mode !== 'know' && casHold.has(current));
  }
  casBar.querySelector('#castheirs').onclick = async () => {
    const name = current;
    if (editorText() !== cfKept.get(name) && editorText() !== (shipText.get(name) || '\n')
        && !(await askConfirm('some of your text is in no copy. show theirs and drop it?', 'drop it'))) return;
    cfKept.delete(name);
    casHold.delete(name);
    dirty = false;
    paintCas();
    await openPage(name);
  };
  casBar.querySelector('#casmine').onclick = () => {
    const name = current;
    if (!casHold.has(name)) return;
    curRev = casHold.get(name);
    casHold.delete(name);
    paintCas();
    save();
  };
  const shipText = new Map();
  const freshPending = new Map();
  const paintRev = new Map();
  const freshReconciling = new Map();
  function flushFresh(name = current, flushed = false) {
    if (!name || current !== name || mode === 'know' || grubPath) return Promise.resolve();
    if (freshReconciling.has(name)) return freshReconciling.get(name);
    const fp = freshPending.get(name);
    if (!fp || !fp.d) return Promise.resolve();
    if (wrLive() && wr.editing && wr.editing()) return Promise.resolve();
    if (!flushed && dirty && src.value === fp.body) return Promise.resolve();
    const p = reconcileFresh(name, fp.body, fp.d, flushed).finally(() => {
      if (freshReconciling.get(name) === p) freshReconciling.delete(name);
    });
    freshReconciling.set(name, p);
    return p;
  }
  async function reconcileFresh(name, painted, d, flushed = false) {
    freshPending.delete(name);
    if (await offGet(name)) return;
    if (!d || typeof d.body !== 'string' || typeof painted !== 'string') return;
    if (current !== name || mode === 'know' || grubPath) return;
    if (wrLive() && wr.editing && wr.editing()) {
      if (d.body === (painted || '\n')) {
        curRev = isRev(d.rev) ? d.rev : null;
        shipText.set(name, d.body);
      } else {
        freshPending.set(name, { body: painted, at: Date.now(), d });
      }
      return;
    }
    if (!flushed && dirty && src.value === painted && d.body !== (painted || '\n')) {
      freshPending.set(name, { body: painted, at: Date.now(), d });
      return;
    }
    curRev = isRev(d.rev) ? d.rev : null;
    shipText.set(name, d.body);
    if (d.body === (painted || '\n')) return;   // an empty paint is the ship's one newline
    ownSent.delete(name);
    if (src.value === painted) {
      if (!dirty || flushed) { dirty = false; src.value = d.body; render(); refreshPreview(); }
      return;
    }
    const mb = merge3(painted, src.value, d.body, looseKind(curKind || pkind.value));
    if (typeof mb === 'string') {
      src.value = mb;
      dirty = true;
      render();
      st('merged with a change made elsewhere');
      return;
    }
    const kind = curKind || pkind.value, mine = src.value;
    casHold.set(name, isRev(d.rev) ? d.rev : null);
    paintCas();
    keepAside({ name, kind, body: mine }, keptName('mine', name)).then((alt) => {
      if (alt) { addTreeNode(alt, kind, false); snapTree(); renderTree(); renderConfBadge(); cfKept.set(name, mine); }
      st(name + ' changed elsewhere, so your text was not saved over it. '
        + (alt ? 'A copy is kept at ' + alt : 'Copy your text somewhere safe'), false);
    });
  }
  const FRAIL = new Set(['fodt', 'fods', 'geojson']);
  const looseKind = (kind) => !FRAIL.has(kind);
  function spanMerge(b, o, t, loose) {
    if (o === b || t === o) return t;
    if (t === b) return o;
    const span = (x) => {
      const n = Math.min(b.length, x.length);
      let p = 0, q = 0;
      while (p < n && b[p] === x[p]) p++;
      while (q < n - p && b[b.length - 1 - q] === x[x.length - 1 - q]) q++;
      return { p, e: b.length - q, txt: x.slice(p, x.length - q) };
    };
    const [a, c] = [span(o), span(t)];
    const join = (x, y) => b.slice(0, x.p) + x.txt + b.slice(x.e, y.p) + y.txt + b.slice(y.e);
    if (a.e < c.p) return join(a, c);
    if (c.e < a.p) return join(c, a);
    if (!loose) return null;
    if (a.p === a.e && c.p === c.e && a.p === c.p) {
      if (a.txt.startsWith(c.txt)) return o;
      if (c.txt.startsWith(a.txt)) return t;
      if (a.p && b[a.p - 1] !== '\n') return null;
      return b.slice(0, a.p) + c.txt + (c.txt.endsWith('\n') ? '' : '\n') + a.txt + b.slice(a.p);
    }
    if (a.e === c.p && a.p < c.p) return join(a, c);
    if (c.e === a.p && c.p < a.p) return join(c, a);
    if (a.p === a.e && a.p === c.p) return join(a, c);
    if (c.p === c.e && c.p === a.p) return join(c, a);
    return null;
  }
  const MERGE_CELLS = 4e6;
  function lineHunks(b, x) {
    let p = 0, q = 0;
    const n = Math.min(b.length, x.length);
    while (p < n && b[p] === x[p]) p++;
    while (q < n - p && b[b.length - 1 - q] === x[x.length - 1 - q]) q++;
    const B = b.slice(p, b.length - q), X = x.slice(p, x.length - q);
    if (!B.length || !X.length) return (B.length || X.length) ? [[p, p + B.length, X]] : [];
    if (B.length * X.length > MERGE_CELLS) return null;
    const w = X.length + 1, lcs = new Uint32Array((B.length + 1) * w);
    for (let i = B.length - 1; i >= 0; i--) {
      for (let j = X.length - 1; j >= 0; j--) {
        lcs[i * w + j] = B[i] === X[j] ? lcs[(i + 1) * w + j + 1] + 1
          : Math.max(lcs[(i + 1) * w + j], lcs[i * w + j + 1]);
      }
    }
    const out = [];
    let i = 0, j = 0, hi = -1, hj = -1;
    const shut = () => { if (hi >= 0) { out.push([p + hi, p + i, X.slice(hj, j)]); hi = -1; } };
    while (i < B.length || j < X.length) {
      if (i < B.length && j < X.length && B[i] === X[j]) { shut(); i++; j++; continue; }
      if (hi < 0) { hi = i; hj = j; }
      if (j < X.length && (i === B.length || lcs[i * w + j + 1] >= lcs[(i + 1) * w + j])) j++; else i++;
    }
    shut();
    return out;
  }
  function merge3(b, o, t, loose = false) {
    if (o === b || t === o) return t;
    if (t === b) return o;
    if (!loose) return spanMerge(b, o, t, false);
    const lines = (x) => x.match(/[^\n]*\n|[^\n]+$/g) || [];
    const [B, O, T] = [lines(b), lines(o), lines(t)];
    const [ho, ht] = [lineHunks(B, O), lineHunks(B, T)];
    if (!ho || !ht) return spanMerge(b, o, t, true);
    let out = '', at = 0, i = 0, j = 0;
    while (i < ho.length || j < ht.length) {
      const first = j >= ht.length || (i < ho.length && ho[i][0] <= ht[j][0]) ? ho[i] : ht[j];
      let from = first[0], to = first[1];
      const mine = [], theirs = [];
      for (let grew = true; grew;) {
        grew = false;
        while (i < ho.length && ho[i][0] <= to) { mine.push(ho[i]); to = Math.max(to, ho[i][1]); i++; grew = true; }
        while (j < ht.length && ht[j][0] <= to) { theirs.push(ht[j]); to = Math.max(to, ht[j][1]); j++; grew = true; }
      }
      const put = (hs) => {
        let s = '', k = from;
        for (const h of hs) { s += B.slice(k, h[0]).join('') + h[2].join(''); k = h[1]; }
        return s + B.slice(k, to).join('');
      };
      const part = spanMerge(B.slice(from, to).join(''), put(mine), put(theirs), true);
      if (typeof part !== 'string') return null;
      out += B.slice(at, from).join('') + part;
      at = to;
    }
    return out + B.slice(at).join('');
  }
  async function mergeOpen(name, d) {
    if (!d || typeof d.body !== 'string' || !isRev(d.rev) || d.link) return;
    while (saving) await new Promise((r) => setTimeout(r, 50));
    if (!dirty || current !== name || mode === 'know' || grubPath || curFolder || viewingRev !== null) return;
    if (wrLive() || document.hidden) return;
    if (casHold.has(name) || linkOf(name) || freshPending.has(name) || deletedHere) return;
    const kind = curKind || pkind.value;
    if (d.kind && d.kind !== kind) return;
    const at = baseFor(name, curRev), bt = shipText.get(name);
    if (!isRev(at) || d.rev <= at || typeof bt !== 'string') return;
    if (d.body === bt) { curRev = d.rev; return; }
    const mine = src.value;
    const mb = d.body === mine ? mine : merge3(bt, mine, d.body, looseKind(kind));
    if (typeof mb !== 'string') return;
    curRev = d.rev;
    shipText.set(name, d.body);
    ownSent.delete(name);
    pageCache.delete(name);
    if (mb !== mine) { srcSwap(mb); render(); }
    st('merged with a change made elsewhere');
  }
  async function settleStale(name, kind, sent, base, here) {
    while (saving) await new Promise((r) => setTimeout(r, 50));
    saving = true;
    try { await settleRun(name, kind, sent, base, here); } finally { saving = false; }
  }
  const srcSwap = (text) => {
    const old = src.value, a = src.selectionStart, b = src.selectionEnd, d = text.length - old.length;
    let p = 0;
    while (p < old.length && p < text.length && old[p] === text[p]) p++;
    src.value = text;
    src.setSelectionRange(a > p ? Math.max(p, a + d) : a, b > p ? Math.max(p, b + d) : b);
  };
  const SETTLE_MS = 30000;
  const editorText = () => { writerSync(); return src.value; };
  const cfKept = new Map();
  async function settleRun(name, kind, sent, base, here, until = Date.now() + SETTLE_MS, tries = 0) {
    const left = () => Math.max(1, until - Date.now());
    const gone = async () => {
      if (!(await enqueueSave(name, kind, sent, false, null, base))) return;
      if (here() && src.value === sent) dirty = false;
      else tabLanded('page', name, sent);
    };
    const nog = { ms: left() };
    const th = await bodyRead(name, nog);
    if (!th && nog.gone) return gone();
    const known = pageRevs.get(name);
    const moved = isRev(known) && isRev(base) && known > base;
    pageRevs.delete(name);
    let res = null;
    if (th && th.body === (sent || '\n')) { knowRev(name, th.rev); res = { rev: th.rev, body: sent, how: 'saved' }; }
    if (th && !res && isRev(base)) {
      let mb = null;
      let bt = moved ? null : shipText.get(name);
      if (th.body === ownStashed.get(name)) bt = th.body;
      if (wasSent(name, th.body)) bt = th.body;
      if (typeof bt !== 'string') {
        try {
          const r = await tfetch(api + '/page-source-at?name=' + encodeURIComponent(name) + '&rev=' + base, {}, left());
          if (shipGone(r)) return gone();
          if (r.ok) bt = (await r.json()).body;
        } catch { return gone(); }
      }
      if (typeof bt === 'string') mb = merge3(bt, sent, th.body, looseKind(kind));
      if (typeof mb === 'string') {
        let r = null, j = null;
        try {
          r = await tfetch(api + '/page-save?name=' + encodeURIComponent(name) + '&type=' + kind
            + casQ(name, th.rev), { method: 'POST', body: mb || '\n' }, left());
        } catch { return gone(); }
        if (shipGone(r)) return gone();
        if (r.ok) { try { j = await r.json(); } catch {} }
        if (r.status === 409 && tries < 3 && /^: stale/.test(await errText(r))) {
          return settleRun(name, kind, sent, base, here, until, tries + 1);
        }
        if (j && isRev(j.rev)) {
          knowRev(name, j.rev);
          if (bt !== th.body) ownSent.delete(name);
          res = { rev: j.rev, body: mb, how: bt === th.body ? 'saved' : 'saved, merged with a change made elsewhere' };
        }
      }
    }
    const hold = async (text, rev, keep) => {
      let alt = null;
      if (keep) {
        alt = await keepAside({ name, kind, body: text }, keptName('mine', name));
        if (alt) { addTreeNode(alt, kind, false); snapTree(); renderTree(); renderConfBadge(); cfKept.set(name, text); }
      }
      casHold.set(name, rev);
      st(name + ' changed elsewhere, so your text was not saved over it. '
        + (alt ? 'A copy is kept at ' + alt : 'Copy your text somewhere safe'), false);
      if (here()) { cerr.textContent = 'NOT saved'; cerr.className = 'err'; }
      paintCas();
    };
    if (!res) { await hold(here() ? editorText() : sent, th && isRev(th.rev) ? th.rev : null, !!th); return; }
    patchLocal(name, null, res.body, res.rev);
    const rebase = (text) => (text === sent ? res.body : res.body === sent ? text : merge3(sent, text, res.body, looseKind(kind)));
    const apart = [];
    for (const t of allTabs()) {
      if (t.kind !== 'page' || t.key !== name || !t.snap) continue;
      const nb = rebase(t.snap.body);
      if (typeof nb !== 'string') { apart.push(t.snap.body); continue; }
      Object.assign(t.snap, t.snap.body === sent ? { dirty: false } : {}, { body: nb, rev: res.rev });
    }
    if (here()) {
      const ok = writerSync();
      const was = src.value, nb = rebase(was);
      if (!ok || typeof nb !== 'string') apart.push(was);
      else {
        if (nb !== was) { srcSwap(nb); render(); refreshPreview(); }
        curRev = res.rev;
        if (was === sent) { dirty = false; cerr.textContent = 'saved'; cerr.className = 'ok'; }
        else if (dirty && autosaveOn()) { clearTimeout(autoTimer); autoTimer = setTimeout(autosave, 2000); }
      }
    }
    for (const text of apart) await hold(text, res.rev, true);
    if (!apart.length) st(res.how, res.how === 'saved');
  }

  let autoTimer = null;
  const autosaveOn = () => { try { return localStorage.latAutosave !== '0'; } catch { return true; } };
  const AUTO_RETRY = 5000;
  const UNREACHED_NOTE = 'not saved yet: the ship is unreachable. It saves when the ship answers';
  const flushHidden = (e) => {
    if (e.type === 'visibilitychange' && !document.hidden) { unstash(); return; }
    writerSync();
    if (!dirty) return;
    clearTimeout(autoTimer);
    autosave(true);
  };
  document.addEventListener('visibilitychange', flushHidden);
  window.addEventListener('pagehide', flushHidden);
  window.addEventListener('storage', (e) => {
    if (e.key !== 'latAutosave' || !autosaveOn() || !dirty) return;
    clearTimeout(autoTimer);
    autoTimer = setTimeout(autosave, 2000);
  });
  async function autosave(hiding) {
    if (grubPath) { if (dirty) st('unsaved, Ctrl+S to save'); return; }
    if (hiding !== true && wrLive() && wr.editing && wr.editing()) {
      if (dirty) { clearTimeout(autoTimer); autoTimer = setTimeout(autosave, 2000); }
      return;
    }
    const whole = writerSync();
    if (mode !== 'know' && !grubPath && current
        && (freshReconciling.has(current) || (whole && freshPending.get(current) && freshPending.get(current).d))) {
      await flushFresh(current, whole);
    }
    if (curFolder || !dirty || viewingRev !== null) return;
    if (!current && mode === 'know') return;
    if (moving) { clearTimeout(autoTimer); autoTimer = setTimeout(autosave, 1000); return; }
    if (!current) {
      if (deletedHere) { st(DELETED_NOTE, false); return; }
      if (!autosaveOn()) { st('unsaved, Ctrl+S to save'); return; }
      return save(undefined, undefined, 0, true);
    }
    const fp = mode !== 'know' && freshPending.get(current);
    if (fp && Date.now() - fp.at < 15000) {
      if (hiding === true && autosaveOn() && !linkOf(current) && !editLocked() && !casHold.has(current))
        stashSave(current, curKind || pkind.value, src.value, curRev);
      clearTimeout(autoTimer); autoTimer = setTimeout(autosave, 500);
      return;
    }
    if (fp) freshPending.delete(current);
    if (mode !== 'know' && linkCf.has(current) && linkOf(current)) {
      st('not saved: ' + linkOf(current).host + ' changed this page since you opened it', false);
      return;
    }
    if (!autosaveOn()) { st('unsaved, Ctrl+S to save'); return; }
    if (mode !== 'know' && (editLocked() || casHold.has(current))) return;
    if (tooBig(src.value)) { st(TOO_BIG, false); return; }
    if (saving) { if (!savePending) savePending = true; return; }
    const target = current;
    const sent = src.value;
    const know = mode === 'know';
    const tkind = curKind || pkind.value;
    const trev = curRev;
    const here = () => current === target && (mode === 'know') === know && !grubPath;
    const url = know
      ? api + '/know-save?key=' + encodeURIComponent(target)
      : api + '/page-save?name=' + encodeURIComponent(target) +
        '&type=' + tkind + linkBase(target) + casQ(target, trev);
    let w = { gone: true };
    const sentSeq = offSeq();
    const tbase = baseFor(target, trev);     // the rev this save claims
    if (!know) noteSent(target, sent);
    saving = true;     // at the send, as in save(): nothing awaits before it
    try {
      if (!(jobWait && !know && !linkOf(target)))
        w = await shipWrite(url, { method: 'POST', body: sent || '\n' }, { save: true });
      if (!know) await takeRev(target, w);
    } finally { saving = false; }
    const r = w.r;
    if (!know && await linkSaveFail(target, w)) { flushPending(); return; }
    const tk = know ? 'know' : 'page';
    if (w.gone) {
      if (!(await (know ? enqueueKnow(target, sent) : enqueueSave(target, tkind, sent, false, null, trev)))) {
        flushPending();
        return;
      }
      if (here() && src.value === sent) { if (whole) dirty = false; else st(wrWhy, false); }
      else tabLanded(tk, target, sent);
      flushPending();
      return;
    }
    if (!know && r.status === 409) {
      const why = await errText(r);
      if (/^: stale/.test(why)) await settleStale(target, tkind, sent, tbase, here);
      else st('autosave failed' + why, false);
      flushPending();
      return;
    }
    if (!r.ok) { st('autosave failed' + await errText(r), false); flushPending(); return; }
    let vr = null;
    if (!know) { try { vr = await r.json(); } catch {} }
    if (!know) { patchLocal(target, null, sent, vr && vr.rev); await dropQueued(target, sentSeq); }
    if (!here()) tabLanded(tk, target, sent, vr && vr.rev);
    if (here()) {
      if (src.value === sent && whole) dirty = false;   // typed during the request? stay dirty
      if (!know && vr && isRev(vr.rev)) curRev = vr.rev;
      if (vr && vr.conflicted)
        st('autosaved — replaced an edit from elsewhere; it is kept at ' + vr.kept, false);
      else if (whole) st('autosaved');
      else st(wrWhy, false);
      if (!know && !CONTENT()) setTimeout(checkErrors, 800);
    }
    flushPending();
    if (offCount) replayQueue(true);     // this autosave proves the ship is back too
  }

  async function saveParked(t) {
    const s = t.snap;
    if (!s || !s.dirty || !t.key || s.gone || !autosaveOn() || moving) return;
    if (t.kind !== 'page' && t.kind !== 'know') return;
    const know = t.kind === 'know';
    if (!know && linkCf.has(t.key) && linkOf(t.key)) return;
    parkedRun++;
    try { await parkedSave(t, s, know); } finally { parkedRun--; }
  }
  async function parkedSave(t, s, know) {
    await savesSettled(false);
    if (!know && linkCf.has(t.key) && linkOf(t.key)) return;
    if (t.snap !== s || !s.dirty || !allTabs().includes(t)) return;
    const name = t.key;
    const sent = s.body;
    const kind = s.kind || s.pkind;
    if (!know && (casHold.has(name) || tooBig(sent))) return;
    const url = know ? api + '/know-save?key=' + encodeURIComponent(name)
      : api + '/page-save?name=' + encodeURIComponent(name) + '&type=' + kind
        + (linkOf(name) && isRev(s.rev) ? '&base=' + s.rev : '') + casQ(name, s.rev);
    let w = { gone: true };
    const sentSeq = offSeq();
    const sbase = baseFor(name, s.rev);     // the rev this save claims
    saving = true;
    try {
      if (!(jobWait && !know && !linkOf(name)))
        w = await shipWrite(url, { method: 'POST', body: sent || '\n' }, { save: true });
      if (!know) await takeRev(name, w);
    } finally { saving = false; }
    const landed = (rev) => {
      tabLanded(t.kind, name, sent, rev);
      if (t === activeTab && current === name && (mode === 'know') === know && !grubPath) {
        if (src.value === sent) dirty = false;
        if (!know && isRev(rev)) curRev = rev;
      }
    };
    if (!know && await linkSaveFail(name, w)) { flushPending(); return; }
    if (w.gone) {
      if (await (know ? enqueueKnow(name, sent) : enqueueSave(name, kind, sent, false, null, s.rev)))
        landed(null);
      flushPending();
      return;
    }
    if (!know && w.r.status === 409) {
      const why = await errText(w.r);
      if (/^: stale/.test(why)) {
        await settleStale(name, kind, sent, sbase,
          () => t === activeTab && current === name && mode !== 'know' && !grubPath);
      } else st('autosave of ' + name + ' failed' + why, false);
      flushPending();
      return;
    }
    if (!w.r.ok) {
      st('autosave of ' + name + ' failed' + await errText(w.r), false);
      flushPending();
      return;
    }
    let vr = null;
    if (!know) {
      try { vr = await w.r.json(); } catch {}
      patchLocal(name, null, sent, vr && vr.rev);
      await dropQueued(name, sentSeq);
    }
    else knowGen++;
    landed(vr && vr.rev);
    st('autosaved ' + name);
    flushPending();
    if (offCount) replayQueue(true);
  }

  let saveTail = 0, parkedRun = 0;
  const tailed = (fn) => async (...a) => {
    saveTail++;
    try { return await fn(...a); } finally { saveTail--; }
  };
  autosave = tailed(autosave);
  save = tailed(save);
  saveKnow = tailed(saveKnow);
  saveGrub = tailed(saveGrub);
  async function savesSettled(parked = true) {
    const t0 = Date.now();
    while ((saving || saveTail || (parked && parkedRun)) && Date.now() - t0 < 35000)
      await new Promise((r) => setTimeout(r, 50));
  }

  const lcfBar = document.createElement('div');
  lcfBar.id = 'lnkcf';
  lcfBar.className = 'lnkcf';
  lcfBar.hidden = true;
  lcfBar.setAttribute('role', 'alert');
  lcfBar.innerHTML = '<span id="lnkcfmsg"></span>' +
    '<button type="button" id="lnkcfre">Reload theirs</button>' +
    '<button type="button" id="lnkcfkeep">Keep mine as a copy</button>';
  $('docarea').before(lcfBar);
  function paintLinkCf(name) {
    const bar = $('lnkcf');
    if (!bar) return;
    const lk = name && name === current && linkCf.has(name) ? linkOf(name) : null;
    bar.hidden = !lk;
    if (lk) $('lnkcfmsg').textContent = lk.host + ' changed this page since you opened it. ' +
      'Your text here is not saved.';
  }
  async function linkReload() {
    const name = current;
    if (!linkOf(name)) return;
    dirty = false;
    clearTimeout(autoTimer);
    linkCf.delete(name);
    paintLinkCf(name);
    await openPage(name);
  }
  async function linkKeepMine() {
    const name = current;
    const lk = linkOf(name);
    if (!lk) return;
    const body = src.value;
    const kind = curKind || pkind.value;
    for (let i = 1; i < 100; i++) {
      const copy = name + '-mine' + (i > 1 ? '-' + i : '');
      if (nodes.some((n) => n.path === copy)) continue;
      const r = await fetch(api + '/page-save?name=' + encodeURIComponent(copy) + '&type=' + kind +
        '&new=1', { method: 'POST', body: body || '\n' }).catch(() => null);
      if (r && r.status === 409) continue;
      if (!r || !r.ok) { st('copy failed' + await errText(r) + ', your text is still here', false); return; }
      if (current !== name) return;
      addTreeNode(copy, kind, false);
      snapTree();
      renderTree();
      await linkReload();
      st('your text is kept at ' + copy + '; ' + name + ' shows ' + lk.host + '\u2019s again');
      return;
    }
  }
  $('lnkcfre').onclick = linkReload;
  $('lnkcfkeep').onclick = linkKeepMine;

// ── src/36-editlock.js ────────────────────────────────────────────────────
  const lockCh = typeof BroadcastChannel === 'function' ? new BroadcastChannel('lat-edit') : null;
  let lockName = null;     // the page this window holds, or waits for
  let lockHeld = false;
  let lockFree = null;     // lets go of the held lock
  let lockWait = null;     // stops the wait for it
  let lockBusy = false;    // known to be held by another window
  const editLocked = () => !!navigator.locks && lockBusy && !!lockName && current === lockName
    && !lockHeld && mode !== 'know' && !grubPath;
  const LOCK_NOTE = 'This page is open for editing in another window, so it is read-only here.';
  const lockBar = document.createElement('div');
  lockBar.id = 'lockbar';
  lockBar.className = 'lnkcf';
  lockBar.hidden = true;
  lockBar.setAttribute('role', 'status');
  lockBar.innerHTML = '<span></span> <button type="button" id="locktake">Edit here instead</button>';
  lockBar.firstChild.textContent = LOCK_NOTE;
  function paintLock() {
    const d = $('docarea');
    if (d && !lockBar.isConnected) d.before(lockBar);
    const ro = editLocked();
    lockBar.hidden = !ro;
    if (ro) src.readOnly = true;
    else if (lockName && current === lockName && viewingRev === null) src.readOnly = linkRO(current);
    writerFollow();
  }
  function letGo() {
    if (lockWait) { lockWait.abort(); lockWait = null; }
    if (lockFree) { lockFree(); lockFree = null; }
    lockHeld = false;
    lockBusy = false;
  }
  function hold(name, late) {
    lockHeld = true;
    lockBusy = false;
    paintLock();
    if (late && current === name && mode !== 'know' && !grubPath) openPage(name);
    return new Promise((res) => { lockFree = res; });
  }
  function editLock(name) {
    if (!navigator.locks) return;
    if (name === lockName) return paintLock();
    letGo();
    lockName = name;
    paintLock();
    if (!name) return;
    const ac = new AbortController();
    lockWait = ac;
    navigator.locks.request('lat-edit:' + name, { ifAvailable: true }, (l) => {
      if (lockName !== name || ac.signal.aborted) return null;
      if (l) return hold(name);
      const grace = setTimeout(() => {
        if (lockName !== name || lockHeld || ac.signal.aborted) return;
        lockBusy = true;
        paintLock();
      }, 2000);
      navigator.locks.request('lat-edit:' + name, { signal: ac.signal }, () => {
        clearTimeout(grace);
        return lockName === name ? hold(name, lockBusy) : null;
      }).catch(() => clearTimeout(grace));
      return null;
    }).catch(() => {});
  }
  lockBar.querySelector('button').onclick = () => lockCh && lockName && lockCh.postMessage({ give: lockName });
  if (lockCh) lockCh.onmessage = async (e) => {
    const m = e.data || {};
    if (!m.give || !lockHeld || m.give !== lockName) return;
    const name = lockName;
    if (!(await flushNoAsk())) {
      if (dirty) st('could not hand over ' + name + ': save your changes first', false);
      return;
    }
    await savesSettled();
    if (lockName !== name || !lockHeld || dirty) return;
    letGo();
    lockName = null;
    editLock(name);
    st(name + ' is being edited in another window now, so it is read-only here', false);
  };
  window.addEventListener('pagehide', () => { if (lockName) letGo(); });
  window.addEventListener('pageshow', (e) => {
    if (!e.persisted || !lockName) return;
    const name = lockName;
    lockName = null;
    editLock(name);
  });

// ── src/40-grub.js ────────────────────────────────────────────────────────
  let grubPath = null;
  let grubShip = null;   // '~ship' when the grub lives on ANOTHER ship; null = local
  let grubLoading = false;
  let grubRev = null;
  let grubUnsure = null;
  let grubPrevKind = null;
  const exitGrub = () => {
    grubPath = null; grubShip = null; grubRev = null; grubUnsure = null; grubLoading = false;
    writerNewDoc();
    if (grubPrevKind !== null) { pkind.value = grubPrevKind; grubPrevKind = null; }
    if (typeof renderKnowDetails === 'function') renderKnowDetails();
  };
  async function openGrub(p, ship) {
    const my = openNext();
    enterGrub(p, ship);
    st('loading ' + p + '…');
    const url = grubShip
      ? api + '/browse-file?ship=' + encodeURIComponent(grubShip) + '&path=' + encodeURIComponent(p)
      : api + '/grub-source?path=' + encodeURIComponent(p);
    let r = null;
    try { r = await busyFetch(url, undefined, 'open'); } catch {}
    if (my !== openSeq) return;
    if (!r || !r.ok) {
      grubLoading = false;
      st('could not open ' + p + (r ? ' (' + r.status + ')' : ''), false);
      return false;
    }
    const d = await r.json();
    if (my !== openSeq) return;
    if (grubShip && d.moved && typeof d.moved === 'string') remapGrubLive(grubShip, p, d.moved);
    src.value = d.text || d.body || '';
    if (grubShip && typeof d.rev === 'number') grubRev = d.rev;
    src.readOnly = !d.editable;
    dirty = false;
    const blot = d.blot || d.mark || '';
    const mk = d.builder || extKind(String(blot).split('/').pop()) || 'hoon';
    if ([...pkind.options].some((o) => o.value === mk)) pkind.value = mk;
    pname.dispatchEvent(new Event('input'));
    curKind = mk;
    grubLoading = false;
    wrSrc.delete(wrKey());
    render();
    refreshPreview();
    if (typeof renderKnowDetails === 'function') renderKnowDetails();
    st(!d.editable ? (grubShip ? 'on ' + grubShip + ': read-only' : 'read-only — ' + blot + ' has no text form')
       : grubShip ? 'on ' + grubShip + ': saves need its permission'
       : 'grub ' + blot + ', no autosave here: Ctrl+S to save');
    return true;
  }
  function grubLabel(p, ship) {
    const pg = /\/page\/(.+)\/code$/.exec(p);
    const kn = knowOf(p);
    return ship ? ship + ': ' + (pg ? pg[1] : kn ? kn.key : p) : p;
  }
  function remapGrubLive(ship, oldPath, newPath) {
    if (!ship || !oldPath || !newPath || oldPath === newPath) return;
    tabsRemapGrub(ship, oldPath, newPath);
    if (grubShip === ship && grubPath) {
      const np = remapMovedPath(grubPath, oldPath, newPath);
      if (np) {
        grubPath = np;
        setOpen(null, { shown: grubLabel(np, ship), readOnly: true,
          url: '/apps/lattice/app?grub=' + encodeURIComponent(np) + '&ship=' + encodeURIComponent(ship) });
      }
    }
  }
  function enterGrub(p, ship) {
    grubPath = p;
    grubShip = ship || null;
    grubRev = null;
    grubUnsure = null;
    grubLoading = true;
    writerNewDoc();
    src.value = '';
    src.readOnly = true;
    dirty = false;
    if (grubPrevKind === null) grubPrevKind = pkind.value;
    curFolder = null;
    render();
    prevBlank();
    setOpen(null, { shown: grubLabel(p, grubShip), readOnly: true,
      url: '/apps/lattice/app?grub=' + encodeURIComponent(p) +
        (grubShip ? '&ship=' + encodeURIComponent(grubShip) : '') });
  }
  async function saveGrub() {
    if (!grubPath || src.readOnly) return;
    if (!writerSync()) return;
    if (saving) {
      const p = grubPath, s = grubShip;
      queueSave(() => { if (grubPath === p && grubShip === s) return saveGrub(); });
      return;
    }
    saving = true;
    st('saving…');
    const sent = src.value;
    const p = grubPath, s = grubShip;
    if (s && grubUnsure !== null) {
      const was = grubUnsure;
      grubUnsure = null;
      try {
        const g = await tfetch(api + '/browse-file?ship=' + encodeURIComponent(s) +
          '&path=' + encodeURIComponent(p), {}, 15000);
        const d = g && g.ok ? await g.json() : null;
        if (d && typeof d.rev === 'number' && grubPath === p && grubShip === s
          && (d.text || d.body || '') === was) grubRev = d.rev;
      } catch {}
    }
    let r = null;
    try {
      r = await tfetch(s
        ? api + '/remote-save?ship=' + encodeURIComponent(s) +
          '&path=' + encodeURIComponent(p) +
          (grubRev !== null ? '&base=' + grubRev : '')
        : api + '/grub-save?path=' + encodeURIComponent(p),
        { method: 'POST', body: sent }, s ? 45000 : 30000);
    } catch {}
    saving = false;
    let j = null;
    if (s && r) { try { j = await r.clone().json(); } catch {} }
    const out = j && j.outcome;
    const here = grubPath === p && grubShip === s;
    if (out && out !== 'landed') {
      const say = {
        unverified: 'sent — ' + s + ' took it but did not confirm; reload to check',
        conflict: 'not saved — ' + s + ' changed this page since you opened it; copy your text and reopen',
        unreachable: (/may still land/.test(j.error || '') ? 'may not have saved — ' : 'not saved — ')
          + (j.error || s + ' did not answer'),
        refused: 'not saved — ' + s + ' refused the write' + (j.error ? ': ' + j.error : ''),
      }[out] || 'save rejected: ' + (j.error || r.status);
      if (here) st(say, false);
      if (out === 'unverified' || /may still land/.test(j.error || '')) {
        if (here) grubUnsure = sent;
        else if (typeof tabGrubUnsure === 'function') tabGrubUnsure(p, s, sent);
      }
      flushPending();
      return;
    }
    if (!r || !r.ok) {
      if (shipGone(r)) {
        st(r ? 'ship unreachable — grub edits do not queue'
          : 'no answer — the save may still land; Ctrl+S to try again', false);
        flushPending();
        return;
      }
      st('save rejected' + await errText(r), false);
      flushPending();
      return;
    }
    if (here && j && typeof j.moved === 'string') remapGrubLive(s, p, j.moved);
    if (here && j && typeof j.rev === 'number') grubRev = j.rev;
    if (here && src.value === sent) dirty = false;
    if (!here) tabLanded('grub', (j && typeof j.moved === 'string') ? j.moved : p, sent, j && typeof j.rev === 'number' ? j.rev : null, s);
    if (here) st('saved');
    bustPages(String(p).replace(/\/[^/]*$/, ''));
    flushPending();
  }

// ── src/45-templates.js ───────────────────────────────────────────────────
  const saveFront = () => {
    if (!docFront()) return;
    if (grubPath) saveGrub();
    else if (mode === 'know') saveKnow();
    else save();
  };
  $('save').onclick = saveFront;
  let tmplBanner = null;
  let tmplPublishing = false;
  const tmplBar = document.createElement('div');
  tmplBar.id = 'tmplbar';
  tmplBar.className = 'lnkcf tmplbar';
  tmplBar.hidden = true;
  tmplBar.setAttribute('role', 'status');
  const tmplBtn = (label, fn, cls) => {
    const b = document.createElement('button');
    b.type = 'button';
    if (cls) b.className = cls;
    b.textContent = label;
    b.onclick = fn;
    return b;
  };
  async function publishTemplateFolder(folder) {
    if (tmplPublishing) return;
    if (treeShare(folder) !== 'clearweb' && !(await askPublish())) return;
    tmplPublishing = true;
    tmplPaint();
    stWork('publishing ' + folder + '\u2026');
    let r = null;
    try {
      r = await mutate(api + '/page-share-dir?name=' + encodeURIComponent(folder) + '&mode=clearweb');
      if (!r || !r.ok) { st('publish failed' + await errText(r), false); return; }
      await loadTree();
      const fn = nodes.find((n) => !n.page && n.path === folder);
      if (fn && fn.dshare !== 'clearweb') fn.dshare = 'clearweb';
      if (curFolder === folder) showShare('clearweb');
      st('published ' + displayPath(folder) + ' at /c/' + folder + '/');
    } finally {
      tmplPublishing = false;
      tmplPaint();
    }
  }
  function tmplPaint() {
    if (!tmplBanner) { tmplBar.hidden = true; return; }
    const { folder, tmpl } = tmplBanner;
    const exists = nodes.some((n) => n.path === folder || n.path.startsWith(folder + '/'));
    if (!exists) { tmplBanner = null; tmplBar.hidden = true; return; }
    const active = mode !== 'know' && !grubPath
      && (curFolder === folder || (current && (current === folder || current.startsWith(folder + '/'))));
    if (!active) { tmplBar.hidden = true; return; }
    const d = $('docarea');
    if (d && !tmplBar.isConnected) d.before(tmplBar);
    const pages = nodes.filter((n) => n.page && n.path.startsWith(folder + '/'));
    const leaves = pages.map((p) => p.dname || p.path.slice(folder.length + 1)).sort();
    const shown = displayPath(folder);
    const share = treeShare(folder);
    const hasIndex = nodes.some((n) => n.page && n.path === folder + '/index');
    const hasWelcome = nodes.some((n) => n.page && n.path === folder + '/welcome');
    const onIndex = curFolder === folder || current === folder + '/index';
    const reading = !!(activeTab && activeTab.read);
    tmplBar.textContent = '';
    const msg = document.createElement('span');
    if (share === 'clearweb') {
      msg.append('Published "', shown, '/" to the web at ');
      const a = document.createElement('a');
      a.href = cwUrl(folder + '/');
      a.target = '_blank';
      a.rel = 'noopener';
      a.textContent = '/c/' + folder + '/';
      msg.append(a, '.');
    } else if (share === 'shared') {
      msg.textContent = 'Shared "' + shown + '/" over Urbit. Choose clearweb in Folder sharing to also put it on the web.';
    } else {
      const list = leaves.length
        ? ' (' + pages.length + ' page' + (pages.length === 1 ? '' : 's') + ': '
          + leaves.slice(0, 5).join(', ') + (leaves.length > 5 ? ', \u2026' : '') + ')'
        : '';
      msg.textContent = 'Created ' + tmpl + ' folder "' + shown + '/"' + list
        + '. Preview the site below, edit pages in Files, or publish the whole folder when ready.';
    }
    tmplBar.append(msg);
    if (hasIndex && (!onIndex || !reading)) {
      tmplBar.append(tmplBtn('Preview site', async () => {
        if (current !== folder + '/index') await openIn('page', folder + '/index');
        setRead(true);
      }));
    }
    if (hasWelcome && current !== folder + '/welcome') {
      tmplBar.append(tmplBtn('Edit welcome', async () => {
        await openIn('page', folder + '/welcome');
        setRead(false);
      }));
    }
    if (share !== 'clearweb') {
      const pb = tmplBtn(tmplPublishing ? 'Publishing\u2026' : 'Publish to web',
        () => publishTemplateFolder(folder), 'primary');
      pb.disabled = tmplPublishing;
      tmplBar.append(pb);
    } else {
      tmplBar.append(tmplBtn('Copy web link', () => copyLink(cwUrl(folder + '/'))));
    }
    tmplBar.append(tmplBtn('Folder sharing', async () => {
      await pickFolder(folder, { preview: true });
      paneTab('r', 'page');
      paneOpen('r', true);
    }));
    const close = tmplBtn('\u00d7', () => { tmplBanner = null; tmplBar.hidden = true; });
    close.setAttribute('aria-label', 'Dismiss');
    close.title = 'Dismiss';
    tmplBar.append(close);
    tmplBar.hidden = false;
  }
  const tmplShow = (folder, tmpl) => { tmplBanner = { folder, tmpl }; tmplPaint(); };
  if (pname) pname.addEventListener('input', tmplPaint);

  async function newFromTemplate() {
    let names = [];
    try {
      const r = await busyFetch(api + '/template-list');
      if (r.ok) names = (await r.json()).templates || [];
    } catch {}
    if (!names.length) { st('no templates available', false); return; }
    const tmpl = await askChoice('start from which template?', names, 'next');
    if (!tmpl) return;
    const baseDir = folderCtx && folderCtx !== 'inbox' ? folderCtx : '';
    let seed = baseDir ? baseDir + '/' + tmpl : tmpl;
    let err = '';
    for (;;) {
      const typed = await askName(err + 'name for the new ' + tmpl, seed, 'create', true);
      if (!typed) return;
      const rn = realName(typed);
      if (!rn) { err = NO_NAME + ' '; seed = typed; continue; }
      const name = rn.name;
      stWork('creating ' + name + ' from ' + tmpl + '\u2026 (one save per page)');
      let r = null;
      try {
        r = await mutate(api + '/template-new?template=' + encodeURIComponent(tmpl) +
          '&name=' + encodeURIComponent(name) + dnameQ(rn));
      } catch {}
      if (r && (r.ok || r.offline)) {
        await loadTree();
        revealFolder(name);
        const has = (p) => nodes.some((n) => n.page && n.path === p);
        const isDir = !has(name) && nodes.some((n) => n.page && n.path.startsWith(name + '/'));
        if (has(name)) {
          await openIn('page', name);
          const nd = nodes.find((n) => n.page && n.path === name);
          if (nd && nd.kind === 'hoon') setRead(true);
        } else if (has(name + '/index')) {
          await openIn('page', name + '/index');
          setRead(true);
          tmplShow(name, tmpl);
        } else if (nodes.some((n) => !n.page && n.path === name)) {
          await pickFolder(name, { preview: true });
          if (isDir) tmplShow(name, tmpl);
        }
        st('created ' + (rn.dname || name) + ' from ' + tmpl);
        return;
      }
      const why = r && r.status === 409 ? 'a page or folder by that name exists'
        : 'template failed' + await errText(r);
      st(why, false);
      err = why + '. ';
      seed = typed;
    }
  }
  $('newtmpl').onclick = newFromTemplate;
  $('newfile').onclick = () => openNewMenu($('newfile'));
  $('newfolder').onclick = newFolder;
  window.addEventListener('keydown', (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key === 's') {
      e.preventDefault();
      saveFront();
    }
  });
  const proseFlavor = () => {
    if (mode === 'know') return 'md';
    return ['md', 'text', 'gmi'].includes(pkind.value) ? pkind.value : null;
  };
  const applyEdit = (r) => {
    src.setSelectionRange(r.from, r.to);
    let ok = false;
    try { ok = document.execCommand('insertText', false, r.text); } catch {}
    if (!ok) src.setRangeText(r.text, r.from, r.to, 'end');
    src.setSelectionRange(r.caret, r.caretEnd == null ? r.caret : r.caretEnd);
    edited();
  };
  const continueList = () => {
    if (src.readOnly) return false;
    const flavor = proseFlavor();
    if (!flavor) return false;
    const r = listEnter(src.value, src.selectionStart, src.selectionEnd, flavor);
    if (!r) return false;
    applyEdit(r);
    return true;
  };
  let plainBreak = false;
  src.addEventListener('beforeinput', (e) => {
    if (e.inputType !== 'insertLineBreak' && e.inputType !== 'insertParagraph') return;
    if (ac.open) return;
    if (plainBreak) { plainBreak = false; return; }
    if (continueList()) e.preventDefault();
  });
  src.addEventListener('keydown', (e) => {
    if (ac.open) {
      if (e.key === 'Tab' || e.key === 'Enter') { e.preventDefault(); acAccept(); return; }
      if (e.key === 'ArrowDown') {
        e.preventDefault(); ac.sel = (ac.sel + 1) % ac.items.length; acRender(); return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault(); ac.sel = (ac.sel - 1 + ac.items.length) % ac.items.length; acRender(); return;
      }
      if (e.key === 'Escape') { e.preventDefault(); acClose(); return; }
    }
    if (e.key === 'Enter') plainBreak = e.shiftKey || e.metaKey || e.ctrlKey || e.altKey;
    if (e.key === 'Enter' && !plainBreak && continueList()) {
      e.preventDefault();
      return;
    }
    if (e.key === 'Tab') {
      e.preventDefault();
      if (src.readOnly) return;   // readOnly blocks typing, not scripted edits
      const flavor = proseFlavor();
      if (flavor) {
        const r = listTab(src.value, src.selectionStart, src.selectionEnd,
          flavor, e.shiftKey ? -1 : 1);
        if (r) { applyEdit(r); return; }
      }
      if (e.shiftKey) return;
      applyEdit({ from: src.selectionStart, to: src.selectionEnd,
        text: '  ', caret: src.selectionStart + 2 });
    }
  });

  const ltab = (dir) => {
    if (src.readOnly) return;
    const flavor = proseFlavor();
    if (!flavor) return;
    const r = listTab(src.value, src.selectionStart, src.selectionEnd, flavor, dir);
    if (r) applyEdit(r);
  };
  const lbtns = document.createElement('div');
  lbtns.id = 'lbtns';
  for (const [id, glyph, title, dir] of [
    ['loutd', '\u21e4', 'list item out a level', -1],
    ['lind', '\u21e5', 'list item in a level', 1],
  ]) {
    const b = document.createElement('button');
    b.id = id; b.type = 'button'; b.textContent = glyph;
    b.title = title; b.setAttribute('aria-label', title);
    b.addEventListener('pointerdown', (e) => { e.preventDefault(); ltab(dir); });
    lbtns.appendChild(b);
  }
  $('ws').appendChild(lbtns);
  let lbTimer = null;
  const lbPaint = () => {
    clearTimeout(lbTimer);
    lbTimer = setTimeout(() => {
      const flavor = document.activeElement === src && !src.readOnly && proseFlavor();
      const on = !!flavor && !!(
        listTab(src.value, src.selectionStart, src.selectionEnd, flavor, 1) ||
        listTab(src.value, src.selectionStart, src.selectionEnd, flavor, -1));
      lbtns.classList.toggle('on', on);
    }, 120);
  };
  document.addEventListener('selectionchange', lbPaint);
  src.addEventListener('input', lbPaint);
  src.addEventListener('blur', lbPaint);

// ── src/55-autocomplete.js ────────────────────────────────────────────────
  const acEl = $('ac'), acMirror = $('acmirror');
  let ac = { open: false, start: -1, items: [], sel: 0 };

  const dirOf = (p) => (p.includes('/') ? p.slice(0, p.lastIndexOf('/')) : '');
  const segOf = (p) => p.slice(p.lastIndexOf('/') + 1);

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

  const acDay = (q) => {
    const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(q);
    if (!m) return null;
    const d = new Date(+m[1], m[2] - 1, +m[3]);
    return d.getFullYear() === +m[1] && d.getMonth() === m[2] - 1 && d.getDate() === +m[3]
      ? briefKey(d) : null;
  };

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
    const w = src.clientWidth, h = src.clientHeight;
    acEl.style.left = Math.max(4, Math.min(x, w - acEl.offsetWidth - 8)) + 'px';
    acEl.style.top = (y + acEl.offsetHeight > h ? Math.max(4, y - acEl.offsetHeight - 20) : y) + 'px';
  }

  function acScan() {
    if (src.readOnly || (mode !== 'know' && isRich(pkind.value))) return acClose();
    const upto = src.value.slice(0, src.selectionStart);
    const line = upto.slice(upto.lastIndexOf('\n') + 1);
    const i = line.lastIndexOf('[[');
    if (i < 0) return acClose();
    const q = line.slice(i + 2);
    if (q.includes(']') || q.includes('[') || q.includes('|')) return acClose();
    let items = acRank(q);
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
    const to = src.selectionStart +
      (src.value.slice(src.selectionStart).startsWith(']]') ? 2 : 0);
    const caret = ac.start + path.length + 2;
    applyEdit({ from: ac.start, to, text: path + ']]', caret });
    acClose();
  }

  src.addEventListener('input', acScan);
  src.addEventListener('click', acClose);
  src.addEventListener('blur', acClose);

// ── src/59-md.js ──────────────────────────────────────────────────────────
  const mdEsc = (t) => String(t)
    .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');

  const mdUnesc = (t) => String(t)
    .replace(/&quot;/g, '"').replace(/&gt;/g, '>')
    .replace(/&lt;/g, '<').replace(/&amp;/g, '&');

  const mdHref = (u) => {
    const s = mdUnesc(u).trim();
    if (/^\/\\/.test(s)) return '';
    return /^(https?:\/\/|urb:\/\/|mailto:|#|\/)/i.test(s) ? mdEsc(s) : '';
  };
  let mdOutside = false, mdBlocked = false;
  const OUTSIDE = 'latOutside';
  const outsideOn = (name) => {
    try { return !!name && JSON.parse(localStorage[OUTSIDE] || '[]').includes(name); } catch { return false; }
  };
  const outsideAllow = (name) => {
    try {
      const l = JSON.parse(localStorage[OUTSIDE] || '[]').filter((n) => n !== name);
      localStorage[OUTSIDE] = JSON.stringify([name, ...l].slice(0, 500));
    } catch {}
  };
  const remoteUrl = (u) => /^(https?:)?[\/\\]{2}/i.test(mdUnesc(u).trim());
  const sameOrigin = (u) => {
    if (!remoteUrl(u)) return true;
    const o = typeof location !== 'undefined' && location && location.origin;
    if (!o || o === 'null') return false;
    try { return new URL(mdUnesc(u).trim(), o).origin === o; } catch { return false; }
  };
  const routeUrl = (u) => {
    const s = mdUnesc(u), q = s.indexOf('?');
    return q >= 0 && s.slice(q + 1) !== 'data';
  };

  let mdGhosts = null;
  let mdKnow = null;
  let mdDname = null;

  const CD_RE = /&CD(\d+);/g;
  const SCAN = 2048, LSCAN = 4096;
  const ENT = '&(?:amp|lt|gt|quot);';
  const PAREN = '\\((?=(?:[^)\\]&]|' + ENT + '|&(?!(?:amp|lt|gt|quot);)|\\](?!\\())' + '{0,' + LSCAN + '}\\))((?:[^)\\s\\]]|\\](?!\\())+)(?:\\s[^)]*)?\\)';
  const IMG_RE = new RegExp('!\\[((?:[^\\]!]|!(?!\\[)){0,' + SCAN + '})\\]' + PAREN, 'g');
  const LINK_RE = new RegExp('\\[([^\\]\\[]{1,' + SCAN + '})\\]' + PAREN, 'g');
  const WIKI_RE = /\[\[((?:[^\]|[]|\[(?!\[))+)(?:\|((?:[^\][]|\[(?!\[))+))?\]\]/g;
  const NW = '[^\\w\\u0080-\\uffff]';
  const UBOLD_RE = new RegExp('(^|' + NW + ')__((?:[^_]|_(?!_))+)__(?=' + NW + '|$)', 'g');
  const UEM_RE = new RegExp('(^|' + NW + ')_([^_]+)_(?=' + NW + '|$)', 'g');
  const MD_AUDIO_EXT = new Set(['mp3', 'wav', 'ogg', 'oga', 'opus', 'flac', 'm4a', 'aac', 'weba']);
  const MD_VIDEO_EXT = new Set(['mp4', 'm4v', 'webm', 'ogv', 'mov']);
  const mdUrlExt = (u) => {
    let s = mdUnesc(u).trim();
    const h = s.indexOf('#'); if (h >= 0) s = s.slice(0, h);
    const q = s.indexOf('?'); if (q >= 0) s = s.slice(0, q);
    const sc = s.indexOf('://');
    if (sc >= 0) {
      const p = s.indexOf('/', sc + 3);
      if (p < 0) return '';
      s = s.slice(p + 1);
    }
    const leaf = s.slice(s.lastIndexOf('/') + 1);
    const d = leaf.lastIndexOf('.');
    return d > 0 && d < leaf.length - 1 ? leaf.slice(d + 1).toLowerCase() : '';
  };
  const mdMediaKind = (u) => {
    const lc = mdUnesc(u).trim().toLowerCase();
    if (lc.endsWith('#audio')) return 'audio';
    if (lc.endsWith('#video')) return 'video';
    const e = mdUrlExt(u);
    if (MD_AUDIO_EXT.has(e)) return 'audio';
    if (MD_VIDEO_EXT.has(e)) return 'video';
    return 'img';
  };
  const mdInline = (t) => {
    let s = mdEsc(t);
    const code = [];
    s = s.replace(/`([^`]+)`/g, (_, c) => {
      code.push(c);
      return '&CD' + (code.length - 1) + ';';
    });
    const tags = [];
    const tag = (html) => { tags.push(html); return '&TG' + (tags.length - 1) + ';'; };
    s = s.replace(IMG_RE, (m, alt, u) => {
      const mk = mdMediaKind(u);
      if (remoteUrl(u) && !mdOutside) {
        mdBlocked = true;
        const what = mk === 'audio' ? 'audio' : mk === 'video' ? 'video' : 'image';
        return tag('<span class="ximg">[' + what + ' from another site' + (alt ? ': ' + alt : '') + ']</span>');
      }
      const h = mdHref(u);
      if (h && sameOrigin(u) && routeUrl(u)) return tag('<a href="' + h + '">') + (alt || h) + '</a>';
      if (!h) return m;
      if (mk === 'audio') return tag('<audio controls preload="metadata" src="' + h + '"></audio>');
      if (mk === 'video') return tag('<video controls playsinline preload="metadata" src="' + h + '"></video>');
      return tag('<img alt="' + alt + '" src="' + h + '">');
    });
    s = s.replace(LINK_RE, (m, txt, u) => {
      const h = mdHref(u);
      return h ? tag('<a href="' + h + '">') + txt + '</a>' : m;
    });
    s = s.replace(WIKI_RE, (_, tgt, label) => {
      const t = mdUnesc(tgt).trim();
      const norm = t.replace(/^\/+/, '');
      const isMem = !!(norm && mdKnow && mdKnow(norm));
      const w = !isMem && typeof wikiTarget === 'function' ? wikiTarget(t) : null;
      const slug = w ? w.name : t;
      const ghost = !isMem && !!(mdGhosts && mdGhosts(slug));
      const q = ghost && w && (w.dname || w.dnames) && typeof dnameQ === 'function' ? dnameQ(w) : '';
      const url = isMem ? '/apps/lattice/app?view=know&key=' + encodeURIComponent(norm)
        : '/apps/lattice/app?name=' + encodeURIComponent(slug) + q;
      const dn = !isMem && !label && mdDname ? mdDname(slug) : '';
      const shown = label || (dn ? mdEsc(dn) : tgt.trim().replace(/\/+$/, '').split('/').pop() || tgt);
      return tag('<a href="' + mdHref(url) + '"'
        + (ghost ? ' class="ghost" title="' + mdEsc((w && w.dname ? t : slug) + ' does not exist yet') + '"' : '') + '>')
        + shown + '</a>';
    });
    s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
    s = s.replace(UBOLD_RE, '$1<strong>$2</strong>');
    s = s.replace(UEM_RE, '$1<em>$2</em>');
    s = s.replace(/\*([^*]+)\*/g, '<em>$1</em>');
    s = s.replace(/~~([^~]+)~~/g, '<del>$1</del>');
    if (s.includes('  \n')) s = s.split('\n').map((l, i, a) => {
      if (i === a.length - 1 || !l.endsWith('  ')) return l;
      let e = l.length;
      while (l[e - 1] === ' ') e--;
      return l.slice(0, e) + '<br>';
    }).join('\n');
    s = s.replace(/&TG(\d+);/g, (_, i) => tags[+i]);
    s = s.replace(CD_RE, (_, i) => '<code>' + code[+i] + '</code>');
    return s;
  };

  const QDEPTH = 32;
  const capQuote = (l) => {
    let n = 0, p = 0;
    for (;;) {
      let q = p;
      while (l[q] === ' ' || l[q] === '\t') q++;
      if (l[q] !== '>') break;
      p = q + 1; n++;
    }
    return n > QDEPTH ? '>'.repeat(QDEPTH) + l.slice(p) : l;
  };
  const tableSep = (l) => l.indexOf('|', 1) > 0 && /^[\s:|-]+$/.test(l);
  function mdToHtml(input, tasks, base = 0) {
    const lines = String(input == null ? '' : input).split('\n').map((l) => l.replace(/\r$/, ''));
    const out = [];
    let i = 0;
    const listStack = [];
    const closeLists = (toDepth) => {
      while (listStack.length > toDepth) out.push(listStack.pop() === 'ol' ? '</ol>' : '</ul>');
    };
    while (i < lines.length) {
      const ln = lines[i];

      const fence = ln.match(/^\s*(```|~~~)(.*)$/);
      if (fence) {
        closeLists(0);
        const close = fence[1];
        const body = [];
        i += 1;
        while (i < lines.length && !lines[i].trimStart().startsWith(close)) {
          body.push(lines[i]);
          i += 1;
        }
        i += 1;                                   // the closing fence
        out.push('<pre><code>' + mdEsc(body.join('\n')) + '</code></pre>');
        continue;
      }

      if (/^\s*(-{3,}|\*{3,}|_{3,})\s*$/.test(ln)) {
        closeLists(0); out.push('<hr>'); i += 1; continue;
      }

      const h = ln.match(/^(#{1,6})\s+(.*)$/);
      if (h) {
        closeLists(0);
        const n = h[1].length;
        out.push('<h' + n + '>' + mdInline(h[2]) + '</h' + n + '>');
        i += 1;
        continue;
      }

      if (/^\s*>\s?/.test(ln)) {
        closeLists(0);
        const q = [];
        while (i < lines.length && /^\s*>\s?/.test(lines[i])) {
          q.push(capQuote(lines[i]).replace(/^\s*>\s?/, ''));
          i += 1;
        }
        out.push('<blockquote>' + mdToHtml(q.join('\n'), tasks, base + i - q.length) + '</blockquote>');
        continue;
      }

      if (ln.includes('|') && i + 1 < lines.length && tableSep(lines[i + 1])) {
        closeLists(0);
        const cells = (r) => r.replace(/^\s*\|/, '').replace(/\|\s*$/, '').split('|').map((c) => c.trim());
        const head = cells(ln);
        i += 2;
        const rows = [];
        while (i < lines.length && lines[i].includes('|') && lines[i].trim()) {
          rows.push(cells(lines[i]));
          i += 1;
        }
        out.push('<table><thead><tr>'
          + head.map((c) => '<th>' + mdInline(c) + '</th>').join('')
          + '</tr></thead><tbody>'
          + rows.map((r) => '<tr>' + r.map((c) => '<td>' + mdInline(c) + '</td>').join('') + '</tr>').join('')
          + '</tbody></table>');
        continue;
      }

      const li = ln.match(/^(\s*)(?:([-*+])|(\d+)[.)])\s+(.*)$/);
      if (li) {
        const depth = Math.floor(li[1].replace(/\t/g, '    ').length / 2) + 1;
        const want = li[2] ? 'ul' : 'ol';
        while (listStack.length > depth) closeLists(listStack.length - 1);
        while (listStack.length < depth) {
          out.push(want === 'ol' ? '<ol>' : '<ul>');
          listStack.push(want);
        }
        let body = li[4];
        const task = body.match(/^\[([ xX])\]\s+(.*)$/);
        if (task) {
          body = '<input type="checkbox"' + (tasks ? ' data-line="' + (base + i) + '" data-h="' + lineHash(ln) + '"' : ' disabled')
            + (task[1] === ' ' ? '' : ' checked') + '> ' + mdInline(task[2]);
        } else body = mdInline(body);
        out.push('<li>' + body + '</li>');
        i += 1;
        continue;
      }

      if (!ln.trim()) { closeLists(0); i += 1; continue; }

      const para = [];
      while (i < lines.length && lines[i].trim()
             && !/^\s*(#{1,6}\s|>|```|~~~|-{3,}\s*$)/.test(lines[i])
             && !/^(\s*)(?:[-*+]|\d+[.)])\s+/.test(lines[i])) {
        para.push(lines[i]);
        i += 1;
      }
      if (para.length) {
        closeLists(0);
        out.push('<p>' + mdInline(para.join('\n')) + '</p>');
      } else i += 1;
    }
    closeLists(0);
    return out.join('\n');
  }

  function knowFront(input) {
    const raw = String(input == null ? '' : input);
    const lines = raw.split('\n');
    if (lines.length < 3 || lines[0].replace(/[ \t\r]+$/, '') !== '---')
      return { meta: [], rest: raw, lines: 0 };
    let close = -1;
    for (let i = 1; i < lines.length; i++) {
      if (lines[i].replace(/[ \t\r]+$/, '') === '---') {
        if (i === 1) continue;
        close = i;
        break;
      }
    }
    if (close < 0) return { meta: [], rest: raw, lines: 0 };
    const meta = [];
    for (let i = 1; i < close; i++) {
      const bare = lines[i].replace(/[ \t\r]+$/, '');
      const col = bare.indexOf(':');
      if (col < 0) continue;
      let k = bare.slice(0, col).trim();
      if (k.length >= 2 && ((k[0] === '"' && k[k.length - 1] === '"')
        || (k[0] === "'" && k[k.length - 1] === "'"))) k = k.slice(1, -1);
      k = k.toLowerCase();
      if (!k || /[ \t]/.test(k)) continue;
      meta.push([k, bare.slice(col + 1).trim()]);
    }
    if (!meta.length) return { meta: [], rest: raw, lines: 0 };
    return { meta, rest: lines.slice(close + 1).join('\n'), lines: close + 1 };
  }

  const lineHash = (ln) => {
    let t = String(ln).replace(/\r$/, '');
    while (/^\s*>\s?/.test(t)) t = t.replace(/^\s*>\s?/, '');
    let h = 0x811c9dc5;
    for (let k = 0; k < t.length; k++) h = Math.imul(h ^ t.charCodeAt(k), 16777619) >>> 0;
    return h.toString(36);
  };
  const lineAt = (text, n) => String(text).split('\n')[n];
  const TASK_RE = /^((?:[ \t]*>[ \t]?)*[ \t]*(?:[-*+]|\d+[.)])[ \t]+\[)([ xX])\](?=\s)/;
  const TASK_ANY = new RegExp(TASK_RE.source, 'm');
  const hasTask = (text) => typeof text === 'string' && TASK_ANY.test(text);
  function taskToggle(text, line, on) {
    let at = 0;
    for (let n = 0; n < line; n++) {
      at = text.indexOf('\n', at) + 1;
      if (!at) return null;
    }
    const end = text.indexOf('\n', at);
    const m = TASK_RE.exec(text.slice(at, end < 0 ? text.length : end));
    if (!m || (m[2] !== ' ') === !!on) return null;
    return { at: at + m[1].length, ch: on ? 'x' : ' ' };
  }

  const GMI_H = /^(#{1,3}) *(.*)$/;
  const gmiToHtml = (input) => {
    const out = [];
    let pre = null, list = false;
    for (const raw of String(input == null ? '' : input).split('\n')) {
      const ln = raw.replace(/\r$/, '');
      if (pre !== null) {
        if (ln.startsWith('```')) { out.push('<pre>' + mdEsc(pre.join('\n')) + '</pre>'); pre = null; }
        else pre.push(ln);
        continue;
      }
      if (list && !ln.startsWith('* ')) { list = false; out.push('</ul>'); }
      if (ln.startsWith('```')) { pre = []; continue; }
      const h = ln.match(GMI_H);
      if (h) { out.push('<h' + h[1].length + '>' + mdEsc(h[2]) + '</h' + h[1].length + '>'); continue; }
      if (ln.startsWith('* ')) {
        if (!list) { list = true; out.push('<ul>'); }
        out.push('<li>' + mdEsc(ln.slice(2).replace(/^ +/, '')) + '</li>');
        continue;
      }
      const lk = ln.startsWith('=>') && ln.slice(2).replace(/^[ \t]+/, '');
      if (lk) {
        const sp = lk.search(/[ \t]/);
        const raw = sp < 0 ? lk : lk.slice(0, sp);
        const desc = mdEsc((sp < 0 ? '' : lk.slice(sp).replace(/^[ \t]+/, '')) || raw);
        if (raw.startsWith('urb://'))
          out.push('<p><a href="/apps/lattice?url=' + mdEsc(encodeURIComponent(raw)) + '">' + desc + '</a></p>');
        else if (/^https?:\/\//.test(raw))
          out.push('<p><a href="' + mdEsc(raw) + '" target="_blank" rel="noopener noreferrer">' + desc + '</a></p>');
        else out.push('<p>' + desc + '</p>');
        continue;
      }
      if (ln.startsWith('> ')) { out.push('<blockquote>' + mdEsc(ln.slice(2)) + '</blockquote>'); continue; }
      if (!ln.trim()) continue;
      out.push('<p>' + mdEsc(ln) + '</p>');
    }
    if (list) out.push('</ul>');
    if (pre !== null) out.push('<pre>' + mdEsc(pre.join('\n')) + '</pre>');
    return out.join('\n');
  };

// ── src/60-preview.js ─────────────────────────────────────────────────────
  let fitCur = null, fitH = 0, fitOff = false;
  customElements.define('lat-preview', class extends HTMLElement {
    connectedCallback() {
      if (this.built) return;
      this.built = true;
      this.innerHTML = '<div class="prevwrap"></div>';
      prev = document.createElement('iframe');
      prev.className = 'prev';
      prev.id = 'prev';
      prev.title = 'live preview';
      prev.setAttribute('sandbox', 'allow-scripts allow-top-navigation-by-user-activation');
      const wrap = this.querySelector('.prevwrap');
      setTimeout(() => { if (!prev.parentNode) { wrap.append(prev); prevBusy(); } }, 0);
      window.addEventListener('message', (e) => {
        if (e.source !== prev.contentWindow) return;
        const m = e.data;
        if (!m || typeof m.latPrev !== 'number' || !(m.latPrev > 0)) return;
        if (m.seq !== fitCur) { fitCur = m.seq; fitH = 0; fitOff = false; }
        if (fitOff) return;
        if (!fitH) { fitH = m.latPrev; prev.style.minHeight = fitH + 'px'; scrollRelease(); return; }
        if (m.latPrev > fitH + 2) { fitOff = true; prev.style.minHeight = ''; }
      });
      prevBlank();
    }
  });
  const kindNow = () => (mode === 'know' ? 'md' : pkind.value);
  const CONTENT = () => ['md', 'gmi', 'html', 'text', 'tex', 'scad'].includes(kindNow())
    || !!richLib(kindNow());

  const localHtml = (kind, body, tasks) => {
    if (kind === 'md') return mdToHtml(body, tasks);
    if (kind === 'gmi') return gmiToHtml(body);
    if (kind === 'text') return '<pre>' + mdEsc(body) + '</pre>';
    if (kind === 'scad') return '<pre><code class="language-openscad">' + mdEsc(body) + '</code></pre>';
    if (kind === 'tex') return texPreviewHtml(body);
    return body;   // html: the document is already its own rendering
  };
  const previewScrollbars = () => '<style>html:root{color-scheme:'
    + (document.documentElement.style.colorScheme || 'light dark') + '}html::-webkit-scrollbar{display:none}</style>';
  let fitSeq = 0;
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
  const withPreviewScrollbars = (html, ours) => {
    const head = /<head\b[^>]*>/i.exec(html);
    const fit = previewFit() + (ours && themeRoot() ? '<style>' + themeRoot() + '</style>' : '');
    if (head) return html.slice(0, head.index + head[0].length) + fit + html.slice(head.index + head[0].length);
    const root = /<html\b[^>]*>/i.exec(html);
    if (root) return html.slice(0, root.index + root[0].length) + fit + html.slice(root.index + root[0].length);
    return fit + html;
  };
  const previewHidden = () => ws.classList.contains('ve');
  const paintLocal = () => {
    if (!CONTENT() || document.hidden) return;
    if (previewHidden()) return;
    if (scadOn()) return;
    try {
      if (pkind.value === 'html') { prevDoc(withPreviewScrollbars(src.value)); return; }
      if (isRich(kindNow())) {
        const activeCell = wrLive() && wr.editing && wr.editing();
        if (!activeCell) writerSync();
        const body = activeCell && wr.text ? wr.text() : src.value;
        prevDoc(withPreviewScrollbars(richLib(kindNow()).show(body)));
        return;
      }
      const tasks = taskLive();
      const body = localBody(tasks);
      prevDoc(localShell(previewFit()) + body + (tasks ? TASK_JS : ''));
      prevShown = body;
      outShow(mdBlocked);
    } catch {}
  };
  const isKnowView = () => {
    if (mode === 'know' && !knowFolder) return true;
    const k = grubPath && typeof knowOf === 'function' ? knowOf(grubPath) : null;
    return !!(k && !k.dir);
  };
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
  const shipPaint = (d) => {
    let h = d.html;
    if (d.kind === 'md') { try { h = markGhosts(h); } catch {} }
    prev.removeAttribute('src');
    prevDoc(withPreviewScrollbars(h, true));
    if (d.kind === 'md') { shipDoc = d.html; prevShown = h; }
  };
  const taskLive = () => kindNow() === 'md' && !src.readOnly && viewingRev === null && !curFolder;
  const TASK_JS = '<script>addEventListener("click",function(e){var t=e.target;'
    + 'if(t&&t.matches&&t.matches("input[data-line]"))parent.postMessage({latTask:+t.dataset.line,on:t.checked,h:t.dataset.h},"*")})</script>';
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
  const localShell = (fit) => '<!doctype html><meta charset="utf-8"><base target="_top">'
        + '<style>:root{color-scheme:light dark}'
        + 'body{margin:0;padding:14px;font:15px/1.6 var(--font,system-ui,sans-serif);background:var(--bg,#fafafa);color:var(--text)}'
        + '@media(prefers-color-scheme:dark){body{background:var(--bg,#1a1a1a)}}' + themeRoot()
        + 'pre::-webkit-scrollbar{width:10px;height:10px}'
        + 'pre::-webkit-scrollbar-thumb{background:#8886;border-radius:5px;border:2px solid transparent;background-clip:padding-box}'
        + 'img{max-width:100%}audio{width:100%;max-width:100%}video{max-width:100%;height:auto;border-radius:6px}pre{overflow-x:auto}'
        + 'table{border-collapse:collapse}td,th{border:1px solid #8886;padding:.3em .5em}'
        + GHOST_CSS
        + '</style>' + fit;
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

  const prevNone = () => {
    prev.removeAttribute('src');
    prev.style.minHeight = '';
    prevDoc(localShell('') + '<p style="opacity:.6;text-align:center;margin-top:3em">'
      + 'No preview for this file</p>');
  };
  window.addEventListener('lattheme', () => {
    if (CONTENT() && (current || src.value)) paintLocal();
    else if (grubPath && !CONTENT()) prevNone();
    else if (!current) prevBlank();
  });
  async function refreshPreview() {
    outShow(false);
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
      prevUrl(api + '/f/' + current + '?preview=1&t=' + Date.now());
    }
  }
  function showPreview() {
    const n = prev.cloneNode(false);
    n.removeAttribute('srcdoc'); n.removeAttribute('src'); n.style.minHeight = '';
    prev.replaceWith(n); prev = n; fitCur = null;
    if (CONTENT() || current || curFolder || grubPath) refreshPreview(); else prevBlank();
  }
  let localTimer = null;
  src.addEventListener('input', () => {
    if (!CONTENT()) return;
    clearTimeout(localTimer);
    localTimer = setTimeout(paintLocal, 60);
  });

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
      if (!CONTENT()) st('compiled ok');
      refreshPreview();
    }
  }

// ── src/65-ctl.js ─────────────────────────────────────────────────────────
  let cerr;
  customElements.define('lat-ctl', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<aside class="ctl">
  <h3>status</h3>
  <div id="cerr" class="ok">&nbsp;</div>
  <lat-knowtags></lat-knowtags>
  <!-- a link to another ship's page (paintLink, below) -->
  <div id="lnkrow" hidden>
    <h3>linked</h3>
    <div id="lnkfrom"></div>
    <div id="lnkmode" class="muted"></div>
    <div id="lnkbad" class="lbad" hidden></div>
    <div id="lnkat" class="muted" hidden></div>
  </div>
  <div id="cmtrow" hidden>
    <h3>comments</h3>
    <!-- the box alone toggles, as with mark sensitive (66-share.js) -->
    <div class="chk"><input type="checkbox" id="cmton" data-action="cmton" aria-label="Comments on this page">
    <span class="muted">Comments on this page</span></div>
    <!-- comets (anonymous ships): open, held for review, or off. Planets
         and moons go by the box above alone. -->
    <div id="cometrow" class="chk" hidden><span class="muted">Anonymous (comet) comments</span>
    <select id="cometmode" aria-label="Anonymous (comet) comments">
      <option value="open">open</option><option value="held">held for review</option>
      <option value="off">off</option></select></div>
    <div id="cometq" hidden></div>
  </div>
  <lat-share></lat-share>
  <!-- move and delete are reached from the tab header's path and the page
       menu (23-tabhead.js), which click these. They stay, out of sight. -->
  <div hidden><button id="mv">rename</button><button id="del">delete page</button></div>
</aside>`;
      cerr = $('cerr');
    }
  });

  function paintLink() {
    const row = $('lnkrow');
    if (!row) return;
    const t = activeTab;
    const name = t ? (t.kind === 'page' ? t.key : null)
      : (!grubPath && mode !== 'know' && curFolder === null ? current : null);
    const lk = linkOf(name);
    row.hidden = !lk;
    paintLinkCf(current);
    const sh = document.querySelector('lat-share');
    if (sh) sh.hidden = !!lk;
    if (lk) $('cmtrow').hidden = true;      // rpPaint shows it for a page
    if (!lk) return;
    if (name === current && linkRO(name)) src.readOnly = true;
    $('lnkfrom').textContent = 'Linked from ' + linkFrom(lk);
    $('lnkmode').textContent = lk.mode === 'read' ? 'read only'
      : lk.mode === 'edit' ? 'can edit' : lk.mode;
    const bad = linkBadge(lk);
    $('lnkbad').hidden = !bad;
    $('lnkbad').textContent = bad ? bad.copy : '';
    $('lnkat').hidden = !bad || !bad.since;
    $('lnkat').textContent = bad ? bad.since : '';
  }

  let cmtOn = null;
  let cmtFor = null;
  function cmtShow(name, on) {
    const cb = $('cmton');
    cmtFor = name;
    cmtOn = typeof on === 'boolean' ? on : null;
    cb.checked = cmtOn === true;
    cb.disabled = !name || cmtOn === null;
    cometLoad(name);
    rpSoon();            // the Comments tab's post box goes by it too
  }

  let cometFor = null;
  async function cometLoad(name, fg) {
    const row = $('cometrow'), q = $('cometq');
    cometFor = cmtOn === true ? name : null;
    if (!cometFor) { row.hidden = q.hidden = true; return; }
    let d = null;
    try {
      const u = api + '/page-comets?name=' + encodeURIComponent(name);
      const r = await (fg ? busyFetch(u) : bgFetch(u));
      if (r.ok) d = await r.json();
    } catch {}
    if (cometFor !== name) return;
    if (!d) { row.hidden = q.hidden = true; return; }
    row.hidden = false;
    $('cometmode').value = d.mode || 'open';
    cometPaint(name, d.pending || []);
  }
  function cometPaint(name, items) {
    const q = $('cometq');
    q.textContent = '';
    q.hidden = !items.length;
    if (!items.length) return;
    const h = document.createElement('div');
    h.className = 'aclnote';
    h.textContent = items.length + ' held for review';
    q.appendChild(h);
    for (const c of items) {
      const card = document.createElement('div');
      card.className = 'aclcard';
      const who = document.createElement('b');
      who.textContent = c.author;
      const when = document.createElement('div');
      when.className = 'aclnote';
      when.textContent = new Date(c.when).toLocaleString();
      const body = document.createElement('div');
      body.style.whiteSpace = 'pre-wrap';
      body.style.overflowWrap = 'anywhere';
      body.textContent = c.body;           // text, never HTML
      card.append(who, when, body);
      for (const [act, label] of [['approve', 'approve'], ['reject', 'reject']]) {
        const b = document.createElement('button');
        b.textContent = label;
        b.onclick = async () => {
          b.disabled = true;
          const r = await mutate(api + '/comet-pending?page=' + encodeURIComponent(name)
            + '&id=' + encodeURIComponent(c.id) + '&do=' + act);
          if (!r || !r.ok) st(act + ' failed' + await errText(r), false);
          else st(act === 'approve' ? 'comment approved' : 'comment rejected');
          cometLoad(name, true);
        };
        card.appendChild(b);
      }
      q.appendChild(card);
    }
  }
  $('cometmode').onchange = async () => {
    const sel = $('cometmode');
    const name = cometFor;
    if (!name) return;
    sel.disabled = true;
    const r = await mutate(api + '/page-comets?name=' + encodeURIComponent(name)
      + '&mode=' + sel.value);
    sel.disabled = false;
    if (!r || !r.ok) st('comet mode failed' + await errText(r), false);
    else st('comet comments ' + sel.value + ' for ' + name);
    cometLoad(name, true);
  };
  $('cmton').onchange = async () => {
    const cb = $('cmton');
    const name = cmtFor;
    if (!name) return;
    const on = cb.checked;
    cb.disabled = true;
    const r = await mutate(api + '/page-comments?name=' + encodeURIComponent(name) +
      '&on=' + (on ? '1' : '0'));
    if (cmtFor !== name) return;
    cb.disabled = false;
    if (!r || !r.ok) { cb.checked = !on; st('comments switch failed' + await errText(r), false); return; }
    cmtOn = on;
    cometLoad(name, true);
    const hit = pageCache.get(name);
    if (hit) hit.comments = on;
    st(on ? 'comments on for ' + name : 'comments off for ' + name);
    rpSoon();
  };
  clickAction('cmton', 'Comments on this page', 'Right pane › Sharing');


  const plural = (n, w) => n + ' ' + w + (n === 1 ? '' : 's');
  const parkedUnder = (path) => allTabs().filter((t) => t !== activeTab && t.kind === 'page'
    && !t.ship && t.snap && t.key && (t.key === path || t.key.startsWith(path + '/')));
  function delWhat(path, folder) {
    const n = nodes.find((x) => x.page === !folder && x.path === path);
    const name = (n && n.dname ? n.dname + ' (' + path + ')' : path);
    const c = pageCount(path);
    const lines = [];
    if (folder) lines.push('delete folder ' + name
      + (c ? ' and the ' + plural(c, 'page') + ' in it?' : '? It is empty.'));
    else lines.push('delete ' + name
      + (c ? ' and the ' + plural(c, 'page') + ' under it?' : '?'));
    if (n && n.link && n.link.host)
      lines.push('This is a link to a page on ' + n.link.host
        + '. Only the link goes; their page is untouched.');
    const under = nodes.filter((x) => x.page && (x.path === path || x.path.startsWith(path + '/')));
    const pub = under.filter((x) => x.share === 'shared' || x.share === 'clearweb');
    if (pub.length) {
      const web = pub.some((x) => x.share === 'clearweb');
      const how = ' published (' + (web ? 'on the clearweb' : 'over Urbit') + ').';
      lines.push(!folder && pub.length === 1 && pub[0].path === path
        ? 'It is' + how + ' Anyone who already read it may keep a copy.'
        : plural(pub.length, 'page') + (pub.length === 1 ? ' is' : ' are') + how
          + ' Anyone who already read them may keep a copy.');
    }
    if (selfBase && permsLoaded) {
      const pp = selfBase + '/page/' + path;
      const gs = permGroups.filter((g) => [...(g.peek || []), ...(g.make || [])]
        .some((x) => x === pp || x.startsWith(pp + '/')));
      if (gs.length) lines.push('It is shared with ' + gs.map((g) => g.name).join(', ')
        + '. Their access ends with it.');
    }
    if (path === 'conflicts')
      lines.push('Lattice makes this folder again on the next conflict.');
    const open = mode !== 'know' && !grubPath && current
      && (current === path || current.startsWith(path + '/'));
    if (open && (!writerSync() || dirty)) lines.push('The open page has unsaved changes, and they go too.');
    const parked = parkedUnder(path).filter((t) => t.snap.dirty).length;
    if (parked) lines.push(plural(parked, 'other tab') + ' with unsaved changes to it'
      + (parked === 1 ? ' loses them.' : ' lose them.'));
    if (degraded || offCount) lines.push('You are offline: the delete is queued and runs when the ship is back.');
    lines.push('This is permanent and cannot be restored.');
    return lines.join('\n');
  }
  async function deletePath(path, folder, note) {
    if (!path) return false;
    if (!(await askDanger(delWhat(path, folder) + (note ? '\n' + note : ''), 'delete'))) return false;
    const hit = (p) => !!p && (p === path || p.startsWith(path + '/'));
    if ((mode !== 'know' && !grubPath && hit(current)) || hit(curFolder)) {
      clearTimeout(autoTimer);
      dirty = false;
      savePending = false;
      newFile('', false);
    }
    const gone = parkedUnder(path).filter((t) => t.snap.dirty);
    for (const t of gone) t.snap.dirty = false;
    if (gone.length) paintTabs();
    const end = busy();
    let r;
    try {
      await savesSettled();
      r = await mutate(api + '/page-del?name=' + encodeURIComponent(path) + '&tree=1');
    } finally { end(); }
    if (!r.ok) { st('delete failed' + await errText(r), false); return false; }
    dropTreeNodes(path);
    recentsDrop('page', path);
    snapTree();
    renderTree();
    st(r.offline ? 'deleted ' + path + ' offline' : 'deleted ' + path);
    return true;
  }
  $('del').onclick = async () => {
    if (mode === 'know') { deleteKnow(); return; }
    if (viewingRev !== null) { st('viewing rev ' + viewingRev + ', use restore', false); return; }
    if (curFolder) { deletePath(curFolder, true); return; }
    if (!current) { st('nothing to delete', false); return; }
    deletePath(current, false);
  };

// ── src/66-share.js ───────────────────────────────────────────────────────
  let cwurl;
  customElements.define('lat-share', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<style>
.grow-row { flex-wrap: wrap; }
.eff-access { flex: 1 0 100%; font-size: .76rem; color: var(--muted); line-height: 1.3; padding: 1px 0 2px; }
.eff-access.eff-up { color: var(--green); }
</style>
<div id="sharesec">
<div id="sharetop">
<h3>sharing</h3>
<div class="share" id="share">
  <button data-m="private" data-action="share-private">private</button>
  <button data-m="shared" data-action="share-shared">shared</button>
  <button data-m="clearweb" data-action="share-clearweb">clearweb</button>
</div>
<div id="sharewhat" class="muted sharewhat"></div>
<div id="shvia" class="muted" hidden></div>
<div class="row"><button id="shcopy" type="button" data-action="share-copylink">copy link</button></div>
<div id="cwurl" class="muted"></div>
</div>
<h3>give a ship access</h3>
<div class="row"><input id="shwith" placeholder="~ship" autocomplete="off"><button id="shread">read</button><button id="shedit">edit</button></div>
<div id="shres" class="muted"></div>
<div id="knowhold" hidden></div>
<h3 class="grouphead">give a group access <a id="aclopen" data-action="aclopen" title="create and edit groups">manage &rarr;</a></h3>
<div id="grouplist" class="muted"></div>
<div id="senssec">
<h3>sensitive</h3>
<!-- only the box toggles: the words beside it are plain text, not a label
     around both, so a click on them changes nothing. They describe it. -->
<div class="chk"><input type="checkbox" id="shsens" data-action="shsens" aria-label="Mark sensitive" aria-describedby="shsensd">
<span id="shsensd" class="muted">mark sensitive: agents without clearance can't see or write it</span></div>
<div id="shsensres" class="muted"></div>
</div>
</div>
<div id="orrsec" hidden><h3>orrery</h3><div id="orr"></div></div>`;
      cwurl = $('cwurl');
    }
  });
  const cwUrl = (target) => location.origin + api + '/c/' + target;
  let ourShip = '';
  const urbUrl = (target) => (ourShip ? 'urb://' + ourShip + '/' + target : null);
  const urbMissing = () => (ourShip === null ? 'address unavailable' : 'loading address');
  async function copyText(t) {
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(t);
        return true;
      }
    } catch {}
    const ta = document.createElement('textarea');
    ta.value = t;
    ta.setAttribute('readonly', '');
    ta.style.cssText = 'position:fixed;top:0;left:0;width:1px;height:1px;opacity:0';
    const back = document.activeElement;
    document.body.append(ta);
    ta.select();
    let ok = false;
    try { ok = document.execCommand('copy'); } catch {}
    ta.remove();
    if (back && back.focus) back.focus();
    return ok;
  }
  const pageUrb = (name) => {
    const lk = linkOf(name);
    return lk ? 'urb://' + linkFrom(lk) : urbUrl(name);
  };
  const swmUrb = (it) => (it.kind === 'know' ? knowUrb(it) : 'urb://' + linkFrom(it));
  const grubUrb = () => {
    const m = grubShip && /\/page\/(.+)\/code$/.exec(grubPath || '');
    return m ? 'urb://' + grubShip + '/' + m[1] : null;
  };
  async function copyLink(u) {
    if (!u) { st('no link to copy: ' + urbMissing(), false); return false; }
    if (await copyText(u)) { st('link copied: ' + u); return true; }
    st('could not copy ' + u, false);
    return false;
  }
  let shareShown = null;
  queueMicrotask(() => fetch('/~/host').then((r) => (r.ok ? r.text() : '')).catch(() => '').then((t) => {
    ourShip = t.trim() || null;
    if (shareShown) paintShareCopy(shareShown);
    renderPublished();
  }));
  const at = (u) => (u ? 'at ' + u : '(' + urbMissing() + ')');
  const SHARE_COPY = {
    private: () => 'Private: only you, and any ship or group you give access below. '
      + 'Not published anywhere.',
    shared: (u) => 'Shared: any ship can read it over Urbit ' + at(u) + '. Not on the web.',
    clearweb: (u, w) => 'Clearweb: anyone with the link can read it on the web at '
      + w + ', no login needed. Any ship can also read it over Urbit ' + at(u) + '.',
  };
  const KEEP = ' Pages added or moved in later are shared too. A page with its own '
    + 'setting, or marked sensitive, keeps its own.';
  const FOLDER_COPY = {
    private: () => 'Private: the folder shares nothing. Its pages keep their own settings.',
    shared: (u) => 'Shared: any ship can read every page in it over Urbit, with an index '
      + at(u) + '. Not on the web.' + KEEP,
    clearweb: (u, w) => 'Clearweb: anyone with the link can read every page in it on the web at '
      + w + ', no login needed, and any ship over Urbit ' + at(u) + '.' + KEEP,
  };
  function paintShareCopy(m) {
    shareShown = m;
    const target = curFolder || current;
    const copy = curFolder ? FOLDER_COPY : SHARE_COPY;
    const t = target ? target + (curFolder ? '/' : '') : 'this-page';
    const u = urbUrl(t), w = cwUrl(t);
    for (const b of document.querySelectorAll('.share button')) b.title = copy[b.dataset.m](u, w);
    $('sharewhat').textContent = copy[m] ? copy[m](u, w) : '';
    $('shcopy').hidden = curFolder ? m === 'private' : !current;
  }
  $('shcopy').onclick = () => copyLink(curFolder ? urbUrl(curFolder + '/')
    : current ? pageUrb(current) : null);

  const folderOf = (path) => {
    for (let p = path; p.includes('/');) {
      p = p.slice(0, p.lastIndexOf('/'));
      const f = nodes.find((x) => !x.page && x.path === p);
      if (f && f.dshare) return f;
    }
    return null;
  };
  function paintVia() {
    const el = $('shvia');
    el.textContent = '';
    const n = !curFolder && current ? nodes.find((x) => x.page && x.path === current) : null;
    const f = n ? (n.via ? nodes.find((x) => !x.page && x.path === n.via) || { path: n.via }
      : folderOf(n.path)) : null;
    el.hidden = !f;
    if (!f) return;
    const a = document.createElement('a');
    a.href = '#';
    a.textContent = f.path + '/';
    a.title = 'Open the folder\u2019s settings';
    a.onclick = (e) => { e.preventDefault(); pickFolder(f.path); };
    if (n.via) {
      el.append('Shared via folder ', a, '. Pick a mode above to give this page its own.');
      return;
    }
    el.append('Its own setting. Folder ', a, ' is ' + f.dshare + '. ');
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = 'use folder setting';
    b.onclick = async () => {
      const name = current;
      const r = await mutate(api + '/page-share-clear?name=' + encodeURIComponent(name));
      if (!r.ok) { st('share failed' + await errText(r), false); return; }
      st('sharing: from folder ' + f.path);
      await loadTree();
      const m = nodes.find((x) => x.page && x.path === name);
      if (name === current) showShare((m && m.share) || 'private');
    };
    el.append(b);
  }

  function showShare(m) {
    if (mode === 'know') { knowShareShow(); return; }
    knowChrome(false);
    knowHold = null;         // no memory target outside the know mode
    const shres = $('shres');
    if (shres.classList) shres.classList.remove('busy');
    shres.textContent = '';
    for (const b of document.querySelectorAll('.share button'))
      b.className = b.dataset.m === m ? 'on' : '';
    renderGroupAccess();
    paintShareCopy(m);
    paintVia();
    orreryShow();
    refreshSensitive(curFolder || current);
    const target = curFolder || current;
    const suffix = curFolder ? '/' : '';
    cwurl.textContent = '';
    if (m === 'clearweb' && target) {
      const url = cwUrl(target + suffix);
      cwurl.appendChild(document.createTextNode('public: '));
      const a = document.createElement('a');
      a.href = url;
      a.target = '_blank';
      a.rel = 'noopener';
      a.textContent = '/c/' + target + suffix;   // textContent: names are content
      cwurl.appendChild(a);
    } else if (m === 'mixed') {
      cwurl.textContent = 'mixed: pages under this folder differ';
    }
    if (typeof tmplPaint === 'function') tmplPaint();
  }
  for (const b of document.querySelectorAll('.share button')) {
    b.onclick = async () => {
      const m = b.dataset.m;
      const was = curFolder ? (nodes.find((x) => !x.page && x.path === curFolder) || {}).dshare
        : (nodes.find((x) => x.page && x.path === current) || {}).share;
      const pub = (x) => x === 'shared' || x === 'clearweb';
      if (pub(m) && !pub(was) && !(await askPublish())) return;
      const btns = document.querySelectorAll('.share button');
      for (const x of btns) x.disabled = true;
      stWork('setting ' + m + '…');
      try {
        if (curFolder) {
          const f = curFolder;
          const r = await mutate(api + '/page-share-dir?name=' + encodeURIComponent(f) +
            '&mode=' + m);
          if (!r.ok) { st('share failed' + await errText(r), false); return; }
          const fn = nodes.find((x) => !x.page && x.path === f);
          if (fn) { if (m === 'private') delete fn.dshare; else fn.dshare = m; }
          if (curFolder === f) showShare(m);
          st(m === 'private' ? 'folder ' + f + ' shares nothing'
            : m === 'clearweb' ? 'folder shared at /c/' + f + '/' : 'folder ' + f + ' shared');
          await loadTree();
          return;
        }
        const name = current;
        if (!name) { st('save the page first', false); return; }
        const r = await mutate(api + '/page-share?name=' + encodeURIComponent(name) +
          '&mode=' + m);
        if (!r.ok) { st('share failed' + await errText(r), false); return; }
        if (current === name && !curFolder) showShare(m);
        st('sharing: ' + m);
        const n = nodes.find((x) => x.page && x.path === name);
        if (n) { n.share = m; delete n.via; }
        paintVia();
        snapTree();
        renderTree();
      } finally {
        for (const x of btns) x.disabled = false;
      }
    };
  }

  const normShip = (v) => {
    const t = String(v || '').trim().toLowerCase();
    if (!t) return '';
    return t.startsWith('~') ? t : '~' + t;
  };
  const setGranting = (on) => {
    const res = $('shres');
    if (res) {
      if (res.classList) res.classList.toggle('busy', !!on);
      if (on) res.textContent = 'granting…';
    }
    for (const id of ['shread', 'shedit']) {
      const b = $(id);
      if (b) b.disabled = !!on;
    }
  };
  const shareWith = async (md) => {
    if (mode === 'know') { knowShareWith(md); return; }
    const shp = normShip($('shwith').value);
    const target = (typeof curFolder !== 'undefined' && curFolder) || current;
    if (!target) { st('open a page or folder first', false); return; }
    if (!shp) { st('enter a ship', false); return; }
    setGranting(true);
    let r = null;
    try {
      r = await mutate(api + '/share-file?name=' + encodeURIComponent(target) +
        '&ship=' + encodeURIComponent(shp) + '&mode=' + md);
    } finally {
      setGranting(false);
    }
    if (!r || !r.ok) {
      $('shres').textContent = '';
      st('share failed' + await errText(r), false);
      return;
    }
    const j = await r.json();
    $('shres').textContent = shp + ' can now ' + md + ' ' + target +
      (j.notified ? ', notified.' : j.folder ? ', and they are told of the folder.'
        : ', queued to notify when reachable; the grant holds.');
    loadPerms();          // the peers panel shows the auto-group
  };
  $('shread').onclick = () => shareWith('read');
  $('shedit').onclick = () => shareWith('edit');

  let sensSetting = null;
  const refreshSensitive = async (target) => {
    const cb = $('shsens');
    if (!cb) return;
    if (target && target === sensSetting) return;
    $('shsensres').textContent = '';
    if (!target) { cb.checked = false; cb.disabled = true; return; }
    cb.disabled = false;
    if (sensKnown.has(target)) { cb.checked = sensKnown.get(target); return; }
    if (sensWait === target) { cb.checked = false; return; }
    const gen = sensGen;
    try {
      const r = await fetch(api + '/page-sensitive?name=' + encodeURIComponent(target));
      const on = r.ok && (await r.json()).on === true;
      if (r.ok && gen === sensGen) sensKnown.set(target, on);
      if ((curFolder || current) !== target) return;
      cb.checked = on;
      if (on) renderGroupAccess();
    } catch { if ((curFolder || current) === target) cb.checked = false; }
  };
  $('shsens').onchange = async () => {
    const target = curFolder || current;
    const cb = $('shsens');
    if (!target) { st('open a page first', false); cb.checked = false; return; }
    cb.disabled = true;
    const want = cb.checked;
    sensSetting = target;
    let r = null;
    try {
      r = await mutate(api + '/page-sensitive?name=' + encodeURIComponent(target) +
        '&on=' + (want ? '1' : '0'));
    } finally { sensSetting = null; }
    const here = (curFolder || current) === target;
    if (here) cb.disabled = false;
    if (!r || !r.ok) {
      if (here) cb.checked = !want;
      st('sensitive failed' + await errText(r), false);
      return;
    }
    sensKnown.set(target, want);
    let shared = false;
    try { shared = (await r.json()).shared === true; } catch {}
    if (!here) return;
    cb.checked = want;
    renderGroupAccess();
    $('shsensres').textContent = !want
      ? target + ' is no longer sensitive'
      : shared
        ? target + ' is sensitive, but still shared on its own: unshare it to keep it here'
        : target + ' is sensitive';
  };

  const pagePath = (name) => selfBase + '/page/' + name;
  const MODE_RANK = { none: 0, read: 1, edit: 2 };
  const ancestorFolders = (p) => {
    const clean = String(p || '').replace(/^\/+|\/+$/g, '');
    const segs = clean.split('/').filter(Boolean);
    const out = [];
    for (let i = 1; i < segs.length; i++) out.push(segs.slice(0, i).join('/'));
    return out;
  };
  const formatAccessSource = (s) => {
    const verb = s.mode === 'edit' ? 'Can edit' : 'Can read';
    const fld = s.folder ? 'folder ' + s.folder : 'root folder';
    if (s.via === 'folder') return verb + ' through ' + fld;
    if (s.via === 'group-folder') return verb + ' through group ' + s.group + ' (' + fld + ')';
    if (s.via === 'group') return verb + ' through group ' + s.group;
    return verb;
  };
  const effectiveSummary = (directMode, sources) => {
    if (!sources || !sources.length) return null;
    const sorted = [...sources].sort((a, b) =>
      (MODE_RANK[b.mode] || 0) - (MODE_RANK[a.mode] || 0)
      || (b.folder || '').length - (a.folder || '').length);
    const top = sorted[0];
    const dirRank = MODE_RANK[directMode || 'none'] || 0;
    const topRank = MODE_RANK[top.mode] || 0;
    const labels = [];
    for (const s of sorted) {
      const lbl = formatAccessSource(s);
      if (!labels.includes(lbl)) labels.push(lbl);
    }
    return {
      mode: topRank >= dirRank ? top.mode : (directMode || 'none'),
      higher: topRank > dirRank,
      text: labels.join(' \u00b7 '),
      sources: sorted,
    };
  };
  function pageFolderMode(g, anc) {
    const ap = pagePath(anc);
    const peek = g.peek || [], make = g.make || [];
    const hasDir = peek.includes(ap + '/dir-index')
      || (peek.includes(ap) && !(typeof nodes !== 'undefined' && Array.isArray(nodes)
        && nodes.some((x) => x.page && x.path === anc)));
    if (!hasDir) return 'none';
    return make.includes(ap) ? 'edit' : 'read';
  }
  function pageDirectMode(g, target, isFolder) {
    const path = pagePath(target);
    const peek = g.peek || [], make = g.make || [];
    const sole = !isFolder && (peek.includes(path + '/dir-index')
      || (typeof nodes !== 'undefined' && Array.isArray(nodes)
        && nodes.some((x) => !x.page && x.path === target)));
    const grant = sole ? path + '/code' : path;
    const names = isFolder ? (x) => x === path : (x) => x === grant || x === path + '/code';
    if (make.some(names)) return 'edit';
    if (peek.some(names)) return 'read';
    return 'none';
  }
  function pageEffectiveSources(g, target, isFolder) {
    const sources = [];
    const isSens = !isFolder && typeof sensKnown !== 'undefined' && sensKnown && sensKnown.get(target) === true;
    const ancs = isSens ? [] : ancestorFolders(target);
    for (const anc of ancs) {
      const fm = pageFolderMode(g, anc);
      if (fm !== 'none') sources.push({ mode: fm, via: 'folder', folder: anc });
    }
    if (g.ship) {
      for (const og of permGroups) {
        if (og === g || !Array.isArray(og.ships) || !og.ships.includes(g.ship)) continue;
        const dm = pageDirectMode(og, target, isFolder);
        if (dm !== 'none') sources.push({ mode: dm, via: 'group', group: og.name });
        for (const anc of ancs) {
          const fm = pageFolderMode(og, anc);
          if (fm !== 'none') sources.push({ mode: fm, via: 'group-folder', group: og.name, folder: anc });
        }
      }
    }
    return sources;
  }
  function appendEffectiveNote(row, eff) {
    if (!eff) return;
    const note = document.createElement('div');
    note.className = 'eff-access' + (eff.higher ? ' eff-up' : '');
    note.dataset.effective = eff.mode;
    note.textContent = eff.text;
    note.title = 'Effective access: ' + eff.mode;
    row.appendChild(note);
  }
  function permsFailed(host) {
    host.className = 'muted';
    host.textContent = 'could not load groups (' + permsErr + '). ';
    const b = document.createElement('button');
    b.textContent = 'retry';
    b.onclick = () => {
      permsErr = null;
      renderGroupAccess();          // back to "loading" while it runs
      loadPerms();
    };
    host.appendChild(b);
  }

  function renderGroupAccess() {
    const host = $('grouplist');
    if (!host) return;
    host.textContent = '';
    if (mode === 'know') { knowGroupRows(host); return; }
    const target = curFolder || current;
    if (!target) {
      host.className = 'muted';
      host.textContent = 'open a page to grant access.';
      return;
    }
    if (!permsLoaded && permsErr) { permsFailed(host); return; }
    if (!permsLoaded) {
      host.className = 'muted';
      host.textContent = 'loading groups…';
      return;
    }
    if (!permGroups.length) {
      host.className = 'muted';
      host.textContent = 'no groups yet — use manage → to make one.';
      return;
    }
    host.className = '';
    const path = pagePath(target);
    for (const g of permGroups) {
      const row = document.createElement('div');
      row.className = 'grow-row';
      const nm = document.createElement('span');
      nm.className = 'gname';
      nm.textContent = g.name;
      nm.title = g.name;
      row.appendChild(nm);
      const mk = (label, on, fn) => {
        const b = document.createElement('button');
        b.textContent = label;
        if (on) b.className = 'on';
        b.onclick = fn;
        row.appendChild(b);
      };
      const sole = !curFolder && (g.peek.includes(path + '/dir-index')
        || nodes.some((x) => !x.page && x.path === target));
      const grant = sole ? path + '/code' : path;
      const names = curFolder ? (x) => x === path : (x) => x === grant || x === path + '/code';
      const canRead = g.peek.some(names);
      const canEdit = g.make.some(names);
      const directMode = canEdit ? 'edit' : canRead ? 'read' : 'none';
      mk('read', canRead, () => {
        if (canRead) {
          g.peek = g.peek.filter((x) => !names(x) && !(curFolder && x === path + '/dir-index'));
          g.make = g.make.filter((x) => !names(x));
        } else g.peek.push(grant);
        permSave(g);
      });
      mk('edit', canEdit, () => {
        if (canEdit) g.make = g.make.filter((x) => !names(x));
        else {
          if (!g.peek.some(names)) g.peek.push(grant);   // edit implies read
          g.make.push(grant);
        }
        permSave(g);
      });
      appendEffectiveNote(row, effectiveSummary(directMode, pageEffectiveSources(g, target, !!curFolder)));
      host.appendChild(row);
    }
  }
  const knowTarget = () => (mode !== 'know' ? null
    : knowFolder ? { key: '/' + knowFolder.replace(/^\//, ''), dir: 1 }
    : current ? { key: '/' + current.replace(/^\//, ''), dir: 0 } : null);
  const knowQ = (t) => 'kind=know&name=' + encodeURIComponent(t.key) + '&dir=' + t.dir;
  const knowWarn = (t, n) => (t.dir === 0 ? 'This memory is sensitive. Share it anyway?'
    : n === 1 ? 'This folder has 1 sensitive memory. It will be shared too.'
      : 'This folder has ' + n + ' sensitive memories. They will be shared too.');
  function knowChrome(on) {
    for (const id of ['sharetop', 'senssec']) { const e = $(id); if (e) e.hidden = on; }
    const o = $('orrsec');
    if (o && on) o.hidden = true;
    const h = $('knowhold');
    if (h) h.hidden = !on;
  }
  let knowHold = null;     // {t, ships, groups, ancestors, sensitive, ready, err} for the open target
  const cleanFolder = (f) => String(f || '').replace(/^\/+|\/+$/g, '');
  function knowLoad(h) {
    h.err = false;
    h.ready = fetch(api + '/know-shares?key=' + encodeURIComponent(h.t.key) + '&dir=' + h.t.dir)
      .then(async (r) => {
        if (!r.ok) throw new Error(String(r.status));
        const j = await r.json();
        h.ships = j.ships || [];
        h.groups = j.groups || [];
        h.sensitive = j.sensitive | 0;
        if (j.inherited && typeof j.inherited === 'object') {
          const byFolder = new Map();
          const take = (f) => {
            const k = cleanFolder(f);
            if (!byFolder.has(k)) byFolder.set(k, { folder: k, ships: [], groups: [] });
            return byFolder.get(k);
          };
          for (const s of j.inherited.ships || [])
            if (s && s.ship && s.mode && s.from) take(s.from).ships.push({ ship: s.ship, mode: s.mode });
          for (const g of j.inherited.groups || [])
            if (g && g.name && g.mode && g.from) take(g.from).groups.push({ name: g.name, mode: g.mode });
          h.ancestors = [...byFolder.values()];
        } else {
          const ancs = (h.t.dir === 0 && h.sensitive > 0) ? [] : ancestorFolders(h.t.key);
          h.ancestors = [];
          if (ancs.length) {
            const got = await Promise.all(ancs.map(async (anc) => {
              try {
                const ar = await fetch(api + '/know-shares?key=' + encodeURIComponent('/' + anc) + '&dir=1');
                if (!ar || !ar.ok) return null;
                const aj = await ar.json();
                return { folder: anc, ships: aj.ships || [], groups: aj.groups || [] };
              } catch { return null; }
            }));
            h.ancestors = got.filter(Boolean);
          }
        }
      })
      .catch(() => { h.err = true; })
      .then(() => { if (knowHold === h) { knowHoldRows(); renderGroupAccess(); } });
    return h.ready;
  }
  function knowEffectiveSources(h, kind, name) {
    const sources = [];
    const ancs = h.ancestors || [];
    if (kind === 'ship') {
      for (const a of ancs) {
        const hit = (a.ships || []).find((s) => s.ship === name);
        if (hit && hit.mode && hit.mode !== 'none')
          sources.push({ mode: hit.mode, via: 'folder', folder: a.folder });
      }
      if (permsLoaded) {
        for (const og of permGroups) {
          if (og.ship || og.name.includes('/') || !Array.isArray(og.ships) || !og.ships.includes(name)) continue;
          const dh = (h.groups || []).find((g) => g.name === og.name);
          if (dh && dh.mode && dh.mode !== 'none')
            sources.push({ mode: dh.mode, via: 'group', group: og.name });
          for (const a of ancs) {
            const ah = (a.groups || []).find((g) => g.name === og.name);
            if (ah && ah.mode && ah.mode !== 'none')
              sources.push({ mode: ah.mode, via: 'group-folder', group: og.name, folder: a.folder });
          }
        }
      }
    } else if (kind === 'group') {
      for (const a of ancs) {
        const hit = (a.groups || []).find((g) => g.name === name);
        if (hit && hit.mode && hit.mode !== 'none')
          sources.push({ mode: hit.mode, via: 'folder', folder: a.folder });
      }
    }
    return sources;
  }
  function knowShareShow() {
    knowChrome(true);
    const shres = $('shres');
    if (shres.classList) shres.classList.remove('busy');
    shres.textContent = '';
    const t = knowTarget();
    knowHold = t ? { t, ships: [], groups: [], ancestors: [], sensitive: 0, ready: null, err: false } : null;
    knowHoldRows();
    renderGroupAccess();
    return knowHold ? knowLoad(knowHold) : undefined;
  }
  function knowRow(host, kind, name, held, eff) {
    const row = document.createElement('div');
    row.className = 'grow-row';
    const nm = document.createElement('span');
    nm.className = 'gname';
    nm.textContent = name;
    nm.title = name;
    row.appendChild(nm);
    for (const md of ['none', 'read', 'edit']) {
      const b = document.createElement('button');
      b.textContent = md === 'none' ? 'None' : md === 'read' ? 'Read' : 'Edit';
      if (md === (held || 'none')) b.className = 'on';
      b.onclick = () => knowPick(kind, name, md);
      row.appendChild(b);
    }
    appendEffectiveNote(row, eff);
    host.appendChild(row);
  }
  function knowHoldRows() {
    const host = $('knowhold');
    if (!host) return;
    host.textContent = '';
    const h = knowHold;
    if (!h) { host.className = 'muted'; host.textContent = 'open a memory to grant access.'; return; }
    if (h.err) { host.className = 'muted'; host.textContent = 'could not read who this is shared with.'; return; }
    host.className = '';
    const shipNames = [...new Set([
      ...(h.ships || []).map((s) => s.ship),
      ...(h.ancestors || []).flatMap((a) => (a.ships || []).map((s) => s.ship)),
    ])];
    for (const ship of shipNames) {
      const direct = ((h.ships || []).find((s) => s.ship === ship) || {}).mode || 'none';
      const eff = effectiveSummary(direct, knowEffectiveSources(h, 'ship', ship));
      knowRow(host, 'ship', ship, direct, eff);
    }
  }
  function knowGroupRows(host) {
    const h = knowHold;
    host.className = 'muted';
    if (!h) { host.textContent = 'open a memory to grant access.'; return; }
    const failed = !permsLoaded && permsErr;
    const own = permGroups.filter((g) => !g.ship && !g.name.includes('/'));
    const names = [...new Set([...(permsLoaded ? own.map((g) => g.name) : []),
      ...h.groups.map((g) => g.name),
      ...(h.ancestors || []).flatMap((a) => (a.groups || []).map((g) => g.name))])];
    if (!names.length && !failed) {
      host.textContent = permsLoaded ? 'no groups yet — use manage → to make one.' : 'loading groups…';
      return;
    }
    host.className = '';
    for (const n of names) {
      const direct = (h.groups.find((g) => g.name === n) || {}).mode || 'none';
      const eff = effectiveSummary(direct, knowEffectiveSources(h, 'group', n));
      knowRow(host, 'group', n, direct, eff);
    }
    if (failed) permsFailed(host.appendChild(document.createElement('div')));
  }
  async function knowGrant(h, who, md) {
    await h.ready;
    if (h.err) { st('share failed: could not read who this is shared with', false); return null; }
    let n = h.sensitive;
    for (let again = false; ; again = true) {
      if (n > 0 && !(await askConfirm(knowWarn(h.t, n), 'share'))) return null;
      const r = await mutate(api + '/share-file?' + knowQ(h.t) + '&' + who + '&mode=' + md +
        (n > 0 ? '&sens=' + n : ''));
      if (r && r.status === 409 && !again) {
        let j = null;
        try { j = await r.clone().json(); } catch {}
        if (j && j.sensitive > 0) { n = j.sensitive; continue; }
      }
      if (!r || !r.ok) { st('share failed' + await errText(r), false); return null; }
      try { return (await r.json()) || {}; } catch { return {}; }
    }
  }
  async function knowPick(kind, name, md) {
    const h = knowHold;
    if (!h) return;
    const who = kind + '=' + encodeURIComponent(name);
    let ok;
    if (md === 'none') {
      const r = await mutate(api + '/unshare-file?' + knowQ(h.t) + '&' + who);
      ok = r && r.ok;
      if (!ok) st('share failed' + await errText(r), false);
    } else ok = !!(await knowGrant(h, who, md));
    if (ok) await knowLoad(h);
    return ok;
  }
  async function knowShareWith(md) {
    const h = knowHold;
    const shp = normShip($('shwith').value);
    if (!h) { st('open a memory first', false); return; }
    if (!shp) { st('enter a ship', false); return; }
    setGranting(true);
    let j = null;
    try {
      j = await knowGrant(h, 'ship=' + encodeURIComponent(shp), md);
    } finally {
      setGranting(false);
    }
    $('shres').textContent = j ? shp + ' can now ' + md + ' ' + h.t.key +
      (j.notified ? ', notified.' : j.folder ? ', and they are told of the folder.'
        : ', queued to notify when reachable; the grant holds.') : '';
    if (j) { await knowLoad(h); loadPerms(); }
  }
  $('aclopen').onclick = () => aclOpen();
  clickAction('share-private', 'Make private', 'Right pane › Sharing');
  clickAction('share-shared', 'Share over Urbit', 'Right pane › Sharing');
  clickAction('share-clearweb', 'Publish to the clearweb', 'Right pane › Sharing');
  clickAction('shsens', 'Mark sensitive', 'Right pane › Sharing');
  clickAction('aclopen', 'Manage groups', 'Right pane › Sharing');

// ── src/67-perms.js ───────────────────────────────────────────────────────
  let permGroups = [];
  let permVer = 0;
  let permLegacy = [];
  let permsLoaded = false;
  let permsErr = null;
  let selfBase = null;
  async function loadPerms(bg = false) {
    const get = bg ? bgFetch : fetch;
    let r = null;
    try {
      const [b, g] = await Promise.all([latBase().catch(() => null), get(api + '/share-groups')]);
      selfBase = b;
      r = g;
    } catch {}
    if (!r || !r.ok || !selfBase) {
      permsErr = r && r.ok ? 'no install path' : (r ? String(r.status) : 'network');
      st('could not load groups (' + permsErr + ')', false);
      renderGroupAccess();
      return;
    }
    const gj = await r.json();
    permGroups = Array.isArray(gj) ? gj : (gj && gj.groups) || [];
    permVer = (Array.isArray(gj) ? (permGroups[0] && permGroups[0].v) : gj && gj.v) === 2 ? 2 : 0;
    permsLoaded = true;
    permsErr = null;
    try {
      const lr = await get(api + '/legacy-groups');
      permLegacy = lr.ok ? await lr.json() : [];
    } catch { permLegacy = []; }
    renderAcl();
    renderLegacy();
    renderGroupAccess();
  }
  async function permSave(g) {
    const r = await busyFetch(api + '/share-group-save?name=' + encodeURIComponent(g.name), {
      method: 'POST',
      body: JSON.stringify(permVer === 2
        ? { v: 2, ships: g.ships, peek: g.peek, make: g.make }
        : { ships: g.ships, peek: g.peek, make: g.make }),
    }).catch(() => null);
    if (!r || !r.ok) st('permissions' + await errText(r), false);
    loadPerms();
  }

// ── src/68-knowtags.js ────────────────────────────────────────────────────
  customElements.define('lat-knowtags', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<style>
.kdetails { margin: 0 0 8px; display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 3px 10px; font-size: .82rem; }
.kdetails dt { color: var(--muted); white-space: nowrap; }
.kdetails dd { margin: 0; overflow-wrap: anywhere; }
</style>
<div id="kdetsec" hidden>
  <h3>details</h3>
  <dl id="kdetails" class="kdetails"></dl>
</div>
<div id="knowmeta" hidden>
  <h3>tags</h3>
  <div id="ktags" class="chips"></div>
  <div class="row"><input id="ktag" placeholder="add tag" autocomplete="off"><button id="ktagadd">tag</button></div>
  <div id="kupd" class="muted"></div>
</div>`;
    }
  });

// ── src/69-shared.js ──────────────────────────────────────────────────────
  const knowOf = (p) => {
    const i = String(p).indexOf('/know/vault/');
    if (i < 0 || p.slice(0, i).includes('/page/')) return null;
    const m = /^\/know\/vault(\/.+)\/(entry|dir-index)$/.exec(p.slice(i));
    return m ? { key: m[1], dir: m[2] === 'dir-index' } : null;
  };
  const swmDir = (p) => !knowOf(p) && /\/page\/.+\/dir-index$/.test(p);
  const swmRel = (p) => '/' + /\/page\/(.+)\/dir-index$/.exec(p)[1];
  const sharedName = (p) => {
    const k = knowOf(p);
    if (k) return k.key + (k.dir ? '/' : '');
    if (swmDir(p)) return swmRel(p).slice(1) + '/';
    const m = /\/page\/(.+)\/code$/.exec(p);
    return m ? m[1] : p.replace(/^\/+/, '');
  };
  const isKnow = (it) => it.kind === 'know';
  const itDir = (it) => (isKnow(it) ? !!it.dir : swmDir(it.path));
  const itName = (it) => (isKnow(it) ? it.rel + (it.dir ? '/' : '') : sharedName(it.path));
  const knowUrb = (it) => 'urb://' + it.host + '/k' + it.rel + (it.dir ? '/' : '');
  const knowGrub = (path, key) => path.slice(0, path.indexOf('/know/vault')) + '/know/vault' + key + '/entry';
  const grubHref = (path, host) => '/apps/lattice/app?grub=' + encodeURIComponent(path) +
    '&ship=' + encodeURIComponent(host);
  const swmRead = (host, rel) => api + '?url=' + encodeURIComponent('urb://' + host + rel);
  async function loadShared(bg = false) {
    let r = null;
    try { r = await (bg ? bgFetch : fetch)(api + '/shared-with-me'); } catch {}
    if (!r || !r.ok) return;           // the folder just stays as it was
    sharedWithMe = await r.json();
    swmAt = Date.now();
    renderTree();
  }
  let swmAt = 0;
  let swmTimer = null;
  const sharesBumped = (data) => {
    clearTimeout(swmTimer);
    swmTimer = setTimeout(loadShared, 300);
    let j = null;
    try { j = JSON.parse(data); } catch {}
    if (j && j.host && j.path) swmPages.delete(j.host + ' ' + j.path);
    if (j && j.host && j.old) swmPages.delete(j.host + ' ' + j.old);
    if (j && j.op === 'move' && j.host && j.old && j.path) remapGrubLive(j.host, j.old, j.path);
    if (j && j.op === 'add' && j.host && j.path) { shareToast(j); shareNotify(j); }
  };
  let swmFly = null;
  const sharesRefocused = () => {
    if (document.hidden || swmFly || Date.now() - swmAt < 60000) return;
    swmFly = loadShared(true).finally(() => { swmFly = null; });
  };
  window.addEventListener('focus', sharesRefocused);
  document.addEventListener('visibilitychange', sharesRefocused);
  let toastEl = null;
  function shareToast(j) {
    if (toastEl) toastEl.remove();
    const t = toastEl = document.createElement('a');
    t.className = 'swtoast';
    t.setAttribute('role', 'status');
    const kd = knowOf(j.path);
    t.href = swmDir(j.path) ? swmRead(j.host, swmRel(j.path) + '/')
      : kd && kd.dir ? '#' : grubHref(j.path, j.host);
    t.textContent = j.host + ' shared ' + sharedName(j.path) + ' with you';
    t.title = 'open it';
    if (kd && kd.dir) t.onclick = (e) => { e.preventDefault(); revealSwmDir(j.host, j.path); };
    document.body.appendChild(t);
    setTimeout(() => t.remove(), 8000);
  }
  function revealSwmDir(host, path) {
    const open = SWM + '/' + host + '/' + path + ' +';
    paneColl.set([...paneColl.get().filter((k) => k !== SWM && k !== SWM + '/' + host && k !== open), open]);
    paneOpen('l', true);
    paneTab('l', 'files');
    renderTree();
  }
  function rmX(title, fn) {
    const x = document.createElement('span');
    x.className = 'swrm';
    x.textContent = '×';
    x.title = title;
    x.onclick = (e) => { e.preventDefault(); e.stopPropagation(); fn(); };
    return x;
  }
  async function removeShared(it) {
    const kind = isKnow(it) ? (itDir(it) ? 'memory folder' : 'memory') : (itDir(it) ? 'folder' : 'page');
    const what = 'remove ' + it.host + '/' + itName(it).replace(/^\//, '') + ' from shared with me?\n'
      + 'Nothing is deleted: the ' + kind + ' is ' + it.host + "'s, and their grant to you stays. "
      + 'It comes back here if they share it again.';
    if (!(await askDanger(what, 'remove'))) return false;
    const r = await busyFetch(api + '/shared-with-me-del?host=' + encodeURIComponent(it.host) +
      '&path=' + encodeURIComponent(it.path), { method: 'POST' }).catch(() => null);
    if (!r || !r.ok) { st('remove failed' + await errText(r), false); return false; }
    st('removed ' + itName(it) + ' from shared with me');
    loadShared();
    return true;
  }
  const SWM = ' shared';
  const SWM_ROWS = 200;
  const swmShown = new Map();          // fold key -> rows drawn
  const moreRow = (key, left, depth) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'swmore';
    b.style.marginLeft = (depth * 14) + 'px';
    b.textContent = left + ' more\u2026';
    b.onclick = () => { swmShown.set(key, (swmShown.get(key) || SWM_ROWS) + SWM_ROWS); renderTree(); };
    treeList.appendChild(b);
  };
  const swmPages = new Map();
  async function loadSwmPages(it) {
    const k = it.host + ' ' + it.path;
    swmPages.set(k, 'wait');
    let rows = null;
    try {
      const r = await fetch(api + '/folder-pages?host=' + encodeURIComponent(it.host) +
        '&path=' + encodeURIComponent(isKnow(it) ? it.rel : swmRel(it.path)) + (isKnow(it) ? '&kind=know' : ''));
      if (r.ok) rows = await r.json();
      if (rows && isKnow(it)) rows = rows.map((p) => ({ ...p, title: p.key }));
    } catch {}
    if (swmPages.get(k) === 'wait') swmPages.set(k, rows);
    renderTree();
  }
  function renderSwmDir(it, host, coll) {
    const key = SWM + '/' + host + '/' + it.path;
    const okey = key + ' +';           // folded unless opened
    const shut = !coll.includes(okey);
    const know = isKnow(it);
    const rel = know ? it.rel : swmRel(it.path);
    const row = folderRow(itName(it), 2, shut,
      () => { paneColl.flip(okey); renderTree(); }, undefined, key);
    row.classList.add('swdir');
    row.title = host + ' ' + rel + '/';
    const f = know ? undefined : folds.find((x) => x.host === host && x.path === rel);
    if (f && f.ok && f.new) row.append(foldBadge(f.new + ' new'));
    const md = document.createElement('span');
    md.className = 'swmode';
    md.textContent = it.mode;
    const x = rmX('remove from this list (their grant is untouched)', () => removeShared(it));
    if (know) row.append(md, x); else row.append(md, foldIx(host, rel), x);
    rowMore(row, itName(it) + ' from ' + host);
    treeList.appendChild(row);
    if (shut) return;
    let pages = f && f.ok ? f.pages : swmPages.get(host + ' ' + it.path);
    if (pages === undefined && !(f && f.ok)) { loadSwmPages(it); pages = 'wait'; }
    if (!Array.isArray(pages)) {
      const n = document.createElement('div');
      n.className = 'swnote';
      n.style.marginLeft = '42px';
      n.textContent = pages === 'wait' ? 'reading\u2026' : 'it does not read (unshared, or ' + host + ' is away)';
      treeList.appendChild(n);
      return;
    }
    const lim = swmShown.get(okey) || SWM_ROWS;
    for (const p of pages.slice(0, lim)) {
      const g = know && knowGrub(it.path, p.key);
      foldPage(host, rel, p, 3, okey, () => (g ? openIn('grub', g, { ship: host })
        : f && f.ok ? openFoldPage(f, p) : browseIn(swmRead(host, p.key))), g);
    }
    if (pages.length > lim) moreRow(okey, pages.length - lim, 3);
  }
  function renderShared(coll) {
    const fold = (key, label, depth) => {
      const row = folderRow(label, depth, coll.includes(key),
        () => { paneColl.flip(key); renderTree(); }, undefined, key);
      if (key === SWM) sysFlair(row, 'shared');
      treeList.appendChild(row);
      return !coll.includes(key);
    };
    if (!fold(SWM, 'shared with me', 0)) return;
    for (const host of [...new Set(sharedWithMe.map((s) => s.host))].sort()) {
      if (!fold(SWM + '/' + host, host, 1)) continue;
      const hk = SWM + '/' + host;
      const mine = sharedWithMe.filter((s) => s.host === host)
        .sort((a, b) => itName(a).localeCompare(itName(b)));
      const lim = swmShown.get(hk) || SWM_ROWS;
      if (mine.length > lim) mine.length = lim;
      for (const it of mine) {
        if (itDir(it)) { renderSwmDir(it, host, coll); continue; }
        const a = document.createElement('a');
        a.className = 'pg swm';
        a.href = grubHref(it.path, host);
        a.title = host + ' ' + it.path;
        const nm = document.createElement('span');
        nm.className = 'swn';
        fitName(nm, itName(it));
        const md = document.createElement('span');
        md.className = 'swmode';
        md.textContent = it.mode;
        const x = rmX('remove from this list (their grant is untouched)', () => removeShared(it));
        a.append(nm, md, x);
        rowMore(a, itName(it) + ' from ' + host);   // its Remove from list (34-treemenu.js)
        if (!isKnow(it)) {
          a.draggable = true;
          a.ondragstart = (e) => {
            swmDrag = it;
            e.dataTransfer.effectAllowed = 'move';
            e.dataTransfer.setData(SWM_DRAG, it.host + ' ' + it.path);
          };
          a.ondragend = () => { swmDrag = null; };
        }
        treeItem(a, 2, SWM + '/' + host + '/' + it.path);
        tabLink(a, 'grub', it.path, { ship: host });
        if (isKnow(it)) { treeList.appendChild(a); a.style.marginLeft = '28px'; continue; }
        const mv = document.createElement('button');
        mv.type = 'button';
        mv.className = 'swmv';
        mv.dataset.action = 'swm-move';
        tip(mv, 'Move into my pages');
        mv.innerHTML = ico('link');
        mv.onclick = () => askMoveIn(it);
        const w = document.createElement('div');
        w.className = 'swrow';
        w.style.marginLeft = '28px';
        w.append(a, mv);
        treeList.appendChild(w);
      }
      const all = sharedWithMe.filter((s) => s.host === host).length;
      if (all > lim) moreRow(hk, all - lim, 2);
    }
  }

  const SWM_DRAG = 'application/x-lattice-shared';
  let swmDrag = null;          // the entry being dragged, for the drop
  const swmLeaf = (it) => sharedName(it.path).split('/').pop();
  async function moveIn(it, to) {
    stWork('moving ' + swmLeaf(it) + ' into ' + to + '\u2026');
    const r = await busyFetch(api + '/link-make?host=' + encodeURIComponent(it.host) +
      '&path=' + encodeURIComponent(it.path) + '&to=' + encodeURIComponent(to),
    { method: 'POST' }).catch(() => null);
    if (!r || !r.ok) { st('move failed' + await errText(r), false); return false; }
    let n = null;
    try { n = await r.json(); } catch {}
    sharedWithMe = sharedWithMe.filter((s) => !(s.host === it.host && s.path === it.path));
    if (to.includes('/')) addFolderNodes(to.slice(0, to.lastIndexOf('/')));
    if (n && n.path === to) {
      dropTreeNodes(to);
      nodes.push(n);
      snapTree();
      renderTree();
    } else await loadTree();
    st('moved into ' + to + ', linked from ' + it.host);
    return true;
  }
  async function askMoveIn(it, folder) {
    let seed = (folder ? folder + '/' : '') + swmLeaf(it);
    for (;;) {
      const typed = await askName('move ' + it.host + '/' + sharedName(it.path) +
        ' into my pages as:', seed, 'move');
      if (!typed) return;
      const rn = realName(typed);
      if (await moveIn(it, rn.name)) return;
      seed = typed;
    }
  }
  function linkDrop(row, folder) {
    row.addEventListener('dragover', (e) => {
      if (!swmDrag || ![...e.dataTransfer.types].includes(SWM_DRAG)) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = 'move';
      row.classList.add('drop');
    });
    row.addEventListener('dragleave', () => row.classList.remove('drop'));
    row.addEventListener('drop', (e) => {
      row.classList.remove('drop');
      const it = swmDrag;
      if (!it || ![...e.dataTransfer.types].includes(SWM_DRAG)) return;
      e.preventDefault();
      swmDrag = null;
      moveIn(it, folder + '/' + swmLeaf(it)).then((ok) => { if (!ok) askMoveIn(it, folder); });
    });
  }
  async function linkBack(name) {
    const lk = linkOf(name);
    if (!lk) return;
    for (const t of allTabs().filter((x) => x.kind === 'page' && x.key === name))
      if ((await closeTab(t.id)) === false) return;
    const r = await busyFetch(api + '/link-unmake?name=' + encodeURIComponent(name),
      { method: 'POST' }).catch(() => null);
    if (!r || !r.ok) { st('move failed' + await errText(r), false); return; }
    dropTreeNodes(name);
    linkCf.delete(name);
    linkStale.delete(name);
    snapTree();
    renderTree();
    await loadShared();
    st('moved ' + name + ' back to shared with me');
  }
  action({ id: 'swm-move', name: 'Move into my pages', home: 'Files \u203a shared with me',
    when: () => !!actionHome('swm-move'),
    run: () => {
      const all = document.querySelectorAll('[data-action="swm-move"]');
      if (all.length === 1) { all[0].click(); return; }
      if (all[0]) { all[0].focus(); st('pick the page to move: its Move into my pages button'); }
    } });

// ── src/69x-follow.js ─────────────────────────────────────────────────────
  const FOL = ' following';
  const foldName = (f) => f.host + f.path;
  const foldUrl = (host, path) => 'urb://' + host + path;
  async function loadFolds(bg = false) {
    let r = null;
    try { r = await (bg ? bgFetch : fetch)(api + '/folder-follows'); } catch {}
    if (!r || !r.ok) return;
    try { folds = await r.json(); } catch { return; }
    renderTree();
  }
  async function checkFolds(f) {
    const q = f ? '?host=' + encodeURIComponent(f.host) + '&path=' + encodeURIComponent(f.path) : '';
    if (!f && !folds.length) return;
    try { await fetch(api + '/folder-check' + q, { method: 'POST' }); } catch {}
    loadFolds(true);
  }
  setInterval(() => { if (!document.hidden) checkFolds(); }, 20 * 60000);
  let foldTimer = null;
  const foldsBumped = (data) => {
    let j = null;
    try { j = JSON.parse(data); } catch {}
    if (j && j.op === 'stale' && j.host && j.path) {
      for (const ms of [0, 4000, 12000]) setTimeout(() => checkFolds(j), ms);
      return;
    }
    if (j && j.op === 'new')
      window.dispatchEvent(new CustomEvent('lattice:folder-new',
        { detail: { host: j.host, path: j.path, new: j.new } }));
    clearTimeout(foldTimer);
    foldTimer = setTimeout(loadFolds, 300);
  };
  const foldPost = (route, f, extra = '') => fetch(api + route + '?host=' + encodeURIComponent(f.host)
    + '&path=' + encodeURIComponent(f.path) + extra, { method: 'POST' }).catch(() => null);
  async function unfollowFold(f) {
    const r = await foldPost('/folder-unfollow', f);
    if (!r || !r.ok) { st('unfollow failed' + await errText(r), false); return; }
    folds = folds.filter((x) => !(x.host === f.host && x.path === f.path));
    renderTree();
    st('unfollowed ' + foldName(f));
  }
  function openFoldPage(f, p) {
    if (p.new) {
      p.new = false;
      f.new = Math.max(0, f.new - 1);
      renderTree();
      foldPost('/folder-seen', f, '&key=' + encodeURIComponent(p.key));
    }
    browseIn(api + '?url=' + encodeURIComponent(foldUrl(f.host, p.key)));
  }
  function renderFolds(coll) {
    const all = folds.reduce((n, f) => n + (f.ok ? f.new : 0), 0);
    const top = folderRow('following', 0, coll.includes(FOL),
      () => { paneColl.flip(FOL); renderTree(); }, undefined, FOL);
    sysFlair(top, 'following');
    if (all) top.append(foldBadge(all + ' new'));
    treeList.appendChild(top);
    if (coll.includes(FOL)) return;
    for (const f of [...folds].sort((a, b) => foldName(a).localeCompare(foldName(b)))) {
      const key = FOL + '/' + foldName(f);
      const row = folderRow(foldName(f), 1, coll.includes(key),
        () => { paneColl.flip(key); renderTree(); }, undefined, key);
      row.classList.add('fol');
      row.dataset.fold = foldName(f);
      if (!f.ok) {
        const b = foldBadge('unavailable');
        b.classList.add('gone');
        b.title = f.host + ' no longer shares this folder with you, or cannot be reached';
        row.append(b);
      } else if (f.new) row.append(foldBadge(f.new + ' new'));
      const x = rmX('unfollow', () => unfollowFold(f));
      x.classList.add('folrm');
      row.append(foldIx(f.host, f.path), x);
      treeList.appendChild(row);
      if (coll.includes(key)) continue;
      for (const p of f.pages) foldPage(f.host, f.path, p, 2, key, () => openFoldPage(f, p));
    }
  }
  function foldIx(host, rel) {
    const ix = document.createElement('a');
    ix.className = 'folix';
    ix.href = api + '?url=' + encodeURIComponent(foldUrl(host, rel) + '/');
    ix.textContent = '↗';
    ix.title = 'open the folder\'s index';
    ix.onclick = (e) => {
      e.stopPropagation();
      if (e.ctrlKey || e.metaKey || e.shiftKey || e.button) return;
      e.preventDefault();
      browseIn(ix.href);
    };
    return ix;
  }
  function foldPage(host, rel, p, depth, key, open, grub) {
    const a = document.createElement('a');
    a.className = 'pg swm folpg' + (p.new ? ' new' : '');
    a.href = grub ? grubHref(grub, host) : api + '?url=' + encodeURIComponent(foldUrl(host, p.key));
    a.title = host + p.key + (p.new ? ' (new)' : '');
    const nm = document.createElement('span');
    nm.className = 'swn';
    nm.textContent = p.title || p.key.slice(rel.length + 1);
    a.append(nm);
    a.onclick = (e) => {
      if (e.ctrlKey || e.metaKey || e.shiftKey || e.button) return;
      e.preventDefault();
      open();
    };
    treeItem(a, depth, key + '/' + p.key);
    a.style.marginLeft = (depth * 14) + 'px';
    treeList.appendChild(a);
  }
  function foldBadge(t) {
    const b = document.createElement('span');
    b.className = 'folnew';
    b.textContent = t;
    return b;
  }

// ── src/69z-s3.js ─────────────────────────────────────────────────────────

  const S3_K = new Uint32Array([
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
  ]);
  const S3_ENC = new TextEncoder();
  const s3Bytes = (v) => (v instanceof Uint8Array ? v : S3_ENC.encode(String(v)));
  const s3Hex = (b) => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');

  function s3Sha256(input) {
    const msg = s3Bytes(input);
    const len = msg.length;
    const blocks = Math.ceil((len + 9) / 64);
    const buf = new Uint8Array(blocks * 64);
    buf.set(msg);
    buf[len] = 0x80;
    const dv = new DataView(buf.buffer);
    const hi = Math.floor(len / 0x20000000);
    const lo = (len << 3) >>> 0;
    dv.setUint32(buf.length - 8, hi, false);
    dv.setUint32(buf.length - 4, lo, false);
    let h0 = 0x6a09e667, h1 = 0xbb67ae85, h2 = 0x3c6ef372, h3 = 0xa54ff53a;
    let h4 = 0x510e527f, h5 = 0x9b05688c, h6 = 0x1f83d9ab, h7 = 0x5be0cd19;
    const w = new Uint32Array(64);
    for (let off = 0; off < buf.length; off += 64) {
      for (let i = 0; i < 16; i++) w[i] = dv.getUint32(off + i * 4, false);
      for (let i = 16; i < 64; i++) {
        const s0 = ((w[i - 15] >>> 7) | (w[i - 15] << 25)) ^ ((w[i - 15] >>> 18) | (w[i - 15] << 14)) ^ (w[i - 15] >>> 3);
        const s1 = ((w[i - 2] >>> 17) | (w[i - 2] << 15)) ^ ((w[i - 2] >>> 19) | (w[i - 2] << 13)) ^ (w[i - 2] >>> 10);
        w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
      }
      let a = h0, b = h1, c = h2, d = h3, e = h4, f = h5, g = h6, h = h7;
      for (let i = 0; i < 64; i++) {
        const S1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7));
        const ch = (e & f) ^ (~e & g);
        const t1 = (h + S1 + ch + S3_K[i] + w[i]) >>> 0;
        const S0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10));
        const maj = (a & b) ^ (a & c) ^ (b & c);
        const t2 = (S0 + maj) >>> 0;
        h = g; g = f; f = e; e = (d + t1) >>> 0;
        d = c; c = b; b = a; a = (t1 + t2) >>> 0;
      }
      h0 = (h0 + a) >>> 0; h1 = (h1 + b) >>> 0; h2 = (h2 + c) >>> 0; h3 = (h3 + d) >>> 0;
      h4 = (h4 + e) >>> 0; h5 = (h5 + f) >>> 0; h6 = (h6 + g) >>> 0; h7 = (h7 + h) >>> 0;
    }
    const out = new Uint8Array(32);
    const odv = new DataView(out.buffer);
    odv.setUint32(0, h0, false); odv.setUint32(4, h1, false);
    odv.setUint32(8, h2, false); odv.setUint32(12, h3, false);
    odv.setUint32(16, h4, false); odv.setUint32(20, h5, false);
    odv.setUint32(24, h6, false); odv.setUint32(28, h7, false);
    return out;
  }

  function s3Hmac(key, data) {
    let k = s3Bytes(key);
    if (k.length > 64) k = s3Sha256(k);
    const pad = new Uint8Array(64);
    pad.set(k);
    const ipad = new Uint8Array(64), opad = new Uint8Array(64);
    for (let i = 0; i < 64; i++) { ipad[i] = pad[i] ^ 0x36; opad[i] = pad[i] ^ 0x5c; }
    const d = s3Bytes(data);
    const inner = new Uint8Array(64 + d.length);
    inner.set(ipad); inner.set(d, 64);
    const ih = s3Sha256(inner);
    const outer = new Uint8Array(96);
    outer.set(opad); outer.set(ih, 64);
    return s3Sha256(outer);
  }

  const s3UriEnc = (s) => {
    const bytes = S3_ENC.encode(String(s));
    let out = '';
    for (const c of bytes) {
      if ((c >= 0x41 && c <= 0x5a) || (c >= 0x61 && c <= 0x7a) || (c >= 0x30 && c <= 0x39)
        || c === 0x2d || c === 0x5f || c === 0x2e || c === 0x7e) {
        out += String.fromCharCode(c);
      } else {
        out += '%' + c.toString(16).toUpperCase().padStart(2, '0');
      }
    }
    return out;
  };
  const s3EncPath = (k) => String(k).split('/').map(s3UriEnc).join('/');

  const s3Str = (v) => (typeof v === 'string' ? v.trim() : '');

  function s3ParseCreds(body) {
    if (!body || typeof body !== 'object') return null;
    const inner = (body['storage-update'] && body['storage-update'].credentials)
      || body.credentials || body;
    if (!inner || typeof inner !== 'object') return null;
    return {
      endpoint: s3Str(inner.endpoint),
      accessKeyId: s3Str(inner['access-key-id'] || inner.accessKeyId),
      secretAccessKey: s3Str(inner['secret-access-key'] || inner.secretAccessKey),
    };
  }

  function s3ParseConfig(body) {
    if (!body || typeof body !== 'object') return null;
    const inner = (body['storage-update'] && body['storage-update'].configuration)
      || body.configuration || body;
    if (!inner || typeof inner !== 'object') return null;
    return {
      bucket: s3Str(inner['current-bucket'] || inner.currentBucket),
      region: s3Str(inner.region) || 'us-east-1',
      publicUrlBase: s3Str(inner['public-url-base'] || inner.publicUrlBase),
      service: s3Str(inner.service),
    };
  }

  const s3Ready = (creds, cfg) => !!(creds && cfg
    && creds.endpoint && creds.accessKeyId && creds.secretAccessKey && cfg.bucket);

  const s3PrefixEndpoint = (ep) => {
    const t = s3Str(ep).replace(/\/+$/, '');
    return /^https?:\/\//i.test(t) ? t : 'https://' + t;
  };

  async function s3LoadConfig() {
    try {
      const [cr, cf] = await Promise.all([
        fetch('/~/scry/storage/credentials.json'),
        fetch('/~/scry/storage/configuration.json'),
      ]);
      if (!cr.ok || !cf.ok) return null;
      const creds = s3ParseCreds(await cr.json());
      const cfg = s3ParseConfig(await cf.json());
      return s3Ready(creds, cfg) ? { creds, cfg } : null;
    } catch { return null; }
  }

  const S3_MIME = {
    mp3: 'audio/mpeg', wav: 'audio/wav', ogg: 'audio/ogg', oga: 'audio/ogg',
    opus: 'audio/opus', flac: 'audio/flac', m4a: 'audio/mp4', aac: 'audio/aac',
    weba: 'audio/webm',
    mp4: 'video/mp4', m4v: 'video/mp4', webm: 'video/webm', ogv: 'video/ogg',
    mov: 'video/quicktime', mkv: 'video/x-matroska',
    png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif',
    webp: 'image/webp', avif: 'image/avif', bmp: 'image/bmp', ico: 'image/x-icon',
    svg: 'image/svg+xml',
    pdf: 'application/pdf', zip: 'application/zip', gz: 'application/gzip',
    tar: 'application/x-tar', json: 'application/json', xml: 'application/xml',
  };
  const S3_AUDIO_EXT = new Set(['mp3', 'wav', 'ogg', 'oga', 'opus', 'flac', 'm4a', 'aac', 'weba']);
  const S3_VIDEO_EXT = new Set(['mp4', 'm4v', 'webm', 'ogv', 'mov']);
  const S3_IMAGE_EXT = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'avif', 'bmp', 'ico', 'svg']);

  function s3Ext(rel) {
    const s = String(rel || '');
    const leaf = s.slice(s.lastIndexOf('/') + 1);
    const dot = leaf.lastIndexOf('.');
    return dot > 0 ? leaf.slice(dot + 1).toLowerCase() : '';
  }

  function s3MediaKind(ext) {
    const e = String(ext || '').toLowerCase();
    if (S3_AUDIO_EXT.has(e)) return 'audio';
    if (S3_VIDEO_EXT.has(e)) return 'video';
    if (S3_IMAGE_EXT.has(e)) return 'image';
    return 'file';
  }

  function s3MimeOf(rel, fileType) {
    let t = String(fileType || '').split(';')[0].trim().toLowerCase();
    if (t === 'audio/mp3') t = 'audio/mpeg';
    if (t && t !== 'application/octet-stream') return t;
    return S3_MIME[s3Ext(rel)] || 'application/octet-stream';
  }

  function s3UploadKey(rel, mime) {
    const ok = (x) => /^[a-z0-9]{1,8}$/.test(x) ? x : '';
    const sub = String(mime || '').split('/')[1] || '';
    const ext = ok(s3Ext(rel)) || ok(sub.split(';')[0].trim().toLowerCase());
    if (typeof crypto === 'undefined' || !crypto.getRandomValues) {
      throw new Error('secure random generator unavailable for S3 upload key');
    }
    const rnd = new Uint8Array(16);
    crypto.getRandomValues(rnd);
    const id = s3Hex(rnd);
    return 'lattice/' + (ext ? id + '.' + ext : id);
  }

  function s3PublicUrl(cfg, endpoint, key) {
    const enc = s3EncPath(key);
    const base = s3Str(cfg.publicUrlBase).replace(/\/+$/, '');
    return base ? base + '/' + enc : endpoint + '/' + s3UriEnc(cfg.bucket) + '/' + enc;
  }

  function s3PresignPut({ creds, cfg, key, contentType, now }) {
    const endpoint = s3PrefixEndpoint(creds.endpoint);
    const baseUrl = endpoint + '/' + s3UriEnc(cfg.bucket) + '/' + s3EncPath(key);
    const parsed = new URL(baseUrl);
    const host = parsed.host;
    const canonicalUri = parsed.pathname;
    const d = now || new Date();
    const pad2 = (n) => String(n).padStart(2, '0');
    const dateStamp = '' + d.getUTCFullYear() + pad2(d.getUTCMonth() + 1) + pad2(d.getUTCDate());
    const amzDate = dateStamp + 'T' + pad2(d.getUTCHours()) + pad2(d.getUTCMinutes()) + pad2(d.getUTCSeconds()) + 'Z';
    const region = cfg.region || 'us-east-1';
    const isDO = host.toLowerCase().includes('digitaloceanspaces.com');
    const extra = isDO ? {
      'cache-control': 'public, max-age=3600',
      'content-type': contentType,
      'x-amz-acl': 'public-read',
    } : {};
    const signedNames = ['host', ...Object.keys(extra)].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
    const signedHeaders = signedNames.join(';');
    const scope = dateStamp + '/' + region + '/s3/aws4_request';
    const credential = creds.accessKeyId + '/' + scope;
    const qEntries = [
      ['X-Amz-Algorithm', 'AWS4-HMAC-SHA256'],
      ['X-Amz-Credential', credential],
      ['X-Amz-Date', amzDate],
      ['X-Amz-Expires', '3600'],
      ['X-Amz-SignedHeaders', signedHeaders],
    ].map(([k, v]) => [s3UriEnc(k), s3UriEnc(v)])
      .sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
    const canonicalQuery = qEntries.map(([k, v]) => k + '=' + v).join('&');
    const canonicalHeaders = signedNames.map((n) => n + ':' + (n === 'host' ? host : extra[n]).trim() + '\n').join('');
    const canonicalRequest = 'PUT\n' + canonicalUri + '\n' + canonicalQuery + '\n'
      + canonicalHeaders + '\n' + signedHeaders + '\nUNSIGNED-PAYLOAD';
    const stringToSign = 'AWS4-HMAC-SHA256\n' + amzDate + '\n' + scope + '\n' + s3Hex(s3Sha256(canonicalRequest));
    const kDate = s3Hmac('AWS4' + creds.secretAccessKey, dateStamp);
    const kRegion = s3Hmac(kDate, region);
    const kService = s3Hmac(kRegion, 's3');
    const kSigning = s3Hmac(kService, 'aws4_request');
    const sig = s3Hex(s3Hmac(kSigning, stringToSign));
    const headers = { 'Content-Type': contentType };
    if (isDO) {
      headers['Cache-Control'] = extra['cache-control'];
      headers['x-amz-acl'] = extra['x-amz-acl'];
    }
    return {
      url: baseUrl + '?' + canonicalQuery + '&X-Amz-Signature=' + sig,
      headers,
      publicUrl: s3PublicUrl(cfg, endpoint, key),
    };
  }

  const S3_MAX_BYTES = 500 * 1024 * 1024;
  function s3TimeoutMs(size) {
    const n = typeof size === 'number' && Number.isFinite(size) && size > 0 ? size : 0;
    return Math.min(3500000, Math.max(120000, Math.ceil(n / 102400) * 1000));
  }

  async function s3PutFile(file, rel, s3cfg) {
    const size = file && typeof file.size === 'number' ? file.size : null;
    if (size !== null && size > S3_MAX_BYTES) {
      throw new Error('file exceeds 500 MB upload limit');
    }
    const contentType = s3MimeOf(rel, file && file.type);
    const key = s3UploadKey(rel, contentType);
    const req = s3PresignPut({ creds: s3cfg.creds, cfg: s3cfg.cfg, key, contentType });
    const ctl = typeof AbortController !== 'undefined' ? new AbortController() : null;
    const timer = ctl ? setTimeout(() => ctl.abort(), s3TimeoutMs(size)) : 0;
    let r;
    try {
      r = await fetch(req.url, {
        method: 'PUT',
        headers: req.headers,
        body: file,
        signal: ctl ? ctl.signal : undefined,
      });
    } catch (e) {
      if (e && e.name === 'AbortError') throw new Error('S3 upload timed out');
      throw new Error('S3 upload failed (network or CORS)');
    } finally {
      if (timer) clearTimeout(timer);
    }
    if (!r.ok) {
      let detail = '';
      try { detail = (await r.text()).trim().slice(0, 160); } catch {}
      if (r.status === 413 || /quota|limit|too large/i.test(detail)) {
        throw new Error('S3 storage quota or size limit exceeded (HTTP ' + r.status + ')');
      }
      if (r.status === 401 || r.status === 403) {
        throw new Error('S3 storage rejected the upload (HTTP ' + r.status + ')');
      }
      throw new Error('S3 upload failed (HTTP ' + r.status + ')');
    }
    return {
      url: req.publicUrl,
      contentType,
      size,
      mediaKind: s3MediaKind(s3Ext(rel)),
    };
  }

  function s3FormatBytes(n) {
    if (typeof n !== 'number' || !Number.isFinite(n) || n < 0) return '';
    if (n < 1024) return n + ' B';
    if (n < 1024 * 1024) return (n / 1024).toFixed(1).replace(/\.0$/, '') + ' KB';
    if (n < 1024 * 1024 * 1024) return (n / (1024 * 1024)).toFixed(1).replace(/\.0$/, '') + ' MB';
    return (n / (1024 * 1024 * 1024)).toFixed(2).replace(/\.?0+$/, '') + ' GB';
  }

  function s3RefMarkdown({ filename, url, contentType, size, mediaKind }) {
    const cleanName = String(filename || 'file').replace(/[\r\n]+/g, ' ').trim() || 'file';
    const safeLabel = cleanName.replace(/\[/g, '(').replace(/\]/g, ')').replace(/\\/g, '/');
    const safeHeading = safeLabel.replace(/([*_`])/g, '\\$1');
    const safeUrl = String(url || '').trim().replace(/[()<>'"\s]/g, (ch) =>
      '%' + ch.charCodeAt(0).toString(16).toUpperCase().padStart(2, '0'));
    if (!/^https?:\/\//i.test(safeUrl)) throw new Error('invalid S3 public URL');
    const meta = [contentType, s3FormatBytes(size)].filter(Boolean).join(' \u00b7 ');
    const lines = ['# ' + safeHeading, ''];
    if (mediaKind === 'audio' || mediaKind === 'video' || mediaKind === 'image') {
      lines.push('![' + safeLabel + '](' + safeUrl + ')', '');
      lines.push('[Download ' + safeLabel + '](' + safeUrl + ')' + (meta ? ' \u00b7 ' + meta : ''));
    } else {
      lines.push('[Download ' + safeLabel + '](' + safeUrl + ')');
      if (meta) lines.push('', '*' + meta + '*');
    }
    return lines.join('\n') + '\n';
  }

// ── src/70-upload.js ──────────────────────────────────────────────────────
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
    const skippedNames = [];
    const usedNames = new Set();
    for (const n of nodes) if (n.page && n.path) usedNames.add(n.path);
    for (const { file, rel } of items) {
      const slash = rel.lastIndexOf('/');
      const dot = rel.lastIndexOf('.');
      const hasExt = dot > slash + 1;
      const ext = hasExt ? rel.slice(dot + 1) : '';
      const csv = hasExt && /^csv$/i.test(ext);
      const kind = csv ? 'fods' : hasExt ? extKind(ext) : null;
      if (!kind) {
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
          let c;
          if (it.s3) c = { text: it.body };
          else if (it.odt) { const L = await writerReady(it.kind); c = await (L.importOds || L.importOdt)(await it.file.arrayBuffer()); }
          else if (it.csv) c = (await writerReady('fods')).importCsv(await it.file.text());
          else c = { text: await it.file.text() };
          if (c.error || c.note) upErr.textContent += it.name + ': ' + (c.error || c.note) + '\n';
          if (c.error) { fails++; readFails++; continue; }
          payload.push({ name: it.name, type: it.kind, body: c.text || '\n' });
          if (it.s3) s3Names.add(it.name);
          upProg(done + payload.length, list.length, it.name, 'reading');
        }
        if (!payload.length) { done += part.length; continue; }
        r = await mutate(api + '/page-save-batch',
          { method: 'POST', body: JSON.stringify(payload) });
      } catch {}
      if (!r || !r.ok) {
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
        for (const it of payload) {
          pageCache.delete(it.name);
          const nd = nodes.find((n) => n.page && n.path === it.name);
          const existed = !!nd;
          if (nd) { nd.body = it.body; nd.kind = it.type; }
          else addTreeNode(it.name, it.type);
          if (!existed && s3Names.has(it.name) && typeof outsideAllow === 'function') outsideAllow(it.name);
        }
        saved += payload.length;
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

// ── src/71-latex.js ───────────────────────────────────────────────────────
  const texRust = () => (window.__TAURI__ && window.__TAURI__.core) || null;

  const texOut = (name) => name + '-web';

  const TEX_DROP = 'script,style,iframe,frame,object,embed,video,audio,source,track,form,base,meta,link,svg';
  const TEX_SRC = ['src', 'srcset', 'poster', 'action', 'formaction', 'data', 'background'];
  const texBadStyle = (val) => {
    const s = String(val || '').replace(/\/\*[\s\S]*?\*\//g, '').replace(/\\([0-9a-f]{1,6})\s?/gi, (_, h) => {
      const c = parseInt(h, 16);
      return c > 0 && c <= 0x10ffff ? String.fromCodePoint(c) : '';
    }).replace(/\\(.)/g, '$1');
    return /@import|(?:url|image-set|expression)\s*\(/i.test(s);
  };
  const texBadQuery = (v) => {
    const h = v.split('#')[0], q = h.indexOf('?');
    return q >= 0 && h.slice(q + 1) !== 'data';
  };
  function cleanTexHtml(html) {
    const t = document.createElement('template');
    t.innerHTML = html;
    t.content.querySelectorAll(TEX_DROP).forEach((e) => e.remove());
    for (const e of t.content.querySelectorAll('*')) {
      for (const a of [...e.attributes]) {
        const n = a.name.toLowerCase();
        const v = a.value.replace(/[\u0000-\u0020]/g, '').replace(/\\/g, '/');
        const abs = /^[a-z][a-z0-9+.-]*:|^\/\//i.test(v);
        const bad = n.startsWith('on')
          || n === 'ping'
          || n === 'srcset'
          || (n === 'style' && texBadStyle(a.value))
          || ((n === 'href' || n === 'xlink:href') && abs && !/^(https?|mailto):/i.test(v))
          || (TEX_SRC.includes(n) && (abs || texBadQuery(v)));
        if (bad) e.removeAttribute(a.name);
      }
    }
    return t.innerHTML;
  }

  let texProbe = null;         // last probe result, per page open

  const texBtn = () => $('texconv');

  async function refreshTexButton() {
    const b = texBtn();
    if (!b) return;
    const rust = texRust();
    const isTex = curKind === 'tex' || pkind.value === 'tex';
    if (!rust || !isTex || mode === 'know') { b.hidden = true; return; }
    b.hidden = false;
    b.textContent = 'convert to html';
    b.disabled = false;                     // never a dead control: see below
    texProbe = await probePandoc(rust);
    b.title = texProbe.available
      ? 'convert this LaTeX to a sibling html page using ' +
        (texProbe.version || 'pandoc')
      : texProbe.stale
        ? 'this desktop build predates LaTeX support (click for what to do)'
        : 'needs pandoc installed on this machine (click to find out how)';
    b.classList.toggle('needsdep', !(texProbe && texProbe.available));
  }

  async function probePandoc(rust) {
    try {
      const r = await rust.invoke('pandoc_probe');
      return r && typeof r === 'object' ? r : { available: false };
    } catch (e) {
      const msg = String((e && e.message) || e || '');
      return {
        available: false,
        stale: /not found|not allowlisted|unknown command|does not exist/i.test(msg),
        why: msg.slice(0, 200),
      };
    }
  }

  let texConvBusy = false;

  async function convertTex() {
    if (texConvBusy) return;
    texConvBusy = true;
    try { await runConvertTex(); }
    finally { texConvBusy = false; }
  }

  async function runConvertTex() {
    const rust = texRust();
    if (!rust) return;
    if (!texProbe) texProbe = await probePandoc(rust);
    if (texProbe.stale) {
      st('this desktop build has no LaTeX support yet', false);
      await askConfirm(
        'This copy of the desktop app was built before LaTeX support existed, ' +
        'so it has no converter to call. The web UI updated on its own; the ' +
        'app has to be rebuilt and reinstalled. Nothing is wrong with your ' +
        'pandoc install.', 'ok');
      return;
    }
    if (!texProbe.available) {
      st('pandoc is not installed on this machine', false);
      const go = await askConfirm(
        'Converting LaTeX needs pandoc, which is not installed. ' +
        'Open the pandoc install page?', 'open');
      if (go) rust.invoke('open_external_url', { url: 'https://pandoc.org/installing.html' });
      return;
    }
    if (!current) { st('save this page before converting', false); return; }
    const out = texOut(current);
    stWork('converting with pandoc…');
    let html = null;
    try { html = cleanTexHtml(await rust.invoke('convert_tex', { src: src.value })); }
    catch (e) {
      st('pandoc: ' + String(e && e.message ? e.message : e).slice(0, 160), false);
      return;
    }
    const body = '<!-- generated from ' + current +
      '.tex by pandoc. Edits here are lost on the next convert. -->\n' + html;
    const known = nodes.some((n) => n.page && n.path === out);
    const url = api + '/page-save?name=' + encodeURIComponent(out) + '&type=html';
    let r = await mutate(url + (known ? '' : '&new=1'), { method: 'POST', body });
    if (!known && r && r.status === 409)
      r = await mutate(url, { method: 'POST', body });
    if (!r || !r.ok) { st('could not write ' + out + await errText(r), false); return; }
    if (!known) { addTreeNode(out, 'html'); snapTree(); renderTree(); }
    bustPages(out);
    st('wrote ' + out + '.html');
  }

  if (texBtn()) texBtn().onclick = convertTex;

  let texCache = { src: null, html: null };
  let texTimer = 0;
  let texBusy = false;

  const TEX_DEBOUNCE = 400;

  function texSourceFallback(body) {
    return '<pre>' + mdEsc(body) + '</pre>';
  }

  function texPreviewHtml(body) {
    if (!texRust()) return texSourceFallback(body);
    if (texCache.src !== body) scheduleTexRender(body);
    return texCache.html === null ? texSourceFallback(body) : texCache.html;
  }

  function scheduleTexRender(body) {
    clearTimeout(texTimer);
    texTimer = setTimeout(() => { runTexRender(body); }, TEX_DEBOUNCE);
  }

  async function runTexRender(body) {
    const rust = texRust();
    if (!rust) return;
    if (texBusy) { scheduleTexRender(body); return; }
    if (!texProbe) texProbe = await probePandoc(rust);
    if (!texProbe.available) { texCache = { src: body, html: null }; return; }
    texBusy = true;
    let html = null;
    let err = null;
    try { html = cleanTexHtml(await rust.invoke('convert_tex', { src: body })); }
    catch (e) { err = String(e && e.message ? e.message : e); }
    texBusy = false;
    texCache = {
      src: body,
      html: html !== null ? html
        : '<pre style="color:#c33;white-space:pre-wrap">' +
          mdEsc(err || 'pandoc could not convert this document') + '</pre>',
    };
    if (src.value !== body) { scheduleTexRender(src.value); return; }
    paintLocal();
  }

// ── src/72-acl.js ─────────────────────────────────────────────────────────
  customElements.define('lat-acl', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<div class="aclwrap" id="aclwrap" hidden role="region" aria-label="access control">
  <div class="aclbar">
    <h2>Access &amp; sharing</h2>
    <span class="muted" id="aclsum"></span>
    <span class="grow"></span>
    <button id="aclreload" class="ico" title="reload from ship">&#8635;</button>
  </div>
  <div class="aclbody acl-page">
    <section class="aclreq aclsec" id="aclreq" hidden data-action="requests" aria-labelledby="aclreqh">
      <div class="aclsec-h">
        <h3 id="aclreqh">Edit requests <span id="aclreqn" class="aclbadge"></span></h3>
        <p class="aclnote">Ships asking to edit a page or folder you shared read-only.</p>
      </div>
      <div id="reqlist" class="aclstack"></div>
    </section>
    <section class="aclsec" aria-labelledby="aclgrph">
      <div class="aclsec-h">
        <h3 id="aclgrph">Sharing groups</h3>
        <p class="aclnote">Group ships together to share pages and folders with read or edit access.</p>
      </div>
      <div class="row aclcreate">
        <input id="aclnew" placeholder="New group name (e.g. family, team)" autocomplete="off">
        <button id="aclnewbtn">Create group</button>
      </div>
      <div id="aclgrid" class="aclstack"></div>
    </section>
    <section class="aclold aclsec" id="aclold" hidden aria-labelledby="acloldh">
      <div class="aclsec-h">
        <h3 id="acloldh">Legacy sharing groups</h3>
        <p class="aclnote">Older ship-level groups that lattice cannot edit. Your shares are already in the groups above. Remove these on the Peers page when no longer needed.</p>
      </div>
      <div id="acloldlist"></div>
    </section>
    <section class="aclpub aclsec" id="aclpub" data-action="published" aria-labelledby="aclpubh">
      <div class="aclsec-h">
        <h3 id="aclpubh">Published pages</h3>
        <p class="aclnote">Pages readable without a private grant (over Urbit or on the web).</p>
      </div>
      <div id="publist"></div>
    </section>
    <details class="aclban aclsec" id="aclbans">
      <summary class="aclban-sum">Banned ships <span id="aclbann" class="aclbadge" hidden></span></summary>
      <p class="aclnote">Banning a ship revokes all private group access and blocks future shares. Published pages remain public until unpublished.</p>
      <div class="row">
        <input id="banship" placeholder="~ship or comets" autocomplete="off" spellcheck="false">
        <button id="banadd">Ban ship</button>
      </div>
      <div id="banlist" class="chips"></div>
    </details>
  </div>
  <datalist id="aclpaths"></datalist>
</div>`;
    }
  });

  const aclOpen = () => toolOpen('access');
  const aclLoad = () => {
    if (!permsLoaded) loadPerms(); else renderAcl();
    loadBans();
    renderPublished();
    loadAsks().then(renderAsks);
  };

  function renderPublished() {
    const host = $('publist');
    if (!host) return;
    host.textContent = '';
    const note = (t) => {
      const e = document.createElement('div');
      e.className = 'aclnote';
      e.textContent = t;
      host.appendChild(e);
    };
    if (!treeShares) { note('share modes are not known yet: they come with the file tree.'); return; }
    const pages = nodes.filter((n) => n.page).sort((a, b) => a.path.localeCompare(b.path));
    const groups = [['shared over Urbit', 'shared', urbUrl], ['clearweb', 'clearweb', cwUrl]];
    let any = false;
    for (const [title, mode, addr] of groups) {
      const mine = pages.filter((n) => n.share === mode);
      if (!mine.length) continue;
      any = true;
      const h = document.createElement('h5');
      h.textContent = title + ' (' + mine.length + ')';
      host.appendChild(h);
      for (const n of mine) {
        const u = addr(n.path);
        const row = document.createElement('div');
        row.className = 'pubrow';
        row.dataset.share = mode;
        row.dataset.page = n.path;
        const tag = document.createElement('span');
        tag.className = 'acl-pill ' + (mode === 'clearweb' ? 'acl-pill-web' : 'acl-pill-urb');
        tag.textContent = mode === 'clearweb' ? 'Web' : 'Urbit';
        const b = tip(document.createElement('button'), 'Copy address');
        b.type = 'button';
        b.className = 'sbtn';
        b.innerHTML = ico('copy');
        if (!u) {
          const m = document.createElement('span');
          m.className = 'aclnote pubmeta';
          m.textContent = n.path + ': ' + urbMissing();
          b.disabled = true;
          row.append(tag, m, b);
          host.appendChild(row);
          continue;
        }
        const a = document.createElement('a');
        a.textContent = u;
        if (mode === 'clearweb') { a.href = u; a.target = '_blank'; a.rel = 'noopener'; }
        else {
          a.href = api + '?url=' + encodeURIComponent(u);
          a.onclick = (e) => {
            if (e.ctrlKey || e.metaKey || e.shiftKey || e.button) return;
            e.preventDefault();
            browseIn(api + '?url=' + encodeURIComponent(u));
          };
        }
        const info = document.createElement('div');
        info.className = 'pubmeta';
        const nm = document.createElement('div');
        nm.className = 'pubname';
        nm.textContent = n.path;
        info.append(nm, a);
        b.onclick = () => copyLink(u);
        row.append(tag, info, b);
        host.appendChild(row);
      }
    }
    if (!any) note('nothing is published. Share a page from its Sharing tab and it shows here.');
  }
  action({ id: 'published', name: 'Published pages', home: 'Ribbon › Access & groups',
    run: async () => { await aclOpen(); $('aclpub').scrollIntoView({ block: 'start' }); } });

  function aclPathOptions() {
    const dl = $('aclpaths');
    if (!dl) return;
    dl.textContent = '';
    const seen = new Set();
    for (const n of nodes) seen.add(n.path);
    for (const p of [...seen].sort()) {
      const o = document.createElement('option');
      o.value = p;
      dl.appendChild(o);
    }
  }
  function aclResolvePath(raw) {
    const v = String(raw || '').trim();
    if (!v) return '';
    if (v.startsWith('/') || !selfBase) return v;
    return selfBase + '/page/' + v.replace(/^\/+/, '');
  }
  function aclMergedGrants(g) {
    const peeks = (g.peek || []).filter((x) => !x.endsWith('/dir-index'));
    const makes = new Set(g.make || []);
    const seen = new Set();
    const out = [];
    for (const p of [...peeks, ...(g.make || [])]) {
      if (seen.has(p)) continue;
      seen.add(p);
      out.push({ path: p, edit: makes.has(p) });
    }
    return out;
  }

  function aclChips(host, items, onDel, label) {
    const row = document.createElement('div');
    row.className = 'chips';
    if (!items.length) {
      const e = document.createElement('span');
      e.className = 'aclnote';
      e.textContent = 'No members yet';
      row.appendChild(e);
    }
    for (const it of items) {
      const a = document.createElement('a');
      a.textContent = (label ? label(it) : it) + ' \u00d7';
      a.title = 'remove ' + it;
      a.onclick = () => onDel(it);
      row.appendChild(a);
    }
    host.appendChild(row);
  }

  function aclHead(g, grants) {
    const head = document.createElement('header');
    const title = document.createElement('div');
    title.className = 'aclhead-t';
    const b = document.createElement('b');
    b.textContent = g.name;
    const meta = document.createElement('span');
    meta.className = 'aclnote';
    const sm = g.ships.length ? g.ships.length + ' ship' + (g.ships.length === 1 ? '' : 's') : 'no ships';
    const gm = grants.length ? grants.length + ' shared item' + (grants.length === 1 ? '' : 's') : 'no pages shared';
    meta.textContent = sm + ' \u00b7 ' + gm;
    title.append(b, meta);
    const del = document.createElement('button');
    del.textContent = 'Delete';
    del.className = 'acl-del';
    del.onclick = async () => {
      if (!(await askDanger('delete group ' + g.name + ' and every grant it carries?', 'delete'))) return;
      const r = await busyFetch(api + '/share-group-del?name=' + encodeURIComponent(g.name),
        { method: 'POST' }).catch(() => null);
      if (!r || !r.ok) st('could not delete ' + g.name + await errText(r), false);
      loadPerms();
    };
    head.append(title, del);
    return head;
  }

  function aclShips(card, g) {
    const sec = document.createElement('div');
    sec.className = 'acl-block';
    const h = document.createElement('h4');
    h.textContent = 'Members';
    sec.appendChild(h);
    aclChips(sec, g.ships, (v) => {
      g.ships = g.ships.filter((x) => x !== v); permSave(g);
    });
    const srow = document.createElement('div');
    srow.className = 'row';
    const sin = document.createElement('input');
    sin.placeholder = '~ship';
    sin.autocomplete = 'off';
    const sadd = document.createElement('button');
    sadd.textContent = 'add ship';
    const addShip = () => {
      const v = normShip(sin.value);
      if (!v) return;
      if (!g.ships.includes(v)) { g.ships.push(v); permSave(g); }
      sin.value = '';
    };
    sadd.onclick = addShip;
    sin.onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); addShip(); } };
    srow.append(sin, sadd);
    sec.appendChild(srow);
    card.appendChild(sec);
  }

  function aclGrants(card, g, grants, disp) {
    const sec = document.createElement('div');
    sec.className = 'acl-block';
    const h = document.createElement('h4');
    h.textContent = 'Shared access';
    sec.appendChild(h);
    const list = document.createElement('div');
    list.className = 'chips acl-grants';
    if (!grants.length) {
      const e = document.createElement('span');
      e.className = 'aclnote';
      e.textContent = 'Nothing shared with this group yet. Share a page from its Sharing tab, or grant one below.';
      list.appendChild(e);
    }
    for (const gr of grants) {
      const pill = document.createElement('span');
      pill.className = 'acl-grant-chip';
      const perm = document.createElement('button');
      perm.type = 'button';
      perm.className = 'acl-perm ' + (gr.edit ? 'is-edit' : 'is-read');
      perm.textContent = gr.edit ? 'Edit' : 'Read';
      const labelName = disp(gr.path);
      perm.title = gr.edit ? 'Switch to read-only' : 'Allow editing';
      perm.setAttribute('aria-label', (gr.edit ? 'Edit access to ' : 'Read access to ') + labelName);
      perm.setAttribute('aria-pressed', String(gr.edit));
      perm.onclick = () => {
        if (gr.edit) {
          if (!g.peek.includes(gr.path)) g.peek.push(gr.path);
          g.make = g.make.filter((x) => x !== gr.path);
        } else {
          if (!g.peek.includes(gr.path)) g.peek.push(gr.path);
          if (!g.make.includes(gr.path)) g.make.push(gr.path);
        }
        permSave(g);
      };
      const a = document.createElement('a');
      a.textContent = disp(gr.path) + ' \u00d7';
      a.title = 'remove ' + gr.path;
      a.onclick = () => {
        g.peek = g.peek.filter((x) => x !== gr.path && x !== gr.path + '/dir-index');
        g.make = g.make.filter((x) => x !== gr.path);
        permSave(g);
      };
      pill.append(perm, a);
      list.appendChild(pill);
    }
    sec.appendChild(list);
    aclPathRow(sec, g);
    card.appendChild(sec);
  }

  function aclPathRow(host, g) {
    const det = document.createElement('details');
    det.className = 'acl-add';
    const sum = document.createElement('summary');
    sum.textContent = '+ Grant a page or folder';
    det.appendChild(sum);
    const prow = document.createElement('div');
    prow.className = 'row';
    const pin = document.createElement('input');
    pin.placeholder = 'Page or folder name (e.g. notes/todo)';
    pin.setAttribute('list', 'aclpaths');
    pin.autocomplete = 'off';
    const radd = document.createElement('button');
    radd.textContent = 'Add read';
    const eadd = document.createElement('button');
    eadd.textContent = 'Add edit';
    const addPath = (edit) => {
      const v = aclResolvePath(pin.value);
      if (!v) { st('enter a page or folder to grant', false); return; }
      if (!g.peek.includes(v)) g.peek.push(v);           // edit implies read
      if (edit && !g.make.includes(v)) g.make.push(v);
      permSave(g);
      pin.value = '';
    };
    radd.onclick = () => addPath(false);
    eadd.onclick = () => addPath(true);
    pin.onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); addPath(false); } };
    prow.append(pin, radd, eadd);
    det.appendChild(prow);
    host.appendChild(det);
  }

  function aclReadOnlyNote(card, g) {
    if (!(g.poke && g.poke.length) && !g.opaque) return;
    const parts = [];
    if (g.poke && g.poke.length) parts.push(g.poke.length + ' poke grant(s)');
    if (g.opaque) parts.push(g.opaque + ' advanced rule(s)');
    const det = document.createElement('details');
    det.className = 'acl-ro';
    const sum = document.createElement('summary');
    sum.className = 'aclnote';
    sum.textContent = 'Advanced ship rules: ' + parts.join(' + ') + ' (preserved automatically)';
    det.appendChild(sum);
    const m = document.createElement('div');
    m.className = 'aclnote';
    m.textContent = 'Preserved verbatim on every save. Poke grants eval power, so they stay a dojo-level act.';
    det.appendChild(m);
    if (g.poke && g.poke.length) {
      const l = document.createElement('div');
      l.className = 'aclnote';
      l.textContent = g.poke.join(', ');
      det.appendChild(l);
    }
    card.appendChild(det);
  }

  function aclCard(g, disp) {
    const card = document.createElement('div');
    card.className = 'aclcard';
    const grants = aclMergedGrants(g);
    card.appendChild(aclHead(g, grants));
    aclShips(card, g);
    aclGrants(card, g, grants, disp);
    aclReadOnlyNote(card, g);
    return card;
  }

  function renderAcl() {
    const grid = $('aclgrid');
    if (!grid) return;
    aclPathOptions();             // after a load, so selfBase is known
    grid.textContent = '';
    $('aclsum').textContent = permGroups.length
      ? permGroups.length + ' group' + (permGroups.length === 1 ? '' : 's')
      : '';
    if (!permGroups.length) {
      const e = document.createElement('div');
      e.className = 'aclempty';
      e.textContent = 'No groups yet. A group names ships and what they may read or edit.';
      grid.appendChild(e);
      return;
    }
    const allPaths = permGroups.flatMap((x) => [...x.peek.filter((p) => !p.endsWith('/dir-index')), ...x.make]);
    const disp = (v) => shortPath(v, allPaths);
    for (const g of permGroups) grid.appendChild(aclCard(g, disp));
  }
  function renderLegacy() {
    const box = $('aclold'), list = $('acloldlist');
    if (!box || !list) return;
    list.textContent = '';
    box.hidden = !permLegacy.length;
    for (const g of permLegacy) {
      const row = document.createElement('div');
      row.className = 'acloldrow';
      const what = document.createElement('span');
      what.textContent = g.name + ': ' + (g.ships.join(' ') || 'no ships') + ' can read '
        + g.roads.length + ' item' + (g.roads.length === 1 ? '' : 's');
      what.title = g.roads.join('\n');
      const a = document.createElement('a');
      a.href = g.peers;
      a.target = '_blank';
      a.rel = 'noopener';
      a.textContent = 'remove on Peers page';
      row.append(what, ' ', a);
      list.appendChild(row);
    }
  }

  let banned = [];
  let bansAutoOpened = false;
  async function loadBans() {
    try {
      const r = await fetch(api + '/banlist');
      if (!r.ok) return;
      banned = await r.json();
    } catch { return; }
    renderBans();
  }
  function renderBans() {
    const host = $('banlist');
    if (!host) return;
    host.textContent = '';
    const bn = $('aclbann');
    if (bn) { bn.textContent = String(banned.length); bn.hidden = !banned.length; }
    const det = $('aclbans');
    if (det && banned.length && !bansAutoOpened) { det.open = true; bansAutoOpened = true; }
    if (!banned.length) {
      const e = document.createElement('span');
      e.className = 'aclnote';
      e.textContent = 'No ships are banned.';
      host.appendChild(e);
      return;
    }
    for (const w of banned) {
      const a = document.createElement('a');
      a.textContent = w + ' ×';
      a.title = 'unban ' + w;
      a.onclick = async () => {
        const r = await busyFetch(api + '/unban?ship=' + encodeURIComponent(w), { method: 'POST' })
          .catch(() => null);
        if (!r || !r.ok) st('could not unban ' + w + await errText(r), false);
        else st('unbanned ' + w + ' — it holds no access until you grant it again');
        loadBans();
      };
      host.appendChild(a);
    }
  }
  $('banadd').onclick = async () => {
    const raw = $('banship').value.trim();
    if (!raw) return;
    const w = raw.toLowerCase() === 'comets' ? 'comets' : normShip(raw);
    if (!(await askDanger('ban ' + w + '? this revokes every grant it holds, and unban will not restore them', 'ban'))) return;
    const r = await busyFetch(api + '/ban?ship=' + encodeURIComponent(w), { method: 'POST' })
      .catch(() => null);
    if (!r || !r.ok) { st('could not ban ' + w + await errText(r), false); return; }
    const j = await r.json().catch(() => ({}));
    st('banned ' + w + (j.revoked ? ' — revoked from ' + j.revoked + ' group(s)' : ''));
    $('banship').value = '';
    loadBans();
    loadPerms();          // membership changed server-side. Repaint the groups
  };
  $('banship').onkeydown = (e) => {
    if (e.key === 'Enter') { e.preventDefault(); $('banadd').click(); }
  };

  $('aclreload').onclick = () => { loadPerms(); loadBans(); };
  $('aclnewbtn').onclick = async () => {
    const v = $('aclnew').value.trim();
    if (!v) return;
    await permSave({ name: v, ships: [], peek: [], make: [] });
    $('aclnew').value = '';
  };
  $('aclnew').onkeydown = (e) => {
    if (e.key === 'Enter') { e.preventDefault(); $('aclnewbtn').click(); }
  };

// ── src/73-comments.js ────────────────────────────────────────────────────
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

  function renderComments(total, {
    host = $('cmlist'), items = inbox, sum = $('cmsum'), reload = () => loadComments(true),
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

  let ibTab = null;
  let ibPickGen = 0;
  let held = [];
  let acts = [];
  const ago = (ms) => new Date(ms).toLocaleString();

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

  const actLabel = (a) => {
    if (a.kind === 'comment') return 'comment on ' + a.where;
    if (SHARE_KINDS.has(a.kind) || a.kind === 'ask') return shareLabel(a);
    const t = a.title ? ': ' + a.title : '';
    if (a.kind === 'remote') return 'reply on ' + a.host + '/' + a.where + t;
    if (a.kind === 'reply') return 'reply on ' + a.where + t;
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

  function paintUnread(n) {
    const b = $('rb-inbox');
    if (!b) return;
    if (n > 0) { b.dataset.n = n > 99 ? '99+' : String(n); b.classList.add('has-unread'); }
    else { delete b.dataset.n; b.classList.remove('has-unread'); }
    tip(b, n > 0 ? 'Inbox, ' + b.dataset.n + ' unread' : 'Inbox');
  }

  const BADGE_MS = 60000;
  let badgeAt = 0;
  async function refreshInboxBadge(now) {
    if (!now && Date.now() - badgeAt < BADGE_MS) return;
    badgeAt = Date.now();
    let d = null;
    try {
      const r = await bgFetch(api + '/notify-count');
      if (!r.ok) return;                 // a failed count is not worth reporting
      d = await r.json();
    } catch { return; }
    paintUnread((d.held || 0) + (d.unread || 0));
  }
  const refreshCommentBadge = () => refreshInboxBadge(false);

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
    if (!cmCommentsFly) loadComments(true);
  }
  $('cmreload').onclick = () => { cmCommentsLoaded = false; cmLoad(); };

// ── src/73r-access.js ─────────────────────────────────────────────────────
  const ASK_MAX = 280;                 // bytes of a note a host keeps
  const SHARE_KINDS = new Set(['share', 'reshare', 'unshare', 'asked']);
  let askPend = [];
  let askSent = [];
  async function loadAsks() {
    try {
      const r = await fetch(api + '/access-requests');
      if (!r.ok) return false;
      const d = await r.json();
      askPend = d.pending || [];
      askSent = d.sent || [];
      return true;
    } catch { return false; }
  }
  function clipNote(s) {
    const enc = new TextEncoder();
    if (enc.encode(s).length <= ASK_MAX) return s;
    let out = '';
    for (const ch of s) {
      if (enc.encode(out + ch).length > ASK_MAX) break;
      out += ch;
    }
    return out;
  }

  function askable(host, path) {
    if (!host || !path) return false;
    const mine = sharedWithMe.filter((s) => s.host === host);
    const own = mine.find((s) => s.path === path);
    if (own) return own.mode === 'read';
    const at = path.replace(/\/(code|dir-index)$/, '');
    let mode = null;
    for (const s of mine) {
      if (!swmDir(s.path)) continue;
      const d = s.path.replace(/\/dir-index$/, '');
      if (at.startsWith(d + '/')) mode = mode === 'edit' ? mode : s.mode;
    }
    return mode === 'read';
  }
  const askedAlready = (host, path) => askSent.some((a) => a.host === host && a.path === path);
  function askHere() {
    if (grubPath && grubShip && /\/page\/.+\/code$/.test(grubPath))
      return askable(grubShip, grubPath) ? { host: grubShip, path: grubPath } : null;
    if (grubPath || curFolder !== null || mode === 'know' || !current) return null;
    const lk = linkOf(current);
    return lk && lk.mode === 'read' ? { host: lk.host, path: lk.path } : null;
  }
  async function askEdit(host, path) {
    const name = sharedName(path);
    const again = askedAlready(host, path) ? ' You asked already; asking again replaces that request.' : '';
    const raw = await ask('Ask ' + host + ' for edit access to ' + name + '? A short note is optional.' + again, '', 'ask');
    if (raw === null) return false;
    st('asking ' + host + '…');
    const note = clipNote(raw.trim());
    const r = await mutate(api + '/access-request?host=' + encodeURIComponent(host)
      + '&path=' + encodeURIComponent(path), { method: 'POST', body: note });
    if (r && r.ok) {
      askSent = [{ host, path, name, note, when: Date.now() },
        ...askSent.filter((a) => !(a.host === host && a.path === path))];
      st('asked ' + host + ' for edit access to ' + name);
      return true;
    }
    let err = '';
    try { err = (await r.json()).error || ''; } catch {}
    st(err === 'too-old' ? "this host's lattice is too old to take requests"
      : r && r.status === 504 ? host + ' did not answer, so nothing was asked'
      : 'asking failed' + (err ? ': ' + err : r ? ' ' + r.status : ''), false);
    return false;
  }

  async function answerAsk(a, ok) {
    let sens = 0;
    for (let again = false; ; again = true) {
      const r = await mutate(api + '/access-answer?ship=' + encodeURIComponent(a.ship)
        + '&path=' + encodeURIComponent(a.path) + '&do=' + (ok ? 'approve' : 'deny')
        + (sens > 0 ? '&sens=' + sens : ''));
      if (ok && r && r.status === 409 && !again) {
        let j = null;
        try { j = await r.clone().json(); } catch {}
        if (j && j.sensitive > 0) {
          const what = a.kind === 'know' ? 'memory' : 'page';
          const msg = j.sensitive === 1
            ? a.name + ' is marked sensitive. Approve edit access for ' + a.ship + ' on this ' + what + ' anyway?'
            : a.name + ' includes ' + j.sensitive + ' sensitive items. Approve edit access for ' + a.ship + ' anyway?';
          if (!(await askConfirm(msg, 'approve'))) return false;
          sens = j.sensitive;
          continue;
        }
      }
      if (!r || !r.ok) { st((ok ? 'approve' : 'deny') + ' failed' + await errText(r), false); return false; }
      break;
    }
    askPend = askPend.filter((x) => !(x.ship === a.ship && x.path === a.path));
    st(ok ? a.ship + ' may now edit ' + a.name : 'declined ' + a.ship + "'s request for " + a.name);
    renderAsks();
    refreshInboxBadge(true);
    return true;
  }
  const askOf = (ship, path) => askPend.find((x) => x.ship === ship && x.path === path) || null;
  function askButtons(card, a, after) {
    for (const [label, ok] of [['approve', true], ['deny', false]]) {
      ibButton(card, label, async () => { if ((await answerAsk(a, ok)) && after) await after(); });
    }
  }
  function renderAsks() {
    const host = $('reqlist');
    if (!host) return;
    host.textContent = '';
    const sum = $('aclreqn');
    if (sum) sum.textContent = askPend.length ? String(askPend.length) : '';
    const box = $('aclreq');
    if (box) box.hidden = !askPend.length;
    if (!askPend.length) {
      const p = document.createElement('p');
      p.className = 'aclnote';
      p.textContent = 'No requests waiting.';
      host.appendChild(p);
      return;
    }
    for (const a of askPend) {
      const card = ibCard(a.ship, a.name, (e) => openOwn(a.path, e), a.note || '(no note)', a.when);
      askButtons(card, a);
      host.appendChild(card);
    }
  }
  function openOwn(path, e) {
    const m = /\/page\/(.+)\/(code|dir-index)$/.exec(path);
    if (!m) return null;
    return m[2] === 'code' ? openIn('page', m[1], { ev: e }) : pickFolder(m[1]);
  }

  const shareLabel = (a) => (a.kind === 'ask' ? 'asks to edit ' + a.title : sharedName(a.where));
  function shareOpen(a, e) {
    if (a.kind === 'ask') return toolOpen('access');
    if (a.kind === 'unshare') return null;
    if (swmDir(a.where)) return browseIn(swmRead(a.host, swmRel(a.where) + '/'));
    const kd = knowOf(a.where);
    if (kd && kd.dir) return revealSwmDir(a.host, a.where);
    return openIn('grub', a.where, { ev: e, ship: a.host });
  }

  const NOTE_SEEN = 'latNoteSeen';
  function noteOnce(key) {
    let seen = [];
    try { seen = JSON.parse(localStorage.getItem(NOTE_SEEN) || '[]'); } catch {}
    if (!Array.isArray(seen)) seen = [];
    if (seen.includes(key)) return false;
    seen.push(key);
    try { localStorage.setItem(NOTE_SEEN, JSON.stringify(seen.slice(-50))); } catch {}
    return true;
  }
  function shareNotify(j) {
    const title = j.host + ' shared ' + sharedName(j.path) + ' with you';
    const kd = knowOf(j.path);
    const body = (kd ? (kd.dir ? 'A memory folder' : 'A memory') : swmDir(j.path) ? 'A folder' : 'A page') + ', in shared with me';
    const key = j.host + ' ' + j.path + ' ' + (j.t || '');
    const desk = window.__TAURI__ && window.__TAURI__.core;
    if (desk) {
      if (noteOnce(key)) desk.invoke('notify_share', { title, body }).catch(() => {});
      return;
    }
    let on = false;
    try { on = localStorage.getItem('latNotify') === '1'; } catch {}
    const N = window.Notification;
    if (!on || !N || N.permission !== 'granted' || !noteOnce(key)) return;
    try {
      const n = new N(title, { body, tag: key });
      n.onclick = () => { window.focus(); shareOpen({ kind: 'share', host: j.host, where: j.path }); };
    } catch {}
  }

// ── src/74-orrery.js ──────────────────────────────────────────────────────
  function orreryShow() {
    const sec = $('orrsec'), el = $('orr');
    if (!sec || !el || !window.LatticeOrrery) return;
    if (curFolder || !current) {
      LatticeOrrery.unmount(el);
      sec.hidden = true;
      return;
    }
    const path = current;
    LatticeOrrery.mount(el, path, () => {
      const n = nodes.find((x) => x.path === path);
      return { title: (n && n.dname) || path.split('/').pop(), text: src.value };
    }, sec);
  }
  window.addEventListener('storage', (e) => {
    if (!e.key || e.key === 'latShowOrrery') {
      if (window.LatticeOrrery && LatticeOrrery.reset) LatticeOrrery.reset();
      orreryShow();
    }
  });

// ── src/75-move.js ────────────────────────────────────────────────────────
  const dropPruned = (j) => {
    const gone = j && Array.isArray(j.pruned) ? j.pruned : [];
    if (!gone.length) return;
    for (let i = nodes.length - 1; i >= 0; i--) if (!nodes[i].page && gone.includes(nodes[i].path)) nodes.splice(i, 1);
  };
  const moveReq = async (from, to, rn) => {
    moving++;
    const end = busy();      // the line from the click, the flush included
    try {
      await flushNoAsk();
      await waitSave();
      return await mutate(api + '/page-move?from=' + encodeURIComponent(from) +
        '&to=' + encodeURIComponent(to) + '&dname=' + encodeURIComponent((rn && rn.dname) || '') +
        (rn && rn.dnames ? '&dnames=' + encodeURIComponent(rn.dnames) : ''));
    } finally { end(); moving--; }
  };
  const remapMoved = (from, to, rn) => {
    let moved = 0;
    for (const n of nodes)
      if (n.path === from || n.path.startsWith(from + '/')) {
        if (n.page) moved++;
        n.path = to + n.path.slice(from.length);
      }
    if (to.includes('/')) addFolderNodes(to.slice(0, to.lastIndexOf('/')));
    applyDnames(rn || { name: to, dname: '', dnames: '' });
    tabsRemap('page', from, to);       // and the tabs naming them (21-tabs.js)
    if (mode !== 'know' && !grubPath && current &&
        (current === from || current.startsWith(from + '/'))) {
      const nn = to + current.slice(from.length);
      setOpen(nn, { readOnly: pname.readOnly, url: '/apps/lattice/app?name=' + encodeURIComponent(nn) });
    }
    return moved;
  };
  async function movePage(oldName, newName, rn) {
    const r = await moveReq(oldName, newName, rn);
    if (!r.ok) { st('move failed' + await errText(r), false); return false; }
    let j = null;
    if (!r.offline) { try { j = await r.clone().json(); } catch {} }
    remapMoved(oldName, newName, rn);
    dropPruned(j);
    const nd = nodes.find((n) => n.page && n.path === newName);
    if (nd) { if (j && typeof j.rev === 'number') nd.rev = j.rev; else delete nd.rev; }
    pageCache.delete(oldName);
    pageCache.delete(newName);
    pageRevs.delete(oldName);
    pageRevs.delete(newName);
    if (j && isRev(j.rev)) knowRev(newName, j.rev);
    if (j && isRev(j.rev) && mode !== 'know' && !grubPath && current === newName) curRev = j.rev;
    snapTree();
    renderTree();
    return r;
  }

  async function renameFolderTo(oldPath, rn) {
    const newPath = rn.name;
    st('renaming ' + oldPath + ' \u2192 ' + newPath + '\u2026');
    const r = await moveReq(oldPath, newPath, rn);
    if (!(r.ok || r.offline)) {
      st('rename failed' + await errText(r), false);
      return false;
    }
    dropPruned(r.ok ? await r.clone().json().catch(() => null) : null);
    const inside = (p) => !!p && (p === oldPath || p.startsWith(oldPath + '/'));
    const wasOpen = mode !== 'know' && !grubPath && inside(current);
    const moved = remapMoved(oldPath, newPath, rn);
    for (const n of nodes) if (inside(n.path) || n.path === newPath || n.path.startsWith(newPath + '/')) delete n.rev;
    for (const k of [...pageCache.keys()]) if (inside(k) || k.startsWith(newPath + '/')) pageCache.delete(k);
    for (const k of [...pageRevs.keys()]) if (inside(k) || k.startsWith(newPath + '/')) pageRevs.delete(k);
    snapTree();
    renderTree();
    st('renamed to ' + (rn.dname || newPath) +
      (r.offline ? ' offline' : '') + ' (' + moved + ' pages)');
    if (wasOpen && current) openPage(current);
    else if (inside(curFolder)) selectFolder(newPath + curFolder.slice(oldPath.length));
    return true;
  }

  async function moveFolder(oldPath) {
    const shown = displayPath(oldPath);
    let seed = shown;
    for (;;) {
      const typed = await askName('Rename folder', seed, 'Rename', true);
      if (!typed) return;
      const rn = realName(typed);
      const newPath = rn.name;
      if (newPath === oldPath && sameDnames(oldPath, rn)) return;
      if (await renameFolderTo(oldPath, rn)) return;
      seed = typed;
    }
  }

// ── src/76-outline.js ─────────────────────────────────────────────────────

  function outLinks(body, kind) {
    if (isRich(kind)) return wrX('out', body, kind);
    const html = kind === 'md' ? mdToHtml(body) : kind === 'gmi' ? gmiToHtml(body) : '';
    const out = [];
    for (const m of html.matchAll(/<a href="([^"]*)"/g)) {
      let t = mdUnesc(m[1]);
      const pg = /^\/apps\/lattice\/app\?name=([^&#]*)(?:&|$)/.exec(t);
      const kn = /^\/apps\/lattice\/app\?view=know&key=([^&#]*)$/.exec(t);
      const urb = /^\/apps\/lattice\?url=(urb(?::|%3A).*)$/i.exec(t);
      if (pg) { try { t = decodeURIComponent(pg[1]); } catch { continue; } }
      else if (kn) { try { t = decodeURIComponent(kn[1]); } catch { continue; } }
      else if (urb) { try { t = decodeURIComponent(urb[1]); } catch { continue; } }
      else if (t.startsWith('#')) continue;      // an anchor in the page itself
      if (t && !out.includes(t)) out.push(t);
    }
    return out;
  }

  function outline(body, kind) {
    const out = [];
    if (isRich(kind)) return wrX('outline', body, kind);
    if (kind !== 'md' && kind !== 'gmi') return out;
    const lines = String(body == null ? '' : body).split('\n');
    let fence = null;
    for (let i = 0; i < lines.length; i++) {
      const ln = lines[i].replace(/\r$/, '');
      if (kind === 'gmi') {
        if (ln.startsWith('```')) { fence = fence ? null : '```'; continue; }
        if (fence) continue;
      } else {
        if (fence) { if (ln.trimStart().startsWith(fence)) fence = null; continue; }
        const f = ln.match(/^\s*(```|~~~)/);
        if (f) { fence = f[1]; continue; }
      }
      const h = ln.match(kind === 'gmi' ? GMI_H : /^(#{1,6})\s+(.*)$/);
      if (h) out.push({ level: h[1].length, text: h[2].trim(), line: i + 1 });
    }
    return out;
  }

  const rpSec = (id) => document.querySelector('#rbody > [data-pane=' + id + ']');
  const NONE = '<p class="rpnone muted" hidden>Nothing here for this tab.</p>';
  rpSec('out').innerHTML = NONE + '<div id="outsec"><h3>outgoing links</h3><div id="outlist"></div></div>';
  rpSec('outline').innerHTML = NONE + '<div id="olsec"><h3>outline</h3><div id="ollist"></div></div>';
  rpSec('comments').innerHTML = NONE + `<div id="rpcmsec">
  <h3>comments on this page</h3>
  <div id="rpcmlist"></div>
  <textarea id="rpcmbody" rows="3" placeholder="Write a comment"></textarea>
  <div class="row"><span id="rpcmnote" class="muted grow"></span><button id="rpcmpost">Post</button></div>
</div>`;
  for (const id of ['back', 'hist', 'page']) rpSec(id).insertAdjacentHTML('afterbegin', NONE);

  const rpDoc = () => {
    if (activeTab && !['page', 'know', 'grub'].includes(activeTab.kind)) return null;
    if (grubPath) return { kind: 'grub', key: grubPath };
    if (curFolder !== null) return null;
    return { kind: mode === 'know' ? 'know' : 'page', key: current };
  };
  const rpApplies = (id, d) => !!d && (
    id === 'out' || id === 'outline' ? d.kind !== 'grub'
      : id === 'hist' || id === 'back' ? d.kind !== 'grub' && !!d.key
        : d.kind === 'page' && !!d.key);
  const RP_BODY = { out: 'outsec', outline: 'olsec', back: 'linksec', comments: 'rpcmsec', hist: 'histsec' };
  const rpText = () => (mode === 'know' ? 'md' : pkind.value);

  const rpLoaded = {};
  let rpTimer = 0;
  let rpForce = null;
  function rpPaint() {
    rpTimer = 0;
    const force = rpForce;
    rpForce = null;
    const d = rpDoc();
    const key = d && d.key ? d.kind + ':' + d.key : null;
    const tool = !docFront();
    rpSec('page').querySelector('.rpnone').hidden = !tool;
    rpSec('page').querySelector('lat-ctl').hidden = tool;
    for (const id of Object.keys(RP_BODY)) {
      const ok = rpApplies(id, d);
      rpSec(id).querySelector('.rpnone').hidden = ok;
      $(RP_BODY[id]).hidden = !ok;
      if (!ok || !paneShows('r', id)) continue;
      if (id === 'out') paintOut();
      else if (id === 'outline') paintOutline();
      else if (force === id || rpLoaded[id] !== key) {
        rpLoaded[id] = key;
        if (id === 'back') loadBacklinks();
        else if (id === 'hist') loadHistory();
        else loadPageComments();
      }
    }
    $('cmtrow').hidden = !(d && d.kind === 'page' && d.key && !linkOf(d.key));
    if (rpApplies('comments', d)) paintCmBox();
    if (typeof renderKnowDetails === 'function') renderKnowDetails();
  }
  function rpSoon(ms = 30) {
    clearTimeout(rpTimer);
    rpTimer = setTimeout(rpPaint, ms);
  }
  pname.addEventListener('input', () => rpSoon());
  rpHook = () => rpSoon(300);
  document.addEventListener('lat-pane', (e) => {
    if (e.detail.side !== 'r') return;
    rpForce = e.detail.id;
    rpSoon(0);
  });
  rpSoon(0);

  function paintOut() {
    const host = $('outlist');
    host.textContent = '';
    const body = isKnowView() ? knowFront(src.value).rest : src.value;
    const links = outLinks(body, rpText());
    if (!links.length) {
      host.innerHTML = '<div class="muted">no outgoing links</div>';
      return;
    }
    for (const t of links) {
      const a = document.createElement('a');
      a.className = 'olrow';
      a.textContent = t;
      const norm = t.replace(/^\/+/, '');
      const isPage = !/^[a-z][a-z0-9+.-]*:/i.test(t) && nodes.some((n) => n.page && n.path === norm);
      const isMem = !/^[a-z][a-z0-9+.-]*:/i.test(t) && !isPage && knowKeys.some((x) => x.key.replace(/^\/+/, '') === norm);
      if (isMem) {
        a.textContent = norm;
        a.href = '/apps/lattice/app?view=know&key=' + encodeURIComponent(norm);
        a.dataset.kind = 'know';
        a.title = 'memory: ' + norm;
        tabLink(a, 'know', norm);
      } else if (isPage) {
        const disp = displayPath(norm);
        a.textContent = disp;
        if (disp !== norm) a.title = norm;
        a.href = '/apps/lattice/app?name=' + encodeURIComponent(norm);
        tabLink(a, 'page', norm);
      } else if (/^[a-z][a-z0-9+.-]*:/i.test(t) || t.startsWith('/')) {
        a.href = t.startsWith('urb://') ? '/apps/lattice?url=' + encodeURIComponent(t) : t;
        if (/^https?:/i.test(t)) { a.target = '_blank'; a.rel = 'noopener noreferrer'; }
      } else {
        a.href = '/apps/lattice/app?name=' + encodeURIComponent(t);
        a.classList.add('muted');
        a.title = t + ' does not exist yet';
        tabLink(a, 'page', t);
      }
      host.append(a);
    }
  }

  function paintOutline() {
    const host = $('ollist');
    host.textContent = '';
    const fm = isKnowView() ? knowFront(src.value) : { rest: src.value, lines: 0 };
    const hs = outline(fm.rest, rpText()).map((h) => ({ ...h, line: h.line + fm.lines }));
    if (!hs.length) {
      host.innerHTML = '<div class="muted">no headings</div>';
      return;
    }
    hs.forEach((h, i) => {
      const a = document.createElement('a');
      a.className = 'olrow';
      a.href = '#';
      a.style.paddingLeft = (h.level - 1) * 12 + 'px';
      a.textContent = h.text || '(untitled)';
      a.onclick = (e) => { e.preventDefault(); goHeading(h.line, i); };
      host.append(a);
    });
  }
  function goHeading(line, idx) {
    if ($('ws').classList.contains('vp')) {
      if (prev && prev.contentWindow) prev.contentWindow.postMessage({ latHeading: idx }, '*');
      return;
    }
    if (wr) { if (wr.heading) wr.heading(idx); return; }
    const lines = src.value.split('\n');
    let off = 0;
    for (let i = 0; i < line - 1 && i < lines.length; i++) off += lines[i].length + 1;
    src.focus();
    src.setSelectionRange(off, off);
    const lh = parseFloat(getComputedStyle(src).lineHeight) || 20;
    src.scrollTop = Math.max(0, (line - 1) * lh - src.clientHeight / 3);
    sync();
  }

  async function loadPageComments() {
    const host = $('rpcmlist');
    const want = current;
    paintCmBox();
    host.className = 'muted';
    host.textContent = 'loading…';
    let d = null;
    try {
      const r = await busyFetch(api + '/comments-inbox', undefined, 'rp:comments', $('rpane'));
      if (!r.ok) { host.textContent = ''; st('comments failed' + await errText(r), false); return; }
      d = await r.json();
    } catch { host.textContent = ''; st('comments failed', false); return; }
    if (current !== want) return;
    const items = (d.items || []).filter((c) => c.page === want);
    renderComments(items.length, {
      host, items, sum: null, pageLink: false,
      reload: () => { rpForce = 'comments'; rpSoon(0); },
      empty: 'No comments on this page.',
    });
  }
  function paintCmBox() {
    const off = cmtFor !== current || cmtOn !== true;
    $('rpcmbody').disabled = off;
    $('rpcmpost').disabled = off;
    $('rpcmnote').textContent = cmtFor === current && cmtOn === false
      ? 'Comments are off for this page. Switch them on in the Sharing tab.' : '';
  }
  $('rpcmpost').onclick = async () => {
    const page = current;
    const body = $('rpcmbody').value.trim();
    if (!page || !body) return;
    $('rpcmpost').disabled = true;
    const r = await busyFetch(api + '/comment?page=' + encodeURIComponent(page), {
      method: 'POST', redirect: 'manual',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
      body: 'body=' + encodeURIComponent(body),
    }, null, $('rpane')).catch(() => null);
    $('rpcmpost').disabled = false;
    if (!r || !(r.ok || r.type === 'opaqueredirect')) { st('comment failed' + await errText(r), false); return; }
    if (current === page) $('rpcmbody').value = '';
    st('comment posted');
    setTimeout(() => { if (current === page) { rpForce = 'comments'; rpSoon(0); } }, 1500);
  };

// ── src/77-history.js ─────────────────────────────────────────────────────
  customElements.define('lat-history', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<style>
#histlist.chips { flex-direction: column; flex-wrap: nowrap; }
#histlist a { display: flex; flex-wrap: wrap; align-items: baseline; gap: 3px 6px; border-radius: 7px; padding: 5px 9px; }
#histlist .hist-when { font-weight: 500; }
#histlist .hist-meta { font-size: .74rem; color: var(--muted); overflow-wrap: anywhere; }
</style>
<div id="histsec" hidden>
  <h3 id="histh">history</h3>
  <div id="histview" class="row" hidden>
    <button id="hrestore">restore</button>
    <button id="hback">back to latest</button>
  </div>
  <div id="histlist" class="chips"></div>
</div>`;
    }
  });
  customElements.define('lat-links', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<div id="linksec" hidden>
  <h3 id="linkh">linked from</h3>
  <div id="linklist" class="chips"></div>
  <div id="klinksec" hidden>
    <h3 id="klinkh">memories</h3>
    <div id="klinklist" class="chips"></div>
  </div>
</div>`;
    }
  });

  const linkList = $('linklist'), klinkSec = $('klinksec'), klinkList = $('klinklist');
  async function loadBacklinks() {
    linkList.textContent = '';
    klinkList.textContent = '';
    klinkSec.hidden = true;
    if (!current) return;
    const want = current, wantMode = mode;
    let j = null;
    try {
      const url = wantMode === 'know'
        ? api + '/know-backlinks?key=' + encodeURIComponent(want)
        : api + '/page-backlinks?name=' + encodeURIComponent(want);
      const r = await busyFetch(url, undefined, 'rp:back', $('rpane'));
      if (!r.ok) return;
      j = await r.json();
    } catch { return; }
    if (current !== want || mode !== wantMode) return;
    const pages = (j.links || []).filter((p) => wantMode === 'know' || p !== want);
    const mems = (j.memories || []).map((k) => String(k).replace(/^\/+/, ''))
      .filter((k) => k && (wantMode !== 'know' || k !== want));
    if (!pages.length && !mems.length) {
      const d = document.createElement('div');
      d.className = 'muted';
      d.textContent = 'nothing links here yet';
      linkList.appendChild(d);
      return;
    }
    for (const pth of pages) {
      const a = document.createElement('a');
      const disp = displayPath(pth);
      a.textContent = disp;
      if (disp !== pth) a.title = pth;
      a.href = '/apps/lattice/app?name=' + encodeURIComponent(pth);
      tabLink(a, 'page', pth);
      linkList.appendChild(a);
    }
    if (mems.length) {
      klinkSec.hidden = false;
      for (const k of mems) {
        const a = document.createElement('a');
        a.textContent = k;
        a.dataset.kind = 'know';
        a.href = '/apps/lattice/app?view=know&key=' + encodeURIComponent(k);
        tabLink(a, 'know', k);
        klinkList.appendChild(a);
      }
    }
  }

  function resetPanels() {
    histView.hidden = true;
    rpSoon();
  }

  const histList = $('histlist'), histView = $('histview');
  let revKind = null;
  const exitRev = () => {
    viewingRev = null;
    revKind = null;
    src.readOnly = false;
    histView.hidden = true;
  };
  const HIST_OP_LABELS = {
    create: 'created',
    save: 'saved',
    'conflict-save': 'conflict save',
    'remote-save': 'remote edit',
    move: 'moved',
    'link-rewrite': 'links updated',
    verify: 'verified',
    supersede: 'superseded',
    tag: 'tagged',
    untag: 'untagged',
    restore: 'restored',
    keep: 'kept',
    import: 'imported',
  };
  function formatHistAttribution(v) {
    const parts = [];
    const writer = v && typeof v.writer === 'string' ? v.writer.trim() : '';
    const wkind = v && typeof v.writer_kind === 'string' ? v.writer_kind.trim() : '';
    const op = v && typeof v.op === 'string' ? v.op.trim() : '';
    if (writer) {
      if (wkind === 'owner' || (!wkind && writer === 'owner')) parts.push('you');
      else if (wkind === 'agent') parts.push(writer + ' (agent)');
      else parts.push(writer);
    }
    if (op) parts.push(HIST_OP_LABELS[op] || op);
    return {
      text: parts.join(' \u00b7 '),
      writer,
      writerKind: wkind,
      op,
    };
  }
  async function loadHistory() {
    histList.textContent = '';
    if (!current) return;
    const want = current;
    let j = null;
    try {
      const r = await busyFetch(mode === 'know'
        ? api + '/know-history?key=' + encodeURIComponent(want)
        : api + '/page-history?name=' + encodeURIComponent(want), undefined, 'rp:hist', $('rpane'));
      if (!r.ok) return;
      j = await r.json();
    } catch { return; }
    if (current !== want) return;
    const revs = j.revisions || [];
    if (revs.length < 2) {               // a single revision is just "now"
      const d = document.createElement('div');
      d.className = 'muted';
      d.textContent = 'no history yet';
      histList.appendChild(d);
      return;
    }
    for (const v of revs.slice(0, 30)) {
      const a = document.createElement('a');
      const m = /^~(\d+)\.(\d+)\.(\d+)\.\.(\d+)\.(\d+)\.(\d+)/.exec(v.updated || '');
      const when = m && new Date(Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5], +m[6]));
      const label = when && when.toLocaleString(undefined,
        { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', hour12: false });
      const whenText = label || ('rev ' + v.rev);
      const attr = formatHistAttribution(v);
      const wh = document.createElement('span');
      wh.className = 'hist-when';
      wh.textContent = whenText;
      a.appendChild(wh);
      if (attr.text) {
        const meta = document.createElement('span');
        meta.className = 'hist-meta';
        meta.textContent = attr.text;
        a.appendChild(meta);
        if (attr.writer) a.dataset.writer = attr.writer;
        if (attr.writerKind) a.dataset.writerKind = attr.writerKind;
        if (attr.op) a.dataset.op = attr.op;
      }
      const fullLbl = attr.text ? whenText + ' \u00b7 ' + attr.text : whenText;
      a.title = 'rev ' + v.rev + ' \u00b7 ' + fullLbl;
      a.dataset.rev = v.rev;
      a.className = v.rev === viewingRev ? 'on' : '';
      a.onclick = () => openRev(v.rev, fullLbl);
      histList.appendChild(a);
    }
  }
  async function openRev(rev, lbl) {
    if (!(await guardDirty())) return;
    const want = current, wasMode = mode, my = openNext();
    if (!want) return;
    let d = null;
    try {
      const r = await busyFetch(wasMode === 'know'
        ? api + '/know-read-at?key=' + encodeURIComponent(want) + '&rev=' + rev
        : api + '/page-source-at?name=' + encodeURIComponent(want) + '&rev=' + rev);
      if (my !== openSeq || current !== want || mode !== wasMode) return;
      if (!r.ok) {
        st('revision load failed' + await errText(r), false);
        if (r.status === 404) loadHistory();
        return;
      }
      d = await r.json();
    } catch {
      if (my === openSeq && current === want && mode === wasMode) st('revision load failed (network)', false);
      return;
    }
    if (my !== openSeq || current !== want || mode !== wasMode) return;
    viewingRev = rev;
    revKind = wasMode === 'know' ? null : (d.kind === 'index' ? 'md' : d.kind);
    dirty = false;
    src.value = d.body;
    src.readOnly = true;
    render(); sync();
    histView.hidden = false;
    for (const a of histList.children)
      a.className = +a.dataset.rev === rev ? 'on' : '';
    st('viewing ' + (lbl || 'an earlier version') + ' \u00b7 read-only');
    if (wasMode !== 'know' && CONTENT()) refreshPreview();
  }
  $('hback').onclick = () => {
    exitRev();
    if (mode === 'know') openKnow(current); else openPage(current);
  };
  $('hrestore').onclick = async () => {
    if (viewingRev === null) return;
    const rev = viewingRev;
    if (mode === 'know') {
      exitRev();
      const r = await mutate(api + '/know-restore-rev?key=' + encodeURIComponent(current) +
        '&rev=' + rev);
      if (!r.ok) { st('restore failed' + await errText(r), false); return; }
      knowGen++;
      await openKnow(current);   // repaints body + tags from the restored entry
      st('restored that version as the newest revision');
      loadHistory();
      return;
    }
    const kind = revKind;
    exitRev();
    dirty = true;          // the historical body is now an unsaved local edit
    await save(kind);      // under the revision's OWN kind, not the current select
    if (!dirty) st('restored that version as the newest revision');
    loadHistory();
  };

  async function renameKnowTo(from, newName) {
    const r = await mutate(api + '/know-move?from=' + encodeURIComponent(from) +
      '&to=' + encodeURIComponent(newName));
    if (!(r.ok || r.offline)) {
      st('rename failed' + await errText(r), false);
      return false;
    }
    knowGen++;
    const k = knowKeys.find((x) => x.key.replace(/^\//, '') === from);
    if (k) k.key = newName;
    tabsRemap('know', from, newName);
    if (mode === 'know' && current === from) setOpen(newName, { readOnly: true });
    renderKnowChips();
    renderKnowTree();
    st('renamed to ' + newName);
    return true;
  }

  $('mv').onclick = async () => {
    if (viewingRev !== null) { st('viewing rev ' + viewingRev + ' — use restore', false); return; }
    if (curFolder) { moveFolder(curFolder); return; }
    if (nameable()) { nameFirst(); return; }
    if (!current) { st('open something first', false); return; }
    if (mode !== 'know') { askMovePage(current); return; }
    let seed = current;
    for (;;) {
      const typed = await askName('Rename memory', seed, 'Rename', true);
      if (!typed) return;
      const newName = realName(typed).name;
      if (newName === current) return;
      if (await renameKnowTo(current, newName)) return;
      seed = newName;
    }
  };
  const nameable = () => !current && mode !== 'know' && !grubPath && docFront() && !pname.readOnly;
  async function nameFirstApply(t, rn) {
    await savesSettled(false);
    if (activeTab === t && pageHere()) {
      if (current === null) {
        drawnNames.delete(pname.value.trim());
        newRn = rn;
        if (t) t.startRn = rn;
        setOpen(null, { shown: rn.name });
        if (t.start) {
          t.start = rn.name;
          history.replaceState(null, '', '/apps/lattice/app?name=' + encodeURIComponent(rn.name));
        }
        tabsChanged();
        st('named ' + (rn.dname || rn.name));
      } else if (rn.name !== current || !sameDnames(current, rn)) {
        const mv = await movePage(current, rn.name, rn);
        if (mv) st('renamed to ' + (rn.dname || rn.name) + (mv.offline ? ' offline' : ''));
      }
    }
    if (dirty && activeTab === t) autosave();
  }
  async function nameFirst() {
    const t = activeTab;
    clearTimeout(autoTimer);
    const curVal = pname.value.trim();
    const typed = await askName('Document title', curVal ? displayPath(curVal) : '', 'Rename', true);
    if (typed) {
      await nameFirstApply(t, realName(typed));
      return;
    }
    if (dirty && activeTab === t) autosave();
  }
  async function askMovePage(from) {
    const shown = displayPath(from);
    let seed = shown;
    for (;;) {
      const typed = await askName('Rename document', seed, 'Rename', true);
      if (!typed) return;
      const rn = realName(typed);
      const newName = rn.name;
      if (newName === from && sameDnames(from, rn)) return;
      const mv = await movePage(from, newName, rn);
      if (mv) {
        const sameDir = (from.includes('/') ? from.slice(0, from.lastIndexOf('/')) : '')
          === (newName.includes('/') ? newName.slice(0, newName.lastIndexOf('/')) : '');
        st((sameDir ? 'renamed to ' : 'moved to ') + (rn.dname || newName) + (mv.offline ? ' offline' : ''));
        if (mode !== 'know' && !grubPath && (current === from || current === newName))
          openPage(newName);
        return;
      }
      seed = typed;
    }
  }

// ── src/78-export.js ──────────────────────────────────────────────────────
  function vaultHook() {
    if (!window.LatticeVault) return;
    LatticeVault.configure({
      status: (m, ok) => st(m, ok),
      isDegraded: () => degraded || !!offCount,
    });
    if (window.__TAURI__) {
      window.__latticeBackup = (id) => LatticeVault.exportVault(id);
      const pend = new URLSearchParams(location.search).get('backup');
      if (pend) {
        const q = new URLSearchParams(location.search);
        q.delete('backup');
        const rest = q.toString();
        history.replaceState(history.state, '',
          location.pathname + (rest ? '?' + rest : '') + location.hash);
        setTimeout(() => window.__latticeBackup(pend), 3000);
      }
    }
  }

// ── src/78-pdf.js ─────────────────────────────────────────────────────────
  let pdfLoad = null;
  const pdfReady = () => (window.LatPdf ? Promise.resolve(window.LatPdf)
    : pdfLoad || (pdfLoad = new Promise((ok, no) => {
      const s = document.createElement('script');
      const fail = () => { pdfLoad = null; s.remove(); no(new Error('could not load the PDF export')); };
      s.src = '/apps/lattice/app/pdf.js?h=' + PDF_H;
      s.onload = () => (window.LatPdf ? ok(window.LatPdf) : fail());
      s.onerror = fail;
      document.head.append(s);
    })));
  const PDF_KINDS = ['md', 'gmi', 'html', 'text', 'tex', 'fodt', 'fods', 'geojson', 'scad', 'js', 'css', 'hoon'];
  async function pdfBody(kind, body, name) {
    if (kind === 'md') {
      mdOutside = outsideOn(name);
      try { return { html: mdToHtml(body) }; } finally { mdOutside = false; }
    }
    if (kind === 'gmi') return { html: gmiToHtml(body) };
    if (kind === 'text') return { html: '<pre class="text">' + mdEsc(body) + '</pre>' };
    if (kind === 'html') return { html: body, doc: true };
    if (isRich(kind)) {
      const W = await writerReady(kind);
      const h = W.render(body, true);
      if (!h) throw new Error('this document cannot be shown');
      return { html: h, doc: true, writer: true };
    }
    if (kind === 'tex') {
      const rust = texRust();
      if (rust) {
        try { return { html: cleanTexHtml(await rust.invoke('convert_tex', { src: body })) }; } catch {}
      }
      return { html: '<pre class="code">' + mdEsc(body) + '</pre>' };
    }
    const lang = LMAP[kind];
    const g = window.Prism && lang && Prism.languages[lang];
    let code = '';
    if (g && body.length <= 200000) { try { code = Prism.highlight(body, g, lang); } catch {} }
    return { html: '<pre class="code language-' + lang + '">' + (code || mdEsc(body)) + '</pre>' };
  }
  async function exportPdf(name, kind, body) {
    if (!PDF_KINDS.includes(kind)) { st('no PDF for a ' + kind + ' page', false); return; }
    stWork('preparing PDF…');
    try {
      const r = await pdfBody(kind, body, name);
      const P = await pdfReady();
      const out = await P.save(Object.assign(r, { title: String(name).split('/').pop() || 'page', outside: outsideOn(name) }));
      st(out.path ? 'saved ' + out.path : out.cancelled ? 'PDF not saved' : 'PDF ready to print');
    } catch (e) {
      st('PDF: ' + String(e && e.message ? e.message : e).slice(0, 160), false);
    }
  }
  function exportOpenPdf() {
    if (!current || grubPath || curFolder !== null) return;
    writerSync();
    exportPdf(current, mode === 'know' ? 'md' : (pkind.value || 'md'), src.value);
  }
  async function exportPagePdf(name) {
    if (name === current && mode !== 'know' && !grubPath) { exportOpenPdf(); return; }
    stWork('preparing PDF…');
    let d = null;
    try {
      const r = await fetch(api + '/page-source?name=' + encodeURIComponent(name));
      d = r.ok ? await r.json() : null;
    } catch {}
    if (!d || typeof d.body !== 'string') { st('could not read ' + name, false); return; }
    exportPdf(name, d.kind || 'md', d.body);
  }

// ── src/79-search.js ──────────────────────────────────────────────────────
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

  let qScopes = null;          // path -> 'private' | 'urbit' | 'clearweb'
  let qKnow = [];              // [{key, body}]
  let qKnowFailed = false;     // /know-all never answered this visit
  let qLoading = null;         // in-flight load, shared
  let qAt = '';                // both beacons when both last loaded (bothAt)
  let qCtxAttempts = 0;
  let qResults = [];
  let qRows = [];
  let qSel = -1;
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
    qAt = qScopes && !qKnowFailed ? at : '';
  }

  const qCount = (hay, needle) => needle ? hay.split(needle).length - 1 : 0;
  const qSnip = (body, at, len) => {
    const from = Math.max(0, at - 40);
    const to = Math.min(body.length, at + len + 40);
    return (from ? '…' : '') + body.slice(from, to).replace(/\s+/g, ' ') + (to < body.length ? '…' : '');
  };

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

  function qScan(q) {
    const out = [];
    let skipped = 0;
    for (const n of nodes) {
      if (!n.page) continue;
      if (typeof n.body !== 'string') { skipped += 1; continue; }
      const h = qHit(n.path, searchText(n.kind, n.body, n.path), q, (qScopes && qScopes.get(n.path)) || 'unknown', false, displayPath(n.path));
      if (h) out.push(h);
    }
    for (const k of qKnow) {
      const h = qHit(String(k.key || '').replace(/^\/+/, ''),
        String(k.body || ''), q, 'knowledge', true);
      if (h) out.push(h);
    }
    out.sort((a, b) => (b.inPath - a.inPath) || (b.hits - a.hits) || a.key.localeCompare(b.key));
    return { out, skipped };
  }

  const qOpenResult = (h, ev) => openIn(h.know ? 'know' : 'page', h.key, { ev });

  function qHighlight() {
    qRows.forEach((a, i) => { a.style.background = i === qSel ? 'var(--surface)' : ''; });
  }

  function qPaint(host, sum, out, skipped) {
    const parts = [];
    if (out.length) parts.push(out.length + ' result' + (out.length === 1 ? '' : 's'));
    if (skipped) parts.push(skipped + ' large page(s) not scanned');
    if (qKnowFailed) parts.push('memories not searched');
    sum.textContent = parts.join(' · ');
    host.textContent = '';
    qSel = -1;
    qRows = [];
    if (!out.length) {
      qResults = [];
      host.className = 'aclempty';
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
    if (!qScopes && qCtxAttempts < 2) {
      host.className = 'aclempty';
      host.textContent = 'searching\u2026';
      const end = busy(null, $('lpane'));
      try { await qLoadContext(); } finally { end(); }
      if (mine !== qSeq) return;
    }
    const { out, skipped } = qScan(q);
    qPaint(host, sum, out, skipped);
  }

  const qPrime = () => {
    if (streamLive && qAt && qAt === bothAt()) return;
    qScopes = null;                          // refresh exposure
    qCtxAttempts = 0;                        // this visit gets its own retry
    qLoadContext();
  };
  document.addEventListener('lat-pane', (e) => {
    if (e.detail.side === 'l' && e.detail.id === 'search') qPrime();
  });
  const qOpen = () => {
    paneOpen('l', true);
    paneTab('l', 'search');
    const i = $('qinput');
    i.focus();
    i.select();
  };

  let qTimer = null;
  $('qinput').oninput = () => {
    clearTimeout(qTimer);
    const v = $('qinput').value;
    qTimer = setTimeout(() => runSearch(v), 80);
  };
  $('qinput').onkeydown = (e) => {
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

  window.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      e.stopPropagation();
      qOpen();
    }
  }, true);

// ── src/80-conflicts.js ───────────────────────────────────────────────────
  customElements.define('lat-conflicts', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<div class="aclwrap" id="cfwrap" hidden role="region" aria-label="sync conflicts">
  <div class="aclbar">
    <h2>Conflicts</h2>
    <span class="muted" id="cfsum"></span>
    <span class="grow"></span>
  </div>
  <div class="aclbody">
    <p class="aclnote">Each of these is a version that lost a sync race: your
    save went through, and the version it replaced was kept here so nothing was
    destroyed. Open one to read it next to the live page, then remove it when
    you have what you need. Removing is just deleting that conflicts/ page.</p>
    <div id="cflist"></div>
  </div>
</div>`;
    }
  });

  const cfOriginal = (path) => {
    const m = path.match(/^conflicts\/(.+)-rev\d+$/);
    return m ? m[1].replace(/-/g, '/') : null;
  };
  const cfList = () => {
    const out = [];
    for (const n of nodes)
      if (n.page && n.path.startsWith('conflicts/')) out.push(n.path);
    return out.sort();
  };

  function renderConfBadge() {
    const b = $('rb-conflicts');
    if (!b) return;
    const n = cfList().length;
    b.hidden = n === 0;
    if (n) b.dataset.n = n > 99 ? '99+' : String(n);
    else delete b.dataset.n;
  }

  function renderConflicts() {
    const host = $('cflist');
    const sum = $('cfsum');
    if (!host) return;
    host.textContent = '';
    const list = cfList();
    sum.textContent = list.length ? list.length + ' to resolve' : '';
    if (!list.length) {
      const e = document.createElement('div');
      e.className = 'aclempty';
      e.textContent = 'No unresolved conflicts.';
      host.appendChild(e);
      return;
    }
    for (const path of list) {
      const card = document.createElement('div');
      card.className = 'aclcard';
      const head = document.createElement('header');

      const nm = document.createElement('b');
      nm.textContent = path;                       // textContent: names are content
      head.appendChild(nm);

      const orig = cfOriginal(path);
      if (orig && hasNode(orig)) {
        const live = document.createElement('a');
        live.textContent = 'open live (' + orig + ')';
        live.title = 'open the page this conflicted with';
        live.style.cursor = 'pointer';
        live.onclick = (e) => openIn('page', orig, { ev: e });
        head.appendChild(live);
      }

      const view = document.createElement('button');
      view.textContent = 'read it';
      view.onclick = (e) => openIn('page', path, { ev: e });
      head.appendChild(view);

      const del = document.createElement('button');
      del.textContent = 'resolve (delete)';
      del.className = 'acl-del';
      del.onclick = async () => {
        if (!(await deletePath(path, false, 'Read it first if you need its text.'))) return;
        renderConflicts();
        renderConfBadge();
      };
      head.appendChild(del);
      card.appendChild(head);
      host.appendChild(card);
    }
  }

// ── src/85-layout.js ──────────────────────────────────────────────────────
  const ws = $('ws');
  if (!('appWrap' in localStorage)) localStorage.appWrap = '1';
  const applyToggles = () => {
    paintPanes();   // the side panes and their corner toggles (13-frame.js)
    ws.classList.toggle('wrap', localStorage.appWrap === '1');
    applyRead();
    if (window.latVimSetInd) window.latVimSetInd();
  };
  const flip = (k) => { localStorage[k] = localStorage[k] === '1' ? '0' : '1'; applyToggles(); };
  try { applyToggles(); } catch (e) { console.error('[lattice] layout init failed', e); }
  window.addEventListener('storage', (e) => {
    if (!e.key || e.key === 'appWrap') try { applyToggles(); } catch {}
  });

  try { localStorage.removeItem('appMv'); localStorage.removeItem('appFull'); } catch {}

  {
    let panes = {};
    try { panes = JSON.parse(localStorage.appPanes || '{}'); } catch {}
    const applyPanes = () => {
      ws.style.setProperty('--wtree', panes.tree ? panes.tree + 'px' : '');
      ws.style.setProperty('--wctl', panes.ctl ? panes.ctl + 'px' : '');
    };
    applyPanes();
    const lim = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
    const wire = (id, key, drag) => {
      const h = $(id);
      let lastTap = 0;
      h.addEventListener('pointerdown', (e) => {
        e.preventDefault();
        h.setPointerCapture(e.pointerId);
        h.classList.add('drag');
        const x0 = e.clientX;
        let moved = false;
        const move = (ev) => {
          if (!moved && Math.abs(ev.clientX - x0) <= 3) return;   // tap jitter
          moved = true;
          drag(ev.clientX);
          applyPanes();
        };
        const up = () => {
          h.removeEventListener('pointermove', move);
          h.classList.remove('drag');
          if (!moved && Date.now() - lastTap < 450) { delete panes[key]; applyPanes(); }
          lastTap = moved ? 0 : Date.now();
          try { localStorage.appPanes = JSON.stringify(panes); } catch {}
        };
        h.addEventListener('pointermove', move);
        h.addEventListener('pointerup', up, { once: true });
      });
    };
    wire('ph1', 'tree', (x) => {
      panes.tree = Math.round(lim(x - $('ribbon').getBoundingClientRect().right, 130, 480));
    });
    wire('ph3', 'ctl', (x) => { panes.ctl = Math.round(lim(innerWidth - x, 190, 520)); });
  }

  {
    const q = location.search.match(/[?&]diag=([01])/);
    try { if (q) localStorage.latDiag = q[1]; } catch {}
    let diag = false;
    try { diag = localStorage.latDiag === '1'; } catch {}
    if (diag) {
      const d = document.createElement('div');
      d.style.cssText = 'position:fixed;left:0;right:0;bottom:0;z-index:99;'
        + 'font:11px/1.3 ui-monospace,monospace;background:#000d;color:#0f0;'
        + 'padding:4px 6px;pointer-events:none;white-space:pre-wrap';
      document.body.append(d);
      const name = (el) => el === document.scrollingElement ? 'ROOT'
        : el.tagName.toLowerCase() + (el.id ? '#' + el.id : '')
          + (typeof el.className === 'string' && el.className.trim() ? '.' + el.className.trim().split(/\s+/)[0] : '');
      const scrollers = () => [document.scrollingElement, ...[...document.querySelectorAll('*')]
        .filter((el) => el.offsetParent !== null && /(auto|scroll)/.test(getComputedStyle(el).overflowY))];
      let before = [];
      const show = (moved) => {
        const can = scrollers().filter((el) => el.scrollHeight > el.clientHeight)
          .map((el) => `${name(el)} ${el.scrollTop.toFixed(2)}/${el.scrollHeight - el.clientHeight}`
            + ` h=${el.getBoundingClientRect().height.toFixed(2)}`);
        d.textContent = `last swipe moved: ${moved}\nscrollers (at/max): ${can.join(', ') || 'none'}`
          + `\ninner=${innerHeight} vv=${window.visualViewport ? visualViewport.height.toFixed(1) : '-'}`
          + ` ${navigator.userAgent.replace(/^.*Chrome\//, 'Chrome/').split(' ')[0]}`;
      };
      addEventListener('touchstart', () => { before = scrollers().map((el) => [el, el.scrollTop]); },
        { passive: true, capture: true });
      addEventListener('touchend', () => setTimeout(() => {
        const moved = before.filter(([el, t]) => el.scrollTop !== t)
          .map(([el, t]) => `${name(el)} ${(el.scrollTop - t).toFixed(2)}`);
        show(moved.join(', ') || 'nothing');
      }, 800), { passive: true, capture: true });
      show('(no swipe yet)');
    }
  }

// ── src/90-sync.js ────────────────────────────────────────────────────────
  async function refreshOpen() {
    if (!current || curFolder || document.hidden || viewingRev !== null) return;
    if (wrLive() && wr.editing && wr.editing()) return;
    if (dirty && (mode === 'know' || wrLive() || casHold.has(current))) return;
    const wasCurrent = current, wasMode = mode;
    const shown = src.value;
    if (await offGet(mode === 'know' ? 'know:' + current : current)) return;
    const url = mode === 'know'
      ? api + '/know-read?key=' + encodeURIComponent(current)
      : api + '/page-source?name=' + encodeURIComponent(current);
    let d = null;
    let notFound = false;
    try {
      const r = await fetch(url);
      if (r.status === 404) notFound = true;
      else if (!r.ok) return;
      else d = await r.json();
    } catch { return; }
    if (current !== wasCurrent || mode !== wasMode) return;
    if (curFolder || viewingRev !== null || (wrLive() && wr.editing && wr.editing())) return;
    if (dirty) { if (mode !== 'know' && !notFound) await mergeOpen(wasCurrent, d); return; }
    if (src.value !== shown) return;
    if (mode !== 'know' && d && isRev(d.rev) && d.rev < baseFor(wasCurrent, curRev)) return;
    if (notFound) {
      if (mode !== 'know') {
        const doomed = current;
        current = null;
        deletedHere = doomed;
        pname.readOnly = false;
        dropTreeNodes(doomed);
        pageCache.delete(doomed);
        snapTree();
        renderTree();
        resetPanels();
        st(DELETED_NOTE, false);
      }
      return;
    }
    if (d.link && linkStale.has(wasCurrent)) { openPage(wasCurrent, false, 1); return; }
    if (mode !== 'know' && d.kind && d.kind !== curKind) { openPage(wasCurrent, false, 1); return; }
    if (mode !== 'know' && isRev(d.rev) && (!isRev(curRev) || d.rev >= curRev)) {
      curRev = d.rev; shipText.set(wasCurrent, d.body); freshPending.delete(wasCurrent);
    }
    if (d.body === src.value) return;
    if (mode !== 'know') { pageCache.delete(wasCurrent); ownSent.delete(wasCurrent); }
    const top = src.scrollTop;
    src.value = d.body;
    render();
    src.scrollTop = top;
    sync();
    if (mode === 'know') {
      renderKnowTags(d.tags || []);
      st('memory updated from ship');
    } else {
      snapPage(current, d);
      showShare(d.share || 'private');
      if (typeof d.comments === 'boolean') cmtShow(current, d.comments);
      refreshPreview();
      st('updated from ship \u00b7 rev ' + d.rev);
    }
  }
  const openMoved = () => {
    if (!current || curFolder) return false;
    const n = nodes.find((x) => x.page && x.path === current);
    return !n || !!n.link || typeof n.rev !== 'number' || n.rev !== curRev ||
      (!!n.kind && n.kind !== curKind);
  };
  const refreshAll = () => {
    if (document.hidden) return;
    if (degraded || offCount) { replayQueue(); return; }
    sensKnown.clear();
    const tree = (mode !== 'know' || !revFresh(treeAt)) ? loadTree() : null;
    if (mode === 'know' || (knowLive() && !knowFresh(knowAt))) loadKnow();
    if (mode === 'know' || !tree) refreshOpen();
    else tree.then((ok) => { if (!ok || openMoved()) refreshOpen(); });
    refreshCommentBadge();
  };
  let streamLive = false;
  let lastShares = '';
  let lastFolds = '';
  let beaconTimer = null;
  const digits = (s) => String(s || '').replace(/\D/g, '');
  const sharesRevs = new Set();
  let lastNotify = '';
  let liveRevs = [];
  const revBumped = (data) => {
    liveRevs.push(digits(data));
    clearTimeout(beaconTimer);
    beaconTimer = setTimeout(() => {
      const all = liveRevs.length && liveRevs.every((r) => r && sharesRevs.has(r));
      liveRevs = [];
      sharesRevs.clear();
      if (!all) refreshAll();
    }, 300);
  };
  const bumped = () => revBumped('');
  const knowBumped = () => {
    if (knowLive()) bumped();
    else if (!knowShown()) {
      fetch(api + '/know-status').then((r) => (r.ok ? r.json() : null))
        .then((d) => { if (d && typeof d.has_know === 'boolean') setKnowPopulated(d.has_know); })
        .catch(() => {});
    }
  };
  let cmBeaconTimer = null;
  const commentBumped = () => {
    clearTimeout(cmBeaconTimer);
    cmBeaconTimer = setTimeout(() => {
      refreshCommentBadge();
    }, 300);
  };
  let notifyTimer = null;
  const inboxOpen = () => toolShown === 'inbox' || !!($('cmwrap') && !$('cmwrap').hidden);
  const notifyBumped = () => {
    refreshInboxBadge(true);
    if (!inboxOpen()) return;
    clearTimeout(notifyTimer);
    notifyTimer = setTimeout(() => { if (inboxOpen()) cmLoad(); }, 300);
  };
  let lastRev = '';
  try { lastRev = localStorage.latBeaconRev || ''; } catch {}
  const noteRev = (rev) => {
    if (!rev) return;
    lastRev = rev;
    try { localStorage.latBeaconRev = rev; } catch {}
  };
  const revFresh = (at) => streamLive && !!at && at === lastRev;
  let lastKnow = '';
  try { lastKnow = localStorage.latBeaconKnow || ''; } catch {}
  const noteKnow = (rev) => {
    if (!rev) return;
    lastKnow = rev;
    try { localStorage.latBeaconKnow = rev; } catch {}
  };
  const knowFresh = (at) => streamLive && !!at && at === lastKnow;
  const bothAt = () => lastRev + '|' + lastKnow;
  let dropStream = null;
  let fail = 0;
  const streamFail = (fail, registered, livedMs, bumpedLive) =>
    (registered && (livedMs >= 60000 || bumpedLive)) ? 0 : Math.min(fail + 1, 5);
  (async () => {
    await null;
    for (;;) {
      if (document.hidden) {
        await new Promise((r) => setTimeout(r, 1000));
        continue;
      }
      let registered = false, registeredAt = 0, bumpedLive = false;
      try {
        const ac = new AbortController();
        dropStream = () => ac.abort();
        const resp = await fetch('/grubbery/api/keep' + await latBase() + '/beacon/rev',
          { headers: { Accept: 'text/event-stream' }, signal: ac.signal });
        if (!resp.ok) forgetBase();
        const rd = resp.body.getReader();
        const dec = new TextDecoder();
        let buf = '';
        for (;;) {
          const { value, done } = await rd.read();
          if (done) break;
          buf += dec.decode(value, { stream: true });
          const evs = buf.split('\n\n');
          buf = evs.pop();
          for (const ev of evs) {
            let name = '', data = '';
            for (const ln of ev.split('\n')) {
              if (ln.startsWith('event: ')) name = ln.slice(7).trim();
              else if (ln.startsWith('data: ')) data = ln.slice(6).trim();
            }
            if (!name) continue;
            if (name.slice(-6) === ' /know') {
              if (name.slice(0, 3) === 'old') {
                echoes.know.n = 0;
                if (lastKnow && data && data !== lastKnow && knowLive()) bumped();
                noteKnow(data);
                continue;
              }
              noteKnow(data);
              if (echoSeen(echoes.know, knowBumped)) continue;
              knowBumped();
              continue;
            }
            if (name.slice(-8) === ' /shares') {
              if (data === lastShares) continue;
              const was = lastShares;
              lastShares = data;
              const sr = /"rev"\s*:\s*"?(\d+)/.exec(data);
              if (sr) sharesRevs.add(sr[1]);
              if (name.slice(0, 3) !== 'old') sharesBumped(data);
              else if (was || (data && data !== '0')) loadShared(true);
              continue;
            }
            if (name.slice(-8) === ' /notify') {
              if (data === lastNotify) continue;
              const was = lastNotify;
              lastNotify = data;
              const nr = /"rev"\s*:\s*"?(\d+)/.exec(data);
              if (nr) sharesRevs.add(nr[1]);
              if (name.slice(0, 3) !== 'old' || was) notifyBumped();
              else if (data && data !== '0') {
                refreshInboxBadge();
                if (inboxOpen()) cmLoad();
              }
              continue;
            }
            if (name.slice(-7) === ' /folds') {
              if (data === lastFolds) continue;
              const was = lastFolds;
              lastFolds = data;
              const fr = /"rev"\s*:\s*"?(\d+)/.exec(data);
              if (fr) sharesRevs.add(fr[1]);
              if (name.slice(0, 3) !== 'old') foldsBumped(data);
              else if (was || (data && data !== '0')) loadFolds(true);
              continue;
            }
            if (name.slice(-5) !== ' /rev') {
              if (name.slice(-10) === ' /comments' && name.slice(0, 3) !== 'old') commentBumped();
              continue;
            }
            if (name.slice(0, 3) === 'old') {
              echoes.rev.n = 0;
              streamLive = true;
              registered = true;
              registeredAt = Date.now();
              if (lastRev && data && data !== lastRev) bumped();
              noteRev(data);
              continue;
            }
            bumpedLive = true;
            noteRev(data);
            if (echoSeen(echoes.rev, bumped)) continue;
            revBumped(data);
          }
        }
      } catch {}
      streamLive = false;
      fail = streamFail(fail, registered, registered ? Date.now() - registeredAt : 0, bumpedLive);
      const base = Math.min(3000 * (1 << Math.max(0, fail - 1)), 30000);
      const wait = Math.min(Math.round(base * (0.5 + Math.random())), 30000);
      await new Promise((r) => setTimeout(r, wait));
    }
  })();
  let focusAt = 0;
  const refocused = () => {
    const wroteLately = Date.now() - Math.max(echoes.rev.at, echoes.know.at) < 30000;
    if (streamLive && !wroteLately && Date.now() - focusAt < 30000) return;
    focusAt = Date.now();
    bumped();
  };
  window.addEventListener('focus', refocused);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) { if (dropStream) dropStream(); return; }
    refocused();
  });
  setInterval(() => { if (!streamLive && !document.hidden) refreshOpen(); }, 30000);

// ── src/95-know.js ────────────────────────────────────────────────────────
  customElements.define('lat-know', class extends HTMLElement {
    connectedCallback() {
      this.innerHTML = `
<aside class="tree" id="knowpane">
  <div class="ptool" role="toolbar" aria-label="Knowledge">
    ${sbtn('id="knew" data-action="knew"', 'plus', 'New memory')}
    ${sbtn('id="ktidy" data-action="ktidy"', 'tidy', 'Tidy memories')}
    ${sbtn('id="kskills" data-action="kskills"', 'skill', 'Skills')}
    ${sbtn('id="ktrash" data-action="ktrash" aria-pressed="false"', 'trash', 'Trash')}
  </div>
  <div id="ktrashlist" class="ktrash" hidden></div>
  <div id="kcore" class="ktrash" hidden></div>
  <!-- the tag chips outgrew the pane top (one row per dozen tags), so they
       fold under a heading like history does. Native details: the fold,
       the keyboard and the marker come free. -->
  <details id="tagsec">
    <summary class="sec" id="tagsh">tags</summary>
    <div id="chips" class="chips"></div>
  </details>
  <div class="sec">memories</div>
  <div id="knowlist"><div class="muted kwait">loading memories\u2026</div></div>
</aside>`;
    }
  });
  let knowKeys = [];        // [{key, tags, updated, bytes}] from know-list
  let knowTag = '';         // active tag filter ('' = all)
  let knowHave = false;     // a know-list has landed this session
  const chipsEl = $('chips'), knowMeta = $('knowmeta'), ktagsEl = $('ktags');
  const kdetSec = $('kdetsec'), kdetEl = $('kdetails');
  const KNOW_META_ORDER = ['author', 'source', 'created', 'verified', 'verified-by', 'superseded-by', 'sensitive', 'kept'];
  const KNOW_META_LABELS = {
    author: 'Author',
    source: 'Source',
    created: 'Created',
    verified: 'Verified',
    'verified-by': 'Verified by',
    'superseded-by': 'Superseded by',
    sensitive: 'Sensitive',
    kept: 'Kept',
  };
  const knowMetaLabel = (k) => KNOW_META_LABELS[k]
    || k.replace(/[-_]+/g, ' ').replace(/^\w/, (c) => c.toUpperCase());
  function renderKnowDetails() {
    if (!kdetSec || !kdetEl) return;
    kdetEl.textContent = '';
    if (!isKnowView()) { kdetSec.hidden = true; return; }
    const fm = knowFront(src.value);
    const entries = fm.meta.filter(([, v]) => v !== '');
    if (!entries.length) { kdetSec.hidden = true; return; }
    const rank = (k) => { const i = KNOW_META_ORDER.indexOf(k); return i < 0 ? KNOW_META_ORDER.length : i; };
    const ordered = entries.map((e, i) => [e[0], e[1], i])
      .sort((a, b) => rank(a[0]) - rank(b[0]) || a[2] - b[2]);
    for (const [k, v] of ordered) {
      const dt = document.createElement('dt');
      dt.textContent = knowMetaLabel(k);
      const dd = document.createElement('dd');
      dd.textContent = v;
      kdetEl.append(dt, dd);
    }
    kdetSec.hidden = false;
  }
  src.addEventListener('input', () => { if (isKnowView()) renderKnowDetails(); });
  const knowList = $('knowlist');
  treeKeys(knowList, 'Memories');
  knowList.addEventListener('contextmenu', treeContext);     // 34-treemenu.js
  const tagSec = $('tagsec'), tagSum = $('tagsh');
  tagSec.open = localStorage.knowTagsOpen === '1';
  tagSec.addEventListener('toggle', () => { localStorage.knowTagsOpen = tagSec.open ? '1' : '0'; });

  let knowAt = '';
  async function loadKnow() {
    const gen = knowGen;
    const at = lastKnow;
    let d = null;
    try {
      const r = await fetch(api + '/know-list');
      if (!r.ok) { st('know-list failed' + await errText(r), false); return; }
      d = await r.json();
    } catch { st('know-list failed (network)', false); return; }
    if (gen !== knowGen) return;   // a local patch superseded this response
    knowKeys = d.keys;
    knowAt = at;
    knowHave = true;
    if (typeof setKnowPopulated === 'function') setKnowPopulated(knowKeys.length > 0);
    renderKnowChips();
    renderKnowTree();
    coreNote();
    ghostPaint();
    rpSoon();
  }

  const coreEl = $('kcore');
  async function coreNote() {
    let ks = [];
    try { const r = await fetch(api + '/know-core-agents'); if (r.ok) ks = (await r.json()).map((k) => k.replace(/^\//, '')); } catch {}
    let seen = [];
    try { seen = JSON.parse(localStorage.knowCoreSeen || '[]'); } catch {}
    seen = new Set(Array.isArray(seen) ? seen : []);
    coreEl.hidden = !ks.some((k) => !seen.has(k));
    if (coreEl.hidden) return;
    const head = kmuted('These core rules were added by agent keys. Every session loads core as rules: keep each one, or untag it.');
    const x = document.createElement('button');
    x.type = 'button';
    x.textContent = 'dismiss';
    x.onclick = () => { localStorage.knowCoreSeen = JSON.stringify(ks); coreEl.hidden = true; };
    coreEl.replaceChildren(head, x);
    for (const key of ks) {
      const row = document.createElement('div');
      row.className = 'ktr';
      const n = document.createElement('a');
      n.className = 'ktn';
      n.textContent = key;
      n.href = '/apps/lattice/app?view=know&key=' + encodeURIComponent(key);
      tabLink(n, 'know', key);
      const act = (label, url) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.textContent = label;
        b.onclick = async () => {
          b.disabled = true;
          const r = await mutate(api + url + encodeURIComponent(key));
          if (!r.ok) { b.disabled = false; st(label + ' failed' + await errText(r), false); return; }
          loadKnow();
        };
        return b;
      };
      row.append(n, act('keep', '/know-core-keep?key='), act('untag', '/know-untag?tag=core&key='));
      coreEl.append(row);
    }
  }

  function renderKnowChips() {
    const tags = [...new Set(knowKeys.flatMap((k) => k.tags))].sort();
    chipsEl.textContent = '';
    const mk = (label, val) => {
      const a = document.createElement('a');
      a.textContent = label;
      a.className = (knowTag === val) ? 'on' : '';
      a.onclick = () => { knowTag = val; renderKnowChips(); renderKnowTree(); };
      chipsEl.appendChild(a);
    };
    mk('all', '');
    for (const t of tags) mk('#' + t, t);
    tagSum.textContent = 'tags \u00b7 ' + (knowTag ? '#' + knowTag : tags.length);
  }

  const knowColl = collStore('knowColl');

  function renderKnowTree() {
    const shown = knowTag ? knowKeys.filter((k) => k.tags.includes(knowTag)) : knowKeys;
    const keys = shown.map((k) => k.key.replace(/^\//, '')).sort();
    const had = knowList.contains(document.activeElement);
    knowList.textContent = '';
    knowRows = new Map();
    if (!keys.length) {
      const empty = document.createElement('div');
      empty.className = 'muted';
      empty.style.padding = '4px 8px';
      empty.textContent = knowTag
        ? 'no memories tagged #' + knowTag
        : 'no memories yet. New memory starts one.';
      knowList.appendChild(empty);
      treeRove(knowList, false);      // no rows, so no tree role either
      return;
    }
    const coll = knowColl.get();
    const folded = (path) => coll.some((c) => path !== c && path.startsWith(c + '/'));
    const seen = new Set();
    for (const key of keys) {
      const parts = key.split('/');
      for (let d = 0; d < parts.length - 1; d++) {
        const dir = parts.slice(0, d + 1).join('/');
        if (seen.has(dir)) continue;
        seen.add(dir);
        const row = folderRow(parts[d], d, coll.includes(dir),
          () => { knowColl.flip(dir); renderKnowTree(); }, undefined, 'f:' + dir);
        rowMore(row, 'folder ' + dir, parts[d]);
        if (folded(dir)) row.style.display = 'none';
        knowList.appendChild(row);
      }
      const row = document.createElement('a');
      row.className = 'pg' + (mode === 'know' && key === current ? ' cur' : '');
      row.style.marginLeft = ((parts.length - 1) * 14) + 'px';
      if (folded(key)) row.style.display = 'none';
      row.href = '/apps/lattice/app?view=know&key=' + encodeURIComponent(key);
      row.textContent = parts[parts.length - 1];
      tabLink(row, 'know', key);
      treeItem(row, parts.length - 1, 'p:' + key);
      rowMore(row, key);             // its Share… (34-treemenu.js)
      knowRows.set(key, row);
      knowList.appendChild(row);
    }
    treeRove(knowList, had);
  }
  const knowEntry = (key) =>
    knowKeys.find((x) => x.key.replace(/^\//, '') === key);

  async function openKnow(key) {
    if (!(await guardDirty())) return false;
    const my = openNext();
    if (mode !== 'know') setMode('know');
    const q = await offGet('know:' + key);
    let d = null;
    if (q) d = { body: q.body, tags: (knowEntry(key) || { tags: [] }).tags, updated: 'queued offline' };
    else {
      let r = null;
      try { r = await busyFetch(api + '/know-read?key=' + encodeURIComponent(key), undefined, 'open'); } catch {}
      if (my !== openSeq) return;
      if (!r || !r.ok) { st('open failed' + (r ? await errText(r) : ' — offline'), false); return false; }
      d = await r.json();
    }
    if (my !== openSeq) return;
    applyKnow(key, d);
    return true;
  }
  async function pickKnowFolder(path) {
    if (!(await docTab()) || !(await guardDirty())) return;
    dirty = false;
    clearTimeout(autoTimer);
    if (mode !== 'know') setMode('know');
    openNext();
    exitRev();
    setOpen(null, { shown: path, readOnly: true, url: '/apps/lattice/app?view=know', folder: path });
    src.value = '';
    src.readOnly = true;
    render();
    prevBlank();
    markCurrent();
    renderKnowTags([]);
    $('kupd').textContent = '';
    if (typeof renderKnowDetails === 'function') renderKnowDetails();
    st('memory folder \u00b7 ' + path);
  }
  function applyKnow(key, d) {
    setOpen(key, { readOnly: true,
      url: '/apps/lattice/app?view=know&key=' + encodeURIComponent(key) });
    src.value = d.body;
    dirty = false;
    render(); sync();
    paintLocal();                    // the preview pane shows the memory too
    markCurrent();
    renderKnowTags(d.tags || []);
    $('kupd').textContent = 'updated ' + (d.updated || '');
    if (typeof renderKnowDetails === 'function') renderKnowDetails();
    exitRev();
    resetPanels();
    st('memory · ' + (d.tags || []).map((t) => '#' + t).join(' '));
    drawersClose();
  }

  function renderKnowTags(tags) {
    ktagsEl.textContent = '';
    for (const t of tags.sort()) {
      const a = document.createElement('a');
      a.textContent = '#' + t + ' \u00d7';
      a.onclick = async () => {
        const r = await mutate(api + '/know-untag?key=' + encodeURIComponent(current) +
          '&tag=' + encodeURIComponent(t));
        if (!r.ok) { st('untag failed' + await errText(r), false); return; }
        knowGen++;
        const k = knowEntry(current);
        if (k) k.tags = k.tags.filter((x) => x !== t);
        renderKnowTags(k ? k.tags : []);
        renderKnowChips();
        renderKnowTree();
      };
      ktagsEl.appendChild(a);
    }
  }

  $('ktagadd').onclick = async () => {
    const t = $('ktag').value.trim().toLowerCase();
    if (!t || !current || mode !== 'know') return;
    const r = await mutate(api + '/know-tag?key=' + encodeURIComponent(current) +
      '&tag=' + encodeURIComponent(t));
    if (!r.ok) { st('tag failed' + await errText(r), false); return; }
    $('ktag').value = '';
    knowGen++;
    const k = knowEntry(current);
    if (k && !k.tags.includes(t)) k.tags.push(t);
    renderKnowTags(k ? k.tags : [t]);
    renderKnowChips();
  };

  const knowField = () => pname.value.trim().replace(/^\/+|\/+$/g, '');
  const knowHere = (key) => mode === 'know' && !grubPath && !knowFolder &&
    (current === key || (current === null && knowField() === key));
  async function saveKnow(create) {
    if (knowFolder) { st('a memory folder: open a memory to edit', false); return; }
    const key = knowField();
    if (!key) { st('key required', false); return; }
    if (!validName(key)) {
      st('bad key — lowercase letters, digits, and - . _ ~ (no spaces)', false);
      return;
    }
    if (!src.value && !create) { st('empty body', false); return; }
    if (viewingRev !== null) { st('viewing a revision — use restore', false); return; }
    if (saving) {
      queueSave(() => { if (knowHere(key)) return saveKnow(create); }, create);
      return;
    }
    saving = true;
    const sent = src.value || '\n';
    let w = { gone: true };
    try {
      w = await shipWrite(api + '/know-save?key=' + encodeURIComponent(key),
        { method: 'POST', body: sent }, { save: true });
    } finally { saving = false; }
    const r = w.r;
    const claim = () => {
      if (!knowHere(key)) { tabLanded('know', key, sent); return; }
      if (current !== key) setOpen(key, { readOnly: true });
      if (src.value === sent) dirty = false;
    };
    if (w.gone) {
      if (!(await enqueueKnow(key, sent))) { flushPending(); return; }
      claim();
      flushPending();
      return;
    }
    if (!r.ok) { st('save failed' + await errText(r), false); flushPending(); return; }
    claim();
    st('memory saved');
    knowGen++;
    const k = knowEntry(key);
    if (k) k.bytes = sent.length;
    else knowKeys.push({ key, tags: [], updated: '', bytes: sent.length });
    if (typeof setKnowPopulated === 'function') setKnowPopulated(knowKeys.length > 0);
    renderKnowChips();
    renderKnowTree();
    flushPending();
  }

  async function deleteKnow() {
    if (!current) return;
    if (!(await askDanger('delete memory ' + current + '? (soft-delete, restorable)', 'delete'))) return;
    const doomed = current;
    const r = await mutate(api + '/know-delete?key=' + encodeURIComponent(doomed));
    if (!r.ok) { st('delete failed' + await errText(r), false); return; }
    exitRev();
    setOpen(null);
    src.value = '';
    render();
    st('memory deleted (restorable via know-restore)');
    knowGen++;
    knowKeys = knowKeys.filter((x) => x.key.replace(/^\//, '') !== doomed);
    if (typeof setKnowPopulated === 'function') setKnowPopulated(knowKeys.length > 0);
    recentsDrop('know', doomed);
    renderKnowChips();
    renderKnowTree();
  }

  function setMode(m) {
    mode = m;
    if (m === 'know' && typeof revealKnow === 'function') revealKnow();
    curKind = null;
    exitGrub();                      // Save must stop pointing at an app file
    exitRev();                       // else readOnly leaks into the memory editor
    ws.classList.toggle('know', m === 'know');
    knowMeta.hidden = m !== 'know';
    curFolder = null;
    setCtlLabels();
    setOpen(null, { url: '/apps/lattice/app' + (m === 'know' ? '?view=know' : '') });
    if (m !== 'know') showShare();
    pname.placeholder = m === 'know' ? 'memory key (e.g. user/preferences)' : 'page name (e.g. notes/todo)';
    src.value = '';
    render();
    prevBlank();
    if (typeof renderKnowDetails === 'function') renderKnowDetails();
    markCurrent();
    if (m === 'know') { if (!knowFresh(knowAt)) loadKnow(); }
    else if (!revFresh(treeAt)) loadTree();
    st(m === 'know' ? 'knowledge' : 'pages');
  }

  const knowShow = () => { if (!knowHave || !knowFresh(knowAt)) loadKnow(); };
  const knowLive = () => mode === 'know' || knowHave;
  document.addEventListener('lat-pane', (e) => {
    if (e.detail.side === 'l' && e.detail.id === 'know') knowShow();
  });
  if (paneShows('l', 'know')) knowShow();

  $('knew').onclick = async (ev) => {
    let seed = '';
    let note = '';
    let key = '';
    for (;;) {
      const picked = await askNameKind(note + 'memory key (e.g. user/preferences)', seed,
        'create', 'md', true);
      if (!picked) return;
      key = picked.name.replace(/\.md$/i, '');
      if (validName(key)) break;
      seed = key;
      note = 'a key is lowercase letters, digits and - . _ ~ (no spaces). ';
    }
    if (!knowEntry(key)) {
      let r = null;
      try { r = await fetch(api + '/know-read?key=' + encodeURIComponent(key)); } catch {}
      if (!r || (!r.ok && r.status !== 404)) {
        st('could not check whether ' + key + ' exists' + (r ? await errText(r) : ' (offline)')
          + ', so nothing was created', false);
        return;
      }
      if (r.ok) {
        await openIn('know', key, { ev });
        st(key + ' already exists, so it is open instead');
        return;
      }
    } else { openIn('know', key, { ev }); return; }
    await openIn('know', '', { ev });
    if (!activeTab || activeTab.kind !== 'know' || activeTab.key || current !== null) return;
    setOpen(null, { shown: key });
    await saveKnow(true);
    src.focus();
  };
  $('ktidy').onclick = () => toolOpen('frame:/apps/lattice/know?lint=1');
  const trashList = $('ktrashlist');
  const kmuted = (t) => {
    const d = document.createElement('div');
    d.className = 'muted';
    d.style.padding = '4px 8px';
    d.textContent = t;
    return d;
  };
  async function loadTrash() {
    trashList.replaceChildren(kmuted('loading trash\u2026'));
    let d = null;
    try {
      const r = await fetch(api + '/know-trash');
      if (r.ok) d = await r.json();
    } catch {}
    if (trashList.hidden) return;
    if (!d) { trashList.replaceChildren(kmuted('the trash did not load')); return; }
    const keys = (d.keys || []).map((k) => String(k.key || '').replace(/^\//, '')).sort();
    const head = document.createElement('div');
    head.className = 'sec';
    head.textContent = 'trash \u00b7 ' + keys.length;
    trashList.replaceChildren(head);
    if (!keys.length) { trashList.append(kmuted('nothing in the trash')); return; }
    for (const key of keys) {
      const row = document.createElement('div');
      row.className = 'ktr';
      row.dataset.key = key;
      const n = document.createElement('span');
      n.className = 'ktn';
      n.textContent = key;           // keys are content: textContent
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = 'restore';
      b.onclick = async () => {
        b.disabled = true;
        const r = await mutate(api + '/know-restore?key=' + encodeURIComponent(key));
        if (!r.ok) { b.disabled = false; st('restore failed' + await errText(r), false); return; }
        st('restored ' + key);
        loadKnow();
        loadTrash();
      };
      row.append(n, b);
      trashList.append(row);
    }
  }
  $('ktrash').onclick = () => {
    const on = trashList.hidden;
    trashList.hidden = !on;
    $('ktrash').classList.toggle('on', on);
    $('ktrash').setAttribute('aria-pressed', on ? 'true' : 'false');
    if (on) loadTrash();
  };
  clickAction('knew', 'New memory', 'Knowledge toolbar', undefined, knowShown);
  clickAction('ktidy', 'Tidy memories', 'Knowledge toolbar', undefined, knowShown);
  clickAction('ktrash', 'Memory trash', 'Knowledge toolbar', undefined, knowShown);

// ── src/95a-ai.js ─────────────────────────────────────────────────────────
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
    const sensUnknown = !isGrub && !isKnow && !!current && !sensKnown.has(current);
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

  async function aiCheckSensitive(path) {
    if (!path) return false;
    if (sensKnown.has(path)) return sensKnown.get(path) === true;
    const gen = sensGen;
    try {
      const r = await fetch(api + '/page-sensitive?name=' + encodeURIComponent(path));
      if (!r.ok) return true;
      const d = await r.json();
      const on = !!(d && d.on === true);
      if (gen === sensGen) sensKnown.set(path, on);
      return on;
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

// ── src/95s-skills.js ─────────────────────────────────────────────────────
  const skWrap = document.createElement('div');
  skWrap.className = 'aclwrap';
  skWrap.id = 'skwrap';
  skWrap.hidden = true;
  skWrap.setAttribute('role', 'region');
  skWrap.setAttribute('aria-label', 'skills');
  toolStash.append(skWrap);
  let skLoad = null;
  const skUnsaved = () => !!(window.LatSkills && window.LatSkills.unsaved && window.LatSkills.unsaved());
  const skReady = () => (window.LatSkills ? Promise.resolve(window.LatSkills)
    : skLoad || (skLoad = new Promise((ok, no) => {
      const s = document.createElement('script');
      const fail = () => { skLoad = null; s.remove(); no(); };
      s.src = '/apps/lattice/app/skills.js?h=' + SKILLS_H;
      s.onload = () => (window.LatSkills ? ok(window.LatSkills) : fail());
      s.onerror = fail;
      document.head.append(s);
    })));
  TOOLS.skills = { name: 'Skills', icon: 'skill', wrap: 'skwrap',
    load: () => skReady().then((k) => k.show(skWrap, { api, st, ask, askConfirm, askDanger, md: mdToHtml }),
      () => st('skills.js did not load', false)) };
  $('kskills').onclick = () => toolOpen('skills');
  clickAction('kskills', 'Skills', 'Knowledge toolbar', undefined, knowShown);

// ── src/96-deskmenu.js ────────────────────────────────────────────────────
  if (window.__TAURI__ && window.__LATTICE_FILE_MENU__) {
    for (const id of ['newfile', 'upbtn', 'newfolder', 'newtmpl', 'upfiles', 'updir', 'save']) {
      const el = document.getElementById(id);
      if (el) el.hidden = true;
    }
    for (const row of document.querySelectorAll('#tree .newbtns, #tree .newrow')) {
      if ([...row.children].every((c) => c.hidden)) row.hidden = true;
    }
    for (const a of ACTIONS) {
      if (!['newfile', 'upbtn', 'newfolder', 'newtmpl', 'upfiles', 'updir'].includes(a.id)) continue;
      a.home = 'File menu';
      a.when = () => true;
    }
  }

// ── src/97-mobar.js ───────────────────────────────────────────────────────
  {
    const drawn = () => ws.classList.contains('ldraw') || ws.classList.contains('rdraw');
    const scrim = document.createElement('div');
    scrim.id = 'scrim';
    scrim.onclick = drawersClose;
    ws.append(scrim);
    addEventListener('keydown', (e) => { if (e.key === 'Escape' && drawn()) drawersClose(); });
    matchMedia('(max-width: 820px)').addEventListener('change', drawersClose);

    const EDGE = 24;
    const selecting = () => document.activeElement === src && src.selectionStart !== src.selectionEnd;
    let sw = null;
    addEventListener('touchstart', (e) => {
      sw = null;
      if (!isMobile() || e.touches.length !== 1 || drawn() || selecting()
        || document.querySelector('.dlg:not([hidden])')
        || (e.target.closest && e.target.closest('.dtlist'))) return;
      const { clientX: x, clientY: y } = e.touches[0];
      const side = x <= EDGE ? 'l' : x >= innerWidth - EDGE ? 'r' : null;
      if (side) sw = { side, x, y };
    }, { passive: true });
    addEventListener('touchmove', (e) => {
      if (!sw) return;
      if (selecting()) { sw = null; return; }
      const t = e.touches[0];
      const dx = (t.clientX - sw.x) * (sw.side === 'l' ? 1 : -1);
      const dy = Math.abs(t.clientY - sw.y);
      if (dy > EDGE && dy >= dx) { sw = null; return; }   // a scroll, not a swipe
      if (dx >= EDGE && dx > dy) { const s = sw.side; sw = null; drawer(s, true); }
    }, { passive: true });
    addEventListener('touchend', () => { sw = null; }, { passive: true });

    const sheet = document.createElement('div');
    sheet.id = 'mtsheet';
    sheet.className = 'mtsheet';
    sheet.setAttribute('role', 'menu');
    sheet.setAttribute('aria-label', 'Open tabs');
    sheet.hidden = true;
    const sheetPaint = () => {
      sheet.textContent = '';
      if (groups.length > 1) {
        const gr = document.createElement('div');
        gr.className = 'mtgrp';
        gr.setAttribute('role', 'group');
        gr.setAttribute('aria-label', 'Tab groups');
        leaves().forEach((g, i) => {
          const b = document.createElement('button');
          b.type = 'button';
          b.className = g === focusG ? 'on' : '';
          b.setAttribute('aria-pressed', g === focusG ? 'true' : 'false');
          b.dataset.g = g.id;
          b.textContent = 'Group ' + (i + 1) + ' (' + g.tabs.length + ')';
          b.onclick = () => gThen(g, sheetPaint);
          gr.append(b);
        });
        sheet.append(gr);
      }
      for (const t of tabs) {
        const k = TAB_KINDS[t.kind];
        const name = k.label(t);
        const row = document.createElement('div');
        row.className = 'mtrow' + (t === activeTab ? ' on' : '');
        row.dataset.key = t.key;
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'mtname';
        b.setAttribute('role', 'menuitem');
        b.innerHTML = ico(t.pinned ? 'pin' : typeof k.icon === 'function' ? k.icon(t) : k.icon)
          + '<span></span>';
        fitName(b.lastChild, name);
        b.onclick = () => { sheet.hidden = true; switchTab(t.id); };
        const x = tip(document.createElement('button'), 'Close ' + name);
        x.type = 'button';
        x.className = 'sbtn mtx';
        x.innerHTML = ico('x');
        x.onclick = async () => { await closeTab(t.id); if (!sheet.hidden) sheetPaint(); };
        row.append(b, x);
        sheet.append(row);
      }
    };

    const mbar = document.createElement('nav');
    mbar.id = 'mbar';
    mbar.className = 'mbar';
    mbar.setAttribute('aria-label', 'Bottom bar');
    const mitem = (id, icon, name, run) => {
      const b = tip(document.createElement('button'), name);
      b.type = 'button';
      b.className = 'sbtn';
      b.id = id;
      b.dataset.action = id;
      b.innerHTML = ico(icon);
      b.onclick = (ev) => run(ev);
      action({ id, name, home: 'Bottom bar', run, when: isMobile });
      mbar.append(b);
      return b;
    };
    mitem('mb-new', 'plus', 'New page', () => newBlank());
    mitem('mb-search', 'search', 'Search', () => qOpen());
    mitem('mb-brief', 'cal', "Today's page", (ev) => openBrief(ev));
    const tabsw = mitem('mtabsw', 'tabs', 'Open tabs', () => {
      if (sheet.hidden) sheetPaint();
      sheet.hidden = !sheet.hidden;
    });
    ws.append(mbar, sheet);
    document.addEventListener('click', (e) => {
      if (!sheet.hidden && !sheet.contains(e.target) && !tabsw.contains(e.target)) sheet.hidden = true;
    });
    const count = () => { tabsw.dataset.n = String(tabs.length); };
    count();
    document.addEventListener('lat-tabs', count);

    const mirror = () => {
      const n = $('rb-inbox').dataset.n;
      if (n) $('treet').dataset.n = n; else delete $('treet').dataset.n;
    };
    mirror();
    new MutationObserver(mirror).observe($('rb-inbox'), { attributes: true, attributeFilter: ['data-n'] });
  }

// ── src/98-legacy.js ──────────────────────────────────────────────────────
  async function legacyCheck() {
    if (localStorage.latLegacy === 'done') return;
    let d = null;
    try { d = await (await bgFetch(api + '/legacy-status')).json(); } catch { return; }
    if (!d) return;
    if (d.reason === 'resolved') { localStorage.latLegacy = 'done'; return; }
    if (!d.prompt) return;
    if (sessionStorage.latLegacyAsked === '1') return;
    const choice = await askChoice(
      'An older lattice agent is still installed on this ship, from before ' +
      'this store existed. Import the memories it holds?\n\nAnything already ' +
      'here is left exactly as it is, and nothing is removed from the old agent.',
      ['import them now', 'not now', 'never ask again'], 'ok');
    if (choice === null) return;            // dismissed. Offer again next load
    if (choice === 'not now') {             // explicitly declined, quiet until
      sessionStorage.latLegacyAsked = '1';  // the next browser session
      return;
    }
    if (choice === 'never ask again') {
      await mutate(api + '/legacy-dismiss');
      localStorage.latLegacy = 'done';
      st('legacy import dismissed');
      return;
    }
    stWork('importing from the old agent… this can take a few minutes');
    let r = null;
    try { r = await mutate(api + '/legacy-migrate'); } catch {}
    if (!r || !r.ok) {
      let after = null;
      try { after = await (await fetch(api + '/legacy-status')).json(); } catch {}
      if (after && after.reason === 'resolved') {
        localStorage.latLegacy = 'done';
        knowGen++;
        if (knowLive()) loadKnow();
        st('legacy import completed');
        return;
      }
      const cut = r && shipGone(r);
      let listed = null;
      try { listed = await (await fetch(api + '/know-list')).json(); } catch {}
      const have = listed && listed.keys ? listed.keys.length : null;
      st((cut ? 'the connection timed out mid-import' : 'legacy import failed' + await errText(r)) +
         (have !== null ? ' — ' + have + ' memories are here now' : '') +
         ' · nothing was removed from the old agent · run it again to finish', false);
      if (cut) {
        await askConfirm(
          'The request was cut off before it finished — the ship kept working, ' +
          'so some of it landed' + (have !== null ? ' (' + have + ' memories now here)' : '') +
          '.\n\nNothing was lost and nothing was removed from the old agent. ' +
          'Run the import again to finish; anything already here is skipped, ' +
          'so it cannot duplicate.\n\nIf this keeps happening, the reverse ' +
          'proxy in front of this ship is closing long requests — raise ' +
          'proxy_read_timeout for it (nginx defaults to 60s).',
          'got it');
        delete sessionStorage.latLegacyAsked;   // let it offer again immediately
      }
      return;
    }
    const res = await r.json();
    if (res.complete) localStorage.latLegacy = 'done';
    else delete sessionStorage.latLegacyAsked;
    knowGen++;
    st('imported ' + res.imported + ' memories from the old agent');
    if (knowLive()) loadKnow();
    loadTree();
    const kept = res.imported + ' ' + (res.imported === 1 ? 'memory' : 'memories') +
      (res.skipped ? ' (' + res.skipped + ' already here, left untouched)' : '');
    const got = res.pagesImported || 0;
    let msg = 'Imported ' + kept + (got ? ', and ' + got + ' ' + (got === 1 ? 'page' : 'pages') : '') + '.';
    if (!res.complete) {
      const left = [];
      if (!res.pagesKnown) left.push('its page list could not be read');
      else if ((res.pages || 0) > got + (res.pagesCollided || 0))
        left.push(((res.pages || 0) - got - (res.pagesCollided || 0)) + ' page(s) did not arrive in time');
      if (res.pagesCollided) left.push(res.pagesCollided + ' page(s) share a name with pages you already have, so they were left alone');
      msg += '\n\nNot everything moved: ' + left.join('; ') + '.' +
        '\n\nThe old agent still holds the only copy — do NOT run ' +
        '|uninstall %lattice. Reopen the editor to retry; you will be asked again.';
    } else {
      msg += '\n\nEverything it held is now here. Once you have checked your ' +
        'pages and memories, you can retire it from the dojo:\n\n    |uninstall %lattice';
    }
    await askConfirm(msg, 'got it');
    loadTree();
  }

// ── src/99-boot.js ────────────────────────────────────────────────────────
  function bootSnap(name, fresh) {
    let p = null;
    try { p = JSON.parse(localStorage.appPage || 'null'); } catch {}
    if (!p || !p.name) return false;
    if (name ? p.name !== name : !fresh) return false;
    applyPage(p.name, p, true);
    freshPending.set(p.name, { body: p.body, at: Date.now() });
    bodyRead(p.name).then((d) => reconcileFresh(p.name, p.body, d));
    setFolderCtx(p.name);
    return true;
  }
  async function bootTree() {
    let t = await kvGet('tree');
    if (!t || !t.length) {
      try { t = JSON.parse(localStorage.appTree || 'null'); } catch {}
      if (t && t.length) kvPut('tree', t);
    }
    try { localStorage.removeItem('appTree'); } catch {}
    if (!t || !t.length || nodes.length) return;
    nodes = t;
    renderTree();
    paintTabs();
    markCurrent();
    ghostPaint();
  }
  const loadPanels = () => {
    loadPerms(true); loadShared(true);
    loadFolds(true).then(() => checkFolds());
  };
  let sideOn = false;
  function sideScripts() {
    if (sideOn) return;
    sideOn = true;
    if (window.__latSwReg) window.__latSwReg();
    const ready = { '/apps/lattice/app/vault.js': vaultHook, '/apps/lattice/app/orrery.js': orreryShow };
    for (const u of ['/apps/lattice/app/theme.js', '/apps/lattice/prism.js',
      '/apps/lattice/app/vault.js', '/apps/lattice/app/orrery.js', '/apps/lattice/app/topbar.js']) {
      const s = document.createElement('script');
      s.src = u;
      s.async = false;
      if (ready[u]) s.onload = () => ready[u]();
      document.head.append(s);
    }
  }
  queueMicrotask(() => {
    if (navigator.serviceWorker && navigator.serviceWorker.controller) sideScripts();
    else setTimeout(sideScripts, 8000);
    adoptIdbQueue().then(() => {
      setTimeout(() => { if (offCount) replayQueue(); }, 4000);
    });
    setTimeout(() => { refreshCommentBadge(); }, 20000);
    const { tab: bootTab, fresh: bootFresh } = tabsBoot();
    window.latUrbArrived();
    const setTab = qs.get('settings');
    if (setTab) {
      const u = new URL(location.href);
      u.searchParams.delete('settings');
      history.replaceState(history.state, '', u);
      latOpenSettings(setTab);
    }
    if (bootTab.kind !== 'page') {
      loadTree().then(() => { legacyCheck(); sideScripts(); loadPanels(); });
      tabShowBoot(bootTab);
    } else {
      const into = qs.get('into');
      const name = into && !qs.get('name') ? null : bootTab.key || null;
      const painted = bootSnap(name, bootFresh && !into);
      bootTree();
      const bootCurrent = current;
      const bootShown = pname.value;
      loadTree().then(() => {
        const touched = current !== bootCurrent || curFolder !== null || dirty || everTyped
          || activeTab !== bootTab || pname.value !== bootShown
          || (wrLive() && wr.editing && wr.editing());
        if (touched) {
          legacyCheck();
          sideScripts();
          loadPanels();
          return;
        }
        if (name) {
          if (painted && current === name) refreshOpen();
          else openPage(name, true, undefined, bootTab.startRn);
        }
        else if (into && nodes.some((n) => !n.page && n.path === into)) selectFolder(into);
        else if (into) newFile(into, false);
        else if (current) refreshOpen();
        else newFile('', false);
        legacyCheck();
        sideScripts();
        loadPanels();
      });
    }
  });
})();
