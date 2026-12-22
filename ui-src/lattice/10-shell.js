// lattice app, served from ui-app/src/, built by scripts/build-ui.mjs
  const $ = (id) => document.getElementById(id);
  const api = '/apps/lattice';
  // ── flat icons ───────────────────────────────────────────────────────────
  // One-colour glyphs in place of colour emoji: the tree's folders and page
  // kinds (NERDTree with devicons), and the shell's buttons.
  // folder/open/search/comment/key are GitHub's Octicons, the page
  // kinds Seti-UI's, the set NERDTree's devicons draw on; both MIT. Each is
  // [viewBox, path]; Seti's boxes are cropped to match the Octicons' size.
  // The colour is CSS (.ic-md and so on), currentColor where it has none.
  const ICON = {
    folder: ['0 0 16 16', 'M1.75 1A1.75 1.75 0 0 0 0 2.75v10.5C0 14.216.784 15 1.75 15h12.5A1.75 1.75 0 0 0 16 13.25v-8.5A1.75 1.75 0 0 0 14.25 3H7.5a.25.25 0 0 1-.2-.1l-.9-1.2C6.07 1.26 5.55 1 5 1H1.75Z'],
    open: ['0 0 16 16', 'M.513 1.513A1.75 1.75 0 0 1 1.75 1h3.5c.55 0 1.07.26 1.4.7l.9 1.2a.25.25 0 0 0 .2.1H13a1 1 0 0 1 1 1v.5H2.75a.75.75 0 0 0 0 1.5h11.978a1 1 0 0 1 .994 1.117L15 13.25A1.75 1.75 0 0 1 13.25 15H1.75A1.75 1.75 0 0 1 0 13.25V2.75c0-.464.184-.91.513-1.237Z'],
    search: ['0 0 16 16', 'M10.68 11.74a6 6 0 0 1-7.922-8.982 6 6 0 0 1 8.982 7.922l3.04 3.04a.749.749 0 0 1-.326 1.275.749.749 0 0 1-.734-.215ZM11.5 7a4.499 4.499 0 1 0-8.997 0A4.499 4.499 0 0 0 11.5 7Z'],
    comment: ['0 0 16 16', 'M1 2.75C1 1.784 1.784 1 2.75 1h10.5c.966 0 1.75.784 1.75 1.75v7.5A1.75 1.75 0 0 1 13.25 12H9.06l-2.573 2.573A1.458 1.458 0 0 1 4 13.543V12H2.75A1.75 1.75 0 0 1 1 10.25Zm1.75-.25a.25.25 0 0 0-.25.25v7.5c0 .138.112.25.25.25h2a.75.75 0 0 1 .75.75v2.19l2.72-2.72a.749.749 0 0 1 .53-.22h4.5a.25.25 0 0 0 .25-.25v-7.5a.25.25 0 0 0-.25-.25Z'],
    // Stroke icons for the editor shell: 24x24 line art, drawn by ico() with
    // fill none and a currentColor stroke. A third element 'stroke' marks them.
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
    // quick open (26-palette.js): a page with a lens over its corner
    qopen: ['0 0 24 24', 'M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h4M14 3l5 5v3M14 3v5h5M13 16a3 3 0 1 0 6 0a3 3 0 1 0-6 0M18.2 18.2L21 21', 'stroke'],
    save: ['0 0 24 24', 'M5 3h11l5 5v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM8 3v5h7V3M7 21v-7h10v7', 'stroke'],
    pin: ['0 0 24 24', 'M9 3h6l-1 6 3 4H7l3-4zM12 13v8', 'stroke'],
    tabs: ['0 0 24 24', 'M8 8h12v12H8zM4 16V4h12', 'stroke'],
    // split a tab group right or down (28-splits.js): a frame cut in two
    splitr: ['0 0 24 24', 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM12 4v16', 'stroke'],
    splitd: ['0 0 24 24', 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM3 12h18', 'stroke'],
    copy: ['0 0 24 24', 'M9 9h11v11H9zM5 15H4V4h11v1', 'stroke'],
    mark: ['0 0 24 24', 'M6 3h12v18l-6-4-6 4z', 'stroke'],
    know: ['0 0 24 24', 'M2 5h6a4 4 0 0 1 4 4v11a3 3 0 0 0-3-3H2zM22 5h-6a4 4 0 0 0-4 4v11a3 3 0 0 1 3-3h7z', 'stroke'],
    skill: ['0 0 24 24', 'M13 3L5 13h6l-1 8 8-10h-6z', 'stroke'],
    doc: ['0 0 24 24', 'M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5', 'stroke'],
    // a link to a page on another ship: a box with an arrow out of it
    link: ['0 0 24 24', 'M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5', 'stroke'],
    // document type icons: crisp 24x24 line art, distinct per format
    fodt: ['0 0 24 24', 'M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5M8 11h8M8 14.5h8M8 18h5', 'stroke'],
    fods: ['0 0 24 24', 'M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM3 9h18M3 15h18M9 9v12', 'stroke'],
    md: ['0 0 24 24', 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM7 15V9l3 3 3-3v6M17 9v6m-2-2l2 2 2-2', 'stroke'],
    txt: ['0 0 24 24', 'M6 4h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM8 9h8M8 13h8M8 17h5', 'stroke'],
    geojson: ['0 0 24 24', 'M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2zM9 4v14M15 6v14', 'stroke'],
    gmi: ['0 0 24 24', 'M12 3l2.5 6.5L21 12l-6.5 2.5L12 21l-2.5-6.5L3 12l6.5-2.5z', 'stroke'],
    hoon: ['0 0 24 24', 'M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16', 'stroke'],
    tex: ['4 4 24 24', 'M7.9 17.5H6.5v1.3h4.4v-1.3H9.6V11h.4c1.2 0 1.4.1 1.6 1h1.2l-.2-2.3H4.8l-.3 3.6h1.2v-.5c.2-1.7.3-1.8 1.8-1.8h.4v6.5zM15.8 21.1h-1.7v-2.8h.6c.7 0 .7 0 .7.9v.5h1.2v-4.1h-1.2v.5c0 .9 0 .9-.7.9h-.6v-2.4h1.6c1.5 0 1.6.4 1.7 1.8h1.2l-.3-3.2h-7v1.3h1v6.4h-1v1.3h7.1l.4-2.6h-1.3c0 1.1-.4 1.5-1.7 1.5zM21.7 17.6h-.5l1.5-2.2 1.5 2.2h-.3v1.1h3.6v-1.2H27c-.6 0-.6 0-.7-.2l-2.4-3.5 1.6-2.3c.2-.2.4-.6 1.1-.6h.5V9.6H24v1.2h.5l-.1.1-1.2 1.7-1.3-1.6h.3V9.6h-3.6V11h.5c.6 0 .6 0 .7.2l2.1 3.1-1.8 2.7-.3.3c-.2.2-.5.3-.8.3h-.5v1.2h3.2v-1.2z'],
    // an OpenSCAD model: a cube
    scad: ['0 0 24 24', 'M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5', 'stroke'],
    html: ['4 4 24 24', 'M8 15l6-5.6V12l-4.5 4 4.5 4v2.6L8 17v-2zm16 2.1l-6 5.6V20l4.6-4-4.6-4V9.3l6 5.6v2.2z'],
    css: ['4 4 24 24', 'M10.3 23.3l.8-4H8.6v-2.1h3l.5-2.5H9.5v-2.1h3.1l.8-3.9h2.8l-.8 3.9h2.8l.8-3.9h2.8l-.8 3.9h2.5v2.1h-2.9l-.6 2.5h2.6v2.1h-3l-.8 4H16l.8-4H14l-.8 4h-2.9zm6.9-6.1l.5-2.5h-2.8l-.5 2.5h2.8z'],
    js: ['4 4 24 24', 'M11.4 10h2.7v7.6c0 3.4-1.6 4.6-4.3 4.6-.6 0-1.5-.1-2-.3l.3-2.2c.4.2.9.3 1.4.3 1.1 0 1.9-.5 1.9-2.4V10zm5.1 9.2c.7.4 1.9.8 3 .8 1.3 0 1.9-.5 1.9-1.3s-.6-1.2-2-1.7c-2-.7-3.3-1.8-3.3-3.6 0-2.1 1.7-3.6 4.6-3.6 1.4 0 2.4.3 3.1.6l-.6 2.2c-.5-.2-1.3-.6-2.5-.6s-1.8.5-1.8 1.2c0 .8.7 1.1 2.2 1.7 2.1.8 3.1 1.9 3.1 3.6 0 2-1.6 3.7-4.9 3.7-1.4 0-2.7-.4-3.4-.7l.6-2.3z'],
    file: ['250 150 700 700', 'M394.1 537.8h411.7v54.7H394.1v-54.7zm0-130.3H624v54.7H394.1v-54.7zm0-130.3h411.7v54.7H394.1v-54.7zm0 390.9H700v54.7H394.1v-54.7z'],
  };
  // ── document types ───────────────────────────────────────────────────────
  // Canonical list of document kinds for the + New popover, the Kind menu,
  // and untitled document labels. Order: everyday documents first, then
  // visual/structured formats, then web and code.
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
  // ── background requests yield to the user ────────────────────────────────
  // The pier runs one event at a time, so every request this client sends is
  // one the user's next click queues behind — measured: a page open landed at
  // 6.2s because three background fetches were in line ahead of it. There is
  // no cancelling a request already on the wire, so priority here means one
  // thing: do not SEND background traffic near user activity. bgFetch holds
  // its request until BG_IDLE_MS have passed since the last pointer/key
  // event; while you are actively browsing, background traffic is silent.
  //
  // For badges and syncs only. Anything the user asked for — opens, saves,
  // panel loads — uses fetch directly and must never come through here.
  //  seeded with NOW: page load counts as activity, so boot's background
  //  lane waits out the window in which a user's FIRST click arrives — the
  //  one click pointerdown cannot have preceded. Measured before this: the
  //  first open queued behind three boot fetches and took 5.2s.
  let lastAction = Date.now();
  const bgBusy = () => { lastAction = Date.now(); };
  //  an edit that came without a key (a paste from a menu, dictation), and
  //  a click that came without a pointer (a menu, assistive tech)
  for (const t of ['pointerdown', 'keydown', 'input', 'click']) addEventListener(t, bgBusy, true);
  //  A frame tab's events never reach this window, so its frame passes them
  //  on, and its loads count too (frameDress, 24-tools.js). Browsing in a
  //  frame read as idle: the lane sent its panel reads mid-browse, and the
  //  forum's first load queued behind 2 s of them.
  const BG_IDLE_MS = 4000;
  //  and none while a save is on the wire or about to be: an unsaved
  //  buffer is a save due within autosave's debounce, and the ship serves
  //  one request at a time, so a background read sent first delays it.
  //  At most BG_HOLD_MS, so a buffer that cannot save does not stall the
  //  lane for good.
  const BG_HOLD_MS = 15000;
  const saveDue = () => saving || (dirty && autosaveOn());
  //  ONE background request at a time, idle re-checked before EACH send.
  //  Releasing them together is an ambush: the gate opens after 4 idle
  //  seconds, three requests hit the pier's FIFO queue at once (~2s each),
  //  and the user's next click waits behind all of them — measured, that
  //  was 6s to open a page. Sequenced, the worst a click can land behind
  //  is the single background request already on the wire.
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
    //  errors stay with the caller; the chain itself must survive them
    bgChain = p.catch(() => {});
    return p;
  };
  // the reader's LRU pages cache (sw-js serves it with NO revalidation, and
  // its beacon script converges stale paints QUIETLY — the next view is
  // fresh, not this one). Fine for edits from elsewhere; a lie for our own:
  // save here, Back into the reader, and the pre-save copy would paint with
  // nothing visibly correcting it. So every successful write busts the
  // cached views it could have changed — any entry naming the page, plus
  // home, whose listings change under every write.
  const bustPages = (name) => {
    // every write that lands, a replayed offline one and a move included,
    // also drops the scad pane's copy of the page as an include
    try { if (scadG) scadG.forget(String(name || '').replace(/^\/+/, '')); } catch {}
    if (!('caches' in window)) return;
    // ball paths arrive with a leading slash (spud); the needle below adds
    // its own, and '//' matches no URL — normalize or the bust is a no-op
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
  // mirror of the server's +valid-name (@ta segments; no '.'/'..'): reject
  // BEFORE saving or queueing. The server answers 400 — cryptic online, and
  // fatal offline: the drain treats 400 as unsyncable and discards the
  // queued document it earlier reported "saved offline".
  const validName = (n) => String(n || '').split('/').every(
    (s) => s.length && s !== '.' && s !== '..' && /^[a-z0-9._~-]+$/.test(s));
  // realName: what a typed name becomes. A valid path is used as it is and
  // gets NO display name (a name is never stored twice). Anything else —
  // capitals, spaces, punctuation — is slugged per segment the way the
  // uploader slugs file names, and each segment that changed keeps its
  // typed text as the display name of the page or folder at that depth:
  // `dname` is the leaf's, `dnames` is every segment's, '/'-joined with ''
  // where the segment was fine as typed (so "notes/My Page" -> "/My Page").
  // null when even the slug is empty: there is nothing to name it by.
  const slugSeg = (s) => s.toLowerCase().replace(/[^a-z0-9._~-]+/g, '-').replace(/^[-.]+|[-.]+$/g, '');
  // strip outer whitespace/slashes and collapse empty segments from stray slashes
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
  // the query-string form of a realName() result (nothing for a valid name)
  const dnameQ = (rn) => (!rn ? '' :
    (rn.dname ? '&dname=' + encodeURIComponent(rn.dname) : '') +
    (rn.dnames ? '&dnames=' + encodeURIComponent(rn.dnames) : ''));
  // resolve a wikilink or URL page name to its realName() split, or null when
  // it is not a page path (empty, leading/trailing slash, URL scheme, or empty
  // segment).
  const wikiTarget = (raw) => {
    const t = String(raw || '').trim();
    if (!t || t.startsWith('/') || t.endsWith('/') || t.includes('://')) return null;
    if (validName(t)) return { name: t, dname: '', dnames: '' };
    if (t.split('/').some((s) => !s.trim())) return null;
    return realName(t);
  };
  // failure statuses name the actual cause. Every send-err answer carries
  // {"error": msg}, and dropping it for a bare status code wasted a cause
  // the pier already paid a round trip to deliver. Same parse the grub save
  // path uses. The body has ONE read, so a caller hands the response here
  // and reads nothing else from it.
  const errText = async (r) => {
    let msg = r ? ' ' + r.status : '';
    if (r) { try { const j = await r.json(); if (j && j.error) msg = ': ' + j.error; } catch {} }
    return msg;
  };
  // the eyre session is gone: an owner route answered 401, or 403 with the
  // gate's bare "forbidden" (every other refusal says why). What this browser
  // keeps of the owner's content goes, so whoever uses it next sees none of
  // it: the tree snapshot (every page body), the last page, the pages cache
  // and its index. The offline queue stays. It holds edits not sent yet,
  // and dropping it would lose them.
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
  // bulk writes (vault restore, drag-drop upload, know-import) name their
  // targets only in the POST body — no per-name bust is possible from the
  // URL, and a restore legitimately invalidates everything. Drop the whole
  // pages cache; it rebuilds one view at a time.
  const bustAll = () => {
    if (!('caches' in window)) return;
    // spare the /__pv marker: it is the SW's record of which page-format
    // version this cache holds, and deleting it with the cache made the
    // next activate read a mismatch and wipe every freshly cached page
    // again. Read it out, drop the cache, put it back.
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
  // blank preview: about:blank defaults to light color-scheme, which
  // mismatches the app's declared scheme and makes the iframe an opaque
  // white canvas in dark theme. Declare the scheme so it stays transparent
  // and the pane's theme background shows through.
  // the preview frame is its own document, out of the theme's reach, so it
  // gets a copy of what theme.js set inline on <html>: the colours, the
  // forced color-scheme, Talon's font. Empty when none is set, so the frame
  // follows the OS as it always did. (An installed font is a face of THIS
  // document, so the frame gets its name and falls back unless the system
  // has it too.)
  // the theme into a preview document, and its link and selection colours
  // only where it names them: unset, the page keeps the engine's own
  const themeRoot = () => {
    const s = document.documentElement.style;
    if (!s.colorScheme && !s.getPropertyValue('--font')) return '';
    return 'html:root{' + s.cssText + '}'
      + (s.getPropertyValue('--link') ? 'a{color:var(--link)}' : '')
      + (s.getPropertyValue('--selection') ? '::selection{background:var(--selection)}' : '');
  };
  // Every write to the preview frame goes through prevDoc / prevUrl.
  //
  // WebKit (2.50, the desktop app's engine) drops a srcdoc written while
  // the frame's last navigation is still in flight. Measured in a bare
  // MiniBrowser: write A, then B a few ms later (0 to ~30 ms, timing
  // dependent), and one load fires with A on screen while the attribute
  // holds B, about one time in seven. The editor does exactly that when a
  // tab in Read comes to the front: showPreview paints the text still in
  // the editor, and the tab's own text lands a moment later. So on WebKit
  // a write made while one is in flight marks the frame, and its next
  // load writes the current attribute again (the same value navigates
  // again, also measured). Chromium honours the second write, so it skips
  // all of this and keeps its one load per document.
  const prevWK = /AppleWebKit/.test(navigator.userAgent) && !/Chrome|Chromium/.test(navigator.userAgent);
  // a navigation of frame `f` has started: a write, or the frame entering
  // the page again with a document. A detached frame loads nothing, and
  // one that has left the page (a replaced preview, a closed group) is
  // not written again. Any preview frame, the live one or a group's
  // parked one (28-splits.js), goes through here.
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
  //  the ship's render of an md page on show (applyPage), which ghostPaint
  //  marks again once the tree lands, and what of it the frame shows
  //  (prevShown: that render as marked, or the local paint's body). Any
  //  other write to the frame ends both.
  let shipDoc = null, prevShown = null;
  const prevDoc = (html) => { shipDoc = null; prevShown = null; navDoc(prev, html); };
  const prevUrl = (url) => { shipDoc = null; prevShown = null; navUrl(prev, url); };
  const prevBlank = () => {
    prev.removeAttribute('src');
    prev.style.minHeight = '';
    // the srcdoc paints its OWN theme background rather than relying on the
    // engine to composite a mismatched-scheme iframe as transparent. That
    // reliance is exactly the kind of behavior that differs between the
    // Chromium the tests run and the webkitgtk the desktop runs
    prevDoc('<style>:root{color-scheme:light dark}' +
      'body{margin:0;background:var(--bg,#fafafa)}' +
      '@media(prefers-color-scheme:dark){body{background:var(--bg,#1a1a1a)}}' + themeRoot() + '</style>');
  };
  // grant paths are shown in the share/ACL surfaces, and every one carries
  // the same app base, pure noise on screen: /apps/lattice.lattice_app, or
  // a desk install's longer path ending in it. Strip it, then keep the
  // SHORTEST tail that stays unique among the paths shown alongside (`all`),
  // growing only where disambiguation demands. Callers put the full path in
  // `title`, so hover always has the truth.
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
      // Out of segments and STILL ambiguous. strip() drops an optional "page/",
      // so /…/page/foo and /…/foo both reduce to "foo" with nothing left to
      // extend, and two different grants rendered identically in the ACL pane.
      // Fall back to keeping that prefix, which is what actually distinguishes
      // them. Showing a longer path beats showing the wrong one.
      if (clashes()) return x.replace(/^.*?\/lattice\.lattice_app\//, '');
      return (n < segs.length ? '\u2026/' : '') + tail();
    };
    // Growing the tail compares TAILS, which is not the same as comparing
    // LABELS. /…/page/b keeps its "page/" by the rule above and /…/page/page/b
    // grows into those same two segments, so the pair collided anyway: found
    // by property, not by eye, in scripts/ui-props.mjs. Once even the labels
    // agree, nothing shorter than the whole path tells the grants apart.
    // Every label ends in its own last segment, so only same-leaf grants can
    // collide: that filter keeps this off the O(n²) path on a long ACL.
    const me = label(p);
    const leaf = (x) => x.slice(x.lastIndexOf('/') + 1);
    const near = all.filter((q) => q !== p && leaf(q) === leaf(p));
    if (near.some((q) => label(q) === me)) return p;
    return me;
  };
  // fitName: a page name too wide for its box loses folders from the
  // front, "…/spotlights/transcript", and never its last segment, which is
  // what tells pages apart (a phone cut them all to "projects/urb…"). A
  // grub's "~ship: " stays too. The box keeps the whole name in
  // data-full, and a ResizeObserver fits it again whenever its size
  // changes, so a drawer or sheet that opens, or a rotated phone, is
  // fitted. The fitting runs in a frame of its own, never in the
  // observer's callback, so changing the text cannot loop the observer.
  // A last segment wider than the box on its own falls back to the CSS
  // ellipsis.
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
    // every write first, then one layout for all the reads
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
  // stWork: a status that keeps spinning until the next plain st()
  const stWork = (msg) => { st(msg); spinner.classList.add('on'); };
  // ── busy: the one loading indicator ──────────────────────────────────────
  // A thin moving line along the top of the region that is waiting on the
  // ship (.lbusy in index.html): #center by default (an open phone drawer
  // over it instead), a pane for a panel's load. busy() starts a wait and
  // answers its end, which is safe to call more than once. The line shows
  // only once a wait has run BUSY_MS, so an answer from a cache or a quick
  // pier never flashes it. A `key` names a
  // kind of wait that a newer one supersedes ('open': a later open, or a
  // tab switch, ends the one before it), and busyEnd(key) ends it outright.
  // Every wait ends by BUSY_MAX at the latest, so a path that forgot its
  // end cannot leave the line running. The frame tabs keep their own line
  // (frameLoading, 24-tools.js), and the reader pages theirs (app.hoon's
  // +busy-script); all three look the same.
  const BUSY_MS = 180;
  const BUSY_MAX = 60000;
  const busyKeys = new Map();          // key -> the end of its wait
  const busyOn = new Map();            // region -> waits running in it
  // on a phone an open drawer covers the center, so the line goes on it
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
      // only the last wait in the region takes the line away
      if (!left) el.classList.remove('lbusy');
    };
    const cap = setTimeout(end, BUSY_MAX);
    if (key) busyKeys.set(key, end);
    return end;
  }
  const busyEnd = (key) => { const end = busyKeys.get(key); if (end) end(); };
  // a fetch the user is waiting on, with the line while it flies
  const busyFetch = (url, opts, key, region) => {
    const end = busy(key, region);
    return fetch(url, opts).finally(end);
  };
  // desktop shell: wry denies target=_blank new windows (the clearweb share
  // link would be a dead click). Same-origin and urb:// links stay in the
  // app. Only truly external http(s) leaves for the system browser.
  if (window.__TAURI__)
    document.addEventListener('click', (e) => {
      const a = e.target.closest && e.target.closest('a[target="_blank"]');
      if (!a || !a.href) return;
      e.preventDefault();
      const ext = /^https?:/.test(a.href) && new URL(a.href).origin !== location.origin;
      if (ext) window.__TAURI__.core.invoke('open_external_url', { url: a.href });
      else location.href = a.href;
    });
