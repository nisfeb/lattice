::  Unit tests for /lib/lattice-share, the shares inbox and the banlist.
::  Run with:  -test /=grubbery=/tests/lib/lattice-share ~
::
::  The inbox is a list a STRANGER can append to (any ship may poke it), and
::  the banlist is the only thing that can refuse one. Both are pure data, so
::  both are testable without a ship. That matters, because the enforcement
::  points that call them need a second ship to exercise end to end.
::
/+  *test, ls=lattice-share
|%
++  zod  ~zod
++  bus  ~bus
++  nec  ~nec
::  +is-banned: the single predicate every enforcement point calls. If this is
::  wrong, a ban silently does nothing at three different call sites.
::
++  test-is-banned
  =/  bans=banned:ls  (~(gas in *(set @p)) ~[zod bus])
  ;:  weld
    (expect-eq !>(%.y) !>((is-banned:ls bans zod)))
    (expect-eq !>(%.y) !>((is-banned:ls bans bus)))
    (expect-eq !>(%.n) !>((is-banned:ls bans nec)))
    ::  an empty banlist refuses nobody. The default must not be "deny all"
    (expect-eq !>(%.n) !>((is-banned:ls *banned:ls zod)))
  ==
::  +put-entry: a re-share UPDATES rather than duplicating. Without this a
::  hostile ship grows the grub one entry per poke.
::
++  test-put-entry-dedupes
  =/  one=entry:ls  [zod /apps/x 'read' ~2024.1.1]
  =/  two=entry:ls  [zod /apps/x 'edit' ~2024.1.2]
  =/  out=shared:ls  (put-entry:ls (put-entry:ls ~ one) two)
  ;:  weld
    ::  same [host pax] collapses to one entry...
    (expect-eq !>(1) !>((lent out)))
    ::  ...carrying the NEWER mode and time
    (expect-eq !>('edit') !>(mode:(snag 0 out)))
    (expect-eq !>(`@da`~2024.1.2) !>(when:(snag 0 out)))
  ==
::  a different host, or a different path, is a different entry.
::
++  test-put-entry-keys-on-host-and-path
  =/  a=entry:ls  [zod /apps/x 'read' ~2024.1.1]
  =/  b=entry:ls  [bus /apps/x 'read' ~2024.1.1]
  =/  c=entry:ls  [zod /apps/y 'read' ~2024.1.1]
  =/  out=shared:ls  (put-entry:ls (put-entry:ls (put-entry:ls ~ a) b) c)
  ;:  weld
    (expect-eq !>(3) !>((lent out)))
    ::  newest first: the last one put is at the head
    (expect-eq !>(`path`/apps/y) !>(pax:(snag 0 out)))
  ==
::  +cap: the bound is what keeps an append-only list a stranger can write
::  from growing without limit. Overflow drops the OLDEST, never the newest.
::
++  test-put-entry-caps
  =/  many=shared:ls
    =/  i=@ud  0
    =|  acc=shared:ls
    |-  ^-  shared:ls
    ?:  =(i (add cap:ls 25))  acc
    $(i +(i), acc (put-entry:ls acc [zod /apps/[(scot %ud i)] 'read' `@da`(add ~2024.1.1 i)]))
  ;:  weld
    (expect-eq !>(cap:ls) !>((lent many)))
    ::  the most recent survived
    (expect-eq !>(`path`/apps/[(scot %ud (dec (add cap:ls 25)))]) !>(pax:(snag 0 many)))
  ==
::  +del-entry: the owner's own curation, keyed the same way.
::
++  test-del-entry
  =/  a=entry:ls  [zod /apps/x 'read' ~2024.1.1]
  =/  b=entry:ls  [bus /apps/x 'read' ~2024.1.1]
  =/  both=shared:ls  (put-entry:ls (put-entry:ls ~ a) b)
  ;:  weld
    (expect-eq !>(1) !>((lent (del-entry:ls both zod /apps/x))))
    ::  deleting one host leaves the other's entry for the same path alone
    (expect-eq !>(bus) !>(host:(snag 0 (del-entry:ls both zod /apps/x))))
    ::  deleting something absent is a no-op, not a crash
    (expect-eq !>(2) !>((lent (del-entry:ls both nec /apps/zzz))))
  ==
::  the path is half the key: one host's other page survives (hoon-mutate,
::  2026-09-26)
++  test-del-entry-same-host
  =/  a=entry:ls  [zod /apps/x 'read' ~2024.1.1]
  =/  b=entry:ls  [zod /apps/y 'read' ~2024.1.1]
  =/  both=shared:ls  (put-entry:ls (put-entry:ls ~ a) b)
  (expect-eq !>(`(list path)`~[/apps/y]) !>((turn (del-entry:ls both zod /apps/x) |=(e=entry:ls pax.e))))
::  a grant road names a page by its dir, a folder above it, or a file in
::  it. Roads come in as nouns, the shapes tarball gives them.
++  pg  `path`/apps/lat/page/a
++  test-grant-covers-dir-roads
  ;:  weld
    (expect-eq !>(&) !>((grant-covers:ls [%& %| /apps/lat/page/a] pg |)))
    (expect-eq !>(&) !>((grant-covers:ls [%& %| /apps/lat/page] pg |)))
    (expect-eq !>(|) !>((grant-covers:ls [%& %| /apps/lat/page/ab] pg |)))
    (expect-eq !>(|) !>((grant-covers:ls [%& %| /apps/lat/page/a/b] pg |)))
    (expect-eq !>(&) !>((grant-covers:ls [%& %| /apps/lat/page/a/b] pg &)))
  ==
++  test-grant-covers-file-roads
  ;:  weld
    (expect-eq !>(&) !>((grant-covers:ls [%& %& /apps/lat/page/a %code] pg |)))
    (expect-eq !>(&) !>((grant-covers:ls [%& %& /apps/lat/page/a %code] pg &)))
    (expect-eq !>(&) !>((grant-covers:ls [%& %& /apps/lat/page/a/b %code] pg &)))
    (expect-eq !>(|) !>((grant-covers:ls [%& %& /apps/lat/page %a] pg &)))
    (expect-eq !>(|) !>((grant-covers:ls [%& %& /apps/lat/page/b %code] pg &)))
  ==
::  a relative road grants nothing in a group weir, and junk is no road
++  test-grant-covers-other-shapes
  ;:  weld
    (expect-eq !>(|) !>((grant-covers:ls [%| 0 %| /page/a] pg &)))
    (expect-eq !>(|) !>((grant-covers:ls 42 pg &)))
  ==
++  test-grp-name
  ;:  weld
    (expect-eq !>(&) !>((grp-name:ls 'bus.grp')))
    (expect-eq !>(|) !>((grp-name:ls '.grp')))
    (expect-eq !>(|) !>((grp-name:ls 'team')))
  ==
::  a moon answers for its planet, every comet for all comets, and a
::  banned planet's moons are banned with it
++  test-family
  =/  moon=@p  (cat 5 ~sampel-palnet 7)
  ;:  weld
    (expect-eq !>(`@`~sampel-palnet) !>((family:ls ~sampel-palnet)))
    (expect-eq !>(`@`~sampel-palnet) !>((family:ls moon)))
    (expect-eq !>(`@`~zod) !>((family:ls ~zod)))
    (expect-eq !>((bex 128)) !>((family:ls (cat 7 ~sampel-palnet 3))))
    (expect-eq !>(&) !>((is-banned:ls (sy ~[~sampel-palnet]) moon)))
    (expect-eq !>(|) !>((is-banned:ls (sy ~[moon]) ~sampel-palnet)))
  ==
::  in a quota each comet answers for itself, a moon still for its
::  planet; in a ban one comet, or every comet at once
++  test-quota-family
  =/  moon=@p  (cat 5 ~sampel-palnet 7)
  =/  c1=@p  (cat 7 ~sampel-palnet 3)
  =/  c2=@p  (cat 7 ~sampel-palnet 4)
  ;:  weld
    (expect-eq !>(`@`c1) !>((quota-family:ls c1)))
    (expect-eq !>(|) !>(=((quota-family:ls c1) (quota-family:ls c2))))
    (expect-eq !>(`@`~sampel-palnet) !>((quota-family:ls moon)))
    (expect-eq !>(`@`~zod) !>((quota-family:ls ~zod)))
    (expect-eq !>(&) !>((is-banned:ls (sy ~[c1]) c1)))
    (expect-eq !>(|) !>((is-banned:ls (sy ~[c1]) c2)))
    (expect-eq !>(&) !>((is-banned:ls (sy ~[all-comets:ls]) c2)))
    (expect-eq !>(|) !>((is-banned:ls (sy ~[all-comets:ls]) ~sampel-palnet)))
  ==
::  +comet-gate: the comet guard every comet write goes through.
::
++  cg-now  ~2026.11.4..12.00.00
++  cg-comet  `@p`(add (bex 64) 7)
::  ten stamps a minute apart, the newest a minute ago
++  cg-ten
  ^-  (list @da)
  (turn (gulf 1 10) |=(i=@ud (sub cg-now (mul i ~m1))))
++  test-comet-gate-cap
  ;:  weld
    ::  nine in the window: the tenth is taken
    (expect-eq !>([%ok ~]) !>((comet-gate:ls [%open (scag 9 cg-ten)] cg-comet cg-now)))
    ::  ten in the window: the eleventh is refused, with the words
    %+  expect-eq  !>([%refused comet-full-why:ls])
    !>((comet-gate:ls [%open cg-ten] cg-comet cg-now))
    ::  planets and moons are never counted
    (expect-eq !>([%ok ~]) !>((comet-gate:ls [%open cg-ten] ~zod cg-now)))
    (expect-eq !>([%ok ~]) !>((comet-gate:ls [%open cg-ten] ~doznec-sampel-palnet cg-now)))
  ==
++  test-comet-gate-rolls-off
  =/  later=@da  (add cg-now ~m50)
  ;:  weld
    ::  50 minutes on, the oldest stamp (ten minutes before now) has left
    (expect-eq !>([%ok ~]) !>((comet-gate:ls [%open cg-ten] cg-comet later)))
    (expect-eq !>(9) !>((lent (comet-live:ls cg-ten later))))
    ::  and the cap frees when the tenth newest leaves the window
    (expect-eq !>(`(add (sub cg-now ~m10) ~h1)) !>((comet-full-until:ls cg-ten cg-now)))
    (expect-eq !>(~) !>((comet-full-until:ls cg-ten later)))
    ::  stamps an hour old or older count for nothing
    %+  expect-eq  !>([%ok ~])
    !>((comet-gate:ls [%open (turn cg-ten |=(t=@da (sub t ~h1)))] cg-comet cg-now))
  ==
++  test-comet-gate-held
  ;:  weld
    (expect-eq !>([%held ~]) !>((comet-gate:ls [%held ~] cg-comet cg-now)))
    ::  the cap binds a held page too, so the queue is bounded
    %+  expect-eq  !>([%refused comet-full-why:ls])
    !>((comet-gate:ls [%held cg-ten] cg-comet cg-now))
    ::  a planet is never held
    (expect-eq !>([%ok ~]) !>((comet-gate:ls [%held ~] ~zod cg-now)))
  ==
++  test-comet-gate-off
  ;:  weld
    %+  expect-eq  !>([%refused comet-off-why:ls])
    !>((comet-gate:ls [%off ~] cg-comet cg-now))
    (expect-eq !>([%ok ~]) !>((comet-gate:ls [%off ~] ~zod cg-now)))
    ::  a stored mode that will not read is the default
    (expect-eq !>(%open) !>((comet-mode-of:ls 'junk')))
    (expect-eq !>(%held) !>((comet-mode-of:ls %held)))
  ==
++  test-comets-cord
  =/  rows=(map @t comet-row:ls)
    %-  my
    :~  ['/a' [%held ~]]  ['/b/c' [%off ~]]  ['/d' [%open `1.800.000.000]]
        ['/e' [%open ~]]
    ==
  =/  c=@t  (comets-cord:ls rows)
  ;:  weld
    (expect-eq !>((of-wain:format ~['/a held' '/b/c off' '/d open 1800000000'])) !>(c))
    ::  plain open pages are left out, and the rest read back
    (expect-eq !>((~(del by rows) '/e')) !>((comets-rows:ls c)))
    (expect-eq !>(*(map @t comet-row:ls)) !>((comets-rows:ls '')))
    ::  junk lines are dropped, an unknown mode is open
    %+  expect-eq  !>((my ~[['/x' [%open ~]]]))
    !>((comets-rows:ls (of-wain:format ~['/x weird' 'nonsense' ''])))
  ==
::  the whole path a reader sees: ten comets in the hour, the eleventh
::  refused, the page published as full until the cap frees, and open
::  again once the window rolls past
++  test-comet-eleventh-and-roll-off
  =/  until=(unit @da)  (comet-full-until:ls cg-ten cg-now)
  =/  us=@ud  (unix-s:ls (need until))
  ;:  weld
    %+  expect-eq  !>([%refused comet-full-why:ls])
    !>((comet-gate:ls [%open cg-ten] cg-comet cg-now))
    (expect-eq !>(`(add cg-now ~m50)) !>(until))
    (expect-eq !>(50) !>((comet-full-mins:ls us cg-now)))
    (expect-eq !>(1) !>((comet-full-mins:ls us (sub (need until) ~s1))))
    %+  expect-eq
      !>('Too many anonymous comments here right now, try again in 50 min')
    !>((comet-full-words:ls 50))
    ::  at the cap's end the window has rolled: no minutes, and the next is taken
    (expect-eq !>(0) !>((comet-full-mins:ls us (need until))))
    (expect-eq !>([%ok ~]) !>((comet-gate:ls [%open cg-ten] cg-comet (need until))))
    (expect-eq !>(~) !>((comet-full-until:ls cg-ten (need until))))
  ==
::
::  ==  folder sharing  ==
::
++  dirs-ab
  ^-  (map path dir-mode:ls)
  %-  ~(gas by *(map path dir-mode:ls))
  :~  [/a %shared]
      [/a/b %clearweb]
      [/a/c %private]
  ==
::  a page takes the nearest folder above it, at any depth
++  test-dir-nearest
  ;:  weld
    (expect-eq !>(`[/a %shared]) !>((dir-nearest:ls dirs-ab /a/x)))
    (expect-eq !>(`[/a %shared]) !>((dir-nearest:ls dirs-ab /a/x/y/z)))
    ::  a nested folder with its own setting wins over the outer one
    (expect-eq !>(`[/a/b %clearweb]) !>((dir-nearest:ls dirs-ab /a/b/p)))
    (expect-eq !>(`[/a/b %clearweb]) !>((dir-nearest:ls dirs-ab /a/b/q/p)))
    ::  a folder set private sets nothing: the outer folder shows through
    (expect-eq !>(`[/a %shared]) !>((dir-nearest:ls dirs-ab /a/c/p)))
    ::  a folder's own setting is for the pages under it, not the folder
    (expect-eq !>(`[/a %shared]) !>((dir-nearest:ls dirs-ab /a/b)))
    (expect-eq !>(~) !>((dir-nearest:ls dirs-ab /a)))
    ::  moved out: nothing above it, so nothing taken
    (expect-eq !>(~) !>((dir-nearest:ls dirs-ab /z/p)))
    (expect-eq !>(~) !>((dir-nearest:ls dirs-ab /p)))
    (expect-eq !>(~) !>((dir-nearest:ls dirs-ab /)))
  ==
::  a sensitive page is never shared by a folder rule
++  test-dir-target-sensitive
  ;:  weld
    (expect-eq !>(~) !>((dir-target:ls dirs-ab /a/x &)))
    (expect-eq !>(`[/a %shared]) !>((dir-target:ls dirs-ab /a/x |)))
    ::  but its own explicit setting still stands
    (expect-eq !>(%shared) !>((dir-effective:ls `%shared dirs-ab /a/x &)))
    (expect-eq !>(%private) !>((dir-effective:ls ~ dirs-ab /a/x &)))
  ==
::  a page's own setting wins, explicit private included
++  test-dir-effective-override
  ;:  weld
    (expect-eq !>(%private) !>((dir-effective:ls `%private dirs-ab /a/x |)))
    (expect-eq !>(%clearweb) !>((dir-effective:ls `%clearweb dirs-ab /a/x |)))
    (expect-eq !>(%shared) !>((dir-effective:ls ~ dirs-ab /a/x |)))
    (expect-eq !>(%clearweb) !>((dir-effective:ls ~ dirs-ab /a/b/x |)))
    (expect-eq !>(%private) !>((dir-effective:ls ~ dirs-ab /q/x |)))
  ==
::  +dir-plan: what the writer does to one page
++  test-dir-plan
  ;:  weld
    ::  own setting: kept whatever the folder says
    (expect-eq !>([%keep ~]) !>((dir-plan:ls & ~ %private `[/a %shared])))
    ::  no setting: takes the folder's
    (expect-eq !>([%set /a %shared]) !>((dir-plan:ls | ~ %private `[/a %shared])))
    ::  already holds it from that folder: nothing to do
    (expect-eq !>([%keep ~]) !>((dir-plan:ls | `/a %shared `[/a %shared])))
    ::  the folder changed mode: follow it
    (expect-eq !>([%set /a %clearweb]) !>((dir-plan:ls | `/a %shared `[/a %clearweb])))
    ::  same mode from another folder (moved): restamp the via
    (expect-eq !>([%set /b %shared]) !>((dir-plan:ls | `/a %shared `[/b %shared])))
    ::  unshared, or moved out: the inherited setting goes
    (expect-eq !>([%drop ~]) !>((dir-plan:ls | `/a %shared ~)))
    ::  nothing inherited and nothing to take: nothing to do
    (expect-eq !>([%keep ~]) !>((dir-plan:ls | ~ %private ~)))
  ==
::  unshare end to end: the folder's setting goes, its pages drop, a page
::  with its own setting stays, and a nested folder's pages fall back
++  test-dir-unshare
  =/  after=(map path dir-mode:ls)  (~(del by dirs-ab) /a)
  ;:  weld
    (expect-eq !>([%drop ~]) !>((dir-plan:ls | `/a %shared (dir-target:ls after /a/x |))))
    (expect-eq !>([%keep ~]) !>((dir-plan:ls & ~ %shared (dir-target:ls after /a/x |))))
    (expect-eq !>([%keep ~]) !>((dir-plan:ls | `/a/b %clearweb (dir-target:ls after /a/b/x |))))
    ::  a page under a folder set private took the outer one, and drops now
    (expect-eq !>([%drop ~]) !>((dir-plan:ls | `/a %shared (dir-target:ls after /a/c/x |))))
  ==
++  test-pub-key-rel
  ;:  weld
    (expect-eq !>(`/a/b) !>((pub-key-rel:ls /pub/a/b/gmi)))
    (expect-eq !>(~) !>((pub-key-rel:ls /pub/gmi)))
    (expect-eq !>(~) !>((pub-key-rel:ls /a/b/gmi)))
    (expect-eq !>(~) !>((pub-key-rel:ls /pub/a/b)))
  ==
::  a folder's index: its pages and subfolders, by name or by date
++  test-dir-rows
  =/  keys=(list [rel=path when=@da])
    :~  [/site/zeta ~2026.1.3]
        [/site/alpha ~2026.1.5]
        [/site/docs/one ~2026.1.1]
        [/site/docs/deep/two ~2026.1.4]
        [/other/x ~2026.1.2]
        [/site ~2026.1.9]
    ==
  ;:  weld
    %+  expect-eq
      !>  ^-  (list dir-row:ls)
      ~[[%docs | ~2026.1.4] [%alpha & ~2026.1.5] [%zeta & ~2026.1.3]]
    !>((dir-rows:ls keys /site |))
    %+  expect-eq
      !>  ^-  (list dir-row:ls)
      ~[[%zeta & ~2026.1.3] [%docs | ~2026.1.4] [%alpha & ~2026.1.5]]
    !>((dir-rows:ls keys /site &))
    %+  expect-eq
      !>  ^-  (list dir-row:ls)
      ~[[%deep | ~2026.1.4] [%one & ~2026.1.1]]
    !>((dir-rows:ls keys /site/docs |))
    (expect-eq !>(*(list dir-row:ls)) !>((dir-rows:ls keys /nowhere |)))
  ==
::
::  ==  page titles  ==
::
++  test-titles-round-trip
  =/  rows=(map @t title-row:ls)
    %-  ~(gas by *(map @t title-row:ls))
    :~  ['/site/a' 1.700.000.000 'Alpha page']
        ['/site/docs/one' 1.700.000.500 '']
    ==
  ;:  weld
    (expect-eq !>(rows) !>((titles-rows:ls (titles-cord:ls rows))))
    ::  the lines are sorted by key, tab separated
    %+  expect-eq  !>('/site/a\091700000000\09Alpha page\0a/site/docs/one\091700000500\09')
    !>((titles-cord:ls rows))
  ==
::  a title cannot break its line or its fields
++  test-titles-clean
  =/  rows=(map @t title-row:ls)
    (~(gas by *(map @t title-row:ls)) ~[['/a' 5 'one\09two\0athree']])
  %+  expect-eq  !>(`title-row:ls`[5 'one two three'])
  !>((~(got by (titles-rows:ls (titles-cord:ls rows))) '/a'))
::  a title is cut where a character starts, never inside one: 299 ASCII
::  bytes then a two-byte e-acute would cut at 300 between its bytes
++  test-titles-clean-utf8
  =/  pad=tape  (reap 299 'a')
  =/  t=@t  (crip (weld pad "\c3\a9z"))
  =/  got=@t  (title-clean:ls t)
  ;:  weld
    (expect-eq !>(299) !>((met 3 got)))
    (expect-eq !>((crip pad)) !>(got))
    ::  a three-byte character at the cut, and a cut that falls just after one
    (expect-eq !>('ab') !>((utf8-cut:ls 3 'ab\e2\82\ac')))
    (expect-eq !>('ab\e2\82\ac') !>((utf8-cut:ls 5 'ab\e2\82\acx')))
    (expect-eq !>('short') !>((utf8-cut:ls 300 'short')))
    (expect-eq !>('') !>((utf8-cut:ls 1 '\c3\a9')))
  ==
::  +page-title: the first heading, capped at the title cap
++  test-page-title
  =/  long=@t  (crip (weld "# " (reap 1.000 'x')))
  ;:  weld
    (expect-eq !>('Hello') !>((page-title:ls 'intro\0a## Hello\0abody' 'fb')))
    (expect-eq !>('fb') !>((page-title:ls 'no heading' 'fb')))
    (expect-eq !>('fb') !>((page-title:ls '#  ' 'fb')))
    (expect-eq !>(title-cap:ls) !>((met 3 (page-title:ls long 'fb'))))
  ==
::  +beacon-next: strictly rising, even for two bumps at one now
++  test-beacon-next
  ;:  weld
    (expect-eq !>(100) !>((beacon-next:ls 5 100)))
    (expect-eq !>(101) !>((beacon-next:ls 100 100)))
    (expect-eq !>(201) !>((beacon-next:ls 200 100)))
  ==
::  +corrupt-name: label, then the time, as one knot
++  test-corrupt-name
  ::  the date as the kernel prints it (one pads the month, one does
  ::  not), so read it back rather than match the text
  =/  n=@ta  (corrupt-name:ls %shared ~2026.11.7..12.00.00)
  =/  t=tape  (trip n)
  ;:  weld
    (expect-eq !>("shared-corrupt-") !>((scag 15 t)))
    (expect-eq !>(`~2026.11.7..12.00.00) !>((slaw %da (crip ['~' (slag 15 t)]))))
    (expect-eq !>(%.y) !>(((sane %ta) n)))
  ==
::  a line that will not read is dropped, the rest kept
++  test-titles-bad-lines
  =/  got=(map @t title-row:ls)
    (titles-rows:ls 'junk\0a/a\09x\09T\0a\0912\09no key\0a/b\0912\09Bee')
  ;:  weld
    (expect-eq !>(1) !>(~(wyt by got)))
    (expect-eq !>(`title-row:ls`[12 'Bee']) !>((~(got by got) '/b')))
  ==
::  a peer's titles: each title cleaned and capped, and a cord past the
::  1 MB guard is not parsed at all
++  test-peer-titles
  =/  long=@t  (crip (reap 400 'x'))
  =/  c=@t  (crip :(weld "/a\0912\09one\09two\0a/b\0913\09" (trip long)))
  =/  got=(map @t title-row:ls)  (peer-titles:ls c)
  =/  big=@t  (crip (reap +(peer-titles-max:ls) 'y'))
  ;:  weld
    (expect-eq !>(`title-row:ls`[12 'one two']) !>((~(got by got) '/a')))
    (expect-eq !>(title-cap:ls) !>((met 3 title:(~(got by got) '/b'))))
    (expect-eq !>(~) !>((peer-titles:ls (cat 3 '/c\0914\09T\0a' big))))
  ==
::  a %know index marks a sensitive memory's line with one more field. An
::  uncleared key's reader keeps the unmarked row and drops the marked one
::  and any row whose title is not its key. No mark leaves the bytes of
::  +titles-cord.
++  test-know-marked-rows
  =/  rows=(map @t title-row:ls)
    (~(gas by *(map @t title-row:ls)) ~[['/n/p' 5 '/n/p'] ['/n/s' 6 '/n/s']])
  =/  c=@t  (marked-cord:ls rows (sy ~['/n/s']))
  =/  got=(map @t title-row:ls)  (peer-titles:ls c)
  =/  odd=(map @t title-row:ls)  (peer-titles:ls '/n/q\097\09other')
  ;:  weld
    (expect-eq !>('/n/p\095\09/n/p\0a/n/s\096\09/n/s\09sensitive') !>(c))
    (expect-eq !>(`title-row:ls`[6 '/n/s sensitive']) !>((~(got by got) '/n/s')))
    %+  expect-eq  !>((~(gas by *(map @t title-row:ls)) ~[['/n/p' 5 '/n/p']]))
    !>((know-plain:ls got))
    (expect-eq !>(~) !>((know-plain:ls odd)))
    (expect-eq !>((titles-cord:ls rows)) !>((marked-cord:ls rows ~)))
  ==
::  the reader's policy for a peer's page loads nothing from another
::  host, and the outside toggle opens https images alone
++  test-peer-csp
  =/  shut=tape  (trip (peer-csp:ls |))
  =/  open=tape  (trip (peer-csp:ls &))
  =/  has  |=([n=tape h=tape] ?=(^ (find n h)))
  ;:  weld
    (expect-eq !>(&) !>((has "img-src 'self' data:;" shut)))
    (expect-eq !>(|) !>((has "https:" shut)))
    (expect-eq !>(|) !>((has "*" shut)))
    (expect-eq !>(&) !>((has "connect-src 'self';" shut)))
    (expect-eq !>(&) !>((has "media-src 'self' data:;" shut)))
    (expect-eq !>(&) !>((has "img-src 'self' data: https:;" open)))
    (expect-eq !>(&) !>((has "media-src 'self' data: https:;" open)))
    (expect-eq !>(&) !>((has "font-src 'self' data:;" open)))
  ==
::  the policy goes first in the head and the foot before </body>; a
::  document of another shape is left alone
++  test-peer-doc
  =/  d=@t  '<!doctype html><html lang="en"><head><meta charset="utf-8"><title>t</title></head><body>B</body></html>'
  =/  got=@t  (peer-doc:ls 'img-src x' '<p>F</p>' d)
  ;:  weld
    %+  expect-eq
      !>('<!doctype html><html lang="en"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="img-src x"><title>t</title></head><body>B<p>F</p></body></html>')
      !>(got)
    (expect-eq !>('<p>x</p>') !>((peer-doc:ls 'c' 'f' '<p>x</p>')))
  ==
::  the outside toggle is per page: the cookie names the page by hash
++  test-outside-on
  =/  a=@t  'urb://~zod/pub/a'
  =/  k=tape  (outside-key:ls a)
  =/  ck=@t  (crip :(weld "x=1; latout=" (outside-key:ls 'urb://~zod/pub/b') "." k "; y=2"))
  ;:  weld
    (expect-eq !>(&) !>((outside-on:ls ck a)))
    (expect-eq !>(|) !>((outside-on:ls ck 'urb://~zod/pub/c')))
    (expect-eq !>(|) !>((outside-on:ls '' a)))
    (expect-eq !>(|) !>((outside-on:ls (crip (weld "xlatout=" k)) a)))
    (expect-eq !>(16) !>((lent k)))
  ==
::  the label falls back to the name, and a folder is its name
++  test-row-label
  =/  rows=(map @t title-row:ls)
    (~(gas by *(map @t title-row:ls)) ~[['/site/a' 1 'Alpha'] ['/site/b' 1 '']])
  ;:  weld
    (expect-eq !>("Alpha") !>((row-label:ls rows /site %a &)))
    (expect-eq !>("b") !>((row-label:ls rows /site %b &)))
    (expect-eq !>("c") !>((row-label:ls rows /site %c &)))
    (expect-eq !>("docs/") !>((row-label:ls rows /site %docs |)))
  ==
::  titles feed +dir-rows: rels and dates
++  test-titles-keys
  =/  rows=(map @t title-row:ls)
    (~(gas by *(map @t title-row:ls)) ~[['/site/a' 60 'A'] ['bad' 1 'X']])
  %+  expect-eq  !>(`(list [rel=path when=@da])`~[[/site/a (add ~1970.1.1 ~m1)]])
  !>((titles-keys:ls rows))
::
::  ==  folder grants to ships  ==
::
++  grants-fg
  ^-  (map path (map @t @t))
  %-  ~(gas by *(map path (map @t @t)))
  :~  [/f (~(gas by *(map @t @t)) ~[['nec' 'read']])]
      [/f/sub (~(gas by *(map @t @t)) ~[['nec' 'edit'] ['bus' 'read']])]
  ==
::  a page added to a folder shared with a ship is granted to it, at any
::  depth, and a page elsewhere is not
++  test-grants-above-added
  ;:  weld
    (expect-eq !>((~(gas by *(map @t @t)) ~[['nec' 'read']])) !>((grants-above:ls grants-fg /f/a)))
    %+  expect-eq  !>((~(gas by *(map @t @t)) ~[['nec' 'edit'] ['bus' 'read']]))
    !>((grants-above:ls grants-fg /f/sub/deep/b))
    (expect-eq !>(*(map @t @t)) !>((grants-above:ls grants-fg /g/a)))
    ::  a folder's grant is for the pages under it, not the folder
    (expect-eq !>(*(map @t @t)) !>((grants-above:ls grants-fg /f)))
  ==
::  moved in: the grants of where it lands; moved out: nothing from where
::  it was
++  test-grants-above-moved
  ;:  weld
    (expect-eq !>((~(gas by *(map @t @t)) ~[['nec' 'read']])) !>((grants-above:ls grants-fg /f/moved-in)))
    (expect-eq !>(*(map @t @t)) !>((grants-above:ls grants-fg /out/moved)))
  ==
::  moving out takes back what the folders gave, and nothing given by hand
++  test-revoke-groups
  ;:  weld
    (expect-eq !>((silt ~['nec'])) !>((revoke-groups:ls grants-fg ~[/f])))
    (expect-eq !>((silt ~['nec' 'bus'])) !>((revoke-groups:ls grants-fg ~[/f/sub /f])))
    (expect-eq !>(*(set @t)) !>((revoke-groups:ls grants-fg ~)))
    (expect-eq !>(*(set @t)) !>((revoke-groups:ls grants-fg ~[/gone])))
  ==
::  unsharing a folder takes back what its rule granted: the pages whose
::  grant-via names it, and its folders' indexes
++  test-ungrant
  =/  g=(map path (map @t @t))
    (~(put by grants-fg) /f/sub (~(gas by *(map @t @t)) ~[['bus' 'read']]))
  =/  pages=(list [rel=path vias=(list path) own=(map @t @t)])
    :~  [/f/a ~[/f] ~]
        [/f/own ~ ~]
        [/f/sub/b ~[/f/sub /f] ~]
    ==
  %+  expect-eq  !>([~[[/f/a ''] [/f/sub/b '']] ~[/f /f/sub]])
  !>((ungrant:ls %page g 'nec' /f pages ~[/f /f/sub]))
::  what another folder still sharing with the group gives stays, at
::  that folder's mode
++  test-ungrant-covered
  =/  pages=(list [rel=path vias=(list path) own=(map @t @t)])
    :~  [/f/a ~[/f] ~]
        [/f/sub/b ~[/f/sub /f] ~]
    ==
  ;:  weld
    ::  /f/sub shares with nec too: its page and index stay
    %+  expect-eq  !>([~[[/f/a '']] ~[/f]])
    !>((ungrant:ls %page grants-fg 'nec' /f pages ~[/f /f/sub]))
    ::  a folder above sharing with nec for read leaves /f/a read
    =/  up  (~(put by grants-fg) / (~(gas by *(map @t @t)) ~[['nec' 'read']]))
    %+  expect-eq  !>([~[[/f/a 'read']] `(list path)`~])
    !>((ungrant:ls %page up 'nec' /f pages ~[/f /f/sub]))
    ::  a group the folder never shared with takes nothing
    %+  expect-eq  !>([~[[/f/a ''] [/f/sub/b '']] ~[/f /f/sub]])
    !>((ungrant:ls %page grants-fg 'zod' /f pages ~[/f /f/sub]))
  ==
::  a page's own grant stays at its own mode: read under an edit folder
::  share is left read, edit under a read share is left alone, and
::  another group's own grant does not count
++  test-ungrant-own
  =/  ed=(map path (map @t @t))
    (~(gas by *(map path (map @t @t))) ~[[/f (~(gas by *(map @t @t)) ~[['nec' 'edit']])]])
  =/  rd  (~(gas by *(map @t @t)) ~[['nec' 'read']])
  =/  pages=(list [rel=path vias=(list path) own=(map @t @t)])
    :~  [/f/a ~[/f] rd]
        [/f/b ~[/f] (~(gas by *(map @t @t)) ~[['nec' 'edit']])]
        [/f/c ~[/f] (~(gas by *(map @t @t)) ~[['bus' 'edit']])]
    ==
  ;:  weld
    %+  expect-eq  !>([~[[/f/a 'read'] [/f/c '']] ~[/f]])
    !>((ungrant:ls %page ed 'nec' /f pages ~[/f]))
    %+  expect-eq  !>([~[[/f/a 'read'] [/f/c '']] ~[/f]])
    !>((ungrant:ls %page grants-fg 'nec' /f pages ~[/f]))
  ==
::  a memory keeps only what the folders its grant-via names still give.
::  /a/b/s was saved sensitive after /a shared with nec, so only /a/b
::  granted it, and it goes though /a still shares. /a/b/q, granted by
::  /a too, stays read. A page keeps what every folder above gives.
++  test-ungrant-know
  =/  grants=(map path (map @t @t))
    %-  my
    :~  [/a (my ~[['nec' 'read']])]
        [/a/b (my ~[['nec' 'read']])]
    ==
  =/  pages=(list [rel=path vias=(list path) own=(map @t @t)])
    :~  [/a/b/s ~[/a/b] ~]
        [/a/b/q ~[/a/b /a] ~]
    ==
  ;:  weld
    %+  expect-eq  !>([~[[/a/b/s ''] [/a/b/q 'read']] `(list path)`~])
    !>((ungrant:ls %know grants 'nec' /a/b pages ~[/a/b]))
    %+  expect-eq  !>([~[[/a/b/s 'read'] [/a/b/q 'read']] `(list path)`~])
    !>((ungrant:ls %page grants 'nec' /a/b pages ~[/a/b]))
    ::  its own grant still counts
    =/  own=(list [rel=path vias=(list path) own=(map @t @t)])
      ~[[/a/b/s ~[/a/b] (my ~[['nec' 'read']])]]
    %+  expect-eq  !>([~[[/a/b/s 'read']] `(list path)`~])
    !>((ungrant:ls %know grants 'nec' /a/b own ~[/a/b]))
  ==
::  a folder counts only for the groups it granted a memory to. /a/b/s
::  was saved sensitive after /a shared with nec, then /a granted it to
::  h and /a/b to nec. Unsharing /a/b from nec takes it, though /a
::  still shares with nec. A page keeps /a's grant to nec.
++  test-ungrant-know-group
  =/  grants=(map path (map @t @t))
    (my ~[[/a (my ~[['nec' 'read'] ['h' 'read']])] [/a/b (my ~[['nec' 'read']])]])
  =/  gv=(map path (set @t))  (my ~[[/a (silt ~['h'])] [/a/b (silt ~['nec'])]])
  ;:  weld
    %+  expect-eq  !>([~[[/a/b/s '']] `(list path)`~])
    !>((ungrant:ls %know grants 'nec' /a/b ~[[/a/b/s (vias-to:ls gv 'nec') ~]] ~[/a/b]))
    %+  expect-eq  !>([~[[/a/b/s 'read']] `(list path)`~])
    !>((ungrant:ls %page grants 'nec' /a/b ~[[/a/b/s ~[/a/b /a] ~]] ~[/a/b]))
  ==
::  a ship's own group is named after the ship and holds it alone
++  test-ship-group
  ;:  weld
    (expect-eq !>(`(unit @p)``~nec) !>((ship-group:ls 'nec' (silt ~[~nec]))))
    %+  expect-eq  !>(`(unit @p)``~sampel-palnet)
    !>((ship-group:ls 'sampel-palnet' (silt ~[~sampel-palnet])))
    ::  a group named like a galaxy that holds other ships is a group
    (expect-eq !>(*(unit @p)) !>((ship-group:ls 'dev' (silt ~[~wep]))))
    (expect-eq !>(*(unit @p)) !>((ship-group:ls 'dev' (silt ~[~dev ~wep]))))
    (expect-eq !>(*(unit @p)) !>((ship-group:ls 'dev' ~)))
    (expect-eq !>(*(unit @p)) !>((ship-group:ls 'friends' (silt ~[~nec]))))
  ==
::  a page's own grant as a folder starts to share it
++  test-own-infer
  ;:  weld
    ::  held by hand, no folder: its own, at its mode
    (expect-eq !>('read') !>((own-infer:ls '' 'read' '')))
    (expect-eq !>('edit') !>((own-infer:ls '' 'edit' '')))
    ::  held at what a folder gives: not known to be its own
    (expect-eq !>('') !>((own-infer:ls '' 'read' 'read')))
    ::  held wider than the folders give: the rest was by hand
    (expect-eq !>('edit') !>((own-infer:ls '' 'edit' 'read')))
    ::  noted own stays, never wider than now held
    (expect-eq !>('read') !>((own-infer:ls 'read' 'edit' 'edit')))
    (expect-eq !>('read') !>((own-infer:ls 'edit' 'read' 'read')))
    ::  a stale note on a group no longer granting it goes
    (expect-eq !>('') !>((own-infer:ls 'edit' '' '')))
  ==
++  test-mode-max
  ;:  weld
    (expect-eq !>('edit') !>((mode-max:ls 'read' 'edit')))
    (expect-eq !>('read') !>((mode-max:ls '' 'read')))
    (expect-eq !>('') !>((mode-max:ls '' '')))
    (expect-eq !>('read') !>((mode-min:ls 'read' 'edit')))
  ==
::
::  ==  followed folders  ==
::
++  fold-rows
  ^-  (map @t title-row:ls)
  (~(gas by *(map @t title-row:ls)) ~[['/f/a' 10 'A'] ['/f/sub/b' 20 'B']])
::  following marks nothing new; a page added, or changed, since is new
++  test-fold-new
  =/  fs=(list fold:ls)  (fold-add:ls ~ nec /f `fold-rows ~2026.1.1)
  =/  f0=fold:ls  (need (fold-get:ls fs nec /f))
  =/  more  (~(put by (~(put by fold-rows) '/f/c' [30 'C'])) '/f/a' [11 'A2'])
  =/  fs1=(list fold:ls)  (fold-read:ls fs nec /f `more ~2026.1.2)
  =/  f1=fold:ls  (need (fold-get:ls fs1 nec /f))
  ;:  weld
    (expect-eq !>(0) !>((fold-new:ls f0)))
    (expect-eq !>(%.y) !>(ok.f0))
    (expect-eq !>(2) !>((fold-new:ls f1)))
    ::  opening a page clears its new, and only its
    (expect-eq !>(1) !>((fold-new:ls (need (fold-get:ls (fold-seen:ls fs1 nec /f '/f/c') nec /f)))))
    ::  a key it does not list is nothing to see
    (expect-eq !>(fs1) !>((fold-seen:ls fs1 nec /f '/f/zz')))
  ==
::  a folder that will not read turns unavailable and keeps its pages;
::  reading again brings it back
++  test-fold-unavailable
  =/  fs=(list fold:ls)  (fold-add:ls ~ nec /f `fold-rows ~2026.1.1)
  =/  gone=(list fold:ls)  (fold-read:ls fs nec /f ~ ~2026.1.2)
  =/  g=fold:ls  (need (fold-get:ls gone nec /f))
  =/  back=fold:ls  (need (fold-get:ls (fold-read:ls gone nec /f `fold-rows ~2026.1.3) nec /f))
  ;:  weld
    (expect-eq !>(%.n) !>(ok.g))
    (expect-eq !>(fold-rows) !>(late.g))
    (expect-eq !>(%.y) !>(ok.back))
    ::  a folder unreadable when followed is followed, unavailable
    (expect-eq !>(%.n) !>(ok:(need (fold-get:ls (fold-add:ls ~ bus /g ~ ~2026.1.1) bus /g))))
    ::  a read of a folder nobody follows changes nothing
    (expect-eq !>(fs) !>((fold-read:ls fs bus /f `fold-rows ~2026.1.2)))
  ==
::  following again keeps what was seen; unfollowing is one follow gone
++  test-fold-add-del
  =/  fs=(list fold:ls)  (fold-add:ls ~ nec /f `fold-rows ~2026.1.1)
  =/  more  (~(put by fold-rows) '/f/c' [30 'C'])
  =/  fs2=(list fold:ls)  (fold-add:ls fs nec /f `more ~2026.1.2)
  =/  fs3=(list fold:ls)  (fold-add:ls fs2 bus /f `more ~2026.1.2)
  ;:  weld
    (expect-eq !>(1) !>((lent fs2)))
    (expect-eq !>(1) !>((fold-new:ls (need (fold-get:ls fs2 nec /f)))))
    (expect-eq !>(2) !>((lent fs3)))
    (expect-eq !>(~[bus]) !>((turn (fold-del:ls fs3 nec /f) |=(f=fold:ls host.f))))
  ==
::  a ship's titles under a folder, at any depth, and nothing beside it
++  test-fold-under
  =/  all  (~(gas by *(map @t title-row:ls)) ~[['/f/a' 1 'A'] ['/f/s/b' 2 'B'] ['/fx/c' 3 'C'] ['/g' 4 'G']])
  %+  expect-eq  !>((~(gas by *(map @t title-row:ls)) ~[['/f/a' 1 'A'] ['/f/s/b' 2 'B']]))
  !>((fold-under:ls all /f))
::  a share notice's page names the follow it falls under on that host
++  test-fold-hit
  =/  fs=(list fold:ls)  (fold-add:ls (fold-add:ls ~ nec /f `fold-rows ~2026.1.1) bus /f ~ ~2026.1.1)
  ;:  weld
    (expect-eq !>(~[/f]) !>((turn (fold-hit:ls fs nec /apps/lattice/page/f/a/code) |=(f=fold:ls rel.f))))
    (expect-eq !>(~) !>((fold-hit:ls fs nec /apps/lattice/page/fx/a/code)))
    (expect-eq !>(~) !>((fold-hit:ls fs zod /apps/lattice/page/f/a/code)))
    ::  a page named b/page/f/a is not under /f
    (expect-eq !>(~) !>((fold-hit:ls fs nec /apps/lattice/page/b/page/f/a/code)))
  ==
::  a folder's notice reaches the follows at, above and below it, and no
::  folder beside it
++  test-fold-hit-dir
  =/  fs=(list fold:ls)
    (fold-add:ls (fold-add:ls (fold-add:ls ~ nec /f `fold-rows ~2026.1.1) nec /f/s ~ ~2026.1.1) nec /fx ~ ~2026.1.1)
  =/  hit  |=(p=path (sort (turn (fold-hit:ls fs nec p) |=(f=fold:ls rel.f)) aor))
  ;:  weld
    (expect-eq !>((sort `(list path)`~[/f /f/s] aor)) !>((hit /apps/lattice/page/f/dir-index)))
    (expect-eq !>(`(list path)`~[/f /f/s]) !>((hit /apps/lattice/page/f/s/dir-index)))
    (expect-eq !>(`(list path)`~[/f]) !>((hit /apps/lattice/page/f/t/dir-index)))
    (expect-eq !>(`(list path)`~) !>((hit /apps/lattice/page/g/dir-index)))
  ==
::  +holds-trim: a folder held whole is one hold. The pages and folders
::  under it go, unless the page's mode is wider than the folder's. A page
::  shared on its own and in the folder shows once, as the folder.
++  test-holds-folder
  =/  gs=(list [who=(set @p) peek=(set path) make=(set path) dirs=(map path @t)])
    :~  :^  (silt ~[zod bus])  (silt `(list path)`~[/f/a/code /f/b/code /f/s/c/code /g/code])
          (silt ~[/f/b/code])
        (malt `(list [path @t])`~[[/f/dir-index 'read'] [/f/s/dir-index 'read']])
        [(silt ~[bus]) (silt ~[/f/a/code]) ~ (malt ~[[/f/dir-index 'edit']])]
    ==
  =/  h=holds:ls  (holds-of:ls gs)
  ;:  weld
    ::  the folder, the page it may edit in it, and the page outside it
    %+  expect-eq
      !>((malt `(list [path @t])`~[[/f/dir-index 'read'] [/f/b/code 'edit'] [/g/code 'read']]))
      !>((~(got by h) zod))
    ::  edit on the folder covers the edit page too
    %+  expect-eq
      !>((malt `(list [path @t])`~[[/f/dir-index 'edit'] [/g/code 'read']]))
      !>((~(got by h) bus))
    ::  shared whole after page by page: one add for the folder, a del
    ::  for each page it now covers
    %+  expect-eq
      !>([`(list [@p path @t])`~[[zod /f/dir-index 'read']] (sort `(list [@p path])`~[[zod /f/a/code] [zod /f/s/c/code]] aor)])
      !>  %+  holds-diff:ls
            (holds-of:ls ~[[(silt ~[zod]) (silt `(list path)`~[/f/a/code /f/s/c/code]) ~ ~]])
          (holds-of:ls ~[[(silt ~[zod]) (silt `(list path)`~[/f/a/code /f/s/c/code]) ~ (malt ~[[/f/dir-index 'read']])]])
  ==
::  +dir-cover: a folder notice falls in its own entry or one above it,
::  from that host only, and never in a page's entry
++  test-dir-cover
  =/  cur=shared:ls
    :~  [zod /apps/l/page/f/dir-index 'read' ~2026.1.1]
        [bus /apps/l/page/g/dir-index 'read' ~2026.1.1]
        [zod /apps/l/page/h/code 'read' ~2026.1.1]
    ==
  ;:  weld
    (expect-eq !>(`(snag 0 cur)) !>((dir-cover:ls cur zod /apps/l/page/f/dir-index)))
    (expect-eq !>(`(snag 0 cur)) !>((dir-cover:ls cur zod /apps/l/page/f/s/dir-index)))
    (expect-eq !>(~) !>((dir-cover:ls cur zod /apps/l/page/fx/dir-index)))
    (expect-eq !>(~) !>((dir-cover:ls cur zod /apps/l/page/g/dir-index)))
    (expect-eq !>(~) !>((dir-cover:ls cur zod /apps/l/page/h/s/dir-index)))
    (expect-eq !>(&) !>((dir-key:ls /apps/l/page/f/dir-index)))
    (expect-eq !>(|) !>((dir-key:ls /apps/l/page/dir-index/code)))
  ==
::  +move-husks: only a move of a whole path under a new one names the
::  folders above its source, deepest first
++  test-move-husks
  ;:  weld
    (expect-eq !>(`(list path)`~[/a/b /a]) !>((move-husks:ls /a/b/c /x/y/a/b/c)))
    (expect-eq !>(`(list path)`~[/a]) !>((move-husks:ls /a/b /x/a/b)))
    ::  a top folder has nothing above it
    (expect-eq !>(`(list path)`~) !>((move-husks:ls /a /x/a)))
    ::  a rename, a move elsewhere, a move up: the owner keeps the folders
    (expect-eq !>(`(list path)`~) !>((move-husks:ls /a/b/c /a/b/d)))
    (expect-eq !>(`(list path)`~) !>((move-husks:ls /a/b/c /x/y/c)))
    (expect-eq !>(`(list path)`~) !>((move-husks:ls /x/a/b /a/b)))
    (expect-eq !>(`(list path)`~) !>((move-husks:ls /a/b /x/a/bb)))
  ==
::  +husk-bare: a folder's own node may hold a display name and nothing
::  else to go as a move's shell. Anything else keeps it, a grub this
::  test has never heard of too.
++  test-husk-bare
  ;:  weld
    (expect-eq !>(&) !>((husk-bare:ls ~)))
    (expect-eq !>(&) !>((husk-bare:ls ~[%name])))
    (expect-eq !>(|) !>((husk-bare:ls ~[%name %'share-grants'])))
    (expect-eq !>(|) !>((husk-bare:ls ~[%'share-grants'])))
    (expect-eq !>(|) !>((husk-bare:ls ~[%'share-dir'])))
    (expect-eq !>(|) !>((husk-bare:ls ~[%code])))
    (expect-eq !>(|) !>((husk-bare:ls ~[%sensitive])))
    (expect-eq !>(|) !>((husk-bare:ls ~[%comments])))
    (expect-eq !>(|) !>((husk-bare:ls ~[%'dir-index'])))
    (expect-eq !>(|) !>((husk-bare:ls ~[%'grown-later'])))
  ==
::  +move-resumes: a fresh note for the same move resumes it. A stale one,
::  or one for another move, does not, so the move gets the clobber checks.
++  test-move-resumes
  =/  t0  ~2026.11.6..12.00.00
  =/  job  `[/a /b t0]
  ;:  weld
    (expect-eq !>(&) !>((move-resumes:ls job /a /b (add t0 ~m3) ~m10)))
    (expect-eq !>(|) !>((move-resumes:ls job /a /b (add t0 ~h1) ~m10)))
    (expect-eq !>(|) !>((move-resumes:ls job /a /c (add t0 ~m1) ~m10)))
    (expect-eq !>(|) !>((move-resumes:ls ~ /a /b t0 ~m10)))
    ::  a clock that stepped back reads as fresh rather than crashing
    (expect-eq !>(&) !>((move-resumes:ls job /a /b (sub t0 ~m1) ~m10)))
  ==
::  a new page rewrites the indexes on its own path only: from the highest
::  folder that keeps one down to its own, never a folder beside it
++  test-index-ups
  ;:  weld
    (expect-eq !>(`(list path)`~[/f /f/s]) !>((index-ups:ls /f/s (silt `(list path)`~[/f /f/s /f/t]))))
    ::  a new subfolder under an indexed one gets an index
    (expect-eq !>(`(list path)`~[/f /f/s /f/s/n]) !>((index-ups:ls /f/s/n (silt `(list path)`~[/f /f/t]))))
    ::  only the nearer index: the higher folder is not shared
    (expect-eq !>(`(list path)`~[/f/s]) !>((index-ups:ls /f/s (silt `(list path)`~[/f/s /g]))))
    (expect-eq !>(`(list path)`~) !>((index-ups:ls /f/s (silt `(list path)`~[/g]))))
    (expect-eq !>(`(list path)`~[/]) !>((index-ups:ls / (silt ~[`path`/]))))
  ==
::  +holds-of: who reads which page, across every group. A ship in two
::  groups reads the union, and edit wins over read.
::
++  test-holds-of
  =/  gs=(list [who=(set @p) peek=(set path) make=(set path) dirs=(map path @t)])
    :~  [(silt ~[zod bus]) (silt ~[/a/code /b/code]) (silt ~[/b/code]) ~]
        [(silt ~[zod]) (silt ~[/b/code /c/code]) ~ ~]
        [(silt ~[nec]) ~ ~ ~]
    ==
  =/  h=holds:ls  (holds-of:ls gs)
  ;:  weld
    %+  expect-eq
      !>((malt ~[[/a/code 'read'] [/b/code 'edit'] [/c/code 'read']]))
      !>((~(got by h) zod))
    %+  expect-eq
      !>((malt ~[[/a/code 'read'] [/b/code 'edit']]))
      !>((~(got by h) bus))
    ::  a ship in a group with no pages holds nothing
    (expect-eq !>(|) !>((~(has by h) nec)))
  ==
::  +holds-diff: only the change is told. A page a ship held already is no
::  add (the duplicate notice this exists to avoid), a new mode is one, a
::  page held through another group after a revoke is no del.
::
++  test-holds-diff
  =/  old=holds:ls
    (malt ~[[zod (malt ~[[/a/code 'read'] [/b/code 'read']])] [bus (malt ~[[/a/code 'read']])]])
  =/  new=holds:ls
    (malt ~[[zod (malt ~[[/a/code 'read'] [/b/code 'edit'] [/c/code 'read']])] [nec (malt ~[[/a/code 'read']])]])
  =/  d  (holds-diff:ls old new)
  ;:  weld
    %+  expect-eq
      !>  %+  sort  ~[[zod /b/code 'edit'] [zod /c/code 'read'] [nec /a/code 'read']]
          |=([a=[@p path @t] b=[@p path @t]] (aor a b))
      !>(add.d)
    (expect-eq !>(~[[bus /a/code]]) !>(del.d))
    ::  no change, nothing told
    (expect-eq !>([~ ~]) !>((holds-diff:ls new new)))
  ==
::
::  ==  invariants pass, 2026-11-07  ==
::
::  item 1: a page is sensitive by the nearest flag at or above it in the
::  folder, else by what the folder takes from above
++  test-sens-at
  =/  fl=(map path ?)  (~(gas by *(map path ?)) ~[[/a &] [/a/b/c |]])
  ;:  weld
    (expect-eq !>(&) !>((sens-at:ls fl | /a/x)))
    (expect-eq !>(&) !>((sens-at:ls fl | /a/b/d)))
    (expect-eq !>(|) !>((sens-at:ls fl | /a/b/c)))
    (expect-eq !>(|) !>((sens-at:ls fl | /z)))
    (expect-eq !>(&) !>((sens-at:ls fl & /z)))
    (expect-eq !>(&) !>((sens-at:ls ~ & ~)))
  ==
::  item 2: a tainted key writes only a sensitive page that is not
::  published and granted to no ship
++  test-taint-dest
  ;:  weld
    (expect-eq !>(&) !>((taint-dest:ls & | |)))
    (expect-eq !>(|) !>((taint-dest:ls & & |)))
    (expect-eq !>(|) !>((taint-dest:ls & | &)))
    (expect-eq !>(|) !>((taint-dest:ls | | |)))
  ==
::  item 3: a ban strips the ship's whole family from a group: moons of a
::  banned planet, every comet when the comets are banned
++  test-ban-drop-family
  =/  pl=@p  ~sampel-palnet
  =/  moon=@p  (cat 5 pl 7)
  =/  other=@p  (cat 5 ~nec 7)
  =/  comet=@p  (cat 7 (bex 64) 1)
  =/  ships=(set @p)  (~(gas in *(set @p)) ~[pl moon other comet ~bus])
  ;:  weld
    %+  expect-eq  !>((~(gas in *(set @p)) ~[other comet ~bus]))
    !>((ban-drop:ls (~(gas in *(set @p)) ~[pl]) ships))
    %+  expect-eq  !>((~(gas in *(set @p)) ~[pl moon other ~bus]))
    !>((ban-drop:ls (~(gas in *(set @p)) ~[all-comets:ls]) ships))
    (expect-eq !>(ships) !>((ban-drop:ls ~ ships)))
  ==
::  a ban takes the banned family's own groups away whole, roads and all,
::  so an unban and one share give back that share alone; a named group,
::  and a ship's group someone unbanned is still in, stay
++  test-ban-groups
  =/  pl=@p  ~sampel-palnet
  =/  moon=@p  (cat 5 pl 7)
  =/  moon-g=@ta  (crip (weld (slag 1 (scow %p moon)) ".grp"))
  =/  comet=@p  (cat 7 (bex 64) 1)
  =/  comet-g=@ta  (crip (weld (slag 1 (scow %p comet)) ".grp"))
  =/  one  |=(s=@p (~(gas in *(set @p)) ~[s]))
  =/  gs=(list [@ta (set @p)])
    :~  ['sampel-palnet.grp' (one pl)]
        ['sampel-palnet.grp' ~]
        [moon-g (one moon)]
        [comet-g (one comet)]
        ['friends.grp' (one pl)]
        ['bus.grp' (one ~bus)]
        ['nec.grp' (~(gas in *(set @p)) ~[pl ~nec])]
        ['sampel-palnet' (one pl)]
    ==
  ;:  weld
    %+  expect-eq  !>(`(list @t)`~['sampel-palnet' 'sampel-palnet' (crip (slag 1 (scow %p moon)))])
    !>((ban-groups:ls (one pl) gs))
    %+  expect-eq  !>(`(list @t)`~[(crip (slag 1 (scow %p comet)))])
    !>((ban-groups:ls (one all-comets:ls) gs))
    %+  expect-eq  !>(`(list @t)`~)
    !>((ban-groups:ls ~ gs))
    %+  expect-eq  !>(`(list @t)`~)
    !>((ban-groups:ls (one ~nec) gs))
  ==
::  item 4: a group write drops whoever is banned at write time, so a
::  share that read the old members cannot write a stripped ship back
++  test-ban-drop-race
  =/  old=(set @p)  (~(gas in *(set @p)) ~[~nec ~bus])
  =/  bans=banned:ls  (~(gas in *(set @p)) ~[~nec])
  (expect-eq !>((~(gas in *(set @p)) ~[~bus ~wes])) !>((ban-drop:ls bans (~(put in old) ~wes))))
::  item 5: a folder grant in a weir with no note is found, at its mode,
::  and a subfolder's index under a noted folder is no orphan
++  test-grant-orphans
  =/  recs=(map path (map @t @t))
    (~(gas by *(map path (map @t @t))) ~[[/f (~(gas by *(map @t @t)) ~[['nec' 'read']])]])
  ;:  weld
    %+  expect-eq
      !>(`(list [g=@t f=path md=@t])`~[['bus' /f 'edit'] ['nec' /g 'read']])
    !>((grant-orphans:ls ~[['nec' /f |] ['bus' /f &] ['nec' /g |] ['nec' /f/s |]] recs))
    ::  the orphan's own subfolders are covered once it is noted
    %+  expect-eq
      !>(`(list [g=@t f=path md=@t])`~[['nec' /g 'read']])
    !>((grant-orphans:ls ~[['nec' /g/s |] ['nec' /g |]] ~))
  ==
::  item 6: one host holds at most +host-cap entries, and a re-share of
::  one it holds still lands; paths are bounded
++  test-host-full
  =/  many=shared:ls
    %+  turn  (gulf 1 host-cap:ls)
    |=(i=@ud `entry:ls`[~nec /apps/(scot %ud i) 'read' ~2024.1.1])
  ;:  weld
    (expect-eq !>(&) !>((host-full:ls many ~nec /apps/new)))
    (expect-eq !>(|) !>((host-full:ls many ~nec /apps/'1')))
    (expect-eq !>(|) !>((host-full:ls many ~bus /apps/new)))
    (expect-eq !>(|) !>((host-full:ls (slag 1 many) ~nec /apps/new)))
  ==
::  the cap is per family: a planet's moons fill one budget between them,
::  and so do all comets, so no family can evict every other host
++  test-host-full-family
  =/  moons=(list @p)
    ~[~doznec-wicdev-wisryt ~marnec-wicdev-wisryt ~binnec-wicdev-wisryt ~litnec-wicdev-wisryt]
  =/  comet-a=@p  ~doznec--dozzod-dozzod-dozzod-doznec--dozzod-dozzod-dozzod-dozzod
  =/  comet-b=@p  ~marnec--dozzod-dozzod-dozzod-doznec--dozzod-dozzod-dozzod-dozzod
  ::  the four moons hold +host-cap entries between them
  =/  many=shared:ls
    %+  turn  (gulf 1 host-cap:ls)
    |=(i=@ud `entry:ls`[(snag (mod i 4) moons) /apps/(scot %ud i) 'read' ~2024.1.1])
  =/  comets=shared:ls
    %+  turn  (gulf 1 host-cap:ls)
    |=(i=@ud `entry:ls`[comet-a /apps/(scot %ud i) 'read' ~2024.1.1])
  ;:  weld
    ::  every moon is full, a fifth one too, and so is their planet
    (expect-eq !>(&) !>((host-full:ls many (snag 0 moons) /apps/new)))
    (expect-eq !>(&) !>((host-full:ls many ~signec-wicdev-wisryt /apps/new)))
    (expect-eq !>(&) !>((host-full:ls many ~wicdev-wisryt /apps/new)))
    ::  a re-share of an entry the moon itself holds still lands
    (expect-eq !>(|) !>((host-full:ls many (snag 0 moons) /apps/'4')))
    ::  but not a path only a sibling moon holds: that is a new entry
    (expect-eq !>(&) !>((host-full:ls many (snag 0 moons) /apps/'1')))
    ::  another planet, and another planet's moon, are not full
    (expect-eq !>(|) !>((host-full:ls many ~sampel-palnet /apps/new)))
    (expect-eq !>(|) !>((host-full:ls many ~doznec-sampel-palnet /apps/new)))
    ::  one under the cap is not full
    (expect-eq !>(|) !>((host-full:ls (slag 1 many) (snag 0 moons) /apps/new)))
    ::  all comets share one budget
    (expect-eq !>(&) !>((host-full:ls comets comet-b /apps/new)))
    (expect-eq !>(|) !>((host-full:ls comets ~nec /apps/new)))
  ==
::  a folder share is file roads only: each page's code that is not
::  sensitive, each folder's index, and never a dir road
++  test-folder-roads
  =/  at=path  /apps/lattice/page/work
  =/  all=(list [p=path page=?])
    ~[[/plain &] [/secret &] [/sub |] [/sub/deep &] [/sub/hid &]]
  =/  sens=(set path)  (sy ~[/secret /sub/hid])
  =/  code  |=(p=path `*`[%& %& (weld at p) %code])
  =/  ix    |=(p=path `*`[%& %& (weld at p) %'dir-index'])
  =/  rd  (folder-roads:ls at all sens |)
  =/  ed  (folder-roads:ls at all sens &)
  ;:  weld
    %+  expect-eq
      !>(`(set *)`(sy ~[(code /plain) (code /sub/deep) (ix ~) (ix /sub)]))
    !>(peek.rd)
    (expect-eq !>(`(set *)`~) !>(make.rd))
    ::  edit writes the pages, never an index
    (expect-eq !>(peek.rd) !>(peek.ed))
    (expect-eq !>(`(set *)`(sy ~[(code /plain) (code /sub/deep)])) !>(make.ed))
    ::  no dir road, and nothing of a sensitive page
    (expect !>((levy ~(tap in peek.ed) |=(r=* ?=([%& %& *] r)))))
    (expect !>(!(~(has in peek.ed) (code /secret))))
    (expect !>(!(~(has in peek.ed) (code /sub/hid))))
    (expect !>(!(~(has in peek.ed) `*`[%& %| at])))
    ::  no road reaches a sensitive page, by the rule the grants are read with
    (expect !>(!(lien ~(tap in peek.ed) |=(r=* (grant-covers:ls r (weld at /secret) |)))))
    (expect !>(!(lien ~(tap in make.ed) |=(r=* (grant-covers:ls r (weld at /secret) &)))))
    ::  an empty folder is its index alone
    (expect-eq !>(`(set *)`(sy ~[(ix ~)])) !>(peek:(folder-roads:ls at ~ ~ &)))
    (expect-eq !>(`(set *)`~) !>(make:(folder-roads:ls at ~ ~ &)))
  ==
::  a group save unshares a folder when its last page went, or its line did
::  a folder line is taken out only by a save that was shown it: one that
::  holds its index line (`seen`). A list read before the folder was
::  shared, or before folder lines were listed, leaves it shared.
++  test-folder-out
  ;:  weld
    (expect !>((folder-out:ls & | | | |)))
    (expect !>((folder-out:ls & & & | &)))
    (expect !>(!(folder-out:ls & & & | |)))
    (expect !>(!(folder-out:ls & & & & &)))
    (expect !>(!(folder-out:ls & & | | &)))
    (expect !>(!(folder-out:ls | | | | |)))
    (expect !>((folder-out:ls | | & | &)))
    (expect !>(!(folder-out:ls | | & | |)))
    (expect !>(!(folder-out:ls | | & & &)))
  ==
::  the index line the group list gives with each folder line
++  test-index-line
  =/  pre=path  /apps/x/page
  ;:  weld
    (expect-eq !>(`(unit path)``/a/b) !>((index-line:ls pre /apps/x/page/a/b/dir-index)))
    (expect-eq !>(`(unit path)`~) !>((index-line:ls pre /apps/x/page/dir-index)))
    (expect-eq !>(`(unit path)`~) !>((index-line:ls pre /apps/x/page/a/b)))
    (expect-eq !>(`(unit path)`~) !>((index-line:ls pre /apps/x/page/a/code)))
    (expect-eq !>(`(unit path)`~) !>((index-line:ls pre /apps/y/a/dir-index)))
  ==
++  test-pax-ok
  ;:  weld
    (expect-eq !>(&) !>((pax-ok:ls /apps/lattice/page/a/code)))
    (expect-eq !>(|) !>((pax-ok:ls (reap 65 %a))))
    (expect-eq !>(|) !>((pax-ok:ls ~[%apps (crip (reap 3.000 'a'))])))
    (expect-eq !>(|) !>((pax-ok:ls ~[%apps %$])))
    (expect-eq !>(|) !>((pax-ok:ls ~[%apps 'A B'])))
  ==
::  item 7: an unacked revoke is sent again a bounded number of times
++  test-del-waits
  ;:  weld
    (expect-eq !>(`~s30) !>((del-waits:ls 0)))
    (expect-eq !>(`~h6) !>((del-waits:ls 4)))
    (expect-eq !>(~) !>((del-waits:ls 5)))
  ==
::  item 8: a stored mode other than read or edit is no grant
++  test-clean-modes
  =/  gs=(map @t @t)
    (~(gas by *(map @t @t)) ~[['a' 'read'] ['b' 'edit'] ['c' 'admin'] ['d' '']])
  ;:  weld
    %+  expect-eq  !>((~(gas by *(map @t @t)) ~[['a' 'read'] ['b' 'edit']]))
    !>((clean-modes:ls gs))
    %+  expect-eq  !>(`shared:ls`~[[~nec /apps/a 'read' ~2024.1.1]])
    !>((clean-shared:ls ~[[~nec /apps/a 'read' ~2024.1.1] [~nec /apps/b 'own' ~2024.1.1]]))
    (expect-eq !>(|) !>((mode-ok:ls 'Edit')))
  ==
::  item 9: a sub-folder notice wider than the folder that covers it is
::  new; one no wider is a touch
++  test-dir-touch
  =/  top=entry:ls  [~nec /apps/x/page/f/'dir-index' 'read' ~2024.1.1]
  ;:  weld
    (expect-eq !>(|) !>((dir-touch:ls `top /apps/x/page/f/g/'dir-index' 'edit')))
    (expect-eq !>(&) !>((dir-touch:ls `top /apps/x/page/f/g/'dir-index' 'read')))
    (expect-eq !>(&) !>((dir-touch:ls `top pax.top 'read')))
    (expect-eq !>(|) !>((dir-touch:ls `top pax.top 'edit')))
    (expect-eq !>(|) !>((dir-touch:ls ~ pax.top 'read')))
  ==
::  item 10: the banlist holds +ban-cap ships, not one more
++  test-ban-full
  =/  full=banned:ls
    (~(gas in *(set @p)) (turn (gulf 1 ban-cap:ls) |=(i=@ud `@p`(add 256 i))))
  ;:  weld
    (expect-eq !>(ban-cap:ls) !>(~(wyt in full)))
    (expect-eq !>(&) !>((ban-full:ls full ~sampel-palnet)))
    (expect-eq !>(|) !>((ban-full:ls full `@p`257)))
    (expect-eq !>(|) !>((ban-full:ls (~(del in full) `@p`257) ~sampel-palnet)))
  ==
::
::  ==  edit access requests  ==
::
++  asb  /apps/x
++  apg  /apps/x/page/notes/a/code
++  t0  ~2026.11.8
::  a first ask is filed; the same ship and path again is one entry,
::  with the newer note
++  test-ask-file-new-and-dup
  =/  st=asks:ls  [%1 ~ ~]
  =^  a  st  (ask-file:ls st nec apg 'please' t0)
  =^  b  st  (ask-file:ls st nec apg 'again' (add t0 ~s1))
  ;:  weld
    (expect-eq !>(%new) !>(a))
    (expect-eq !>(%dup) !>(b))
    (expect-eq !>(1) !>((lent pend.st)))
    (expect-eq !>('again') !>(note:(snag 0 pend.st)))
  ==
::  a deny cools the path for that ship a day, and only that ship
++  test-ask-deny-cooldown
  =/  st=asks:ls  [%1 ~ ~]
  =^  r0  st  (ask-file:ls st nec apg '' t0)
  =.  st  (ask-deny:ls st nec apg t0)
  =/  soon  (ask-file:ls st nec apg '' (add t0 ~h1))
  =/  late  (ask-file:ls st nec apg '' (add t0 ~d2))
  =/  other  (ask-file:ls st bus apg '' (add t0 ~h1))
  ;:  weld
    (expect-eq !>(0) !>((lent pend.st)))
    (expect-eq !>(1) !>((lent nays.st)))
    (expect-eq !>(%cool) !>(-.soon))
    (expect-eq !>(%new) !>(-.late))
    ::  and the cooled deny is pruned once it has run out
    (expect-eq !>(0) !>((lent nays.+.late)))
    (expect-eq !>(%new) !>(-.other))
  ==
::  one ship may have +ask-ship-cap pending, its moons with it
++  test-ask-ship-cap
  =/  st=asks:ls  [%1 ~ ~]
  =/  i=@ud  0
  |-
  ?:  (lth i ask-ship-cap:ls)
    =/  r  (ask-file:ls st ~sampel-palnet /apps/x/page/(scot %ud i)/code '' t0)
    $(i +(i), st +.r)
  =/  moon=@p  (cat 5 ~sampel-palnet 1)
  ;:  weld
    (expect-eq !>(ask-ship-cap:ls) !>((lent pend.st)))
    (expect-eq !>(%full) !>(-:(ask-file:ls st ~sampel-palnet /apps/x/page/z/code '' t0)))
    (expect-eq !>(%full) !>(-:(ask-file:ls st moon /apps/x/page/z/code '' t0)))
    (expect-eq !>(%new) !>(-:(ask-file:ls st nec /apps/x/page/z/code '' t0)))
    ::  a duplicate still collapses at the cap
    (expect-eq !>(%dup) !>(-:(ask-file:ls st ~sampel-palnet /apps/x/page/'0'/code '' t0)))
  ==
::  an approve takes the ask away and cools nothing
++  test-ask-drop
  =/  st=asks:ls  [%1 ~ ~]
  =^  r0  st  (ask-file:ls st nec apg '' t0)
  =.  st  (ask-drop:ls st nec apg)
  ;:  weld
    (expect-eq !>(~) !>(pend.st))
    (expect-eq !>(~) !>((ask-get:ls st nec apg)))
    (expect-eq !>(%new) !>(-:(ask-file:ls st nec apg '' t0)))
  ==
::  a long note is clipped
++  test-ask-note-clip
  =/  long=@t  (crip (reap 400 'a'))
  =/  st=asks:ls  [%1 ~ ~]
  =^  r0  st  (ask-file:ls st nec apg long t0)
  (expect-eq !>(ask-note-cap:ls) !>((met 3 note:(snag 0 pend.st))))
::  +ask-rel: a page or a folder under our base, nothing else
++  test-ask-rel
  ;:  weld
    (expect-eq !>(`[/notes/a |]) !>((ask-rel:ls asb apg)))
    (expect-eq !>(`[/notes &]) !>((ask-rel:ls asb /apps/x/page/notes/'dir-index')))
    (expect-eq !>(~) !>((ask-rel:ls asb /apps/y/page/notes/code)))
    (expect-eq !>(~) !>((ask-rel:ls asb /apps/x/page/code)))
    (expect-eq !>(~) !>((ask-rel:ls asb /apps/x/page/notes/share)))
    (expect-eq !>(~) !>((ask-rel:ls asb /apps/x/pub/notes/code)))
  ==
::  +hold-mode: the page itself, or a folder held whole above it
++  test-hold-mode
  =/  ps=(map path @t)
    %-  ~(gas by *(map path @t))
    :~  [apg 'read']
        [/apps/x/page/docs/'dir-index' 'read']
        [/apps/x/page/docs/w/code 'edit']
        [/apps/x/page/team/'dir-index' 'edit']
    ==
  ;:  weld
    (expect-eq !>(`'read') !>((hold-mode:ls ps apg)))
    (expect-eq !>(`'read') !>((hold-mode:ls ps /apps/x/page/docs/p/code)))
    (expect-eq !>(`'read') !>((hold-mode:ls ps /apps/x/page/docs/'dir-index')))
    (expect-eq !>(`'read') !>((hold-mode:ls ps /apps/x/page/docs/sub/'dir-index')))
    (expect-eq !>(`'edit') !>((hold-mode:ls ps /apps/x/page/docs/w/code)))
    (expect-eq !>(`'edit') !>((hold-mode:ls ps /apps/x/page/team/p/code)))
    (expect-eq !>(~) !>((hold-mode:ls ps /apps/x/page/notes/b/code)))
    (expect-eq !>(~) !>((hold-mode:ls ps /apps/x/page/docsx/p/code)))
    (expect-eq !>(~) !>((hold-mode:ls ~ apg)))
  ==
::  the asker's list: one per host and path, answered by host and path
++  test-sent
  =/  st=sent:ls  [%1 ~]
  =.  st  (sent-put:ls st [nec apg 'one' t0])
  =.  st  (sent-put:ls st [nec apg 'two' t0])
  =.  st  (sent-put:ls st [bus apg 'b' t0])
  ;:  weld
    (expect-eq !>(2) !>((lent out.st)))
    (expect-eq !>(&) !>((sent-has:ls st nec apg)))
    (expect-eq !>(|) !>((sent-has:ls (sent-del:ls st nec apg) nec apg)))
    (expect-eq !>(&) !>((sent-has:ls (sent-del:ls st nec apg) bus apg)))
  ==
::  +share-name: a page by its rel, a folder with a slash
++  test-share-name
  ;:  weld
    (expect-eq !>('notes/a') !>((share-name:ls apg)))
    (expect-eq !>('notes/') !>((share-name:ls /apps/x/page/notes/'dir-index')))
    (expect-eq !>('/apps/x/odd') !>((share-name:ls /apps/x/odd)))
  ==
::  +road-text: relative to the app root, a directory with a trailing /
++  test-road-text
  =/  sb=path  /apps/x/lat
  ;:  weld
    (expect-eq !>(`'/page/a/code') !>((road-text:ls sb [%& %& /apps/x/lat/page/a %code])))
    (expect-eq !>(`'/shares.sig') !>((road-text:ls sb [%& %& /apps/x/lat %'shares.sig'])))
    (expect-eq !>(`'/page/a/') !>((road-text:ls sb [%& %| /apps/x/lat/page/a])))
    (expect-eq !>(`'/') !>((road-text:ls sb [%& %| /apps/x/lat])))
    ::  outside the root, or relative: no text
    (expect-eq !>(~) !>((road-text:ls sb [%& %& /apps/y %code])))
    (expect-eq !>(~) !>((road-text:ls sb [%| 0 %| /page])))
  ==
::  +groups-entry: one sub-key per group, sorted, with roads outside counted
++  test-groups-entry
  =/  sb=path  /apps/x/lat
  =/  r=[ent=json lost=@ud]
    %+  groups-entry:ls  sb
    :~  :*  'nec'  ~[~nec ~bud]
            ~[[%& %& /apps/x/lat/page/a %code]]
            ~
            ~[[%& %& /apps/x/lat/page/b %code] [%& %& /apps/x/lat/page/a %code] [%& %| /apps/elsewhere]]
    ==  ==
  =/  want=json
    :-  %o
    %-  my
    :~  :-  'nec'
        :-  %o
        %-  my
        :~  ['members' a+~[s+'~nec' s+'~bud']]
            ['make' a+~[s+'/page/a/code']]
            ['poke' a+~]
            ['peek' a+~[s+'/page/a/code' s+'/page/b/code']]
    ==  ==
  ;:  weld
    (expect-eq !>(want) !>(ent.r))
    (expect-eq !>(1) !>(lost.r))
  ==
::  +code-page: a path to a page's code grub names the page
++  test-code-page
  ;:  weld
    (expect-eq !>(`/reports/article) !>((code-page:ls %page /reports/article/code)))
    (expect-eq !>(`/a) !>((code-page:ls %page /a/code)))
    ::  the page itself, a bare code, and any other grub name nothing
    (expect-eq !>(~) !>((code-page:ls %page /reports/article)))
    (expect-eq !>(~) !>((code-page:ls %page /code)))
    (expect-eq !>(~) !>((code-page:ls %page /reports/article/data)))
  ==
++  test-kind-page
  ;:  weld
    (expect-eq !>(`path`/page) !>((kind-root:ls %page)))
    (expect-eq !>(`@ta`%code) !>((kind-leaf:ls %page)))
    (expect-eq !>(`(list share-kind:ls)`~[%page %know]) !>(kinds:ls))
    (expect-eq !>(`path`/apps/x/page/notes/a/code) !>((item-path:ls %page /apps/x /notes/a)))
  ==
++  test-kind-rel
  ;:  weld
    (expect-eq !>(`(unit [share-kind:ls path])``[%page /a/code]) !>((kind-rel:ls /apps/x /apps/x/page/a/code)))
    ::  the root itself is ours, as the prefix test in +holds-now had it
    (expect-eq !>(`(unit [share-kind:ls path])``[%page ~]) !>((kind-rel:ls /apps/x /apps/x/page)))
    ::  by segment, never by text
    (expect-eq !>(`(unit [share-kind:ls path])`~) !>((kind-rel:ls /apps/x /apps/x/pages/a)))
    (expect-eq !>(`(unit [share-kind:ls path])`~) !>((kind-rel:ls /apps/x /apps/x/page-x/a)))
    (expect-eq !>(`(unit [share-kind:ls path])`~) !>((kind-rel:ls /apps/x /apps/y/page/a)))
    (expect-eq !>(`(unit [share-kind:ls path])``[%know /a/entry]) !>((kind-rel:ls /apps/x /apps/x/know/vault/a/entry)))
  ==
::  +folder-roads excludes root page [~ &] and grants dir-index to dual-role subfolders
++  test-folder-roads-dual-role
  =/  at=path  /apps/x/page/docs
  =/  all=(list [p=path page=?])
    :~  [~ &]
        [/sub &]
        [/sub/child &]
        [/sub/deep/leaf &]
        [/empty |]
    ==
  =/  rd  (folder-roads:ls at all ~ |)
  =/  ed  (folder-roads:ls at all ~ &)
  =/  cd  |=(r=path [%& %& (weld at r) %code])
  =/  ix  |=(r=path [%& %& (weld at r) %'dir-index'])
  ;:  weld
    ::  at/code is never granted by a folder share
    (expect !>(!(~(has in peek.rd) (cd ~))))
    (expect !>(!(~(has in make.ed) (cd ~))))
    ::  dual-role subfolders get both code and dir-index roads
    (expect !>((~(has in peek.rd) (cd /sub))))
    (expect !>((~(has in peek.rd) (ix /sub))))
    (expect !>((~(has in peek.rd) (ix /sub/deep))))
    (expect !>((~(has in peek.rd) (ix /empty))))
    (expect !>((~(has in peek.rd) (ix ~))))
    ::  dir-index stays read-only even in edit mode
    (expect !>(!(~(has in make.ed) (ix /sub))))
    (expect !>((~(has in make.ed) (cd /sub/child))))
  ==
::  +holds-trim keeps a page sharing the same path as a shared folder
++  test-holds-trim-same-path-page
  =/  ps=(map path @t)
    %-  my
    :~  [/apps/x/page/foo/'dir-index' 'read']
        [/apps/x/page/foo/code 'read']
        [/apps/x/page/foo/bar/code 'read']
    ==
  =/  tr=(map path @t)  (holds-trim:ls ps)
  ;:  weld
    (expect-eq !>(`'read') !>((~(get by tr) /apps/x/page/foo/'dir-index')))
    (expect-eq !>(`'read') !>((~(get by tr) /apps/x/page/foo/code)))
    (expect-eq !>(~) !>((~(get by tr) /apps/x/page/foo/bar/code)))
  ==
::  +ask-note never splits a multibyte UTF-8 character
++  test-ask-note-utf8
  =/  pad=@t  (crip (reap 279 'a'))
  =/  note=@t  (cat 3 pad 'é')
  =/  cut=@t  (ask-note:ls note)
  ;:  weld
    (expect-eq !>(279) !>((met 3 cut)))
    (expect-eq !>(pad) !>(cut))
  ==
++  test-know-kind
  ;:  weld
    (expect-eq !>(`path`/know/vault) !>((kind-root:ls %know)))
    (expect-eq !>(`@ta`%entry) !>((kind-leaf:ls %know)))
    (expect-eq !>(`path`/apps/lattice/know/vault/a/b/entry) !>((item-path:ls %know /apps/lattice /a/b)))
    (expect-eq !>(`(unit [share-kind:ls path])``[%know /a/b/entry]) !>((kind-rel:ls /apps/lattice /apps/lattice/know/vault/a/b/entry)))
    (expect-eq !>(`(unit path)``/a/b) !>((code-page:ls %know /a/b/entry)))
    (expect-eq !>(`(unit [share-kind:ls path])`~) !>((kind-rel:ls /apps/lattice /apps/lattice/know/trash-vault/a/entry)))
    (expect-eq !>(`(unit [share-kind:ls path])`~) !>((kind-rel:ls /apps/lattice /apps/lattice/know/terms)))
    (expect-eq !>(`(unit [share-kind:ls path])`~) !>((kind-rel:ls /apps/x /apps)))
    (expect-eq !>(`(unit [share-kind:ls path])``[%know /a/entry]) !>((kind-rel:ls ~ /know/vault/a/entry)))
  ==
++  test-notice-kind
  ;:  weld
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])``[%page /a |]) !>((notice-kind:ls /apps/lattice/page/a/code)))
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])``[%page /a &]) !>((notice-kind:ls /apps/lattice/page/a/dir-index)))
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])``[%know /a/b |]) !>((notice-kind:ls /apps/lattice/know/vault/a/b/entry)))
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])``[%know /a &]) !>((notice-kind:ls /apps/lattice/know/vault/a/dir-index)))
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])``[%page /know/vault/x &]) !>((notice-kind:ls /apps/lattice/page/know/vault/x/dir-index)))
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])``[%know /page/x &]) !>((notice-kind:ls /apps/lattice/know/vault/page/x/dir-index)))
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])``[%know /x/dir-index |]) !>((notice-kind:ls /apps/lattice/know/vault/x/dir-index/entry)))
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])`~) !>((notice-kind:ls /apps/lattice/page/a/entry)))
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])`~) !>((notice-kind:ls /apps/lattice/know/trash-vault/a/entry)))
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])`~) !>((notice-kind:ls /apps/lattice/know/vault/entry)))
    (expect-eq !>(`(unit [sk=share-kind:ls rel=path dir=?])`~) !>((notice-kind:ls /apps/lattice/know/vault/dir-index)))
  ==
++  test-know-index
  ;:  weld
    (expect-eq !>(&) !>((know-index:ls /apps/lattice/know/vault/a/dir-index)))
    (expect-eq !>(&) !>((know-index:ls /apps/page/x/know/vault/a/dir-index)))
    (expect-eq !>(&) !>((know-index:ls /apps/lattice/page/know/vault/x/dir-index)))
    (expect-eq !>(|) !>((know-index:ls /apps/lattice/know/vault/a/entry)))
    (expect-eq !>(|) !>((know-index:ls /apps/lattice/page/a/dir-index)))
    (expect-eq !>(|) !>((know-index:ls /apps/lattice/know/trash-vault/a/dir-index)))
    (expect-eq !>(|) !>((know-index:ls ~)))
  ==
++  test-held-out
  ;:  weld
    (expect-eq !>((silt `(list path)`~[/a])) !>((held-out:ls %page & (silt `(list path)`~[/a]) ~)))
    (expect-eq !>(*(set path)) !>((held-out:ls %know & (silt `(list path)`~[/a]) ~)))
    (expect-eq !>((silt `(list path)`~[/a])) !>((held-out:ls %know | (silt `(list path)`~[/a /b]) (silt `(list path)`~[/b]))))
  ==
++  test-know-edit-ok
  =/  gs=(list [g=@t ships=(set @p) held=?])
    ~[['~zod' (silt ~[~zod]) &] ['fr' (silt ~[~nec ~bud]) &] ['off' (silt ~[~nec]) |]]
  ;:  weld
    (expect-eq !>(&) !>((know-edit-ok:ls ~nec gs ~ (my ~[['fr' 'edit']]))))
    (expect-eq !>(&) !>((know-edit-ok:ls ~zod gs (my ~[['~zod' 'edit']]) ~)))
    (expect-eq !>(|) !>((know-edit-ok:ls ~nec gs ~ (my ~[['fr' 'read']]))))
    (expect-eq !>(|) !>((know-edit-ok:ls ~nec gs ~ (my ~[['off' 'edit']]))))
    (expect-eq !>(|) !>((know-edit-ok:ls ~wes gs ~ (my ~[['fr' 'edit']]))))
  ==
::  a memory's folder half comes from the folders its grant-via names.
::  /a shared edit with ~zod. /a/m hand-granted read to ~zod, with no
::  grant-via (culled when it turned sensitive, or saved sensitive after
::  the share): /a still gives edit by +grants-above, and nothing here.
++  test-via-grants
  =/  grants=(map path (map @t @t))
    %-  my
    :~  [/a (my ~[['~zod' 'edit']])]
        [/a/b (my ~[['~nec' 'read']])]
        [/c (my ~[['~zod' 'read'] ['~nec' 'edit']])]
    ==
  =/  gs=(list [g=@t ships=(set @p) held=?])  ~[['~zod' (silt ~[~zod]) &]]
  =/  own=(map @t @t)  (my ~[['~zod' 'read']])
  ;:  weld
    (expect-eq !>((my ~[['~zod' 'edit']])) !>((grants-above:ls grants /a/m)))
    (expect-eq !>(*(map @t @t)) !>((via-grants:ls grants ~)))
    (expect-eq !>(&) !>((know-edit-ok:ls ~zod gs own (grants-above:ls grants /a/m))))
    (expect-eq !>(|) !>((know-edit-ok:ls ~zod gs own (via-grants:ls grants ~))))
    (expect-eq !>((my ~[['~zod' 'edit']])) !>((via-grants:ls grants ~[/a])))
    (expect-eq !>((my ~[['~nec' 'read']])) !>((via-grants:ls grants ~[/a/b])))
    (expect-eq !>((my ~[['~zod' 'edit'] ['~nec' 'edit']])) !>((via-grants:ls grants ~[/a /c])))
    (expect-eq !>((my ~[['~zod' 'edit'] ['~nec' 'edit']])) !>((via-grants:ls grants ~[/c /a])))
    (expect-eq !>(*(map @t @t)) !>((via-grants:ls grants ~[/gone])))
  ==
::  a memory's grant-via keeps the groups each folder granted it to. /a
::  shared edit with ~zod before /a/m was saved sensitive, then granted
::  it to ~nec. /a/b granted it read to ~zod. ~zod reads and cannot
::  edit. Folder by folder, a page's list counts /a's edit for ~zod.
++  test-gv-grants
  =/  grants=(map path (map @t @t))
    (my ~[[/a (my ~[['~zod' 'edit'] ['~nec' 'read']])] [/a/b (my ~[['~zod' 'read']])]])
  =/  gv=(map path (set @t))  (my ~[[/a (silt ~['~nec'])] [/a/b (silt ~['~zod'])]])
  ;:  weld
    %+  expect-eq  !>((my ~[['~zod' 'read'] ['~nec' 'read']]))
    !>((gv-grants:ls grants gv))
    %+  expect-eq  !>((my ~[['~zod' 'edit'] ['~nec' 'read']]))
    !>((via-grants:ls grants ~[/a /a/b]))
    (expect-eq !>(*(map @t @t)) !>((gv-grants:ls grants ~)))
    (expect-eq !>(~[/a/b]) !>((vias-to:ls gv '~zod')))
    (expect-eq !>(~[/a]) !>((vias-to:ls gv '~nec')))
    (expect-eq !>(`(list path)`~) !>((vias-to:ls gv '~bus')))
  ==
::  an unshare drops the folder's grant to the group, and the folder
::  once it names no group
++  test-gv-drop
  =/  gv=(map path (set @t))  (my ~[[/a (silt ~['h' 'nec'])] [/a/b (silt ~['nec'])]])
  ;:  weld
    %+  expect-eq  !>((my ~[[/a (silt ~['h' 'nec'])]]))
    !>((gv-drop:ls gv /a/b 'nec'))
    %+  expect-eq  !>((my ~[[/a (silt ~['h'])] [/a/b (silt ~['nec'])]]))
    !>((gv-drop:ls gv /a 'nec'))
    (expect-eq !>(gv) !>((gv-drop:ls gv /a/b 'h')))
    (expect-eq !>(gv) !>((gv-drop:ls gv /c 'nec')))
  ==
::
::  ==  moving shared files and folders  ==
::
++  gw-comet
  ^-  @p
  ~foppel-fitdyn-doznux-fithut--somdur-famdev-forpet-daplyd
++  test-move-path-and-holds-under
  =/  pre=path  /apps/l/page/notes/foo
  =/  nxt=path  /apps/l/page/notes/bar
  =/  raw=holds:ls
    %-  raw-holds-of:ls
    :~  :*  (silt ~[bus gw-comet])
            (silt `(list path)`~[/apps/l/page/notes/foo/code /apps/l/page/other/code])
            (silt ~[/apps/l/page/notes/foo/code])
            ~
        ==
    ==
  =/  sub=holds:ls  (holds-under:ls raw pre)
  ;:  weld
    (expect-eq !>(`(unit path)``/apps/l/page/notes/bar/code) !>((move-path:ls pre nxt /apps/l/page/notes/foo/code)))
    (expect-eq !>(`(unit path)`~) !>((move-path:ls pre nxt /apps/l/page/notes/foo)))
    (expect-eq !>(`(unit path)`~) !>((move-path:ls pre nxt /apps/l/page/notes/foobar/code)))
    (expect-eq !>((malt ~[[/apps/l/page/notes/foo/code 'edit']])) !>((~(got by sub) bus)))
    (expect-eq !>((malt ~[[/apps/l/page/notes/foo/code 'edit']])) !>((~(got by sub) gw-comet)))
  ==
++  test-holds-moves-page-and-folder
  =/  op=path  /apps/l/page/docs
  =/  np=path  /apps/l/page/handbook
  ::  shared folder renamed: folder dir-index moves once; folder-covered
  ::  child pages and subfolders are omitted, while a page with a wider
  ::  own edit grant still gets its own notice.
  =/  pre=holds:ls
    %-  holds-under:ls
    :_  op
    %-  raw-holds-of:ls
    :~  :*  (silt ~[bus])
            (silt `(list path)`~[/apps/l/page/docs/a/code /apps/l/page/docs/sub/p/code /apps/l/page/docs/b/code])
            (silt ~[/apps/l/page/docs/b/code])
            (malt `(list [path @t])`~[[/apps/l/page/docs/dir-index 'read'] [/apps/l/page/docs/sub/dir-index 'read']])
        ==
    ==
  =/  raw1=holds:ls
    %-  raw-holds-of:ls
    :~  :*  (silt ~[bus])
            (silt `(list path)`~[/apps/l/page/handbook/a/code /apps/l/page/handbook/sub/p/code /apps/l/page/handbook/b/code])
            (silt ~[/apps/l/page/handbook/b/code])
            (malt `(list [path @t])`~[[/apps/l/page/handbook/dir-index 'read'] [/apps/l/page/handbook/sub/dir-index 'read']])
        ==
    ==
  =/  post=holds:ls  (holds-under:ls raw1 np)
  =/  h1=holds:ls  (~(run by raw1) holds-trim:ls)
  =/  res  (holds-moves:ls pre post h1 op np)
  ::  hand-shared page moved into an already-shared folder (which did not
  ::  move) still gets a move notice so the recipient drops its old entry.
  =/  in-pre=holds:ls
    (malt ~[[bus (malt ~[[/apps/l/page/notes/foo/code 'read']])]])
  =/  in-post=holds:ls
    (malt ~[[bus (malt ~[[/apps/l/page/docs/foo/code 'read']])]])
  =/  in-h1=holds:ls
    (malt ~[[bus (malt ~[[/apps/l/page/docs/dir-index 'read']])]])
  =/  in-res  (holds-moves:ls in-pre in-post in-h1 /apps/l/page/notes/foo /apps/l/page/docs/foo)
  ::  subfolder renamed inside an already-shared folder sends one folder
  ::  move notice and omits its covered child pages.
  =/  sub-pre=holds:ls
    (malt ~[[bus (malt `(list [path @t])`~[[/apps/l/page/docs/sub/dir-index 'read'] [/apps/l/page/docs/sub/p/code 'read']])]])
  =/  sub-post=holds:ls
    (malt ~[[bus (malt `(list [path @t])`~[[/apps/l/page/docs/sub2/dir-index 'read'] [/apps/l/page/docs/sub2/p/code 'read']])]])
  =/  sub-res  (holds-moves:ls sub-pre sub-post in-h1 /apps/l/page/docs/sub /apps/l/page/docs/sub2)
  ;:  weld
    %+  expect-eq
      !>  ^-  (list move-job:ls)
          :~  [bus /apps/l/page/docs/dir-index /apps/l/page/handbook/dir-index 'read']
              [bus /apps/l/page/docs/b/code /apps/l/page/handbook/b/code 'edit']
          ==
      !>(mov.res)
    (expect-eq !>(~) !>(add.res))
    (expect-eq !>(~) !>(del.res))
    %+  expect-eq
      !>  ^-  (list move-job:ls)
          ~[[bus /apps/l/page/notes/foo/code /apps/l/page/docs/foo/code 'read']]
      !>(mov.in-res)
    %+  expect-eq
      !>  ^-  (list move-job:ls)
          ~[[bus /apps/l/page/docs/sub/dir-index /apps/l/page/docs/sub2/dir-index 'read']]
      !>(mov.sub-res)
  ==
++  test-holds-moves-out-of-folder
  ::  hand-shared page (own read) in edit folder moved out: moves at read.
  ::  folder-only page moved out: revoked (del).
  =/  op=path  /apps/l/page/docs/p
  =/  np=path  /apps/l/page/out/p
  =/  pre=holds:ls
    (malt ~[[bus (malt ~[[/apps/l/page/docs/p/code 'edit']])] [nec (malt ~[[/apps/l/page/docs/p/code 'edit']])]])
  =/  post=holds:ls
    (malt ~[[bus (malt ~[[/apps/l/page/out/p/code 'read']])]])
  =/  res  (holds-moves:ls pre post post op np)
  ;:  weld
    (expect-eq !>(`(list move-job:ls)`~[[bus /apps/l/page/docs/p/code /apps/l/page/out/p/code 'read']]) !>(mov.res))
    (expect-eq !>(~) !>(add.res))
    (expect-eq !>(`(list [@p path])`~[[nec /apps/l/page/docs/p/code]]) !>(del.res))
  ==
++  test-move-entry
  =/  now=@da  ~2026.5.1
  =/  base=shared:ls
    :~  [zod /apps/l/page/notes/foo/code 'edit' ~2026.1.1]
        [zod /apps/l/page/docs/dir-index 'read' ~2026.1.1]
    ==
  ::  hand-shared page renamed: replaces old with new
  =/  s1=shared:ls  (move-entry:ls base zod /apps/l/page/notes/foo/code /apps/l/page/notes/bar/code 'edit' now |)
  ::  page moved inside already-shared folder: old gone, no duplicate page entry
  =/  s2=shared:ls  (move-entry:ls base zod /apps/l/page/notes/foo/code /apps/l/page/docs/foo/code 'read' now |)
  ::  linked page moved: old gone, not added back to shared with me
  =/  s3=shared:ls  (move-entry:ls base zod /apps/l/page/notes/foo/code /apps/l/page/notes/bar/code 'edit' now &)
  ::  folder renamed: replaces old dir-index with new dir-index
  =/  s4=shared:ls  (move-entry:ls base zod /apps/l/page/docs/dir-index /apps/l/page/handbook/dir-index 'read' now |)
  ;:  weld
    (expect-eq !>(2) !>((lent s1)))
    (expect-eq !>(`path`/apps/l/page/notes/bar/code) !>(pax:(snag 0 s1)))
    (expect-eq !>(1) !>((lent s2)))
    (expect-eq !>(`path`/apps/l/page/docs/dir-index) !>(pax:(snag 0 s2)))
    (expect-eq !>(1) !>((lent s3)))
    (expect-eq !>(2) !>((lent s4)))
    (expect-eq !>(`path`/apps/l/page/handbook/dir-index) !>(pax:(snag 0 s4)))
  ==
++  test-moved-resolve
  =/  mv=(list [[@p path] path])  ~
  =.  mv  (moved-put:ls mv zod /apps/l/page/a/code /apps/l/page/b/code)
  =.  mv  (moved-put:ls mv zod /apps/l/page/b/code /apps/l/page/c/code)
  =.  mv  (moved-put:ls mv zod /apps/l/page/docs/dir-index /apps/l/page/handbook/dir-index)
  ::  cycle guard: x -> y -> x terminates safely
  =/  cyc=(list [[@p path] path])
    :~  [[zod /apps/l/page/x/code] /apps/l/page/y/code]
        [[zod /apps/l/page/y/code] /apps/l/page/x/code]
    ==
  ;:  weld
    (expect-eq !>(`(unit path)``/apps/l/page/c/code) !>((moved-resolve:ls mv zod /apps/l/page/a/code)))
    (expect-eq !>(`(unit path)``/apps/l/page/handbook/sub/p/code) !>((moved-resolve:ls mv zod /apps/l/page/docs/sub/p/code)))
    (expect-eq !>(`(unit path)`~) !>((moved-resolve:ls mv bus /apps/l/page/a/code)))
    (expect-eq !>(`(unit path)`~) !>((moved-resolve:ls cyc zod /apps/l/page/x/code)))
  ==
++  test-fold-and-sent-move
  =/  fs=(list fold:ls)  (fold-add:ls ~ nec /f `fold-rows ~2026.1.1)
  =/  sub-rows=(map @t title-row:ls)
    (malt ~[['/f/sub/b' [20 'B']]])
  =.  fs  (fold-add:ls fs nec /f/sub `sub-rows ~2026.1.1)
  =/  fs1=(list fold:ls)  (fold-move:ls fs nec /f /g)
  =/  g=fold:ls  (need (fold-get:ls fs1 nec /g))
  =/  gsub=fold:ls  (need (fold-get:ls fs1 nec /g/sub))
  =/  st=sent:ls  (sent-put:ls [%1 ~] [nec /apps/l/page/a/code 'pls' ~2026.1.1])
  =.  st  (sent-put:ls st [nec /apps/l/page/docs/p/code 'pls' ~2026.1.1])
  =/  st1=sent:ls  (sent-move:ls st nec /apps/l/page/a/code /apps/l/page/b/code)
  =/  st2=sent:ls  (sent-move:ls st1 nec /apps/l/page/docs/dir-index /apps/l/page/handbook/dir-index)
  ;:  weld
    (expect-eq !>(~) !>((fold-get:ls fs1 nec /f)))
    (expect-eq !>(~) !>((fold-get:ls fs1 nec /f/sub)))
    (expect-eq !>(&) !>((~(has by late.g) '/g/a')))
    (expect-eq !>(&) !>((~(has by seen.g) '/g/sub/b')))
    (expect-eq !>(&) !>((~(has by late.gsub) '/g/sub/b')))
    (expect-eq !>(|) !>((sent-has:ls st1 nec /apps/l/page/a/code)))
    (expect-eq !>(&) !>((sent-has:ls st1 nec /apps/l/page/b/code)))
    (expect-eq !>(|) !>((sent-has:ls st2 nec /apps/l/page/docs/p/code)))
    (expect-eq !>(&) !>((sent-has:ls st2 nec /apps/l/page/handbook/p/code)))
  ==
++  test-decode-move-job
  =/  j=move-job:ls  [bus /apps/l/page/a/code /apps/l/page/b/code 'edit']
  =/  q=move-queued:ls  [7 j]
  ;:  weld
    (expect-eq !>(`(unit move-queued:ls)``q) !>((decode-move-job:ls q)))
    (expect-eq !>(`(unit move-queued:ls)``[0 j]) !>((decode-move-job:ls j)))
    (expect-eq !>(`(unit move-queued:ls)`~) !>((decode-move-job:ls %bad)))
  ==
++  test-groundwire-comet-recipient
  =/  gname=@t  'foppel-fitdyn-doznux-fithut--somdur-famdev-forpet-daplyd'
  =/  grp=@ta  'foppel-fitdyn-doznux-fithut--somdur-famdev-forpet-daplyd.grp'
  =/  h0=holds:ls
    (raw-holds-of:ls ~[[(silt ~[gw-comet]) (silt ~[/apps/l/page/a/code]) (silt ~[/apps/l/page/a/code]) ~]])
  =/  h1=holds:ls
    (raw-holds-of:ls ~[[(silt ~[gw-comet]) (silt ~[/apps/l/page/b/code]) (silt ~[/apps/l/page/b/code]) ~]])
  =/  res  (holds-moves:ls h0 h1 h1 /apps/l/page/a /apps/l/page/b)
  ;:  weld
    (expect-eq !>(&) !>((is-comet:ls gw-comet)))
    (expect-eq !>(&) !>(((sane %tas) gname)))
    (expect-eq !>(&) !>(((sane %ta) grp)))
    (expect-eq !>(`(unit @p)``gw-comet) !>((ship-group:ls gname (silt ~[gw-comet]))))
    (expect-eq !>(~[gname]) !>((ban-groups:ls (silt ~[gw-comet]) ~[[grp (silt ~[gw-comet])]])))
    (expect-eq !>(`(list move-job:ls)`~[[gw-comet /apps/l/page/a/code /apps/l/page/b/code 'edit']]) !>(mov.res))
  ==
::  Bug 6: +page-edit-ok honors all 4 page edit grant forms and rejects read/non-members
++  test-page-edit-ok
  =/  sb=path  /apps/l
  =/  froad=*  [%& %& /apps/l/page/notes/a %code]
  =/  pdroad=*  [%& %| /apps/l/page/notes/a]
  =/  foldroad=*  [%& %| /apps/l/page/notes]
  =/  rootroad=*  [%& %| /apps/l/page]
  =/  approad=*   [%& %| /apps/l]
  =/  shiproad=*  [%& %| /]
  =/  otherroad=*  [%& %| /apps/l/page/other]
  =/  knowroad=*  [%& %| /apps/l/know/vault/notes]
  ;:  weld
    ::  direct /code file make grant
    (expect-eq !>(&) !>((page-edit-ok:ls sb bus /notes/a ~[[(sy ~[bus]) (sy ~[froad])]])))
    ::  page dir make grant
    (expect-eq !>(&) !>((page-edit-ok:ls sb bus /notes/a ~[[(sy ~[bus]) (sy ~[pdroad])]])))
    ::  ancestor folder make grant
    (expect-eq !>(&) !>((page-edit-ok:ls sb bus /notes/a ~[[(sy ~[bus]) (sy ~[foldroad])]])))
    ::  root /page dir make grant
    (expect-eq !>(&) !>((page-edit-ok:ls sb bus /notes/a ~[[(sy ~[bus]) (sy ~[rootroad])]])))
    ::  app root and whole-ship dir make grants honored by kernel
    (expect-eq !>(&) !>((page-edit-ok:ls sb bus /notes/a ~[[(sy ~[bus]) (sy ~[approad])]])))
    (expect-eq !>(&) !>((page-edit-ok:ls sb bus /notes/a ~[[(sy ~[bus]) (sy ~[shiproad])]])))
    ::  sibling folder make grant does NOT authorize /notes/a
    (expect-eq !>(|) !>((page-edit-ok:ls sb bus /notes/a ~[[(sy ~[bus]) (sy ~[otherroad])]])))
    ::  knowledge folder make grant does NOT authorize a page
    (expect-eq !>(|) !>((page-edit-ok:ls sb bus /notes/a ~[[(sy ~[bus]) (sy ~[knowroad])]])))
    ::  read-only (empty make set) rejected
    (expect-eq !>(|) !>((page-edit-ok:ls sb bus /notes/a ~[[(sy ~[bus]) ~]])))
    ::  non-member ship rejected
    (expect-eq !>(|) !>((page-edit-ok:ls sb nec /notes/a ~[[(sy ~[bus]) (sy ~[froad])]])))
    ::  empty page path rejected
    (expect-eq !>(|) !>((page-edit-ok:ls sb bus ~ ~[[(sy ~[bus]) (sy ~[rootroad])]])))
  ==
::  Feature #11: +ask-target, +ask-kind, +share-name, and +hold-mode for single shared Knowledge entries
++  test-ask-target-know
  =/  sb=path  /apps/l
  =/  kentry=path  /apps/l/know/vault/team/note/entry
  =/  kdir=path  /apps/l/know/vault/team/'dir-index'
  =/  pfile=path  /apps/l/page/notes/a/code
  =/  pdir=path  /apps/l/page/notes/'dir-index'
  =/  ps-direct=(map path @t)  (my ~[[kentry 'read']])
  =/  ps-folder=(map path @t)  (my ~[[kdir 'read']])
  =/  ps-folder-edit=(map path @t)  (my ~[[kdir 'edit']])
  ;:  weld
    ::  pages (file & folder) and single live knowledge entry accepted
    (expect-eq !>(`[%page /notes/a |]) !>((ask-target:ls sb pfile)))
    (expect-eq !>(`[%page /notes &]) !>((ask-target:ls sb pdir)))
    (expect-eq !>(`[%know /team/note |]) !>((ask-target:ls sb kentry)))
    ::  knowledge folder dir-index, sensitive, own-grants, trash-vault rejected
    (expect-eq !>(~) !>((ask-target:ls sb kdir)))
    (expect-eq !>(~) !>((ask-target:ls sb /apps/l/know/vault/team/note/sensitive)))
    (expect-eq !>(~) !>((ask-target:ls sb /apps/l/know/vault/team/note/'own-grants')))
    (expect-eq !>(~) !>((ask-target:ls sb /apps/l/know/trash-vault/team/note/entry)))
    (expect-eq !>(~) !>((ask-target:ls sb /apps/l/know/vault/entry)))
    ::  ask-kind and share-name formatting
    (expect-eq !>('know') !>((ask-kind:ls kentry)))
    (expect-eq !>('page') !>((ask-kind:ls pfile)))
    (expect-eq !>('team/note') !>((share-name:ls kentry)))
    (expect-eq !>('team/') !>((share-name:ls kdir)))
    ::  hold-mode recognizes direct read-only memory AND memory inside read-only folder
    (expect-eq !>(`'read') !>((hold-mode:ls ps-direct kentry)))
    (expect-eq !>(`'read') !>((hold-mode:ls ps-folder kentry)))
    (expect-eq !>(`'edit') !>((hold-mode:ls ps-folder-edit kentry)))
  ==
++  test-default-groups-and-merge
  =/  base-pub=json
    :-  %o
    %-  my
    :~  ['make' a+~]
        :-  'poke'
        :-  %a
        :~  s+'/access.sig'  s+'/comments.sig'  s+'/forum.sig'
            s+'/know.sig'    s+'/page-edit.sig'  s+'/shares.sig'
        ==
        ['peek' a+~[s+'/pub/']]
    ==
  =/  want-def=json
    [%o (my ~[['/public' base-pub] ['/lattice/' [%o ~]]])]
  =/  with-pub=json
    (public-how-json:ls ~['/page/z/data' '/page/a/data'] ~['/forum/boards/b/pub/'])
  =/  want-with-pub=json
    :-  %o
    %-  my
    :~  ['make' a+~]
        :-  'poke'
        :-  %a
        :~  s+'/access.sig'  s+'/comments.sig'  s+'/forum.sig'
            s+'/know.sig'    s+'/page-edit.sig'  s+'/shares.sig'
        ==
        :-  'peek'
        :-  %a
        :~  s+'/forum/boards/b/pub/'  s+'/page/a/data'
            s+'/page/z/data'          s+'/pub/'
        ==
    ==
  =/  ent=json  [%o (my ~[['nec' [%o ~]]])]
  =/  extra-cur=json
    [%o (my ~[['/other' [%o ~]] ['/public' with-pub]])]
  ;:  weld
    (expect-eq !>(base-pub) !>(default-public-how:ls))
    (expect-eq !>(want-def) !>(default-groups-json:ls))
    (expect-eq !>(want-with-pub) !>(with-pub))
    ::  empty cur + empty ph still guarantees /public and /lattice/
    (expect-eq !>(want-def) !>((merge-groups-json:ls [%o ~] [%o ~] [%o ~])))
    ::  empty ph keeps existing non-empty /public and unrelated keys
    %+  expect-eq
      !>(`json`[%o (my ~[['/other' [%o ~]] ['/public' with-pub] ['/lattice/' ent]])])
      !>((merge-groups-json:ls extra-cur ent [%o ~]))
    ::  non-empty ph replaces /public and keeps unrelated keys
    %+  expect-eq
      !>(`json`[%o (my ~[['/other' [%o ~]] ['/public' base-pub] ['/lattice/' ent]])])
      !>((merge-groups-json:ls extra-cur ent base-pub))
    ::  null (~) or non-object cur/ph never crashes and yields default /public
    (expect-eq !>(want-def) !>((merge-groups-json:ls ~ [%o ~] ~)))
    (expect-eq !>(want-def) !>((merge-groups-json:ls [%s 'bad'] [%o ~] [%a ~])))
    %+  expect-eq
      !>(`json`[%o (my ~[['/public' with-pub] ['/lattice/' ent]])])
      !>((merge-groups-json:ls ~ ent with-pub))
  ==
++  test-decode-add-job
  =/  j1=add-job:ls  [~nec [%add /apps/l/page/a/code 'edit']]
  =/  j2=add-job:ls  [~bud [%dir /apps/l/page/a/'dir-index' 'read']]
  ;:  weld
    (expect-eq !>(`j1) !>((decode-add-job:ls j1)))
    (expect-eq !>(`j2) !>((decode-add-job:ls j2)))
    (expect-eq !>(~) !>((decode-add-job:ls [%bad 123])))
  ==
--
