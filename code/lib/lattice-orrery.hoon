::  lattice-orrery: pure helpers for the orrery read side. Standalone.
::
|%
::  +brief-link-rewrite: [seg/seg] becomes [[seg/seg]]. A token with no
::  slash, an already doubled link and a markdown link [t](url) are kept.
++  brief-link-rewrite
  |=  t=tape
  ^-  tape
  ?~  t  ~
  ?.  =('[' i.t)  [i.t $(t t.t)]
  ?:  &(?=(^ t.t) =('[' i.t.t))
    ::  doubled link: copy through its first close bracket untouched
    =/  r=tape  t.t.t
    =/  e=(unit @ud)  (find "]" r)
    ?~  e  ['[' '[' $(t r)]
    :(weld "[[" (scag +(u.e) r) $(t (slag +(u.e) r)))
  =/  e=(unit @ud)  (find "]" t.t)
  ?~  e  ['[' $(t t.t)]
  =/  x=tape  (scag u.e t.t)
  =/  after=tape  (slag +(u.e) t.t)
  ?:  |(?=(~ (find "/" x)) ?=(^ (find "[" x)) ?=([%'(' *] after))
    ['[' $(t t.t)]
  :(weld "[[" x "]]" $(t after))
::  +journal-body: the journal page for a brief, links made wikilinks.
++  journal-body
  |=  [head=tape day=@t text=@t]
  ^-  @t
  %-  crip
  :(weld "# " head ", " (trip day) "\0a\0a" (brief-link-rewrite (trip text)))
::  +journal-next: the body and stored hash for +journal-put given the
::  last stored hash, the current markdown page body (~ when absent),
::  and the fresh brief. An unedited page (absent, or still matching
::  `last`) takes `fresh` whole and stores its hash. Once the owner has
::  edited it (or `last` is ~), it folds `fresh` in and clears the hash
::  to ~ so later intraday refreshes keep folding, unless the fold
::  matches `fresh` verbatim (edits absorbed), which re-arms the hash.
++  journal-next
  |=  [last=(unit @uv) was=(unit @t) fresh=@t]
  ^-  [body=@t hash=(unit @uv)]
  ?:  |(?=(~ was) =(last `(sham u.was)))
    [fresh `(sham fresh)]
  =/  folded=@t  (journal-fold u.was fresh)
  [folded ?:(=(folded fresh) `(sham fresh) ~)]
::  +journal-fold: the new brief `new` folded into the owner's page `own`,
::  for a journal page the owner edited since the mirror last wrote it.
::  Owner sections and untagged text stay. [T<n>] lines update in place,
::  keeping the owner's tick when the task text matches, and new [T<n>]
::  tags go in after the last existing [T<n>] line (or before Active Work
::  or Notes, or at the end). Inside an Active Work heading, managed
::  [S-<hex>] blocks (a task line ending in [S-<4+hex>] plus at most one
::  indented continuation line) are replaced by `new`'s managed blocks,
::  keeping owner [x] ticks by tag and keeping owner untagged lines and
::  extra annotations (separated by a blank line when non-task text
::  follows managed items). If `own` lacks an Active Work heading, `new`'s
::  Active Work section is inserted before Notes (or at the end). CRLF on
::  either side is read as LF.
++  journal-fold
  |=  [own=@t new=@t]
  ^-  @t
  =/  ol=(list tape)  (turn (lines-of (trip own)) un-cr)
  =/  nl=(list tape)  (turn (lines-of (trip new)) un-cr)
  =/  out=(list tape)  (fold-todos ol nl)
  (crip (join-lines (fold-active out nl)))
::  +fold-todos: fold [T<n>] lines from `nl` into `ol`.
++  fold-todos
  |=  [ol=(list tape) nl=(list tape)]
  ^-  (list tape)
  =/  tagged=(list [tag=tape l=tape])
    (murn nl |=(l=tape (bind (t-tag-of l) |=(t=tape [t l]))))
  =/  by-tag=(map tape tape)
    %-  ~(gas by *(map tape tape))
    (flop tagged)
  =/  had=(set tape)  (silt (murn ol t-tag-of))
  =/  out=(list tape)
    %+  turn  ol
    |=  l=tape
    ^-  tape
    =/  tg=(unit tape)  (t-tag-of l)
    ?~  tg  l
    =/  nw=(unit tape)  (~(get by by-tag) u.tg)
    ?~  nw  l
    (keep-tick l u.nw)
  =/  more=(list tape)
    %+  murn  tagged
    |=([t=tape l=tape] ?:((~(has in had) t) ~ `l))
  =/  more=(list tape)
    ::  one line per tag, the first the brief gives
    =|  seen=(set tape)
    |-  ^-  (list tape)
    ?~  more  ~
    =/  t=(unit tape)  (t-tag-of i.more)
    ?:  &(?=(^ t) (~(has in seen) u.t))  $(more t.more)
    [i.more $(more t.more, seen ?~(t seen (~(put in seen) u.t)))]
  ?~  more  out
  =/  at=(unit @ud)  (todo-insert-at out)
  ?~  at  (weld out more)
  :(weld (scag u.at out) more (slag u.at out))
::  +todo-insert-at: where new [T<n>] lines go. Right after the last
::  existing [T<n>] line when present (layout-proof), else before Notes
::  or before Active Work (and its leading blank line).
++  todo-insert-at
  |=  ls=(list tape)
  ^-  (unit @ud)
  =/  last=(unit @ud)  (last-t-at ls)
  ?^  last  `+(u.last)
  =/  na=(unit @ud)  (notes-at ls)
  =/  aa=(unit @ud)  (active-at ls)
  ?~  aa  na
  ?:  &(?=(^ na) (lte u.na u.aa))  na
  ?:  &((gth u.aa 0) (is-blank (snag (dec u.aa) ls)))
    `(dec u.aa)
  aa
::  +last-t-at: index of the last line carrying a [T<n>] tag, or ~.
++  last-t-at
  |=  ls=(list tape)
  ^-  (unit @ud)
  =|  i=@ud
  =|  got=(unit @ud)
  |-  ^-  (unit @ud)
  ?~  ls  got
  $(ls t.ls, i +(i), got ?~(t=(t-tag-of i.ls) got `i))
::  +fold-active: fold ## Active Work managed [S-<hex>] blocks from `nl`
::  into `ol`, keeping owner [x] ticks by [S-<hex>] tag and keeping all
::  owner untagged lines and extra annotations.
++  fold-active
  |=  [ol=(list tape) nl=(list tape)]
  ^-  (list tape)
  =/  nsec=(unit [head=tape start=@ud end=@ud body=(list tape)])
    (find-active nl)
  ?~  nsec  ol
  =/  ticked=(set tape)  (s-ticked-in ol)
  =/  blocks=(list [tag=tape lines=(list tape)])
    (s-blocks body.u.nsec)
  =/  managed=(list tape)
    %-  zing
    %+  turn  blocks
    |=  [tag=tape lines=(list tape)]
    (apply-s-tick ticked tag lines)
  =/  osec=(unit [head=tape start=@ud end=@ud body=(list tape)])
    (find-active ol)
  ?^  osec
    =/  [core=(list tape) trail=(list tape)]  (split-trail-blank body.u.osec)
    =/  [lead=(list tape) mid=(list tape)]  (split-lead-blank core)
    =/  extra=(list tape)  (trim-blank-ends (strip-s-blocks mid))
    =/  gap=(list tape)
      ?:  |(?=(~ managed) ?=(~ extra))  ~
      ?:  ?=(^ (task-at i.extra))  ~
      ~[""]
    =/  nbody=(list tape)
      ?:  &(?=(~ managed) ?=(~ extra))  trail
      ;:  weld  lead  managed  gap  extra  trail  ==
    :(weld (scag +(start.u.osec) ol) nbody (slag end.u.osec ol))
  ?~  managed  ol
  =/  sec=(list tape)  [head.u.nsec managed]
  =/  na=(unit @ud)  (notes-at ol)
  ?^  na
    =/  pre=(list tape)  (scag u.na ol)
    =/  post=(list tape)  (slag u.na ol)
    =/  sep=(list tape)
      ?:  |(?=(~ pre) (is-blank (rear pre)))  ~
      ~[""]
    :(weld pre sep sec ~[""] post)
  =/  [base=(list tape) trail=(list tape)]  (split-trail-blank ol)
  ?:  ?=(~ base)  (weld sec trail)
  :(weld base ~[""] sec trail)
::  +apply-s-tick: apply owner's [x] tick to the head line of an [S-<hex>]
::  block when `tag` was ticked on the owner's page.
++  apply-s-tick
  |=  [ticked=(set tape) tag=tape lines=(list tape)]
  ^-  (list tape)
  ?~  lines  ~
  [(keep-s-tick ticked tag i.lines) t.lines]
::  +keep-s-tick: keep an owner's [x] tick on a stable [S-<hex>] tag even
::  when the line's status or branch metadata changed.
++  keep-s-tick
  |=  [ticked=(set tape) tag=tape nw=tape]
  ^-  tape
  ?.  (~(has in ticked) tag)  nw
  =/  bt=(unit @ud)  (task-at nw)
  ?~  bt  nw
  (snap nw u.bt 'x')
::  +s-ticked-in: set of managed [S-<hex>] head tags whose task box is
::  ticked in `ls`.
++  s-ticked-in
  |=  ls=(list tape)
  ^-  (set tape)
  %-  silt
  %+  murn  ls
  |=  l=tape
  ^-  (unit tape)
  =/  tg=(unit tape)  (s-head-tag l)
  ?~  tg  ~
  =/  at=(unit @ud)  (task-at l)
  ?~  at  ~
  ?:  =(' ' (snag u.at l))  ~
  tg
::  +s-blocks: extract unique managed [S-<hex>] blocks (a task line
::  ending in [S-<4+hex>] plus at most one indented continuation line)
::  from `ls`, first occurrence per tag wins.
++  s-blocks
  |=  ls=(list tape)
  ^-  (list [tag=tape lines=(list tape)])
  =|  seen=(set tape)
  =|  acc=(list [tag=tape lines=(list tape)])
  =/  cur=(list tape)  ls
  |-  ^-  (list [tag=tape lines=(list tape)])
  ?~  cur  (flop acc)
  =/  tg=(unit tape)  (s-head-tag i.cur)
  ?~  tg  $(cur t.cur)
  =/  [cont=(list tape) rest=(list tape)]  (take-one-cont t.cur)
  ?:  (~(has in seen) u.tg)  $(cur rest)
  %=  $
    cur   rest
    seen  (~(put in seen) u.tg)
    acc   [[u.tg [i.cur cont]] acc]
  ==
::  +strip-s-blocks: remove managed [S-<hex>] task lines and at most one
::  following continuation line from `ls`, keeping all other lines.
++  strip-s-blocks
  |=  ls=(list tape)
  ^-  (list tape)
  =|  acc=(list tape)
  =/  cur=(list tape)  ls
  |-  ^-  (list tape)
  ?~  cur  (flop acc)
  ?^  (s-head-tag i.cur)
    $(cur (drop-one-cont t.cur))
  $(cur t.cur, acc [i.cur acc])
::  +take-one-cont: take at most one leading continuation line from `ls`.
++  take-one-cont
  |=  ls=(list tape)
  ^-  [(list tape) (list tape)]
  ?:  &(?=(^ ls) (is-cont i.ls))
    [~[i.ls] t.ls]
  [~ ls]
::  +drop-one-cont: drop at most one leading continuation line from `ls`.
++  drop-one-cont
  |=  ls=(list tape)
  ^-  (list tape)
  ?:  &(?=(^ ls) (is-cont i.ls))  t.ls
  ls
::  +is-cont: an indented non-blank line that is not a task or heading:
::  continuation line of the preceding [S-<hex>] item (may mention tags
::  in prose).
++  is-cont
  |=  l=tape
  ^-  ?
  ?&  ?=(^ l)
      (is-sp i.l)
      ?=(^ (trim-sp l))
      ?=(~ (task-at l))
      ?=(~ (head-text l))
  ==
::  +s-head-tag: for a task line whose last non-blank token is a space
::  followed by [S-<4+hex>], that tag as "S-<hex>" (lowercased). Lines
::  that only mention [S-...] in prose or in the middle of a task return ~.
++  s-head-tag
  |=  l=tape
  ^-  (unit tape)
  ?~  (task-at l)  ~
  =/  rev=tape  (trim-sp (flop l))
  ?.  ?=([%']' *] rev)  ~
  =/  r=tape  t.rev
  =|  d=tape
  |-  ^-  (unit tape)
  ?~  r  ~
  ?:  (is-hex i.r)  $(r t.r, d [i.r d])
  ?.  &((gte (lent d) 4) ?=([%'-' %'S' %'[' *] r))  ~
  =/  pre=tape  t.t.t.r
  ?.  &(?=(^ pre) (is-sp i.pre))  ~
  `['S' '-' (cass d)]
::  +is-blank: empty or whitespace-only line.
++  is-blank
  |=  l=tape
  ^-  ?
  ?=(~ (trim-sp l))
::  +split-lead-blank: split leading blank lines from `ls`.
++  split-lead-blank
  |=  ls=(list tape)
  ^-  [(list tape) (list tape)]
  =|  acc=(list tape)
  |-  ^-  [(list tape) (list tape)]
  ?~  ls  [(flop acc) ~]
  ?.  (is-blank i.ls)  [(flop acc) ls]
  $(ls t.ls, acc [i.ls acc])
::  +split-trail-blank: split trailing blank lines from `ls`.
++  split-trail-blank
  |=  ls=(list tape)
  ^-  [(list tape) (list tape)]
  =/  [tr=(list tape) rev=(list tape)]  (split-lead-blank (flop ls))
  [(flop rev) (flop tr)]
::  +trim-blank-ends: drop leading and trailing blank lines from `ls`.
++  trim-blank-ends
  |=  ls=(list tape)
  ^-  (list tape)
  =/  [* mid=(list tape)]  (split-lead-blank ls)
  =/  [core=(list tape) *]  (split-trail-blank mid)
  core
::  +find-active: locate the Active Work section in `ls` (heading line,
::  start index, end index before next heading or EOF, and body lines).
++  find-active
  |=  ls=(list tape)
  ^-  (unit [head=tape start=@ud end=@ud body=(list tape)])
  =/  at=(unit @ud)  (active-at ls)
  ?~  at  ~
  =/  hd=tape  (snag u.at ls)
  =/  i=@ud  +(u.at)
  =/  rest=(list tape)  (slag i ls)
  =/  end=@ud
    |-  ^-  @ud
    ?~  rest  i
    ?:  ?=(^ (head-text i.rest))  i
    $(rest t.rest, i +(i))
  `[hd u.at end (scag (sub end +(u.at)) (slag +(u.at) ls))]
::  +keep-tick: the brief's line `nw` for the owner's `ol`, ticked when
::  the owner ticked the very same task (same tag, text and indent)
++  keep-tick
  |=  [ol=tape nw=tape]
  ^-  tape
  =/  at=(unit @ud)  (task-at ol)
  ?~  at  nw
  ?:  =(' ' (snag u.at ol))  nw
  =/  bt=(unit @ud)  (task-at nw)
  ?~  bt  nw
  ?.  =((snap ol u.at ' ') (snap nw u.bt ' '))  nw
  (snap nw u.bt 'x')
::  +tag-of: the first [T<n>] or [S-<hex>] tag on a line, as "T<n>" or
::  "S-<hex>" (lowercased hex).
++  tag-of
  |=  l=tape
  ^-  (unit tape)
  ?~  l  ~
  ?:  ?=([%'[' %'T' *] l)
    =/  t=(unit tape)  (t-tag-here t.t.l)
    ?^  t  t
    $(l t.l)
  ?:  ?=([%'[' %'S' %'-' *] l)
    =/  s=(unit tape)  (s-tag-here t.t.t.l)
    ?^  s  s
    $(l t.l)
  $(l t.l)
::  +t-tag-of: the first [T<n>] tag on a line, as "T<n>"
++  t-tag-of
  |=  l=tape
  ^-  (unit tape)
  ?~  l  ~
  ?.  ?=([%'[' %'T' *] l)  $(l t.l)
  =/  t=(unit tape)  (t-tag-here t.t.l)
  ?^  t  t
  $(l t.l)
::  +t-tag-here: parse digits and closing ']' after "[T".
++  t-tag-here
  |=  r=tape
  ^-  (unit tape)
  =|  d=tape
  |-  ^-  (unit tape)
  ?~  r  ~
  ?:  (is-dig i.r)  $(r t.r, d [i.r d])
  ?:  &(?=(^ d) =(']' i.r))  `['T' (flop d)]
  ~
::  +s-tag-of: the first [S-<4+hex>] tag on a line, as "S-<hex>"
++  s-tag-of
  |=  l=tape
  ^-  (unit tape)
  ?~  l  ~
  ?.  ?=([%'[' %'S' %'-' *] l)  $(l t.l)
  =/  s=(unit tape)  (s-tag-here t.t.t.l)
  ?^  s  s
  $(l t.l)
::  +s-tag-here: parse 4+ hex digits and closing ']' after "[S-".
++  s-tag-here
  |=  r=tape
  ^-  (unit tape)
  =|  d=tape
  |-  ^-  (unit tape)
  ?~  r  ~
  ?:  (is-hex i.r)  $(r t.r, d [i.r d])
  ?:  &((gte (lent d) 4) =(']' i.r))  `['S' '-' (cass (flop d))]
  ~
::  +head-text: normalized text of an ATX heading (1..6 #, blank, text),
::  or ~ when the line is not a heading.
++  head-text
  |=  l=tape
  ^-  (unit tape)
  =/  t=tape  (trim-sp l)
  =/  h=@ud  0
  |-  ^-  (unit tape)
  ?:  &(?=(^ t) =('#' i.t))  $(t t.t, h +(h))
  ?.  &((gte h 1) (lte h 6))  ~
  ?~  t  ~
  ?.  (is-sp i.t)  ~
  `(cass (flop (trim-sp (flop (trim-sp t)))))
::  +notes-head: is the line a Notes heading: one to six #, blanks, then
::  "notes" in any case, trailing blanks allowed
++  notes-head
  |=  l=tape
  ^-  ?
  =(`"notes" (head-text l))
::  +active-head: is the line an Active Work heading, any level or case
++  active-head
  |=  l=tape
  ^-  ?
  =(`"active work" (head-text l))
::  +notes-at: the index of the first Notes heading, ~ when there is none
++  notes-at
  |=  ls=(list tape)
  ^-  (unit @ud)
  =/  i=@ud  0
  |-  ^-  (unit @ud)
  ?~  ls  ~
  ?:  (notes-head i.ls)  `i
  $(ls t.ls, i +(i))
::  +active-at: the index of the first Active Work heading, ~ when none
++  active-at
  |=  ls=(list tape)
  ^-  (unit @ud)
  =/  i=@ud  0
  |-  ^-  (unit @ud)
  ?~  ls  ~
  ?:  (active-head i.ls)  `i
  $(ls t.ls, i +(i))
::  +lines-of: split on newlines; "" is one empty line.
++  lines-of
  |=  t=tape
  ^-  (list tape)
  =|  cur=tape
  =|  acc=(list tape)
  |-  ^-  (list tape)
  ?~  t  (flop [(flop cur) acc])
  ?:  =('\0a' i.t)  $(t t.t, acc [(flop cur) acc], cur ~)
  $(t t.t, cur [i.t cur])
++  join-lines
  |=  ls=(list tape)
  ^-  tape
  ?~  ls  ~
  ?~  t.ls  i.ls
  :(weld i.ls "\0a" $(ls t.ls))
++  un-cr
  |=  l=tape
  ^-  tape
  ?:  &(?=(^ l) =('\0d' (rear l)))  (snip `tape`l)
  l
++  trim-sp
  |=  t=tape
  ^-  tape
  ?~  t  t
  ?:  |(=(' ' i.t) =('\09' i.t))  $(t t.t)
  t
++  is-sp  |=(c=@tD |(=(' ' c) =('\09' c)))
++  is-dig  |=(c=@tD &((gte c '0') (lte c '9')))
++  is-hex
  |=  c=@tD
  ^-  ?
  ?|  (is-dig c)
      &((gte c 'a') (lte c 'f'))
      &((gte c 'A') (lte c 'F'))
  ==
::  +task-at: the index of a task line's box character, the shape
::  59-md.js's TASK_RE takes: quote marks and blanks, a - * + or 1. 1)
::  marker, blanks, then [ ] [x] or [X] and a blank. ~ for no task.
++  task-at
  |=  l=tape
  ^-  (unit @ud)
  =/  n=@ud  (lent l)
  =/  i=@ud  0
  =.  i  |-(?:(&((lth i n) |((is-sp (snag i l)) =('>' (snag i l)))) $(i +(i)) i))
  ?:  (gte i n)  ~
  =/  c=@tD  (snag i l)
  =/  j=@ud
    ?:  |(=('-' c) =('*' c) =('+' c))  +(i)
    =/  k=@ud  i
    =.  k  |-(?:(&((lth k n) (is-dig (snag k l))) $(k +(k)) k))
    ?:  |(=(k i) (gte k n))  n
    ?.  |(=('.' (snag k l)) =(')' (snag k l)))  n
    +(k)
  ?.  &((lth j n) (is-sp (snag j l)))  ~
  =.  j  |-(?:(&((lth j n) (is-sp (snag j l))) $(j +(j)) j))
  ?.  (lth (add j 3) n)  ~
  ?.  &(=('[' (snag j l)) =(']' (snag (add j 2) l)) (is-sp (snag (add j 3) l)))  ~
  =/  m=@tD  (snag +(j) l)
  ?.  |(=(' ' m) =('x' m) =('X' m))  ~
  `+(j)
::  +has-tag: does the line carry a [T<n>] or [S-<hex>] tag?
++  has-tag
  |=  l=tape
  ^-  ?
  ?=(^ (tag-of l))
::  +map-body: orrery's map document (<base>/map.json) as the page body
::  of orrery/map, a FeatureCollection whose view lists orrery/map-notes
::  as a layer, one feature to a line. ~ when the document is not an
::  object of type FeatureCollection with a features array. The features
::  are copied as they are: the caller runs +gj-check on the body.
++  map-body
  |=  j=json
  ^-  (unit @t)
  ?.  ?=([%o *] j)  ~
  ?.  =(`s+'FeatureCollection' (~(get by p.j) 'type'))  ~
  =/  fs  (~(get by p.j) 'features')
  ?.  ?=([~ %a *] fs)  ~
  :-  ~
  %+  rap  3
  :~  '{"type":"FeatureCollection","lattice":{"title":"Orrery","layers":["orrery/map-notes"]},"features":[\0a'
      (rap 3 (join ',\0a' (turn p.u.fs en:json:html)))
      ?~(p.u.fs '' '\0a')
      ']}\0a'
  ==
::  +map-notice: the orrery/map page when orrery's map is one lattice
::  refuses (`why`, the reason +gj-check gives): no features, and a title
::  that says so, so the refusal shows without a large page
++  map-notice
  |=  why=@t
  ^-  @t
  %+  rap  3
  :~  '{"type":"FeatureCollection","lattice":'
      %-  en:json:html
      %-  pairs:enjs:format
      :~  ['title' s+(rap 3 ~['The map from orrery was too large to mirror: ' why])]
          ['layers' a+~[s+'orrery/map-notes']]
      ==
      ',"features":[\0a]}\0a'
  ==
::  +map-key: the map mirror's key in journal-synced.json. Its slash keeps
::  it apart from every journal day and week-<day>.
++  map-key  'orrery/map'
::  +map-rec: the map mirror's record once it wrote orrery/map: the
::  version [ud da] of orrery's map.json it wrote from, and a hash of the
::  page's source as it left it. The journal record's shape, [at hash].
++  map-rec
  |=  [doc=[@ud @da] src=@t]
  ^-  [at=@t hash=(unit @uv)]
  [(scot %uv (sham doc)) `(sham src)]
::  +map-skip: may the map pass stop after one peek? Only when the
::  record (`rec`) names this version of map.json (`doc`) and the page
::  source (`src`, ~ when there is no page) is still what the mirror
::  left. So an unchanged map costs no body and no check, and a hand
::  edit is still put back. No record, or a malformed one, is a full
::  pass.
++  map-skip
  |=  [rec=(unit [at=@t hash=(unit @uv)]) doc=[@ud @da] src=(unit @t)]
  ^-  ?
  ?~  src  |
  =(rec `(map-rec doc u.src))
::  +map-kept: why a save of `pax` must not land, ~ when it may.
::  orrery/map is orrery's while its mirror is live: orrery is installed
::  (`orrery`) and the mirror has written the page (`mirrored`: its
::  record is in journal-synced.json). Then the mirror would put a save
::  back within minutes. Without a live mirror it is an ordinary page.
++  map-kept
  |=  [pax=path orrery=? mirrored=?]
  ^-  (unit @t)
  ?.  &(=(/orrery/map pax) orrery mirrored)  ~
  `'orrery keeps this page: draw on orrery/map-notes'
::  +travel-token: the Mapbox token in orrery's travel settings
::  (<base>/travel.json, its `token` string), ~ when there is none
++  travel-token
  |=  j=json
  ^-  (unit @t)
  ?.  ?=([%o *] j)  ~
  =/  t=(unit json)  (~(get by p.j) 'token')
  ?.  ?=([~ %s *] t)  ~
  ?:(=('' p.u.t) ~ `p.u.t)
::  +notes-body: the empty orrery/map-notes page, with orrery/map as its
::  layer, the page the owner draws on beside the mirrored map
++  notes-body
  ^-  @t
  '{"type":"FeatureCollection","lattice":{"title":"Orrery notes","layers":["orrery/map"]},"features":[\0a]}\0a'
::  +fresh-world: is orrery's at (YYYY-MM-DDTHH:MM:SSZ) within win of now.
::  Malformed is stale. A time after now (clock skew) is fresh.
++  fresh-world
  |=  [at=@t now=@da win=@dr]
  ^-  ?
  =/  p
    %+  rush  at
    ;~  plug
      ;~(sfix dem hep)
      ;~(sfix dem hep)
      dem
      ;~(pfix (just 'T') dem)
      ;~(pfix col dem)
      ;~(pfix col ;~(sfix dem (just 'Z')))
    ==
  ?~  p  |
  =/  [y=@ud mo=@ud d=@ud h=@ud mi=@ud s=@ud]  u.p
  ?.  &((gte mo 1) (lte mo 12) (gte d 1) (lte d 31) (gth y 0) (lth h 24) (lth mi 60) (lth s 60))  |
  =/  then=@da  (year [[& y] mo [d h mi s ~]])
  ?:  (gth then now)  &
  (lth (sub now then) win)
::  +world-has-text: does an orrery world.json carry a non-empty text
::  digest? An empty object or blank text means orrery has not produced
::  a digest yet.
++  world-has-text
  |=  wj=(unit json)
  ^-  ?
  ?.  ?=([~ %o *] wj)  |
  =/  tx=(unit json)  (~(get by p.u.wj) 'text')
  ?.  ?=([~ %s *] tx)  |
  !=('' p.u.tx)
::  +orrery-used: is orrery configured and in use on this ship? An
::  installed but unused orrery (no world digest, no briefs or reviews,
::  no mirrored map, no travel token, and no mirror history) stays hidden
::  from new users.
++  orrery-used
  |=  [installed=? world=? briefs=? reviews=? map=? token=? synced=?]
  ^-  ?
  &(installed |(world briefs reviews map token synced))
::  +orrery-status-json: JSON body for GET /apps/lattice/orrery-status.
++  orrery-status-json
  |=  [installed=? used=?]
  ^-  json
  %-  pairs:enjs:format
  :~  ['installed' b+installed]
      ['used' b+&(installed used)]
  ==
--
