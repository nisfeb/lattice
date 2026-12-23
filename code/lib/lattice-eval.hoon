::  /lib/lattice-eval, molds for the programmable-page evaluator
::  (docs/platform.md, build step 2).
::
::  A page is a directory under /page/<name>/ holding:
::    code    hoon source of a gate (cord). The evaluator compiles and runs it
::    data    the page's current value (any noun, the gate's product)
::    cmd     the command inbox ($eval-cmd). seq bumps so repeats fire waves
::    deps    declared dependencies ((list path), file paths, absolute)
::    err     last compile/run failure rendered as text ('' = healthy)
::
::  The gate's sample (built as a typed vase by the evaluator):
::    [cmd=(unit @t) dat=(unit *) now=@da deps=(list [path *])]
::  The gate's product:
::    [dat=(unit *) dep=(list path)]
::  ~ dat means "no change". dep is the FULL dependency list each run.
::
/<  *   /lib/lattice-eval-types.hoon
/<  ft  /lib/lattice-forum-types.hoon
/<  ll   /lib/lattice-link.hoon
/<  ls   /lib/lattice-share.hoon
/<  lpw  /lib/lattice-paywall.hoon
/<  lrs  /lib/lattice-reins-sheets.hoon
|%
::  +$  eval-action: page writes poked at the writer fiber (main.sig).
::
+$  eval-action
  $%  [%make pax=path src=@t]           ::  create a page / replace its code
      ::  +make, for a copy of a page a peer may have written (a move, a
      ::  conflict copy). The copy keeps the original's peer-written mark.
      [%make-marked pax=path src=@t]
      ::  +make, by one writer (a window's session id, a key), noted
      ::  beside the page (+note-writer) so the history prune coalesces only one
      ::  writer's run (+coalesce-victim). base: when set, the rev the
      ::  writer edited from (0 included), checked again here in the
      ::  writer, so a save that raced another past the route's check is
      ::  not written over it. A page gone since has moved past it too.
      ::  ~ claims nothing.
      [%make-by pax=path src=@t who=@t base=(unit @ud)]
      ::  +make-by with an explicit operation tag ('create', 'save',
      ::  'conflict-save', 'link-rewrite', etc.) recorded beside the writer.
      [%make-by-op pax=path src=@t who=@t op=@t base=(unit @ud)]
      ::  a receiver's atomic save of a shared page, from /page-edit.sig.
      ::  who comes from the transport; the writer checks edit permission
      ::  and base rev atomically before writing, records attribution, and
      ::  answers the receiver's /page-edit.sig with %res for `rid`.
      [%peer-page-save pax=path src=@t base=@ud who=@p rid=@ta rbase=path]
      ::  atomically rewrite incoming wikilinks and internal /apps/lattice/app
      ::  links across prose pages and live memories after a page/folder move,
      ::  storing [pages=@ud memories=@ud] at /move-rewrite/<rid>.
      [%rewrite-links rid=@ta from=path to=path]
      ::  +make or +make-marked, for a page a move copies to pax from
      ::  under `from`, where its source hashed to `had`. Not written
      ::  when pax holds a page that an earlier run of the same move
      ::  copied from that same text.
      [%move-make pax=path src=@t marked=? from=path had=@uv]
      ::  atomic single-page move in one writer transaction: copy state,
      ::  write page, carry history and comments, delete source, move grants,
      ::  apply display names, record move, optional husk prune and link rewrite.
      [%move-single from=path to=path dacts=(list [pax=path name=@t]) prune=? rid=(unit @ta)]
      ::  a multi-page move's final step in one writer transaction: late-save
      ::  catch-up (+del-from), carry history and comments, folder dir-indexes,
      ::  source delete, share grant move, display names, record move, optional
      ::  husk prune and incoming-link rewrite.
      [%move-finish from=path to=path seen=(map path @uv) gdirs=(list path) pre=holds:ls dacts=(list [pax=path name=@t]) prune=? rid=(unit @ta)]
      ::  +make-by with no base, for a page that must not exist yet (a
      ::  create-only save). Checked here in the writer, so of two
      ::  creates of one name the second leaves the first as it is.
      [%make-new pax=path src=@t who=@t]
      ::  N pages in ONE writer transaction. An upload used to be one HTTP
      ::  request (and one poke) per file, and every request pays the pier's
      ::  ~0.5s floor serially. A 20-file drop was ~20 round-trips of pure
      ::  overhead. Same per-page work, paid once.
      [%make-many pages=(list [pax=path src=@t])]
      [%make-many-by who=@t pages=(list [pax=path src=@t])]
      [%cmd pax=path txt=@t bud=@ud]    ::  send a command (bud = poke budget)
      ::  delete the page or folder at pax, and everything under it
      [%del pax=path]
      ::  delete the page at pax and leave what is under it, where +del
      ::  takes that too. A folder, or a page with nothing under it,
      ::  goes as +del.
      [%del-page pax=path]
      ::  a move's last step: the source `from` goes, as %del, once every
      ::  page under it whose code is not the one the move copied (`seen`,
      ::  the sham of each page's code by its path under `from`) is copied
      ::  again to `to`. In the writer, so no save into the source can land
      ::  between that check and the delete, however long the move took.
      [%del-from from=path to=path seen=(map path @uv)]
      ::  a move's state, copied from the pages and folders at or under
      ::  `from` to the same places under `to`: before the pages are made
      ::  there, each one's evaluator data and its comment, comet and form
      ::  flags (%carry-state); after, each page's revision history, its
      ::  comments, held comments and inbox items (%carry)
      [%carry-state from=path to=path]
      [%carry from=path to=path]
      [%share pax=path mode=share-mode] ::  set a page's sharing preset
      [%share-tree pax=path mode=share-mode] ::  set every page under pax
      ::  set (%private clears) the share setting of the FOLDER at pax,
      ::  which every page under it with none of its own takes
      [%share-dir pax=path mode=share-mode]
      ::  drop the page at pax's own share setting, so it takes its folder's
      [%share-clear pax=path]
      ::  write the `dir-index` of the folder at pax and each folder under it:
      ::  its pages' titles and times, for ships and groups granted it
      [%dir-index pax=path]
      ::  the folder at pax is shared with group `gname` (a ship's own group
      ::  for a ship) for `mode`: noted in its `share-grants`, so pages
      ::  added or moved in later are granted too (+grant-new)
      [%folder-grant pax=path gname=@t mode=@t]
      ::  the folder at pax is no longer shared with group `gname`: it
      ::  leaves the folder's `share-grants`, so pages added later stay
      ::  private (+unshare-folder takes back what it granted)
      [%folder-ungrant pax=path gname=@t]
      ::  the share notices a grant or a revoke owes (+tell-holds): each
      ::  ship told of each page it now reads (`add`) or reads no more
      [%share-tell add=(list [who=@p pax=path mode=@t]) del=(list [who=@p pax=path])]
      ::  the page at pax is granted to group `gname` by hand for `mode`
      ::  ('' none): noted in its `own-grants`, so a folder unshared or
      ::  a move out leaves it that grant (+ungrant)
      [%grant-own pax=path gname=@t mode=@t]
      ::  re-grow every published page and the index (+pub-regrow), in
      ::  the writer so no save interleaves with its revision list
      [%pub-regrow ~]
      ::  unpublish the page or folder at pub key `key` (the legacy POST
      ::  /delete), in the writer as a job like %del
      [%unpub key=@t]
      [%mkdir pax=path]                 ::  create an (empty) folder at pax
      ::  set ('' clears) the display name of a page or folder. Stored ONLY
      ::  when the typed name was not a valid path segment; a valid name is
      ::  its own display name and gets no grub.
      [%dname pax=path name=@t]
      [%tmpl-save from=path name=@tas]  ::  save page-tree `from` as template `name`
      [%tmpl-del name=@tas]             ::  delete template `name`
      [%comments pax=path on=?]         ::  turn comments on/off at pax (page or folder)
      ::  set the comet mode at pax (open, held, off; +comet-gate:lattice-share)
      [%comet-mode pax=path mode=@tas]
      ::  approve (ok=&) or reject a held comet comment on page pax
      [%comet-pending pax=path id=@ta ok=?]
      [%forms pax=path on=? cap=@ud gap=@dr]  ::  public forms: on/off + limits
      [%form-hit pax=path now=@da]      ::  record one accepted submission
      [%form-reset pax=path]            ::  zero a page's submission counter
      [%page-sensitive pax=path on=?]   ::  mark/unmark a page (or folder) sensitive
      [%legacy-seen imported=@ud]       ::  retired %lattice agent dealt with
      [%legacy-pages rels=(list path)]  ::  page rels this migration triggered
      ::  one forum action by `src`. The writer is the only place a forum
      ::  board is written. A board-level action (create/delete board, set
      ::  role/public/prune, edit info) is refused unless src is our.
      [%forum src=@p act=action:ft]
      ::  a refusal note a HOST sent back about one of our cross-ship posts,
      ::  stored under /forum/notes. Routed through the writer so the forum
      ::  inbox fiber (/forum.sig) never writes /forum itself: /main.sig is
      ::  the single writer of the whole /forum tree.
      [%forum-note-store host=@p payload=*]
      ::  a ban's cleanup: every post, comment and vote of `who` and its
      ::  moons (every comet for +all-comets:ls) off every board we host
      [%forum-cull who=@p]
      ::  the owner clears every stored refusal note (frees the 100-note cap).
      [%forum-notes-clear ~]
      ::  the owner read activity items (lib/lattice-notify): these ids, or
      ::  every item so far when ids is empty
      [%notify-read ids=(list @ta)]
      ::  the owner turns comet posting on or off for one board, and the
      ::  published list of boards that take comet posts follows
      [%forum-comets name=@ta on=?]
      ::  write a link (/lib/lattice-link) at /page/<pax>/link, making its
      ::  dir. Through the writer like every page-tree write, so it lands
      ::  in order with a move's mkdirs and bumps the change beacon.
      [%link-put pax=path =link:ll]
      ::  a NEW link at pax (/link-make, a move's copy): as %link-put, but
      ::  refused in the writer when a page, a folder or a link is already
      ::  there, so two makes, or a make and a page save, racing for one
      ::  name never leave a page and a link at it. %link-put itself only
      ::  rewrites a link still there.
      [%link-new pax=path =link:ll]
      ::  rebuild one page's public comment thread (+put-pub-thread), or
      ::  every page's: in the writer, the one writer of /pub/threads, so
      ::  the comment inbox and the owner's routes never race its rows
      [%pub-thread page=path]
      [%pub-threads ~]
      ::  the orrery journal mirror's page `name` (/journal/<name>) for
      ::  orrery's record at `at`, whose brief is `fresh`. In the writer,
      ::  so its read of the page and its write are one step no save can
      ::  land between (+journal-put)
      [%journal-put name=@ta at=@t fresh=@t]
      ::  the orrery map mirror's body for orrery/map (+map-body:lo, already
      ::  through +gj-check), made from the version `doc` of orrery's
      ::  map.json. In the writer, so the read of each page and its write
      ::  are one step (+map-put)
      [%map-put body=@t doc=[@ud @da]]
      ::  after a move of `from` to `to`, its whole path under a new one,
      ::  the folders above `from` it left empty go (+move-husks): each is
      ::  checked and deleted in one writer step, so no save into it lands
      ::  between them (+prune-husks)
      [%prune-husks from=path to=path]
      ::  a live read of the link at /page/<pax> naming `rpax` on `host`:
      ::  `got` its [kind body rev], ~ when it failed. Applied in the writer
      ::  only while that same link is still there, so a read that finishes
      ::  after a move or delete never brings it back.
      [%link-seen pax=path host=@p rpax=path got=(unit [kind=@ta body=@t rev=@ud])]
      ::  serialized ACL writes on /ug/*, /banned, and /forum/members/*:
      ::  routed through /main.sig so HTTP handlers never race each other or
      ::  writer revocations (+sens-revoke, +grant-new, +revoke-folder-grants).
      ::  Each request-bound action stores its outcome in /acl-res under rid.
      ::  `sens` in a share is the count of sensitive memories the owner
      ::  confirmed. A %know share whose count, taken again in the writer,
      ::  is above 0 and not `sens` grants nothing and stores [%sens n].
      ::  A page share passes 0 and is not counted.
      [%acl-ban rid=@ta who=@p]
      [%acl-unban rid=@ta who=@p]
      [%acl-forum-member rid=@ta nom=@ta who=@p add=?]
      [%acl-group-save rid=@ta gname=@t who=(set @p) pkp=(list path) mkp=(list path) v2=?]
      [%acl-group-del rid=@ta gname=@t]
      [%acl-share-page rid=@ta sk=share-kind:ls shp=@p mode=@t pax=path sens=@ud]
      [%acl-share-folder rid=@ta sk=share-kind:ls gname=@t who=(set @p) mode=@t pax=path tell=? sens=@ud]
      [%acl-unshare-file rid=@ta sk=share-kind:ls shp=@p pax=path]
      ::  the item at pax granted to the existing group `gname` for
      ::  `mode`, its members told (+share-item-do)
      [%acl-share-item rid=@ta sk=share-kind:ls gname=@t mode=@t pax=path sens=@ud]
      ::  group `gname` loses the item (dir |) or the folder (dir &) at
      ::  pax, as %acl-unshare-file takes one from a ship
      [%acl-unshare-item rid=@ta sk=share-kind:ls gname=@t dir=? pax=path]
      [%acl-move-grants sk=share-kind:ls from=path to=(unit path) own=?]
      [%acl-move-share sk=share-kind:ls from=path to=path pre=holds:ls]
      ::  Bitcoin paywall mutations serialized through the writer:
      ::  per-page paywall config, atomic checkout slot reservation, pending
      ::  invoice recording/cleanup, and idempotent unlock recording.
      [%paywall-set pax=path cfg=paywall-cfg:lpw]
      [%paywall-reserve tok=@ta pen=pending-pay:lpw]
      [%paywall-pending tok=@ta pen=pending-pay:lpw]
      [%paywall-pending-paid tok=@ta]
      [%paywall-pending-drop tok=@ta]
      [%paywall-unlock pax=path pid=@uv code=@uv amount=@ud cur=currency:lpw tok=(unit @ta)]
      [%paywall-repub-stubs ~]
      ::  same-ship Reins Kanban <-> Lattice fods sheet bridge (/reins-sheets.sig).
      ::  All watch-map, create, sync, and optimistic-CAS patch operations
      ::  serialize through /main.sig so revision checks and writes are atomic.
      [%reins-sheets-set seen=@uv watches=(map path @t)]
      [%reins-sheet-create seen=@uv sid=@t page=@t name=@t headers=(list @t)]
      [%reins-sheet-patch seen=@uv sid=@t page=@t base=@ud patches=(list row-patch:lrs)]
      [%reins-sheet-sync seen=@uv sid=@t page=@t]
      [%reins-sheet-unwatch seen=@uv sid=@t page=@t]
      [%reins-sheet-batch seen=@uv items=(list sheet-intent:lrs)]
  ==
--
