::  /lib/lattice-urls, the urb:// address codec (docs/urls.md).
::
::  Pure and import-free, so clay's ford can build it and the round-trip laws
::  in /tests/lib/lattice-urls stay enforceable:
::    de-urb(en-urb(node)) == node          (round-trips to the same referent)
::    en-urb(de-urb(url))  == canon(url)    (idempotent text normalization)
::
::  The nexus (nex/lattice/app.hoon) imports this wholesale (/< *), so the
::  arms stay bare at every call site.
::
|%
::  +app-base: WHERE LATTICE LIVES ON SOMEBODY ELSE'S SHIP.
::
::    It used to be our own path too, fixed by root.hoon, and both jobs were
::    the same string because every ship installed lattice in one place. A
::    desk install retires that: a sandboxed app cannot read its own absolute
::    path (+walk-here stops at the boundary, which is the sandbox working),
::    and the desk NAME is chosen by whoever installs it.
::
::    LOCAL addressing is therefore relative now - roads are [%| steps lane],
::    counted from the fiber that builds them. This constant survives for the
::    handful of REMOTE roads that name a peer's tree: their /pub index, their
::    published gemtext, their knowledge vault. Those are wrong for a peer who
::    named their desk differently, and the fix is the alias book - link.json
::    claims @lattice, the shell folds it into /sys/link, and a reader
::    resolves the name against THEIR registry instead of assuming ours.
::
::    Remote roads built from a path the CALLER supplied - a /t/ tree address
::    out of a urb:// url - are already location-independent and untouched.
::
++  app-base  `path`/apps/'lattice.lattice_app'
::  +lane-dirs: the directory lanes in a /sys/link/<app>/dest.lanes noun, in
::  claim order. dist's shell stores a (set lane); grubbery develop stores a
::  (list lane), earliest claimant first (gwbtc 9195838). Read either, the
::  list first. A file lane is skipped, and anything else reads as none.
::  The mold mirrors tarball's lane, (each rail fold), with the file side
::  left open, since only directories are wanted and this lib stays
::  import-free.
++  lane-dirs
  |=  nn=*
  ^-  (list path)
  =/  ls=(unit (list (each * path)))
    =/  l  (mole |.(;;((list (each * path)) nn)))
    ?^  l  l
    (bind (mole |.(;;((set (each * path)) nn))) |=(s=(set (each * path)) ~(tap in s)))
  ?~  ls  ~
  (murn u.ls |=(l=(each * path) ?:(?=(%| -.l) `p.l ~)))
::  +desk-base: where lattice lives once installed as a stock desk, which is
::  every install from the ~ricsul-bilwyt release on. +app-base is the
::  ball-compiled instance that preceded it. A peer is at one or the other,
::  and +peer-bases lists them most-likely first for whoever has to ask.
::  +desk-base-old is the shell's spelling before it moved to /apps/shell,
::  still where a peer on an older kernel keeps the desk.
::
++  desk-base
  `path`/apps/shell/desks/'lattice.desk'/desk/data/'lattice.lattice_app'
++  desk-base-old
  `path`/apps/'shell.shell'/desks/'lattice.desk'/desk/data/'lattice.lattice_app'
++  peer-bases  ^-((list path) ~[desk-base desk-base-old app-base])
::  +known-base: where the peers record (peers.json, a ship to its base)
::  last found a peer, else desk-base. The one writer's sends use it, so a
::  peer that never answers costs no wait there.
++  known-base
  |=  [known=(map @t json) shp=@p]
  ^-  path
  =/  hit=(unit json)  (~(get by known) (scot %p shp))
  =/  pb=(unit path)  ?.(?=([~ %s *] hit) ~ (rush p.u.hit stap))
  (fall pb desk-base)
::  +moved-path: `p` as it reads under `to`, for a path under one of the
::  layouts a peer may run lattice at (+peer-bases). A share records the
::  host's path as it was that day, and the host's lattice moves when its
::  kernel moves the shell. ~ when `p` is under no layout, or is under
::  `to` already.
++  moved-path
  |=  [to=path p=path]
  ^-  (unit path)
  =/  bs=(list path)  peer-bases
  |-
  ?~  bs  ~
  =/  r=(unit path)  (strip-prefix i.bs p)
  ?~  r  $(bs t.bs)
  =/  np=path  (weld to u.r)
  ?:(=(np p) ~ `np)
::  +shell-moved: `p` under the shell's current spelling, for a path
::  under +desk-base-old: the kernel's rename of /apps/shell.shell to
::  /apps/shell, which moves the same data and leaves no copy behind.
::  ~ for any other path.
++  shell-moved
  |=  p=path
  ^-  (unit path)
  =/  r=(unit path)  (strip-prefix desk-base-old p)
  ?~(r ~ `(weld desk-base u.r))
::  +save-moved: whether a /remote-save write that failed with `code` is
::  tried once more where the peer's lattice lives now (+moved-path), at a
::  path under one of +peer-bases. Two cases qualify. A write that reached
::  no one: a 504 with nothing sent (`sent` |), and only when the host
::  refused the read before the deadline (`took` under `wait`), since a
::  read that ran the whole deadline found the peer offline and asking
::  where its lattice lives would only wait out a timeout per layout. Or
::  the host had no file there (404, nothing written): a kernel that moved
::  the shell answers so at the old path. Any other answer from the host is
::  final, and a write sent but not acked may still land where it went.
++  save-moved
  |=  [code=@ud sent=? took=@dr wait=@dr p=path]
  ^-  ?
  ?&  |(&(=(504 code) !sent (lth took wait)) =(404 code))
      (lien peer-bases |=(b=path ?=(^ (strip-prefix b p))))
  ==
::  +sub-keep-dir: the directory of a peer's published page that a /sub
::  keeps, its file being %gmi there. The peer runs lattice at base, and
::  rel is the page's spur (+page-rel).
++  sub-keep-dir
  |=  [base=path rel=path]
  ^-  path
  (weld (weld base /pub/vault) rel)
::  +sub-drop-dirs: every directory a /sub of rel may have kept, one per
::  +peer-bases. /unsub drops the keep at each, since the sub fiber found
::  its base by asking the peer and no record of the answer is left.
::  Dropping where nothing was kept costs one poke and changes nothing.
++  sub-drop-dirs
  |=  rel=path
  ^-  (list path)
  (turn peer-bases |=(b=path (sub-keep-dir b rel)))
::  +parse-urb-url: "urb://~ship/rel" -> [ship rel-path]. ~ on a malformed url
::  (+stab is mule-guarded against bad knots).
::
::  Legacy, and the split from +de-urb is deliberate. This one does NO mount
::  resolution: /p/, /n/, /k/ and /t/ come back as ordinary path segments. The
::  HTTP routes that take a url= param (fetch, sub, unsub) want the spur
::  exactly as authored, so they call this.
::  New callers want +de-urb.
::
++  parse-urb-url
  |=  raw=@t
  ^-  (unit [=ship =path])
  =/  s=tape  (trip raw)
  ?.  =("urb://" (scag 6 s))  ~
  =/  rest=tape  (slag 6 s)
  =/  slash=(unit @ud)  (find "/" rest)
  ?~  slash
    ?~  shp=(slaw %p (crip rest))  ~
    `[u.shp ~]
  ?~  shp=(slaw %p (crip (scag u.slash rest)))  ~
  =/  pax=(each path tang)  (mule |.((stab (crip (slag u.slash rest)))))
  ?:(?=(%| -.pax) ~ `[u.shp p.pax])
::  ── urb:// address grammar v2 (docs/urls.md) ────────────────────────────────
::  The first path component selects a fixed, code-versioned MOUNT (p/n/k/t).
::  A multi-char first component is the frozen legacy pub form. Resolution is
::  a PURE function of the url text. No lookups, no viewer context, no
::  existence probes, so the same urb:// names the same referent from any
::  ship, any year (referential transparency). Aliasing exists (/t/<abs> can
::  name what /p/<name> names) but the canonicalizer +en-urb is pure too, and
::  every index keys on it.
::
++  page-prefix  ^-(path (weld app-base /page))
++  pub-prefix   ^-(path (weld app-base /pub/vault))
++  know-prefix  ^-(path (weld app-base /know/vault))
::  +referent: what a urb:// url resolves to. %pub reads gemtext (rel under the
::  pub vault); %tree names a grubbery node served by the explorer (absolute);
::  %forum names a public forum board (or one post) on that ship.
::
++  referent
  $%  [%pub =ship rel=path]
      [%tree =ship pax=path]
      [%forum =ship board=@ta post=(unit @ud)]
  ==
::  +strip-prefix: p with `base` removed, or ~ if p is not under base.
::
++  strip-prefix
  |=  [base=path p=path]
  ^-  (unit path)
  ?.  &((gte (lent p) (lent base)) =(base (scag (lent base) p)))  ~
  `(slag (lent base) p)
::  +fold-base / +unfold-base: the codec speaks ONE layout, +app-base, so a
::  urb:// url reads the same whichever tier the ship runs. The app maps at
::  its edges, with `base` the place lattice really lives on that ship (our
::  +self-base, or +desk-base for a peer): a physical path under `base`
::  folds to the codec's layout before +en-urb, and a path out of +de-urb
::  unfolds to `base` before anything peeks it. A path outside the base
::  passes through untouched, either way.
::
++  fold-base
  |=  [base=path pax=path]
  ^-  path
  =/  r=(unit path)  (strip-prefix base pax)
  ?~(r pax (weld app-base u.r))
++  unfold-base
  |=  [base=path pax=path]
  ^-  path
  =/  r=(unit path)  (strip-prefix app-base pax)
  ?~(r pax (weld base u.r))
::  +de-urb: parse a urb:// url into its referent (~ if malformed). Pure.
::
++  de-urb
  |=  raw=@t
  ^-  (unit referent)
  =/  s=tape  (trip raw)
  ?.  =("urb://" (scag 6 s))  ~
  =/  rest=tape  (slag 6 s)
  =/  cut=(unit @ud)  (find "/" rest)
  =/  shp=(unit @p)  (slaw %p (crip ?~(cut rest (scag u.cut rest))))
  ?~  shp  ~
  ?~  cut  `[%pub u.shp /index]
  =/  ta=tape  (slag +(u.cut) rest)
  ::  a folder's trailing slash names the folder: urb://~ship/site/ is
  ::  urb://~ship/site
  =.  ta  ?.(&(?=(^ ta) =('/' (rear ta))) ta (snip `tape`ta))
  ?:  =("" ta)  `[%pub u.shp /index]
  =/  parsed=(each path tang)  (mule |.((stab (crip (weld "/" ta)))))
  ?:  ?=(%| -.parsed)  ~
  =/  segs=path  p.parsed
  ?~  segs  `[%pub u.shp /index]
  ::  forum/<board>[/<post>] -> a public forum board (or one post). Matched
  ::  BEFORE the legacy fallback; any other shape under forum/ stays legacy pub.
  ?:  &(=(%forum i.segs) ?=(^ t.segs))
    ?~  t.t.segs  `[%forum u.shp i.t.segs ~]
    =/  pn=(unit @ud)  (ud-any i.t.t.segs)
    ?.  &(?=(^ pn) ?=(~ t.t.t.segs))  `[%pub u.shp segs]
    `[%forum u.shp i.t.segs pn]
  ?.  =(1 (met 3 i.segs))
    ::  multi-char first component -> frozen legacy pub form.
    `[%pub u.shp segs]
  ::  single-char first component -> a mount letter (else invalid: hard ~).
  ?+  i.segs  ~
    %p  `[%tree u.shp (weld page-prefix t.segs)]
    %n  `[%pub u.shp t.segs]
    %k  `[%tree u.shp (weld know-prefix t.segs)]
    %t  `[%tree u.shp t.segs]
  ==
::  +en-urb: the canonical urb:// url for a tree node (ship + ABSOLUTE path).
::  Inverse of +de-urb on referents: pages -> /p/, know -> /k/, published pages
::  -> the bare form (unless a single-char top segment forces /n/), anything
::  else -> the /t/ raw escape hatch. The ship root (~) is the raw-tree root.
::
++  en-urb
  |=  [shp=@p pax=path]
  ^-  @t
  =/  pre=tape  (weld "urb://" (scow %p shp))
  =/  seg  |=(rel=path ^-(tape ?~(rel "" (spud rel))))
  =/  mp=(unit path)  (strip-prefix page-prefix pax)
  ?^  mp  (crip :(weld pre "/p" (seg u.mp)))
  =/  mk=(unit path)  (strip-prefix know-prefix pax)
  ?^  mk  (crip :(weld pre "/k" (seg u.mk)))
  =/  mn=(unit path)  (strip-prefix pub-prefix pax)
  ?^  mn
    =/  rel=path  u.mn
    ?:  ?|(=(/index rel) ?=(~ rel))  (crip pre)
    ::  a single-char or `forum` top segment takes the explicit /n/ form: the bare
    ::  urb://<ship>/forum/<board> names a board, never a page.
    ?:  |(=(1 (met 3 i.rel)) =(%forum i.rel))  (crip :(weld pre "/n" (seg rel)))
    (crip :(weld pre (seg rel)))
  (crip :(weld pre "/t" (seg pax)))
::  +ud-any: a number as a link or a form carries it, plain (1000) or
::    with hoon's dots (1.000). +slaw %ud takes only the dotted form, so
::    a thread or comment numbered 1000 or more, which every link this
::    ship prints writes plain, could not be opened or acted on.
::
++  ud-any
  |=  t=@t
  ^-  (unit @ud)
  =/  plain=(unit @ud)  (rush t dim:ag)
  ?^  plain  plain
  (slaw %ud t)
::  +subresource: is this request a load a page makes on its own (an
::  image, a frame, a script's fetch), going by Sec-Fetch-Dest?
::
::    A GET that changes state is meant for a navigation: the owner's
::    bookmarklet, a share from the phone, a typed address. All of those
::    say "document". An <img> in a page the owner only reads says
::    "image", and it carries the session when the page is on this
::    host. A client that sends no such header (curl, an old browser) is
::    not refused, as with +cross-site.
::
++  subresource
  |=  dest=(unit @t)
  ^-  ?
  ?~  dest  |
  !=("document" (cass (trip u.dest)))
::  +cross-site: did another site send this request?
::
::    The owner's eyre cookie carries no SameSite, so a page on another site
::    can make the owner's browser send it on a top-level POST (security
::    audit run-1). Fetch Metadata answers directly whenever the browser
::    sends it: every https origin and loopback. Only same-origin and none
::    (the user's own navigation, or an extension the owner granted the
::    host) are ours. A browser on plain http to any other host sends no
::    Fetch Metadata, so then an Origin naming another host:port than the
::    one the request was sent to is another site, and so is Origin null.
::    No Origin and no Fetch Metadata is not a browser's cross-site write:
::    the CLI, Talon and the desktop bridge's relays look like that.
::
++  cross-site
  |=  [site=(unit @t) origin=(unit @t) host=(unit @t)]
  ^-  ?
  ?^  site
    =/  s=tape  (cass (trip u.site))
    !|(=("same-origin" s) =("none" s))
  ?~  origin  |
  ?~  host  &
  =/  o=tape  (cass (trip u.origin))
  =/  a=tape
    ?:  =("https://" (scag 8 o))  (slag 8 o)
    ?:  =("http://" (scag 7 o))  (slag 7 o)
    o
  !=(a (cass (trip u.host)))
::  +valid-utf8: is `t` well-formed UTF-8 (RFC 3629)?
::
::    Rejects invalid byte sequences (lone continuations, overlong encodings,
::    UTF-16 surrogates, code points past U+10FFFF, truncated sequences) so
::    binary payloads cannot break UTF-8 JSON responses such as /page-dump.
::
++  valid-utf8
  |=  t=@t
  ^-  ?
  =/  n=@ud  (met 3 t)
  =/  i=@ud  0
  |-  ^-  ?
  ?:  (gte i n)  &
  =/  b0=@ud  (cut 3 [i 1] t)
  ?:  (lth b0 0x80)
    $(i +(i))
  ?:  &((gte b0 0xc2) (lte b0 0xdf))
    ?:  (gte +(i) n)  |
    =/  b1=@ud  (cut 3 [+(i) 1] t)
    ?.  &((gte b1 0x80) (lte b1 0xbf))  |
    $(i (add i 2))
  ?:  &((gte b0 0xe0) (lte b0 0xef))
    ?:  (gte (add i 2) n)  |
    =/  b1=@ud  (cut 3 [+(i) 1] t)
    =/  b2=@ud  (cut 3 [(add i 2) 1] t)
    ?.  &((gte b2 0x80) (lte b2 0xbf))  |
    ?:  =(b0 0xe0)
      ?.  &((gte b1 0xa0) (lte b1 0xbf))  |
      $(i (add i 3))
    ?:  =(b0 0xed)
      ?.  &((gte b1 0x80) (lte b1 0x9f))  |
      $(i (add i 3))
    ?.  &((gte b1 0x80) (lte b1 0xbf))  |
    $(i (add i 3))
  ?:  &((gte b0 0xf0) (lte b0 0xf4))
    ?:  (gte (add i 3) n)  |
    =/  b1=@ud  (cut 3 [+(i) 1] t)
    =/  b2=@ud  (cut 3 [(add i 2) 1] t)
    =/  b3=@ud  (cut 3 [(add i 3) 1] t)
    ?.  ?&  (gte b2 0x80)  (lte b2 0xbf)
            (gte b3 0x80)  (lte b3 0xbf)
        ==
      |
    ?:  =(b0 0xf0)
      ?.  &((gte b1 0x90) (lte b1 0xbf))  |
      $(i (add i 4))
    ?:  =(b0 0xf4)
      ?.  &((gte b1 0x80) (lte b1 0x8f))  |
      $(i (add i 4))
    ?.  &((gte b1 0x80) (lte b1 0xbf))  |
    $(i (add i 4))
  |
::  +drop-ws: strip leading ASCII whitespace from a tape.
::
++  drop-ws
  |=  t=tape
  ^-  tape
  ?~  t  ~
  ?.  |(=(' ' i.t) =('\09' i.t) =('\0d' i.t) =('\0a' i.t))  t
  $(t t.t)
::  +nav-url: normalize the reader's ?url= query parameter. Blank or
::  whitespace-only values become ~ so hitting Go on an empty bar stays on
::  the home view instead of running an empty search or missing /index.
::
++  nav-url
  |=  raw=(unit @t)
  ^-  (unit @t)
  ?~  raw  ~
  =/  t=tape  (flop (drop-ws (flop (drop-ws (trip u.raw)))))
  ?:  =("" t)  ~
  `(crip t)
::  +home-bar-addr: the address bar value for /apps/lattice. Empty for the
::  built-in fallback home view (never a publishable page), and the ship's
::  canonical urb:// address only when a published /index page exists.
::
++  home-bar-addr
  |=  [our=@p has-index=?]
  ^-  tape
  ?.  has-index  ""
  (weld "urb://" (scow %p our))
::  +can-bookmark: whether a reader view represents a real, bookmarkable
::  urb:// page. Built-in fallback views, error pages, and search results
::  pass real-page=%.n and never show the bookmark star.
::
++  can-bookmark
  |=  [real-page=? current=tape]
  ^-  ?
  ?.  real-page  |
  ?=(^ (de-urb (crip current)))
--
