// ui-src/pub/core.mjs: pure, DOM-free core logic for the consumer-friendly
// Lattice publishing and discovery front-end (/apps/lattice/pub).
// Imported directly by fast Node unit tests and bundled into ui-app/pub.js.

export const AUDIO_EXTS = new Set(['mp3', 'm4a', 'wav', 'ogg', 'oga', 'flac', 'opus', 'aac', 'weba']);
export const VIDEO_EXTS = new Set(['mp4', 'webm', 'mov', 'm4v', 'ogv']);
export const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'avif', 'bmp']);

export const CURATED_CATEGORIES = [
  { id: 'all', label: 'All' },
  { id: 'featured', label: 'Featured' },
  { id: 'software', label: 'Software' },
  { id: 'guides', label: 'Guides' },
  { id: 'essays', label: 'Essays' },
  { id: 'media', label: 'Audio & Video' },
  { id: 'community', label: 'Community' },
];

export function escHtml(s) {
  return String(s == null ? '' : s)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

export function escAttr(s) {
  return escHtml(s);
}

export function encodePathSegments(path) {
  return String(path || '')
    .replace(/^\/+/, '')
    .split('/')
    .filter(Boolean)
    .map((seg) => encodeURIComponent(seg))
    .join('/');
}

function hasPathTraversal(s) {
  if (s.includes('\\') || s.includes('..')) return true;
  if (/%2e/i.test(s) || /%2f/i.test(s) || /%5c/i.test(s)) return true;
  return false;
}

// Allow http(s)://, urb://, or safe local asset paths (/apps/lattice/f/ and /apps/lattice/c/).
// Reject javascript:, vbscript:, data:, protocol-relative //, control chars, traversal,
// and same-origin action routes (such as /apps/lattice/clip or /apps/lattice/share).
export function isSafeUrl(raw, opts = {}) {
  const s = String(raw || '').trim();
  if (!s || /[\u0000-\u001f\u007f]/.test(s)) return false;
  if (s.startsWith('//') || s.includes('\\')) return false;
  if (/^https?:\/\//i.test(s)) return true;
  if (/^urb:\/\/~[a-z][a-z0-9-]*/i.test(s)) return !hasPathTraversal(s);
  if (s.startsWith('/apps/lattice/')) {
    if (opts.own === false) return false;
    if (hasPathTraversal(s)) return false;
    if (s.includes('?')) return false;
    return s.startsWith('/apps/lattice/f/') || s.startsWith('/apps/lattice/c/');
  }
  return false;
}

// Embeds (img/audio/video) have an additional privacy gate for non-own pages:
// external http(s):// media requires allowRemoteMedia=true so opening a stranger's
// page never leaks the reader's IP without consent.
export function isSafeEmbedUrl(raw, opts = {}) {
  if (!isSafeUrl(raw, opts)) return false;
  const s = String(raw || '').trim();
  if (isUrbUrl(s)) return false;
  return true;
}

export function isExternalHttpUrl(raw) {
  return /^https?:\/\//i.test(String(raw || '').trim());
}

export function hostOfUrl(raw) {
  try {
    return new URL(String(raw || '')).host;
  } catch {
    return 'external host';
  }
}

export function isUrbUrl(raw) {
  return /^urb:\/\/~[a-z][a-z0-9-]*/i.test(String(raw || '').trim());
}

export function isShipHandle(raw) {
  return /^~[a-z]{3,6}(?:-[a-z]{3,6})*(?:--[a-z]{3,6}(?:-[a-z]{3,6})*)?$/i.test(String(raw || '').trim());
}

export function urlExt(raw) {
  const s = String(raw || '').trim().split(/[?#]/)[0];
  const last = s.split('/').pop() || '';
  const dot = last.lastIndexOf('.');
  if (dot <= 0) return '';
  return last.slice(dot + 1).toLowerCase();
}

export function mediaKindOfUrl(raw) {
  const s = String(raw || '').trim();
  const hashIdx = s.indexOf('#');
  if (hashIdx >= 0) {
    const hash = s.slice(hashIdx + 1).toLowerCase();
    if (hash === 'audio') return 'audio';
    if (hash === 'video') return 'video';
    if (hash === 'image') return 'image';
  }
  const ext = urlExt(s);
  if (AUDIO_EXTS.has(ext)) return 'audio';
  if (VIDEO_EXTS.has(ext)) return 'video';
  if (IMAGE_EXTS.has(ext)) return 'image';
  return 'link';
}

export function slugifyTitle(title) {
  const s = String(title || '')
    .toLowerCase()
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 64)
    .replace(/-+$/g, '');
  return s || 'untitled-post';
}

export function defaultPostPath(title) {
  return 'posts/' + slugifyTitle(title);
}

export function validatePostPath(path) {
  const p = String(path || '').trim().replace(/^\/+|\/+$/g, '');
  if (!p) return { ok: false, error: 'Post address cannot be empty.' };
  const segs = p.split('/');
  for (const seg of segs) {
    if (!seg || seg === '.' || seg === '..') {
      return { ok: false, error: 'Post address contains an invalid segment.' };
    }
    if (!/^[a-z0-9][a-z0-9._-]*$/i.test(seg)) {
      return { ok: false, error: 'Use letters, numbers, hyphens, dots, or underscores in the URL slug.' };
    }
  }
  return { ok: true, path: segs.map((s) => s.toLowerCase()).join('/') };
}

export function isEditablePostKind(kind) {
  const k = String(kind || '').toLowerCase();
  return k === 'md' || k === 'gmi';
}

export function humanizePath(path) {
  const leaf = String(path || '').split('/').filter(Boolean).pop() || 'Untitled';
  return leaf
    .replace(/[-_]+/g, ' ')
    .replace(/\b\w/g, (c) => c.toUpperCase());
}

export function initialsOf(name) {
  const cleaned = String(name || '?').replace(/^~/, '').trim();
  const parts = cleaned.split(/[\s-]+/).filter(Boolean);
  if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
  return cleaned.slice(0, 2).toUpperCase() || '?';
}

export function parsePostDoc(body, fallbackTitle, path) {
  const text = String(body || '').replace(/\r\n?/g, '\n');
  const lines = text.split('\n');
  let title = '';
  let subtitle = '';
  let bodyStart = 0;

  let i = 0;
  while (i < lines.length && !lines[i].trim()) i++;

  if (i < lines.length && /^#\s+/.test(lines[i])) {
    title = lines[i].replace(/^#\s+/, '').trim();
    i++;
    while (i < lines.length && !lines[i].trim()) i++;
    if (i < lines.length && /^>\s+/.test(lines[i])) {
      // Only treat a single-line blockquote (followed by blank line or EOF) as a subtitle,
      // so multi-line blockquotes stay intact inside the body.
      const nextLine = i + 1 < lines.length ? lines[i + 1] : '';
      const subCand = lines[i].replace(/^>\s+/, '').trim();
      if (!nextLine.trim() && subCand.length > 0 && subCand.length <= 220) {
        subtitle = subCand;
        i++;
        while (i < lines.length && !lines[i].trim()) i++;
      }
    }
    bodyStart = i;
  }

  const contentBody = lines.slice(bodyStart).join('\n').trim();
  const resolvedTitle = title || String(fallbackTitle || '').trim() || humanizePath(path);

  let coverImage = '';
  let hasAudio = false;
  let hasVideo = false;
  const urlRe = /!\[[^\]]*\]\(([^)\s]+)(?:\s+"[^"]*")?\)|\[[^\]]*\]\(([^)\s]+)(?:\s+"[^"]*")?\)|^=>\s+(\S+)/gm;
  let m;
  while ((m = urlRe.exec(text)) !== null) {
    const u = m[1] || m[2] || m[3] || '';
    if (!isSafeUrl(u)) continue;
    const mk = mediaKindOfUrl(u);
    if (mk === 'image' && !coverImage) coverImage = u;
    if (mk === 'audio') hasAudio = true;
    if (mk === 'video') hasVideo = true;
  }

  const plain = (subtitle || contentBody || text)
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/!\[([^\]]*)\]\([^)]+\)/g, '$1')
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/^=>\s+\S+\s*/gm, '')
    .replace(/^#{1,6}\s+/gm, '')
    .replace(/^>\s*/gm, '')
    .replace(/[*_`~]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
  const excerpt = plain.length > 180 ? plain.slice(0, 177).trimEnd() + '...' : plain;

  const words = (text.replace(/```[\s\S]*?```/g, ' ').match(/\S+/g) || []).length;
  const readMinutes = Math.max(1, Math.round(words / 220));
  const mediaType = hasVideo ? 'video' : hasAudio ? 'audio' : 'article';

  return {
    title: resolvedTitle,
    hasHeading: Boolean(title),
    subtitle,
    bodyWithoutHeader: contentBody,
    excerpt,
    words,
    readMinutes,
    coverImage,
    mediaType,
  };
}

export function composePostMarkdown({ title, subtitle, body, includeHeading = true }) {
  const parts = [];
  const t = String(title || '').trim();
  const s = String(subtitle || '').trim();
  const b = String(body || '').replace(/\r\n?/g, '\n').trim();
  if (includeHeading && t) parts.push('# ' + t);
  if (s) parts.push('> ' + s.replace(/\n+/g, ' '));
  if (b) parts.push(b);
  return parts.join('\n\n') + '\n';
}

// Append #audio or #video hint when URL lacks a recognized extension so both
// /pub and server-side lattice-md render presigned/extensionless media cleanly.
export function formatMediaSnippet(kind, url, caption) {
  let u = String(url || '').trim();
  const label = String(caption || '').trim();
  if (!isSafeEmbedUrl(u)) return '';
  if (kind === 'audio' && mediaKindOfUrl(u) !== 'audio' && !u.includes('#')) {
    u += '#audio';
  } else if (kind === 'video' && mediaKindOfUrl(u) !== 'video' && !u.includes('#')) {
    u += '#video';
  }
  if (kind === 'image') return `![${label || 'Image'}](${u})`;
  if (kind === 'audio') return `![${label || 'Audio'}](${u})`;
  if (kind === 'video') return `![${label || 'Video'}](${u})`;
  return `[${label || u}](${u})`;
}

export function renderMediaEmbed(url, label, forceKind, opts = {}) {
  const own = opts.own !== false;
  const allowRemoteMedia = own || opts.allowRemoteMedia === true;
  if (!isSafeEmbedUrl(url, { own })) return escHtml(label || url);
  const kind = forceKind || mediaKindOfUrl(url);
  const safeUrl = escAttr(url);
  const safeLabel = escHtml(label || '');

  if (!allowRemoteMedia && isExternalHttpUrl(url)) {
    const host = escHtml(hostOfUrl(url));
    const kindWord = kind === 'audio' ? 'audio' : kind === 'video' ? 'video' : 'image';
    const title = safeLabel || `${kindWord} from ${host}`;
    return `<div class="pub-media pub-media-gated"><div class="pub-media-head"><span>${title}</span><span class="pub-muted">External ${kindWord} (${host})</span></div><div class="pub-row-gap"><button type="button" class="pub-btn sm" data-load-remote-media="1">Load external media</button><a class="pub-text-btn" href="${safeUrl}" target="_blank" rel="noopener noreferrer">Open source &#8599;</a></div></div>`;
  }

  if (kind === 'audio') {
    const title = safeLabel || escHtml(humanizePath(url.split(/[?#]/)[0].replace(/\.[^.]+$/, '')));
    return `<div class="pub-media pub-audio"><div class="pub-media-head"><span class="pub-media-ico" aria-hidden="true">&#9835;</span><span class="pub-media-title">${title}</span></div><audio controls preload="metadata" src="${safeUrl}">Your browser does not support audio playback.</audio></div>`;
  }
  if (kind === 'video') {
    const cap = safeLabel ? `<figcaption>${safeLabel}</figcaption>` : '';
    return `<figure class="pub-media pub-video"><video controls playsinline preload="metadata" src="${safeUrl}">Your browser does not support video playback.</video>${cap}</figure>`;
  }
  if (kind === 'image') {
    const cap = safeLabel ? `<figcaption>${safeLabel}</figcaption>` : '';
    return `<figure class="pub-media pub-image"><img src="${safeUrl}" alt="${escAttr(label || '')}" loading="lazy">${cap}</figure>`;
  }
  return renderLinkHtml(url, label || url, opts);
}

export function renderLinkHtml(url, text, opts = {}) {
  const own = opts.own !== false;
  const safeText = opts.rawHtmlText ? text : escHtml(text || url);
  if (!isSafeUrl(url, { own })) return safeText;
  const safeHref = escAttr(url);
  if (isUrbUrl(url)) {
    return `<a href="#read/${encodeURIComponent(url)}" class="pub-urb-link" data-urb="${safeHref}">${safeText}</a>`;
  }
  if (isExternalHttpUrl(url)) {
    return `<a href="${safeHref}" target="_blank" rel="noopener noreferrer">${safeText}</a>`;
  }
  return `<a href="${safeHref}">${safeText}</a>`;
}

function renderInlineMarkdown(line, opts = {}) {
  const own = opts.own !== false;
  const allowRemoteMedia = own || opts.allowRemoteMedia === true;
  const tokens = [];
  const hold = (html) => {
    const idx = tokens.length;
    tokens.push(html);
    return `\u0000T${idx}\u0000`;
  };

  // Strip NUL bytes up front so user input cannot spoof placeholder tokens
  let s = String(line || '').replace(/\u0000/g, '');

  // Inline code first so formatting inside backticks is untouched
  s = s.replace(/`([^`\n]+)`/g, (_, code) => hold(`<code>${escHtml(code)}</code>`));

  // Images / embedded audio / video: ![alt](url)
  s = s.replace(/!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g, (_, alt, url) => {
    if (!isSafeEmbedUrl(url, { own })) return hold(escHtml(alt));
    const kind = mediaKindOfUrl(url);
    if (kind === 'audio' || kind === 'video' || (!allowRemoteMedia && isExternalHttpUrl(url))) {
      return hold(renderMediaEmbed(url, alt, kind === 'link' ? 'image' : kind, opts));
    }
    return hold(`<img src="${escAttr(url)}" alt="${escAttr(alt)}" loading="lazy" class="pub-inline-img">`);
  });

  // Links: [label](url). Label may contain held tokens (e.g. inline code or linked image).
  s = s.replace(/\[([^\]]+)\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g, (_, label, url) => {
    const labelHtml = escHtml(label);
    return hold(renderLinkHtml(url, labelHtml, { ...opts, rawHtmlText: true }));
  });

  // Escape remaining raw HTML before formatting spans
  s = escHtml(s);

  // Bold, italic, strikethrough
  s = s.replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>');
  s = s.replace(/__([^_\n]+)__/g, '<strong>$1</strong>');
  s = s.replace(/\*([^*\n]+)\*/g, '<em>$1</em>');
  s = s.replace(/(^|[\s(])_([^_\n]+)_(?=[\s).,!?:;]|$)/g, '$1<em>$2</em>');
  s = s.replace(/~~([^~\n]+)~~/g, '<del>$1</del>');

  // Restore held tokens in a bounded loop to handle nested links/images/code
  let guard = 0;
  while (/\u0000T\d+\u0000/.test(s) && guard++ < 10) {
    s = s.replace(/\u0000T(\d+)\u0000/g, (_, i) => tokens[Number(i)] || '');
  }
  return s;
}

export function renderMarkdown(source, opts = {}) {
  const own = opts.own !== false;
  const lines = String(source || '').replace(/\r\n?/g, '\n').split('\n');
  const out = [];
  let inCode = false;
  let codeLang = '';
  let codeBuf = [];
  let listType = '';
  let paraBuf = [];
  let quoteBuf = [];

  const flushPara = () => {
    if (!paraBuf.length) return;
    const raw = paraBuf.join(' ').trim();
    paraBuf = [];
    if (!raw) return;
    const soloEmbed = /^!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)$/.exec(raw);
    if (soloEmbed && isSafeEmbedUrl(soloEmbed[2], { own })) {
      const k = mediaKindOfUrl(soloEmbed[2]);
      out.push(renderMediaEmbed(soloEmbed[2], soloEmbed[1], k === 'link' ? 'image' : k, opts));
      return;
    }
    const soloMediaLink = /^\[([^\]]+)\]\(([^)\s]+)(?:\s+"[^"]*")?\)$/.exec(raw);
    if (soloMediaLink && isSafeEmbedUrl(soloMediaLink[2], { own })) {
      const k = mediaKindOfUrl(soloMediaLink[2]);
      if (k === 'audio' || k === 'video') {
        out.push(renderMediaEmbed(soloMediaLink[2], soloMediaLink[1], k, opts));
        return;
      }
    }
    if (isSafeEmbedUrl(raw, { own })) {
      const k = mediaKindOfUrl(raw);
      if (k === 'audio' || k === 'video') {
        out.push(renderMediaEmbed(raw, '', k, opts));
        return;
      }
    }
    out.push(`<p>${renderInlineMarkdown(raw, opts)}</p>`);
  };

  const flushQuote = () => {
    if (!quoteBuf.length) return;
    const html = quoteBuf.map((l) => renderInlineMarkdown(l, opts)).join('<br>');
    quoteBuf = [];
    out.push(`<blockquote><p>${html}</p></blockquote>`);
  };

  const flushList = () => {
    if (!listType) return;
    out.push(listType === 'ol' ? '</ol>' : '</ul>');
    listType = '';
  };

  for (const line of lines) {
    if (inCode) {
      if (/^```/.test(line.trim())) {
        const cls = codeLang ? ` class="language-${escAttr(codeLang)}"` : '';
        out.push(`<pre><code${cls}>${escHtml(codeBuf.join('\n'))}</code></pre>`);
        inCode = false;
        codeLang = '';
        codeBuf = [];
      } else {
        codeBuf.push(line);
      }
      continue;
    }

    const fence = /^```\s*([a-zA-Z0-9_-]*)/.exec(line.trim());
    if (fence) {
      flushPara();
      flushQuote();
      flushList();
      inCode = true;
      codeLang = fence[1] || '';
      codeBuf = [];
      continue;
    }

    if (!line.trim()) {
      flushPara();
      flushQuote();
      flushList();
      continue;
    }

    if (/^(?:---+|\*\*\*+|___+)\s*$/.test(line.trim())) {
      flushPara();
      flushQuote();
      flushList();
      out.push('<hr>');
      continue;
    }

    const heading = /^(#{1,6})\s+(.*)$/.exec(line);
    if (heading) {
      flushPara();
      flushQuote();
      flushList();
      const lvl = heading[1].length;
      out.push(`<h${lvl}>${renderInlineMarkdown(heading[2].trim(), opts)}</h${lvl}>`);
      continue;
    }

    const bq = /^>\s?(.*)$/.exec(line);
    if (bq) {
      flushPara();
      flushList();
      quoteBuf.push(bq[1]);
      continue;
    }

    const ul = /^[ \t]*[-*+]\s+(.*)$/.exec(line);
    if (ul) {
      flushPara();
      flushQuote();
      if (listType !== 'ul') {
        flushList();
        listType = 'ul';
        out.push('<ul>');
      }
      out.push(`<li>${renderInlineMarkdown(ul[1], opts)}</li>`);
      continue;
    }

    const ol = /^[ \t]*\d+\.\s+(.*)$/.exec(line);
    if (ol) {
      flushPara();
      flushQuote();
      if (listType !== 'ol') {
        flushList();
        listType = 'ol';
        out.push('<ol>');
      }
      out.push(`<li>${renderInlineMarkdown(ol[1], opts)}</li>`);
      continue;
    }

    flushQuote();
    flushList();
    paraBuf.push(line.trim());
  }

  if (inCode) {
    out.push(`<pre><code>${escHtml(codeBuf.join('\n'))}</code></pre>`);
  }
  flushPara();
  flushQuote();
  flushList();
  return out.join('\n');
}

export function renderGemtext(source, opts = {}) {
  const lines = String(source || '').replace(/\r\n?/g, '\n').split('\n');
  const out = [];
  let inPre = false;
  let preBuf = [];
  let inList = false;

  const closeList = () => {
    if (inList) {
      out.push('</ul>');
      inList = false;
    }
  };

  for (const line of lines) {
    if (line.startsWith('```')) {
      closeList();
      if (inPre) {
        out.push(`<pre><code>${escHtml(preBuf.join('\n'))}</code></pre>`);
        inPre = false;
        preBuf = [];
      } else {
        inPre = true;
        preBuf = [];
      }
      continue;
    }
    if (inPre) {
      preBuf.push(line);
      continue;
    }
    if (!line.trim()) {
      closeList();
      continue;
    }
    const h = /^(#{1,3})\s+(.*)$/.exec(line);
    if (h) {
      closeList();
      const lvl = h[1].length;
      out.push(`<h${lvl}>${escHtml(h[2].trim())}</h${lvl}>`);
      continue;
    }
    if (line.startsWith('=>')) {
      closeList();
      const rest = line.slice(2).trim();
      const m = /^(\S+)(?:\s+(.*))?$/.exec(rest);
      if (m) {
        const url = m[1];
        const label = (m[2] || '').trim() || url;
        const kind = mediaKindOfUrl(url);
        if (kind === 'audio' || kind === 'video' || kind === 'image') {
          out.push(renderMediaEmbed(url, label, kind, opts));
        } else {
          out.push(`<p class="pub-gmi-link">${renderLinkHtml(url, label, opts)}</p>`);
        }
      }
      continue;
    }
    if (line.startsWith('* ')) {
      if (!inList) {
        out.push('<ul>');
        inList = true;
      }
      out.push(`<li>${escHtml(line.slice(2).trim())}</li>`);
      continue;
    }
    if (line.startsWith('>')) {
      closeList();
      out.push(`<blockquote><p>${escHtml(line.slice(1).trim())}</p></blockquote>`);
      continue;
    }
    closeList();
    out.push(`<p>${escHtml(line)}</p>`);
  }
  if (inPre) {
    out.push(`<pre><code>${escHtml(preBuf.join('\n'))}</code></pre>`);
  }
  closeList();
  return out.join('\n');
}

export function renderRichContent(body, mode, opts = {}) {
  const m = String(mode || 'md').toLowerCase();
  if (m === 'gmi') return renderGemtext(body, opts);
  if (m === 'text') return `<pre class="pub-plain">${escHtml(body || '')}</pre>`;
  return renderMarkdown(body, opts);
}

export function normalizeVisibility(share) {
  const s = String(share || 'private').toLowerCase();
  if (s === 'clearweb') {
    return { mode: 'clearweb', label: 'Public Web', badge: 'public', published: true };
  }
  if (s === 'shared' || s === 'urbit') {
    return { mode: 'shared', label: 'Network Only', badge: 'network', published: true };
  }
  return { mode: 'private', label: 'Draft', badge: 'draft', published: false };
}

export function buildShareLinks({ origin, ship, path, mode }) {
  const cleanPath = String(path || '').replace(/^\/+/, '');
  const encodedPath = encodePathSegments(cleanPath);
  const cleanOrigin = String(origin || '').replace(/\/+$/, '');
  const vis = normalizeVisibility(mode);
  return {
    webUrl: vis.mode === 'clearweb' && encodedPath ? `${cleanOrigin}/apps/lattice/c/${encodedPath}` : '',
    urbUrl: vis.published && ship && encodedPath ? `urb://${ship}/${encodedPath}` : '',
    readerUrl: `#read/${encodeURIComponent('local:' + cleanPath)}`,
  };
}

// Consumer Studio focuses on authored md/gmi posts and excludes system folders.
export function isUserPostNode(node, showAll = false) {
  if (!node || !node.page) return false;
  if (showAll) return true;
  const p = String(node.path || '');
  if (!p) return false;
  if (p.startsWith('conflicts/') || p.startsWith('clips/') || p.startsWith('journal/')) return false;
  return isEditablePostKind(node.kind);
}

export function tokenizeQuery(raw) {
  return String(raw || '')
    .slice(0, 256)
    .toLowerCase()
    .split(/[^\p{L}\p{N}~_-]+/u)
    .filter(Boolean)
    .slice(0, 12);
}

function scoreField(term, field, weight) {
  const hay = String(field || '').toLowerCase();
  if (!hay || !term) return 0;
  if (hay === term) return 4 * weight;
  if (hay.startsWith(term)) return 3 * weight;
  if (hay.includes(term)) return 2 * weight;
  return 0;
}

function scoreAllTerms(terms, fields) {
  if (!terms.length) return 1;
  let total = 0;
  for (const term of terms) {
    let best = 0;
    for (const [val, w] of fields) {
      if (Array.isArray(val)) {
        // Align with Hoon score-tags: best single tag score per term
        let tagBest = 0;
        for (const item of val) {
          const s = scoreField(term, item, w);
          if (s > tagBest) tagBest = s;
        }
        best += tagBest;
      } else {
        best += scoreField(term, val, w);
      }
    }
    if (best === 0) return 0;
    total += best;
  }
  return total;
}

export function matchesCategory(catFilter, itemCategory, itemTags, itemMedia) {
  const want = String(catFilter || '').toLowerCase();
  if (!want || want === 'all') return true;
  if (want === 'media') {
    const m = String(itemMedia || '').toLowerCase();
    return m === 'audio' || m === 'video' || String(itemCategory || '').toLowerCase() === 'media';
  }
  if (String(itemCategory || '').toLowerCase() === want) return true;
  return Array.isArray(itemTags) && itemTags.some((t) => String(t).toLowerCase() === want);
}

export function detectDirectTarget(raw) {
  const s = String(raw || '').trim();
  if (!s) return null;
  if (isUrbUrl(s)) {
    return { kind: 'urb', url: s, label: s };
  }
  if (isShipHandle(s)) {
    const ship = s.toLowerCase();
    return { kind: 'creator', ship, url: `urb://${ship}/index`, label: ship };
  }
  return null;
}

export function searchCatalog({
  query = '',
  category = 'all',
  creators = [],
  featured = [],
  localPages = [],
  folderFollows = [],
  bookmarks = [],
} = {}) {
  const trimmed = String(query || '').trim();
  const terms = tokenizeQuery(trimmed);
  const directTarget = detectDirectTarget(trimmed);

  // Non-empty query with zero searchable tokens (e.g. punctuation-only) returns no hits
  if (trimmed && !terms.length) {
    return {
      query: String(query || ''),
      category: String(category || 'all'),
      directTarget,
      creators: [],
      featured: [],
      local: [],
      following: [],
      bookmarks: [],
      total: 0,
    };
  }

  const matchedCreators = [];
  for (const c of creators) {
    if (!matchesCategory(category, c.category, c.tags, '')) continue;
    const score = scoreAllTerms(terms, [
      [c.name, 10],
      [c.handle || c.ship, 9],
      [c.ship, 9],
      [c.category, 5],
      [c.tags || [], 6],
      [c.bio, 3],
    ]);
    if (score > 0) matchedCreators.push({ ...c, _score: score });
  }
  matchedCreators.sort((a, b) => b._score - a._score || String(a.name).localeCompare(String(b.name)));

  const matchedFeatured = [];
  for (const f of featured) {
    if (!matchesCategory(category, f.category, f.tags, f.media)) continue;
    const score = scoreAllTerms(terms, [
      [f.title, 10],
      [f.author, 7],
      [f.ship, 7],
      [f.category, 5],
      [f.media, 4],
      [f.tags || [], 6],
      [f.summary, 3],
      [f.url, 2],
    ]);
    if (score > 0) matchedFeatured.push({ ...f, _score: score });
  }
  matchedFeatured.sort((a, b) => b._score - a._score || String(a.title).localeCompare(String(b.title)));

  const matchedLocal = [];
  if (terms.length || category === 'media') {
    for (const p of localPages) {
      if (!isUserPostNode(p, false)) continue;
      const meta = p._meta || parsePostDoc(p.body || '', p.dname, p.path);
      if (category === 'media' && meta.mediaType === 'article') continue;
      const score = scoreAllTerms(terms, [
        [meta.title, 10],
        [p.path, 7],
        [meta.subtitle, 6],
        [p.body || '', 2],
      ]);
      if (score > 0) matchedLocal.push({ ...p, _meta: meta, _score: score });
    }
    matchedLocal.sort((a, b) => b._score - a._score || String(a._meta.title).localeCompare(String(b._meta.title)));
  }

  const matchedFollowing = [];
  if (terms.length) {
    for (const fol of folderFollows) {
      for (const pg of fol.pages || []) {
        const url = `urb://${fol.host}${pg.key}`;
        const score = scoreAllTerms(terms, [
          [pg.title, 10],
          [fol.host, 8],
          [fol.path, 5],
          [pg.key, 4],
        ]);
        if (score > 0) {
          matchedFollowing.push({
            host: fol.host,
            folder: fol.path,
            key: pg.key,
            title: pg.title || humanizePath(pg.key),
            url,
            isNew: Boolean(pg.new),
            _score: score,
          });
        }
      }
    }
    matchedFollowing.sort((a, b) => b._score - a._score || String(a.title).localeCompare(String(b.title)));
  }

  const matchedBookmarks = [];
  if (terms.length) {
    for (const bm of bookmarks) {
      const score = scoreAllTerms(terms, [
        [bm.title, 10],
        [bm.url, 6],
        [bm.folder, 4],
      ]);
      if (score > 0) matchedBookmarks.push({ ...bm, _score: score });
    }
    matchedBookmarks.sort((a, b) => b._score - a._score || String(a.title).localeCompare(String(b.title)));
  }

  return {
    query: String(query || ''),
    category: String(category || 'all'),
    directTarget,
    creators: matchedCreators,
    featured: matchedFeatured,
    local: matchedLocal.slice(0, 20),
    following: matchedFollowing.slice(0, 20),
    bookmarks: matchedBookmarks.slice(0, 20),
    total:
      matchedCreators.length +
      matchedFeatured.length +
      matchedLocal.length +
      matchedFollowing.length +
      matchedBookmarks.length,
  };
}

export const PAYWALL_MAX_SATS = 2100000000;
export const PAYWALL_MAX_CENTS = 10000000;
export const PAYWALL_MAX_TEASER = 600;

export function normalizePaywall(raw) {
  if (!raw || typeof raw !== 'object') {
    return { enabled: false, amount: 0, currency: 'sats', teaser: '', unlocks: 0 };
  }
  const currency = raw.currency === 'usd' ? 'usd' : 'sats';
  const amtNum = Number(raw.amount);
  const amount = Number.isFinite(amtNum) && amtNum > 0 ? Math.floor(amtNum) : 0;
  const enabled = Boolean(raw.enabled) && amount > 0;
  const teaser = String(raw.teaser || '').trim().slice(0, PAYWALL_MAX_TEASER);
  const unlocks = Number.isFinite(Number(raw.unlocks)) && Number(raw.unlocks) > 0
    ? Math.floor(Number(raw.unlocks))
    : 0;
  return { enabled, amount, currency, teaser, unlocks };
}

export function formatPaywallPrice(pw) {
  if (!pw || !pw.amount) return '';
  if (pw.currency === 'usd') {
    const dollars = Math.floor(pw.amount / 100);
    const cents = String(pw.amount % 100).padStart(2, '0');
    return `$${dollars.toLocaleString('en-US')}.${cents}`;
  }
  return `${Math.floor(pw.amount).toLocaleString('en-US')} sats`;
}

export function parsePaywallAmountInput(raw, currency) {
  let s = String(raw || '').trim();
  if (!s) return 0;
  if (currency === 'usd') {
    if (s.startsWith('$')) s = s.slice(1).trim();
    if (!/^(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d{1,2})?$/.test(s)) return NaN;
    const clean = s.replace(/,/g, '');
    const [whole, frac = ''] = clean.split('.');
    return Number(whole) * 100 + Number(frac.padEnd(2, '0'));
  }
  if (!/^(?:\d{1,3}(?:,\d{3})+|\d+)$/.test(s)) return NaN;
  return Number(s.replace(/,/g, ''));
}

export function formatPaywallAmountInput(amount, currency) {
  const n = Math.floor(Number(amount) || 0);
  if (n <= 0) return '';
  if (currency === 'usd') {
    return `${Math.floor(n / 100)}.${String(n % 100).padStart(2, '0')}`;
  }
  return String(n);
}

function utf8ByteLength(s) {
  const str = String(s || '');
  if (typeof TextEncoder !== 'undefined') return new TextEncoder().encode(str).length;
  let bytes = 0;
  for (let i = 0; i < str.length; i++) {
    const cp = str.codePointAt(i);
    if (cp > 0xffff) i++;
    bytes += cp <= 0x7f ? 1 : cp <= 0x7ff ? 2 : cp <= 0xffff ? 3 : 4;
  }
  return bytes;
}

export function validatePaywallDraft({ enabled, amount, currency, teaser }) {
  const cur = currency === 'usd' ? 'usd' : 'sats';
  const ts = String(teaser || '').trim();
  if (utf8ByteLength(ts) > PAYWALL_MAX_TEASER) {
    return { ok: false, error: `Paywall teaser must be ${PAYWALL_MAX_TEASER} UTF-8 bytes or fewer.` };
  }
  if (!enabled) {
    return { ok: true, config: { enabled: false, amount: 0, currency: cur, teaser: ts } };
  }
  if (!Number.isInteger(amount) || amount <= 0) {
    return { ok: false, error: cur === 'usd' ? 'Enter a valid USD price (e.g. 5.00).' : 'Enter a positive price in sats (e.g. 5000).' };
  }
  const cap = cur === 'usd' ? PAYWALL_MAX_CENTS : PAYWALL_MAX_SATS;
  if (amount > cap) {
    return { ok: false, error: 'Paywall price exceeds the maximum allowed amount.' };
  }
  return { ok: true, config: { enabled: true, amount, currency: cur, teaser: ts } };
}

function paywallChanged(next, prev) {
  const a = normalizePaywall(next);
  const b = normalizePaywall(prev);
  return a.enabled !== b.enabled || a.amount !== b.amount || a.currency !== b.currency || a.teaser !== b.teaser;
}

// 1-click publish workflow: save page body, apply visibility share mode, and
// update comments and Bitcoin paywall when creating a post or when changed.
// On partial failure after savePage succeeds, attaches savedPath and savedRev
// to the thrown error so the caller updates composer state and avoids duplicates.
export async function publishPostWorkflow(apiClient, opts) {
  const title = String(opts.title || '').trim();
  const body = String(opts.body || '').trim();
  if (!title) throw new Error('Add a title before publishing.');
  if (!body) throw new Error('Write something in your post before publishing.');

  let pwConfig = null;
  if (opts.paywall && typeof opts.paywall === 'object') {
    const pv = validatePaywallDraft(opts.paywall);
    if (!pv.ok) throw new Error(pv.error);
    pwConfig = pv.config;
  }

  let basePath = '';
  if (opts.isNew) {
    const rawPath = String(opts.path || '').trim() || defaultPostPath(title);
    const v = validatePostPath(rawPath);
    if (!v.ok) throw new Error(v.error);
    basePath = v.path;
  } else {
    basePath = String(opts.path || '').trim().replace(/^\/+|\/+$/g, '');
    if (!basePath || hasPathTraversal(basePath)) {
      throw new Error('Post address is invalid.');
    }
  }

  const md = composePostMarkdown({
    title,
    subtitle: opts.subtitle,
    body,
    includeHeading: opts.includeHeading !== false,
  });
  const visibility = ['clearweb', 'shared', 'private'].includes(opts.visibility)
    ? opts.visibility
    : 'private';
  const prevVis = ['clearweb', 'shared', 'private'].includes(opts.initialVisibility)
    ? opts.initialVisibility
    : (opts.isNew ? 'private' : visibility);
  const prevPw = normalizePaywall(opts.initialPaywall);
  const pageType = opts.type === 'gmi' ? 'gmi' : 'md';

  // When editing an existing already-published post to newly enable a paywall,
  // arm the paywall BEFORE saving the new paid body so the paid content is
  // never momentarily exposed unprotected if save succeeds or setPaywall fails.
  const preArmPaywall = Boolean(
    !opts.isNew &&
    pwConfig &&
    pwConfig.enabled &&
    !prevPw.enabled &&
    prevVis !== 'private' &&
    apiClient.setPaywall,
  );
  if (preArmPaywall) {
    const preRes = await apiClient.setPaywall({ name: basePath, paywall: pwConfig }).catch((e) => ({
      ok: false,
      error: String(e && e.message ? e.message : e),
    }));
    if (!preRes || !preRes.ok) {
      throw new Error(`Could not enable Bitcoin paywall before saving: ${(preRes && preRes.error) || 'request failed'}`);
    }
  }

  let finalPath = basePath;
  let saveResult = null;
  if (opts.isNew) {
    // Try base slug, -2..-10, then a unique timestamp suffix so non-Latin titles never stall
    const candidates = [basePath];
    for (let i = 2; i <= 10; i++) candidates.push(`${basePath}-${i}`);
    const fallbackSuffix = typeof opts.now === 'number' ? opts.now.toString(36) : Date.now().toString(36);
    candidates.push(`${basePath}-${fallbackSuffix}`);

    for (let idx = 0; idx < candidates.length; idx++) {
      const candidate = candidates[idx];
      const res = await apiClient.savePage({
        name: candidate,
        type: pageType,
        dname: title,
        body: md,
        isNew: true,
      });
      if (res.ok) {
        finalPath = candidate;
        saveResult = res;
        break;
      }
      const isCollision = res.status === 409 && /\bexists\b/i.test(String(res.error || ''));
      if (isCollision && idx < candidates.length - 1) continue;
      throw new Error(res.error || `Could not save post (${res.status})`);
    }
  } else {
    const res = await apiClient.savePage({
      name: finalPath,
      type: pageType,
      dname: title,
      body: md,
      isNew: false,
      baseRev: opts.baseRev,
    });
    if (!res.ok) throw new Error(res.error || `Could not save post (${res.status})`);
    saveResult = res;
  }

  const savedRev = saveResult && typeof saveResult.rev === 'number' ? saveResult.rev : 0;

  // Apply paywall BEFORE setShare so a newly-created or newly-published
  // paywalled post never exposes unpaid content into /pub/vault or /c/.
  let paywallWarning = '';
  let paywallSynced = preArmPaywall;
  const movingToPublic = prevVis === 'private' && visibility !== 'private';
  const shouldSetPaywall = Boolean(
    !preArmPaywall &&
    pwConfig &&
    apiClient.setPaywall &&
    ((opts.isNew && pwConfig.enabled) || (pwConfig.enabled && movingToPublic) || paywallChanged(pwConfig, prevPw)),
  );
  if (shouldSetPaywall) {
    const pwRes = await apiClient.setPaywall({ name: finalPath, paywall: pwConfig }).catch((e) => ({
      ok: false,
      error: String(e && e.message ? e.message : e),
    }));
    if (pwRes && pwRes.ok) {
      paywallSynced = true;
    } else {
      paywallWarning = (pwRes && pwRes.error) || 'Could not update Bitcoin paywall setting.';
    }
  }

  // Fail closed whenever an enabled paywall fails to apply, regardless of
  // visibility, so neither this publish nor a later publish can go live free.
  if (paywallWarning && pwConfig && pwConfig.enabled) {
    const msg = opts.isNew
      ? `Post saved as draft, but Bitcoin paywall failed: ${paywallWarning}`
      : `Post body saved, but Bitcoin paywall failed: ${paywallWarning}`;
    const err = new Error(msg);
    err.saved = true;
    err.savedPath = finalPath;
    err.savedRev = savedRev;
    throw err;
  }

  const shareRes = await apiClient.setShare({ name: finalPath, mode: visibility });
  if (!shareRes.ok) {
    const err = new Error(shareRes.error || `Post saved, but visibility update failed (${shareRes.status})`);
    err.saved = true;
    err.savedPath = finalPath;
    err.savedRev = savedRev;
    throw err;
  }

  let commentsWarning = '';
  const shouldSetComments =
    typeof opts.allowComments === 'boolean' &&
    apiClient.setComments &&
    (opts.isNew || opts.allowComments !== opts.initialComments);
  if (shouldSetComments) {
    const cRes = await apiClient.setComments({ name: finalPath, on: opts.allowComments }).catch((e) => ({
      ok: false,
      error: String(e && e.message ? e.message : e),
    }));
    if (!cRes || !cRes.ok) {
      commentsWarning = (cRes && cRes.error) || 'Could not update comments setting.';
    }
  }

  return {
    ok: true,
    path: finalPath,
    title,
    visibility,
    rev: savedRev,
    markdown: md,
    paywall: paywallWarning ? null : (pwConfig ? normalizePaywall(pwConfig) : null),
    paywallSynced,
    paywallWarning,
    commentsWarning,
    links: buildShareLinks({
      origin: opts.origin || '',
      ship: opts.ship || '',
      path: finalPath,
      mode: visibility,
    }),
  };
}
