::  /lib/lattice-reins-sheets: same-ship Reins Kanban <-> Lattice fods bridge.
::
::  Pure types, path validation, JSON wire codecs for `/sheets` intents and
::  owner `%json` bridge pokes, outbox queue helpers, and fods wrappers.
::  Zero side effects: testable offline via hoon-test-kit.
::
/<  lfs  /lib/lattice-fods.hoon
|%
+$  board-row   board-row:lfs
+$  row-patch   row-patch:lfs
::  /reins-sheets persistent state: hash of last processed `/sheets` fact
::  (so a nexus reload never re-executes a stale create/patch), active
::  watched board page path -> Reins sheetId (`0v...`), and bridge-owned
::  board registry (`boards/<slug>` -> sheetId) for every page created by
::  this bridge.
+$  watch-state  [seen=@uv watches=(map path @t) owned=(map @t @t)]
::  /reins-outbox persistent queue of outbound `%json` pokes from /main.sig
::  to [our %reins], drained by /reins-sheets.sig via `keep:io`.
+$  outbox  [seq=@ud items=(list [id=@ud jon=json])]
++  outbox-cap  256
+$  sheet-snap-item
  [id=@t page=@t name=@t rev=@ud status=@t]
+$  sheet-intent
  $%  [%sheets-snapshot sheets=(list sheet-snap-item)]
      [%create-sheet id=@t page=@t name=@t headers=(list @t)]
      [%patch-sheet id=@t page=@t base=@ud patches=(list row-patch)]
      [%sync-request id=@t page=@t]
      [%unwatch-sheet id=@t page=@t]
  ==
::  +parse-board-path: strictly validate a Reins sheet page path under
::  `boards/<slug>` (safe lowercase slug, 1..64 chars, no traversal or
::  extra segments). Returns `~[/boards <slug>]` or `~`.
++  parse-board-path
  |=  page=@t
  ^-  (unit path)
  =/  t=tape  (trip page)
  ?.  =("boards/" (scag 7 t))  ~
  =/  slug=tape  (slag 7 t)
  =/  n=@ud  (lent slug)
  ?:  |(=(0 n) (gth n 64))  ~
  ::  must start with lowercase ASCII alphanumeric
  =/  c0=@tD  (snag 0 slug)
  ?.  |(&((gte c0 'a') (lte c0 'z')) &((gte c0 '0') (lte c0 '9')))  ~
  ::  every char must be lowercase ASCII [a-z0-9_-]
  ?.  %+  levy  slug
      |=  c=@tD
      ?|  &((gte c 'a') (lte c 'z'))
          &((gte c '0') (lte c '9'))
          =('-' c)
          =('_' c)
      ==
    ~
  `~[%boards `@ta`(crip slug)]
::  +is-board-path: fast check for whether a Lattice page path could be a
::  watched Reins board sheet (`/boards/<slug>`).
++  is-board-path
  |=  pax=path
  ^-  ?
  ?=([%boards @ ~] pax)
::  +board-path-cord: canonical `boards/<slug>` cord for a `/boards/<slug>` path
++  board-path-cord
  |=  pax=path
  ^-  (unit @t)
  ?.  ?=([%boards @ ~] pax)  ~
  `(cat 3 'boards/' i.t.pax)
::  +is-owned-board: returns the owning sheetId iff `pax` was created by
::  the bridge.
++  is-owned-board
  |=  [ws=watch-state pax=path]
  ^-  (unit @t)
  =/  k=(unit @t)  (board-path-cord pax)
  ?~  k  ~
  (~(get by owned.ws) u.k)
::  +is-guarded-board: true iff `pax` is a bridge-owned or watched Reins
::  board page (must be refused for agent-key writes).
++  is-guarded-board
  |=  [ws=watch-state pax=path]
  ^-  ?
  ?.  (is-board-path pax)  |
  |((~(has by watches.ws) pax) ?=(^ (is-owned-board ws pax)))
::  +create-on-existing: pure decision for `create-sheet` when a page
::  already exists at `page`. Returns `%idempotent` iff this bridge owns
::  `page` for the SAME `sid`, else `%conflict` (refuse and never watch).
++  create-on-existing
  |=  [ws=watch-state page=@t sid=@t]
  ^-  ?(%idempotent %conflict)
  ?:  =(`sid (~(get by owned.ws) page))  %idempotent
  %conflict
::  +filter-owned-watches: keep only watched entries whose path is owned
::  by the bridge for the SAME sheetId (never adopt pre-existing pages).
++  filter-owned-watches
  |=  [owned=(map @t @t) watches=(map path @t)]
  ^-  (map path @t)
  %-  malt
  %+  skim  ~(tap by watches)
  |=  [pax=path sid=@t]
  =/  k=(unit @t)  (board-path-cord pax)
  &(?=(^ k) =(`sid (~(get by owned) u.k)))
::  +snapshot-to-watches: derive watched map from `sheets-snapshot`,
::  dropping only `archived` entries (keeping `active` and `error` so an
::  owner fixing a header pushes immediately; unowned/uncreated pages are
::  filtered out by `filter-owned-watches`).
++  snapshot-to-watches
  |=  items=(list sheet-snap-item)
  ^-  (map path @t)
  =|  m=(map path @t)
  |-  ^-  (map path @t)
  ?~  items  m
  =*  it  i.items
  ?:  =('archived' status.it)  $(items t.items)
  =/  pax=(unit path)  (parse-board-path page.it)
  ?~  pax  $(items t.items)
  ?:  =('' id.it)  $(items t.items)
  $(items t.items, m (~(put by m) u.pax id.it))
::  +outbox-prune: drop all entries with id <= `sent` (clamping `sent` to 0
::  if it exceeds `seq.ob`, e.g. after an outbox reset)
++  outbox-prune
  |=  [ob=outbox sent=@ud]
  ^-  outbox
  =?  sent  (gth sent seq.ob)  0
  :-  seq.ob
  (skim items.ob |=([id=@ud *] (gth id sent)))
::  +outbox-push: append one outbound `%json` poke, capping retained history
++  outbox-push
  |=  [ob=outbox jon=json]
  ^-  outbox
  =/  nid=@ud  +(seq.ob)
  =/  all=(list [id=@ud jon=json])  [[nid jon] items.ob]
  [nid (scag outbox-cap all)]
::  +outbox-push-pruned: drop already-delivered entries before appending
++  outbox-push-pruned
  |=  [ob=outbox sent=@ud jon=json]
  ^-  outbox
  (outbox-push (outbox-prune ob sent) jon)
::  +outbox-since: items with id > `last`, oldest first (ascending id),
::  clamping `last` to 0 if it exceeds `seq.ob`
++  outbox-since
  |=  [ob=outbox last=@ud]
  ^-  (list [id=@ud jon=json])
  =?  last  (gth last seq.ob)  0
  %-  flop
  %+  skim  items.ob
  |=([id=@ud *] (gth id last))
::
::  ── JSON helpers & codecs ────────────────────────────────────────────
::
++  j-obj
  |=  j=json
  ^-  (unit (map @t json))
  ?.  ?=([%o *] j)  ~
  `p.j
++  j-str
  |=  [m=(map @t json) k=@t]
  ^-  (unit @t)
  =/  v=(unit json)  (~(get by m) k)
  ?~  v  ~
  ?.  ?=([%s *] u.v)  ~
  `p.u.v
++  j-ud
  |=  [m=(map @t json) k=@t]
  ^-  (unit @ud)
  =/  v=(unit json)  (~(get by m) k)
  ?~  v  ~
  ?.  ?=([%n *] u.v)  ~
  (rush p.u.v dem)
++  de-snap-item
  |=  j=json
  ^-  (unit sheet-snap-item)
  =/  om  (j-obj j)
  ?~  om  ~
  =/  id  (j-str u.om 'sheetId')
  =/  pg  (j-str u.om 'page')
  ?:  |(?=(~ id) ?=(~ pg))  ~
  =/  nm=@t  (fall (j-str u.om 'name') '')
  =/  rv=@ud  (fall (j-ud u.om 'rev') 0)
  =/  st=@t  (fall (j-str u.om 'status') 'active')
  `[u.id u.pg nm rv st]
++  de-row-patch
  |=  j=json
  ^-  (unit row-patch)
  =/  om  (j-obj j)
  ?~  om  ~
  =/  rw  (j-ud u.om 'row')
  =/  cj  (~(get by u.om) 'cells')
  ?:  |(?=(~ rw) ?=(~ cj))  ~
  ?.  ?=([%o *] u.cj)  ~
  =/  entries=(list [@t json])  ~(tap by p.u.cj)
  =|  cells=(map @t @t)
  |-  ^-  (unit row-patch)
  ?~  entries  `[u.rw cells]
  ?.  ?=([%s *] +.i.entries)  $(entries t.entries)
  $(entries t.entries, cells (~(put by cells) -.i.entries p.+.i.entries))
::  +de-sheet-intent: decode one `/sheets` `%json` fact from %reins
++  de-sheet-intent
  |=  j=json
  ^-  (unit sheet-intent)
  =/  om  (j-obj j)
  ?~  om  ~
  =/  ty  (j-str u.om 'type')
  ?~  ty  ~
  ?:  =('sheets-snapshot' u.ty)
    =/  sj  (~(get by u.om) 'sheets')
    ?~  sj  ~
    ?.  ?=([%a *] u.sj)  ~
    `[%sheets-snapshot (murn p.u.sj de-snap-item)]
  ?:  =('create-sheet' u.ty)
    =/  id  (j-str u.om 'sheetId')
    =/  pg  (j-str u.om 'page')
    ?:  |(?=(~ id) ?=(~ pg))  ~
    =/  nm=@t  (fall (j-str u.om 'name') '')
    =/  hs=(list @t)
      =/  hj  (~(get by u.om) 'headers')
      ?~  hj  ~
      ?.  ?=([%a *] u.hj)  ~
      (murn p.u.hj |=(x=json ^-((unit @t) ?.(?=([%s *] x) ~ `p.x))))
    `[%create-sheet u.id u.pg nm hs]
  ?:  =('patch-sheet' u.ty)
    =/  id  (j-str u.om 'sheetId')
    =/  pg  (j-str u.om 'page')
    =/  br  (j-ud u.om 'baseRev')
    =/  pj  (~(get by u.om) 'patches')
    ?:  |(?=(~ id) ?=(~ pg) ?=(~ br) ?=(~ pj))  ~
    ?.  ?=([%a *] u.pj)  ~
    `[%patch-sheet u.id u.pg u.br (murn p.u.pj de-row-patch)]
  ?:  =('sync-request' u.ty)
    =/  id  (j-str u.om 'sheetId')
    =/  pg  (j-str u.om 'page')
    ?:  |(?=(~ id) ?=(~ pg))  ~
    `[%sync-request u.id u.pg]
  ?:  =('unwatch-sheet' u.ty)
    =/  id  (j-str u.om 'sheetId')
    =/  pg  (j-str u.om 'page')
    ?:  |(?=(~ id) ?=(~ pg))  ~
    `[%unwatch-sheet u.id u.pg]
  ~
::  +de-sheet-intents: decode a single `/sheets` intent OR a `batch`
::  envelope (`{"type":"batch","items":[...]}`) into an ordered list of
::  intents (handles multi-sheet sync/patch waves in one Gall event).
++  de-sheet-intents
  |=  j=json
  ^-  (list sheet-intent)
  =/  om  (j-obj j)
  ?~  om  ~
  =/  ty  (j-str u.om 'type')
  ?~  ty  ~
  ?:  =('batch' u.ty)
    =/  ij  (~(get by u.om) 'items')
    ?~  ij  ~
    ?.  ?=([%a *] u.ij)  ~
    (murn p.u.ij de-sheet-intent)
  =/  one=(unit sheet-intent)  (de-sheet-intent j)
  ?~(one ~ ~[u.one])
::  +en-board-row: encode one parsed `board-row` as JSON
++  en-board-row
  |=  r=board-row
  ^-  json
  %-  pairs:enjs:format
  :~  ['row' (numb:enjs:format row.r)]
      ['id' s+id.r]
      ['ready' s+ready.r]
      ['status' s+status.r]
      ['project' s+project.r]
      ['title' s+title.r]
      ['spec' s+spec.r]
      ['priority' s+priority.r]
      ['notes' s+notes.r]
  ==
++  en-bridge-created
  |=  [sid=@t page=@t rev=@ud]
  ^-  json
  %-  pairs:enjs:format
  :~  ['bridge' s+'created']
      ['sheetId' s+sid]
      ['page' s+page]
      ['rev' (numb:enjs:format rev)]
  ==
++  en-bridge-error
  |=  [sid=@t detail=@t]
  ^-  json
  %-  pairs:enjs:format
  :~  ['bridge' s+'error']
      ['sheetId' s+sid]
      ['detail' s+detail]
  ==
++  en-bridge-rows
  |=  [sid=@t rev=@ud rows=(list board-row)]
  ^-  json
  %-  pairs:enjs:format
  :~  ['bridge' s+'rows']
      ['sheetId' s+sid]
      ['rev' (numb:enjs:format rev)]
      ['rows' a+(turn rows en-board-row)]
  ==
++  en-bridge-patched
  |=  [sid=@t rev=@ud]
  ^-  json
  %-  pairs:enjs:format
  :~  ['bridge' s+'patched']
      ['sheetId' s+sid]
      ['rev' (numb:enjs:format rev)]
  ==
++  en-bridge-stale
  |=  [sid=@t rev=@ud rows=(list board-row)]
  ^-  json
  %-  pairs:enjs:format
  :~  ['bridge' s+'stale']
      ['sheetId' s+sid]
      ['rev' (numb:enjs:format rev)]
      ['rows' a+(turn rows en-board-row)]
  ==
::  fods wrappers
++  make-board-fods   fods-board-template:lfs
++  read-board-rows   fods-read-board:lfs
++  patch-board-fods  fods-patch-board:lfs
--
