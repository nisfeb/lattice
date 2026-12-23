::  Unit tests for /lib/lattice-keys (agent keys).  Run with:
::    -test %/tests/lib/lattice-keys ~
::
/+  *test, *lattice-keys
|%
++  row
  |=  s=scope
  ^-  key-row
  ['abc123' 'laptop' 'claude-laptop' s 'salt' (hash-token 'salt' 'sekrit') ~2026.1.1 ~ ~]
::  a mint is refused at the cap, or when a live key writes as its by
++  test-mint-refusal
  =/  r=key-row  (row *scope)
  =/  ks=keys  (malt ~[[id.r r]])
  =/  full=keys
    %-  malt
    %+  turn  (gulf 1 max-keys)
    |=(n=@ud [(crip (a-co:co n)) r(id (crip (a-co:co n)), by (crip (a-co:co n)))])
  ;:  weld
    (expect-eq !>(`(unit @t)`~) !>((mint-refusal ks 'someone-else')))
    (expect !>(?=(^ (mint-refusal ks 'claude-laptop'))))
    (expect !>(?=(^ (mint-refusal full 'fresh'))))
    (expect-eq !>(`(unit @t)`~) !>((mint-refusal ~ 'claude-laptop')))
  ==
++  test-parse-bearer
  ;:  weld
    (expect-eq !>(`(unit [@t @t])``['abc' 'x.y']) !>((parse-bearer 'Bearer abc.x.y')))
    (expect-eq !>(`(unit [@t @t])``['abc' 'xy']) !>((parse-bearer 'bearer   abc.xy')))
    (expect-eq !>(`(unit [@t @t])`~) !>((parse-bearer 'Basic abc.xy')))
    (expect-eq !>(`(unit [@t @t])`~) !>((parse-bearer 'Bearer abcxy')))
    (expect-eq !>(`(unit [@t @t])`~) !>((parse-bearer 'Bearer .xy')))
    (expect-eq !>(`(unit [@t @t])`~) !>((parse-bearer 'Bearer abc.')))
  ==
++  test-key-ok
  ;:  weld
    (expect-eq !>(&) !>((key-ok (row *scope) 'sekrit')))
    (expect-eq !>(|) !>((key-ok (row *scope) 'sekriT')))
  ==
::  a key reaches only the one-segment routes its scope names
++  test-may
  =/  rw  (row [%write [%all %read] [%off ~] | ~ %none])
  =/  ro  (row [%read [%all %none] [%all ~] | ~ %none])
  =/  pw  (row [%none [%all %write] [%off ~] | ~ %none])
  ;:  weld
    (expect-eq !>(&) !>((may rw 'POST' /know-save)))
    (expect-eq !>(&) !>((may rw 'POST' /know-save-batch)))
    (expect-eq !>(&) !>((may rw 'GET' /page-source)))
    (expect-eq !>(|) !>((may rw 'POST' /page-save)))
    (expect-eq !>(|) !>((may rw 'POST' /page-patch)))
    (expect-eq !>(|) !>((may rw 'POST' /page-move)))
    (expect-eq !>(|) !>((may rw 'POST' /page-del)))
    (expect-eq !>(&) !>((may pw 'POST' /page-patch)))
    (expect-eq !>(&) !>((may pw 'POST' /page-move)))
    (expect-eq !>(|) !>((may pw 'POST' /page-del)))
    (expect-eq !>(|) !>((may rw 'GET' /fetch)))
    (expect-eq !>(&) !>((may ro 'GET' /know-recall)))
    (expect-eq !>(|) !>((may ro 'POST' /know-save)))
    (expect-eq !>(|) !>((may ro 'POST' /know-save-batch)))
    (expect-eq !>(|) !>((may ro 'GET' /page-search)))
    (expect-eq !>(&) !>((may ro 'GET' /fetch)))
    ::  never: owner routes, other methods, deeper paths
    (expect-eq !>(|) !>((may rw 'POST' /key-mint)))
    (expect-eq !>(|) !>((may rw 'POST' /key-update)))
    (expect-eq !>(|) !>((may rw 'POST' /key-revoke)))
    (expect-eq !>(|) !>((may rw 'POST' /page-share)))
    (expect-eq !>(|) !>((may rw 'POST' /know-publish)))
    (expect-eq !>(|) !>((may rw 'GET' /know-save)))
    (expect-eq !>(|) !>((may rw 'GET' /x/know-search)))
    (expect-eq !>(|) !>((may rw 'GET' /)))
  ==
++  test-de-mint
  =/  ok  (de-mint (need (de:json:html '{"name":"laptop","by":"claude-laptop","scope":{"memory":"write","web":true}}')))
  =/  sen  (de-mint (need (de:json:html '{"name":"l","by":"b","scope":{"memory":"read","sensitive":true}}')))
  ;:  weld
    (expect-eq !>(`(each [@t @t scope] @t)`&+['laptop' 'claude-laptop' [%write [%all %none] [%all ~] | ~ %none]]) !>(ok))
    (expect-eq !>(`(each [@t @t scope] @t)`&+['l' 'b' [%read [%all %none] [%off ~] & ~ %none]]) !>(sen))
    ::  by is one line of front matter: no newline, no colon
    (expect-eq !>(%|) !>(-:(de-mint (need (de:json:html '{"name":"a","by":"x\\nsuperseded-by: /y"}')))))
    (expect-eq !>(%|) !>(-:(de-mint (need (de:json:html '{"name":"a","by":""}')))))
    (expect-eq !>(%|) !>(-:(de-mint (need (de:json:html '{"by":"x"}')))))
  ==
::  de-mint web %some: parses per-ship path maps; NOT [%all ~] (the old bug)
++  test-de-mint-web-some  ^-  tang
  =/  raw=@t
    '{"name":"t","by":"t","scope":{"web":{"some":{"~bus":{"read":["/x"],"write":["/x/out"]}}}}}'
  =/  res  (de-mint (need (de:json:html raw)))
  ?:  ?=(%| -.res)
    ~[leaf+"de-mint failed"]
  =/  wsc=web-scope  web.scope.p.res
  ::  the old bug parsed {some:...} as [%all ~]; it must now be %some
  ?.  ?=([%some *] wsc)
    ~[leaf+"web is not %some (the old bug over-granted [%all ~])"]
  ;:  weld
    ::  ~bus read-set = {/x}, write-set = {/x/out}
    (expect-eq !>(`(unit paths)``[(sy ~[/x]) (sy ~[/x/out])]) !>((~(get by ships.wsc) ~bus)))
    ::  a ship not in the map yields no entry (no grant)
    (expect-eq !>(`(unit paths)`~) !>((~(get by ships.wsc) ~dev)))
  ==
++  test-touch-due
  ;:  weld
    (expect-eq !>(&) !>((touch-due ~ ~2026.1.1)))
    (expect-eq !>(|) !>((touch-due `~2026.1.1 ~2026.1.1..00.59.59)))
    (expect-eq !>(&) !>((touch-due `~2026.1.1 ~2026.1.1..01.00.00)))
  ==
::  keys stored before clearance existed read back, uncleared and untainted
++  test-upgrade-keys
  =/  old=(map @t key-row-0)
    (my ~[['abc' ['abc' 'n' 'b' [%write %read &] 's' 'h' ~2026.1.1 `~2026.1.2]]])
  =/  new=keys  (upgrade-keys old)
  =/  k=key-row  (~(got by new) 'abc')
  ;:  weld
    (expect-eq !>(`(unit @da)`~) !>(taint.k))
    (expect-eq !>(`(unit @da)``~2026.1.2) !>(used.k))
    ::  the row's scope is [%write %read &]; upgrade-keys injects sensitive=|
    ::  giving upgrade [%write %read & |]: memory=%write pages=[%all %read]
    ::  web=[%all ~] sensitive=| origin=~
    (expect-eq !>(`scope`[%write [%all %read] [%all ~] | ~ %none]) !>(scope.k))
    (expect-eq !>(new) !>((upgrade-keys new)))
    (expect-eq !>(`keys`~) !>((upgrade-keys 42)))
  ==
++  test-upgrade-old-flat-scope  ^-  tang
  :: old row scope was [memory=level pages=level web=? sensitive=?]
  =/  old=*  [%read %write & |]
  =/  new  (upgrade old)
  ;:  weld
    (expect-eq !>(pages.new) !>(`pages-scope`[%all %write]))
    (expect-eq !>(web.new) !>(`web-scope`[%all ~]))
    (expect-eq !>(sensitive.new) !>(|))
    (expect-eq !>(origin.new) !>(`(unit @p)`~))
  ==
++  test-upgrade-web-off  ^-  tang
  =/  new  (upgrade [%none %none | |])
  (expect-eq !>(web.new) !>(`web-scope`[%off ~]))
++  test-tainted
  =/  k  (row *scope)
  ;:  weld
    (expect-eq !>(|) !>((tainted k ~2026.1.1)))
    (expect-eq !>(&) !>((tainted k(taint `~2026.1.1) ~2026.1.1..11.59.59)))
    (expect-eq !>(|) !>((tainted k(taint `~2026.1.1) ~2026.1.1..12.00.00)))
  ==
::  a key may save any page kind lattice supports, and no unknown type
++  test-page-type-ok
  ;:  weld
    (expect-eq !>(&) !>((page-type-ok 'md')))
    (expect-eq !>(&) !>((page-type-ok 'scad')))
    (expect-eq !>(&) !>((page-type-ok 'gmi')))
    (expect-eq !>(&) !>((page-type-ok 'text')))
    (expect-eq !>(&) !>((page-type-ok 'tex')))
    (expect-eq !>(&) !>((page-type-ok 'css')))
    (expect-eq !>(&) !>((page-type-ok 'index')))
    (expect-eq !>(&) !>((page-type-ok 'geojson')))
    (expect-eq !>(&) !>((page-type-ok 'hoon')))
    (expect-eq !>(&) !>((page-type-ok 'html')))
    (expect-eq !>(&) !>((page-type-ok 'js')))
    (expect-eq !>(&) !>((page-type-ok 'fodt')))
    (expect-eq !>(&) !>((page-type-ok 'fods')))
    (expect-eq !>(|) !>((page-type-ok 'GeoJSON')))
    (expect-eq !>(|) !>((page-type-ok 'json')))
    (expect-eq !>(|) !>((page-type-ok 'txt')))
    (expect-eq !>(|) !>((page-type-ok '')))
    (expect-eq !>(|) !>((page-type-ok 'MD')))
  ==
::  mk-key: build a key-row with given pages/web/sensitive/origin
++  mk-key
  |=  [pgs=pages-scope wsc=web-scope sen=? org=(unit @p)]
  ^-  key-row
  :*  'mk'  'mk-key'  'test'
      [%write pgs wsc sen org %none]
      'salt'  (hash-token 'salt' 'sekrit')
      ~2026.1.1  ~  ~
  ==
::  under: segment-prefix test (grant is a prefix of target at segment boundary)
++  test-under-boundary  ^-  tang
  ;:  weld
    (expect !>((under /a/b /a/b)))          :: exact match
    (expect !>((under /a/b /a/b/c)))        :: subtree
    (expect !>(!(under /a/b /a/bc)))        :: NOT a sibling with shared string prefix
    (expect !>(!(under /a/b /a)))           :: parent is not under child
  ==
::  may-path %some: read-set and write-set are independent
++  test-may-path-some-write  ^-  tang
  =/  k=key-row
    (mk-key [%some [(sy ~[/notes]) (sy ~[/notes/out])]] [%off ~] | ~)
  ;:  weld
    (expect !>((may-path k %local /notes/out/x %write)))
    (expect !>(!(may-path k %local /notes/other %write)))  :: not in write-set
    (expect !>((may-path k %local /notes/other %read)))    :: in read-set
    (expect !>(!(may-path k %local /elsewhere %read)))     :: ungranted
  ==
::  a display name on a folder is a write there: scope, clearance, taint
++  test-dname-ok  ^-  tang
  =/  ps=paths  [(sy ~[/agents/bot]) (sy ~[/agents/bot])]
  =/  k=key-row  (row [%none [%some ps] [%off ~] | ~ %none])
  =/  c=key-row  (row [%none [%some ps] [%off ~] & ~ %none])
  =/  t=key-row  c(taint `~2026.1.1)
  =/  now=@da  ~2026.1.1..01.00.00
  ;:  weld
    ::  inside the write set, at it and under it
    (expect !>((dname-ok k now /agents/bot 'Bot' | &)))
    (expect !>((dname-ok k now /agents/bot/sub 'Sub' | &)))
    ::  a folder above the write set, and the root
    (expect !>(!(dname-ok k now /agents 'PWNED' | &)))
    (expect !>(!(dname-ok k now / 'PWNED' | &)))
    ::  a sibling
    (expect !>(!(dname-ok k now /agents/other 'x' | &)))
    ::  a sensitive folder takes a cleared key
    (expect !>(!(dname-ok k now /agents/bot 'Bot' & &)))
    (expect !>((dname-ok c now /agents/bot 'Bot' & &)))
    ::  a tainted key names only a sensitive, unshared folder
    (expect !>(!(dname-ok t now /agents/bot 'Bot' | |)))
    (expect !>(!(dname-ok t now /agents/bot 'Bot' & |)))
    (expect !>((dname-ok t now /agents/bot 'Bot' & &)))
    ::  and is untainted again after twelve hours
    (expect !>((dname-ok t ~2026.1.2 /agents/bot 'Bot' | |)))
    ::  the cap is in bytes, and holds for an %all key too
    (expect !>((dname-ok k now /agents/bot (crip (reap dname-cap 'a')) | &)))
    (expect !>(!(dname-ok k now /agents/bot (crip (reap +(dname-cap) 'a')) | &)))
    =/  all=key-row  (row [%none [%all %write] [%off ~] | ~ %none])
    (expect !>(!(dname-ok all now /x (crip (reap +(dname-cap) 'a')) | &)))
  ==
::  may-path %all: level-ok decides; %some: path membership decides
++  test-may-path-all-vs-some  ^-  tang
  =/  k-all=key-row
    (mk-key [%all %write] [%off ~] | ~)
  =/  k-none=key-row
    (mk-key [%all %none] [%off ~] | ~)
  =/  k-some=key-row
    (mk-key [%some [(sy ~[/a]) ~]] [%off ~] | ~)
  ;:  weld
    (expect !>((may-path k-all %local /any/path %read)))
    (expect !>((may-path k-all %local /any/path %write)))
    (expect !>(!(may-path k-none %local /any/path %read)))
    (expect !>(!(may-path k-none %local /any/path %write)))
    (expect !>((may-path k-some %local /a/child %read)))
    (expect !>(!(may-path k-some %local /b %read)))
  ==
::  may-path %ship: off=deny, all=read-only, some=consult per-ship path-sets
++  test-may-path-web  ^-  tang
  =/  k-off=key-row   (mk-key [%all %write] [%off ~] | ~)
  =/  k-web-all=key-row  (mk-key [%all %write] [%all ~] | ~)
  =/  p=@p  ~zod
  =/  k-web-some=key-row
    (mk-key [%all %write] [%some (~(put by *(map @p paths)) p [(sy ~[/pub]) ~])] | ~)
  ::  a %some web key WITH a per-ship write-set (read /pub, write /pub/out)
  =/  k-web-some-w=key-row
    (mk-key [%all %write] [%some (~(put by *(map @p paths)) p [(sy ~[/pub]) (sy ~[/pub/out])])] | ~)
  ;:  weld
    (expect !>(!(may-path k-off [%ship ~zod] /any %read)))
    ::  broad %all web is read-only across ships
    (expect !>((may-path k-web-all [%ship ~zod] /any %read)))
    (expect !>(!(may-path k-web-all [%ship ~zod] /any %write)))
    ::  %some: per-ship read-set only
    (expect !>((may-path k-web-some [%ship ~zod] /pub/page %read)))
    (expect !>(!(may-path k-web-some [%ship ~zod] /other %read)))
    ::  unknown ship denied
    (expect !>(!(may-path k-web-some [%ship ~wes] /pub/page %read)))
    ::  %some WRITE: an empty write-set denies even a readable path
    (expect !>(!(may-path k-web-some [%ship ~zod] /pub %write)))
    ::  %some WRITE: a write-set grants only its own paths, that ship only
    (expect !>((may-path k-web-some-w [%ship ~zod] /pub/out/f %write)))
    (expect !>(!(may-path k-web-some-w [%ship ~zod] /pub/other %write)))
    (expect !>(!(may-path k-web-some-w [%ship ~wes] /pub/out %write)))
  ==
::  a some scope survives en-scope then de-mint
++  test-en-scope-some-roundtrip
  =/  sc=scope
    :*  %write
        [%some (sy ~[/a /b]) (sy ~[/a/out])]
        [%some (my ~[[~bus [(sy ~[/x]) (sy ~[/x/out])]]])]
        %.y
        ~
        %read
    ==
  =/  req=json
    %-  pairs:enjs:format
    :~  ['name' s+'k']
        ['by' s+'b']
        ['scope' (en-scope sc)]
    ==
  =/  want=(each [name=@t by=@t =scope] @t)  [%& 'k' 'b' sc]
  (expect-eq !>(want) !>((de-mint req)))
::  a key's daily bytes: charged per day, refused past the cap, and a new
::  day starts from nothing
++  test-spend
  =/  d1=@da  ~2026.10.24..10.00.00
  =/  d2=@da  ~2026.10.25..01.00.00
  =/  a  (spend ~ 'k' d1 100)
  =/  full  (spend ~ 'k' d1 day-cap)
  ;:  weld
    (expect-eq !>(`[@da @ud]`[~2026.10.24 100]) !>((~(got by (need a)) 'k')))
    (expect-eq !>(`?`|) !>(?=(~ full)))
    (expect-eq !>(`?`&) !>(?=(~ (spend (need full) 'k' d1 1))))
    (expect-eq !>(`[@da @ud]`[~2026.10.25 1]) !>((~(got by (need (spend (need full) 'k' d2 1))) 'k')))
    (expect-eq !>(`?`&) !>(?=(~ (spend ~ 'k' d1 +(day-cap)))))
  ==
::  ==  skills scope
::
::  skills is default-deny: none reaches no skill route, read the reads,
::  write the saves too. No skills route is ever owner-only by accident:
::  delete, restore and the trash stay out of +wants.
++  test-may-skills
  =/  sn  (row [%write [%all %write] [%all ~] & ~ %none])
  =/  sr  (row [%none [%all %none] [%off ~] | ~ %read])
  =/  sw  (row [%none [%all %none] [%off ~] | ~ %write])
  ;:  weld
    (expect-eq !>(|) !>((may sn 'GET' /skills)))
    (expect-eq !>(|) !>((may sn 'GET' /skill)))
    (expect-eq !>(|) !>((may sn 'POST' /skill-save)))
    (expect-eq !>(&) !>((may sr 'GET' /skills)))
    (expect-eq !>(&) !>((may sr 'GET' /skill)))
    (expect-eq !>(&) !>((may sr 'GET' /skill-file)))
    (expect-eq !>(&) !>((may sr 'GET' /skill-history)))
    (expect-eq !>(&) !>((may sr 'GET' /skill-read-at)))
    (expect-eq !>(|) !>((may sr 'POST' /skill-save)))
    (expect-eq !>(|) !>((may sr 'POST' /skill-tag)))
    (expect-eq !>(|) !>((may sr 'GET' /know-index)))
    (expect-eq !>(&) !>((may sw 'POST' /skill-save)))
    (expect-eq !>(&) !>((may sw 'POST' /skill-supersede)))
    (expect-eq !>(&) !>((may sw 'POST' /skill-tag)))
    (expect-eq !>(&) !>((may sw 'POST' /skill-untag)))
    (expect-eq !>(|) !>((may sw 'POST' /skill-delete)))
    (expect-eq !>(|) !>((may sw 'POST' /skill-restore)))
    (expect-eq !>(|) !>((may sw 'GET' /skill-trash)))
    (expect-eq !>(|) !>((may sw 'POST' /skill-file-delete)))
    (expect-eq !>(|) !>((may sw 'GET' /skill-save)))
  ==
::  mint JSON: skills parses, absent or junk is none, and it round-trips
++  test-de-mint-skills
  =/  w  (de-mint (need (de:json:html '{"name":"a","by":"b","scope":{"skills":"write"}}')))
  =/  r  (de-mint (need (de:json:html '{"name":"a","by":"b","scope":{"skills":"read"}}')))
  =/  n  (de-mint (need (de:json:html '{"name":"a","by":"b","scope":{}}')))
  =/  j  (de-mint (need (de:json:html '{"name":"a","by":"b","scope":{"skills":"admin"}}')))
  ?>  ?=(%& -.w)
  ?>  ?=(%& -.r)
  ?>  ?=(%& -.n)
  ?>  ?=(%& -.j)
  =/  ej=json  (en-scope scope.p.w)
  ?>  ?=([%o *] ej)
  ;:  weld
    (expect-eq !>(%write) !>(skills.scope.p.w))
    (expect-eq !>(%read) !>(skills.scope.p.r))
    (expect-eq !>(%none) !>(skills.scope.p.n))
    (expect-eq !>(%none) !>(skills.scope.p.j))
    (expect-eq !>(`json`s+'write') !>((~(got by p.ej) 'skills')))
  ==
::  keys stored before skills (scope-2 rows) parse, as skills none
++  test-upgrade-keys-skills
  =/  old=(map @t key-row-2)
    %-  my
    :~  :-  'k1'
        :*  'k1'  'laptop'  'claude'
            [%write [%all %read] [%all ~] & ~]
            'salt'  'hash'  ~2026.1.1  ~  ~
        ==
    ==
  =/  new=keys  (upgrade-keys old)
  =/  k=key-row  (~(got by new) 'k1')
  ;:  weld
    (expect-eq !>(`scope`[%write [%all %read] [%all ~] & ~ %none]) !>(scope.k))
    (expect-eq !>(new) !>((upgrade-keys new)))
    (expect-eq !>(`scope`[%read [%all %none] [%off ~] | ~ %none]) !>((upgrade [%read [%all %none] [%off ~] | ~])))
  ==
::  +de-update: parses scope (required object), optional name and optional id
++  test-de-update
  =/  sc=scope
    :*  %write
        [%some (sy ~[/notes]) (sy ~[/notes/out])]
        [%some (my ~[[~bus [(sy ~[/x]) ~]]])]
        %.y
        ~
        %write
    ==
  =/  full=json
    %-  pairs:enjs:format
    :~  ['id' s+'abc123']
        ['name' s+'renamed']
        ['scope' (en-scope sc)]
    ==
  =/  only-scope=json
    (pairs:enjs:format ~[['scope' (en-scope sc)]])
  =/  nulls=json
    (pairs:enjs:format ~[['id' ~] ['name' ~] ['scope' (en-scope sc)]])
  ;:  weld
    (expect-eq !>(`(each [(unit @t) (unit @t) scope] @t)`&+[`'abc123' `'renamed' sc]) !>((de-update full)))
    (expect-eq !>(`(each [(unit @t) (unit @t) scope] @t)`&+[~ ~ sc]) !>((de-update only-scope)))
    (expect-eq !>(`(each [(unit @t) (unit @t) scope] @t)`&+[~ ~ sc]) !>((de-update nulls)))
    ::  scope is required and must be an object, so bad input never wipes permissions
    (expect-eq !>(%|) !>(-:(de-update (need (de:json:html '{}')))))
    (expect-eq !>(%|) !>(-:(de-update (need (de:json:html '{"scope":"write"}')))))
    (expect-eq !>(%|) !>(-:(de-update (need (de:json:html '{"name":"x"}')))))
    ::  bad name or id rejected
    (expect-eq !>(%|) !>(-:(de-update (need (de:json:html '{"name":"","scope":{}}')))))
    (expect-eq !>(%|) !>(-:(de-update (need (de:json:html '{"name":123,"scope":{}}')))))
    (expect-eq !>(%|) !>(-:(de-update (need (de:json:html '{"id":123,"scope":{}}')))))
  ==
--
