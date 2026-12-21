::  /lib/lattice-share, cross-ship share notices.
::
::  When you share a file with a ship, they have no way to know. A weir grant
::  is invisible to the grantee. So the granting side sends a small NOTICE
::  poke, and the recipient keeps a "shared with me" list. The list is a set
::  of claims, not capabilities. The weir is the only authority. A notice can
::  be stale (revoked since) or spurious (never granted). Opening the
::  entry is what proves it either way. That is also why entries are capped
::  and removable. This is a bookmark list a stranger can append to.
::
/<  *  /lib/lattice-share-types.hoon
|%
::  Types action, entry, shared, banned, title-row, fold-action, and ask
::  live in /lib/lattice-share-types so marks never depend on share logic.
::  +cap: list bound. Anyone may poke the inbox, so without a cap a hostile
::  ship grows the grub without limit. With one they can at worst churn it.
::  A folder is one entry however many pages it holds, so the cap counts
::  shares, not pages. Over the cap the oldest entries go first (the list
::  is newest first, and +put-entry keeps its head). At the cap the list
::  is about 2000 short nouns on the ship and some 260 KB of JSON from
::  /shared-with-me.
++  cap  ^-(@ud 2.000)
::  +dir-key: is this entry path a folder's (its dir-index), not a page's
++  dir-key
  |=  p=path
  ^-  ?
  &(?=(^ p) =(%'dir-index' (rear p)))
::  +dir-cover: the folder entry from `host` that the folder notice `pax`
::  falls in: its own entry, or one for a folder above it
++  dir-cover
  |=  [cur=shared host=@p pax=path]
  ^-  (unit entry)
  =/  own=path  (snip pax)
  |-  ^-  (unit entry)
  ?~  cur  ~
  =/  d=path  (snip pax.i.cur)
  ?:  ?&  =(host host.i.cur)
          (dir-key pax.i.cur)
          =(d (scag (lent d) own))
      ==
    `i.cur
  $(cur t.cur)
::  +put-entry: dedupe on [host pax] (a re-share updates mode and timestamp,
::  it does not duplicate), prepend, cap.
++  put-entry
  |=  [cur=shared new=entry]
  ^-  shared
  ::  bind before the wet gate. scag casts through its argument's type, and the
  ::  raw [new (skip ...)] cell types as a lest, which cannot be ~, so the
  ::  cast mull-grows. The face widens it back to (list entry) first.
  =/  all=shared
    :-  new
    %+  skip  cur
    |=(e=entry &(=(host.e host.new) =(pax.e pax.new)))
  (scag cap all)
::  +host-cap: how many entries one host's family may hold in the list
::  (+family: a planet with its moons, or every comet). The global +cap
::  alone let one ship evict every other host's entries by sending +cap
::  notices. With this, one family fills at most its own share, however
::  many moons or comets it sends from.
++  host-cap  ^-(@ud 500)
::  +pax-segs, +pax-bytes: the longest notice path the inbox keeps. A page
::  path is a base, /page, the page's rel and a grub name, so these are
::  far beyond any real one, and bound what a stranger can make us store.
++  pax-segs   ^-(@ud 64)
++  pax-bytes  ^-(@ud 2.048)
::  +pax-ok: is a notice path within those bounds, every segment sane
++  pax-ok
  |=  p=path
  ^-  ?
  ?&  (lte (lent p) pax-segs)
      (lte (roll p |=([s=@ta n=@ud] :(add n 1 (met 3 s)))) pax-bytes)
      (levy p |=(s=@ta &(!=(%$ s) ((sane %ta) s))))
  ==
::  +host-full: may `host` not add the entry `pax`: its family holds
::  +host-cap entries and this is not one `host` itself holds (a re-share
::  of one it holds only updates it)
++  host-full
  |=  [cur=shared host=@p pax=path]
  ^-  ?
  =/  fam=@  (family host)
  =/  n=@ud  0
  |-  ^-  ?
  ?~  cur  (gte n host-cap)
  ?.  =(fam (family host.i.cur))  $(cur t.cur)
  ?:  &(=(host host.i.cur) =(pax pax.i.cur))  |
  $(cur t.cur, n +(n))
::  +dir-touch: is a folder notice `pax` at `mode` nothing new, given the
::  entry `hit` (+dir-cover) that covers it? The folder's own entry at the
::  same mode is, and so is a folder under a listed one at no wider a
::  mode. A sub-folder shared wider (edit under a folder read) is new: it
::  gets its own entry, as +holds-trim keeps it on the sending side.
++  dir-touch
  |=  [hit=(unit entry) pax=path mode=@t]
  ^-  ?
  ?~  hit  |
  ?:  =(pax pax.u.hit)  =(mode mode.u.hit)
  (lte (mode-rank mode) (mode-rank mode.u.hit))
::  +$  gmode: the grant modes there are. A mode is stored as a cord, and
::  'read' and 'edit' are these atoms, so a stored mode is checked by mold.
+$  gmode  ?(%read %edit)
::  +mode-ok: is a stored mode one of them
++  mode-ok  |=(md=* ^-(? ?=(gmode md)))
::  +clean-modes: a stored group-to-mode map with anything but read or
::  edit dropped: no grant, never a wider one. The caller logs a drop.
++  clean-modes
  |=  gs=(map @t @t)
  ^-  (map @t @t)
  %-  ~(gas by *(map @t @t))
  (skim ~(tap by gs) |=([g=@t md=@t] (mode-ok md)))
::  +clean-shared: the inbox's entries with a bad mode or path dropped
++  clean-shared
  |=  cur=shared
  ^-  shared
  (skim cur |=(e=entry &((mode-ok mode.e) (pax-ok pax.e))))
::  +del-entry: drop one [host pax].
++  del-entry
  |=  [cur=shared host=@p pax=path]
  ^-  shared
  %+  skip  cur
  |=(e=entry &(=(host.e host) =(pax.e pax)))
::  +$  banned: ships this ship refuses. A DENY list, and deny is the one thing
::  grubbery weirs cannot express. A weir is a SET of granted roads, unioned
::  across every usergroup a ship belongs to, so there is nowhere to write "not
::  this one". The banlist therefore lives here and is enforced by this app, at
::  the two places a foreign ship's identity is actually known:
::
::    - the shares inbox, which /public deliberately lets ANY ship poke
::    - any grant this app writes (per-ship share, or a group's ship list)
::
::  What it CANNOT do, and must not pretend to: stop a banned ship reading a
::  page you published. A published page's road sits in /public's peek set,
::  which means everyone, and clearweb has no ship identity at all. Banning is
::  about who can reach you and who can hold a grant. Unpublish to stop a
::  read. (+banned lives in /lib/lattice-share-types.)
::  +ban-cap: bound, same reasoning as +cap. A list the owner grows by hand,
::  but bounded so a runaway client cannot balloon the grub.
++  ban-cap  ^-(@ud 500)
::  +is-banned: the single predicate every enforcement point calls, so a new
::  call site cannot invent its own subtly different rule.
::  A moon is banned with its planet, since a planet mints moons at will.
++  is-banned
  |=  [bans=banned who=@p]
  ^-  ?
  ?|  (~(has in bans) who)
      (~(has in bans) (family who))
  ==
::  +family: whom a ship answers for in a quota or a ban. A moon answers
::  for its planet (its low 32 bits), and every comet for all comets: both
::  are minted at will, so a limit on one alone binds nothing. Any other
::  ship answers for itself. Sized by bytes, so no jael is needed.
++  family
  |=  who=@p
  ^-  @
  =/  w=@ud  (met 3 who)
  ?:  (gth w 8)  (bex 128)
  ?:  (gth w 4)  (end 5 who)
  who
::  +quota-family: whom a ship answers for in a per-author quota. As
::  +family, but each comet answers for itself: a comet reader cannot
::  share a quota with every other comet, and the page's overall cap
::  still bounds what all of them together can file. A ban still takes
::  +family, so banning the comets' family bans every comet at once.
++  quota-family
  |=  who=@p
  ^-  @
  ?:  (gth (met 3 who) 8)  who
  (family who)
::  +all-comets: the @p that stands for every comet in a ban, +family's
::  answer for a comet. Banning it bans them all.
++  all-comets  ^-(@p (bex 128))
::  +ban-full: is the banlist full for `who`: it holds +ban-cap ships and
::  `who` is not one of them
++  ban-full
  |=  [bans=banned who=@p]
  ^-  ?
  &(!(~(has in bans) who) (gte ~(wyt in bans) ban-cap))
::  +ban-drop: `ships` without any the bans cover (+is-banned): a banned
::  planet's moons, and every comet when the comets are banned, as well
::  as the ship itself
++  ban-drop
  |=  [bans=banned ships=(set @p)]
  ^-  (set @p)
  ?:  =(~ bans)  ships
  %-  ~(gas in *(set @p))
  (skip ~(tap in ships) |=(s=@p (is-banned bans s)))
::  +ship-group: the ship whose own group `g` is, given its members
::  `who`. A share with one ship makes a group named after it (no sig)
::  that holds it alone. A name that parses as a ship is not enough: the
::  owner may name a group `dev` and put other ships in it.
++  ship-group
  |=  [g=@t who=(set @p)]
  ^-  (unit @p)
  =/  s=(unit @p)  (slaw %p (cat 3 '~' g))
  ?~  s  ~
  ?.  =(who (silt ~[u.s]))  ~
  s
::  +ban-groups: the auto-groups a ban takes away whole. +share-file and a
::  folder share name a ship's group after it (`<ship>.grp`, no sig), and a
::  later share merges into that group. A ban that only took the ship out
::  left the group's roads, so after an unban one share put every old
::  grant back, untold. So the group of each ship the bans cover
::  (+is-banned) goes, unless a member the bans do not cover is left in
::  it (the owner added one by hand, and it still needs the roads). Given
::  each top-level group's dir name and members, the group names to drop.
++  ban-groups
  |=  [bans=banned gs=(list [nom=@ta who=(set @p)])]
  ^-  (list @t)
  %+  murn  gs
  |=  [nom=@ta who=(set @p)]
  ^-  (unit @t)
  ?.  (grp-name nom)  ~
  =/  t=tape  (trip nom)
  =/  g=tape  (scag (sub (lent t) 4) t)
  =/  shp=(unit @p)  (slaw %p (crip ['~' g]))
  ?~  shp  ~
  ?.  (is-banned bans u.shp)  ~
  ?.  =(~ (ban-drop bans who))  ~
  `(crip g)
::
::  ==  comet guard  ==
::
::  Comets are free to mint, so a per-author quota alone binds nothing:
::  one person can be any number of authors. The guard bounds what all
::  comets together may file on one page (a rate cap over a rolling
::  window), and lets the owner hold or refuse comets per page. Planets
::  and moons never pass through it. One gate for every place a comet
::  writes (page comments, forum posts), so the rule cannot drift.
::
::  +$  comet-mode: a page's policy for comets. %open is the default.
+$  comet-mode  ?(%open %held %off)
::  +$  comet-page: what the gate needs to know of a page: its mode, and
::  when each comet write it accepted or held happened. Older stamps are
::  harmless: the gate counts only those inside the window.
+$  comet-page  [mode=comet-mode recent=(list @da)]
::  +$  comet-verdict: %ok to store, %held to queue for the owner,
::  %refused with words a reader can show.
+$  comet-verdict  $%([%ok ~] [%held ~] [%refused why=@t])
++  comet-cap     ^-(@ud 10)
++  comet-window  ^-(@dr ~h1)
++  comet-full-why  'Too many anonymous comments here right now, try again later'
++  comet-off-why   'Anonymous comments are off on this page'
::  +is-comet: sized by bytes, as +family is
++  is-comet  |=(who=@p ^-(? (gth (met 3 who) 8)))
::  +comet-mode-of: a stored mode, %open for anything unreadable
++  comet-mode-of
  |=  n=*
  ^-  comet-mode
  ?+(n %open %held %held, %off %off)
::  +comet-live: the stamps inside the window ending at now, newest first
++  comet-live
  |=  [recent=(list @da) now=@da]
  ^-  (list @da)
  =/  from=@da  ?:((lth now comet-window) *@da (sub now comet-window))
  (sort (skim recent |=(t=@da (gth t from))) gth)
::  +comet-gate: may `who` write on a page in state `pg`? Anyone but a
::  comet is %ok. A comet is refused on an %off page or over the cap,
::  held on a %held page, and %ok otherwise.
++  comet-gate
  |=  [pg=comet-page who=@p now=@da]
  ^-  comet-verdict
  ?.  (is-comet who)  [%ok ~]
  ?:  ?=(%off mode.pg)  [%refused comet-off-why]
  ?:  (gte (lent (comet-live recent.pg now)) comet-cap)
    [%refused comet-full-why]
  ?:(?=(%held mode.pg) [%held ~] [%ok ~])
::  +comet-full-until: when the page's cap frees, if it is at the cap now.
::  The cap-th newest stamp in the window leaves it a window after it came.
++  comet-full-until
  |=  [recent=(list @da) now=@da]
  ^-  (unit @da)
  =/  live=(list @da)  (comet-live recent now)
  ?.  (gte (lent live) comet-cap)  ~
  `(add (snag (dec comet-cap) live) comet-window)
::  +$  comet-row: one page's line in /pub/comets: its mode, and the unix
::  second its cap frees when it is at the cap.
+$  comet-row  [mode=comet-mode until=(unit @ud)]
::  +comets-cord: /pub/comets, one line per page whose comet policy is not
::  plain open, `<name> <mode>` or `<name> <mode> <until>`. A page not in
::  it is open, so a publisher without the grub reads as every page open.
++  comets-cord
  |=  rows=(map @t comet-row)
  ^-  @t
  =/  l=(list [n=@t r=comet-row])
    (sort ~(tap by rows) |=([a=[n=@t *] b=[n=@t *]] (aor n.a n.b)))
  %-  of-wain:format
  %+  murn  l
  |=  [n=@t r=comet-row]
  ^-  (unit @t)
  ?:  &(?=(%open mode.r) ?=(~ until.r))  ~
  :-  ~
  %-  crip
  ;:  weld  (trip n)  " "  (trip mode.r)
    ?~(until.r "" (weld " " ((d-co:co 1) u.until.r)))
  ==
::  +comets-rows: +comets-cord read back. A line that will not read is
::  dropped, and an unknown mode reads as %open.
++  comets-rows
  |=  c=@t
  ^-  (map @t comet-row)
  %-  ~(gas by *(map @t comet-row))
  %+  murn  (to-wain:format c)
  |=  l=@t
  ^-  (unit [@t comet-row])
  =/  r
    %+  rush  l
    ;~  plug
      (cook crip (plus ;~(less ace prn)))
      ;~(pfix ace sym)
      (punt ;~(pfix ace dem))
    ==
  ?~  r  ~
  `[-.u.r (comet-mode-of +<.u.r) +>.u.r]
::  +comet-full-mins: the whole minutes, rounded up and at least one, from
::  now until a cap that frees at unix second `until`; 0 once it has passed,
::  when the window has rolled over and the page is open again
++  comet-full-mins
  |=  [until=@ud now=@da]
  ^-  @ud
  =/  n=@ud  (unix-s now)
  ?.  (gth until n)  0
  (max 1 (div (add (sub until n) 59) 60))
::  +comet-full-words: what a reader shows at the cap, `mins` before it frees
++  comet-full-words
  |=  mins=@ud
  ^-  @t
  %-  crip
  "Too many anonymous comments here right now, try again in {((d-co:co 1) (max 1 mins))} min"
::  +unix-s: a date as unix seconds
++  unix-s  |=(d=@da ^-(@ud ?:((lth d ~1970.1.1) 0 (div (sub d ~1970.1.1) ~s1))))
::
::  ==  grant roads  ==
::
::  A grant is a road in a usergroup's weir. Roads are taken as nouns here,
::  as +lane-dirs:lattice-urls takes lanes, so the lib needs no tarball
::  types and runs offline. An absolute road is [%& lane], and a lane is
::  [%& path name] (a file) or [%| path] (a dir). A relative road grants
::  nothing in a group weir, which is read as written into each member's.
::
::  +grp-name: is this usergroups child a group? Grubbery's +find-groups
::  takes a child named *.grp as a group and recurses into any other.
++  grp-name
  |=  n=@ta
  ^-  ?
  =/  t=tape  (trip n)
  &((gth (lent t) 4) =(".grp" (slag (sub (lent t) 4) t)))
::  +road-lane: an absolute road's lane, as a file path or a dir path.
::  ~ for a relative road or any other shape.
++  road-lane
  |=  r=*
  ^-  (unit (each path path))
  =/  f  (mole |.(;;([%& %& p=path n=@ta] r)))
  ?^  f  `[%& (snoc p.u.f n.u.f)]
  =/  d  (mole |.(;;([%& %| p=path] r)))
  ?^  d  `[%| p.u.d]
  ~
::  ==  share kinds  ==
::  A share kind is a family of shareable items under the app's root:
::  where its items live and what their leaf grub is called. Pages are
::  pages and memories. A new kind goes in +kinds, +kind-root and
::  +kind-leaf here too, and in KIND_ROOTS in scripts/onload-check.py,
::  which holds a list of roots, one per kind.
+$  share-kind  ?(%page %know)
::  +kinds: every share kind, in the order +kind-rel tries them.
++  kinds  ^-((list share-kind) ~[%page %know])
::  +kind-root: the path under the app's root that a kind's items sit in
++  kind-root
  |=  sk=share-kind
  ^-  path
  ?-(sk %page /page, %know /know/vault)
::  +kind-leaf: the name of a kind's leaf grub, the one a notice names
++  kind-leaf
  |=  sk=share-kind
  ^-  @ta
  ?-(sk %page %code, %know %entry)
::  +item-path: the notice path of the item `rel` of kind `sk` under `sb`
++  item-path
  |=  [sk=share-kind sb=path rel=path]
  ^-  path
  :(weld sb (kind-root sk) rel /[(kind-leaf sk)])
::  +kind-rel: the kind a path under `sb` belongs to and the path within
::  that kind's root. The root itself is the kind's, with rel ~. By path
::  segment, never by text. ~ for a path in no kind.
++  kind-rel
  |=  [sb=path p=path]
  ^-  (unit [sk=share-kind rel=path])
  =/  ks=(list share-kind)  kinds
  |-
  ?~  ks  ~
  =/  pre=path  (weld sb (kind-root i.ks))
  ?:  =(pre (scag (lent pre) p))
    `[i.ks (slag (lent pre) p)]
  $(ks t.ks)
::  +code-page: the item a path to its leaf grub names, ~ for any other
::  path. `rel` is under the kind's root: for pages, /a/b/code names the
::  page /a/b.
++  code-page
  |=  [sk=share-kind rel=path]
  ^-  (unit path)
  ?~  rel  ~
  ?.  =((kind-leaf sk) (rear rel))  ~
  =/  pg=path  (snip `path`rel)
  ?~(pg ~ `pg)
::  +notice-kind: the kind of a notice path from any host, whose base we
::  do not know, with the item it names and whether that is a folder.
::  The leftmost position where a kind's root starts wins. The last
::  segment must be the kind's leaf (an item) or `dir-index` (a folder)
::  and the item path between root and last segment must not be empty.
++  notice-kind
  |=  pax=path
  ^-  (unit [sk=share-kind rel=path dir=?])
  |-  ^-  (unit [sk=share-kind rel=path dir=?])
  ?:  =(~ pax)  ~
  =/  ks=(list share-kind)
    %+  skim  kinds
    |=  k=share-kind
    =((kind-root k) (scag (lent (kind-root k)) pax))
  ?~  ks  $(pax (slag 1 pax))
  =/  root=path  (kind-root i.ks)
  =/  tail=path  (slag (lent root) pax)
  ?~  tail  ~
  =/  rel=path  (snip `path`tail)
  ?~  rel  ~
  ?:  =((kind-leaf i.ks) (rear tail))  `[i.ks rel |]
  ?:  =(%'dir-index' (rear tail))  `[i.ks rel &]
  ~
::  +know-index: is `p`, a path on a host whose base we do not know, a
::  memory folder's dir-index? Any /know/vault in it counts.
::  ponytail: a page named with know/vault in it counts too, so a key
::  reading its index sees fewer rows. It fails closed, and a check that
::  no /page comes first would fail open for a base holding a `page`.
++  know-index
  |=  p=path
  ^-  ?
  ?~  p  |
  &(=(%'dir-index' (rear p)) ?=(^ (find (kind-root %know) p)))
::  +held-out: the items a folder grant or index leaves out of `sens`,
::  the sensitive ones. Pages never share a sensitive page. A memory
::  does when a grant names it (`via`), so a folder share holds out
::  none and a later sync holds out those not named.
++  held-out
  |=  [sk=share-kind at-share=? sens=(set path) via=(set path)]
  ^-  (set path)
  ?-  sk
    %page  sens
    %know  ?:(at-share ~ (~(dif in sens) via))
  ==
::  +know-edit-ok: may `who` edit a memory? Some group `g` holds them,
::  its weir peeks the entry (`held`), and the wider of the entry's own
::  grant and its folder's in `g` is edit.
++  know-edit-ok
  |=  $:  who=@p
          gs=(list [g=@t ships=(set @p) held=?])
          own=(map @t @t)
          fold=(map @t @t)
      ==
  ^-  ?
  %+  lien  gs
  |=  [g=@t ships=(set @p) held=?]
  ?&  held
      (~(has in ships) who)
      =('edit' (mode-max (~(gut by own) g '') (~(gut by fold) g '')))
  ==
::  +page-edit-ok: may `who` edit the page at `pax` under our base `sb`?
::  Some group holds `who` and its weir's `make` carries either the
::  page's code file road (<sb>/page/<pax>/code) or a page-tree dir road
::  at or above <sb>/page/<pax>.
++  page-edit-ok
  |=  $:  sb=path
          who=@p
          pax=path
          gs=(list [ships=(set @p) make=(set *)])
      ==
  ^-  ?
  ?~  pax  |
  =/  pdir=path  :(weld sb /page pax)
  =/  cfile=path  (snoc pdir %code)
  %+  lien  gs
  |=  [ships=(set @p) make=(set *)]
  ?.  (~(has in ships) who)  |
  %+  lien  ~(tap in make)
  |=  r=*
  =/  l  (road-lane r)
  ?~  l  |
  ?:  ?=(%& -.u.l)  =(p.u.l cfile)
  &((lte (lent p.u.l) (lent pdir)) =(p.u.l (scag (lent p.u.l) pdir)))
::  +road-text: an absolute road as an app's groups.json names it,
::  relative to `sb`, the app's root: a directory ends in /, a file does
::  not (the shell's +app-parse-road). ~ for a road outside `sb`, or a
::  relative road or any other shape.
++  road-text
  |=  [sb=path r=*]
  ^-  (unit @t)
  =/  l  (road-lane r)
  ?~  l  ~
  =/  p=path  ?-(-.u.l %& p.u.l, %| p.u.l)
  ?.  =(sb (scag (lent sb) p))  ~
  =/  rel=path  (slag (lent sb) p)
  ?:  ?=(%& -.u.l)
    ?~  rel  ~
    `(crip (spud rel))
  ?~  rel  `'/'
  `(crip (weld (spud rel) "/"))
::  +groups-entry: lattice's own sharing groups as the value of the
::  `/lattice/` key in its groups.json, the prefix it runs groups under.
::  The shell makes /sys/ames/usergroups/lattice/<name>.grp from each
::  sub-key. `gs` holds each group's name (its path under the prefix,
::  without .grp), members and the three road sets, absolute. A road
::  outside `sb` cannot be named there: it is left out and counted in
::  `lost`, so the caller can say so. Members and roads are sorted, so an
::  unchanged set gives an equal entry.
++  groups-entry
  |=  [sb=path gs=(list [name=@t who=(list @p) mk=(list *) po=(list *) pk=(list *)])]
  ^-  [ent=json lost=@ud]
  =/  txt
    |=  rs=(list *)
    ^-  [(list @t) @ud]
    =/  ok=(list @t)  (murn rs |=(r=* (road-text sb r)))
    [(sort ok aor) (sub (lent rs) (lent ok))]
  =|  lost=@ud
  =|  out=(map @t json)
  |-  ^-  [ent=json lost=@ud]
  ?~  gs  [[%o out] lost]
  =/  [mk=(list @t) a=@ud]  (txt mk.i.gs)
  =/  [po=(list @t) b=@ud]  (txt po.i.gs)
  =/  [pk=(list @t) c=@ud]  (txt pk.i.gs)
  =/  arr  |=(ts=(list @t) `json`a+(turn ts |=(t=@t s+t)))
  =/  g=json
    :-  %o
    %-  my
    :~  ['members' (arr (turn (sort who.i.gs lth) |=(w=@p (scot %p w))))]
        ['make' (arr mk)]
        ['poke' (arr po)]
        ['peek' (arr pk)]
    ==
  $(gs t.gs, out (~(put by out) name.i.gs g), lost :(add lost a b c))
::  +public-pokes: the cross-ship inbox files lattice opens in /public.
::  One list shared by +on-load and +send-public-how so a fresh install
::  asks for /public on its very first Permits screen.
++  public-pokes
  ^-  (list @t)
  ~['/access.sig' '/comments.sig' '/forum.sig' '/know.sig' '/page-edit.sig' '/shares.sig']
::  +public-how-json: lattice's complete /public entry for groups.json,
::  given extra shared page and public forum board peek roads. Sorted,
::  so unchanged sets compare equal.
++  public-how-json
  |=  [peeks=(list @t) bpeeks=(list @t)]
  ^-  json
  =/  arr  |=(ts=(list @t) `json`a+(turn (sort ts aor) |=(t=@t s+t)))
  :-  %o
  %-  my
  :~  ['make' a+~]
      ['poke' (arr public-pokes)]
      ['peek' (arr ['/pub/' (weld peeks bpeeks)])]
  ==
::  +default-public-how: the baseline /public roads (inboxes and /pub/)
::  before any page or board is published.
++  default-public-how
  ^-  json
  (public-how-json ~ ~)
::  +default-groups-json: the initial groups.json laid by +on-load (%fall).
::  Includes both /public and /lattice/ so the shell includes both keys
::  on a fresh install's first Permits approval (and %boot auto-consent).
++  default-groups-json
  ^-  json
  :-  %o
  %-  my
  :~  ['/public' default-public-how]
      ['/lattice/' [%o ~]]
  ==
::  +merge-groups-json: merge /lattice/ (`ent`) and /public (`ph`) into
::  the existing groups.json (`cur`). Any other keys in `cur` stay. When
::  `ph` is empty (before +send-public-how has run), an existing /public
::  stays, else +default-public-how fills it so /public is never dropped.
++  merge-groups-json
  |=  [cur=json ent=json ph=json]
  ^-  json
  =/  co=(map @t json)  ?.(?=([%o *] cur) ~ p.cur)
  =/  po=(map @t json)  ?.(?=([%o *] ph) ~ p.ph)
  =/  o=(map @t json)  (~(put by co) '/lattice/' ent)
  :-  %o
  ?^  po  (~(put by o) '/public' ph)
  =/  prev=(unit json)  (~(get by o) '/public')
  ?:  &(?=([~ %o *] prev) ?=(^ p.u.prev))  o
  (~(put by o) '/public' default-public-how)
::  +grant-covers: does road `r` grant the page whose dir is `pg`? A dir
::  road at or above the page does, and so does a file road on a file in
::  the page's dir or below. With mak (the make side), a dir road below
::  the page counts too, since it reaches the page's own grubs.
++  grant-covers
  |=  [r=* pg=path mak=?]
  ^-  ?
  =/  l  (road-lane r)
  ?~  l  |
  ?:  ?=(%& -.u.l)
    &((gth (lent p.u.l) (lent pg)) =(pg (scag (lent pg) p.u.l)))
  ?|  =(p.u.l (scag (lent p.u.l) pg))
      &(mak =(pg (scag (lent pg) p.u.l)))
  ==
::
::  ==  folder sharing  ==
::
::  A folder may carry a share setting (its `share-dir` grub) that every
::  page below it takes, at any depth, unless the page has one of its own
::  or is sensitive. The writer keeps the taken setting on the page as its
::  `share` grub, with a `share-via` grub naming the folder, so whatever
::  reads `share` needs no change. These are the pure halves of that.
::
::  +$  dir-mode: a share setting. On a folder, %private means none.
+$  dir-mode  ?(%private %shared %clearweb)
::  +dir-nearest: the nearest folder strictly above the page at `rel` whose
::  setting is not %private, from `dirs` (folder path to setting)
++  dir-nearest
  |=  [dirs=(map path dir-mode) rel=path]
  ^-  (unit [dir=path mode=dir-mode])
  ?~  rel  ~
  =/  up=path  (snip `path`rel)
  |-  ^-  (unit [dir=path mode=dir-mode])
  =/  hit=(unit dir-mode)  (~(get by dirs) up)
  ?:  &(?=(^ hit) !?=(%private u.hit))  `[up u.hit]
  ?~  up  ~
  $(up (snip `path`up))
::  +dir-target: what a page with no setting of its own takes: the nearest
::  folder's, and nothing when the page is sensitive (a folder rule never
::  shares one, it needs its own explicit setting)
++  dir-target
  |=  [dirs=(map path dir-mode) rel=path sens=?]
  ^-  (unit [dir=path mode=dir-mode])
  ?:  sens  ~
  (dir-nearest dirs rel)
::  +$  dir-step: what the writer does to one page. %keep: nothing. %set:
::  take `mode` from the folder at `dir`. %drop: unpublish and forget an
::  inherited setting.
+$  dir-step  $%([%keep ~] [%set dir=path mode=dir-mode] [%drop ~])
::  +dir-plan: the step for a page that holds `cur` (from `via` when that
::  is set, its own when `own`) given the folder target `tgt`. A page's
::  own setting always wins, so it is kept, and so is a page that already
::  holds what the folder gives.
++  dir-plan
  |=  [own=? via=(unit path) cur=dir-mode tgt=(unit [dir=path mode=dir-mode])]
  ^-  dir-step
  ?:  own  [%keep ~]
  ?~  tgt  ?~(via [%keep ~] [%drop ~])
  ?:  &(=(via `dir.u.tgt) =(cur mode.u.tgt))  [%keep ~]
  [%set dir.u.tgt mode.u.tgt]
::  +dir-effective: a page's setting, all told: its own, else the
::  folder's (+dir-target), else %private
++  dir-effective
  |=  [own=(unit dir-mode) dirs=(map path dir-mode) rel=path sens=?]
  ^-  dir-mode
  ?^  own  u.own
  =/  t  (dir-target dirs rel sens)
  ?~(t %private mode.u.t)
::  +sens-at: is the page at `rel` (under a folder) sensitive, from the
::  `sensitive` flags found in that folder's tree (`flags`, rel to flag)
::  and `base`, what the folder itself takes from above. The nearest flag
::  at or above the page wins, as +page-sensitive reads it.
++  sens-at
  |=  [flags=(map path ?) base=? rel=path]
  ^-  ?
  |-  ^-  ?
  =/  f=(unit ?)  (~(get by flags) rel)
  ?^  f  u.f
  ?~  rel  base
  $(rel (snip `path`rel))
::  +taint-dest: may a tainted key write the page: only one that is
::  sensitive, not published, and granted to no ship by hand. A tainted
::  key's writes must stay where its reading came from.
++  taint-dest
  |=  [sens=? pub=? granted=?]
  ^-  ?
  &(sens !pub !granted)
::  +pub-key-rel: a /pub/index key (/pub/<rel>/gmi) as the page's rel
++  pub-key-rel
  |=  k=path
  ^-  (unit path)
  ?.  ?=([%pub *] k)  ~
  =/  r=path  t.k
  ?~  r  ~
  ?.  =(%gmi (rear r))  ~
  =/  out=path  (snip `path`r)
  ?~(out ~ `out)
::  +$  dir-row: one line of a folder's index: a page directly in it, or a
::  folder below it, with when it (or its newest page) was last changed
+$  dir-row  [name=@ta page=? when=@da]
::  +dir-rows: a folder's index from the published pages `keys` (rel and
::  last change). Folders first, then pages, each by name, as the tree
::  sorts; `by-date` lists everything oldest to newest instead. A name can
::  be a page and a folder both (a page with pages under it).
++  dir-rows
  |=  [keys=(list [rel=path when=@da]) dir=path by-date=?]
  ^-  (list dir-row)
  =/  n=@ud  (lent dir)
  =|  pages=(map @ta @da)
  =|  dirs=(map @ta @da)
  |-  ^-  (list dir-row)
  ?^  keys
    =/  r=path  rel.i.keys
    ?.  &((gth (lent r) n) =(dir (scag n r)))  $(keys t.keys)
    =/  nom=@ta  (snag n r)
    ?:  =(+(n) (lent r))
      $(keys t.keys, pages (~(put by pages) nom when.i.keys))
    =/  had=@da  (~(gut by dirs) nom *@da)
    $(keys t.keys, dirs (~(put by dirs) nom (max had when.i.keys)))
  =/  fs=(list dir-row)
    (turn ~(tap by dirs) |=([k=@ta w=@da] [k | w]))
  =/  ps=(list dir-row)
    (turn ~(tap by pages) |=([k=@ta w=@da] [k & w]))
  =/  by-name  |=([a=dir-row b=dir-row] (aor name.a name.b))
  ?.  by-date
    (weld (sort fs by-name) (sort ps by-name))
  %+  sort  (weld fs ps)
  |=  [a=dir-row b=dir-row]
  ?:  =(when.a when.b)  (aor name.a name.b)
  (lth when.a when.b)
::
::  ==  page titles  ==
::
::  /pub/titles: each published page's title and when it last changed, for
::  a folder's index, one line a page: `<key>\t<unix-s>\t<title>`, the key
::  named as the revision list names it ('/site/a'). A cord under %noun, as
::  /pub/comments is, so a reader without lattice's marks reads it as text.
::  A folder shared with ships or groups keeps the same lines for its own
::  pages in its `dir-index` grub, which only they may read. (+title-row
::  lives in /lib/lattice-share-types.)
::  +title-clean: a title fit for one field of a line: no tab or line
::  break, at most +title-cap bytes, cut where a character starts
++  title-cap  ^-(@ud 300)
++  title-clean
  |=  t=@t
  ^-  @t
  =/  c=tape
    %+  turn  (trip (utf8-cut title-cap t))
    |=(c=@tD ?:(|(=(c '\09') =(c '\0a') =(c '\0d')) ' ' c))
  (crip c)
::  +utf8-cut: `t` cut to at most `n` bytes, never inside a character. A
::  cut at a byte whose top bits are 10 (a continuation byte) backs up to
::  the byte that starts its character, so the cord stays valid UTF-8.
++  utf8-cut
  |=  [n=@ud t=@t]
  ^-  @t
  ?:  (lte (met 3 t) n)  t
  =/  k=@ud  n
  |-
  ?:  =(0 k)  ''
  ?.  =(2 (rsh [0 6] (cut 3 [k 1] t)))  (end [3 k] t)
  $(k (dec k))
::  +page-title: a page's display title, its first heading line without
::  its #s and the blanks after them, cut to +title-cap; `fallback` when
::  there is none. Gemtext and markdown both open a heading with '#'.
++  page-title
  |=  [body=@t fallback=@t]
  ^-  @t
  =/  lines=(list @t)  (to-wain:format body)
  |-  ^-  @t
  ?~  lines  fallback
  ?.  =('#' (end [3 1] i.lines))  $(lines t.lines)
  =/  t=tape  (trip (utf8-cut (add 64 title-cap) i.lines))
  =/  txt=tape
    |-  ^-  tape
    ?~  t  ~
    ?:  |(=('#' i.t) =(' ' i.t))  $(t t.t)
    t
  ?~(txt fallback (utf8-cut title-cap (crip `tape`txt)))
::  +beacon-next: the value a change beacon is bumped to. Strictly above
::  the last, so two bumps in one event (which share one `now`) still
::  differ and a keep-SSE news event fires for each.
++  beacon-next
  |=  [last=@ud now=@ud]
  ^-  @ud
  (max now +(last))
::  +corrupt-name: the name a grub that would not read is kept aside
::  under (in /corrupt), `<label>-corrupt-<time>`
++  corrupt-name
  |=  [label=@ta now=@da]
  ^-  @ta
  (crip "{(trip label)}-corrupt-{(slag 1 (scow %da now))}")
::  +titles-cord: the rows as the grub holds them, by key
++  titles-cord
  |=  rows=(map @t title-row)
  ^-  @t
  (marked-cord rows ~)
::  +marked-cord: +titles-cord, with one more field on the line of each
::  key in `sens`: a tab and +sens-mark. Only a %know folder's dir-index
::  marks a row, a sensitive memory's. +titles-rows reads the field as
::  part of the title, so a reader that knows no mark still parses it.
++  sens-mark  'sensitive'
++  marked-cord
  |=  [rows=(map @t title-row) sens=(set @t)]
  ^-  @t
  =/  l=(list [k=@t r=title-row])
    (sort ~(tap by rows) |=([a=[k=@t *] b=[k=@t *]] (aor k.a k.b)))
  %-  of-wain:format
  %+  turn  l
  |=  [k=@t r=title-row]
  =/  m=tape  ?.((~(has in sens) k) ~ (weld "\09" (trip sens-mark)))
  %-  crip
  :(weld (trip k) "\09" ((d-co:co 1) when.r) "\09" (trip (title-clean title.r)) m)
::  +know-plain: the rows of a peer's %know dir-index an uncleared key may
::  see. A memory's title is its key, so a row whose title is anything
::  else is dropped: a marked row (+marked-cord), or one this reader does
::  not know.
++  know-plain
  |=  rows=(map @t title-row)
  ^-  (map @t title-row)
  %-  ~(gas by *(map @t title-row))
  (skim ~(tap by rows) |=([k=@t r=title-row] =(k title.r)))
::  +titles-rows: +titles-cord read back; a line that will not read is
::  dropped
++  titles-rows
  |=  c=@t
  ^-  (map @t title-row)
  %-  ~(gas by *(map @t title-row))
  %+  murn  (to-wain:format c)
  |=  l=@t
  ^-  (unit [@t title-row])
  =/  t=tape  (trip l)
  =/  i=(unit @ud)  (find "\09" t)
  ?~  i  ~
  =/  k=tape  (scag u.i t)
  ?~  k  ~
  =/  rest=tape  (slag +(u.i) t)
  =/  j=(unit @ud)  (find "\09" rest)
  ?~  j  ~
  =/  w=(unit @ud)  (rush (crip (scag u.j rest)) dem)
  ?~  w  ~
  `[(crip k) u.w (crip (slag +(u.j) rest))]
::  +titles-keys: the rows as +dir-rows takes them: each key's rel, and its
::  time as a date
++  titles-keys
  |=  rows=(map @t title-row)
  ^-  (list [rel=path when=@da])
  %+  murn  ~(tap by rows)
  |=  [k=@t r=title-row]
  ^-  (unit [rel=path when=@da])
  =/  p=(unit path)  (rush k stap)
  ?~  p  ~
  ?~  u.p  ~
  `[u.p (add ~1970.1.1 (mul when.r ~s1))]
::  +row-label: what a folder index shows for a row: a page's title from
::  `rows`, else its name; a folder's name and a slash
++  row-label
  |=  [rows=(map @t title-row) dir=path name=@ta page=?]
  ^-  tape
  ?.  page  (weld (trip name) "/")
  =/  r=(unit title-row)  (~(get by rows) (spat (snoc dir name)))
  ?:  |(?=(~ r) =('' title.u.r))  (trip name)
  (trip title.u.r)
::
::  ==  the reader of a peer's page  ==
::
::  +peer-titles-max: the most of a peer's /pub/titles or dir-index the
::  reader will parse. A real one is a line a page, far below this.
++  peer-titles-max  ^~((mul 1.024 1.024))
::  +peer-titles: a peer's titles cord as rows, none past
::  +peer-titles-max, and each title through +title-clean, since the
::  peer wrote it and +titles-rows keeps whatever follows the 2nd tab
++  peer-titles
  |=  c=@t
  ^-  (map @t title-row)
  ?:  (gth (met 3 c) peer-titles-max)  ~
  %-  ~(run by (titles-rows c))
  |=(r=title-row r(title (title-clean title.r)))
::  +peer-csp: the policy the reader serves a peer's page under. Nothing
::  loads from another host: no image, style, font, fetch or frame. The
::  chrome's own scripts and styles are inline, so those take
::  'unsafe-inline' (a peer's markup is escaped or framed sandboxed, and
::  this is the backstop). `outside` lets images and media load over https,
::  for a page the owner chose to load outside content on.
++  peer-csp
  |=  outside=?
  ^-  @t
  %-  crip
  ;:  weld
    "default-src 'self'; script-src 'self' 'unsafe-inline'; "
    "style-src 'self' 'unsafe-inline'; img-src 'self' data:"
    ?:(outside " https:" "")
    "; font-src 'self' data:; connect-src 'self'; media-src 'self' data:"
    ?:(outside " https:" "")
    "; object-src 'none'; base-uri 'self'"
  ==
::  +peer-doc: a reader document with `csp` in a <meta> at the top of its
::  head, and `foot` before its </body>. The meta keeps the policy when
::  the page cache (+page-cache-script) serves the copy without our
::  headers. A document not in the chrome's shape comes back unchanged.
++  peer-doc
  |=  [csp=@t foot=@t htm=@t]
  ^-  @t
  =/  hed=@t  '<!doctype html><html lang="en"><head><meta charset="utf-8">'
  =/  tal=@t  '</body></html>'
  =/  n=@ud  (met 3 hed)
  =/  e=@ud  (met 3 tal)
  =/  len=@ud  (met 3 htm)
  ?.  (gte len (add n e))  htm
  ?.  =(hed (end [3 n] htm))  htm
  ?.  =(tal (rsh [3 (sub len e)] htm))  htm
  =/  mid=@t  (cut 3 [n (sub len (add n e))] htm)
  %-  crip
  ;:  weld
    (trip hed)
    "<meta http-equiv=\"Content-Security-Policy\" content=\""
    (trip csp)  "\">"
    (trip mid)  (trip foot)  (trip tal)
  ==
::  +outside-key: a page's name in the `latout` cookie, the reader's list
::  of pages it loads outside content on. A hash, so the cookie holds no
::  address and needs no escaping.
++  outside-key
  |=  url=@t
  ^-  tape
  ((x-co:co 16) (end [3 8] (shax url)))
::  +outside-on: does the Cookie header `cookie` turn outside content on
::  for the page at `url`?
++  outside-on
  |=  [cookie=@t url=@t]
  ^-  ?
  =/  k=tape  (outside-key url)
  %+  lien  (split-on ';' (trip cookie))
  |=  i=tape
  =/  v=tape  |-(?~(i i ?:(=(' ' i.i) $(i t.i) i)))
  ?.  =("latout=" (scag 7 v))  |
  (lien (split-on '.' (slag 7 v)) |=(x=tape =(x k)))
::  +split-on: `t` cut at each `c`
++  split-on
  |=  [c=@tD t=tape]
  ^-  (list tape)
  =|  cur=tape
  =|  out=(list tape)
  |-  ^-  (list tape)
  ?~  t  (flop [(flop cur) out])
  ?:  =(c i.t)  $(t t.t, out [(flop cur) out], cur ~)
  $(t t.t, cur [i.t cur])
::
::  ==  folder grants to ships  ==
::
::  A folder shared with a ship keeps the grant in its `share-grants`
::  (group to mode). A page made or moved in takes the grants of every
::  folder above it, and notes them (`grant-via`), so moving it out takes
::  back exactly those and never a grant the page was given by hand. A
::  memory's note keeps the groups each folder granted it to as well
::  (folder to groups), since a folder shared with two groups at different
::  times may have granted a sensitive memory to one of them only.
::
::  +grants-above: what the page at `rel` takes from the folders above it
::  (`grants`, folder to group to mode), each group at its widest mode
++  grants-above
  |=  [grants=(map path (map @t @t)) rel=path]
  ^-  (map @t @t)
  ?~  rel  ~
  =/  dir=path  (snip `path`rel)
  =|  out=(map @t @t)
  |-  ^-  (map @t @t)
  =/  gs=(list [g=@t md=@t])  ~(tap by (~(gut by grants) dir ~))
  =.  out
    |-  ^-  (map @t @t)
    ?~  gs  out
    ?:  =('edit' (~(gut by out) g.i.gs ''))  $(gs t.gs)
    $(gs t.gs, out (~(put by out) g.i.gs md.i.gs))
  ?~  dir  out
  $(dir (snip `path`dir))
::  +revoke-groups: the groups a page leaving its folders loses its grant
::  in: those of the folders that granted it (`vias`), none for a page
::  whose grant is its own
++  revoke-groups
  |=  [grants=(map path (map @t @t)) vias=(list path)]
  ^-  (set @t)
  %-  ~(gas in *(set @t))
  %-  zing
  (turn vias |=(v=path ~(tap in ~(key by (~(gut by grants) v ~)))))
::  +via-grants: what an item takes from the folders that granted it
::  (`vias`), each group at its widest mode. A folder above it that is
::  not named gives nothing, unlike +grants-above.
++  via-grants
  |=  [grants=(map path (map @t @t)) vias=(list path)]
  ^-  (map @t @t)
  =|  out=(map @t @t)
  |-  ^-  (map @t @t)
  ?~  vias  out
  =/  gs=(list [g=@t md=@t])  ~(tap by (~(gut by grants) i.vias ~))
  =.  out
    |-  ^-  (map @t @t)
    ?~  gs  out
    $(gs t.gs, out (~(put by out) g.i.gs (mode-max (~(gut by out) g.i.gs '') md.i.gs)))
  $(vias t.vias)
::  +gv-grants: what the folders that granted a memory give it (`gv`, its
::  grant-via, folder to the groups it granted it to), each group at its
::  widest mode. It is the folder half of the memory's mode. A folder
::  gives only the groups it granted the memory to, whatever else it
::  shares with now.
++  gv-grants
  |=  [grants=(map path (map @t @t)) gv=(map path (set @t))]
  ^-  (map @t @t)
  %+  via-grants
    %-  ~(urn by grants)
    |=  [f=path gs=(map @t @t)]
    =/  to=(set @t)  (~(gut by gv) f ~)
    %-  ~(rep by gs)
    |=  [[g=@t md=@t] o=(map @t @t)]
    ?.((~(has in to) g) o (~(put by o) g md))
  ~(tap in ~(key by gv))
::  +vias-to: the folders in a memory's grant-via (`gv`) that granted it
::  to group `g`
++  vias-to
  |=  [gv=(map path (set @t)) g=@t]
  ^-  (list path)
  %+  murn  ~(tap by gv)
  |=  [f=path to=(set @t)]
  ^-  (unit path)
  ?.((~(has in to) g) ~ `f)
::  +gv-drop: a memory's grant-via once the folder `f` stops granting it
::  to group `g`. The folder goes when no group is left.
++  gv-drop
  |=  [gv=(map path (set @t)) f=path g=@t]
  ^-  (map path (set @t))
  =/  to=(set @t)  (~(del in (~(gut by gv) f ~)) g)
  ?~(to (~(del by gv) f) (~(put by gv) f to))
::  +mode-rank: how wide a grant mode is: none 0, read 1, edit 2
++  mode-rank
  |=  md=@t
  ^-  @ud
  ?:  =('edit' md)  2
  ?:(=('read' md) 1 0)
::  +mode-max: the wider of two grant modes, '' for none
++  mode-max
  |=  [a=@t b=@t]
  ^-  @t
  ?:((gte (mode-rank a) (mode-rank b)) a b)
::  +mode-min: the narrower of two grant modes
++  mode-min
  |=  [a=@t b=@t]
  ^-  @t
  ?:((lte (mode-rank a) (mode-rank b)) a b)
::  +folder-roads: the roads a folder share is made of, as +share-file
::  makes one: a file road on the code grub of each page under the
::  folder that is not sensitive, and on the index of the folder and of
::  each folder under it. `at` is the folder's absolute path, `all` what
::  is under it (+collect-tree: a path below the folder, and whether it is
::  a page), `sens` the sensitive pages among them. With `ed` the pages
::  may be written too. The indexes are read only. Never a dir road: one
::  would reach the sensitive pages and every page's owner-only grubs,
::  and a weir has no deny to take them back out.
::  +folder-subs: every subfolder path under a folder in `all` (+collect-tree):
::  every explicit non-page folder [p |] and every non-empty proper ancestor
::  prefix of any entry in `all`, so a dual-role subfolder (a page with pages
::  under it, emitted as [rel &]) still gets its dir-index road.
++  folder-subs
  |=  all=(list [p=path page=?])
  ^-  (set path)
  %+  roll  all
  |=  [[p=path page=?] acc=(set path)]
  =.  acc  ?:(&(?=(^ p) !page) (~(put in acc) p) acc)
  =/  n=@ud  (lent p)
  ?:  (lte n 1)  acc
  =/  i=@ud  1
  |-  ^-  (set path)
  ?:  =(i n)  acc
  $(i +(i), acc (~(put in acc) (scag i p)))
++  folder-roads
  |=  [at=path all=(list [p=path page=?]) sens=(set path) ed=?]
  ^-  [peek=(set *) make=(set *)]
  =/  codes=(set *)
    %-  silt
    %+  murn  all
    |=  [p=path page=?]
    ^-  (unit *)
    ?.  &(?=(^ p) page !(~(has in sens) p))  ~
    `[%& %& (weld at p) %code]
  =/  idx=(set *)
    %-  silt
    ^-  (list *)
    :-  [%& %& at %'dir-index']
    %+  turn  ~(tap in (folder-subs all))
    |=(p=path [%& %& (weld at p) %'dir-index'])
  [(~(uni in codes) idx) ?:(ed codes ~)]
::  +folder-out: is a folder shared with a group unshared by a save of
::  that group's paths? When the save took out the last page road under
::  it (`had` before, `has` after), as before folders were listed. And
::  when the group list named the folder (`noted`: it has the folder's
::  note), the save does not (`named`), and the save was read from a list
::  that showed the folder (`seen`: it holds the folder's index line): the
::  owner took its line out. A list that never showed the line (read
::  before the folder was shared, or before folder lines were listed)
::  cannot take it out.
++  folder-out
  |=  [had=? has=? noted=? named=? seen=?]
  ^-  ?
  |(&(had !has) &(noted !named seen))
::  +index-line: the folder a group list's index line names, or ~. The
::  list gives `<folder>/dir-index` with each folder line, a road the
::  group holds, so a save that still has it was read from a list that
::  showed the folder. `pre` is our /page path, absolute.
++  index-line
  |=  [pre=path p=path]
  ^-  (unit path)
  =/  n=@ud  (lent pre)
  ?.  &((gth (lent p) +(n)) =(pre (scag n p)))  ~
  ?.  =(%'dir-index' (rear p))  ~
  `(snip `path`(slag n p))
::  +own-infer: a page's own grant in a group (`own-grants`), as a folder
::  starts to share it: `own` as noted, never wider than the group now
::  grants it (`held`, so a group made again keeps no stale note), and
::  what it holds wider than its folders give it (`via`) was given by
::  hand, as before own grants were noted
++  own-infer
  |=  [own=@t held=@t via=@t]
  ^-  @t
  %+  mode-max  (mode-min own held)
  ?:((gth (mode-rank held) (mode-rank via)) held '')
::  +ungrant: what changes when the folder at `pax` stops being shared
::  with group `g`. Each page under it whose grant it made (`vias`, its
::  grant-via, names pax) is left with what it has from elsewhere: its
::  own grant in `g` (`own`, group to mode) and what another folder
::  still sharing with `g` gives it (`grants`, folder to group to mode,
::  pax's own included), the wider. Listed with that mode ('' none,
::  'read'), unless it is edit and nothing changes. Each folder index it
::  listed (`dirs`, pax and its subfolders) goes, less what another
::  folder sharing with `g` covers.
::
::  A memory (`sk` %know) takes only what the folders that granted it to
::  `g` still give (+via-grants), so its `vias` are those (+vias-to). A
::  folder above that shares with `g` and did not grant it to `g` gives
::  nothing. A sensitive memory saved after that folder was shared with
::  `g` is in no grant of it to `g`, even when the folder later granted it
::  to another group. A page takes what every folder above it gives
::  (+grants-above).
++  ungrant
  |=  $:  sk=share-kind  grants=(map path (map @t @t))  g=@t  pax=path
          pages=(list [rel=path vias=(list path) own=(map @t @t)])
          dirs=(list path)
      ==
  ^-  [pages=(list [rel=path md=@t]) dirs=(list path)]
  =/  rest=(map path (map @t @t))
    ?~  h=(~(get by grants) pax)  grants
    (~(put by grants) pax (~(del by u.h) g))
  =/  others=(list path)
    %+  murn  ~(tap by rest)
    |=  [f=path gs=(map @t @t)]
    ^-  (unit path)
    ?.  (~(has by gs) g)  ~
    `f
  =/  covered
    |=  p=path
    ^-  ?
    (lien others |=(f=path =(f (scag (lent f) p))))
  :_  (skip dirs covered)
  %+  murn  pages
  |=  [rel=path vias=(list path) own=(map @t @t)]
  ^-  (unit [path @t])
  ?~  (find ~[pax] vias)  ~
  =/  md=@t
    %+  mode-max  (~(gut by own) g '')
    %+  ~(gut by ?:(?=(%know sk) (via-grants rest vias) (grants-above rest rel)))
    g  ''
  ?:  =('edit' md)  ~
  `[rel md]
::
::  ==  followed folders  ==
::
::  A reader follows a folder another ship shared (urb://~host/<rel>/).
::  Each follow keeps the folder's pages as last read (`late`, key to
::  title row, the keys +titles-cord uses) and what the reader has seen
::  (`seen`, key to the change it saw). A page is new while its change is
::  later than the one seen, or it was never seen. `ok` is | while the
::  folder will not read (unshared), and the follow stays listed.
::
+$  fold  [host=@p rel=path seen=(map @t @ud) late=(map @t title-row) ok=? at=@da]
+$  folds  [%1 l=(list fold)]
::  +fold-act: one fold-action on the follows (+fold-action in lattice-share-types)
++  fold-act
  |=  [fs=(list fold) act=fold-action now=@da]
  ^-  (list fold)
  ?-  -.act
    %add   (fold-add fs host.act rel.act rows.act now)
    %read  (fold-read fs host.act rel.act rows.act now)
    %del   (fold-del fs host.act rel.act)
    %seen  (fold-seen fs host.act rel.act key.act)
  ==
::  +fold-who: the folder an action names
++  fold-who
  |=  act=fold-action
  ^-  [host=@p rel=path]
  ?-  -.act
    %add   [host.act rel.act]
    %read  [host.act rel.act]
    %del   [host.act rel.act]
    %seen  [host.act rel.act]
  ==
::  +fold-cap: how many folders one ship may follow
++  fold-cap  ^-(@ud 200)
::  +fold-new: how many pages of a follow are new
++  fold-new
  |=  f=fold
  ^-  @ud
  %-  lent
  %+  skim  ~(tap by late.f)
  |=  [k=@t r=title-row]
  =/  s=(unit @ud)  (~(get by seen.f) k)
  |(?=(~ s) (gth when.r u.s))
::  +fold-get: the follow of `rel` on `host`, if any
++  fold-get
  |=  [fs=(list fold) host=@p rel=path]
  ^-  (unit fold)
  |-  ^-  (unit fold)
  ?~  fs  ~
  ?:  &(=(host host.i.fs) =(rel rel.i.fs))  `i.fs
  $(fs t.fs)
::  +fold-put: `f` in place of the follow it names, or added at the end
::  under +fold-cap
++  fold-put
  |=  [fs=(list fold) f=fold]
  ^-  (list fold)
  ?^  (fold-get fs host.f rel.f)
    (turn fs |=(o=fold ?:(&(=(host.o host.f) =(rel.o rel.f)) f o)))
  ?:  (gte (lent fs) fold-cap)  fs
  (snoc fs f)
::  +fold-del: the follows without `rel` on `host`
++  fold-del
  |=  [fs=(list fold) host=@p rel=path]
  ^-  (list fold)
  (skip fs |=(o=fold &(=(host host.o) =(rel rel.o))))
::  +fold-add: follow, the folder read as `rows`. What is there now counts
::  as seen: following marks nothing new. Following again keeps what was
::  seen.
++  fold-add
  |=  [fs=(list fold) host=@p rel=path rows=(unit (map @t title-row)) now=@da]
  ^-  (list fold)
  ?^  (fold-get fs host rel)  (fold-read fs host rel rows now)
  =/  late=(map @t title-row)  (fall rows ~)
  =/  seen=(map @t @ud)  (~(run by late) |=(r=title-row when.r))
  (fold-put fs [host rel seen late ?=(^ rows) now])
::  +fold-read: a fresh read of the folder. ~ is a folder that will not
::  read: the follow keeps its pages and turns unavailable.
++  fold-read
  |=  [fs=(list fold) host=@p rel=path rows=(unit (map @t title-row)) now=@da]
  ^-  (list fold)
  =/  f=(unit fold)  (fold-get fs host rel)
  ?~  f  fs
  ?~  rows  (fold-put fs u.f(ok |, at now))
  (fold-put fs u.f(late u.rows, ok &, at now))
::  +fold-seen: the page `key` is seen as it last read
++  fold-seen
  |=  [fs=(list fold) host=@p rel=path key=@t]
  ^-  (list fold)
  =/  f=(unit fold)  (fold-get fs host rel)
  ?~  f  fs
  =/  r=(unit title-row)  (~(get by late.u.f) key)
  ?~  r  fs
  (fold-put fs u.f(seen (~(put by seen.u.f) key when.u.r)))
::  +fold-under: the rows of `rows` (titles, every page a ship lists)
::  under the folder `rel`, at any depth
++  fold-under
  |=  [rows=(map @t title-row) rel=path]
  ^-  (map @t title-row)
  =/  pre=tape  (weld (trip (spat rel)) "/")
  =/  n=@ud  (lent pre)
  %-  ~(gas by *(map @t title-row))
  %+  skim  ~(tap by rows)
  |=  [k=@t r=title-row]
  =(pre (scag n (trip k)))
::  +fold-hit: the follows a share notice's page path falls under:
::  <base>/page/<rel...>/code, under a followed `rel` on that host. The
::  page dir is the first /page/ in the path; a later one is part of rel.
::  A folder's notice (<base>/page/<rel...>/dir-index) hits the follows
::  at, above and below the folder.
++  fold-hit
  |=  [fs=(list fold) host=@p pax=path]
  ^-  (list fold)
  =/  dir=?  (dir-key pax)
  =/  t=tape  (trip (spat ?:(dir (snip pax) pax)))
  =/  at=(unit @ud)  (find "/page/" t)
  ?~  at  ~
  =/  sub=tape  (weld (slag u.at t) ?:(dir "/" ""))
  %+  skim  fs
  |=  f=fold
  ?.  =(host host.f)  |
  ?~  rel.f  |
  =/  pre=tape  :(weld "/page" (trip (spat rel.f)) "/")
  ?|  =(pre (scag (lent pre) sub))
      ::  a folder notice (+dir-key) also reaches the follows below it
      &(dir =(sub (scag (lent sub) pre)))
  ==
::  +del-waits: how long a revoke notice (%del) that went unacked waits
::  before it is sent again, by the tries so far; ~ once it has had them
::  all, when it is dropped. About seven hours in all, so a peer offline
::  for an afternoon still hears it, and the queue stays bounded.
++  del-waits
  |=  tries=@ud
  ^-  (unit @dr)
  =/  l=(list @dr)  ~[~s30 ~m2 ~m10 ~h1 ~h6]
  ?:  (gte tries (lent l))  ~
  `(snag tries l)
::  +$  del-job: a revoke notice waiting for its ack: to whom, which page
+$  del-job  [who=@p pax=path]
::  +del-cap: the most revoke notices waiting at once
++  del-cap  ^-(@ud 2.000)
::  +$  add-job: a share notice (%add or %dir) waiting for verified
::  delivery: to whom, and the notice action.
+$  add-job  [who=@p act=action]
::  +add-cap: the most share notices waiting at once
++  add-cap  ^-(@ud 2.000)
::  +decode-add-job: soft decode of a /share-adds grub
++  decode-add-job
  |=  n=*
  ^-  (unit add-job)
  (mole |.(;;(add-job n)))
::  +grant-orphans: the folder grants a group's weir holds (`idx`: each
::  group and folder whose dir-index road it holds, and whether it may
::  edit) that no `share-grants` note covers (`recs`, folder to group to
::  mode: the folder's own or one above it, since a folder share holds
::  each subfolder's index too). A crash between the weir write and the
::  note leaves one, and an unshare then leaves every page under the
::  folder granted. Highest first, so a subfolder is covered by the note
::  its folder gets.
++  grant-orphans
  |=  [idx=(list [g=@t f=path ed=?]) recs=(map path (map @t @t))]
  ^-  (list [g=@t f=path md=@t])
  =/  l  (sort idx |=([a=[@t f=path ?] b=[@t f=path ?]] (lth (lent f.a) (lent f.b))))
  =|  out=(list [g=@t f=path md=@t])
  |-  ^-  (list [g=@t f=path md=@t])
  ?~  l  (flop out)
  =/  [g=@t f=path ed=?]  i.l
  =/  up=path  f
  =/  hit=?
    |-  ^-  ?
    ?:  (~(has by (~(gut by recs) up ~)) g)  &
    ?~  up  |
    $(up (snip `path`up))
  ?:  hit  $(l t.l)
  =/  md=@t  ?:(ed 'edit' 'read')
  %=  $
    l     t.l
    out   [[g f md] out]
    recs  (~(put by recs) f (~(put by (~(gut by recs) f ~)) g md))
  ==
::  +move-resumes: is a move from `pf` to `pt` asked at `now` the one the
::  /move-job note `job` says a reload left part way? Only then may it
::  finish without the destination checks a fresh move gets: its
::  destination is its own half-made copy. A note stays behind when the
::  reload falls between the source's delete and the note's clear, and
::  read as a resume for good it let the same move asked again later
::  overwrite whatever had been made at the destination since. So a note
::  counts for `ttl`, the time +move-guard holds saves out of the source.
++  move-resumes
  |=  [job=(unit [from=path to=path at=@da]) pf=path pt=path now=@da ttl=@dr]
  ^-  ?
  ?~  job  |
  ?.  &(=(pf from.u.job) =(pt to.u.job))  |
  (lte (sub now (min now at.u.job)) ttl)
::  +move-husks: the folders a move may have left as empty shells, the
::  deepest first: every folder above the source, when the destination is
::  the source's whole path under a new one (a/b/c moved to x/y/a/b/c).
::  The owner re-homed the path, and a/b and a, emptied by it, read as
::  the originals still standing beside the copy. ~ for any other move:
::  a folder emptied by a move elsewhere is the owner's to keep.
++  move-husks
  |=  [pf=path pt=path]
  ^-  (list path)
  =/  nf=@ud  (lent pf)
  =/  nt=@ud  (lent pt)
  ?.  (gth nt nf)  ~
  ?.  =(pf `path`(slag (sub nt nf) pt))  ~
  =|  out=(list path)
  =/  up=path  (snip pf)
  |-  ^-  (list path)
  ?~  up  (flop out)
  $(out [up out], up (snip `path`up))
::  +husk-bare: whether a folder's own node, by the names of the grubs in
::  it, lets it go as a move's empty shell (+move-husks). An allow-list:
::  a display name (%name) is all it may hold. Anything else keeps the
::  folder: a page, a share or a ship grant, a sensitive mark, a comment
::  or form setting, an index, and any grub added later.
++  husk-bare
  |=  nams=(list @ta)
  ^-  ?
  (levy nams |=(n=@ta =(%name n)))
::  +index-ups: the folders whose dir-index a page made in `dir` changes:
::  `dir` and each folder above it, from the highest that keeps an index
::  (`ixs` holds those) down. A folder's index lists every page under it,
::  so these are the only ones; a folder beside the path is unchanged. A
::  folder on the path with no index yet, under one that has, gets one,
::  as a whole rewrite of the higher folder would have given it.
++  index-ups
  |=  [dir=path ixs=(set path)]
  ^-  (list path)
  =/  ups=(list path)  (turn (gulf 0 (lent dir)) |=(n=@ud (scag n dir)))
  =/  on=?  |
  |-  ^-  (list path)
  ?~  ups  ~
  =.  on  |(on (~(has in ixs) i.ups))
  ?.  on  $(ups t.ups)
  [i.ups $(ups t.ups)]
::
::  ==  who holds which page  ==
::
::  A share notice goes to the ships a grant reaches and a revoke leaves.
::  Grants are unioned across every group a ship is in, so "reaches" is
::  read from all of them, before and after a change, and only the
::  difference is told: a ship that held a page already hears nothing.
::
::  +$  holds: per ship, each page code path it reads and its mode, and
::  each folder it reads whole by its dir-index path (+dir-key)
+$  holds  (map @p (map path @t))
::  +raw-holds-of: like +holds-of, without +holds-trim, so every page and
::  folder a ship holds appears beside any folder that covers it.
++  raw-holds-of
  |=  gs=(list [who=(set @p) peek=(set path) make=(set path) dirs=(map path @t)])
  ^-  holds
  =|  acc=holds
  |-  ^-  holds
  ?~  gs  acc
  =/  ss=(list @p)  ~(tap in who.i.gs)
  =/  ps=(list [p=path md=@t])
    %+  weld  ~(tap by dirs.i.gs)
    %+  turn  ~(tap in peek.i.gs)
    |=(p=path [p ?:((~(has in make.i.gs) p) 'edit' 'read')])
  |-  ^-  holds
  ?~  ss  ^$(gs t.gs)
  =/  cur=(map path @t)  (~(gut by acc) i.ss ~)
  =/  l=(list [p=path md=@t])  ps
  |-  ^-  holds
  ?~  l
    ?~  cur  ^$(ss t.ss)
    ^$(ss t.ss, acc (~(put by acc) i.ss cur))
  ?:  =(`'edit' (~(get by cur) p.i.l))  $(l t.l)
  $(l t.l, cur (~(put by cur) p.i.l md.i.l))
::  +holds-of: the groups' ships, each with its page code paths: those it
::  reads (peek) and those it writes (make), and the folders it holds
::  (`dirs`, dir-index path to mode). Edit wins across groups. Then
::  +holds-trim, so a folder held whole stands for what is under it.
++  holds-of
  |=  gs=(list [who=(set @p) peek=(set path) make=(set path) dirs=(map path @t)])
  ^-  holds
  (~(run by (raw-holds-of gs)) holds-trim)
::  +holds-trim: one ship's holds as its shared with me shows them. A
::  folder held whole is one entry, so a page under it, or a folder below
::  it, is dropped when the folder's mode is as wide: a page shared on its
::  own and in a shared folder shows once, as the folder. A page it may
::  edit in a folder it only reads keeps its own entry.
++  holds-trim
  |=  ps=(map path @t)
  ^-  (map path @t)
  =/  dirs=(list [d=path md=@t])
    %+  murn  ~(tap by ps)
    |=([p=path md=@t] ?.((dir-key p) ~ `[(snip p) md]))
  ?~  dirs  ps
  %-  ~(gas by *(map path @t))
  %+  skip  ~(tap by ps)
  |=  [p=path md=@t]
  =/  own=path  ?~(p ~ (snip `path`p))
  %+  lien  `(list [d=path md=@t])`dirs
  |=  [d=path dm=@t]
  ?&  (gth (lent own) (lent d))
      =(d (scag (lent d) own))
      |(=('edit' dm) =('read' md))
  ==
::  +holds-diff: what to tell. Each page a ship reads now and did not, or
::  reads with a new mode, is an add; each it read and reads no more, a
::  del. Sorted, so the order is the same on every run.
++  holds-diff
  |=  [old=holds new=holds]
  ^-  [add=(list [who=@p pax=path mode=@t]) del=(list [who=@p pax=path])]
  =/  add=(list [who=@p pax=path mode=@t])
    %-  zing
    %+  turn  ~(tap by new)
    |=  [s=@p ps=(map path @t)]
    =/  was=(map path @t)  (~(gut by old) s ~)
    %+  murn  ~(tap by ps)
    |=  [p=path md=@t]
    ?:(=(`md (~(get by was) p)) ~ `[s p md])
  =/  del=(list [who=@p pax=path])
    %-  zing
    %+  turn  ~(tap by old)
    |=  [s=@p ps=(map path @t)]
    =/  now=(map path @t)  (~(gut by new) s ~)
    %+  murn  ~(tap in ~(key by ps))
    |=(p=path ?:((~(has by now) p) ~ `[s p]))
  :-  (sort add |=([a=[@p path @t] b=[@p path @t]] (aor a b)))
  (sort del |=([a=[@p path] b=[@p path]] (aor a b)))
::
::  ==  edit access requests  ==
::
::  A ship that reads a page or folder of ours may ask for edit. The ask
::  arrives at /access.sig (any ship may poke it, as /shares.sig), so it
::  is bounded the way the shares inbox is: one pending ask per ship and
::  path, a cap per ship family and in all, and a cooldown after a deny.
::  The sender is the transport's, never the payload's.
::
::  +$  ask: what /access.sig takes. %ask and %nay come from other ships;
::  %sent, %took and %answer from this ship alone. `pax` is the path the
::  share notice named: <base>/page/<rel>/code, or <base>/page/<rel>/
::  dir-index for a folder. A lattice older than this has no /access.sig
::  road and drops the poke, which the asker learns from /pub/access.
::  (+ask lives in /lib/lattice-share-types.)
+$  ask-req  [who=@p pax=path note=@t when=@da]
+$  ask-nay  [who=@p pax=path when=@da]
::  +$  asks: the host's pending asks, newest first, and recent denies
+$  asks     [%1 pend=(list ask-req) nays=(list ask-nay)]
::  +$  sent: the asks this ship has out, newest first
+$  sent     [%1 out=(list ask-req)]
::  +ask-cool: how long a denied ship waits to ask for the path again
++  ask-cool      ^-(@dr ~d1)
::  +ask-ship-cap: pending asks one ship family may have here
++  ask-ship-cap  ^-(@ud 10)
::  +ask-cap: pending asks in all, and denies kept
++  ask-cap       ^-(@ud 500)
::  +ask-note-cap: bytes of an ask's note kept
++  ask-note-cap  ^-(@ud 280)
::  +ask-note: a note clipped to +ask-note-cap
++  ask-note
  |=  t=@t
  ^-  @t
  ?:  (lte (met 3 t) ask-note-cap)  t
  (utf8-cut ask-note-cap t)
::  +ask-live: the denies still cooling at `now`
++  ask-live
  |=  [nays=(list ask-nay) now=@da]
  ^-  (list ask-nay)
  (skim nays |=(n=ask-nay (lth now (add when.n ask-cool))))
::  +ask-file: take an ask from `who` for `pax`. %new files it, %dup
::  replaces the pending one (newer note, one entry), %cool is a path
::  denied to it within +ask-cool, %full is past a cap. Only %new and
::  %dup change the list.
++  ask-file
  |=  [st=asks who=@p pax=path note=@t now=@da]
  ^-  [?(%new %dup %cool %full) asks]
  =/  nays=(list ask-nay)  (ask-live nays.st now)
  =.  st  st(nays nays)
  ?:  (lien nays |=(n=ask-nay &(=(who who.n) =(pax pax.n))))
    [%cool st]
  =/  new=ask-req  [who pax (ask-note note) now]
  =/  dup  |=(r=ask-req &(=(who who.r) =(pax pax.r)))
  ?:  (lien pend.st dup)
    [%dup st(pend [new (skip pend.st dup)])]
  =/  fam=@  (quota-family who)
  ?:  (gte (lent (skim pend.st |=(r=ask-req =(fam (quota-family who.r))))) ask-ship-cap)
    [%full st]
  ?:  (gte (lent pend.st) ask-cap)  [%full st]
  [%new st(pend [new pend.st])]
::  +ask-get: the pending ask from `who` for `pax`
++  ask-get
  |=  [st=asks who=@p pax=path]
  ^-  (unit ask-req)
  =/  l=(list ask-req)  (skim pend.st |=(r=ask-req &(=(who who.r) =(pax pax.r))))
  ?~(l ~ `i.l)
::  +ask-drop: the ask from `who` for `pax` gone (approved)
++  ask-drop
  |=  [st=asks who=@p pax=path]
  ^-  asks
  st(pend (skip pend.st |=(r=ask-req &(=(who who.r) =(pax pax.r)))))
::  +ask-deny: the ask gone, and a deny noted for +ask-cool
++  ask-deny
  |=  [st=asks who=@p pax=path now=@da]
  ^-  asks
  =/  st  (ask-drop st who pax)
  =/  nays=(list ask-nay)
    %+  skip  (ask-live nays.st now)
    |=(n=ask-nay &(=(who who.n) =(pax pax.n)))
  st(nays (scag ask-cap `(list ask-nay)`[[who pax now] nays]))
::  +ask-target: the item or folder `pax` names under our base `sb`:
::  pages (<sb>/page/<rel>/code or dir-index) and single memories
::  (<sb>/know/vault/<rel>/entry only — never dir-index, sensitive, or
::  trash-vault), rel never empty.
++  ask-target
  |=  [sb=path pax=path]
  ^-  (unit [sk=share-kind rel=path dir=?])
  =/  kr  (kind-rel sb pax)
  ?~  kr  ~
  ?~  rel.u.kr  ~
  =/  end=@ta  (rear rel.u.kr)
  =/  rel=path  (snip `path`rel.u.kr)
  ?~  rel  ~
  ?.  (levy `path`rel |=(s=@ta &(!=(%$ s) ((sane %ta) s))))  ~
  ?:  =((kind-leaf sk.u.kr) end)  `[sk.u.kr rel |]
  ?:  &(?=(%page sk.u.kr) =(%'dir-index' end))  `[%page rel &]
  ~
::  +ask-rel: the page or folder `pax` names under our base `sb`, and
::  whether it is a folder: <sb>/page/<rel>/code or <sb>/page/<rel>/
::  dir-index, rel never empty
++  ask-rel
  |=  [sb=path pax=path]
  ^-  (unit [rel=path dir=?])
  =/  t  (ask-target sb pax)
  ?.  ?=([~ %page *] t)  ~
  `[rel.u.t dir.u.t]
::  +ask-kind: 'know' for a memory notice path, else 'page'
++  ask-kind
  |=  pax=path
  ^-  @t
  =/  nk  (notice-kind pax)
  ?:(?=([~ %know *] nk) 'know' 'page')
::  +hold-mode: the widest mode a ship's holds (`ps`, one ship's map from
::  +holds) give it on `pax`: the path itself, or a folder it holds whole
::  at or above it. ~ when it holds nothing there.
++  hold-mode
  |=  [ps=(map path @t) pax=path]
  ^-  (unit @t)
  =/  own=path  (snip pax)
  =/  hits=(list @t)
    %+  murn  ~(tap by ps)
    |=  [p=path md=@t]
    ^-  (unit @t)
    ?:  =(p pax)  `md
    ?.  (dir-key p)  ~
    =/  d=path  (snip p)
    ?.  =(d (scag (lent d) own))  ~
    ::  a folder covers what is under it, and itself only by its own key
    ?.  (lth (lent d) (lent own))  ~
    `md
  ?~  hits  ~
  ?:  (lien `(list @t)`hits |=(m=@t =('edit' m)))  `'edit'
  `'read'
::  +sent-put: an ask out, one per host and path, newest first, capped
++  sent-put
  |=  [st=sent r=ask-req]
  ^-  sent
  =/  r  r(note (ask-note note.r))
  =/  rest=(list ask-req)
    (skip out.st |=(o=ask-req &(=(who.o who.r) =(pax.o pax.r))))
  [%1 (scag ask-cap `(list ask-req)`[r rest])]
::  +sent-has: is an ask to `host` for `pax` out
++  sent-has
  |=  [st=sent host=@p pax=path]
  ^-  ?
  (lien out.st |=(o=ask-req &(=(who.o host) =(pax.o pax))))
::  +sent-del: the ask to `host` for `pax` answered
++  sent-del
  |=  [st=sent host=@p pax=path]
  ^-  sent
  [%1 (skip out.st |=(o=ask-req &(=(who.o host) =(pax.o pax))))]
::  +share-name: how a notice path reads to a person: a page or memory by
::  its rel, a folder by its rel and a slash, anything else as it is
++  share-name
  |=  pax=path
  ^-  @t
  =/  nk  (notice-kind pax)
  ?~  nk  (spat pax)
  =/  rel=tape  (slag 1 (spud rel.u.nk))
  ?:(dir.u.nk (crip (weld rel "/")) (crip rel))
::
::  ==  moving shared files and folders  ==
::
::  +$  move-job: a queued share move notice waiting for its ack: to whom,
::  from which path, to which path, at which mode.
+$  move-job  [who=@p old=path new=path mode=@t]
::  +$  move-queued: a persisted /share-moves grub, carrying its per-host
::  queue sequence so moves for one ship deliver in order.
+$  move-queued  [seq=@ud job=move-job]
::  +decode-move-job: decode a /share-moves grub, accepting both the
::  sequenced shape and legacy bare move-job entries (as seq 0).
++  decode-move-job
  |=  n=*
  ^-  (unit move-queued)
  =/  q=(unit move-queued)  (mole |.(;;(move-queued n)))
  ?^  q  q
  =/  old=(unit move-job)  (mole |.(;;(move-job n)))
  ?~(old ~ `[0 u.old])
::  +$  share-move: the wire noun sent to /shares.sig under [/ %noun] when a
::  shared file or folder moves on the host. Kept outside lattice-share-types
::  so stored marks never change.
+$  share-move  [%mov old=path new=path mode=@t]
::  +move-cap: the most move notices waiting at once
++  move-cap  ^-(@ud 2.000)
::  +move-path: `pax` remapped from `old-pre` to `new-pre` when `pax` sits
::  strictly below `old-pre` (a leaf or subpath under it), else ~.
++  move-path
  |=  [old-pre=path new-pre=path pax=path]
  ^-  (unit path)
  =/  n=@ud  (lent old-pre)
  ?.  &((gth (lent pax) n) =(old-pre (scag n pax)))  ~
  `(weld new-pre (slag n pax))
::  +holds-under: filter raw holds `h` to paths strictly under `pre`.
++  holds-under
  |=  [h=holds pre=path]
  ^-  holds
  =/  n=@ud  (lent pre)
  %-  ~(gas by *holds)
  %+  murn  ~(tap by h)
  |=  [s=@p ps=(map path @t)]
  ^-  (unit [@p (map path @t)])
  =/  sub=(map path @t)
    %-  ~(gas by *(map path @t))
    %+  skim  ~(tap by ps)
    |=([p=path *] &((gth (lent p) n) =(pre (scag n p))))
  ?~(sub ~ `[s sub])
::  +holds-moves: what to tell recipients after moving `old-pre` to `new-pre`.
::  `pre` is raw holds under `old-pre` before the move, `post` is raw holds
::  under `new-pre` after the move, and `h1` is full trimmed holds after the
::  move. Items covered by a moved folder both before the move and in trimmed
::  `h1` are dropped from `mov`, so moving a shared folder sends one folder
::  notice instead of one per page. Folders come before pages in `mov`
::  (shallowest first).
++  holds-moves
  |=  [pre=holds post=holds h1=holds old-pre=path new-pre=path]
  ^-  [mov=(list move-job) add=(list [who=@p pax=path mode=@t]) del=(list [who=@p pax=path])]
  =|  mov=(list move-job)
  =|  del=(list [who=@p pax=path])
  =/  ps=(list [s=@p m=(map path @t)])  ~(tap by pre)
  |-  ^-  [mov=(list move-job) add=(list [who=@p pax=path mode=@t]) del=(list [who=@p pax=path])]
  ?^  ps
    =/  s=@p  s.i.ps
    =/  now-ps=(map path @t)  (~(gut by post) s ~)
    =/  trim1=(map path @t)  (~(gut by h1) s ~)
    =/  mdirs=(list [d=path dm=@t])
      %+  murn  ~(tap by m.i.ps)
      |=  [p=path md=@t]
      ^-  (unit [path @t])
      ?.  (dir-key p)  ~
      =/  np=(unit path)  (move-path old-pre new-pre p)
      ?~  np  ~
      ?.  (~(has by now-ps) u.np)  ~
      `[(snip p) md]
    =/  es=(list [old=path md=@t])  ~(tap by m.i.ps)
    |-
    ?~  es  ^$(ps t.ps)
    =/  np=(unit path)  (move-path old-pre new-pre old.i.es)
    ?~  np  $(es t.es)
    =/  nm=(unit @t)  (~(get by now-ps) u.np)
    ?~  nm  $(es t.es, del [[s old.i.es] del])
    =/  own=path  ?~(old.i.es ~ (snip `path`old.i.es))
    =/  cov=?
      ?&  !=(`u.nm (~(get by trim1) u.np))
          %+  lien  mdirs
          |=  [d=path dm=@t]
          ?&  (gth (lent own) (lent d))
              =(d (scag (lent d) own))
              |(=('edit' dm) =('read' md.i.es))
          ==
      ==
    ?:  cov  $(es t.es)
    $(es t.es, mov [[s old.i.es u.np u.nm] mov])
  =/  add=(list [who=@p pax=path mode=@t])
    %-  zing
    %+  turn  ~(tap by post)
    |=  [s=@p m=(map path @t)]
    =/  was-ps=(map path @t)  (~(gut by pre) s ~)
    =/  trim1=(map path @t)  (~(gut by h1) s ~)
    %+  murn  ~(tap by m)
    |=  [new=path md=@t]
    ^-  (unit [@p path @t])
    =/  op=(unit path)  (move-path new-pre old-pre new)
    ?:  &(?=(^ op) (~(has by was-ps) u.op))  ~
    ?.  =(`md (~(get by trim1) new))  ~
    `[s new md]
  =/  mov-ord
    |=  [a=move-job b=move-job]
    ^-  ?
    =/  da=?  (dir-key old.a)
    =/  db=?  (dir-key old.b)
    ?.  =(da db)  da
    ?:  &(da !=((lent old.a) (lent old.b)))
      (lth (lent old.a) (lent old.b))
    (aor a b)
  :*  (sort mov mov-ord)
      (sort add |=([a=[@p path @t] b=[@p path @t]] (aor a b)))
      (sort del |=([a=[@p path] b=[@p path]] (aor a b)))
  ==
::  +item-covered: whether `pax` at `mode` from `host` is already covered by
::  a folder entry in `cur`. A folder covers itself or subfolders via
::  +dir-touch; a page is covered only by a strict ancestor folder at >= mode.
++  item-covered
  |=  [cur=shared host=@p pax=path mode=@t]
  ^-  ?
  ?:  (dir-key pax)
    (dir-touch (dir-cover cur host pax) pax mode)
  ?~  pax  |
  =/  own=path  (snip `path`pax)
  %+  lien  cur
  |=  e=entry
  ?.  &(=(host host.e) (dir-key pax.e))  |
  =/  d=path  (snip pax.e)
  ?&  (lth (lent d) (lent own))
      =(d (scag (lent d) own))
      (gte (mode-rank mode.e) (mode-rank mode))
  ==
::  +move-entry: update a recipient's shared list when `host` moves `old` to
::  `new` at `mode`. Drops `old`. Keeps `new` out when `linked` (one home) or
::  when a folder entry in the list already covers `new` at >= `mode`.
++  move-entry
  |=  [cur=shared host=@p old=path new=path mode=@t now=@da linked=?]
  ^-  shared
  =/  had=?  (lien cur |=(e=entry &(=(host.e host) =(pax.e old))))
  =/  cur1=shared  (del-entry cur host old)
  ?:  linked  cur1
  ?:  (item-covered cur1 host new mode)  cur1
  ?:  &(!had (host-full cur1 host new))  cur1
  (put-entry cur1 [host new mode now])
::  +moved-cap: how many recent host share moves a recipient remembers for
::  following stale open tabs or bookmarks.
++  moved-cap  ^-(@ud 200)
::  +moved-put: record `host`'s move from `old` to `new`, newest first, capped.
++  moved-put
  |=  [mv=(list [[host=@p old=path] new=path]) host=@p old=path new=path]
  ^-  (list [[host=@p old=path] new=path])
  ?:  =(old new)  mv
  =/  rest=(list [[host=@p old=path] new=path])
    (skip mv |=([[h=@p o=path] *] &(=(h host) =(o old))))
  (scag moved-cap `(list [[@p path] path])`[[[host old] new] rest])
::  +moved-resolve: follow recorded moves from `host` for `pax` up to 10 hops.
::  Matches exact paths and also paths under a moved folder (dir-index).
++  moved-resolve
  |=  [mv=(list [[host=@p old=path] new=path]) host=@p pax=path]
  ^-  (unit path)
  =/  cur=path  pax
  =/  hops=@ud  0
  |-  ^-  (unit path)
  ?:  (gte hops 10)  ?:(=(cur pax) ~ `cur)
  =/  step=(unit path)
    =/  l=(list [[h=@p o=path] n=path])  mv
    |-  ^-  (unit path)
    ?~  l  ~
    ?.  =(host h.i.l)  $(l t.l)
    ?:  =(cur o.i.l)  `n.i.l
    ?.  &((dir-key o.i.l) (dir-key n.i.l))  $(l t.l)
    =/  od=path  (snip o.i.l)
    =/  nd=path  (snip n.i.l)
    =/  len=@ud  (lent od)
    ?.  &((gth (lent cur) len) =(od (scag len cur)))  $(l t.l)
    `(weld nd (slag len cur))
  ?~  step  ?:(=(cur pax) ~ `cur)
  ?:  =(u.step cur)  ?:(=(cur pax) ~ `cur)
  $(cur u.step, hops +(hops))
::  +fold-move: move any followed folder on `host` at or under `old` to its
::  new path under `new`, rewriting its stored page keys under the new prefix.
::  If the destination is already followed, drop the moved one to avoid
::  duplicates.
++  fold-move
  |=  [fs=(list fold) host=@p old=path new=path]
  ^-  (list fold)
  ?:  =(old new)  fs
  %+  murn  fs
  |=  f=fold
  ^-  (unit fold)
  ?.  =(host host.f)  `f
  =/  nr=(unit path)
    ?:  =(old rel.f)  `new
    (move-path old new rel.f)
  ?~  nr  `f
  ?^  (fold-get fs host u.nr)  ~
  =/  opre=tape  (weld (trip (spat rel.f)) "/")
  =/  npre=tape  (weld (trip (spat u.nr)) "/")
  =/  olen=@ud  (lent opre)
  =/  rk
    |=  k=@t
    ^-  @t
    =/  t=tape  (trip k)
    ?.  =(opre (scag olen t))  k
    (crip (weld npre (slag olen t)))
  =/  nseen=(map @t @ud)
    %-  ~(gas by *(map @t @ud))
    (turn ~(tap by seen.f) |=([k=@t v=@ud] [(rk k) v]))
  =/  nlate=(map @t title-row)
    %-  ~(gas by *(map @t title-row))
    (turn ~(tap by late.f) |=([k=@t v=title-row] [(rk k) v]))
  `f(rel u.nr, seen nseen, late nlate)
::  +sent-move: update any pending outgoing edit request on `host` at `old`,
::  or strictly under `old` when `old` and `new` are folder dir-indexes.
++  sent-move
  |=  [st=sent host=@p old=path new=path]
  ^-  sent
  ?:  =(old new)  st
  =/  dir=?  &((dir-key old) (dir-key new))
  =/  od=path  ?:(dir (snip old) ~)
  =/  nd=path  ?:(dir (snip new) ~)
  =/  remap
    |=  p=path
    ^-  (unit path)
    ?:  =(p old)  `new
    ?.  dir  ~
    (move-path od nd p)
  :-  %1
  %+  murn  out.st
  |=  o=ask-req
  ^-  (unit ask-req)
  ?.  =(who.o host)  `o
  =/  np=(unit path)  (remap pax.o)
  ?~  np  `o
  ?:  (sent-has st host u.np)  ~
  `o(pax u.np)
--
