// ui-src/pub/core.mjs: pure, DOM-free core logic for the consumer-friendly
// Lattice publishing and discovery front-end (/apps/lattice/pub).
// Imported directly by fast Node unit tests and bundled into ui-app/pub.js.

export const AUDIO_EXTS = new Set(['mp3', 'm4a', 'wav', 'ogg', 'flac', 'opus', 'aac']);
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

// Allow http(s)://, urb://, or safe local /apps/lattice/ paths.
// Reject javascript:, vbscript:, data:, protocol-relative //, and control chars.
export function isSafeUrl(raw) {
  const s = String(raw || '').trim();
  if (!s || /[\u0000-\u001f\u007f]/.test(s)) return false;
  if (s.startsWith('//')) return false;
  if (/^https?:\/\//i.test(s)) return true;
  if (/^urb:\/\/~[a-z][a-z0-9-]*/i.test(s)) return true;
  if (s.startsWith('/apps/lattice/') && !s.includes('..')) return true;
  if (/^[a-zA-Z0-9._-]+(\/[a-zA-Z0-9._-]+)*$/.test(s) && !s.includes('..')) return true;
  return false;
}

export function isExternalHttpUrl(raw) {
  return /^https?:\/\//i.test(String(raw || '').trim());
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
  const ext = urlExt(raw);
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

  // Skip leading blank lines
  let i = 0;
  while (i < lines.length && !lines[i].trim()) i++;

  if (i < lines.length && /^#\s+/.test(lines[i])) {
    title = lines[i].replace(/^#\s+/, '').trim();
    i++;
    while (i < lines.length && !lines[i].trim()) i++;
    if (i < lines.length && /^>\s+/.test(lines[i])) {
      const subCand = lines[i].replace(/^>\s+/, '').trim();
      if (subCand.length > 0 && subCand.length <= 220) {
        subtitle = subCand;
        i++;
        while (i < lines.length && !lines[i].trim()) i++;
      }
    }
    bodyStart = i;
  }

  const contentBody = lines.slice(bodyStart).join('\n').trim();
  const resolvedTitle = title || String(fallbackTitle || '').trim() || humanizePath(path);

  // Detect cover image and media kind from links/embeds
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

  // Plain text excerpt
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
    subtitle,
    bodyWithoutHeader: contentBody,
    excerpt,
    words,
    readMinutes,
    coverImage,
    mediaType,
  };
}

export function composePostMarkdown({ title, subtitle, body }) {
  const parts = [];
  const t = String(title || '').trim();
  const s = String(subtitle || '').trim();
  const b = String(body || '').replace(/\r\n?/g, '\n').trim();
  if (t) parts.push('# ' + t);
  if (s) parts.push('> ' + s.replace(/\n+/g, ' '));
  if (b) parts.push(b);
  return parts.join('\n\n') + '\n';
}

export function formatMediaSnippet(kind, url, caption) {
  const u = String(url || '').trim();
  const label = String(caption || '').trim();
  if (!isSafeUrl(u)) return '';
  if (kind === 'image') return `![${label || 'Image'}](${u})`;
  if (kind === 'audio') return `![${label || 'Audio'}](${u})`;
  if (kind === 'video') return `![${label || 'Video'}](${u})`;
  return `[${label || u}](${u})`;
}

export function renderMediaEmbed(url, label, forceKind) {
  if (!isSafeUrl(url)) return escHtml(label || url);
  const kind = forceKind || mediaKindOfUrl(url);
  const safeUrl = escAttr(url);
  const safeLabel = escHtml(label || '');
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
  return renderLinkHtml(url, label || url);
}

export function renderLinkHtml(url, text) {
  const safeText = escHtml(text || url);
  if (!isSafeUrl(url)) return safeText;
  const safeHref = escAttr(url);
  if (isUrbUrl(url)) {
    return `<a href="#read/${encodeURIComponent(url)}" class="pub-urb-link" data-urb="${safeHref}">${safeText}</a>`;
  }
  if (isExternalHttpUrl(url)) {
    return `<a href="${safeHref}" target="_blank" rel="noopener noreferrer">${safeText}</a>`;
  }
  return `<a href="${safeHref}">${safeText}</a>`;
}

function renderInlineMarkdown(line) {
  const tokens = [];
  const hold = (html) => {
    const idx = tokens.length;
    tokens.push(html);
    return `\u0000T${idx}\u0000`;
  };

  let s = String(line || '');
  // Inline code first so formatting inside backticks is untouched
  s = s.replace(/`([^`\n]+)`/g, (_, code) => hold(`<code>${escHtml(code)}</code>`));

  // Images / embedded audio / video: ![alt](url)
  s = s.replace(/!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g, (_, alt, url) => {
    if (!isSafeUrl(url)) return escHtml(alt);
    const kind = mediaKindOfUrl(url);
    if (kind === 'audio' || kind === 'video') {
      return hold(renderMediaEmbed(url, alt, kind));
    }
    return hold(`<img src="${escAttr(url)}" alt="${escAttr(alt)}" loading="lazy" class="pub-inline-img">`);
  });

  // Links: [label](url)
  s = s.replace(/\[([^\]]+)\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g, (_, label, url) => {
    return hold(renderLinkHtml(url, label));
  });

  // Escape remaining raw HTML before formatting spans
  s = escHtml(s);

  // Bold, italic, strikethrough
  s = s.replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>');
  s = s.replace(/__([^_\n]+)__/g, '<strong>$1</strong>');
  s = s.replace(/\*([^*\n]+)\*/g, '<em>$1</em>');
  s = s.replace(/(^|[\s(])_([^_\n]+)_(?=[\s).,!?:;]|$)/g, '$1<em>$2</em>');
  s = s.replace(/~~([^~\n]+)~~/g, '<del>$1</del>');

  // Restore held tokens
  return s.replace(/\u0000T(\d+)\u0000/g, (_, i) => tokens[Number(i)] || '');
}

export function renderMarkdown(source) {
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
    // Standalone media embed on its own paragraph becomes a full media block
    const soloEmbed = /^!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)$/.exec(raw);
    if (soloEmbed && isSafeUrl(soloEmbed[2])) {
      const k = mediaKindOfUrl(soloEmbed[2]);
      out.push(renderMediaEmbed(soloEmbed[2], soloEmbed[1], k === 'link' ? 'image' : k));
      return;
    }
    const soloMediaLink = /^\[([^\]]+)\]\(([^)\s]+)(?:\s+"[^"]*")?\)$/.exec(raw);
    if (soloMediaLink && isSafeUrl(soloMediaLink[2])) {
      const k = mediaKindOfUrl(soloMediaLink[2]);
      if (k === 'audio' || k === 'video') {
        out.push(renderMediaEmbed(soloMediaLink[2], soloMediaLink[1], k));
        return;
      }
    }
    if (isSafeUrl(raw) && (isExternalHttpUrl(raw) || raw.startsWith('/apps/lattice/'))) {
      const k = mediaKindOfUrl(raw);
      if (k === 'audio' || k === 'video') {
        out.push(renderMediaEmbed(raw, '', k));
        return;
      }
    }
    out.push(`<p>${renderInlineMarkdown(raw)}</p>`);
  };

  const flushQuote = () => {
    if (!quoteBuf.length) return;
    const html = quoteBuf.map((l) => renderInlineMarkdown(l)).join('<br>');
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
      out.push(`<h${lvl}>${renderInlineMarkdown(heading[2].trim())}</h${lvl}>`);
      continue;
    }

    const bq = /^>\s?(.*)$/.exec(line);
    if (bq) {
      flushPara();
      flushList();
      quoteBuf.push(bq[1]);
      continue;
    }

    const ul = /^[-*+]\s+(.*)$/.exec(line);
    if (ul) {
      flushPara();
      flushQuote();
      if (listType !== 'ul') {
        flushList();
        listType = 'ul';
        out.push('<ul>');
      }
      out.push(`<li>${renderInlineMarkdown(ul[1])}</li>`);
      continue;
    }

    const ol = /^\d+\.\s+(.*)$/.exec(line);
    if (ol) {
      flushPara();
      flushQuote();
      if (listType !== 'ol') {
        flushList();
        listType = 'ol';
        out.push('<ol>');
      }
      out.push(`<li>${renderInlineMarkdown(ol[1])}</li>`);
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

export function renderGemtext(source) {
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
          out.push(renderMediaEmbed(url, label, kind));
        } else {
          out.push(`<p class="pub-gmi-link">${renderLinkHtml(url, label)}</p>`);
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

export function renderRichContent(body, mode) {
  const m = String(mode || 'md').toLowerCase();
  if (m === 'gmi') return renderGemtext(body);
  if (m === 'text') return `<pre class="pub-plain">${escHtml(body || '')}</pre>`;
  return renderMarkdown(body);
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
  const cleanOrigin = String(origin || '').replace(/\/+$/, '');
  const vis = normalizeVisibility(mode);
  return {
    webUrl: vis.mode === 'clearweb' ? `${cleanOrigin}/apps/lattice/c/${cleanPath}` : '',
    urbUrl: vis.published && ship ? `urb://${ship}/${cleanPath}` : '',
    readerUrl: `#read/${encodeURIComponent('local:' + cleanPath)}`,
  };
}

export function isUserPostNode(node, showAll = false) {
  if (!node || !node.page) return false;
  if (showAll) return true;
  const p = String(node.path || '');
  if (!p) return false;
  if (p.startsWith('conflicts/') || p.startsWith('clips/') || p.startsWith('journal/')) return false;
  const kind = String(node.kind || '').toLowerCase();
  return kind === 'md' || kind === 'gmi' || kind === 'text' || kind === 'html';
}

export function tokenizeQuery(raw) {
  return String(raw || '')
    .slice(0, 256)
    .toLowerCase()
    .split(/[^a-z0-9~_-]+/)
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
        for (const item of val) best += scoreField(term, item, w);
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
  const terms = tokenizeQuery(query);
  const directTarget = detectDirectTarget(query);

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
      if (!p || !p.page) continue;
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

// 1-click publish workflow: save page body, apply visibility share mode, and
// update comment toggle. Automatically disambiguates slug collisions on new posts.
export async function publishPostWorkflow(apiClient, opts) {
  const title = String(opts.title || '').trim();
  const body = String(opts.body || '').trim();
  if (!title) throw new Error('Add a title before publishing.');
  if (!body) throw new Error('Write something in your post before publishing.');

  const rawPath = String(opts.path || '').trim() || defaultPostPath(title);
  const v = validatePostPath(rawPath);
  if (!v.ok) throw new Error(v.error);

  const md = composePostMarkdown({ title, subtitle: opts.subtitle, body });
  const visibility = ['clearweb', 'shared', 'private'].includes(opts.visibility)
    ? opts.visibility
    : 'clearweb';

  let finalPath = v.path;
  let saveResult = null;
  const pageType = opts.type === 'gmi' ? 'gmi' : 'md';
  if (opts.isNew) {
    // Try base slug, then -2..-10 if a post already exists at that path
    for (let attempt = 1; attempt <= 10; attempt++) {
      const candidate = attempt === 1 ? v.path : `${v.path}-${attempt}`;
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
      if (res.status === 409 && attempt < 10) continue;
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

  const shareRes = await apiClient.setShare({ name: finalPath, mode: visibility });
  if (!shareRes.ok) {
    throw new Error(shareRes.error || `Post saved, but visibility update failed (${shareRes.status})`);
  }

  if (typeof opts.allowComments === 'boolean' && apiClient.setComments) {
    await apiClient.setComments({ name: finalPath, on: opts.allowComments }).catch(() => {});
  }

  return {
    ok: true,
    path: finalPath,
    title,
    visibility,
    rev: saveResult && typeof saveResult.rev === 'number' ? saveResult.rev : 0,
    markdown: md,
    links: buildShareLinks({
      origin: opts.origin || '',
      ship: opts.ship || '',
      path: finalPath,
      mode: visibility,
    }),
  };
}
