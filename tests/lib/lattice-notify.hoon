::  Unit tests for /lib/lattice-notify: the held listing across pages and the
::  activity store (recording, read state, cap, reply targets).
::  Run with:  -test /=grubbery=/tests/lib/lattice-notify ~
::
/+  *test, ln=lattice-notify, lc=lattice-comment, ft=lattice-forum-types
|%
++  our  ~zod
++  pla  ~sampel-palnet
++  nec  ~nec
++  com  `@p`(add (bex 64) 12.345)
++  t1   ~2026.11.4..10.00.00
++  t2   ~2026.11.4..11.00.00
++  t3   ~2026.11.4..12.00.00
++  ids
  |=  l=(list [id=@ta i=item:ln])
  ^-  (list @ta)
  (turn l head)
++  it
  |=  [w=@da b=@t]
  ^-  item:ln
  (make:ln %comment w pla our 'notes/a' 0 '' b)
++  row
  |=  i=item:ln
  ^-  [id=@ta i=item:ln]
  [(item-id:ln i) i]
::  held: comments held on several pages list as one, newest first
++  test-held-across-pages-newest-first
  =/  held=(list [pax=path id=@ta c=comment:lc])
    :~  [/a %x [com t1 'one']]
        [/b/c %y [com t3 'three']]
        [/a %z [com t2 'two']]
    ==
  %+  expect-eq  !>(`(list @ta)`~[%y %z %x])
  !>((turn (held-sorted:ln held) |=([* id=@ta *] id)))
++  test-held-empty
  %+  expect-eq  !>(~)
  !>((held-sorted:ln ~))
::  recording: an item keeps its kind, author and clipped body
++  test-make-clips-body
  =/  long=@t  (crip (reap 1.000 'a'))
  =/  i=item:ln  (make:ln %reply t1 nec our 'main' 3 'Title' long)
  ;:  weld
    (expect-eq !>(%reply) !>(kind.i))
    (expect-eq !>(body-cap:ln) !>((met 3 body.i)))
    (expect-eq !>(3) !>(post.i))
  ==
::  the id is by content: the same item twice is one grub
++  test-item-id-stable
  %+  expect-eq  !>((item-id:ln (it t1 'hi')))
  !>((item-id:ln (it t1 'hi')))
::  read state: nothing read at first, then one by id, then all by mark
++  test-unread-by-id-and-mark
  =/  items=(list [id=@ta i=item:ln])  ~[(row (it t1 'a')) (row (it t2 'b')) (row (it t3 'c'))]
  =/  s0=seen:ln  [%1 *@da ~]
  =/  s1=seen:ln  (mark-ids:ln s0 ~[id:(row (it t2 'b'))] (sy (ids items)))
  =/  s2=seen:ln  (mark-all:ln t3)
  ;:  weld
    (expect-eq !>(3) !>((unread:ln s0 items)))
    (expect-eq !>(2) !>((unread:ln s1 items)))
    (expect-eq !>(0) !>((unread:ln s2 items)))
  ==
::  an item newer than the mark is unread again
++  test-new-after-mark-unread
  =/  items=(list [id=@ta i=item:ln])  ~[(row (it t1 'a')) (row (it t3 'c'))]
  %+  expect-eq  !>(1)
  !>((unread:ln (mark-all:ln t2) items))
::  the read set drops ids of items no longer stored
++  test-mark-ids-prunes
  =/  s=seen:ln  (mark-ids:ln [%1 *@da (sy ~[%gone])] ~[%a] (sy ~[%a %b]))
  %+  expect-eq  !>((sy ~[%a]))
  !>(ids.s)
::  newest first, and the cap culls the oldest
++  test-newest-first
  =/  items=(list [id=@ta i=item:ln])  ~[(row (it t1 'a')) (row (it t3 'c')) (row (it t2 'b'))]
  %+  expect-eq  !>(~[t3 t2 t1])
  !>((turn (newest-first:ln items) |=([* i=item:ln] when.i)))
::  an item from source `n` (a ship of its own), at t1 plus n seconds
++  from
  |=  [n=@ud src=@p]
  ^-  item:ln
  (make:ln %comment (add t1 (mul n ~s1)) src our 'notes/a' 0 '' 'x')
++  test-overflow-oldest
  =/  items=(list [id=@ta i=item:ln])
    %+  turn  (gulf 1 (add item-cap:ln 2))
    |=(n=@ud (row (from n `@p`(add 256 n))))
  =/  gone=(list @ta)  (overflow:ln items)
  ;:  weld
    (expect-eq !>(2) !>((lent gone)))
    (expect-eq !>(id:(row (from 1 `@p`257))) !>((rear gone)))
  ==
::  one source flooding the store loses its own oldest, never another's
++  test-overflow-per-source
  =/  flood=(list [id=@ta i=item:ln])
    (turn (gulf 1 (add item-cap:ln 10)) |=(n=@ud (row (from (add 10 n) nec))))
  =/  others=(list [id=@ta i=item:ln])
    ~[(row (from 1 pla)) (row (from 2 ~bus))]
  =/  gone=(set @ta)  (silt (overflow:ln (weld others flood)))
  ;:  weld
    (expect-eq !>(%.n) !>((~(has in gone) id:(row (from 1 pla)))))
    (expect-eq !>(%.n) !>((~(has in gone) id:(row (from 2 ~bus)))))
    (expect-eq !>((sub (add item-cap:ln 10) source-cap:ln)) !>(~(wyt in gone)))
    ::  the flood's newest stay
    %+  expect-eq  !>(%.n)
    !>((~(has in gone) id:(row (from (add 10 (add item-cap:ln 10)) nec))))
  ==
::  a remote reply is its host's, whoever it names
++  test-source-of-remote
  =/  r=item:ln  (make:ln %remote t1 pla nec 'b' 1 '' 'x')
  ;:  weld
    (expect-eq !>(nec) !>((source-of:ln r)))
    (expect-eq !>(pla) !>((source-of:ln (it t1 'a'))))
  ==
::  a reply note goes only to a ship that may read the board now
++  test-reply-tell-ok
  =/  mem=(set @p)  (sy ~[pla])
  ;:  weld
    ::  a public board: anyone not banned
    (expect !>((reply-tell-ok:ln & ~ | nec)))
    (expect !>(!(reply-tell-ok:ln & ~ & nec)))
    ::  a private board: only a ship its group holds
    (expect !>((reply-tell-ok:ln | mem | pla)))
    (expect !>(!(reply-tell-ok:ln | mem | nec)))
    (expect !>(!(reply-tell-ok:ln | ~ | pla)))
    ::  and never a banned one, member or not
    (expect !>(!(reply-tell-ok:ln | mem & pla)))
  ==
::  a refusal note is cut to size before it is stored
++  test-refusal-clips
  =/  long=@t  (crip (reap 100.000 'r'))
  ;:  weld
    (expect-eq !>(`[%main 'no']) !>((refusal:ln %main 'no')))
    ::  the reason is clipped to +body-cap
    (expect-eq !>(`body-cap:ln) !>((bind (refusal:ln %main long) |=([@ r=@t] (met 3 r)))))
    ::  the board is cut to +board-cap, and must read as a board name
    (expect-eq !>(`board-cap:ln) !>((bind (refusal:ln (crip (reap 5.000 'b')) 'x') |=([b=@ @] (met 3 b)))))
    (expect-eq !>(~) !>((refusal:ln 'Not A Board' 'x')))
    (expect-eq !>(~) !>((refusal:ln '' 'x')))
    (expect-eq !>(~) !>((refusal:ln (crip (reap 5.000 'B')) 'x')))
  ==
::  the note store is full at +notes-cap, or at +notes-family-cap from
::  one family
++  test-notes-full
  =/  fam=@  pla
  ;:  weld
    (expect !>(!(notes-full:ln ~ fam)))
    (expect !>(!(notes-full:ln (reap (dec notes-family-cap:ln) fam) fam)))
    (expect !>((notes-full:ln (reap notes-family-cap:ln fam) fam)))
    ::  another family still files while one is at its cap
    (expect !>(!(notes-full:ln (reap notes-family-cap:ln fam) `@`nec)))
    ::  and no one does once the store is full
    (expect !>((notes-full:ln (turn (gulf 1 notes-cap:ln) |=(i=@ud i)) `@`nec)))
    (expect !>(!(notes-full:ln (turn (gulf 2 notes-cap:ln) |=(i=@ud i)) `@`nec)))
  ==
::  the note gate: note-cap an hour per sender, then held and counted,
::  and free again once the window passes
++  test-note-gate-cap
  =/  h=note-hits:ln  ~
  =/  n=@ud  0
  |-
  ?.  =(n note-cap:ln)
    =/  g  (note-gate:ln h nec (add t1 (mul n ~s1)))
    ?.  ok.g  (expect-eq !>(%.y) !>(ok.g))
    $(n +(n), h hits.g)
  =/  over  (note-gate:ln h nec (add t1 ~m30))
  =/  over2  (note-gate:ln hits.over nec (add t1 ~m31))
  =/  other  (note-gate:ln hits.over2 pla (add t1 ~m31))
  =/  later  (note-gate:ln hits.over2 nec (add t1 ~h2))
  ;:  weld
    (expect-eq !>([%.n 1]) !>([ok.over over.over]))
    (expect-eq !>([%.n 2]) !>([ok.over2 over.over2]))
    (expect-eq !>(%.y) !>(ok.other))
    (expect-eq !>([%.y 0]) !>([ok.later over.later]))
    ::  a sender with nothing in the window is dropped from the state
    (expect-eq !>(~[nec]) !>(~(tap in ~(key by hits.later))))
  ==
::  the held count is one item per sender, found again by +flood-ids
++  test-flood-item
  =/  f=item:ln  (flood-item:ln t2 nec %b 3 7)
  =/  items=(list [id=@ta i=item:ln])
    ~[(row f) (row (make:ln %remote t1 pla nec 'b' 3 'Post' 'x')) (row (it t1 'a'))]
  ;:  weld
    (expect-eq !>(~[(item-id:ln f)]) !>((flood-ids:ln items nec)))
    (expect-eq !>(~) !>((flood-ids:ln items pla)))
    %+  expect-eq  !>('7 notes from ~nec held back: it sent more than 30 in an hour')
    !>(body.f)
  ==
++  test-overflow-none-under-cap
  %+  expect-eq  !>(~)
  !>((overflow:ln ~[(row (it t1 'a'))]))
::  reply targets: a top-level comment concerns the post's author
++  brd
  ^-  board:ft
  =/  p=post:ft  [1 our 'Hello' ~ `'body' t1 ~ ~ 1]
  =/  c=comment:ft  [0 ~ pla 'first' t2 ~ ~]
  :*  [%main 'Main' '' our t1 %poster &]
      ~
      2
      (my ~[[1 p]])
      (my ~[[1 (my ~[[0 c]])]])
      (my ~[[1 1]])
      ~
      ''
      ~
      ~
  ==
++  test-reply-to-post
  %+  expect-eq  !>((sy ~[our]))
  !>((reply-targets:ln brd 1 ~ nec))
::  a reply under a comment concerns its author and the post's
++  test-reply-to-comment
  %+  expect-eq  !>((sy ~[our pla]))
  !>((reply-targets:ln brd 1 `0 nec))
::  never the replier itself
++  test-reply-not-self
  ;:  weld
    (expect-eq !>(~) !>((reply-targets:ln brd 1 ~ our)))
    (expect-eq !>((sy ~[our])) !>((reply-targets:ln brd 1 `0 pla)))
  ==
::  a post that is gone has no one to tell
++  test-reply-no-post
  %+  expect-eq  !>(~)
  !>((reply-targets:ln brd 9 ~ nec))
++  test-post-title
  ;:  weld
    (expect-eq !>('Hello') !>((post-title:ln brd 1)))
    (expect-eq !>('') !>((post-title:ln brd 9)))
  ==
::  an older build molds a note as [board reason] and must drop a reply
++  test-reply-note-old-mold-drops
  =/  n=reply-note:ln  [%reply-1 %main 1 'Hello' nec 'hi']
  %+  expect-eq  !>(~)
  !>((mole |.(;;([@tas @t] n))))
::  a followed folder's new pages: one item, its count and folder in the title
++  test-folder-item-title
  =/  i=item:ln  (folder-item:ln t1 pla /docs/notes 3)
  =/  o=item:ln  (folder-item:ln t1 pla /docs 1)
  ;:  weld
    (expect-eq !>(%folder) !>(kind.i))
    (expect-eq !>(pla) !>(who.i))
    (expect-eq !>(pla) !>(host.i))
    (expect-eq !>('/docs/notes') !>(where.i))
    (expect-eq !>(3) !>(post.i))
    (expect-eq !>('3 new pages in /docs/notes from ~sampel-palnet') !>(title.i))
    (expect-eq !>('1 new page in /docs from ~sampel-palnet') !>(title.o))
  ==
::  +folder-ids finds a folder's items only, not another folder's, another
::  host's, or another kind
++  test-folder-ids-per-folder
  =/  a=item:ln  (folder-item:ln t1 pla /docs 2)
  =/  items=(list [id=@ta i=item:ln])
    :~  (row a)
        (row (folder-item:ln t1 pla /other 1))
        (row (folder-item:ln t1 nec /docs 1))
        (row (make:ln %comment t1 pla pla '/docs' 0 '' 'x'))
    ==
  %+  expect-eq  !>(~[(item-id:ln a)])
  !>((folder-ids:ln items pla /docs))
::  coalescing: pages arriving over two reads leave one unread item with the
::  latest count, and marking the folder's ids read clears it
++  test-folder-coalesces-and-reads
  =/  r1=(list [id=@ta i=item:ln])  ~[(row (folder-item:ln t1 pla /docs 2))]
  =/  gone=(set @ta)  (sy (folder-ids:ln r1 pla /docs))
  =/  r2=(list [id=@ta i=item:ln])
    :-  (row (folder-item:ln t2 pla /docs 5))
    (skip r1 |=([id=@ta *] (~(has in gone) id)))
  =/  s0=seen:ln  (mark-all:ln t1)
  =/  s1=seen:ln  (mark-ids:ln s0 (folder-ids:ln r2 pla /docs) (sy (ids r2)))
  ;:  weld
    (expect-eq !>(1) !>((lent r2)))
    (expect-eq !>(5) !>(post.i:(snag 0 r2)))
    (expect-eq !>(1) !>((unread:ln s0 r2)))
    (expect-eq !>(0) !>((unread:ln s1 r2)))
  ==
::  +move-items: our page's comment items follow it, a page under it
::  too, and nothing else moves
++  test-move-items
  =/  t0  ~2026.1.1
  =/  c1  (make:ln %comment t0 ~bus ~zod 'a/b' 0 '' 'hi')
  =/  c2  (make:ln %comment t0 ~bus ~zod 'a/b/c' 0 '' 'hi')
  =/  c3  (make:ln %comment t0 ~bus ~zod 'a/bc' 0 '' 'hi')
  =/  c4  (make:ln %comment t0 ~bus ~nec 'a/b' 0 '' 'hi')
  =/  r1  (make:ln %reply t0 ~bus ~zod 'a/b' 1 '' 'hi')
  =/  got  (move-items:ln ~[[%x1 c1] [%x2 c2] [%x3 c3] [%x4 c4] [%x5 r1]] ~zod 'a/b' 'd')
  %+  expect-eq
    !>(`(list [@ta item:ln])`~[[%x1 c1(where 'd')] [%x2 c2(where 'd/c')]])
  !>(got)
::  a mode change or a revoke lists, read from the start; a new share
::  and an ask count as unread
++  test-quiet-kinds-read
  =/  s=seen:ln  [%1 ~2020.1.1 ~]
  =/  at=@da  ~2026.11.8
  =/  mk  |=(k=kind:ln (make:ln k at ~nec ~nec '/apps/x/page/a/code' 0 'a' 'b'))
  ;:  weld
    (expect-eq !>(&) !>((is-read:ln s 'x' (mk %reshare))))
    (expect-eq !>(&) !>((is-read:ln s 'x' (mk %unshare))))
    (expect-eq !>(|) !>((is-read:ln s 'x' (mk %share))))
    (expect-eq !>(|) !>((is-read:ln s 'x' (mk %ask))))
    (expect-eq !>(|) !>((is-read:ln s 'x' (mk %asked))))
    %+  expect-eq  !>(1)
    !>((unread:ln s ~[['a' (mk %share)] ['b' (mk %reshare)] ['c' (mk %unshare)]]))
  ==
::  +clip is UTF-8 safe; +note-gate and +overflow key by family; +note-gate caps map size
++  test-notify-utf8-and-family
  =/  pad=@t  (crip (reap 279 'a'))
  =/  cut=@t  (clip:ln (cat 3 pad 'é'))
  =/  m1=@p  `@p`(add (bex 32) nec)
  =/  m2=@p  `@p`(add (mul 2 (bex 32)) nec)
  =/  g1  (note-gate:ln ~ m1 t1)
  =/  g2  (note-gate:ln hits.g1 m2 t1)
  =/  full=note-hits:ln
    %-  ~(gas by *note-hits:ln)
    (turn (gulf 1 note-hits-cap:ln) |=(n=@ud [`@p`(add 256 n) [~[t1] 0]]))
  =/  gcap  (note-gate:ln full ~bus t1)
  ::  overflow counts moons under one planet family
  =/  many=(list [id=@ta i=item:ln])
    %+  turn  (gulf 1 (add source-cap:ln 2))
    |=  n=@ud
    =/  s=@p  ?:(=(0 (mod n 2)) m1 m2)
    =/  it=item:ln  (make:ln %comment (add t1 n) s ~zod 'p' 0 '' 'hi')
    [(crip "id{(a-co:co n)}") it]
  ;:  weld
    (expect-eq !>(279) !>((met 3 cut)))
    (expect-eq !>(pad) !>(cut))
    (expect-eq !>(1) !>(~(wyt by hits.g2)))
    (expect-eq !>(|) !>(ok.gcap))
    (expect-eq !>(note-hits-cap:ln) !>(~(wyt by hits.gcap)))
    (expect-eq !>(2) !>((lent (overflow:ln many))))
  ==
::  self-comment suppression: our own page comments never notify; other
::  ships' comments always do
++  test-comment-notify-ok
  =/  m1=@p  `@p`(add (bex 32) nec)
  ;:  weld
    (expect-eq !>(%.n) !>((comment-notify-ok:ln our our)))
    (expect-eq !>(%.y) !>((comment-notify-ok:ln our pla)))
    (expect-eq !>(%.y) !>((comment-notify-ok:ln our nec)))
    (expect-eq !>(%.y) !>((comment-notify-ok:ln our com)))
    (expect-eq !>(%.y) !>((comment-notify-ok:ln our m1)))
  ==
::  +self-comment identifies only comment/reply items authored by our ship
::  and leaves other-ship comments, remote host replies, and non-comment
::  activity untouched
++  test-self-comment
  =/  self-cm  (make:ln %comment t1 our our 'notes/a' 0 '' 'note to self')
  =/  peer-cm  (make:ln %comment t1 pla our 'notes/a' 0 '' 'nice post')
  =/  self-rp  (make:ln %reply t1 our our 'main' 1 'T' 'own reply')
  =/  peer-rp  (make:ln %reply t1 nec our 'main' 1 'T' 'peer reply')
  =/  self-rm  (make:ln %remote t1 our nec 'main' 1 'T' 'echoed self')
  =/  host-rm  (make:ln %remote t1 nec nec 'main' 1 'T' 'host reply')
  =/  share-it  (make:ln %share t1 pla pla '/apps/x/page/a/code' 0 'a' 'shared')
  =/  ask-it  (make:ln %ask t1 pla our '/apps/x/page/a/code' 0 'a' 'edit please')
  =/  fold-it  (folder-item:ln t1 pla /docs 2)
  ;:  weld
    (expect-eq !>(%.y) !>((self-comment:ln our self-cm)))
    (expect-eq !>(%.n) !>((self-comment:ln our peer-cm)))
    (expect-eq !>(%.y) !>((self-comment:ln our self-rp)))
    (expect-eq !>(%.n) !>((self-comment:ln our peer-rp)))
    (expect-eq !>(%.y) !>((self-comment:ln our self-rm)))
    (expect-eq !>(%.n) !>((self-comment:ln our host-rm)))
    (expect-eq !>(%.n) !>((self-comment:ln our share-it)))
    (expect-eq !>(%.n) !>((self-comment:ln our ask-it)))
    (expect-eq !>(%.n) !>((self-comment:ln our fold-it)))
  ==
::  +drop-self-comments strips self-comment/self-reply rows while keeping
::  other-ship notifications and accurate unread counts
++  test-drop-self-comments
  =/  s0=seen:ln  [%1 *@da ~]
  =/  self-cm  (row (make:ln %comment t1 our our 'notes/a' 0 '' 'my note'))
  =/  self-rp  (row (make:ln %reply t2 our our 'main' 1 'T' 'my reply'))
  =/  self-rm  (row (make:ln %remote t2 our nec 'main' 1 'T' 'my remote'))
  =/  peer-cm  (row (make:ln %comment t2 pla our 'notes/a' 0 '' 'peer note'))
  =/  host-rm  (row (make:ln %remote t3 nec nec 'main' 1 'T' 'host reply'))
  =/  share-it  (row (make:ln %share t3 pla pla '/apps/x/page/a/code' 0 'a' 'shared'))
  =/  only-self=(list [id=@ta i=item:ln])  ~[self-cm self-rp self-rm]
  =/  mixed=(list [id=@ta i=item:ln])
    ~[self-cm peer-cm self-rp host-rm self-rm share-it]
  =/  kept=(list [id=@ta i=item:ln])  (drop-self-comments:ln our mixed)
  ;:  weld
    (expect-eq !>(~) !>((drop-self-comments:ln our only-self)))
    (expect-eq !>(0) !>((unread:ln s0 (drop-self-comments:ln our only-self))))
    (expect-eq !>(~[peer-cm host-rm share-it]) !>(kept))
    (expect-eq !>(3) !>((unread:ln s0 kept)))
  ==
::  +self-comment-ids returns legacy self items for purging alongside +overflow
::  without counting them against valid other-ship items
++  test-self-comment-ids-and-overflow
  =/  s1  (row (make:ln %comment t1 our our 'notes/a' 0 '' 'legacy self'))
  =/  s2  (row (make:ln %reply t2 our our 'main' 1 'T' 'legacy reply'))
  =/  p1  (row (make:ln %comment t2 pla our 'notes/a' 0 '' 'peer note'))
  =/  p2  (row (make:ln %comment t3 nec our 'notes/a' 0 '' 'other peer'))
  =/  raw=(list [id=@ta i=item:ln])  ~[s1 p1 s2 p2]
  =/  stale=(list @ta)  (self-comment-ids:ln our raw)
  =/  kept=(list [id=@ta i=item:ln])  (drop-self-comments:ln our raw)
  =/  gone=(list @ta)  (weld stale (overflow:ln kept))
  ;:  weld
    (expect-eq !>(~[id.s1 id.s2]) !>(stale))
    (expect-eq !>(~[id.s1 id.s2]) !>(gone))
    (expect-eq !>(~[p1 p2]) !>(kept))
  ==
--
