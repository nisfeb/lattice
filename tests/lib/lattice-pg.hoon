::  Unit tests for /lib/lattice-pg, the page standard library.
::  Run with:  -test /=grubbery=/tests/lib/lattice-pg ~
::
::  +deg-micro / +micro-deg exist so +live-location can compute a map bounding
::  box WITHOUT parsing coordinates as floating point. If they are wrong the
::  page silently renders no map (an empty tape is a valid render), so the
::  round trip is worth pinning.
::
/+  *test, pg=lattice-pg
|%
::  +conflict-name: one segment under conflicts/, injective over names
++  test-conflict-name
  ;:  weld
    (expect-eq !>('conflicts/a-b-rev3') !>((conflict-name:pg 'a/b' 3)))
    (expect-eq !>('conflicts/a~db-rev3') !>((conflict-name:pg 'a-b' 3)))
    (expect-eq !>('conflicts/x~~y-rev1234') !>((conflict-name:pg 'x~y' 1.234)))
    ::  the pairs a dash-for-slash flattening sent to one name
    %+  expect-eq  !>(|)
    !>(=((conflict-name:pg 'a/-b' 1) (conflict-name:pg 'a-/b' 1)))
    %+  expect-eq  !>(|)
    !>(=((conflict-name:pg 'a/~db' 1) (conflict-name:pg 'a-b' 1)))
  ==
++  test-deg-micro
  ;:  weld
    (expect-eq !>(`(unit @sd)`[~ (sun:si 51.500.700)]) !>((deg-micro:pg "51.5007")))
    (expect-eq !>(`(unit @sd)`[~ (new:si | 124.600)]) !>((deg-micro:pg "-0.1246")))
    ::  no fractional part at all
    (expect-eq !>(`(unit @sd)`[~ (sun:si 12.000.000)]) !>((deg-micro:pg "12")))
    ::  more than six decimals is truncated, not rejected
    (expect-eq !>(`(unit @sd)`[~ (sun:si 1.234.567)]) !>((deg-micro:pg "1.2345678")))
    ::  junk is refused rather than guessed at
    (expect-eq !>(`(unit @sd)`~) !>((deg-micro:pg "")))
    (expect-eq !>(`(unit @sd)`~) !>((deg-micro:pg "north")))
  ==
::  the round trip is what the bbox depends on
++  test-micro-deg-round-trip
  ;:  weld
    (expect-eq !>("51.500700") !>((micro-deg:pg (sun:si 51.500.700))))
    (expect-eq !>("-0.124600") !>((micro-deg:pg (new:si | 124.600))))
    ::  a small fraction keeps its leading zeros. Dropping them would move
    ::  the position by kilometres
    (expect-eq !>("0.000001") !>((micro-deg:pg (sun:si 1))))
  ==
++  test-split-on
  ;:  weld
    (expect-eq !>(`(list tape)`~["a" "b" "c"]) !>((split-on:pg "a,b,c" ',')))
    (expect-eq !>(`(list tape)`~["solo"]) !>((split-on:pg "solo" ',')))
    (expect-eq !>(`(list tape)`~["" ""]) !>((split-on:pg "," ',')))
  ==
::  +live-location is a state machine whose state is its own last render, so
::  it is testable as a pure gate. Feed each result's dat back in as the next
::  call's dat. What matters most is what each state REFUSES to contain.
::
++  test-live-location-flow
  =/  t0=@da  ~2026.8.2..10.00.00
  =/  r1  (live-location:pg [~ 'cmd=51.50000,7.25000,10,60'] ~ t0 /w "W")
  =/  b1=tape  (trip ;;(@t (need dat.r1)))
  =/  r2  (live-location:pg [~ 'cmd=51.50500,7.25500,10,60'] [~ (crip b1)] (add t0 ~m5) /w "W")
  =/  b2=tape  (trip ;;(@t (need dat.r2)))
  =/  r3  (live-location:pg [~ 'cmd=stop'] [~ (crip b2)] (add t0 ~m10) /w "W")
  =/  b3=tape  (trip ;;(@t (need dat.r3)))
  =/  r4  (live-location:pg ~ [~ (crip b2)] (add t0 ~d1) /w "W")
  =/  b4=tape  (trip ;;(@t (need dat.r4)))
  ;:  weld
    ::  first share: position renders, no trail yet, wake armed for expiry
    (expect-eq !>(%.y) !>(?=(^ (find "51.50000, 7.25000" b1))))
    (expect-eq !>(%.y) !>(?=(~ (find "<circle" b1))))
    (expect-eq !>(%.y) !>(?=(^ wake.r1)))
    ::  second share from a new position, 0.005 deg away and INSIDE the map's
    ::  0.008-deg half-span. (A first draft moved 0.01 deg and the dot was
    ::  correctly clipped as off-map, which failed the test and proved the
    ::  clipping.) The old position is now the trail. It is drawn as an
    ::  overlay dot, kept in state, never sent to the tile host. The iframe
    ::  src carries only the CURRENT position.
    (expect-eq !>(%.y) !>(?=(^ (find "<circle" b2))))
    (expect-eq !>(%.y) !>(?=(^ (find "51.50000,7.25000" b2))))
    (expect-eq !>(%.y) !>(?=(^ (find "51.50500, 7.25500" b2))))
    ::  stop: no positions, no trail, no map. Current AND past are erased
    (expect-eq !>(%.y) !>(?=(~ (find "51.5" b3))))
    (expect-eq !>(%.y) !>(?=(~ (find "<iframe" b3))))
    (expect-eq !>(%.y) !>(?=(^ (find "No position is being broadcast" b3))))
    ::  expiry (no command, past the deadline): identical erasure. A history
    ::  of where you were is exactly as sensitive as where you are
    (expect-eq !>(%.y) !>(?=(~ (find "51.5" b4))))
    (expect-eq !>(%.y) !>(?=(~ (find "openstreetmap" b4))))
    (expect-eq !>(%.y) !>(?=(^ (find "No position is being broadcast" b4))))
  ==
::  both ends of the digit range, and a byte just below it
++  test-tape-num
  ;:  weld
    (expect-eq !>(`(unit @ud)`[~ 90]) !>((tape-num:pg "90")))
    (expect-eq !>(`(unit @ud)`~) !>((tape-num:pg "/")))
  ==
::  +live-location, one rule per test (hoon-mutate, 2026-09-26: 23 of its
::  mutants survived the flow test above). +ll runs it at t0 unless told
::  otherwise; +body is the render as a tape.
++  t0  ~2026.8.2..10.00.00
++  ll
  |=  [cmd=@t prev=(unit tape) now=@da]
  (live-location:pg ?:(=('' cmd) ~ `cmd) ?~(prev ~ `(crip u.prev)) now /w "W")
++  body  |=(r=result:pg ^-(tape (trip ;;(@t (need dat.r)))))
++  on    |=([n=tape r=result:pg] ?=(^ (find n (body r))))
++  dark  |=(r=result:pg (on "No position is being broadcast" r))
::  a coordinate is digits, '-' and '.', 1 to 24 of them. '<' is above '9'
++  test-loc-coordinates
  ;:  weld
    (expect-eq !>(&) !>((dark (ll 'cmd=,7.25' ~ t0))))
    (expect-eq !>(&) !>((dark (ll 'cmd=<b>,7.25' ~ t0))))
    (expect-eq !>(&) !>((dark (ll 'cmd=51/5,7.25' ~ t0))))
    (expect-eq !>(&) !>((on "-0.1246, 59.9" (ll 'cmd=-0.1246,59.9' ~ t0))))
    (expect-eq !>(&) !>((on "1.0000000000000000000000," (ll (crip "cmd=1.{(reap 22 '0')},7") ~ t0))))
    (expect-eq !>(&) !>((dark (ll (crip "cmd=1.{(reap 23 '0')},7") ~ t0))))
  ==
::  two fields share for the default hour; a third is the accuracy, a fourth
::  the minutes
++  test-loc-fields
  ;:  weld
    (expect-eq !>(`(unit @dr)`[~ ~h1]) !>(wake:(ll 'cmd=51.5,7.25' ~ t0)))
    (expect-eq !>(&) !>((on "accurate to about 10 m" (ll 'cmd=51.5,7.25,10' ~ t0))))
    (expect-eq !>(`(unit @dr)`[~ ~m15]) !>(wake:(ll 'cmd=51.5,7.25,10,15' ~ t0)))
  ==
::  the accuracy lands in the state comment, so one that could end it or
::  split its fields is dropped and the position still shows
++  test-loc-accuracy-alphabet
  =/  r  (ll 'cmd=51.5,7.25,1--><b>x|9;' ~ t0)
  ;:  weld
    (expect-eq !>(&) !>((on "51.5, 7.25" r)))
    (expect-eq !>(|) !>((on "<b>x" r)))
    (expect-eq !>(|) !>((on "accurate to about" r)))
  ==
::  a share ends AT its deadline, not a moment after
++  test-loc-deadline
  =/  b1=tape  (body (ll 'cmd=51.5,7.25,10,15' ~ t0))
  ;:  weld
    (expect-eq !>(&) !>((on "51.5, 7.25" (ll '' `b1 (add t0 (sub ~m15 ~s1))))))
    (expect-eq !>(&) !>((dark (ll '' `b1 (add t0 ~m15)))))
  ==
::  a page stored before the trail existed has four fields, and still shows
++  test-loc-old-state
  =/  old=tape  "<!--loc 51.5|7.25||{(scow %da (add t0 ~h1))}-->"
  (expect-eq !>(&) !>((on "51.5, 7.25" (ll '' `old t0))))
::  the trail keeps every earlier position, and a move in lat OR lon alone
::  files one
++  test-loc-trail
  =/  b1=tape  (body (ll 'cmd=51.50000,7.25000' ~ t0))
  =/  b2=tape  (body (ll 'cmd=51.50100,7.25000' `b1 t0))
  =/  b3=tape  (body (ll 'cmd=51.50100,7.25100' `b2 t0))
  ;:  weld
    (expect-eq !>(&) !>(?=(^ (find "51.50000,7.25000" b2))))
    (expect-eq !>(&) !>(?=(^ (find "51.50100,7.25000;51.50000,7.25000" b3))))
  ==
::  a trail point exactly on the map's edge is drawn; one past it is not
++  test-loc-trail-edge
  =/  b1=tape  (body (ll 'cmd=51.500000,7.25' ~ t0))
  =/  b1x=tape  (body (ll 'cmd=51.499840,7.25' ~ t0))
  ;:  weld
    (expect-eq !>(&) !>((on "cy=\"100\"" (ll 'cmd=51.508000,7.25' `b1 t0))))
    (expect-eq !>(&) !>(?=(~ (find "<circle" (body (ll 'cmd=51.508000,7.25' `b1x t0))))))
  ==
::  +style-text: a theme cannot end its own <style> element
++  test-style-text
  ;:  weld
    %+  expect-eq  !>("body\{color:red}")
      !>((style-text:pg 'body{color:red}'))
    %+  expect-eq  !>("a\{}<\\/style><script>x<\\/script>")
      !>((style-text:pg 'a{}</style><script>x</script>'))
    %+  expect-eq  !>('a::after{content:"<\\/"}')
      !>((crip (style-text:pg 'a::after{content:"</"}')))
    (expect-eq !>(|) !>(?=(^ (find "</" (style-text:pg 'x</STYLE></style</')))))
  ==
::  +folder-index: node names are markup-escaped, not spliced raw
++  test-folder-index-escapes-names
  =/  deps=(list [path *])
    ~[[/page/site `(list entry:pg)`~[[/ok %.y] [/'x"><b id=v02>' %.y]]]]
  =/  r  (folder-index:pg deps /site)
  =/  out=tape  (trip ;;(@t (need dat.r)))
  ;:  weld
    (expect-eq !>(&) !>(?=(^ (find "/ok\">ok</a>" out))))
    (expect-eq !>(|) !>(?=(^ (find "<b id=v02>" out))))
    (expect-eq !>(&) !>(?=(^ (find "&lt;b id=v02&gt;" out))))
  ==
::  +folder-index: skips top-level /index and /theme while listing content pages
++  test-folder-index-skips-index-and-theme
  =/  deps=(list [path *])
    :~  :-  /page/site
        `(list entry:pg)`~[[/index %.y] [/theme %.y] [/about %.y] [/welcome %.y] [/sub/guide %.y]]
    ==
  =/  r  (folder-index:pg deps /site)
  =/  out=tape  (trip ;;(@t (need dat.r)))
  ;:  weld
    (expect-eq !>(&) !>(?=(^ (find "/site/about\">about</a>" out))))
    (expect-eq !>(&) !>(?=(^ (find "/site/welcome\">welcome</a>" out))))
    (expect-eq !>(&) !>(?=(^ (find "/site/sub/guide\">sub/guide</a>" out))))
    (expect-eq !>(|) !>(?=(^ (find "/site/index\"" out))))
    (expect-eq !>(|) !>(?=(^ (find "/site/theme\"" out))))
  ==
::  +fodt: a Writer document's page keeps its XML as data, byte for byte,
::  and renders by its own view-mode
++  test-fodt-result
  =/  f=@t  '<office:document a=\'1\'>\0a\09<text:p>x &amp; y</text:p>'
  =/  r=result:pg  (fodt:pg f)
  ;:  weld
    (expect-eq !>(`(unit *)``f) !>(dat.r))
    (expect-eq !>(`view-mode:pg`%fodt) !>(show.r))
  ==
::  +fods: a spreadsheet's page does the same
++  test-fods-result
  =/  f=@t  '<office:document a=\'1\'>\0a\09<table:table table:name="x &amp; y"/>'
  =/  r=result:pg  (fods:pg f)
  ;:  weld
    (expect-eq !>(`(unit *)``f) !>(dat.r))
    (expect-eq !>(`view-mode:pg`%fods) !>(show.r))
  ==
::  +geojson: a map's page keeps its body and shows as a map
++  test-geojson-result
  =/  f=@t  '{"type":"FeatureCollection","features":[\0a]}\0a'
  =/  r=result:pg  (geojson:pg f)
  ;:  weld
    (expect-eq !>(`(unit *)``f) !>(dat.r))
    (expect-eq !>(`view-mode:pg`%geojson) !>(show.r))
  ==
::  +scad: an OpenSCAD page keeps its source as data and shows as %scad
++  test-scad-result
  =/  s=@t  'w = 30; // [10:100]\0acube([w, 20, 10]);\0a<script>'
  =/  r=result:pg  (scad:pg s)
  ;:  weld
    (expect-eq !>(`(unit *)``s) !>(dat.r))
    (expect-eq !>(`view-mode:pg`%scad) !>(show.r))
  ==
::  +guestbook keeps every signature: the next submission is put before
::  the ones already in the page's data
++  test-guestbook-keeps-entries
  =/  one  (guestbook:pg `'entry=Ann' ~ /g "G")
  =/  two  (guestbook:pg `'entry=Bob' `(need dat.one) /g "G")
  =/  thr  (guestbook:pg `'entry=Cy' `(need dat.two) /g "G")
  =/  h=tape  (trip ;;(@t (need dat.thr)))
  ;:  weld
    (expect-eq !>(`(unit @ud)``0) !>((bind (find "<li>Cy</li><li>Bob</li><li>Ann</li>" h) |=(@ 0))))
    ::  a render with no submission keeps them too
    =/  idle  (guestbook:pg ~ `(need dat.thr) /g "G")
    (expect-eq !>(3) !>((lent (fand "<li>" (trip ;;(@t (need dat.idle)))))))
  ==
::  a browser sends the form url-encoded: the signature is the decoded
::  text of the entry field, escaped
++  test-guestbook-decodes
  =/  h  |=(c=@t (trip ;;(@t (need dat:(guestbook:pg `c ~ /g "G")))))
  ;:  weld
    (expect !>(?=(^ (find "<li>Bob was here!</li>" (h 'entry=Bob+was+here%21')))))
    (expect !>(?=(^ (find "<li>a &amp; b &lt;i&gt;</li>" (h 'entry=a+%26+b+%3Ci%3E')))))
    (expect !>(?=(^ (find "<li>caf\c3\a9</li>" (h 'entry=caf%C3%A9')))))
    ::  another field is not part of the signature
    (expect !>(?=(^ (find "<li>Ann</li>" (h 'entry=Ann&x=1')))))
    ::  a stray percent sign is text
    (expect !>(?=(^ (find "<li>100% sure</li>" (h 'entry=100%+sure')))))
    ::  a control byte cannot break the list
    (expect !>(?=(^ (find "<li>a b</li>" (h 'entry=a%0Ab')))))
    ::  an encoded list tag is text, and the next signature still finds the list
    =/  evil  (guestbook:pg `'entry=%3C%2Ful%3E%3Cul+class%3D%22guestbook%22%3E' ~ /g "G")
    =/  nxt  (trip ;;(@t (need dat:(guestbook:pg `'entry=Zed' `(need dat.evil) /g "G"))))
    (expect-eq !>(2) !>((lent (fand "<li>" nxt))))
  ==
++  test-replace-in
  ;:  weld
    ::  unique replacement
    (expect-eq !>(`(each [@t @ud] [@ud @t])`&+['hello world!' 1]) !>((replace-in:pg 'hello earth!' 'earth' 'world' |)))
    ::  empty old is 400
    (expect-eq !>(`(each [@t @ud] [@ud @t])`|+[400 'old text must not be empty']) !>((replace-in:pg 'abc' '' 'x' |)))
    ::  missing target is 422
    (expect-eq !>(`(each [@t @ud] [@ud @t])`|+[422 'target text not found in page']) !>((replace-in:pg 'abc' 'zzz' 'x' |)))
    ::  ambiguous match without all=true is 409
    (expect-eq !>(`(each [@t @ud] [@ud @t])`|+[409 'target text matched 2 times; include more context or pass all=true']) !>((replace-in:pg 'a b a' 'a' 'z' |)))
    ::  all=true replaces every non-overlapping match
    (expect-eq !>(`(each [@t @ud] [@ud @t])`&+['z b z' 2]) !>((replace-in:pg 'a b a' 'a' 'z' &)))
    ::  overlapping needles ("aa" in "aaa") count once non-overlapping
    (expect-eq !>(`(each [@t @ud] [@ud @t])`&+['Xa' 1]) !>((replace-in:pg 'aaa' 'aa' 'X' |)))
    (expect-eq !>(`(each [@t @ud] [@ud @t])`&+['XX' 2]) !>((replace-in:pg 'aaaa' 'aa' 'X' &)))
    ::  empty replacement deletes the matched substring
    (expect-eq !>(`(each [@t @ud] [@ud @t])`&+['ac' 1]) !>((replace-in:pg 'abc' 'b' '' |)))
  ==
--
