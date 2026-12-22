// ui-src/pub/app.mjs: interactive UI controller for the consumer-friendly
// Lattice publishing, reading, and discovery front-end (/apps/lattice/pub).

import {
  CURATED_CATEGORIES,
  buildShareLinks,
  composePostMarkdown,
  defaultPostPath,
  detectDirectTarget,
  encodePathSegments,
  escAttr,
  escHtml,
  formatMediaSnippet,
  formatPaywallAmountInput,
  formatPaywallPrice,
  humanizePath,
  initialsOf,
  isEditablePostKind,
  isSafeEmbedUrl,
  isSafeUrl,
  isShipHandle,
  isUrbUrl,
  isUserPostNode,
  mediaKindOfUrl,
  normalizePaywall,
  normalizeVisibility,
  parsePaywallAmountInput,
  parsePostDoc,
  publishPostWorkflow,
  renderRichContent,
  searchCatalog,
  tokenizeQuery,
  validatePaywallDraft,
} from './core.mjs';
import {
  chooseRecordingFormat,
  formatDuration,
  formatFileSize,
  formatFromMime,
  loadS3Config,
  pubS3Ext,
  pubS3MediaKind,
  recordingFilename,
  uploadBlobToS3,
} from './s3.mjs';

const API = '/apps/lattice';

const state = {
  our: '',
  categories: CURATED_CATEGORIES.map((c) => c.id),
  creators: [],
  featured: [],
  follows: new Set(),
  folderFollows: [],
  bookmarks: [],
  localPages: [],
  loaded: false,
  loading: true,
  loadError: '',

  view: 'discover', // discover | following | saved | studio | write | read | creator | search
  category: 'all',
  searchQuery: '',
  serverSearch: null,
  serverSearchBusy: false,

  studioTab: 'all', // all | published | drafts
  studioShowAll: false,

  readerTarget: '',
  readerLoading: false,
  readerError: '',
  readerDoc: null,
  readerAllowRemoteMedia: false,
  readerCommentText: '',
  readerCommentBusy: false,

  creatorShip: '',
  creatorLoading: false,
  creatorError: '',
  creatorEntries: [],

  composer: {
    loading: false,
    isNew: true,
    path: '',
    customPath: false,
    type: 'md',
    title: '',
    subtitle: '',
    body: '',
    visibility: 'clearweb',
    initialVisibility: 'private',
    allowComments: true,
    initialComments: true,
    paywallEnabled: false,
    paywallAmountInput: '5000',
    paywallSatsInput: '5000',
    paywallUsdInput: '5.00',
    paywallCurrency: 'sats',
    paywallTeaser: '',
    initialPaywall: null,
    baseRev: null,
    mode: 'write', // write | split | preview
    saving: false,
    dirty: false,
    publishedResult: null,
    error: '',
    selStart: null,
    selEnd: null,
  },

  s3: {
    checked: false,
    checking: false,
    ready: false,
    bucket: '',
    reason: '',
  },

  recorder: {
    open: false,
    status: 'idle', // idle | starting | recording | paused | recorded | uploading
    elapsedSec: 0,
    level: 0,
    mimeType: '',
    contentType: 'audio/webm',
    ext: 'weba',
    formatLabel: 'Audio',
    blob: null,
    blobUrl: '',
    caption: '',
    error: '',
  },

  paywallSettings: {
    loaded: false,
    configured: false,
    btcpay_url: '',
    btcpay_store: '',
    key_set: false,
    hook_set: false,
    site_url: '',
    webhook_path: '/apps/lattice/hooks/btcpay',
  },

  modal: null,
  toast: null,
};

let toastTimer = null;
let searchDebounce = null;
let rootEl = null;
let mainEl = null;
let modalHostEl = null;
let shellMounted = false;
let navSeq = 0;
let searchSeq = 0;
let currentHash = '#discover';
let lastFocusBeforeModal = null;
const inFlightFollows = new Set();
const inFlightBookmarks = new Set();

let activeMediaStream = null;
let activeMediaRecorder = null;
let activeRecTimer = null;
let activeAudioCtx = null;
let activeMeterRaf = null;
let activeUploadAbort = null;
let recStartedMs = 0;
let recAccumMs = 0;
let recSessionSeq = 0;
let composerSeq = 0;
let s3InFlightPromise = null;

function $(sel, scope) {
  return (scope || document).querySelector(sel);
}

function safeDecode(s) {
  try {
    return decodeURIComponent(String(s || ''));
  } catch {
    return String(s || '');
  }
}

// Parse Urbit @da mtime string (~2026.12.18..19.39.22..64bd) to sortable numeric key.
function daSortKey(mtime) {
  const m = /^~(\d{4})\.(\d{1,2})\.(\d{1,2})(?:\.\.(\d{1,2})\.(\d{1,2})\.(\d{1,2}))?/.exec(String(mtime || ''));
  if (!m) return 0;
  return Date.UTC(
    Number(m[1]),
    Number(m[2]) - 1,
    Number(m[3]),
    Number(m[4] || 0),
    Number(m[5] || 0),
    Number(m[6] || 0),
  );
}

function showToast(message, tone = 'info') {
  state.toast = { message, tone };
  clearTimeout(toastTimer);
  renderToast();
  toastTimer = setTimeout(() => {
    state.toast = null;
    renderToast();
  }, 3400);
}

function renderToast() {
  const el = $('#pub-toast');
  if (!el) return;
  if (!state.toast) {
    el.hidden = true;
    el.textContent = '';
    el.className = 'pub-toast';
    return;
  }
  el.hidden = false;
  el.textContent = state.toast.message;
  const cls = state.toast.tone === 'error' ? 'err' : state.toast.tone === 'ok' ? 'ok' : 'info';
  el.className = 'pub-toast ' + cls;
}

async function copyText(text, label = 'Link copied') {
  if (!text) return;
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      await navigator.clipboard.writeText(text);
      showToast(label, 'ok');
      return;
    }
  } catch {}
  try {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.appendChild(ta);
    ta.select();
    document.execCommand('copy');
    ta.remove();
    showToast(label, 'ok');
  } catch {
    showToast('Copy failed. Select and copy the link manually.', 'error');
  }
}

async function apiJson(url, opts = {}) {
  const res = await fetch(url, { credentials: 'same-origin', ...opts });
  let data = null;
  const ct = res.headers.get('content-type') || '';
  if (ct.includes('json')) {
    try { data = await res.json(); } catch {}
  } else {
    const txt = await res.text().catch(() => '');
    try { data = JSON.parse(txt); } catch { data = { text: txt }; }
  }
  return { ok: res.ok, status: res.status, data, error: (data && data.error) || '' };
}

const apiClient = {
  async savePage({ name, type, dname, body, isNew, baseRev }) {
    const qs = new URLSearchParams({ name, type: type || 'md' });
    if (dname) qs.set('dname', dname);
    if (isNew) qs.set('new', '1');
    if (typeof baseRev === 'number' && !isNew) qs.set('base', String(baseRev));
    const r = await apiJson(`${API}/page-save?${qs.toString()}`, {
      method: 'POST',
      headers: { 'content-type': 'text/plain; charset=utf-8' },
      body,
    });
    return { ok: r.ok, status: r.status, rev: r.data && r.data.rev, error: r.error };
  },
  async setShare({ name, mode }) {
    const qs = new URLSearchParams({ name, mode });
    const r = await apiJson(`${API}/page-share?${qs.toString()}`, { method: 'POST' });
    return { ok: r.ok, status: r.status, error: r.error };
  },
  async setComments({ name, on }) {
    const qs = new URLSearchParams({ name, on: on ? '1' : '0' });
    const r = await apiJson(`${API}/page-comments?${qs.toString()}`, { method: 'POST' });
    return { ok: r.ok, status: r.status, error: r.error };
  },
  async setPaywall({ name, paywall }) {
    const qs = new URLSearchParams({ name });
    const r = await apiJson(`${API}/page-paywall?${qs.toString()}`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({
        enabled: Boolean(paywall && paywall.enabled),
        amount: Number(paywall && paywall.amount) || 0,
        currency: (paywall && paywall.currency) === 'usd' ? 'usd' : 'sats',
        teaser: String((paywall && paywall.teaser) || ''),
      }),
    });
    return { ok: r.ok, status: r.status, data: r.data, error: r.error };
  },
};

function findCreator(ship) {
  const s = String(ship || '').toLowerCase();
  return state.creators.find((c) => String(c.ship || '').toLowerCase() === s) || null;
}

function findFeaturedByUrl(url) {
  return state.featured.find((f) => f.url === url) || null;
}

function isBookmarked(url) {
  return state.bookmarks.some((b) => b.url === url);
}

function enrichLocalNode(n) {
  if (!n || !n.page) return n;
  return { ...n, _meta: parsePostDoc(n.body || '', n.dname, n.path) };
}

function openModal(modalObj) {
  if (typeof document !== 'undefined' && document.activeElement) {
    lastFocusBeforeModal = document.activeElement;
  }
  state.modal = modalObj;
  renderModalHost();
  if (modalHostEl) {
    const focusEl = modalHostEl.querySelector('input, button');
    if (focusEl && typeof focusEl.focus === 'function') focusEl.focus();
  }
}

function closeModal() {
  state.modal = null;
  renderModalHost();
  if (lastFocusBeforeModal && typeof lastFocusBeforeModal.focus === 'function') {
    try { lastFocusBeforeModal.focus(); } catch {}
  }
  lastFocusBeforeModal = null;
}

function hasActiveRecordingState() {
  return state.recorder.status === 'starting'
    || state.recorder.status === 'recording'
    || state.recorder.status === 'paused'
    || state.recorder.status === 'stopping'
    || state.recorder.status === 'uploading'
    || Boolean(state.recorder.blob);
}

function guardDirtyNavigation(proceed) {
  if (state.view === 'write' && (state.composer.dirty || hasActiveRecordingState()) && !state.composer.saving) {
    openModal({
      kind: 'confirm',
      title: hasActiveRecordingState() ? 'Discard active recording & unsaved edits?' : 'Discard unsaved changes?',
      message: hasActiveRecordingState()
        ? 'Leaving now will stop and discard your un-uploaded podcast recording and any unsaved edits.'
        : 'You have unsaved edits in your post. Leaving now will discard them.',
      confirmLabel: 'Discard & leave',
      danger: true,
      onConfirm: () => {
        resetRecorderState();
        state.composer.dirty = false;
        closeModal();
        proceed();
      },
    });
    return;
  }
  proceed();
}

function s3StatusSummary() {
  if (state.s3.checking) return 'Checking S3 storage...';
  if (state.s3.ready) return `S3 ready (${state.s3.bucket})`;
  if (state.s3.reason === 'auth') return 'S3 check unauthorized (re-login to upload)';
  if (state.s3.reason === 'network') return 'Could not reach ship storage — retry to upload';
  return 'S3 not configured (%storage) — local download still works';
}

function updateS3StatusDom() {
  const recLbl = $('#rec-s3-label', mainEl);
  if (recLbl) recLbl.textContent = s3StatusSummary();
  const upBtn = $('#rec-upload-btn', mainEl);
  if (upBtn && state.recorder.status === 'recorded') {
    upBtn.disabled = !state.s3.ready;
  }
  const modLbl = $('#media-s3-status', modalHostEl);
  if (modLbl) {
    modLbl.textContent = state.s3.ready
      ? `Bucket: ${state.s3.bucket}`
      : state.s3.checking
      ? 'Checking S3...'
      : 'Requires %storage S3';
  }
}

// Checks %storage readiness without storing secretAccessKey in `state`.
// Deduplicates concurrent probes and updates status labels in place without
// blowing away composer focus or active audio playback.
async function ensureS3Status(force = false) {
  if (!force && state.s3.checked) return state.s3.ready;
  if (s3InFlightPromise) return s3InFlightPromise;
  state.s3.checking = true;
  updateS3StatusDom();
  s3InFlightPromise = (async () => {
    try {
      const res = await loadS3Config();
      state.s3.checked = true;
      state.s3.ready = Boolean(res && res.ok);
      state.s3.bucket = res && res.ok ? String(res.cfg.bucket || '') : '';
      state.s3.reason = res && !res.ok ? String(res.reason || 'unconfigured') : '';
      return state.s3.ready;
    } finally {
      state.s3.checking = false;
      s3InFlightPromise = null;
      updateS3StatusDom();
    }
  })();
  return s3InFlightPromise;
}

// Fetches fresh S3 credentials on demand for an upload and drops them as soon
// as the upload resolves, keeping secrets out of long-lived page state.
async function fetchFreshS3Config() {
  const res = await loadS3Config();
  state.s3.checked = true;
  state.s3.ready = Boolean(res && res.ok);
  state.s3.bucket = res && res.ok ? String(res.cfg.bucket || '') : '';
  state.s3.reason = res && !res.ok ? String(res.reason || 'unconfigured') : '';
  updateS3StatusDom();
  return res;
}

async function loadPaywallSettings() {
  try {
    const r = await apiJson(`${API}/paywall-settings`);
    if (r.ok && r.data && typeof r.data === 'object') {
      state.paywallSettings = {
        loaded: true,
        configured: Boolean(r.data.configured),
        btcpay_url: String(r.data.btcpay_url || ''),
        btcpay_store: String(r.data.btcpay_store || ''),
        key_set: Boolean(r.data.key_set),
        hook_set: Boolean(r.data.hook_set),
        site_url: String(r.data.site_url || ''),
        webhook_path: String(r.data.webhook_path || '/apps/lattice/hooks/btcpay'),
      };
      if (state.view === 'studio') renderMain();
      const pwHint = $('#comp-pw-conn', mainEl);
      if (pwHint) {
        pwHint.innerHTML = state.paywallSettings.configured
          ? `BTCPay connected (${escHtml(state.paywallSettings.btcpay_url)}). Gates the web post, podcast, or video behind one Bitcoin payment.`
          : `BTCPay Server is not configured yet. <button type="button" class="pub-text-btn" data-action="paywall-settings">Configure BTCPay &#8594;</button>`;
      }
    }
  } catch { /* ignore if route absent on older host */ }
}

function stopAudioMeter() {
  if (activeMeterRaf && typeof cancelAnimationFrame === 'function') {
    cancelAnimationFrame(activeMeterRaf);
  }
  activeMeterRaf = null;
  if (activeAudioCtx) {
    try { activeAudioCtx.close(); } catch {}
    activeAudioCtx = null;
  }
}

function stopRecorderHardware() {
  clearInterval(activeRecTimer);
  activeRecTimer = null;
  stopAudioMeter();
  if (activeMediaStream) {
    try {
      for (const track of activeMediaStream.getTracks()) track.stop();
    } catch {}
    activeMediaStream = null;
  }
  activeMediaRecorder = null;
}

function revokeRecorderBlob() {
  if (state.recorder.blobUrl && typeof URL !== 'undefined' && URL.revokeObjectURL) {
    try { URL.revokeObjectURL(state.recorder.blobUrl); } catch {}
  }
  state.recorder.blob = null;
  state.recorder.blobUrl = '';
}

function resetRecorderState(keepOpen = false) {
  recSessionSeq++;
  if (activeUploadAbort) {
    try { activeUploadAbort.abort(); } catch {}
    activeUploadAbort = null;
  }
  if (activeMediaRecorder && activeMediaRecorder.state !== 'inactive') {
    try { activeMediaRecorder.stop(); } catch {}
  }
  stopRecorderHardware();
  revokeRecorderBlob();
  recStartedMs = 0;
  recAccumMs = 0;
  state.recorder = {
    open: Boolean(keepOpen),
    status: 'idle',
    elapsedSec: 0,
    level: 0,
    mimeType: '',
    contentType: 'audio/webm',
    ext: 'weba',
    formatLabel: 'Audio',
    blob: null,
    blobUrl: '',
    caption: '',
    error: '',
  };
}

function updateRecorderLiveDom() {
  const timerEl = $('#rec-timer', mainEl);
  if (timerEl) timerEl.textContent = formatDuration(state.recorder.elapsedSec);
  const barEl = $('#rec-meter-fill', mainEl);
  if (barEl) barEl.style.width = Math.round(Math.min(1, Math.max(0, state.recorder.level)) * 100) + '%';
}

function startAudioMeter(stream, sessionId) {
  stopAudioMeter();
  const AudioCtx = (typeof window !== 'undefined' && (window.AudioContext || window.webkitAudioContext)) || null;
  if (!AudioCtx || !stream) return;
  try {
    const ctx = new AudioCtx();
    const src = ctx.createMediaStreamSource(stream);
    const analyser = ctx.createAnalyser();
    analyser.fftSize = 256;
    src.connect(analyser);
    activeAudioCtx = ctx;
    const buf = new Uint8Array(analyser.frequencyBinCount);
    const tick = () => {
      if (sessionId !== recSessionSeq || activeAudioCtx !== ctx || state.recorder.status !== 'recording') {
        state.recorder.level = 0;
        updateRecorderLiveDom();
        return;
      }
      analyser.getByteTimeDomainData(buf);
      let sumSq = 0;
      for (let i = 0; i < buf.length; i++) {
        const v = (buf[i] - 128) / 128;
        sumSq += v * v;
      }
      const rms = Math.sqrt(sumSq / buf.length);
      state.recorder.level = Math.min(1, rms * 3.5);
      updateRecorderLiveDom();
      if (typeof requestAnimationFrame === 'function') {
        activeMeterRaf = requestAnimationFrame(tick);
      }
    };
    if (typeof requestAnimationFrame === 'function') {
      activeMeterRaf = requestAnimationFrame(tick);
    }
  } catch { /* level meter is optional */ }
}

async function startPodcastRecording() {
  if (state.recorder.status === 'starting' || state.recorder.status === 'recording' || state.recorder.status === 'uploading') {
    return;
  }
  state.recorder.error = '';
  if (!navigator.mediaDevices || typeof navigator.mediaDevices.getUserMedia !== 'function' || typeof MediaRecorder === 'undefined') {
    state.recorder.error = 'Audio recording is not supported in this browser (or requires HTTPS / localhost).';
    renderMain();
    return;
  }
  revokeRecorderBlob();
  const mySession = ++recSessionSeq;
  const sessionChunks = [];
  let sessionFailed = false;
  recAccumMs = 0;
  state.recorder.status = 'starting';
  renderMain();

  const chosen = chooseRecordingFormat(MediaRecorder);
  let stream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  } catch (err) {
    if (mySession !== recSessionSeq) return;
    state.recorder.status = 'idle';
    const name = err && err.name;
    state.recorder.error = name === 'NotAllowedError'
      ? 'Microphone permission was denied. Allow microphone access in your browser and try again.'
      : name === 'NotFoundError'
      ? 'No microphone was found on this device.'
      : `Could not start microphone: ${String(err && err.message ? err.message : err)}`;
    renderMain();
    return;
  }

  // If user closed, cancelled, or started another recording while waiting for mic prompt
  if (mySession !== recSessionSeq) {
    try { for (const t of stream.getTracks()) t.stop(); } catch {}
    return;
  }

  let mr;
  try {
    mr = chosen.mimeType ? new MediaRecorder(stream, { mimeType: chosen.mimeType }) : new MediaRecorder(stream);
  } catch {
    try {
      mr = new MediaRecorder(stream);
    } catch (err) {
      try { for (const t of stream.getTracks()) t.stop(); } catch {}
      state.recorder.status = 'idle';
      state.recorder.error = `Could not initialize audio recorder: ${String(err && err.message ? err.message : err)}`;
      renderMain();
      return;
    }
  }

  // Derive final format from the instantiated MediaRecorder's actual mimeType
  const fmt = formatFromMime(mr.mimeType, chosen);

  activeMediaStream = stream;
  activeMediaRecorder = mr;
  state.recorder.mimeType = mr.mimeType || fmt.mimeType;
  state.recorder.contentType = fmt.contentType;
  state.recorder.ext = fmt.ext;
  state.recorder.formatLabel = fmt.label;
  state.recorder.status = 'recording';
  state.recorder.elapsedSec = 0;
  state.recorder.level = 0;
  if (!state.recorder.caption) {
    state.recorder.caption = state.composer.title.trim() || 'Podcast Episode';
  }
  recStartedMs = Date.now();

  mr.ondataavailable = (ev) => {
    if (mySession !== recSessionSeq) return;
    if (ev && ev.data && ev.data.size > 0) sessionChunks.push(ev.data);
  };
  mr.onerror = () => {
    if (mySession !== recSessionSeq) return;
    sessionFailed = true;
    stopRecorderHardware();
    state.recorder.status = 'idle';
    state.recorder.error = 'Recording stopped due to a browser audio error.';
    renderMain();
  };
  mr.onstop = () => {
    if (mySession !== recSessionSeq) return;
    stopRecorderHardware();
    if (sessionFailed) return;
    const finalFmt = formatFromMime(mr.mimeType, fmt);
    state.recorder.contentType = finalFmt.contentType;
    state.recorder.ext = finalFmt.ext;
    state.recorder.formatLabel = finalFmt.label;
    const blob = new Blob(sessionChunks, { type: finalFmt.contentType || 'audio/webm' });
    if (!blob.size) {
      state.recorder.status = 'idle';
      state.recorder.error = 'Recording was empty. Check your microphone input and try again.';
      renderMain();
      return;
    }
    state.recorder.blob = blob;
    state.recorder.blobUrl = (typeof URL !== 'undefined' && URL.createObjectURL) ? URL.createObjectURL(blob) : '';
    state.recorder.status = 'recorded';
    state.recorder.level = 0;
    renderMain();
  };

  mr.start(1000);
  activeRecTimer = setInterval(() => {
    if (mySession !== recSessionSeq) return;
    if (state.recorder.status === 'recording') {
      state.recorder.elapsedSec = Math.floor((recAccumMs + (Date.now() - recStartedMs)) / 1000);
      updateRecorderLiveDom();
    }
  }, 250);
  startAudioMeter(stream, mySession);
  renderMain();
}

function togglePausePodcastRecording() {
  const mr = activeMediaRecorder;
  if (!mr) return;
  const mySession = recSessionSeq;
  if (state.recorder.status === 'recording' && typeof mr.pause === 'function') {
    mr.pause();
    recAccumMs += Date.now() - recStartedMs;
    state.recorder.elapsedSec = Math.floor(recAccumMs / 1000);
    state.recorder.status = 'paused';
    state.recorder.level = 0;
    stopAudioMeter();
    renderMain();
  } else if (state.recorder.status === 'paused' && typeof mr.resume === 'function') {
    mr.resume();
    recStartedMs = Date.now();
    state.recorder.status = 'recording';
    startAudioMeter(activeMediaStream, mySession);
    renderMain();
  }
}

function stopPodcastRecording() {
  if (!activeMediaRecorder || activeMediaRecorder.state === 'inactive' || state.recorder.status === 'stopping') return;
  if (state.recorder.status === 'recording') {
    recAccumMs += Date.now() - recStartedMs;
    recStartedMs = Date.now();
  }
  state.recorder.elapsedSec = Math.max(1, Math.floor(recAccumMs / 1000));
  state.recorder.status = 'stopping';
  stopAudioMeter();
  try { activeMediaRecorder.stop(); } catch {}
}

async function uploadRecordedPodcast() {
  const rec = state.recorder;
  if (!rec.blob || rec.status === 'uploading') return;
  const mySession = recSessionSeq;
  const myComposer = composerSeq;
  const blobToUpload = rec.blob;
  const extToUse = rec.ext;
  const ctToUse = rec.contentType;
  const caption = (rec.caption || state.composer.title || 'Podcast Episode').trim();
  rec.error = '';
  rec.status = 'uploading';
  const abortCtl = typeof AbortController !== 'undefined' ? new AbortController() : null;
  activeUploadAbort = abortCtl;
  renderMain();
  try {
    const s3res = await fetchFreshS3Config();
    if (mySession !== recSessionSeq || myComposer !== composerSeq) return;
    if (!s3res || !s3res.ok) {
      const msg = s3res && s3res.reason === 'auth'
        ? 'Session unauthorized to read %storage credentials. Sign in again and retry.'
        : s3res && s3res.reason === 'network'
        ? 'Could not reach your ship to read %storage settings. Check your connection and retry.'
        : 'S3 storage is not configured on this ship. Configure %storage in Urbit settings, or download your recording locally.';
      throw new Error(msg);
    }
    const fname = recordingFilename(caption, extToUse);
    const up = await uploadBlobToS3(blobToUpload, fname, s3res, {
      contentType: ctToUse,
      signal: abortCtl ? abortCtl.signal : undefined,
    });
    if (mySession !== recSessionSeq || myComposer !== composerSeq) return;
    const snippet = formatMediaSnippet('audio', up.url, caption);
    if (!snippet) throw new Error('Uploaded S3 URL could not be formatted for embedding.');
    if (!state.composer.title.trim() && caption) {
      state.composer.title = caption;
    }
    activeUploadAbort = null;
    resetRecorderState(false);
    insertAtSavedCursor(`\n\n${snippet}\n\n`);
    showToast('Podcast audio uploaded to S3 and embedded!', 'ok');
    renderMain();
  } catch (err) {
    if (activeUploadAbort === abortCtl) activeUploadAbort = null;
    if (mySession !== recSessionSeq || myComposer !== composerSeq) return;
    state.recorder.status = 'recorded';
    state.recorder.error = String(err && err.message ? err.message : err);
    renderMain();
  }
}

async function uploadMediaFileToS3(file, preferredKind, caption) {
  if (!file) return false;
  const actualKind = pubS3MediaKind(pubS3Ext(file.name), file.type);
  if (actualKind === 'file') {
    showToast(`Unsupported media file type (${file.name}). Choose an audio, video, or raster image file.`, 'error');
    return false;
  }
  if (preferredKind && actualKind !== preferredKind) {
    showToast(`Expected a ${preferredKind} file, but "${file.name}" is ${actualKind}.`, 'error');
    return false;
  }
  const myComposer = composerSeq;
  const s3res = await fetchFreshS3Config();
  if (myComposer !== composerSeq) return false;
  if (!s3res || !s3res.ok) {
    showToast('Configure %storage S3 on your ship to upload media files directly.', 'error');
    return false;
  }
  try {
    showToast(`Uploading ${file.name} to S3...`, 'info');
    const up = await uploadBlobToS3(file, file.name, s3res);
    if (myComposer !== composerSeq) return false;
    const label = (caption || humanizePath(file.name.replace(/\.[^.]+$/, ''))).trim();
    const snippet = formatMediaSnippet(actualKind, up.url, label);
    if (!snippet) throw new Error('Could not embed uploaded URL.');
    closeModal();
    insertAtSavedCursor(`\n\n${snippet}\n\n`);
    showToast(`Uploaded ${file.name} to S3 and embedded!`, 'ok');
    return true;
  } catch (err) {
    if (myComposer !== composerSeq) return false;
    showToast(String(err && err.message ? err.message : err), 'error');
    return false;
  }
}

function openPaywallSettingsModal() {
  const modalObj = { kind: 'paywall-settings', saving: false, dirty: false, error: '' };
  openModal(modalObj);
  loadPaywallSettings().then(() => {
    if (state.modal === modalObj && !modalObj.dirty && !modalObj.saving) {
      renderModalHost();
    }
  });
}

async function bootData() {
  state.loading = true;
  state.loadError = '';
  render();
  try {
    const [disc, dump, bms] = await Promise.all([
      apiJson(`${API}/discover`),
      apiJson(`${API}/page-dump`),
      apiJson(`${API}/bookmarks`),
    ]);
    if (disc.ok && disc.data) {
      state.our = disc.data.our || '';
      if (Array.isArray(disc.data.categories) && disc.data.categories.length) {
        state.categories = disc.data.categories;
      }
      state.creators = Array.isArray(disc.data.creators) ? disc.data.creators : [];
      state.featured = Array.isArray(disc.data.featured) ? disc.data.featured : [];
      state.follows = new Set(Array.isArray(disc.data.follows) ? disc.data.follows : []);
      state.folderFollows = Array.isArray(disc.data.folder_follows) ? disc.data.folder_follows : [];
    } else if (!disc.ok) {
      state.loadError = disc.error || 'Could not load discovery catalog.';
    }
    if (dump.ok && dump.data && Array.isArray(dump.data.nodes)) {
      state.localPages = dump.data.nodes.filter((n) => n && n.page).map(enrichLocalNode);
    }
    if (bms.ok && bms.data && Array.isArray(bms.data.items)) {
      state.bookmarks = bms.data.items;
    }
    loadPaywallSettings();
    state.loaded = true;
  } catch (err) {
    state.loadError = String(err && err.message ? err.message : err);
  } finally {
    state.loading = false;
    syncFromHash();
  }
}

async function refreshLocalPages() {
  const dump = await apiJson(`${API}/page-dump`);
  if (dump.ok && dump.data && Array.isArray(dump.data.nodes)) {
    state.localPages = dump.data.nodes.filter((n) => n && n.page).map(enrichLocalNode);
  }
}

async function toggleFollow(ship) {
  const s = String(ship || '').trim().toLowerCase();
  if (!isShipHandle(s)) {
    showToast('Enter a valid ship name like ~nisfeb', 'error');
    return;
  }
  if (inFlightFollows.has(s)) return;
  inFlightFollows.add(s);

  const was = state.follows.has(s);
  if (was) state.follows.delete(s);
  else state.follows.add(s);
  renderMain();

  try {
    const ep = was ? 'unfollow' : 'follow';
    const r = await apiJson(`${API}/${ep}?ship=${encodeURIComponent(s)}`, { method: 'POST' });
    if (!r.ok) {
      if (was) state.follows.add(s);
      else state.follows.delete(s);
      showToast(r.error || `Could not ${ep} ${s}`, 'error');
      renderMain();
      return;
    }
    showToast(was ? `Unfollowed ${s}` : `Following ${s}`, 'ok');
  } finally {
    inFlightFollows.delete(s);
  }
}

async function toggleBookmark(url, title) {
  const u = String(url || '').trim();
  if (!u || inFlightBookmarks.has(u)) return;
  inFlightBookmarks.add(u);

  const was = isBookmarked(u);
  const prev = state.bookmarks.slice();
  if (was) {
    state.bookmarks = state.bookmarks.filter((b) => b.url !== u);
  } else {
    state.bookmarks = [{ url: u, title: title || u, folder: '' }, ...state.bookmarks];
  }
  renderMain();

  try {
    const qs = new URLSearchParams({ url: u });
    if (!was && title) qs.set('title', title);
    const r = await apiJson(`${API}/${was ? 'unbookmark' : 'bookmark'}?${qs.toString()}`, { method: 'POST' });
    if (!r.ok) {
      state.bookmarks = prev;
      showToast(r.error || 'Could not update saved posts', 'error');
      renderMain();
      return;
    }
    try {
      const raw = localStorage.latBm;
      const d = raw ? JSON.parse(raw) : null;
      const had = Boolean(d && Array.isArray(d.u) && typeof d.t === 'number' && d.t > 0);
      let list = d && Array.isArray(d.u) ? d.u.slice() : [];
      if (was) list = list.filter((x) => x !== u);
      else if (!list.includes(u)) list.push(u);
      localStorage.latBm = JSON.stringify({ t: had ? d.t : 0, u: list });
    } catch { /* ignore storage errors */ }
    showToast(was ? 'Removed from Saved' : 'Saved to your reading list', 'ok');
  } finally {
    inFlightBookmarks.delete(u);
  }
}

function requestPublishToggle(node) {
  if (!node || !node.path || !isUserPostNode(node, false)) return;
  const vis = normalizeVisibility(node.share);
  const title = (node._meta && node._meta.title) || node.dname || node.path;
  if (!vis.published) {
    openModal({
      kind: 'confirm',
      title: 'Publish to the public web?',
      message: `Make "${title}" (/${node.path}) publicly readable on the web and the Urbit network?`,
      confirmLabel: 'Publish now',
      danger: false,
      onConfirm: async () => {
        closeModal();
        await applyPublishToggle(node, 'clearweb');
      },
    });
    return;
  }
  openModal({
    kind: 'confirm',
    title: 'Move post back to Drafts?',
    message: `Unpublish "${title}" (/${node.path}) so only you can view it?`,
    confirmLabel: 'Unpublish',
    danger: false,
    onConfirm: async () => {
      closeModal();
      await applyPublishToggle(node, 'private');
    },
  });
}

async function applyPublishToggle(node, nextMode) {
  const r = await apiClient.setShare({ name: node.path, mode: nextMode });
  if (!r.ok) {
    showToast(r.error || 'Could not update visibility', 'error');
    return;
  }
  node.share = nextMode;
  renderMain();
  showToast(nextMode === 'clearweb' ? 'Published! Use Copy Link to share.' : 'Moved back to Drafts', 'ok');
}

function confirmDeletePost(node) {
  if (!node || !node.path) return;
  const title = (node._meta && node._meta.title) || node.dname || node.path;
  openModal({
    kind: 'confirm',
    title: 'Delete post?',
    message: `Delete "${title}" (/${node.path})? This removes the page from your ship.`,
    confirmLabel: 'Delete post',
    danger: true,
    onConfirm: async () => {
      const r = await apiJson(`${API}/page-del?name=${encodeURIComponent(node.path)}`, { method: 'POST' });
      closeModal();
      if (!r.ok) {
        showToast(r.error || 'Could not delete post', 'error');
        renderMain();
        return;
      }
      state.localPages = state.localPages.filter((p) => p.path !== node.path);
      showToast('Post deleted', 'ok');
      renderMain();
    },
  });
}

function openNewComposer(opts = {}) {
  guardDirtyNavigation(() => {
    navSeq++;
    composerSeq++;
    resetRecorderState(Boolean(opts.record));
    state.composer = {
      loading: false,
      isNew: true,
      path: '',
      customPath: false,
      type: 'md',
      title: '',
      origTitle: '',
      hasHeading: true,
      subtitle: '',
      body: '',
      visibility: 'clearweb',
      initialVisibility: 'private',
      allowComments: true,
      initialComments: true,
      paywallEnabled: false,
      paywallAmountInput: '5000',
      paywallSatsInput: '5000',
      paywallUsdInput: '5.00',
      paywallCurrency: 'sats',
      paywallTeaser: '',
      initialPaywall: normalizePaywall(null),
      baseRev: null,
      mode: 'write',
      saving: false,
      dirty: false,
      publishedResult: null,
      error: '',
      selStart: null,
      selEnd: null,
    };
    if (opts.record) ensureS3Status();
    navigate(opts.record ? '#write?record=1' : '#write');
  });
}

async function openEditComposer(path) {
  const cleanPath = String(path || '').replace(/^\/+/, '');
  if (!cleanPath) {
    openNewComposer();
    return;
  }
  const seq = ++navSeq;
  composerSeq++;
  resetRecorderState(false);
  state.view = 'write';
  state.composer = {
    loading: true,
    isNew: false,
    path: cleanPath,
    customPath: true,
    type: 'md',
    title: '',
    subtitle: '',
    body: '',
    visibility: 'private',
    initialVisibility: 'private',
    allowComments: true,
    initialComments: true,
    paywallEnabled: false,
    paywallAmountInput: '5000',
    paywallSatsInput: '5000',
    paywallUsdInput: '5.00',
    paywallCurrency: 'sats',
    paywallTeaser: '',
    initialPaywall: normalizePaywall(null),
    baseRev: null,
    mode: 'write',
    saving: false,
    dirty: false,
    publishedResult: null,
    error: '',
    selStart: null,
    selEnd: null,
  };
  render();

  const r = await apiJson(`${API}/page-source?name=${encodeURIComponent(cleanPath)}&render=0`);
  if (seq !== navSeq) return;
  if (!r.ok || !r.data) {
    state.composer.loading = false;
    showToast(r.error || 'Could not open post for editing', 'error');
    navigate('#studio');
    return;
  }
  if (!isEditablePostKind(r.data.kind)) {
    state.composer.loading = false;
    showToast(`/${cleanPath} is a ${r.data.kind || 'custom'} file. Edit it in Workspace.`, 'info');
    navigate('#studio');
    return;
  }
  const existingNode = state.localPages.find((n) => n.path === cleanPath);
  const parsed = parsePostDoc(r.data.body || '', existingNode && existingNode.dname, cleanPath);
  const vis = normalizeVisibility(r.data.share);
  const commentsFlag = Boolean(r.data.comments);
  const pw = normalizePaywall(r.data.paywall);
  const amtStr = pw.enabled ? formatPaywallAmountInput(pw.amount, pw.currency) : (pw.currency === 'usd' ? '5.00' : '5000');
  state.composer = {
    loading: false,
    isNew: false,
    path: cleanPath,
    customPath: true,
    type: r.data.kind === 'gmi' ? 'gmi' : 'md',
    title: parsed.title,
    origTitle: parsed.title,
    hasHeading: parsed.hasHeading,
    subtitle: parsed.subtitle,
    body: parsed.hasHeading ? parsed.bodyWithoutHeader : (r.data.body || ''),
    visibility: vis.mode,
    initialVisibility: vis.mode,
    allowComments: commentsFlag,
    initialComments: commentsFlag,
    paywallEnabled: pw.enabled,
    paywallAmountInput: amtStr,
    paywallSatsInput: pw.enabled && pw.currency === 'sats' ? amtStr : '5000',
    paywallUsdInput: pw.enabled && pw.currency === 'usd' ? amtStr : '5.00',
    paywallCurrency: pw.currency,
    paywallTeaser: pw.teaser,
    initialPaywall: pw,
    baseRev: typeof r.data.rev === 'number' ? r.data.rev : null,
    mode: 'write',
    saving: false,
    dirty: false,
    publishedResult: null,
    error: '',
    selStart: null,
    selEnd: null,
  };
  renderMain();
}

function composerIncludeHeading(c) {
  return Boolean(c.isNew || c.hasHeading !== false || String(c.title || '').trim() !== String(c.origTitle || '').trim());
}

async function runPublish(overrideVisibility) {
  const c = state.composer;
  if (c.saving || c.loading) return;
  const vis = overrideVisibility || c.visibility;
  const pwAmount = c.paywallEnabled
    ? parsePaywallAmountInput(c.paywallAmountInput, c.paywallCurrency)
    : 0;
  const pwDraft = {
    enabled: Boolean(c.paywallEnabled),
    amount: pwAmount,
    currency: c.paywallCurrency,
    teaser: c.paywallTeaser,
  };
  const pwValid = validatePaywallDraft(pwDraft);
  let paywallArg = null;
  let skippedInvalidDraftPwErr = '';
  if (pwValid.ok) {
    paywallArg = pwValid.config;
  } else if (vis === 'private') {
    // Let creators save a private draft even with an unfinished paywall config,
    // without touching or marking the server paywall state as synced.
    skippedInvalidDraftPwErr = pwValid.error || 'Paywall settings were not saved.';
  } else {
    c.error = pwValid.error;
    renderMain();
    return;
  }
  c.saving = true;
  c.error = '';
  c.publishedResult = null;
  renderMain();
  const includeHeading = composerIncludeHeading(c);
  try {
    const result = await publishPostWorkflow(apiClient, {
      path: c.customPath ? c.path : defaultPostPath(c.title),
      type: c.type || 'md',
      title: c.title,
      subtitle: c.subtitle,
      body: c.body,
      includeHeading,
      visibility: vis,
      initialVisibility: c.initialVisibility,
      allowComments: c.allowComments,
      initialComments: c.initialComments,
      paywall: paywallArg,
      initialPaywall: c.initialPaywall,
      isNew: c.isNew,
      baseRev: c.baseRev,
      origin: location.origin,
      ship: state.our,
    });
    c.isNew = false;
    c.hasHeading = includeHeading;
    c.origTitle = c.title;
    c.path = result.path;
    c.customPath = true;
    c.visibility = result.visibility;
    c.initialVisibility = result.visibility;
    c.initialComments = c.allowComments;
    if (result.paywall && !result.paywallWarning && !skippedInvalidDraftPwErr) {
      c.initialPaywall = result.paywall;
    }
    c.baseRev = result.rev;
    c.dirty = false;
    c.publishedResult = result;
    if (skippedInvalidDraftPwErr) {
      showToast(`Draft saved (paywall not updated: ${skippedInvalidDraftPwErr})`, 'info');
    } else if (result.paywallWarning) {
      showToast(`Post saved, but paywall warning: ${result.paywallWarning}`, 'error');
    } else if (result.commentsWarning) {
      showToast('Post saved, but comments setting could not be updated.', 'error');
    } else {
      showToast(vis === 'private' ? 'Draft saved' : 'Published!', 'ok');
    }
    // Refresh post list independently so a transient fetch error never overwrites success
    refreshLocalPages().then(() => { if (state.view === 'studio') renderMain(); }).catch(() => {});
  } catch (err) {
    if (err && err.saved && err.savedPath) {
      c.isNew = false;
      c.path = err.savedPath;
      c.customPath = true;
      if (typeof err.savedRev === 'number') c.baseRev = err.savedRev;
    }
    c.error = String(err && err.message ? err.message : err);
  } finally {
    c.saving = false;
    renderMain();
  }
}

function triggerPrimaryPublish() {
  const vis = state.composer.visibility === 'private' ? 'clearweb' : state.composer.visibility;
  runPublish(vis);
}

function triggerDraftOrUnpublish() {
  const c = state.composer;
  const currentlyLive = !c.isNew && normalizeVisibility(c.visibility).published;
  if (currentlyLive) {
    openModal({
      kind: 'confirm',
      title: 'Save and unpublish?',
      message: 'This post is currently published. Saving as a draft will take it offline until you publish again.',
      confirmLabel: 'Save & Unpublish',
      danger: false,
      onConfirm: () => {
        closeModal();
        runPublish('private');
      },
    });
    return;
  }
  runPublish('private');
}

async function openReader(target) {
  const seq = ++navSeq;
  state.view = 'read';
  state.readerTarget = target;
  state.readerLoading = true;
  state.readerError = '';
  state.readerDoc = null;
  state.readerAllowRemoteMedia = false;
  state.readerCommentText = '';
  render();

  if (target.startsWith('local:')) {
    const path = target.slice(6);
    const [r, cmtRes] = await Promise.all([
      apiJson(`${API}/page-source?name=${encodeURIComponent(path)}&render=0`),
      apiJson(`${API}/page-comments?name=${encodeURIComponent(path)}`).catch(() => ({ ok: false })),
    ]);
    if (seq !== navSeq) return;
    state.readerLoading = false;
    if (!r.ok || !r.data) {
      state.readerError = r.error || 'Could not load this post.';
      renderMain();
      return;
    }
    const localNode = state.localPages.find((n) => n.path === path);
    const parsed = parsePostDoc(r.data.body || '', localNode && localNode.dname, path);
    const vis = normalizeVisibility(r.data.share);
    const links = buildShareLinks({ origin: location.origin, ship: state.our, path, mode: vis.mode });
    const commentsList = cmtRes && cmtRes.ok && cmtRes.data && Array.isArray(cmtRes.data.comments)
      ? cmtRes.data.comments
      : [];
    state.readerDoc = {
      isLocal: true,
      path,
      url: links.urbUrl || (state.our ? `urb://${state.our}/${encodePathSegments(path)}` : ''),
      ship: state.our,
      author: state.our || 'You',
      title: parsed.title,
      subtitle: parsed.subtitle,
      body: r.data.body || '',
      mode: r.data.kind || 'md',
      share: vis.mode,
      commentsOpen: Boolean(r.data.comments),
      comments: commentsList,
      paywall: normalizePaywall(r.data.paywall),
      clearweb: links.webUrl,
      summary: parsed.excerpt,
      words: parsed.words,
      readMinutes: parsed.readMinutes,
      rev: r.data.rev,
    };
    renderMain();
    return;
  }

  const featured = findFeaturedByUrl(target);
  const r = await apiJson(`${API}/urb-read?url=${encodeURIComponent(target)}`);
  if (seq !== navSeq) return;
  state.readerLoading = false;

  if (!r.ok || !r.data) {
    state.readerError = r.error || 'This creator\'s server could not be reached right now.';
    if (featured) {
      state.readerDoc = {
        isLocal: false,
        offlineFallback: true,
        url: featured.url,
        ship: featured.ship,
        author: featured.author,
        title: featured.title,
        subtitle: featured.summary,
        body: '',
        mode: 'md',
        clearweb: featured.clearweb || '',
        summary: featured.summary,
        comments: [],
        commentsOpen: false,
      };
    }
    renderMain();
    return;
  }

  const d = r.data;
  if (d.kind === 'folder' && Array.isArray(d.entries)) {
    const shp = d.ship || (featured && featured.ship) || '';
    const creator = findCreator(shp);
    state.readerDoc = {
      isLocal: Boolean(d.own),
      isFolder: true,
      url: d.url || target,
      ship: shp,
      author: (creator && creator.name) || shp,
      title: (featured && featured.title) || humanizePath(d.path || shp),
      subtitle: (featured && featured.summary) || 'Published folder index',
      entries: d.entries,
      clearweb: (featured && featured.clearweb) || '',
      comments: [],
      commentsOpen: false,
    };
    renderMain();
    return;
  }

  const shp = d.ship || (featured && featured.ship) || '';
  const creator = findCreator(shp);
  const body = d.body || '';
  const pathStr = String(d.path || '').replace(/^\/+/, '');
  const parsed = parsePostDoc(body, featured && featured.title, pathStr);
  state.readerDoc = {
    isLocal: Boolean(d.own),
    path: pathStr,
    url: d.url || target,
    ship: shp,
    author: (creator && creator.name) || (featured && featured.author) || shp,
    title: parsed.title,
    subtitle: parsed.subtitle || (featured && featured.summary) || '',
    body,
    mode: d.mode || 'md',
    share: d.own ? 'shared' : 'remote',
    commentsOpen: d['comments-open'] === true,
    comments: Array.isArray(d.comments) ? d.comments : [],
    clearweb: (featured && featured.clearweb) || '',
    summary: parsed.excerpt,
    words: parsed.words,
    readMinutes: parsed.readMinutes,
  };
  renderMain();
}

async function openCreatorProfile(ship) {
  const seq = ++navSeq;
  const s = String(ship || '').trim().toLowerCase();
  state.view = 'creator';
  state.creatorShip = s;
  state.creatorLoading = true;
  state.creatorError = '';
  state.creatorEntries = [];
  render();

  if (!isShipHandle(s)) {
    state.creatorLoading = false;
    state.creatorError = 'Invalid creator address.';
    renderMain();
    return;
  }

  const r = await apiJson(`${API}/urb-read?url=${encodeURIComponent(`urb://${s}`)}&list=1`);
  if (seq !== navSeq) return;
  state.creatorLoading = false;
  if (!r.ok || !r.data) {
    state.creatorError = r.error || 'Could not load live posts from this creator right now.';
    renderMain();
    return;
  }
  state.creatorEntries = Array.isArray(r.data.entries) ? r.data.entries : [];
  renderMain();
}

async function submitReaderComment() {
  const doc = state.readerDoc;
  const text = String(state.readerCommentText || '').trim();
  if (!doc || !text || state.readerCommentBusy) return;
  state.readerCommentBusy = true;
  renderMain();
  try {
    const body = new URLSearchParams({ body: text }).toString();
    const isRemote = !doc.isLocal;
    let url = '';
    if (doc.isLocal && doc.path) {
      url = `${API}/comment?page=${encodeURIComponent(doc.path)}`;
    } else if (doc.ship && doc.path) {
      url = `${API}/comment-remote?ship=${encodeURIComponent(doc.ship)}&page=${encodeURIComponent(doc.path)}&json=1`;
    } else {
      showToast('Comments are not available on this page.', 'error');
      return;
    }
    const resp = await fetch(url, {
      method: 'POST',
      credentials: 'same-origin',
      redirect: 'manual',
      headers: { 'content-type': 'application/x-www-form-urlencoded;charset=UTF-8' },
      body,
    });
    if (isRemote) {
      let data = null;
      try { data = await resp.json(); } catch { data = null; }
      if (resp.ok && data && data.told === true) {
        doc.comments = [
          ...(doc.comments || []),
          { author: state.our || 'you', when: 'just now', body: text, pending: true },
        ];
        state.readerCommentText = '';
        showToast('Comment sent to creator', 'ok');
      } else if (resp.ok && data && data.told === false) {
        showToast('Could not reach creator right now. Try again later.', 'error');
      } else {
        showToast(`Comment failed (${resp.status})`, 'error');
      }
    } else if (resp.ok || resp.status === 303 || resp.type === 'opaqueredirect') {
      doc.comments = [
        ...(doc.comments || []),
        { author: state.our || 'you', when: 'just now', body: text, pending: false },
      ];
      state.readerCommentText = '';
      showToast('Comment posted', 'ok');
    } else {
      showToast(`Comment failed (${resp.status})`, 'error');
    }
  } catch {
    showToast('Could not send comment', 'error');
  } finally {
    state.readerCommentBusy = false;
    renderMain();
  }
}

async function runServerSearch(query, category) {
  const q = String(query || '').trim();
  const seq = ++searchSeq;
  if (!q) {
    state.serverSearch = null;
    state.serverSearchBusy = false;
    renderMain();
    return;
  }
  state.serverSearchBusy = true;
  renderMain();
  try {
    const qs = new URLSearchParams({ q });
    if (category && category !== 'all') qs.set('category', category);
    const r = await apiJson(`${API}/discover-search?${qs.toString()}`);
    if (seq !== searchSeq) return;
    if (r.ok && r.data && state.searchQuery.trim() === q) {
      state.serverSearch = r.data;
    }
  } finally {
    if (seq === searchSeq) {
      state.serverSearchBusy = false;
      if (state.view === 'search') renderMain();
    }
  }
}

function navigate(hash) {
  if (location.hash === hash) {
    syncFromHash();
  } else {
    location.hash = hash;
  }
}

function syncFromHash() {
  const targetHash = location.hash || '#discover';
  if (state.view === 'write' && (state.composer.dirty || hasActiveRecordingState()) && !state.composer.saving && targetHash !== currentHash) {
    if (history && history.replaceState) {
      history.replaceState(null, '', currentHash);
    }
    guardDirtyNavigation(() => navigate(targetHash));
    return;
  }
  if (state.view === 'write' && !targetHash.startsWith('#write')) {
    resetRecorderState(false);
  }
  currentHash = targetHash;
  const raw = targetHash.replace(/^#/, '');
  const [routePart, queryPart] = raw.split('?');
  const segs = routePart.split('/');
  const head = segs[0] || 'discover';
  const rest = segs.slice(1).join('/');
  const params = new URLSearchParams(queryPart || '');

  if (head === 'discover' || head === '') {
    navSeq++;
    state.view = 'discover';
    if (params.has('cat')) state.category = params.get('cat') || 'all';
    render();
    return;
  }
  if (head === 'following') {
    navSeq++;
    state.view = 'following';
    render();
    return;
  }
  if (head === 'saved') {
    navSeq++;
    state.view = 'saved';
    render();
    return;
  }
  if (head === 'studio') {
    navSeq++;
    state.view = 'studio';
    render();
    return;
  }
  if (head === 'search') {
    navSeq++;
    state.view = 'search';
    if (params.has('q')) state.searchQuery = params.get('q') || '';
    if (params.has('cat')) state.category = params.get('cat') || 'all';
    render();
    return;
  }
  if (head === 'write') {
    if (rest) {
      openEditComposer(safeDecode(rest));
    } else {
      navSeq++;
      state.view = 'write';
      if (params.get('record') === '1') {
        state.recorder.open = true;
        ensureS3Status();
        if (history && history.replaceState) {
          history.replaceState(null, '', '#write');
          currentHash = '#write';
        }
      }
      render();
    }
    return;
  }
  if (head === 'read' && rest) {
    openReader(safeDecode(rest));
    return;
  }
  if (head === 'creator' && rest) {
    openCreatorProfile(safeDecode(rest));
    return;
  }
  navSeq++;
  state.view = 'discover';
  render();
}

function insertAtSavedCursor(snippet) {
  const ta = $('#comp-body', mainEl);
  const curText = ta ? ta.value : state.composer.body;
  const start = typeof state.composer.selStart === 'number'
    ? Math.min(state.composer.selStart, curText.length)
    : (ta ? (ta.selectionStart ?? curText.length) : curText.length);
  const end = typeof state.composer.selEnd === 'number'
    ? Math.min(state.composer.selEnd, curText.length)
    : (ta ? (ta.selectionEnd ?? start) : start);
  const next = curText.slice(0, start) + snippet + curText.slice(end);
  state.composer.body = next;
  state.composer.dirty = true;
  state.composer.selStart = start + snippet.length;
  state.composer.selEnd = start + snippet.length;
  if (ta) {
    ta.value = next;
    ta.focus();
    ta.setSelectionRange(state.composer.selStart, state.composer.selEnd);
    updateComposerFooter();
    if (state.composer.mode === 'split') updateComposerPreview();
  } else {
    renderMain();
  }
}

function wrapSelection(prefix, suffix, placeholder) {
  const ta = $('#comp-body', mainEl);
  if (!ta) return;
  const start = ta.selectionStart ?? 0;
  const end = ta.selectionEnd ?? start;
  const sel = ta.value.slice(start, end) || placeholder;
  const next = ta.value.slice(0, start) + prefix + sel + suffix + ta.value.slice(end);
  state.composer.body = next;
  state.composer.dirty = true;
  ta.value = next;
  ta.focus();
  ta.setSelectionRange(start + prefix.length, start + prefix.length + sel.length);
  updateComposerFooter();
  if (state.composer.mode === 'split') updateComposerPreview();
}

function updateComposerFooter() {
  const el = $('#comp-stats', mainEl);
  if (!el) return;
  const md = composePostMarkdown({ ...state.composer, includeHeading: composerIncludeHeading(state.composer) });
  const meta = parsePostDoc(md, state.composer.title, state.composer.path);
  const slug = state.composer.customPath
    ? state.composer.path
    : defaultPostPath(state.composer.title || 'untitled');
  el.textContent = `${meta.words} words · ${meta.readMinutes} min read · /${slug}`;
}

function updateComposerPreview() {
  const el = $('#comp-preview', mainEl);
  if (!el) return;
  const md = composePostMarkdown({ ...state.composer, includeHeading: composerIncludeHeading(state.composer) });
  el.innerHTML = renderRichContent(md, state.composer.type || 'md', { own: true });
}

async function handleImportFile(file) {
  if (!file) return;
  const name = file.name || '';
  const ext = (name.split('.').pop() || '').toLowerCase();
  if (ext === 'md' || ext === 'txt' || ext === 'gmi' || ext === 'markdown') {
    const text = await file.text();
    const stem = name.replace(/\.[^.]+$/, '');
    const parsed = parsePostDoc(text, humanizePath(stem), stem);
    if (!state.composer.title.trim()) state.composer.title = parsed.title;
    if (!state.composer.subtitle.trim() && parsed.subtitle) state.composer.subtitle = parsed.subtitle;
    state.composer.body = state.composer.body.trim()
      ? state.composer.body.trimEnd() + '\n\n' + (parsed.bodyWithoutHeader || text)
      : (parsed.bodyWithoutHeader || text);
    state.composer.dirty = true;
    showToast(`Imported ${name}`, 'ok');
    renderMain();
    return;
  }
  const kind = pubS3MediaKind(pubS3Ext(name), file.type);
  const s3Ready = await ensureS3Status();
  if (s3Ready && (kind === 'audio' || kind === 'video' || kind === 'image')) {
    await uploadMediaFileToS3(file, kind, humanizePath(name.replace(/\.[^.]+$/, '')));
    return;
  }
  const fallbackKind = kind === 'file' ? mediaKindOfUrl(name) : kind;
  showToast(
    `Paste a hosted ${fallbackKind === 'link' ? 'media' : fallbackKind} URL (or configure %storage S3) to embed ${name}.`,
    'info',
  );
  openMediaModal(fallbackKind === 'link' ? 'image' : fallbackKind, humanizePath(name.replace(/\.[^.]+$/, '')));
}

function openMediaModal(mediaKind, presetCaption = '') {
  const ta = $('#comp-body', mainEl);
  if (ta) {
    state.composer.selStart = ta.selectionStart ?? ta.value.length;
    state.composer.selEnd = ta.selectionEnd ?? state.composer.selStart;
  }
  ensureS3Status();
  openModal({ kind: 'media', mediaKind, presetCaption });
}

function renderAvatar(name, accent) {
  const bg = /^#[0-9a-f]{3,6}$/i.test(String(accent || '')) ? accent : 'var(--accent)';
  return `<span class="pub-avatar" style="background:${escAttr(bg)}" aria-hidden="true">${escHtml(initialsOf(name))}</span>`;
}

function renderMediaPill(media) {
  const m = String(media || 'article').toLowerCase();
  if (m === 'audio') return '<span class="pub-pill media-audio">&#9835; Audio</span>';
  if (m === 'video') return '<span class="pub-pill media-video">&#9654; Video</span>';
  if (m === 'guide') return '<span class="pub-pill media-guide">Guide</span>';
  return '<span class="pub-pill">Read</span>';
}

function renderPaywallPill(rawPw) {
  const pw = normalizePaywall(rawPw);
  if (!pw.enabled) return '';
  const price = formatPaywallPrice(pw);
  return `<span class="pub-pill paywall" title="Bitcoin Paywall">&#8383; ${escHtml(price)}</span>`;
}

function renderCreatorCard(c) {
  const following = state.follows.has(String(c.ship || '').toLowerCase());
  return `
    <article class="pub-creator-card">
      <div class="pub-creator-top">
        <button type="button" class="pub-creator-link" data-open-creator="${escAttr(c.ship)}">
          ${renderAvatar(c.name || c.ship, c.accent)}
          <span class="pub-creator-id">
            <strong>${escHtml(c.name || c.ship)}</strong>
            <span class="pub-muted">${escHtml(c.handle || c.ship)}</span>
          </span>
        </button>
        <button type="button" class="pub-btn ${following ? 'following' : 'primary'} sm" data-follow="${escAttr(c.ship)}">
          ${following ? 'Following' : 'Follow'}
        </button>
      </div>
      <p class="pub-creator-bio">${escHtml(c.bio || '')}</p>
      <div class="pub-creator-foot">
        <span class="pub-pill">${escHtml(c.category || 'creator')}</span>
        <button type="button" class="pub-text-btn" data-open-creator="${escAttr(c.ship)}">View publication &#8594;</button>
      </div>
    </article>
  `;
}

function renderFeaturedCard(item) {
  const saved = isBookmarked(item.url);
  return `
    <article class="pub-story-card">
      <div class="pub-story-meta">
        ${renderMediaPill(item.media)}
        <span class="pub-dot">&middot;</span>
        <button type="button" class="pub-author-btn" data-open-creator="${escAttr(item.ship)}">${escHtml(item.author || item.ship)}</button>
        <span class="pub-muted">${escHtml(item.ship)}</span>
      </div>
      <h3><a href="#read/${encodeURIComponent(item.url)}" class="pub-story-title">${escHtml(item.title)}</a></h3>
      <p class="pub-story-summary">${escHtml(item.summary || '')}</p>
      <div class="pub-story-foot">
        <a href="#read/${encodeURIComponent(item.url)}" class="pub-btn sm">Read now</a>
        <button type="button" class="pub-icon-btn ${saved ? 'on' : ''}" data-bookmark-url="${escAttr(item.url)}" data-bookmark-title="${escAttr(item.title)}" title="${saved ? 'Remove from Saved' : 'Save for later'}" aria-label="${saved ? 'Remove from Saved' : 'Save for later'}">
          ${saved ? '&#9733; Saved' : '&#9734; Save'}
        </button>
      </div>
    </article>
  `;
}

function renderDiscoverView() {
  const filtered = searchCatalog({
    query: '',
    category: state.category,
    creators: state.creators,
    featured: state.featured,
    localPages: state.localPages,
  });
  const myPublished = state.localPages
    .filter((n) => isUserPostNode(n, false) && normalizeVisibility(n.share).published)
    .sort((a, b) => daSortKey(b.mtime) - daSortKey(a.mtime))
    .slice(0, 4);

  const cats = CURATED_CATEGORIES.filter((c) => state.categories.includes(c.id) || c.id === 'media' || c.id === 'all');

  return `
    <section class="pub-hero">
      <div class="pub-hero-copy">
        <span class="pub-eyebrow">Sovereign Publishing</span>
        <h1>Read, write, and publish on your own server.</h1>
        <p>Follow independent creators, listen and watch without algorithms, and publish your own posts to the web and the Urbit network in one click.</p>
        <div class="pub-hero-actions">
          <button type="button" class="pub-btn primary lg" data-action="new-post">+ Start a post</button>
          <button type="button" class="pub-btn lg" data-action="new-podcast">&#9679; Record Podcast</button>
          <a href="#studio" class="pub-btn lg">My Posts (${state.localPages.filter((n) => isUserPostNode(n, false)).length})</a>
        </div>
      </div>
      <form class="pub-quick-open" id="quick-open-form">
        <label for="quick-open-input">Open any creator or link</label>
        <div class="pub-quick-row">
          <input id="quick-open-input" type="text" placeholder="~nisfeb or urb://~ship/post" autocomplete="off">
          <button type="submit" class="pub-btn">Open</button>
        </div>
      </form>
    </section>

    <div class="pub-catbar" role="group" aria-label="Categories">
      ${cats.map((c) => `
        <button type="button" aria-pressed="${state.category === c.id ? 'true' : 'false'}"
          class="pub-cat-pill ${state.category === c.id ? 'on' : ''}" data-cat="${escAttr(c.id)}">
          ${escHtml(c.label)}
        </button>
      `).join('')}
    </div>

    ${state.loadError ? `<div class="pub-banner err">${escHtml(state.loadError)}</div>` : ''}

    <section class="pub-section">
      <div class="pub-sec-head">
        <h2>Featured Creators</h2>
        <span class="pub-muted">${filtered.creators.length} creator${filtered.creators.length === 1 ? '' : 's'}</span>
      </div>
      ${filtered.creators.length
        ? `<div class="pub-creator-grid">${filtered.creators.map(renderCreatorCard).join('')}</div>`
        : `<p class="pub-empty">No featured creators in this category yet. Try <strong>All</strong> or search any ~ship above.</p>`}
    </section>

    <section class="pub-section">
      <div class="pub-sec-head">
        <h2>Featured Reading &amp; Guides</h2>
        <span class="pub-muted">${filtered.featured.length} item${filtered.featured.length === 1 ? '' : 's'}</span>
      </div>
      ${filtered.featured.length
        ? `<div class="pub-story-grid">${filtered.featured.map(renderFeaturedCard).join('')}</div>`
        : `<p class="pub-empty">No featured items match this category yet. Publish an audio or video post to see it right here.</p>`}
    </section>

    ${myPublished.length ? `
      <section class="pub-section">
        <div class="pub-sec-head">
          <h2>Your Live Posts</h2>
          <a href="#studio" class="pub-text-btn">Manage all &#8594;</a>
        </div>
        <div class="pub-story-grid">
          ${myPublished.map((n) => {
            const vis = normalizeVisibility(n.share);
            const links = buildShareLinks({ origin: location.origin, ship: state.our, path: n.path, mode: vis.mode });
            const mins = (n._meta && n._meta.readMinutes) || 1;
            return `
              <article class="pub-story-card">
                <div class="pub-story-meta">
                  <span class="pub-badge ${vis.badge}">${escHtml(vis.label)}</span>
                  ${renderPaywallPill(n.paywall)}
                  <span class="pub-dot">&middot;</span>
                  <span class="pub-muted">${mins} min read</span>
                </div>
                <h3><a href="${escAttr(links.readerUrl)}" class="pub-story-title">${escHtml(n._meta.title)}</a></h3>
                <p class="pub-story-summary">${escHtml(n._meta.excerpt || 'Published from your ship.')}</p>
                <div class="pub-story-foot">
                  <a href="${escAttr(links.readerUrl)}" class="pub-btn sm">Read</a>
                  <a href="#write/${encodeURIComponent(n.path)}" class="pub-btn sm">Edit</a>
                  ${links.webUrl ? `<button type="button" class="pub-text-btn" data-copy="${escAttr(links.webUrl)}">Copy link</button>` : ''}
                </div>
              </article>
            `;
          }).join('')}
        </div>
      </section>
    ` : ''}
  `;
}

function renderSearchView() {
  const res = searchCatalog({
    query: state.searchQuery,
    category: state.category,
    creators: state.creators,
    featured: state.featured,
    localPages: state.localPages,
    folderFollows: state.folderFollows,
    bookmarks: state.bookmarks,
  });
  const srv = state.serverSearch;
  const maxQueryStr = (() => {
    const raw = state.searchQuery.trim();
    if (typeof TextEncoder !== 'function') return raw.slice(0, 256);
    const bytes = new TextEncoder().encode(raw);
    if (bytes.length <= 256) return raw;
    return new TextDecoder('utf-8', { fatal: false }).decode(bytes.slice(0, 256)).replace(/\uFFFD+$/, '').trim();
  })();
  if (srv && String(srv.query || '').trim() === maxQueryStr) {
    const qTerms = tokenizeQuery(state.searchQuery);
    const matchesAllTerms = (haystack) => {
      if (!qTerms.length) return false;
      const lc = String(haystack || '').toLowerCase();
      return qTerms.every((t) => lc.includes(t));
    };
    const seenLocal = new Set(res.local.map((n) => n.path));
    for (const hit of srv.local || []) {
      if (!hit || !hit.name || seenLocal.has(hit.name)) continue;
      const knownNode = state.localPages.find((p) => p.path === hit.name);
      if (knownNode && !isUserPostNode(knownNode, false)) continue;
      const title = (knownNode && knownNode._meta && knownNode._meta.title) || humanizePath(hit.name);
      const hay = [title, hit.name, hit.snippet || '', (knownNode && knownNode.body) || ''].join(' ');
      if (!matchesAllTerms(hay)) continue;
      seenLocal.add(hit.name);
      res.local.push({
        path: hit.name,
        kind: (knownNode && knownNode.kind) || 'md',
        share: hit.scope || 'private',
        _meta: { title, excerpt: hit.snippet || '', readMinutes: 1 },
      });
    }
    const seenBm = new Set(res.bookmarks.map((b) => b.url));
    for (const bm of srv.bookmarks || []) {
      if (!bm || !bm.url || seenBm.has(bm.url)) continue;
      if (!matchesAllTerms([bm.title || '', bm.url || '', bm.folder || ''].join(' '))) continue;
      seenBm.add(bm.url);
      res.bookmarks.push(bm);
    }
    res.total =
      res.creators.length +
      res.featured.length +
      res.local.length +
      res.following.length +
      res.bookmarks.length;
  }
  const cats = CURATED_CATEGORIES;
  const q = state.searchQuery.trim();

  return `
    <section class="pub-section">
      <div class="pub-sec-head">
        <h2>${q ? `Search results for "${escHtml(q)}"` : 'Browse & Search'}</h2>
        <span class="pub-muted">${res.total} result${res.total === 1 ? '' : 's'}${state.serverSearchBusy ? ' · searching ship...' : ''}</span>
      </div>
      <div class="pub-catbar" role="group" aria-label="Filter results by category">
        ${cats.map((c) => `
          <button type="button" aria-pressed="${state.category === c.id ? 'true' : 'false'}"
            class="pub-cat-pill ${state.category === c.id ? 'on' : ''}" data-cat="${escAttr(c.id)}">
            ${escHtml(c.label)}
          </button>
        `).join('')}
      </div>

      ${res.directTarget ? `
        <div class="pub-direct-card">
          <div>
            <strong>Direct address detected</strong>
            <p class="pub-muted">${escHtml(res.directTarget.label)}</p>
          </div>
          ${res.directTarget.kind === 'creator'
            ? `<button type="button" class="pub-btn primary" data-open-creator="${escAttr(res.directTarget.ship)}">Open creator ${escHtml(res.directTarget.ship)}</button>`
            : `<a class="pub-btn primary" href="#read/${encodeURIComponent(res.directTarget.url)}">Open page now</a>`}
        </div>
      ` : ''}

      ${res.creators.length ? `
        <div class="pub-search-group">
          <h3>Creators</h3>
          <div class="pub-creator-grid">${res.creators.map(renderCreatorCard).join('')}</div>
        </div>
      ` : ''}

      ${res.featured.length ? `
        <div class="pub-search-group">
          <h3>Featured Pages</h3>
          <div class="pub-story-grid">${res.featured.map(renderFeaturedCard).join('')}</div>
        </div>
      ` : ''}

      ${res.local.length ? `
        <div class="pub-search-group">
          <h3>Your Posts</h3>
          <div class="pub-list">
            ${res.local.map((n) => {
              const vis = normalizeVisibility(n.share);
              const canEdit = isEditablePostKind(n.kind);
              return `
                <div class="pub-list-row">
                  <div class="pub-list-main">
                    <a href="#read/${encodeURIComponent('local:' + n.path)}" class="pub-row-title">${escHtml((n._meta && n._meta.title) || n.path)}</a>
                    <p class="pub-muted">${escHtml((n._meta && n._meta.excerpt) || n.path)}</p>
                  </div>
                  <div class="pub-list-actions">
                    <span class="pub-badge ${vis.badge}">${escHtml(vis.label)}</span>
                    ${canEdit
                      ? `<a href="#write/${encodeURIComponent(n.path)}" class="pub-btn sm">Edit</a>`
                      : `<a href="/apps/lattice/rune" class="pub-btn sm">Workspace</a>`}
                  </div>
                </div>
              `;
            }).join('')}
          </div>
        </div>
      ` : ''}

      ${res.following.length ? `
        <div class="pub-search-group">
          <h3>From Creators You Follow</h3>
          <div class="pub-list">
            ${res.following.map((it) => `
              <div class="pub-list-row">
                <div class="pub-list-main">
                  <a href="#read/${encodeURIComponent(it.url)}" class="pub-row-title">${escHtml(it.title)}</a>
                  <p class="pub-muted">${escHtml(it.host)} &middot; ${escHtml(it.folder)}</p>
                </div>
                <div class="pub-list-actions">
                  ${it.isNew ? '<span class="pub-badge public">New</span>' : ''}
                  <a href="#read/${encodeURIComponent(it.url)}" class="pub-btn sm">Read</a>
                </div>
              </div>
            `).join('')}
          </div>
        </div>
      ` : ''}

      ${res.bookmarks.length ? `
        <div class="pub-search-group">
          <h3>Saved Reading List</h3>
          <div class="pub-list">
            ${res.bookmarks.map((bm) => `
              <div class="pub-list-row">
                <div class="pub-list-main">
                  <a href="#read/${encodeURIComponent(bm.url)}" class="pub-row-title">${escHtml(bm.title || bm.url)}</a>
                  <p class="pub-muted">${escHtml(bm.url)}</p>
                </div>
                <div class="pub-list-actions">
                  <a href="#read/${encodeURIComponent(bm.url)}" class="pub-btn sm">Read</a>
                </div>
              </div>
            `).join('')}
          </div>
        </div>
      ` : ''}

      ${!res.total && !res.directTarget ? `
        <div class="pub-empty-box">
          <h3>No matches for "${escHtml(q)}"</h3>
          <p class="pub-muted">Try another keyword, switch category to <strong>All</strong>, or paste a creator's ship handle like <code>~nisfeb</code> or an <code>urb://</code> link.</p>
          <button type="button" class="pub-btn" data-action="clear-search">Back to Discover</button>
        </div>
      ` : ''}
    </section>
  `;
}

function renderCreatorProfileView() {
  const shp = state.creatorShip;
  const known = findCreator(shp);
  const following = state.follows.has(shp);
  const curated = state.featured.filter((f) => String(f.ship || '').toLowerCase() === shp);

  return `
    <div class="pub-back-row">
      <a href="#discover" class="pub-text-btn">&#8592; Back to Discover</a>
    </div>
    <section class="pub-creator-banner">
      <div class="pub-creator-banner-left">
        ${renderAvatar((known && known.name) || shp, known && known.accent)}
        <div>
          <h1>${escHtml((known && known.name) || shp)}</h1>
          <p class="pub-muted">${escHtml(shp)}</p>
          ${known && known.bio ? `<p class="pub-creator-lead">${escHtml(known.bio)}</p>` : ''}
        </div>
      </div>
      <div class="pub-creator-banner-actions">
        <button type="button" class="pub-btn ${following ? 'following' : 'primary'}" data-follow="${escAttr(shp)}">
          ${following ? 'Following' : 'Follow Creator'}
        </button>
      </div>
    </section>

    ${curated.length ? `
      <section class="pub-section">
        <div class="pub-sec-head">
          <h2>Featured Highlights</h2>
        </div>
        <div class="pub-story-grid">${curated.map(renderFeaturedCard).join('')}</div>
      </section>
    ` : ''}

    <section class="pub-section">
      <div class="pub-sec-head">
        <h2>All Published Pages from ${escHtml(shp)}</h2>
      </div>
      ${state.creatorLoading ? `<p class="pub-muted">Fetching published pages from ${escHtml(shp)}...</p>` : ''}
      ${state.creatorError ? `
        <div class="pub-banner">
          <p>${escHtml(state.creatorError)}</p>
          <button type="button" class="pub-btn sm" data-open-creator="${escAttr(shp)}">Retry</button>
        </div>
      ` : ''}
      ${!state.creatorLoading && !state.creatorError && !state.creatorEntries.length
        ? `<p class="pub-empty">No public pages listed directly on ${escHtml(shp)} right now.</p>`
        : ''}
      ${state.creatorEntries.length ? `
        <div class="pub-list">
          ${state.creatorEntries.map((ent) => {
            const url = ent.url || `urb://${shp}/${encodePathSegments(ent.name || '')}`;
            const label = ent.title || humanizePath(ent.name || url);
            return `
              <div class="pub-list-row">
                <div class="pub-list-main">
                  <a href="#read/${encodeURIComponent(url)}" class="pub-row-title">${escHtml(label)}</a>
                  <p class="pub-muted">${escHtml(url)}</p>
                </div>
                <div class="pub-list-actions">
                  ${ent.folder ? '<span class="pub-pill">Folder</span>' : ''}
                  <a href="#read/${encodeURIComponent(url)}" class="pub-btn sm">Open</a>
                </div>
              </div>
            `;
          }).join('')}
        </div>
      ` : ''}
    </section>
  `;
}

function renderReaderView() {
  if (state.readerLoading) {
    return `
      <div class="pub-back-row"><a href="#discover" class="pub-text-btn">&#8592; Back</a></div>
      <div class="pub-loading-card">Loading post...</div>
    `;
  }
  const doc = state.readerDoc;
  if (!doc) {
    return `
      <div class="pub-back-row"><a href="#discover" class="pub-text-btn">&#8592; Back to Discover</a></div>
      <div class="pub-empty-box">
        <h2>Could not open this page</h2>
        <p class="pub-muted">${escHtml(state.readerError || 'Page not found.')}</p>
        <div class="pub-row-gap">
          <button type="button" class="pub-btn primary" data-retry-read="1">Try again</button>
          <a href="#discover" class="pub-btn">Discover</a>
        </div>
      </div>
    `;
  }

  const creator = findCreator(doc.ship);
  const following = doc.ship && state.follows.has(String(doc.ship).toLowerCase());
  const saved = doc.url && isBookmarked(doc.url);
  const shareUrl = doc.clearweb || doc.url;
  const canEdit = doc.isLocal && doc.path && isEditablePostKind(doc.mode);

  return `
    <div class="pub-back-row">
      <a href="${doc.isLocal ? '#studio' : '#discover'}" class="pub-text-btn">&#8592; ${doc.isLocal ? 'My Posts' : 'Discover'}</a>
      <div class="pub-reader-tools">
        ${doc.url ? `
          <button type="button" class="pub-btn sm ${saved ? 'following' : ''}" data-bookmark-url="${escAttr(doc.url)}" data-bookmark-title="${escAttr(doc.title)}">
            ${saved ? '&#9733; Saved' : '&#9734; Save'}
          </button>
        ` : ''}
        ${shareUrl ? `<button type="button" class="pub-btn sm" data-copy="${escAttr(shareUrl)}">Copy Link</button>` : ''}
        ${canEdit ? `<a href="#write/${encodeURIComponent(doc.path)}" class="pub-btn sm primary">Edit Post</a>` : ''}
        ${doc.isLocal && doc.path && !canEdit ? `<a href="/apps/lattice/rune" class="pub-btn sm">Open in Workspace</a>` : ''}
      </div>
    </div>

    <article class="pub-article">
      <header class="pub-article-head">
        ${doc.isLocal && doc.paywall && doc.paywall.enabled ? `
          <div class="pub-row-meta">
            ${renderPaywallPill(doc.paywall)}
            ${doc.paywall.unlocks ? `<span class="pub-muted">${doc.paywall.unlocks} unlock${doc.paywall.unlocks === 1 ? '' : 's'}</span>` : ''}
            <span class="pub-muted">Unlocked for you as owner</span>
          </div>
        ` : ''}
        <h1>${escHtml(doc.title)}</h1>
        ${doc.subtitle ? `<p class="pub-article-sub">${escHtml(doc.subtitle)}</p>` : ''}
        <div class="pub-byline">
          <button type="button" class="pub-byline-author" ${doc.ship ? `data-open-creator="${escAttr(doc.ship)}"` : 'disabled'}>
            ${renderAvatar(doc.author || doc.ship || 'You', creator && creator.accent)}
            <span>
              <strong>${escHtml(doc.author || doc.ship || 'You')}</strong>
              <span class="pub-muted">
                ${doc.ship ? escHtml(doc.ship) : ''}
                ${doc.readMinutes ? ` &middot; ${doc.readMinutes} min read` : ''}
              </span>
            </span>
          </button>
          ${!doc.isLocal && doc.ship ? `
            <button type="button" class="pub-btn ${following ? 'following' : 'primary'} sm" data-follow="${escAttr(doc.ship)}">
              ${following ? 'Following' : 'Follow'}
            </button>
          ` : ''}
        </div>
      </header>

      ${doc.offlineFallback ? `
        <div class="pub-banner">
          <p><strong>Creator server unavailable right now.</strong> ${escHtml(state.readerError)}</p>
          <div class="pub-row-gap">
            <button type="button" class="pub-btn sm primary" data-retry-read="1">Retry live read</button>
            ${doc.clearweb && isSafeUrl(doc.clearweb) ? `<a class="pub-btn sm" href="${escAttr(doc.clearweb)}" target="_blank" rel="noopener noreferrer">Open Web Version &#8599;</a>` : ''}
          </div>
        </div>
      ` : doc.isFolder ? `
        <div class="pub-list">
          ${(doc.entries || []).map((ent) => {
            const u = ent.url || '';
            return `
              <div class="pub-list-row">
                <div class="pub-list-main">
                  <a href="#read/${encodeURIComponent(u)}" class="pub-row-title">${escHtml(ent.title || humanizePath(ent.name || u))}</a>
                  <p class="pub-muted">${escHtml(u)}</p>
                </div>
                <a href="#read/${encodeURIComponent(u)}" class="pub-btn sm">Read</a>
              </div>
            `;
          }).join('')}
        </div>
      ` : doc.mode === 'html' ? `
        <div class="pub-html-note">
          <p class="pub-muted">This page uses custom HTML layout. Open it directly to view full interactive styling.</p>
          <a class="pub-btn" href="${doc.isLocal && doc.path ? `/apps/lattice/f/${encodePathSegments(doc.path)}` : `/apps/lattice?url=${encodeURIComponent(doc.url)}`}" target="_blank" rel="noopener noreferrer">Open Full Page &#8599;</a>
        </div>
      ` : `
        <div class="pub-prose">${renderRichContent(stripLeadingTitle(doc.body, doc.title, doc.subtitle), doc.mode, { own: doc.isLocal, allowRemoteMedia: doc.isLocal || state.readerAllowRemoteMedia })}</div>
      `}

      ${!doc.offlineFallback && !doc.isFolder && doc.commentsOpen ? `
        <section class="pub-comments">
          <h3>Discussion (${(doc.comments || []).length})</h3>
          <form class="pub-comment-form" id="reader-comment-form">
            <textarea id="reader-comment-input" rows="3" placeholder="Write a thoughtful reply...">${escHtml(state.readerCommentText)}</textarea>
            <div class="pub-comment-actions">
              <button type="submit" class="pub-btn primary sm" ${state.readerCommentBusy ? 'disabled' : ''}>
                ${state.readerCommentBusy ? 'Sending...' : 'Post comment'}
              </button>
            </div>
          </form>
          ${(doc.comments || []).length ? `
            <div class="pub-comment-list">
              ${doc.comments.map((cm) => `
                <div class="pub-comment-item">
                  <div class="pub-comment-head">
                    <strong>${escHtml(cm.author || 'Reader')}</strong>
                    <span class="pub-muted">${escHtml(cm.pending ? 'sent' : formatCommentWhen(cm.when))}</span>
                  </div>
                  <p>${escHtml(cm.body || '')}</p>
                </div>
              `).join('')}
            </div>
          ` : `<p class="pub-muted">No comments yet. Start the conversation.</p>`}
        </section>
      ` : ''}
    </article>
  `;
}

function formatCommentWhen(when) {
  if (typeof when === 'number' && Number.isFinite(when) && when > 0) {
    try { return new Date(when).toLocaleString(); } catch { return ''; }
  }
  const s = String(when || '').trim();
  const m = s.match(/^~(\d{4})\.(\d{1,2})\.(\d{1,2})\.\.(\d{2})\.(\d{2})\.(\d{2})(?:\.\.[0-9a-f.]+)?$/i);
  if (m) {
    const ms = Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3]), Number(m[4]), Number(m[5]), Number(m[6]));
    if (Number.isFinite(ms)) {
      try { return new Date(ms).toLocaleString(); } catch { return s; }
    }
  }
  return s;
}

function stripLeadingTitle(body, title, subtitle) {
  const lines = String(body || '').replace(/\r\n?/g, '\n').split('\n');
  let i = 0;
  while (i < lines.length && !lines[i].trim()) i++;
  if (i < lines.length && lines[i].replace(/^#\s+/, '').trim() === title) {
    i++;
    while (i < lines.length && !lines[i].trim()) i++;
    if (subtitle && i < lines.length && lines[i].replace(/^>\s+/, '').trim() === subtitle) {
      i++;
    }
    return lines.slice(i).join('\n').trim();
  }
  return body || '';
}

function renderStudioView() {
  const allPosts = state.localPages
    .filter((n) => isUserPostNode(n, state.studioShowAll))
    .sort((a, b) => daSortKey(b.mtime) - daSortKey(a.mtime));

  const publishedPosts = allPosts.filter((n) => normalizeVisibility(n.share).published);
  const draftPosts = allPosts.filter((n) => !normalizeVisibility(n.share).published);
  const totalWords = allPosts.reduce((sum, n) => sum + ((n._meta && n._meta.words) || 0), 0);

  const visible =
    state.studioTab === 'published' ? publishedPosts
    : state.studioTab === 'drafts' ? draftPosts
    : allPosts;

  return `
    <section class="pub-studio-head">
      <div>
        <h1>My Publication</h1>
        <p class="pub-muted">${state.our ? `Publishing from ${escHtml(state.our)}` : 'Your personal publishing studio'}</p>
      </div>
      <div class="pub-row-gap">
        <button type="button" class="pub-btn" data-action="paywall-settings">
          &#8383; Bitcoin Paywall${state.paywallSettings.configured ? ' &#10003;' : ''}
        </button>
        <button type="button" class="pub-btn" data-action="new-podcast">&#9679; Record Podcast</button>
        <button type="button" class="pub-btn primary" data-action="new-post">+ New Post</button>
      </div>
    </section>

    <div class="pub-stats-strip">
      <div class="pub-stat"><strong>${publishedPosts.length}</strong><span>Published</span></div>
      <div class="pub-stat"><strong>${draftPosts.length}</strong><span>Drafts</span></div>
      <div class="pub-stat"><strong>${totalWords.toLocaleString()}</strong><span>Words written</span></div>
    </div>

    <div class="pub-studio-bar">
      <div class="pub-tabs" role="group" aria-label="Filter posts">
        <button type="button" aria-pressed="${state.studioTab === 'all' ? 'true' : 'false'}" class="pub-tab ${state.studioTab === 'all' ? 'on' : ''}" data-studio-tab="all">All (${allPosts.length})</button>
        <button type="button" aria-pressed="${state.studioTab === 'published' ? 'true' : 'false'}" class="pub-tab ${state.studioTab === 'published' ? 'on' : ''}" data-studio-tab="published">Published (${publishedPosts.length})</button>
        <button type="button" aria-pressed="${state.studioTab === 'drafts' ? 'true' : 'false'}" class="pub-tab ${state.studioTab === 'drafts' ? 'on' : ''}" data-studio-tab="drafts">Drafts (${draftPosts.length})</button>
      </div>
      <label class="pub-check">
        <input type="checkbox" id="studio-show-all" ${state.studioShowAll ? 'checked' : ''}>
        <span>Show all vault pages (read-only for non-posts)</span>
      </label>
    </div>

    ${!visible.length ? `
      <div class="pub-empty-box">
        <h3>${state.studioTab === 'published' ? 'Nothing published yet' : 'Start your first post'}</h3>
        <p class="pub-muted">Write an essay, share an audio episode or video clip, and publish it to the web in one click.</p>
        <button type="button" class="pub-btn primary" data-action="new-post">+ Write a post</button>
      </div>
    ` : `
      <div class="pub-list">
        ${visible.map((n) => {
          const vis = normalizeVisibility(n.share);
          const links = buildShareLinks({ origin: location.origin, ship: state.our, path: n.path, mode: vis.mode });
          const shareLink = links.webUrl || links.urbUrl;
          const isPost = isUserPostNode(n, false);
          return `
            <article class="pub-list-row studio-row">
              <div class="pub-list-main">
                <div class="pub-row-meta">
                  <span class="pub-badge ${vis.badge}">${escHtml(vis.label)}</span>
                  ${renderPaywallPill(n.paywall)}
                  ${n._meta.mediaType !== 'article' ? renderMediaPill(n._meta.mediaType) : ''}
                  ${!isPost ? `<span class="pub-pill">${escHtml(n.kind || 'file')}</span>` : ''}
                  <span class="pub-muted">${n._meta.readMinutes} min read &middot; /${escHtml(n.path)}</span>
                </div>
                <a href="${escAttr(links.readerUrl)}" class="pub-row-title">${escHtml(n._meta.title)}</a>
                ${n._meta.excerpt ? `<p class="pub-muted">${escHtml(n._meta.excerpt)}</p>` : ''}
              </div>
              <div class="pub-list-actions">
                ${isPost
                  ? `<a href="#write/${encodeURIComponent(n.path)}" class="pub-btn sm">Edit</a>
                     <button type="button" class="pub-btn sm ${vis.published ? '' : 'primary'}" data-toggle-pub="${escAttr(n.path)}">
                       ${vis.published ? 'Unpublish' : 'Publish'}
                     </button>`
                  : `<a href="/apps/lattice/rune" class="pub-btn sm">Open in Workspace</a>`}
                ${shareLink ? `<button type="button" class="pub-btn sm" data-copy="${escAttr(shareLink)}">Copy Link</button>` : ''}
                ${isPost ? `<button type="button" class="pub-icon-btn danger" data-del-post="${escAttr(n.path)}" title="Delete post" aria-label="Delete post">&#10005;</button>` : ''}
              </div>
            </article>
          `;
        }).join('')}
      </div>
    `}
  `;
}

function renderRecorderDeck() {
  const rec = state.recorder;
  if (!rec.open) return '';
  const s3Ready = state.s3.ready;
  const s3Label = s3StatusSummary();

  return `
    <section class="pub-rec-deck" aria-label="Podcast audio recorder">
      <div class="pub-rec-head">
        <div class="pub-row-gap">
          <span class="pub-rec-dot ${rec.status === 'recording' ? 'live' : rec.status === 'paused' ? 'paused' : ''}" aria-hidden="true"></span>
          <strong>Podcast Recorder</strong>
          <span class="pub-pill" id="rec-s3-label">${escHtml(s3Label)}</span>
        </div>
        <button type="button" class="pub-icon-btn" id="rec-close-btn" ${rec.status === 'uploading' ? 'disabled' : ''}>Close</button>
      </div>

      ${rec.error ? `<div class="pub-banner err">${escHtml(rec.error)}</div>` : ''}

      ${(rec.status === 'idle' || rec.status === 'starting') ? `
        <div class="pub-rec-body">
          <p class="pub-muted">Record voice or podcast audio straight from your browser while reading your notes below. Upload directly to your S3 bucket and embed a playable audio player.</p>
          <div class="pub-row-gap">
            <button type="button" class="pub-btn primary" id="rec-start-btn" ${rec.status === 'starting' ? 'disabled' : ''}>
              ${rec.status === 'starting' ? 'Requesting microphone...' : '&#9679; Start Recording'}
            </button>
            ${!s3Ready && state.s3.checked ? `<button type="button" class="pub-btn sm" id="rec-recheck-s3">Re-check S3</button>` : ''}
          </div>
        </div>
      ` : (rec.status === 'recording' || rec.status === 'paused') ? `
        <div class="pub-rec-live">
          <div class="pub-rec-timer" id="rec-timer">${escHtml(formatDuration(rec.elapsedSec))}</div>
          <div class="pub-rec-meter" aria-label="Audio input level">
            <div class="pub-rec-meter-fill" id="rec-meter-fill" style="width:${Math.round(rec.level * 100)}%"></div>
          </div>
          <div class="pub-row-gap">
            <button type="button" class="pub-btn sm" id="rec-pause-btn">${rec.status === 'paused' ? 'Resume' : 'Pause'}</button>
            <button type="button" class="pub-btn primary sm" id="rec-stop-btn">&#9632; Stop &amp; Review</button>
            <button type="button" class="pub-icon-btn danger" id="rec-cancel-btn">Cancel</button>
          </div>
        </div>
      ` : rec.status === 'stopping' ? `
        <div class="pub-rec-body">
          <p class="pub-muted">Finalizing recording...</p>
        </div>
      ` : `
        <div class="pub-rec-preview">
          <div class="pub-row-meta">
            <span class="pub-pill media-audio">&#9835; ${escHtml(rec.formatLabel)}</span>
            <span class="pub-muted">${escHtml(formatDuration(rec.elapsedSec))}${rec.blob ? ` &middot; ${escHtml(formatFileSize(rec.blob.size))}` : ''}</span>
          </div>
          ${rec.blobUrl ? `<audio controls preload="metadata" src="${escAttr(rec.blobUrl)}"></audio>` : ''}
          <div class="pub-rec-upload-row">
            <input id="rec-caption-input" type="text" value="${escAttr(rec.caption)}" placeholder="Episode or clip title..." ${rec.status === 'uploading' ? 'disabled' : ''}>
            <button type="button" class="pub-btn primary" id="rec-upload-btn" ${rec.status === 'uploading' || !s3Ready ? 'disabled' : ''}>
              ${rec.status === 'uploading' ? 'Uploading to S3...' : 'Upload to S3 & Embed'}
            </button>
          </div>
          <div class="pub-row-gap">
            ${rec.blobUrl ? `<a class="pub-text-btn" href="${escAttr(rec.blobUrl)}" download="${escAttr(recordingFilename(rec.caption || state.composer.title, rec.ext))}">Download backup copy</a>` : ''}
            <button type="button" class="pub-text-btn" id="rec-rerecord-btn" ${rec.status === 'uploading' ? 'disabled' : ''}>Re-record</button>
            ${!s3Ready ? `<button type="button" class="pub-text-btn" id="rec-recheck-s3">Re-check S3</button>` : ''}
          </div>
        </div>
      `}
    </section>
  `;
}

function renderComposerView() {
  const c = state.composer;
  if (c.loading) {
    return `
      <div class="pub-back-row"><a href="#studio" class="pub-text-btn">&#8592; My Posts</a></div>
      <div class="pub-loading-card">Loading post for editing...</div>
    `;
  }

  const slugPreview = c.customPath ? c.path : defaultPostPath(c.title || 'untitled');
  const md = composePostMarkdown({ ...c, includeHeading: composerIncludeHeading(c) });
  const meta = parsePostDoc(md, c.title, slugPreview);
  const res = c.publishedResult;
  const currentlyLive = !c.isNew && normalizeVisibility(c.visibility).published;

  return `
    <div class="pub-comp-topbar">
      <a href="#studio" class="pub-text-btn" data-nav-guard="#studio">&#8592; My Posts</a>
      <div class="pub-comp-modes" role="group" aria-label="Editor view">
        <button type="button" aria-pressed="${c.mode === 'write' ? 'true' : 'false'}" class="pub-tab ${c.mode === 'write' ? 'on' : ''}" data-comp-mode="write">Write</button>
        <button type="button" aria-pressed="${c.mode === 'split' ? 'true' : 'false'}" class="pub-tab ${c.mode === 'split' ? 'on' : ''}" data-comp-mode="split">Split</button>
        <button type="button" aria-pressed="${c.mode === 'preview' ? 'true' : 'false'}" class="pub-tab ${c.mode === 'preview' ? 'on' : ''}" data-comp-mode="preview">Preview</button>
      </div>
      <div class="pub-comp-actions">
        <button type="button" class="pub-btn sm" id="comp-draft-btn" ${c.saving ? 'disabled' : ''}>${currentlyLive ? 'Save & Unpublish' : 'Save Draft'}</button>
        <button type="button" class="pub-btn primary sm" id="comp-pub-btn" ${c.saving ? 'disabled' : ''}>
          ${c.saving ? 'Publishing...' : (c.isNew ? 'Publish' : 'Update & Publish')}
        </button>
      </div>
    </div>

    ${c.error ? `<div class="pub-banner err">${escHtml(c.error)}</div>` : ''}

    ${res ? `
      <div class="pub-published-banner">
        <div>
          <strong>${res.visibility === 'private' ? 'Draft saved!' : 'Your post is live!'}</strong>
          <p class="pub-muted">${escHtml(res.title)} &middot; /${escHtml(res.path)}${res.paywall && res.paywall.enabled ? ` &middot; &#8383; ${escHtml(formatPaywallPrice(res.paywall))}` : ''}</p>
        </div>
        <div class="pub-row-gap">
          ${res.links.webUrl ? `<button type="button" class="pub-btn sm primary" data-copy="${escAttr(res.links.webUrl)}">Copy Web Link</button>` : ''}
          ${res.links.urbUrl ? `<button type="button" class="pub-btn sm" data-copy="${escAttr(res.links.urbUrl)}">Copy urb:// Link</button>` : ''}
          <a href="${escAttr(res.links.readerUrl)}" class="pub-btn sm">Read Post &#8594;</a>
        </div>
      </div>
    ` : ''}

    <div class="pub-comp-settings">
      <label class="pub-inline-field">
        <span>Visibility</span>
        <select id="comp-vis">
          <option value="clearweb" ${c.visibility === 'clearweb' ? 'selected' : ''}>Public Web &amp; Network</option>
          <option value="shared" ${c.visibility === 'shared' ? 'selected' : ''}>Urbit Network Only</option>
          <option value="private" ${c.visibility === 'private' ? 'selected' : ''}>Private Draft</option>
        </select>
      </label>
      <label class="pub-inline-field slug-field">
        <span>URL</span>
        <input id="comp-path" type="text" value="${escAttr(slugPreview)}" placeholder="posts/my-post" ${c.isNew ? '' : 'readonly'}>
      </label>
      <label class="pub-check">
        <input type="checkbox" id="comp-comments" ${c.allowComments ? 'checked' : ''}>
        <span>Allow comments</span>
      </label>
      <label class="pub-check">
        <input type="checkbox" id="comp-paywall-on" ${c.paywallEnabled ? 'checked' : ''}>
        <span>&#8383; Bitcoin Paywall</span>
      </label>
    </div>

    ${c.paywallEnabled ? `
      <div class="pub-pw-panel">
        <div class="pub-pw-row">
          <label class="pub-inline-field">
            <span>Price</span>
            <input id="comp-pw-amount" class="pub-pw-amt-input" type="text" inputmode="decimal" value="${escAttr(c.paywallAmountInput)}" placeholder="${c.paywallCurrency === 'usd' ? '5.00' : '5000'}">
          </label>
          <label class="pub-inline-field">
            <span>Currency</span>
            <select id="comp-pw-currency">
              <option value="sats" ${c.paywallCurrency === 'sats' ? 'selected' : ''}>Sats (BTC / Lightning)</option>
              <option value="usd" ${c.paywallCurrency === 'usd' ? 'selected' : ''}>USD (paid in BTC / Lightning)</option>
            </select>
          </label>
          <label class="pub-inline-field pub-pw-teaser-field">
            <span>Free preview (blank auto-excerpts opening text)</span>
            <input id="comp-pw-teaser" type="text" value="${escAttr(c.paywallTeaser)}" placeholder="Custom teaser above the paywall (if blank, ~240 plain-text chars auto-excerpt; media links hidden)..." maxlength="600">
          </label>
        </div>
        <div class="pub-pw-meta">
          <span class="pub-muted" id="comp-pw-conn">${state.paywallSettings.configured
            ? `BTCPay connected (${escHtml(state.paywallSettings.btcpay_url)}). Gates the web post, podcast, or video behind one Bitcoin payment.`
            : `BTCPay Server is not configured yet. <button type="button" class="pub-text-btn" data-action="paywall-settings">Configure BTCPay &#8594;</button>`}</span>
          ${c.visibility !== 'clearweb' ? `<span class="pub-muted">&middot; Bitcoin paywalls require <strong>Public Web</strong> visibility to unlock (Urbit network readers see a teaser stub).</span>` : ''}
          <span class="pub-muted">&middot; Note: S3 media URLs stay hidden until unlock, though anyone given a direct S3 link can fetch it.</span>
        </div>
      </div>
    ` : ''}

    ${renderRecorderDeck()}

    <div class="pub-toolbar" role="toolbar" aria-label="Formatting and media">
      <button type="button" data-fmt="h2" title="Heading">H2</button>
      <button type="button" data-fmt="bold" title="Bold"><strong>B</strong></button>
      <button type="button" data-fmt="italic" title="Italic"><em>I</em></button>
      <button type="button" data-fmt="quote" title="Quote">&ldquo;</button>
      <button type="button" data-fmt="list" title="Bullet list">&bull; List</button>
      <button type="button" data-fmt="code" title="Code">&lt;/&gt;</button>
      <span class="pub-tb-sep"></span>
      <button type="button" id="comp-record-btn" class="${state.recorder.open ? 'active' : ''}" title="Record podcast audio in browser and upload to S3">&#9679; Record Podcast</button>
      <button type="button" data-media-modal="image" title="Insert or upload image">+ Image</button>
      <button type="button" data-media-modal="audio" title="Insert or upload audio">+ Audio</button>
      <button type="button" data-media-modal="video" title="Insert or upload video">+ Video</button>
      <button type="button" id="comp-import-btn" title="Import markdown or text file">Import Text</button>
      <input type="file" id="comp-file-input" hidden accept=".md,.markdown,.txt,.gmi">
    </div>

    <div class="pub-comp-stage mode-${escAttr(c.mode)}">
      ${c.mode !== 'preview' ? `
        <div class="pub-comp-editor">
          <input id="comp-title" class="pub-title-input" type="text" placeholder="Post title..." value="${escAttr(c.title)}" autocomplete="off">
          <input id="comp-subtitle" class="pub-sub-input" type="text" placeholder="Add a subtitle or short summary (optional)..." value="${escAttr(c.subtitle)}" autocomplete="off">
          <textarea id="comp-body" class="pub-body-input" placeholder="Write your story here... Paste image, MP3/audio, or MP4/video links, or use the media buttons above.">${escHtml(c.body)}</textarea>
          <div class="pub-comp-foot">
            <span id="comp-stats" class="pub-muted">${meta.words} words &middot; ${meta.readMinutes} min read &middot; /${escHtml(slugPreview)}</span>
            <span class="pub-muted">Tip: Ctrl/Cmd+Enter to publish</span>
          </div>
        </div>
      ` : ''}
      ${c.mode !== 'write' ? `
        <div class="pub-comp-preview-wrap">
          <div class="pub-prose" id="comp-preview">${renderRichContent(md, c.type || 'md', { own: true })}</div>
        </div>
      ` : ''}
    </div>
  `;
}

function renderFollowingView() {
  const followedList = [...state.follows].sort();
  return `
    <section class="pub-studio-head">
      <div>
        <h1>Following</h1>
        <p class="pub-muted">Creators and publications you subscribe to.</p>
      </div>
      <form class="pub-follow-add" id="follow-add-form">
        <input id="follow-add-input" type="text" placeholder="Follow a creator (e.g. ~nisfeb)" autocomplete="off">
        <button type="submit" class="pub-btn primary sm">Follow</button>
      </form>
    </section>

    <section class="pub-section">
      <div class="pub-sec-head">
        <h2>Creators (${followedList.length})</h2>
      </div>
      ${!followedList.length ? `
        <div class="pub-empty-box">
          <h3>You aren't following anyone yet</h3>
          <p class="pub-muted">Explore featured creators on Discover or type a ship name above.</p>
          <a href="#discover" class="pub-btn primary">Explore Discover</a>
        </div>
      ` : `
        <div class="pub-creator-grid">
          ${followedList.map((shp) => {
            const known = findCreator(shp) || {
              ship: shp,
              name: shp,
              handle: shp,
              bio: 'Creator on the Urbit / Groundwire network.',
              category: 'creator',
              accent: '#4a7c59',
            };
            return renderCreatorCard(known);
          }).join('')}
        </div>
      `}
    </section>

    ${state.folderFollows.length ? `
      <section class="pub-section">
        <div class="pub-sec-head">
          <h2>Subscribed Publication Feeds</h2>
          <button type="button" class="pub-btn sm" id="check-folders-btn">Check for updates</button>
        </div>
        <div class="pub-list">
          ${state.folderFollows.map((f) => `
            <div class="pub-folder-block">
              <div class="pub-folder-head">
                <strong>${escHtml(f.host)}${escHtml(f.path)}</strong>
                ${f.new ? `<span class="pub-badge public">${f.new} new</span>` : '<span class="pub-muted">Up to date</span>'}
              </div>
              ${(f.pages || []).slice(0, 8).map((p) => {
                const u = `urb://${f.host}${p.key}`;
                return `
                  <div class="pub-list-row">
                    <div class="pub-list-main">
                      <a href="#read/${encodeURIComponent(u)}" class="pub-row-title">${escHtml(p.title || humanizePath(p.key))}</a>
                    </div>
                    <div class="pub-list-actions">
                      ${p.new ? '<span class="pub-badge public">New</span>' : ''}
                      <a href="#read/${encodeURIComponent(u)}" class="pub-btn sm">Read</a>
                    </div>
                  </div>
                `;
              }).join('')}
            </div>
          `).join('')}
        </div>
      </section>
    ` : ''}
  `;
}

function renderSavedView() {
  return `
    <section class="pub-studio-head">
      <div>
        <h1>Saved Reading List</h1>
        <p class="pub-muted">Posts and pages you bookmarked to read later.</p>
      </div>
    </section>

    ${!state.bookmarks.length ? `
      <div class="pub-empty-box">
        <h3>Nothing saved yet</h3>
        <p class="pub-muted">Click Save on any featured post or article to keep it in your reading list.</p>
        <a href="#discover" class="pub-btn primary">Browse Discover</a>
      </div>
    ` : `
      <div class="pub-list">
        ${state.bookmarks.map((bm) => `
          <div class="pub-list-row">
            <div class="pub-list-main">
              <a href="#read/${encodeURIComponent(bm.url)}" class="pub-row-title">${escHtml(bm.title || bm.url)}</a>
              <p class="pub-muted">${escHtml(bm.url)}${bm.folder ? ` &middot; ${escHtml(bm.folder)}` : ''}</p>
            </div>
            <div class="pub-list-actions">
              <a href="#read/${encodeURIComponent(bm.url)}" class="pub-btn sm">Read</a>
              <button type="button" class="pub-btn sm" data-bookmark-url="${escAttr(bm.url)}" data-bookmark-title="${escAttr(bm.title || '')}">Remove</button>
            </div>
          </div>
        `).join('')}
      </div>
    `}
  `;
}

function renderModalHtml() {
  const m = state.modal;
  if (!m) return '';
  if (m.kind === 'confirm') {
    return `
      <div class="pub-modal-bg" data-close-modal="1">
        <div class="pub-modal" role="dialog" aria-modal="true" aria-labelledby="modal-ttl">
          <h3 id="modal-ttl">${escHtml(m.title)}</h3>
          <p class="pub-muted">${escHtml(m.message)}</p>
          <div class="pub-modal-btns">
            <button type="button" class="pub-btn" data-close-modal="1">Cancel</button>
            <button type="button" class="pub-btn ${m.danger ? 'danger' : 'primary'}" id="modal-confirm-btn">${escHtml(m.confirmLabel || 'Confirm')}</button>
          </div>
        </div>
      </div>
    `;
  }
  if (m.kind === 'media') {
    const mk = m.mediaKind || 'image';
    const placeholder =
      mk === 'audio' ? 'https://example.com/episode-01.mp3'
      : mk === 'video' ? 'https://example.com/clip.mp4'
      : 'https://example.com/photo.jpg';
    const accept =
      mk === 'audio' ? 'audio/*,.mp3,.m4a,.wav,.ogg,.oga,.opus,.flac,.aac,.weba'
      : mk === 'video' ? 'video/*,.mp4,.webm,.mov,.m4v,.ogv'
      : 'image/png,image/jpeg,image/gif,image/webp,image/avif,.png,.jpg,.jpeg,.gif,.webp,.avif';
    const heading =
      mk === 'audio' ? 'Insert or Upload Audio'
      : mk === 'video' ? 'Insert or Upload Video'
      : 'Insert or Upload Image';
    return `
      <div class="pub-modal-bg" data-close-modal="1">
        <form class="pub-modal" id="media-modal-form" role="dialog" aria-modal="true" aria-labelledby="modal-ttl">
          <h3 id="modal-ttl">${escHtml(heading)}</h3>
          <div class="pub-upload-box">
            <div class="pub-row-gap">
              <button type="button" class="pub-btn sm" id="media-s3-pick-btn">Upload ${escHtml(mk)} file to S3</button>
              <span class="pub-muted pub-small" id="media-s3-status">${state.s3.ready ? `Bucket: ${escHtml(state.s3.bucket)}` : state.s3.checking ? 'Checking S3...' : 'Requires %storage S3'}</span>
            </div>
            <input type="file" id="media-s3-file" hidden accept="${escAttr(accept)}">
          </div>
          <label class="pub-field">
            <span>Or paste media URL</span>
            <input id="media-url-input" type="text" required placeholder="${escAttr(placeholder)}" autocomplete="off">
          </label>
          <label class="pub-field">
            <span>Caption or Title (optional)</span>
            <input id="media-cap-input" type="text" value="${escAttr(m.presetCaption || '')}" placeholder="Episode 1, Cover photo, ...">
          </label>
          <p class="pub-muted pub-small">Supports https:// or /apps/lattice/f/... image, MP3/M4A/WAV/OGG audio, and MP4/WebM video links (including S3 links).</p>
          <div class="pub-modal-btns">
            <button type="button" class="pub-btn" data-close-modal="1">Cancel</button>
            <button type="submit" class="pub-btn primary">Insert URL</button>
          </div>
        </form>
      </div>
    `;
  }
  if (m.kind === 'paywall-settings') {
    const ps = state.paywallSettings;
    const d = m.draft || {};
    const curBtcpayUrl = d.btcpay_url != null ? d.btcpay_url : ps.btcpay_url;
    const curStore = d.btcpay_store != null ? d.btcpay_store : ps.btcpay_store;
    const defaultSite = d.site_url != null
      ? d.site_url
      : (ps.site_url || (typeof location !== 'undefined' && /^https?:\/\//i.test(location.origin || '') ? location.origin : ''));
    const baseSite = defaultSite.replace(/\/+$/, '');
    const webhookFull = `${baseSite}${ps.webhook_path || '/apps/lattice/hooks/btcpay'}`;
    const isHttpWarn = typeof location !== 'undefined' && location.protocol === 'http:' && !/^(localhost|127\.0\.0\.1)$/i.test(location.hostname || '');
    const btcpayHttpWarn = /^http:\/\//i.test(curBtcpayUrl || '') && !/^http:\/\/(localhost|127\.0\.0\.1|\[::1\])(?::|\/|$)/i.test(curBtcpayUrl || '');
    return `
      <div class="pub-modal-bg" data-close-modal="1">
        <form class="pub-modal pub-modal-wide" id="paywall-settings-form" role="dialog" aria-modal="true" aria-labelledby="modal-ttl">
          <h3 id="modal-ttl">&#8383; Bitcoin Paywall (BTCPay Server)</h3>
          <p class="pub-muted pub-small">Connect your BTCPay Server store to gate posts, podcasts, and videos behind a single Bitcoin or Lightning payment. Secrets are stored privately on your ship and never sent back.</p>
          ${isHttpWarn ? `<div class="pub-banner err">Warning: this page is served over plain HTTP. Prefer HTTPS before submitting API secrets.</div>` : ''}
          ${btcpayHttpWarn ? `<div class="pub-banner err">Warning: your BTCPay URL uses plain HTTP for a non-local host. Use HTTPS so your API key is not sent in cleartext.</div>` : ''}
          ${m.error ? `<div class="pub-banner err">${escHtml(m.error)}</div>` : ''}
          <label class="pub-field">
            <span>BTCPay Server URL</span>
            <input id="pw-btcpay-url" type="url" value="${escAttr(curBtcpayUrl)}" placeholder="https://btcpay.example.com" autocomplete="off">
          </label>
          <label class="pub-field">
            <span>Store ID</span>
            <input id="pw-btcpay-store" type="text" value="${escAttr(curStore)}" placeholder="Store ID from BTCPay Settings" autocomplete="off">
          </label>
          <label class="pub-field">
            <span>API Key ${ps.key_set ? '(saved; leave blank to keep unless changing BTCPay URL)' : '(create &amp; view invoices)'}</span>
            <input id="pw-btcpay-key" type="password" placeholder="${ps.key_set ? '••••••••••••' : 'BTCPay Greenfield API key'}" autocomplete="off">
          </label>
          <label class="pub-field">
            <span>Webhook Secret ${ps.hook_set ? '(saved; leave blank to keep unless changing BTCPay URL)' : '(recommended for off-tab unlocks; return URL also verifies)'}</span>
            <input id="pw-btcpay-hook" type="password" placeholder="${ps.hook_set ? '••••••••••••' : 'BTCPay webhook secret'}" autocomplete="off">
          </label>
          <label class="pub-field">
            <span>Public Ship URL (required for checkout redirect)</span>
            <input id="pw-site-url" type="url" value="${escAttr(defaultSite)}" placeholder="${escAttr(location.origin)}" autocomplete="off" required>
          </label>
          <div class="pub-webhook-hint">
            <span class="pub-muted pub-small">Webhook URL: <code>${escHtml(webhookFull)}</code></span>
            <button type="button" class="pub-text-btn" data-copy="${escAttr(webhookFull)}">Copy</button>
          </div>
          <div class="pub-modal-btns">
            ${ps.configured ? `<button type="button" class="pub-btn danger" id="pw-clear-btn" ${m.saving ? 'disabled' : ''}>Disconnect</button>` : ''}
            <button type="button" class="pub-btn" data-close-modal="1">Cancel</button>
            <button type="submit" class="pub-btn primary" ${m.saving ? 'disabled' : ''}>${m.saving ? 'Saving...' : 'Save Settings'}</button>
          </div>
        </form>
      </div>
    `;
  }
  return '';
}

function mountShell() {
  if (!rootEl || shellMounted) return;
  rootEl.innerHTML = `
    <header class="pub-header" id="pub-header">
      <div class="pub-header-inner">
        <a href="#discover" class="pub-brand" data-nav-guard="#discover">
          <img src="/apps/lattice/icon.svg" alt="" width="24" height="24">
          <span>Lattice</span>
        </a>
        <form class="pub-search-bar" id="global-search-form" role="search">
          <input id="global-search-input" type="search"
            placeholder="Search creators, posts, or ~ship..." aria-label="Search creators and posts" autocomplete="off">
          <button type="button" id="global-search-clear" class="pub-search-clear" data-action="clear-search" aria-label="Clear search" hidden>&times;</button>
        </form>
        <nav class="pub-nav" aria-label="Primary">
          <a href="#discover" data-nav-tab="discover" data-nav-guard="#discover">Discover</a>
          <a href="#following" data-nav-tab="following" data-nav-guard="#following">Following</a>
          <a href="#saved" data-nav-tab="saved" data-nav-guard="#saved">Saved</a>
          <a href="#studio" data-nav-tab="studio" data-nav-guard="#studio">My Posts</a>
        </nav>
        <div class="pub-header-cta">
          <button type="button" class="pub-btn primary sm" data-action="new-post">+ Write</button>
          <a href="/apps/lattice/rune" class="pub-workspace-link" title="Open full Lattice Workspace">Workspace</a>
        </div>
      </div>
    </header>
    <main class="pub-main" id="pub-main"></main>
    <div id="pub-modal-host"></div>
    <div id="pub-toast" class="pub-toast" role="status" aria-live="polite" hidden></div>
  `;
  mainEl = $('#pub-main', rootEl);
  modalHostEl = $('#pub-modal-host', rootEl);
  shellMounted = true;
  bindHeaderEvents();
}

function updateHeaderState() {
  if (!shellMounted || !rootEl) return;
  const active = state.view;
  const links = rootEl.querySelectorAll ? rootEl.querySelectorAll('[data-nav-tab]') : [];
  for (const a of links) {
    if (a.dataset.navTab === active) a.setAttribute('aria-current', 'page');
    else a.removeAttribute('aria-current');
  }
  const inp = $('#global-search-input', rootEl);
  if (inp && document.activeElement !== inp && inp.value !== state.searchQuery) {
    inp.value = state.searchQuery;
  }
  const clr = $('#global-search-clear', rootEl);
  if (clr) clr.hidden = !state.searchQuery;
}

function renderModalHost() {
  if (!modalHostEl) return;
  modalHostEl.innerHTML = renderModalHtml();
  const mediaForm = $('#media-modal-form', modalHostEl);
  if (mediaForm) {
    const pickBtn = $('#media-s3-pick-btn', modalHostEl);
    const fileInp = $('#media-s3-file', modalHostEl);
    if (pickBtn && fileInp) {
      pickBtn.addEventListener('click', () => fileInp.click());
      fileInp.addEventListener('change', async () => {
        const f = fileInp.files && fileInp.files[0];
        if (!f) return;
        const cap = ($('#media-cap-input', modalHostEl)?.value || '').trim();
        const mk = (state.modal && state.modal.mediaKind) || '';
        pickBtn.disabled = true;
        pickBtn.textContent = 'Uploading...';
        try {
          await uploadMediaFileToS3(f, mk, cap);
        } finally {
          fileInp.value = '';
          if (pickBtn.isConnected) {
            pickBtn.disabled = false;
            pickBtn.textContent = `Upload ${mk || 'media'} file to S3`;
          }
        }
      });
    }
    mediaForm.addEventListener('submit', (e) => {
      e.preventDefault();
      const url = ($('#media-url-input', modalHostEl)?.value || '').trim();
      const cap = ($('#media-cap-input', modalHostEl)?.value || '').trim();
      if (!isSafeEmbedUrl(url, { own: true })) {
        showToast('Enter a valid https:// or /apps/lattice/f/... media URL', 'error');
        return;
      }
      const mk = (state.modal && state.modal.mediaKind) || mediaKindOfUrl(url);
      const snippet = formatMediaSnippet(mk, url, cap);
      closeModal();
      insertAtSavedCursor(`\n\n${snippet}\n\n`);
      showToast('Media added to post', 'ok');
    });
  }
  const pwForm = $('#paywall-settings-form', modalHostEl);
  if (pwForm) {
    const modalRef = state.modal;
    pwForm.addEventListener('input', () => {
      if (modalRef) modalRef.dirty = true;
    });
    pwForm.addEventListener('submit', async (e) => {
      e.preventDefault();
      if (!modalRef || modalRef.saving) return;
      const btcpayUrl = ($('#pw-btcpay-url', modalHostEl)?.value || '').trim();
      const btcpayStore = ($('#pw-btcpay-store', modalHostEl)?.value || '').trim();
      const btcpayKey = ($('#pw-btcpay-key', modalHostEl)?.value || '').trim();
      const btcpayHook = ($('#pw-btcpay-hook', modalHostEl)?.value || '').trim();
      const siteUrl = ($('#pw-site-url', modalHostEl)?.value || '').trim();
      modalRef.draft = {
        btcpay_url: btcpayUrl,
        btcpay_store: btcpayStore,
        site_url: siteUrl,
      };
      if (btcpayUrl && !/^https?:\/\//i.test(btcpayUrl)) {
        modalRef.error = 'BTCPay Server URL must start with https:// or http://.';
        renderModalHost();
        return;
      }
      if (!siteUrl || !/^https?:\/\//i.test(siteUrl)) {
        modalRef.error = 'Public Ship URL is required and must start with https:// or http://.';
        renderModalHost();
        return;
      }
      modalRef.saving = true;
      modalRef.error = '';
      renderModalHost();
      const payload = {
        btcpay_url: btcpayUrl,
        btcpay_store: btcpayStore,
        btcpay_key: btcpayKey,
        btcpay_hook: btcpayHook,
        site_url: siteUrl,
      };
      const r = await apiJson(`${API}/paywall-settings`, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(payload),
      });
      if (!r.ok || !r.data) {
        if (state.modal === modalRef) {
          modalRef.saving = false;
          modalRef.error = r.error || `Could not save settings (${r.status})`;
          renderModalHost();
        }
        return;
      }
      state.paywallSettings = {
        loaded: true,
        configured: Boolean(r.data.configured),
        btcpay_url: String(r.data.btcpay_url || ''),
        btcpay_store: String(r.data.btcpay_store || ''),
        key_set: Boolean(r.data.key_set),
        hook_set: Boolean(r.data.hook_set),
        site_url: String(r.data.site_url || ''),
        webhook_path: String(r.data.webhook_path || '/apps/lattice/hooks/btcpay'),
      };
      if (state.modal === modalRef) closeModal();
      showToast(state.paywallSettings.configured ? 'BTCPay Bitcoin paywall configured!' : 'Paywall settings saved', 'ok');
      renderMain();
    });
    const clearBtn = $('#pw-clear-btn', modalHostEl);
    if (clearBtn) {
      clearBtn.addEventListener('click', async () => {
        if (!modalRef || modalRef.saving) return;
        modalRef.saving = true;
        clearBtn.disabled = true;
        const r = await apiJson(`${API}/paywall-settings`, {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify({ clear_bitcoin: true, site_url: state.paywallSettings.site_url || '' }),
        });
        if (r.ok && r.data) {
          state.paywallSettings = {
            loaded: true,
            configured: false,
            btcpay_url: '',
            btcpay_store: '',
            key_set: false,
            hook_set: false,
            site_url: String(r.data.site_url || ''),
            webhook_path: String(r.data.webhook_path || '/apps/lattice/hooks/btcpay'),
          };
          if (state.modal === modalRef) closeModal();
          showToast('BTCPay disconnected', 'ok');
          renderMain();
        } else {
          if (state.modal === modalRef) modalRef.saving = false;
          showToast(r.error || 'Could not disconnect BTCPay', 'error');
          if (clearBtn.isConnected) clearBtn.disabled = false;
        }
      });
    }
  }
  const confirmBtn = $('#modal-confirm-btn', modalHostEl);
  if (confirmBtn && state.modal && typeof state.modal.onConfirm === 'function') {
    confirmBtn.addEventListener('click', async () => {
      if (confirmBtn.disabled) return;
      confirmBtn.disabled = true;
      try {
        await state.modal.onConfirm();
      } finally {
        if (confirmBtn.isConnected) confirmBtn.disabled = false;
      }
    });
  }
}

function renderMain() {
  if (!rootEl) return;
  mountShell();
  updateHeaderState();
  const active = state.view;
  let bodyHtml = '';
  if (state.loading && !state.loaded) {
    bodyHtml = '<div class="pub-loading-card">Loading Lattice Publish &amp; Discover...</div>';
  } else if (active === 'discover') {
    bodyHtml = renderDiscoverView();
  } else if (active === 'search') {
    bodyHtml = renderSearchView();
  } else if (active === 'creator') {
    bodyHtml = renderCreatorProfileView();
  } else if (active === 'read') {
    bodyHtml = renderReaderView();
  } else if (active === 'studio') {
    bodyHtml = renderStudioView();
  } else if (active === 'write') {
    bodyHtml = renderComposerView();
  } else if (active === 'following') {
    bodyHtml = renderFollowingView();
  } else if (active === 'saved') {
    bodyHtml = renderSavedView();
  }
  if (mainEl) {
    mainEl.innerHTML = bodyHtml;
    bindMainEvents();
  } else {
    // Fallback for minimal mock DOM without child querySelector
    rootEl.innerHTML = bodyHtml;
  }
}

function render() {
  renderMain();
  renderModalHost();
  renderToast();
}

function bindHeaderEvents() {
  const searchForm = $('#global-search-form', rootEl);
  const searchInput = $('#global-search-input', rootEl);
  if (!searchForm || !searchInput) return;

  searchInput.addEventListener('input', () => {
    const val = searchInput.value;
    state.searchQuery = val;
    const clr = $('#global-search-clear', rootEl);
    if (clr) clr.hidden = !val;
    clearTimeout(searchDebounce);

    // Do not disrupt an active dirty composer while typing in the search bar until submit
    if (state.view === 'write' && state.composer.dirty) return;

    if (val.trim()) {
      state.view = 'search';
      if (history && history.replaceState) {
        history.replaceState(null, '', `#search?q=${encodeURIComponent(val)}`);
      }
      renderMain();
      if (val.trim().length >= 3) {
        searchDebounce = setTimeout(() => runServerSearch(val, state.category), 550);
      }
    } else if (state.view === 'search') {
      state.serverSearch = null;
      if (history && history.replaceState) history.replaceState(null, '', '#search');
      renderMain();
    }
  });

  searchForm.addEventListener('submit', (e) => {
    e.preventDefault();
    const q = searchInput.value.trim();
    state.searchQuery = q;
    const go = () => {
      const direct = detectDirectTarget(q);
      if (direct && direct.kind === 'urb') {
        navigate(`#read/${encodeURIComponent(direct.url)}`);
        return;
      }
      if (direct && direct.kind === 'creator') {
        navigate(`#creator/${encodeURIComponent(direct.ship)}`);
        return;
      }
      navigate(`#search?q=${encodeURIComponent(q)}`);
      runServerSearch(q, state.category);
    };
    guardDirtyNavigation(go);
  });
}

function bindMainEvents() {
  if (!mainEl) return;

  const quickForm = $('#quick-open-form', mainEl);
  if (quickForm) {
    quickForm.addEventListener('submit', (e) => {
      e.preventDefault();
      const raw = ($('#quick-open-input', mainEl)?.value || '').trim();
      if (!raw) return;
      if (isUrbUrl(raw)) {
        navigate(`#read/${encodeURIComponent(raw)}`);
      } else if (isShipHandle(raw)) {
        navigate(`#creator/${encodeURIComponent(raw.toLowerCase())}`);
      } else {
        state.searchQuery = raw;
        navigate(`#search?q=${encodeURIComponent(raw)}`);
        runServerSearch(raw, state.category);
      }
    });
  }

  const followAdd = $('#follow-add-form', mainEl);
  if (followAdd) {
    followAdd.addEventListener('submit', (e) => {
      e.preventDefault();
      const inp = $('#follow-add-input', mainEl);
      const val = (inp?.value || '').trim().toLowerCase();
      if (!val) return;
      const normalized = val.startsWith('~') ? val : '~' + val;
      if (!isShipHandle(normalized)) {
        showToast('Enter a valid ship name like ~nisfeb', 'error');
        return;
      }
      if (state.follows.has(normalized)) {
        showToast(`Already following ${normalized}`, 'info');
        return;
      }
      toggleFollow(normalized);
      if (inp) inp.value = '';
    });
  }

  const checkFoldersBtn = $('#check-folders-btn', mainEl);
  if (checkFoldersBtn) {
    checkFoldersBtn.addEventListener('click', async () => {
      checkFoldersBtn.disabled = true;
      checkFoldersBtn.textContent = 'Checking...';
      try {
        const chk = await apiJson(`${API}/folder-check`, { method: 'POST' });
        if (!chk.ok) {
          showToast(chk.error || 'Could not check subscribed feeds', 'error');
          return;
        }
        const disc = await apiJson(`${API}/discover`);
        if (disc.ok && disc.data && Array.isArray(disc.data.folder_follows)) {
          state.folderFollows = disc.data.folder_follows;
        }
        showToast('Checked subscribed feeds', 'ok');
      } catch {
        showToast('Could not check subscribed feeds', 'error');
      } finally {
        renderMain();
      }
    });
  }

  const commentForm = $('#reader-comment-form', mainEl);
  const commentInput = $('#reader-comment-input', mainEl);
  if (commentInput) {
    commentInput.addEventListener('input', () => {
      state.readerCommentText = commentInput.value;
    });
  }
  if (commentForm) {
    commentForm.addEventListener('submit', (e) => {
      e.preventDefault();
      submitReaderComment();
    });
  }

  const studioAll = $('#studio-show-all', mainEl);
  if (studioAll) {
    studioAll.addEventListener('change', () => {
      state.studioShowAll = studioAll.checked;
      renderMain();
    });
  }

  // Composer bindings
  const compTitle = $('#comp-title', mainEl);
  const compSub = $('#comp-subtitle', mainEl);
  const compBody = $('#comp-body', mainEl);
  const compVis = $('#comp-vis', mainEl);
  const compPath = $('#comp-path', mainEl);
  const compComments = $('#comp-comments', mainEl);
  const compPaywallOn = $('#comp-paywall-on', mainEl);
  const compPwAmount = $('#comp-pw-amount', mainEl);
  const compPwCurrency = $('#comp-pw-currency', mainEl);
  const compPwTeaser = $('#comp-pw-teaser', mainEl);
  const compRecordBtn = $('#comp-record-btn', mainEl);
  const compPubBtn = $('#comp-pub-btn', mainEl);
  const compDraftBtn = $('#comp-draft-btn', mainEl);
  const compImportBtn = $('#comp-import-btn', mainEl);
  const compFileInput = $('#comp-file-input', mainEl);

  if (compTitle) {
    compTitle.addEventListener('input', () => {
      state.composer.title = compTitle.value;
      state.composer.dirty = true;
      if (!state.composer.customPath && compPath) {
        compPath.value = defaultPostPath(compTitle.value || 'untitled');
      }
      updateComposerFooter();
      if (state.composer.mode === 'split') updateComposerPreview();
    });
  }
  if (compSub) {
    compSub.addEventListener('input', () => {
      state.composer.subtitle = compSub.value;
      state.composer.dirty = true;
      if (state.composer.mode === 'split') updateComposerPreview();
    });
  }
  if (compBody) {
    compBody.addEventListener('input', () => {
      state.composer.body = compBody.value;
      state.composer.dirty = true;
      updateComposerFooter();
      if (state.composer.mode === 'split') updateComposerPreview();
    });
    compBody.addEventListener('keydown', (e) => {
      if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
        e.preventDefault();
        triggerPrimaryPublish();
      }
    });
    compBody.addEventListener('dragover', (e) => { e.preventDefault(); });
    compBody.addEventListener('drop', (e) => {
      const f = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
      if (f) {
        e.preventDefault();
        handleImportFile(f);
      }
    });
  }
  if (compVis) {
    compVis.addEventListener('change', () => {
      state.composer.visibility = compVis.value;
      if (state.composer.paywallEnabled) renderMain();
    });
  }
  if (compPath) {
    compPath.addEventListener('input', () => {
      if (state.composer.isNew) {
        state.composer.path = compPath.value;
        state.composer.customPath = true;
        updateComposerFooter();
      }
    });
  }
  if (compComments) {
    compComments.addEventListener('change', () => {
      state.composer.allowComments = compComments.checked;
    });
  }
  if (compPaywallOn) {
    compPaywallOn.addEventListener('change', () => {
      state.composer.paywallEnabled = compPaywallOn.checked;
      state.composer.dirty = true;
      if (compPaywallOn.checked && !state.composer.paywallAmountInput) {
        state.composer.paywallAmountInput = state.composer.paywallCurrency === 'usd' ? '5.00' : '5000';
      }
      renderMain();
    });
  }
  if (compPwAmount) {
    compPwAmount.addEventListener('input', () => {
      state.composer.paywallAmountInput = compPwAmount.value;
      if (state.composer.paywallCurrency === 'usd') state.composer.paywallUsdInput = compPwAmount.value;
      else state.composer.paywallSatsInput = compPwAmount.value;
      state.composer.dirty = true;
    });
  }
  if (compPwCurrency) {
    compPwCurrency.addEventListener('change', () => {
      const next = compPwCurrency.value === 'usd' ? 'usd' : 'sats';
      state.composer.paywallCurrency = next;
      state.composer.paywallAmountInput = next === 'usd'
        ? (state.composer.paywallUsdInput || '5.00')
        : (state.composer.paywallSatsInput || '5000');
      state.composer.dirty = true;
      renderMain();
    });
  }
  if (compPwTeaser) {
    compPwTeaser.addEventListener('input', () => {
      state.composer.paywallTeaser = compPwTeaser.value;
      state.composer.dirty = true;
    });
  }
  if (compRecordBtn) {
    compRecordBtn.addEventListener('click', () => {
      const ta = $('#comp-body', mainEl);
      if (ta) {
        state.composer.selStart = ta.selectionStart ?? ta.value.length;
        state.composer.selEnd = ta.selectionEnd ?? state.composer.selStart;
      }
      if (state.recorder.open) {
        if (hasActiveRecordingState()) {
          openModal({
            kind: 'confirm',
            title: 'Discard recording?',
            message: 'Closing the recorder will stop and discard your un-uploaded audio.',
            confirmLabel: 'Discard',
            danger: true,
            onConfirm: () => {
              resetRecorderState(false);
              closeModal();
              renderMain();
            },
          });
        } else {
          state.recorder.open = false;
          renderMain();
        }
      } else {
        state.recorder.open = true;
        ensureS3Status();
        renderMain();
      }
    });
  }

  // Podcast recorder deck bindings
  const recCloseBtn = $('#rec-close-btn', mainEl);
  if (recCloseBtn) {
    recCloseBtn.addEventListener('click', () => {
      if (hasActiveRecordingState()) {
        openModal({
          kind: 'confirm',
          title: 'Discard recording?',
          message: 'Closing the recorder will stop and discard your un-uploaded audio.',
          confirmLabel: 'Discard',
          danger: true,
          onConfirm: () => {
            resetRecorderState(false);
            closeModal();
            renderMain();
          },
        });
      } else {
        state.recorder.open = false;
        renderMain();
      }
    });
  }
  const recStartBtn = $('#rec-start-btn', mainEl);
  if (recStartBtn) recStartBtn.addEventListener('click', startPodcastRecording);
  const recPauseBtn = $('#rec-pause-btn', mainEl);
  if (recPauseBtn) recPauseBtn.addEventListener('click', togglePausePodcastRecording);
  const recStopBtn = $('#rec-stop-btn', mainEl);
  if (recStopBtn) recStopBtn.addEventListener('click', stopPodcastRecording);
  const recCancelBtn = $('#rec-cancel-btn', mainEl);
  if (recCancelBtn) {
    recCancelBtn.addEventListener('click', () => {
      resetRecorderState(true);
      renderMain();
    });
  }
  const recRerecordBtn = $('#rec-rerecord-btn', mainEl);
  if (recRerecordBtn) {
    recRerecordBtn.addEventListener('click', () => {
      resetRecorderState(true);
      renderMain();
    });
  }
  const recCaption = $('#rec-caption-input', mainEl);
  if (recCaption) {
    recCaption.addEventListener('input', () => {
      state.recorder.caption = recCaption.value;
    });
  }
  const recUploadBtn = $('#rec-upload-btn', mainEl);
  if (recUploadBtn) recUploadBtn.addEventListener('click', uploadRecordedPodcast);
  const recRecheckS3 = $('#rec-recheck-s3', mainEl);
  if (recRecheckS3) recRecheckS3.addEventListener('click', () => ensureS3Status(true));
  if (compPubBtn) {
    compPubBtn.addEventListener('click', triggerPrimaryPublish);
  }
  if (compDraftBtn) {
    compDraftBtn.addEventListener('click', triggerDraftOrUnpublish);
  }
  if (compImportBtn && compFileInput) {
    compImportBtn.addEventListener('click', () => compFileInput.click());
    compFileInput.addEventListener('change', () => {
      const f = compFileInput.files && compFileInput.files[0];
      if (f) handleImportFile(f);
      compFileInput.value = '';
    });
  }
}

function handleClick(e) {
  const target = e.target.closest('button, a, [data-close-modal]');
  if (!target) return;

  if (target.dataset.closeModal && (e.target === target || target.tagName === 'BUTTON')) {
    closeModal();
    return;
  }
  if (target.dataset.navGuard && state.view === 'write' && state.composer.dirty && !state.composer.saving) {
    e.preventDefault();
    const dest = target.dataset.navGuard;
    guardDirtyNavigation(() => navigate(dest));
    return;
  }
  if (target.dataset.action === 'new-post') {
    openNewComposer();
    return;
  }
  if (target.dataset.action === 'new-podcast') {
    openNewComposer({ record: true });
    return;
  }
  if (target.dataset.action === 'paywall-settings') {
    openPaywallSettingsModal();
    return;
  }
  if (target.dataset.action === 'clear-search') {
    state.searchQuery = '';
    state.serverSearch = null;
    state.category = 'all';
    updateHeaderState();
    guardDirtyNavigation(() => navigate('#discover'));
    return;
  }
  if (target.dataset.cat) {
    state.category = target.dataset.cat;
    renderMain();
    if (state.view === 'search' && state.searchQuery.trim()) {
      runServerSearch(state.searchQuery, state.category);
    }
    return;
  }
  if (target.dataset.follow) {
    toggleFollow(target.dataset.follow);
    return;
  }
  if (target.dataset.openCreator) {
    const shp = target.dataset.openCreator;
    if (shp) navigate(`#creator/${encodeURIComponent(shp)}`);
    return;
  }
  if (target.dataset.bookmarkUrl) {
    toggleBookmark(target.dataset.bookmarkUrl, target.dataset.bookmarkTitle || '');
    return;
  }
  if (target.dataset.copy) {
    copyText(target.dataset.copy);
    return;
  }
  if (target.dataset.retryRead) {
    openReader(state.readerTarget);
    return;
  }
  if (target.dataset.loadRemoteMedia) {
    state.readerAllowRemoteMedia = true;
    renderMain();
    return;
  }
  if (target.dataset.studioTab) {
    state.studioTab = target.dataset.studioTab;
    renderMain();
    return;
  }
  if (target.dataset.togglePub) {
    const node = state.localPages.find((n) => n.path === target.dataset.togglePub);
    if (node) requestPublishToggle(node);
    return;
  }
  if (target.dataset.delPost) {
    const node = state.localPages.find((n) => n.path === target.dataset.delPost);
    if (node) confirmDeletePost(node);
    return;
  }
  if (target.dataset.compMode) {
    state.composer.mode = target.dataset.compMode;
    renderMain();
    return;
  }
  if (target.dataset.fmt) {
    const f = target.dataset.fmt;
    if (f === 'h2') wrapSelection('\n## ', '\n', 'Section heading');
    else if (f === 'bold') wrapSelection('**', '**', 'bold text');
    else if (f === 'italic') wrapSelection('*', '*', 'italic text');
    else if (f === 'quote') wrapSelection('\n> ', '\n', 'Quoted thought');
    else if (f === 'list') wrapSelection('\n- ', '\n', 'List item');
    else if (f === 'code') wrapSelection('`', '`', 'code');
    return;
  }
  if (target.dataset.mediaModal) {
    openMediaModal(target.dataset.mediaModal);
    return;
  }
}

function handleKeydown(e) {
  if (e.key === 'Escape' && state.modal) {
    closeModal();
    return;
  }
  if (e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey) {
    const tag = (document.activeElement && document.activeElement.tagName) || '';
    if (tag !== 'INPUT' && tag !== 'TEXTAREA' && tag !== 'SELECT') {
      const inp = $('#global-search-input', rootEl);
      if (inp) {
        e.preventDefault();
        inp.focus();
      }
    }
  }
}

function init() {
  rootEl = document.getElementById('pub-root');
  if (!rootEl) return;
  rootEl.addEventListener('click', handleClick);
  document.addEventListener('keydown', handleKeydown);
  window.addEventListener('hashchange', syncFromHash);
  window.addEventListener('beforeunload', (e) => {
    if (state.view === 'write' && (state.composer.dirty || hasActiveRecordingState()) && !state.composer.saving) {
      e.preventDefault();
      e.returnValue = '';
    }
  });
  window.addEventListener('pagehide', () => {
    resetRecorderState(false);
  });
  bootData();
}

if (typeof document !== 'undefined') {
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
}
