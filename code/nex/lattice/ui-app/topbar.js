/* Shared Grubbery top bar integration for Lattice.
 *
 * Two-stage detection and mounting of Grubbery's shared <grubbery-topbar>
 * custom element (/apps/grubbery/trinity-bar.js + optional
 * /apps/grubbery/trinity-bar.css):
 *   1. Environment gate (isHosted): runs only in top-level HTTP(S) browser
 *      windows under /apps/lattice*, skipping Tauri desktop (__TAURI__,
 *      tauri.localhost), iframes (editor tool tabs), clearweb /c/, file://,
 *      and explicit opt-outs (?standalone=1, ?topbar=0, data-no-grubbery-topbar).
 *   2. Live component gate: loads /apps/grubbery/trinity-bar.js non-blockingly
 *      while keeping #gtb-host hidden and body.has-gtb unset until
 *      <grubbery-topbar> is actually defined and measured with a non-zero height.
 *
 * Graceful fallback:
 *   - On older Grubbery ships or offline loads where trinity-bar.js 404s or
 *     errors, injected tags are removed and Lattice renders with zero dead space.
 *   - If a slow ship exceeds the initial timeout, mount() resolves false in the
 *     fallback state but leaves whenDefined attached so a late definition can
 *     still upgrade cleanly (unless unmounted).
 */
(function (root) {
  'use strict';

  var SCRIPT_URL = '/apps/grubbery/trinity-bar.js';
  var CSS_URL = '/apps/grubbery/trinity-bar.css';
  var DEFINE_TIMEOUT_MS = 8000;
  var PROBE_FAIL_KEY = 'latGtbProbeFail';
  var PROBE_FAIL_TTL_MS = 300000;

  function readProbeFail(win) {
    try {
      var raw = win && win.sessionStorage && win.sessionStorage.getItem(PROBE_FAIL_KEY);
      if (!raw) return null;
      var parsed = JSON.parse(raw);
      if (parsed && typeof parsed.t === 'number' && Date.now() - parsed.t < PROBE_FAIL_TTL_MS) {
        return parsed.reason || 'not-javascript';
      }
    } catch (e) {}
    return null;
  }

  function writeProbeFail(win, reason) {
    try {
      if (win && win.sessionStorage) {
        win.sessionStorage.setItem(PROBE_FAIL_KEY, JSON.stringify({ t: Date.now(), reason: reason || 'not-javascript' }));
      }
    } catch (e) {}
  }

  function clearProbeFail(win) {
    try {
      if (win && win.sessionStorage) win.sessionStorage.removeItem(PROBE_FAIL_KEY);
    } catch (e) {}
  }

  function isHosted(win, doc) {
    win = win || root;
    doc = doc || (win && win.document);
    if (!win || !doc) return false;
    try {
      if (win.top && win.top !== win) return false;
    } catch (e) {
      return false;
    }
    if (win.__TAURI__ || win.__TAURI_INTERNALS__) return false;
    var loc = win.location;
    if (!loc) return false;
    var proto = String(loc.protocol || '').toLowerCase();
    if (proto !== 'http:' && proto !== 'https:') return false;
    var host = String(loc.hostname || '').toLowerCase();
    if (host === 'tauri.localhost' || host.slice(-16) === '.tauri.localhost') return false;
    var path = String(loc.pathname || '');
    if (path !== '/apps/lattice' && path.indexOf('/apps/lattice/') !== 0) return false;
    if (path === '/apps/lattice/c' || path.indexOf('/apps/lattice/c/') === 0) return false;
    var html = doc.documentElement;
    var body = doc.body;
    if ((html && html.hasAttribute && html.hasAttribute('data-no-grubbery-topbar'))
      || (body && body.hasAttribute && body.hasAttribute('data-no-grubbery-topbar'))) {
      return false;
    }
    try {
      var qs = new URLSearchParams(loc.search || '');
      if (qs.get('standalone') === '1' || qs.get('topbar') === '0') return false;
    } catch (e) {}
    return true;
  }

  function resolveTheme(win, doc) {
    win = win || root;
    doc = doc || (win && win.document);
    var html = doc && doc.documentElement;
    // 1. Explicit color-scheme set by Lattice theme.js (forced light/dark or custom theme).
    if (html && html.style) {
      var cs = String(html.style.colorScheme || '').trim().toLowerCase();
      if (cs === 'dark' || cs === 'light') return cs;
    }
    // 2. Explicit mode stored in Lattice preferences; 'system' or unset follows OS prefers-color-scheme.
    var latMode = '';
    try {
      var raw = win.localStorage && win.localStorage.getItem('latTheme');
      if (raw) {
        var parsed = JSON.parse(raw);
        if (parsed && typeof parsed.mode === 'string') latMode = parsed.mode.trim().toLowerCase();
      }
    } catch (e) {}
    if (latMode === 'dark' || latMode === 'light') return latMode;
    // 3. System preference matches Lattice's default 'system' mode before any stale Grubbery key.
    try {
      if (win.matchMedia) {
        return win.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
      }
    } catch (e) {}
    if (html && html.getAttribute) {
      var dt = String(html.getAttribute('data-theme') || '').trim().toLowerCase();
      if (dt === 'dark' || dt === 'light') return dt;
    }
    try {
      var gt = win.localStorage && win.localStorage.getItem('grubbery-theme');
      if (gt === 'dark' || gt === 'light') return gt;
    } catch (e) {}
    return 'light';
  }

  function isRuneSurface(win) {
    var path = String((win && win.location && win.location.pathname) || '');
    return path === '/apps/lattice/rune' || path.indexOf('/apps/lattice/rune/') === 0;
  }

  function logoHref(win) {
    var path = String((win && win.location && win.location.pathname) || '');
    if (path === '/apps/lattice/rune' || path.indexOf('/apps/lattice/rune/') === 0) return '/apps/lattice/rune';
    if (path === '/apps/lattice/app' || path.indexOf('/apps/lattice/app/') === 0) return '/apps/lattice/app';
    return '/apps/lattice';
  }

  function hasActiveCustomTheme(win) {
    try {
      var raw = win && win.localStorage && win.localStorage.getItem('latTheme');
      if (!raw) return false;
      var st = JSON.parse(raw);
      if (!st || typeof st !== 'object') return false;
      var ts = st.useTalon === false ? st.mine : st.talon;
      if (!ts || !ts.activeId || !Array.isArray(ts.themes)) return false;
      for (var i = 0; i < ts.themes.length; i++) {
        var t = ts.themes[i];
        if (t && t.id === ts.activeId && String(t.name || '').trim() !== '') return true;
      }
    } catch (e) {}
    return false;
  }

  function applyThemeFromTrinity(theme, win, doc, tracker) {
    if (theme !== 'dark' && theme !== 'light') return;
    win = win || root;
    doc = doc || (win && win.document);
    if (typeof win.latSetThemeMode === 'function') {
      try { win.latSetThemeMode(theme); return; } catch (e) {}
    }
    try {
      if (win.localStorage) {
        var cur = {};
        try { cur = JSON.parse(win.localStorage.getItem('latTheme') || '{}') || {}; } catch (e) {}
        if (cur.mode !== theme) {
          cur.mode = theme;
          win.localStorage.setItem('latTheme', JSON.stringify(cur));
        }
      }
    } catch (e) {}
    if (doc && doc.documentElement && doc.documentElement.style) {
      if (tracker && !tracker.touchedColorScheme) {
        tracker.touchedColorScheme = true;
        tracker.prevColorScheme = doc.documentElement.style.colorScheme || '';
      }
      doc.documentElement.style.colorScheme = theme;
    }
  }

  function createController(opts) {
    opts = opts || {};
    var win = opts.window || root;
    var doc = opts.document || (win && win.document);
    var timeoutMs = typeof opts.timeoutMs === 'number' ? opts.timeoutMs : DEFINE_TIMEOUT_MS;
    var state = {
      status: 'idle',
      reason: '',
      unmounted: false,
      bar: null,
      host: null,
      scriptEl: null,
      linkEl: null,
      styleEl: null,
      ro: null,
      timer: null,
      rafId: null,
      lastHeight: 0,
      syncingOffset: false,
      syncingTheme: false,
      touchedColorScheme: false,
      prevColorScheme: '',
      cleanups: [],
    };

    function measureHeight() {
      if (!state.host || state.host.hidden) return 0;
      try {
        var rect = state.host.getBoundingClientRect ? state.host.getBoundingClientRect() : null;
        if (rect && rect.height > 0) return Math.round(rect.height);
        if (state.host.offsetHeight > 0) return Math.round(state.host.offsetHeight);
      } catch (e) {}
      return 0;
    }

    function notifyResize() {
      if (!win || typeof win.dispatchEvent !== 'function') return;
      try {
        var ev = typeof win.Event === 'function' ? new win.Event('resize') : { type: 'resize' };
        win.dispatchEvent(ev);
      } catch (e) {}
    }

    function syncOffset() {
      if (state.syncingOffset || !doc || !doc.documentElement) return state.lastHeight;
      state.syncingOffset = true;
      try {
        var h = measureHeight();
        var prev = state.lastHeight;
        state.lastHeight = h;
        if (h > 0) {
          if (doc.body && doc.body.classList) doc.body.classList.add('has-gtb');
          if (doc.documentElement.style && doc.documentElement.style.setProperty) {
            doc.documentElement.style.setProperty('--gtb-top', h + 'px');
          }
        } else {
          if (doc.body && doc.body.classList) doc.body.classList.remove('has-gtb');
          if (doc.documentElement.style && doc.documentElement.style.removeProperty) {
            doc.documentElement.style.removeProperty('--gtb-top');
          }
        }
        if (h !== prev) notifyResize();
        return h;
      } finally {
        state.syncingOffset = false;
      }
    }

    function syncTheme() {
      if (!state.bar || state.syncingTheme) return;
      var next = resolveTheme(win, doc);
      if (state.bar.getAttribute && state.bar.getAttribute('theme') === next) return;
      state.syncingTheme = true;
      try {
        state.bar.setAttribute('theme', next);
      } finally {
        state.syncingTheme = false;
      }
    }

    function cleanupListeners() {
      if (state.timer) { clearTimeout(state.timer); state.timer = null; }
      if (state.rafId && typeof win.cancelAnimationFrame === 'function') {
        try { win.cancelAnimationFrame(state.rafId); } catch (e) {}
      }
      state.rafId = null;
      if (state.ro && state.ro.disconnect) {
        try { state.ro.disconnect(); } catch (e) {}
      }
      state.ro = null;
      while (state.cleanups.length) {
        var fn = state.cleanups.pop();
        try { fn(); } catch (e) {}
      }
    }

    function resetLayout() {
      var hadHeight = state.lastHeight > 0;
      state.lastHeight = 0;
      if (state.host) state.host.hidden = true;
      if (doc && doc.body && doc.body.classList) doc.body.classList.remove('has-gtb');
      if (doc && doc.documentElement && doc.documentElement.style && doc.documentElement.style.removeProperty) {
        doc.documentElement.style.removeProperty('--gtb-top');
      }
      if (hadHeight) notifyResize();
    }

    function removeTags() {
      if (state.linkEl && state.linkEl.remove) state.linkEl.remove();
      if (state.scriptEl && state.scriptEl.remove) state.scriptEl.remove();
      if (state.styleEl && state.styleEl.remove) state.styleEl.remove();
      state.linkEl = null;
      state.scriptEl = null;
      state.styleEl = null;
    }

    function ensureSlotStyle() {
      var head = doc && (doc.head || doc.documentElement);
      if (!head || !doc.createElement) return;
      var existing = doc.querySelector && doc.querySelector('style[data-lat-gtb-style]');
      if (existing) {
        state.styleEl = existing;
        return;
      }
      var st = doc.createElement('style');
      st.setAttribute('data-lat-gtb-style', '1');
      st.textContent =
        '.gtb-lat-left{display:inline-flex;align-items:center;gap:6px;min-width:0}'
        + '.gtb-lat-back{position:relative;display:inline-flex;align-items:center;justify-content:center;width:28px;height:28px;border-radius:7px;color:var(--gtb-text-secondary,var(--text,currentColor));text-decoration:none;border:1px solid transparent;transition:background .12s ease,color .12s ease,border-color .12s ease}'
        + '.gtb-lat-back:hover{background:var(--gtb-surface-hover,rgba(128,128,128,.14));color:var(--gtb-text,var(--text,currentColor));border-color:var(--gtb-border,rgba(128,128,128,.22))}'
        + '.gtb-lat-back:focus-visible{outline:2px solid var(--gtb-accent,var(--accent,#4a7c59));outline-offset:1px}'
        + '.gtb-lat-logo{position:relative;display:inline-flex;align-items:center;justify-content:center;width:24px;height:24px;border-radius:6px;flex:none;text-decoration:none}'
        + '.gtb-lat-logo:focus-visible{outline:2px solid var(--gtb-accent,var(--accent,#4a7c59));outline-offset:2px}'
        + '.gtb-lat-logo img{width:100%;height:100%;display:block;object-fit:cover;border-radius:6px}'
        + '@media(pointer:coarse){.gtb-lat-back::after,.gtb-lat-logo::after{content:"";position:absolute;inset:-6px}}';
      head.appendChild(st);
      state.styleEl = st;
    }

    function buildLeftSlot() {
      var wrap = doc.createElement('div');
      wrap.className = 'gtb-lat-left';
      wrap.setAttribute('slot', 'left');

      var back = doc.createElement('a');
      back.className = 'gtb-lat-back';
      back.href = '/apps/grubbery';
      back.setAttribute('href', '/apps/grubbery');
      back.setAttribute('aria-label', 'Back to Grubbery');
      back.setAttribute('title', 'Back to Grubbery');
      back.innerHTML = '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 18l-6-6 6-6"/></svg>';

      var logoUrl = logoHref(win);
      var logo = doc.createElement('a');
      logo.className = 'gtb-lat-logo';
      logo.href = logoUrl;
      logo.setAttribute('href', logoUrl);
      logo.setAttribute('aria-label', 'Lattice');
      logo.setAttribute('title', 'Lattice');

      var img = doc.createElement('img');
      img.src = '/apps/lattice/icon.svg';
      img.setAttribute('src', '/apps/lattice/icon.svg');
      img.setAttribute('alt', '');
      img.setAttribute('width', '24');
      img.setAttribute('height', '24');
      logo.appendChild(img);

      wrap.appendChild(back);
      wrap.appendChild(logo);
      return wrap;
    }

    function fallback(reason, keepPending) {
      cleanupListeners();
      state.status = 'fallback';
      state.reason = reason || 'unavailable';
      if (state.bar && state.bar.remove) state.bar.remove();
      state.bar = null;
      resetLayout();
      if (!keepPending) removeTags();
      return false;
    }

    function attachBar() {
      if (state.unmounted) return false;
      if (state.status === 'mounted' && state.bar) return true;
      if (!doc || !doc.body) return fallback('no-body', false);
      var ce = win.customElements;
      if (!ce || typeof ce.get !== 'function' || !ce.get('grubbery-topbar')) {
        return fallback('not-defined', false);
      }
      var host = doc.getElementById('gtb-host');
      if (!host) {
        host = doc.createElement('div');
        host.id = 'gtb-host';
        host.className = 'gtb-host';
        host.hidden = true;
        if (doc.body.firstChild) doc.body.insertBefore(host, doc.body.firstChild);
        else doc.body.appendChild(host);
      }
      state.host = host;

      var bar = host.querySelector ? host.querySelector('grubbery-topbar') : null;
      if (!bar) {
        bar = doc.createElement('grubbery-topbar');
        bar.setAttribute('app', 'Lattice');
        bar.setAttribute('app-icon', '/apps/lattice/icon.svg');
        bar.setAttribute('active-href', '/apps/lattice');
        bar.setAttribute('home-href', '/apps/grubbery');
        bar.setAttribute('no-document-theme', '');
        if (host.getAttribute && host.getAttribute('data-gtb-sticky') === '1') {
          bar.setAttribute('sticky', '');
        }
        host.appendChild(bar);
      }
      ensureSlotStyle();
      if (!bar.querySelector || !bar.querySelector('[slot="left"]')) {
        bar.appendChild(buildLeftSlot());
      }
      state.bar = bar;
      syncTheme();

      host.hidden = false;
      var h = syncOffset();
      if (!h && typeof win.requestAnimationFrame === 'function') {
        state.rafId = win.requestAnimationFrame(function () {
          state.rafId = null;
          if (!state.unmounted && state.status === 'mounted') syncOffset();
        });
      }

      var onTrinityTheme = function (ev) {
        if (state.syncingTheme) return;
        var next = ev && ev.detail && ev.detail.theme;
        if (next !== 'dark' && next !== 'light') return;
        if (next === resolveTheme(win, doc)) return;
        state.syncingTheme = true;
        try {
          var locked = hasActiveCustomTheme(win)
            || (isRuneSurface(win) && typeof win.latSetThemeMode !== 'function');
          if (!locked) {
            applyThemeFromTrinity(next, win, doc, state);
          }
          var actual = resolveTheme(win, doc);
          if (state.bar) {
            state.bar.setAttribute('theme', actual);
          }
        } finally {
          state.syncingTheme = false;
        }
      };
      bar.addEventListener('trinity-theme-change', onTrinityTheme);
      state.cleanups.push(function () { bar.removeEventListener('trinity-theme-change', onTrinityTheme); });

      if (win.addEventListener) {
        var onLatTheme = function () { syncTheme(); };
        var onStorage = function (ev) {
          if (!ev || !ev.key || ev.key === 'latTheme' || ev.key === 'latThemeVars' || ev.key === 'grubbery-theme') {
            syncTheme();
          }
        };
        var onResize = function () { syncOffset(); };
        win.addEventListener('lattheme', onLatTheme);
        win.addEventListener('storage', onStorage);
        win.addEventListener('resize', onResize);
        state.cleanups.push(function () {
          win.removeEventListener('lattheme', onLatTheme);
          win.removeEventListener('storage', onStorage);
          win.removeEventListener('resize', onResize);
        });
      }

      try {
        var mq = win.matchMedia && win.matchMedia('(prefers-color-scheme: dark)');
        if (mq && mq.addEventListener) {
          var onMq = function () { syncTheme(); };
          mq.addEventListener('change', onMq);
          state.cleanups.push(function () { mq.removeEventListener('change', onMq); });
        }
      } catch (e) {}

      if (typeof win.ResizeObserver === 'function') {
        try {
          state.ro = new win.ResizeObserver(function () { syncOffset(); });
          try { state.ro.observe(host, { box: 'border-box' }); } catch (e) { state.ro.observe(host); }
        } catch (e) {}
      }

      state.status = 'mounted';
      state.reason = '';
      return true;
    }

    function mount() {
      state.unmounted = false;
      if (state.status === 'mounted' || state.status === 'loading') return Promise.resolve(state.status === 'mounted');
      if (!isHosted(win, doc)) {
        state.status = 'skipped';
        state.reason = 'standalone';
        return Promise.resolve(false);
      }
      var ce = win.customElements;
      if (!ce || typeof ce.get !== 'function') {
        return Promise.resolve(fallback('no-custom-elements', false));
      }
      if (ce.get('grubbery-topbar')) {
        return Promise.resolve(attachBar());
      }

      state.status = 'loading';
      var head = doc.head || doc.documentElement;
      if (!head) return Promise.resolve(fallback('no-head', false));

      var scriptUrl = opts.scriptUrl || SCRIPT_URL;
      var cssUrl = opts.cssUrl || CSS_URL;

      return new Promise(function (resolve) {
        var settled = false;
        var hardFailed = false;

        function settle(ok, why, keepPending) {
          if (settled) return;
          settled = true;
          if (state.timer) { clearTimeout(state.timer); state.timer = null; }
          if (ok) resolve(attachBar());
          else resolve(fallback(why, !!keepPending));
        }

        function onLateDefined() {
          if (state.unmounted || hardFailed) return;
          if (settled) {
            attachBar();
          } else {
            settle(true);
          }
        }

        function injectTags() {
          if (state.unmounted || hardFailed) return;
          var existingLink = doc.querySelector && doc.querySelector('link[data-lat-gtb]');
          if (!existingLink) {
            var link = doc.createElement('link');
            link.rel = 'stylesheet';
            link.href = cssUrl;
            link.setAttribute('data-lat-gtb', '1');
            link.onerror = function () {
              if (link.remove) link.remove();
              if (state.linkEl === link) state.linkEl = null;
            };
            head.appendChild(link);
            state.linkEl = link;
          }

          var script = doc.querySelector && doc.querySelector('script[data-lat-gtb]');
          if (!script) {
            script = doc.createElement('script');
            script.src = scriptUrl;
            script.async = true;
            script.setAttribute('data-lat-gtb', '1');
            script.onload = function () {
              if (ce.get('grubbery-topbar')) {
                onLateDefined();
              } else if (typeof ce.whenDefined !== 'function') {
                hardFailed = true;
                settle(false, 'not-defined', false);
              }
            };
            script.onerror = function () {
              hardFailed = true;
              settle(false, 'load-error', false);
            };
            head.appendChild(script);
            state.scriptEl = script;
          } else if (typeof ce.whenDefined !== 'function') {
            hardFailed = true;
            settle(false, 'not-defined', false);
          }
        }

        state.timer = setTimeout(function () {
          settle(false, 'timeout', true);
        }, timeoutMs);

        if (typeof ce.whenDefined === 'function') {
          ce.whenDefined('grubbery-topbar').then(onLateDefined, function () {
            hardFailed = true;
            settle(false, 'define-error', false);
          });
        }

        var existingScript = doc.querySelector && doc.querySelector('script[data-lat-gtb]');
        if (!existingScript && typeof win.fetch === 'function') {
          var cachedFail = readProbeFail(win);
          if (cachedFail) {
            hardFailed = true;
            settle(false, cachedFail, false);
            return;
          }
          var probe = function (method) {
            return win.fetch(scriptUrl, { method: method, credentials: 'same-origin' });
          };
          var handleProbe = function (res, method) {
            if (state.unmounted || hardFailed) return;
            if (method === 'HEAD' && res && res.status === 405) {
              return probe('GET').then(function (r2) { return handleProbe(r2, 'GET'); });
            }
            var ct = res && res.headers && typeof res.headers.get === 'function'
              ? (res.headers.get('content-type') || '')
              : '';
            if (res && res.body && typeof res.body.cancel === 'function') {
              try { res.body.cancel().catch(function () {}); } catch (e) {}
            }
            if (!res || !res.ok) {
              if (res && res.status === 404) writeProbeFail(win, 'load-error');
              hardFailed = true;
              settle(false, 'load-error', false);
              return;
            }
            if (!/\b(?:java|ecma)script\b/i.test(ct)) {
              writeProbeFail(win, 'not-javascript');
              hardFailed = true;
              settle(false, 'not-javascript', false);
              return;
            }
            clearProbeFail(win);
            injectTags();
          };
          probe('HEAD').then(function (res) {
            return handleProbe(res, 'HEAD');
          }, function () {
            if (state.unmounted || hardFailed) return;
            hardFailed = true;
            settle(false, 'load-error', false);
          });
        } else {
          injectTags();
        }
      });
    }

    function unmount() {
      state.unmounted = true;
      cleanupListeners();
      if (state.bar && state.bar.remove) state.bar.remove();
      state.bar = null;
      resetLayout();
      removeTags();
      if (state.touchedColorScheme && doc && doc.documentElement && doc.documentElement.style) {
        doc.documentElement.style.colorScheme = state.prevColorScheme;
      }
      state.touchedColorScheme = false;
      state.prevColorScheme = '';
      state.status = 'idle';
      state.reason = '';
    }

    return {
      mount: mount,
      unmount: unmount,
      syncOffset: syncOffset,
      syncTheme: syncTheme,
      state: function () { return { status: state.status, reason: state.reason || '', mounted: state.status === 'mounted' }; },
    };
  }

  var api = {
    SCRIPT_URL: SCRIPT_URL,
    CSS_URL: CSS_URL,
    isHosted: isHosted,
    resolveTheme: resolveTheme,
    applyThemeFromTrinity: applyThemeFromTrinity,
    createController: createController,
  };

  root.latGrubberyTopbar = api;

  if (!root.__LATTICE_TOPBAR_TEST__ && root.document) {
    var ctrl = createController({ window: root, document: root.document });
    api.controller = ctrl;
    if (root.document.readyState === 'loading') {
      root.document.addEventListener('DOMContentLoaded', function () { ctrl.mount(); }, { once: true });
    } else {
      ctrl.mount();
    }
  }
})(typeof globalThis !== 'undefined' ? globalThis : window);
