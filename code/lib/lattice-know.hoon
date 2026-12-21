::  Pure helpers for the lattice nexus's private knowledge vault (know grubs).
::
::  Deliberately depends on base + clay types ONLY (path, @ta, @da, sets,
::  maps), no grubbery tarball/nexus types, so the SAME file compiles both
::  in a plain desk /lib (where these arms are unit-tested) and in grubbery's
::  gub/lib (where the lattice nexus wraps them). The nexus casts our structural
::  [pax nom] to a real rail:tarball.
::
/<  *  /lib/lattice-know-types.hoon
|%
::  +to-index-entry: project a stored entry onto its index row (restore always ~).
::
++  to-index-entry
  |=  e=know-entry
  ^-  index-entry
  [updated.e (met 3 body.e) tags.e ~]
::  +merge-save: body for %save. Preserves an existing entry's tags+vector
::  (save edits content only). A brand-new key starts untagged, no vector.
::
++  merge-save
  |=  [old=(unit know-entry) body=@t now=@da]
  ^-  know-entry
  ?~  old  [body now ~ ~]
  u.old(body body, updated now)
::  +add-tag / +del-tag: %tag / %untag. They touch only the tag set.
::
++  add-tag
  |=  [e=know-entry tag=@t]
  ^-  know-entry
  e(tags (~(put in tags.e) tag))
++  del-tag
  |=  [e=know-entry tag=@t]
  ^-  know-entry
  e(tags (~(del in tags.e) tag))
::  +vrail: a rail, expressed structurally so this lib stays grubbery-free.
::  Identical shape to rail:tarball ([p=path name=@ta]).
::
+$  vrail  [pax=path nom=@ta]
::  +entry-leaf: the fixed file name under each key-directory that holds a
::  vault entry's content. Reserving one leaf name per key-dir is what lets a
::  flat (map path know-entry), where /a and /a/b may BOTH be entries, map
::  onto a tree: /a becomes the file [/a %entry] and /a/b the file [/a/b
::  %entry], and the directory /a happily holds both the file `entry` and the
::  child directory `b`.
::
++  entry-leaf  `@ta`%entry
::  +key-to-rail: a know-key (path) -> the vault rail holding its entry,
::  rooted at [base]. Total: every key, including the empty key, maps.
::
++  key-to-rail
  |=  [base=path key=path]
  ^-  vrail
  [(weld base key) entry-leaf]
::  +rail-to-key: inverse of +key-to-rail. ~ if [vrail] is not an entry leaf
::  under [base] (wrong leaf name, or outside the vault subtree).
::
++  rail-to-key
  |=  [base=path =vrail]
  ^-  (unit path)
  ?.  =(nom.vrail entry-leaf)  ~
  =/  bl=@ud  (lent base)
  ?.  =(base (scag bl pax.vrail))  ~
  `(slag bl pax.vrail)
::  ==  Recall: ranked search, snippets, duplicates, front matter, links.
::
::  Pure and shared. grubbery's MCP tools carry a copy of this file, so a
::  search ranks the same through the tools, the /know-search route and the
::  eval (scripts/know-eval.mjs). Measured on the live store, 455 entries and
::  a private 42-question set, October 2026: whole-string substring search put
::  an expected entry in the top five for 0 questions, this BM25 for 40.
::
::  +stop-words: too common to rank on.
++  stop-words
  ^~
  %-  silt
  ^-  (list @t)
  :~  'the'  'and'  'or'  'of'  'to'  'in'  'on'  'for'  'is'  'it'  'be'
      'as'  'at'  'by'  'with'  'that'  'this'  'from'  'are'  'was'  'not'
      'but'  'if'  'so'  'we'  'you'  'my'  'our'  'me'  'do'  'does'  'can'
      'may'  'should'  'how'  'what'  'which'  'who'  'when'  'where'  'why'
      'there'  'their'  'they'  'them'  'its'  'into'  'than'  'then'  'also'
      'just'  'any'  'all'  'about'  'after'  'before'  'over'  'under'  'out'
      'up'  'off'  'an'
  ==
::  +seam: where a word splits into parts. ~ricsul-bilwyt is one word, and
::  also ricsul and bilwyt.
++  seam
  |=  c=@tD
  ^-  ?
  ?|(=(c '~') =(c '-') =(c '.') =(c '_') =(c '/'))
++  word-char
  |=  c=@tD
  ^-  ?
  ?|  &((gte c 'a') (lte c 'z'))
      &((gte c '0') (lte c '9'))
      (seam c)
      (gte c 128)
  ==
::  +high-punct: how many bytes of punctuation past ASCII `t` starts with,
::  0 for none. A byte of 128 or more is a word byte, so a word in any
::  script is a term. These characters are the exceptions, and separate
::  words as their ASCII twins do: U+0080 to U+00BF (no-break space,
::  guillemets), U+2000 to U+2BFF (dashes, curly quotes, the ellipsis,
::  arrows, symbols), U+3000 to U+303F (CJK punctuation) and the emoji
::  from U+1F000. /lib/lattice-index has the same arm:
::  the two tokenizers agree on it.
++  high-punct
  |=  t=tape
  ^-  @ud
  ?.  ?=([@ @ *] t)  0
  ?:  =(0xc2 i.t)  2
  ?:  &(=(0xe2 i.t) (gte i.t.t 0x80) (lte i.t.t 0xaf))  3
  ?:  &(=(0xe3 i.t) =(0x80 i.t.t))  3
  ?:  &(=(0xf0 i.t) =(0x9f i.t.t))  4
  0
::  +terms: a text's ranking terms, in order, repeats kept. Lower-cased
::  words with their parts, words under two letters and stop words dropped,
::  then stemmed.
++  terms
  |=  t=@t
  ^-  (list @t)
  %-  zing
  %+  turn  (runs (cass (trip t)))
  |=  w=tape
  ^-  (list @t)
  =/  s=tape  (trim-seams w)
  =/  ps=(list tape)
    ?.  (lien s seam)  ~[s]
    [s (skip (split-seams s) |=(p=tape =(~ p)))]
  %+  murn  ps
  |=  p=tape
  ^-  (unit @t)
  ?:  (lth (lent p) 2)  ~
  ?:  (~(has in stop-words) (crip p))  ~
  ::  the stemmer knows English endings. A word with bytes past ASCII
  ::  goes in whole: its last bytes are part of a character.
  ?:  (lien p |=(c=@tD (gte c 128)))  `(crip p)
  `(crip (stem p))
::  +runs: maximal runs of word characters.
++  runs
  |=  t=tape
  ^-  (list tape)
  =|  [cur=tape out=(list tape)]
  |-  ^-  (list tape)
  ?~  t  (flop ?~(cur out [(flop cur) out]))
  =/  hp=@ud  (high-punct t)
  ?.  =(0 hp)  $(t (slag hp `tape`t), cur ~, out ?~(cur out [(flop cur) out]))
  ?:  (word-char i.t)  $(t t.t, cur [i.t cur])
  $(t t.t, cur ~, out ?~(cur out [(flop cur) out]))
++  drop-seams
  |=  w=tape
  ^-  tape
  ?~  w  ~
  ?.  (seam i.w)  w
  $(w t.w)
++  trim-seams  |=(w=tape ^-(tape (flop (drop-seams (flop (drop-seams w))))))
++  split-seams
  |=  w=tape
  ^-  (list tape)
  =|  [cur=tape out=(list tape)]
  |-  ^-  (list tape)
  ?~  w  (flop [(flop cur) out])
  ?:  (seam i.w)  $(w t.w, cur ~, out [(flop cur) out])
  $(w t.w, cur [i.w cur])
::  +stem: plurals and the commonest suffixes off, so releases, released and
::  releasing meet release. Cheaper than Porter, and on the eval it was the
::  difference between 38 and 40.
::
::  Two passes. The first takes one suffix off. The second evens out the
::  ending the first can leave, so the bare word and its inflections meet:
::  a final e goes (release and releas-ed), a final y reads as i (policy
::  and polic-ies), and a doubled consonant left by -ed or -ing is undone
::  (stopp-ed). Without it release stemmed to release and released to
::  releas, which never met. +stem-ver names this rule set: the term cache
::  is rebuilt when it changes.
++  stem-ver  ^-(@ud 3)
++  stem
  |=  w=tape
  ^-  tape
  =/  n=@ud  (lent w)
  ?:  (lth n 4)  w
  =/  ends  |=(x=tape =(x (slag (sub n (lent x)) w)))
  =/  cut   |=(k=@ud (scag (sub n k) w))
  =/  [s=tape vb=?]
    ?:  (ends "sses")  [(cut 2) |]
    ?:  &((ends "ies") (gth n 4))  [(weld (cut 3) "i") |]
    ?:  ?&  (gth n 4)
            ?|((ends "xes") (ends "ches") (ends "shes") (ends "zzes"))
        ==
      [(cut 2) |]
    ?:  &((ends "ing") (gth n 6))  [(cut 3) &]
    ?:  &((ends "ed") (gth n 5))  [(cut 2) &]
    ?:  ?&  (ends "s")  !(ends "ss")  !(ends "us")  !(ends "is")
        ==
      [(cut 1) |]
    [w |]
  (stem-tail s vb)
::  +stem-tail: the second pass of +stem over `s`. `vb` when a verb ending
::  (-ed, -ing) came off.
++  stem-tail
  |=  [s=tape vb=?]
  ^-  tape
  =/  n=@ud  (lent s)
  ?:  (lth n 4)  s
  =/  z=@tD  (rear s)
  =/  y=@tD  (snag (sub n 2) s)
  ?:  &(=('e' z) (gth n 4))  (snip s)
  ?:  =('y' z)  (snoc (snip s) 'i')
  ?:  ?&  vb  =(y z)
          !?=(?(%'l' %'s' %'z' %'a' %'e' %'i' %'o' %'u') z)
      ==
    (snip s)
  s
::  +front: an entry body's front matter (`name: value` lines between two
::  `---` lines at the very top) and the text after it. The tools keep
::  provenance there (author, source, created, verified, superseded-by), so
::  it travels with the entry through moves, trash, history, import and
::  export, and an older reader just sees text.
::
::  This is the one reader. Lines end in LF or CRLF, a name reads in
::  lower case whatever case it is written in, and lines that are not
::  `name: value` (a YAML list, a comment, a continued value, a stray
::  word) are skipped here and kept by +front-set. A block is front
::  matter only when one of its lines is a field (+key-line): a body that
::  opens with a rule, a line of prose and another rule is all body.
++  front
  |=  body=@t
  ^-  [meta=(list [k=@t v=@t]) rest=@t]
  =/  s  (front-split body)
  ?~  s  [~ body]
  [(murn head.u.s field-of) (crip rest.u.s)]
::  +take-line: the first line of `t` with its line end, and what follows
++  take-line
  |=  t=tape
  ^-  [l=tape r=tape]
  =|  acc=tape
  |-  ^-  [l=tape r=tape]
  ?~  t  [(flop acc) ~]
  ?:  =('\0a' i.t)  [(flop [i.t acc]) t.t]
  $(t t.t, acc [i.t acc])
::  +drop-ws, +trim-ws, +bare: without leading blanks (space, tab, CR,
::  LF), without blanks at both ends, and a line without its line end
::  and trailing blanks
++  drop-ws
  |=  t=tape
  ^-  tape
  ?~  t  ~
  ?.  |(=(' ' i.t) =('\09' i.t) =('\0d' i.t) =('\0a' i.t))  t
  $(t t.t)
++  trim-ws  |=(t=tape ^-(tape (flop (drop-ws (flop (drop-ws t))))))
++  bare  |=(l=tape ^-(tape (flop (drop-ws (flop l)))))
::  +unq: without one pair of quotes around it
++  unq
  |=  t=tape
  ^-  tape
  =/  n=@ud  (lent t)
  ?:  (lth n 2)  t
  =/  a=@tD  (snag 0 t)
  ?.  &(|(=('"' a) =('\'' a)) =(a (snag (dec n) t)))  t
  (scag (sub n 2) (slag 1 t))
++  fence-line  |=(l=tape =("---" (bare l)))
::  +key-line: a field line, `name: value` with a name that is one word.
::  Prose with a colon in it (`see http://x for it`) names no field.
++  key-line
  |=  l=tape
  ^-  ?
  =/  f  (field-of l)
  ?~  f  |
  =/  k=tape  (trip k.u.f)
  &(!=(~ k) !(lien k |=(c=@tD |(=(' ' c) =('\09' c)))))
::  +field-of: a front-matter line as its name and value. The name is
::  lower-cased and unquoted, the value trimmed and otherwise as written.
++  field-of
  |=  l=tape
  ^-  (unit [k=@t v=@t])
  =/  s=tape  (bare l)
  =/  c=(unit @ud)  (find ":" s)
  ?~  c  ~
  `[(crip (cass (unq (trim-ws (scag u.c s))))) (crip (trim-ws (slag +(u.c) s)))]
::  +front-split: a body that opens with front matter, in pieces that
::  weld back to it byte for byte: the opening fence, the lines between,
::  the closing fence, and the text after. Each line keeps its line end.
::  A rule right under the opening one closes nothing (the reader before
::  CRLF support read on past it too), and a block with no field in it
::  is no front matter.
++  front-split
  |=  body=@t
  ^-  (unit [open=tape head=(list tape) close=tape rest=tape])
  =/  a  (take-line (trip body))
  ?.  (fence-line l.a)  ~
  =|  head=(list tape)
  =/  t=tape  r.a
  =/  top=?  &
  |-  ^-  (unit [open=tape head=(list tape) close=tape rest=tape])
  ?~  t  ~
  =/  b  (take-line t)
  ?:  &((fence-line l.b) !top)
    ?.  (lien head key-line)  ~
    `[l.a (flop head) l.b r.b]
  $(t r.b, head [l.b head], top |)
::  +prose-of: what a stamped save (+stamp) keeps of the body it was
::  sent. The stamp writes the entry's front matter itself, so a block of
::  the sender's own goes when it holds nothing but the fields the stamp
::  writes or carries (+stamped) and lines the entry's block holds as
::  they are (the entry sent back as it was read). Any other block is
::  kept whole as text: it is the sender's, and no byte of it is lost.
++  prose-of
  |=  [bod=@t old=(unit know-entry)]
  ^-  @t
  =/  s  (front-split bod)
  ?~  s  bod
  =/  had=(list tape)
    =/  o  ?~(old ~ (front-split body.u.old))
    ?~(o ~ (turn head.u.o bare))
  =/  ours
    |=  l=tape
    ?|  ?=(~ (bare l))
        (lien had |=(h=tape =(h (bare l))))
        =/  f  (field-of l)
        &(?=(^ f) (~(has in stamped) k.u.f))
    ==
  ?.  (levy head.u.s ours)  bod
  (crip rest.u.s)
::  +stamped: the fields +stamp writes, or carries from the entry it
::  replaces, whatever the sender's body says
++  stamped
  ^~  %-  silt
  ^-  (list @t)
  :~  'created'  'author'  'source'  'verified'  'verified-by'
      'sensitive'  'superseded-by'  'kept'
  ==
::  +front-put: `body` with front-matter field `k` set to `v`, or taken
::  out when `v` is ''. Only that field's line changes: every other byte
::  of the block and of the text passes through, so a YAML list, a
::  comment or a continued value survives. A body with no front matter
::  gets a block in front of it, and keeps all of its own text.
++  front-put
  |=  [body=@t k=@t v=@t]
  ^-  @t
  =/  val=tape  (skip (trip v) |=(c=@tD |(=('\0a' c) =('\0d' c))))
  =/  s  (front-split body)
  ?~  s
    ?~  val  body
    (crip :(weld "---\0a" (trip k) ": " val "\0a---\0a" (trip body)))
  =/  is  |=(l=tape =(`k (bind (field-of l) |=([a=@t @t] a))))
  =/  eol=tape  ?:(?=(^ (find "\0d" open.u.s)) "\0d\0a" "\0a")
  =/  line=tape  :(weld (trip k) ": " val eol)
  =/  old=(list tape)  head.u.s
  =/  head=(list tape)
    ?~  val  (skip old is)
    ?.  (lien old is)  (snoc old line)
    =/  done=?  |
    |-  ^-  (list tape)
    ?~  old  ~
    ?:  (is i.old)
      ?:  done  $(old t.old)
      [line $(old t.old, done &)]
    [i.old $(old t.old)]
  ?~  head  (crip rest.u.s)
  (crip :(weld open.u.s `tape`(zing head) close.u.s rest.u.s))
::  +front-set: +front-put that never lowers the sensitive mark. The
::  routes that stamp an entry (verify, supersede, keep) write through
::  here. Whatever shape the entry's front matter has, an entry that
::  was sensitive before the write is sensitive after it.
++  front-set
  |=  [body=@t k=@t v=@t]
  ^-  @t
  =/  out=@t  (front-put body k v)
  ?:  &((sens-text body) !(sens-text out))  (raise-sens out)
  out
++  drop-sp
  |=  t=tape
  ^-  tape
  ?~  t  ~
  ?.  =(' ' i.t)  t
  $(t t.t)
++  trim-sp  |=(t=tape ^-(tape (flop (drop-sp (flop (drop-sp t))))))
++  meta-get
  |=  [meta=(list [k=@t v=@t]) k=@t]
  ^-  (unit @t)
  =/  hit  (skim meta |=([a=@t *] =(a k)))
  ?~(hit ~ `v.i.hit)
::  +meta-put: set one field, in place if present. '' removes it.
++  meta-put
  |=  [meta=(list [k=@t v=@t]) k=@t v=@t]
  ^-  (list [k=@t v=@t])
  =/  kept  (skip meta |=([a=@t *] =(a k)))
  ?:  =('' v)  kept
  ?.  (lien meta |=([a=@t *] =(a k)))  (snoc meta [k v])
  (turn meta |=([a=@t b=@t] ?:(=(a k) [a v] [a b])))
++  with-front
  |=  [meta=(list [k=@t v=@t]) rest=@t]
  ^-  @t
  ?~  meta  rest
  =/  lines=tape
    (zing (turn meta |=([a=@t b=@t] :(weld (trip a) ": " (trip b) "\0a"))))
  =/  body=tape  (trip rest)
  (crip :(weld "---\0a" lines "---\0a" body))
::  +iso-day / +from-iso-day: front matter dates, 2026-10-03.
++  iso-day
  |=  d=@da
  ^-  @t
  =/  dt  (yore d)
  =/  pad  |=(n=@ud ^-(tape ?:((lth n 10) ['0' (a-co:co n)] (a-co:co n))))
  =/  yr=tape  (a-co:co y.dt)
  =/  mo=tape  (pad m.dt)
  =/  dy=tape  (pad d.t.dt)
  (crip :(weld yr "-" mo "-" dy))
++  from-iso-day
  |=  v=@t
  ^-  (unit @da)
  =/  p  (rush v ;~((glue hep) dem dem dem))
  ?~  p  ~
  =/  [y=@ud m=@ud d=@ud]  u.p
  ?.  &((gte m 1) (lte m 12) (gte d 1) (lte d 31) (gth y 0))  ~
  `(year [[& y] m [d 0 0 0 ~]])
::  +key-of: a wikilink or argument as a key. [[user/x]] and [[/user/x]]
::  both name /user/x.
++  key-of
  |=  k=@t
  ^-  (unit path)
  =/  t=tape  (trip k)
  =/  full=tape  ?:(?=([%'/' *] t) t ['/' t])
  =/  res  (mule |.((stab (crip full))))
  ?:(?=(%& -.res) ?~(p.res ~ `p.res) ~)
::  +links: the keys a body links to with [[x]] or [[x|label]], in order,
::  once each. Skips fenced code blocks and inline code spans so examples
::  like `[[foo]]` are not treated as links.
++  links
  |=  body=@t
  ^-  (list path)
  =/  t=tape  (trip body)
  =|  out=(list path)
  |-  ^-  (list path)
  ?~  t  (flop out)
  ?:  =("```" (scag 3 `tape`t))
    =/  aft=tape  (slag 3 `tape`t)
    =/  end=(unit @ud)  (find "```" aft)
    ?~  end  (flop out)
    $(t (slag (add u.end 3) aft))
  ?:  =('`' i.t)
    =/  aft=tape  (slag 1 `tape`t)
    =/  end=(unit @ud)  (find "`" aft)
    ?~  end  $(t t.t)
    $(t (slag +(u.end) aft))
  ?.  =("[[" (scag 2 `tape`t))  $(t t.t)
  =/  aft=tape  (slag 2 `tape`t)
  =/  j=(unit @ud)  (find "]]" aft)
  ?~  j  (flop out)
  =/  inner=tape  (scag u.j aft)
  ::  an unclosed [[ before ]] means this [[ was literal text; advance past it
  ?:  ?=(^ (find "[[" inner))  $(t aft)
  =/  bar=(unit @ud)  (find "|" inner)
  =/  k=(unit path)  (key-of (crip (trim-sp ?~(bar inner (scag u.bar inner)))))
  =?  out  &(?=(^ k) !(lien out |=(p=path =(p u.k))))  [u.k out]
  $(t (slag (add u.j 2) aft))
::  +to-doc: convert an entry to its ranking doc (see /lib/lattice-know-types).
++  to-doc
  |=  [key=path e=know-entry]
  ^-  doc
  =/  tg=tape  (zing (turn ~(tap in tags.e) |=(g=@t (weld (trip g) " "))))
  =/  ts=(list [t=@t w=@ud])
    ;:  weld
      (turn (terms (spat key)) |=(t=@t [t 2]))
      (turn (terms (crip tg)) |=(t=@t [t 1]))
      (turn (terms rest:(front body.e)) |=(t=@t [t 1]))
    ==
  :+  key
    %+  roll  ts
    |=  [[t=@t w=@ud] m=(map @t @ud)]
    (~(put by m) t (add w (~(gut by m) t 0)))
  (roll (turn ts |=([* w=@ud] w)) add)
::  +$  term-cache: each entry's doc, as of its updated time and tags. Lattice
::  keeps it at /know/terms so a search reads one grub instead of tokenizing
::  the store (5.5 of 6.2 seconds per query on 455 entries). Every reader
::  checks a row against its entry (+docs-of), so a stale or missing row
::  costs speed, never a wrong answer.
::  `sup` and `sen` are the entry's superseded and sensitive marks, read off
::  its front matter once, when the row is made, under the same freshness
::  rule as the doc. A search filters on both for every entry, and parsing
::  every body's front matter per prompt cost about twice the vault's bytes.
::  Types live in /lib/lattice-know-types.
++  row-of
  |=  [k=path e=know-entry]
  ^-  term-row
  [updated.e tags.e (to-doc k e) ?=(^ (superseded e)) (sensitive e)]
::  +sup-of, +sen-of: an entry's superseded and sensitive marks, from its
::  cache row while that row is current, else read off the entry. (An
::  %import keeps `updated` across a new body, so the writer remakes an
::  imported key's row; a stale row only costs a parse.)
++  sup-of
  |=  [tc=term-cache k=path e=know-entry]
  ^-  ?
  =/  r=(unit term-row)  (~(get by tc) k)
  ?:  (fresh-row r e)  sup:(need r)
  ?=(^ (superseded e))
++  sen-of
  |=  [tc=term-cache k=path e=know-entry]
  ^-  ?
  =/  r=(unit term-row)  (~(get by tc) k)
  ?:  (fresh-row r e)  sen:(need r)
  (sensitive e)
++  fresh-row
  |=  [r=(unit term-row) e=know-entry]
  ^-  ?
  &(?=(^ r) =(updated.u.r updated.e) =(tags.u.r tags.e))
::  +docs-of: the docs for these entries, from the cache where it is current
++  docs-of
  |=  [es=(list [key=path e=know-entry]) tc=term-cache]
  ^-  (list doc)
  %+  turn  es
  |=  [k=path e=know-entry]
  =/  r=(unit term-row)  (~(get by tc) k)
  ?:  (fresh-row r e)  doc:(need r)
  (to-doc k e)
::  +refresh: the cache made current for the whole store, rows for deleted
::  entries dropped; chg says whether it differs from what was stored.
++  refresh
  |=  [es=(list [key=path e=know-entry]) tc=term-cache]
  ^-  [chg=? tc=term-cache]
  =/  out=term-cache
    %-  malt
    %+  turn  es
    |=  [k=path e=know-entry]
    ^-  [path term-row]
    =/  r=(unit term-row)  (~(get by tc) k)
    ?:  (fresh-row r e)  [k (need r)]
    [k (row-of k e)]
  [!=(out tc) out]
::  +lg2m: 1.000 x log2(a/b) for a > b > 0, else 0. Fixed point, since hoon
::  has no float log. IDF only orders, so log2 for ln changes no ranking.
++  lg2m
  |=  [a=@ud b=@ud]
  ^-  @ud
  ?:  |(=(0 b) (lte a b))  0
  =/  r=@ud  (div (lsh [0 20] a) b)
  =/  ip=@ud  (sub (met 0 r) 21)
  =/  y=@ud  (rsh [0 ip] r)
  =|  [i=@ud f=@ud]
  |-  ^-  @ud
  ?:  =(10 i)  (add (mul ip 1.000) (div (mul f 1.000) 1.024))
  =/  y2=@ud  (rsh [0 20] (mul y y))
  ?:  (gte y2 (bex 21))
    $(i +(i), y (rsh [0 1] y2), f +((mul 2 f)))
  $(i +(i), y y2, f (mul 2 f))
::  +rank: BM25 (k1 1.2, b 0.75) of each doc for the query, best first.
::  strength is the share (percent) of the query's IDF the doc carries: the
::  answer to "is any of this about my question". On the eval every
::  nothing-stored question but one scored under 35, every real one over.
+$  hit  [score=@ud strength=@ud key=path]
++  rank
  |=  [ds=(list doc) q=@t]
  ^-  (list hit)
  =/  qt=(list @t)  ~(tap in (silt (terms q)))
  =/  n=@ud  (lent ds)
  ?:  |(=(0 n) =(~ qt))  ~
  =/  total=@ud  (max 1 (roll (turn ds |=(d=doc len.d)) add))
  =/  idf=(map @t @ud)
    %-  ~(gas by *(map @t @ud))
    %+  turn  qt
    |=  t=@t
    =/  df=@ud  (lent (skim ds |=(d=doc (~(has by tf.d) t))))
    [t (lg2m (add (mul 2 n) 2) +((mul 2 df)))]
  =/  all=@ud  (max 1 (roll ~(val by idf) add))
  =/  out=(list hit)
    %+  murn  ds
    |=  d=doc
    ^-  (unit hit)
    =/  [s=@ud c=@ud]
      %+  roll  qt
      |=  [t=@t acc=[s=@ud c=@ud]]
      =/  f=@ud  (~(gut by tf.d) t 0)
      ?:  =(0 f)  acc
      =/  w=@ud  (~(got by idf) t)
      =/  den=@ud
        :(add (mul f 1.000) 300 (div (mul 900 (mul len.d n)) total))
      [(add s.acc (div (mul w (div (mul f 2.200.000) den)) 1.000)) (add c.acc w)]
    ?:  =(0 s)  ~
    `[s (div (mul 100 c) all) key.d]
  (sort out |=([a=hit b=hit] (gth score.a score.b)))
::  +snippet: the body line that carries the most query terms, clipped to
::  about 200 bytes around the first one.
++  snippet
  |=  [body=@t q=@t]
  ^-  @t
  =/  qs=(set @t)  (silt (terms q))
  ::  for a quoted query, the first line that holds the phrase
  =/  ph=(unit tape)  (phrase-of q)
  =/  pl=(list @t)
    ?~  ph  ~
    %+  skim  (to-wain:format body)
    |=(l=@t ?=(^ (find u.ph (cass (trip l)))))
  ?:  &(?=(^ ph) ?=(^ pl))  (clip-around i.pl (silt ~[(crip u.ph)]))
  =/  ls=(list @t)  (skip (to-wain:format rest:(front body)) |=(l=@t =('' l)))
  ?~  ls  ''
  =/  best=[n=@ud l=@t]
    %+  roll  `(list @t)`ls
    |=  [l=@t b=[n=@ud l=@t]]
    =/  n=@ud  ~(wyt in (~(int in qs) (silt (terms l))))
    ?:((gth n n.b) [n l] b)
  (clip-around ?:(=(0 n.best) i.ls l.best) qs)
++  clip-around
  |=  [l=@t qs=(set @t)]
  ^-  @t
  =/  t=tape  (trip l)
  ?:  (lte (lent t) 200)  l
  =/  low=tape  (cass t)
  =/  at=@ud
    %+  roll  ~(tap in qs)
    |=  [q=@t a=@ud]
    =/  i=(unit @ud)  (find (trip q) low)
    ?~  i  a
    ?:(|(=(0 a) (lth u.i a)) u.i a)
  =/  s=@ud  ?:((gth at 60) (sub at 60) 0)
  ::  never split a UTF-8 character: no continuation byte first, and a
  ::  trailing multi-byte character goes whole
  =/  cut=tape  (flop (drop-high (flop (drop-cont (scag 200 (slag s t))))))
  =/  pre=tape  ?:(=(0 s) "" "...")
  =/  suf=tape  ?:((lth (add s 200) (lent t)) "..." "")
  (crip :(weld pre cut suf))
::  +drop-cont: leading UTF-8 continuation bytes off.
++  drop-cont
  |=  t=tape
  ^-  tape
  ?~  t  ~
  ?.  &((gte i.t 128) (lth i.t 192))  t
  $(t t.t)
::  +drop-high: one leading non-ASCII character off, read backwards: its
::  continuation bytes, then its lead byte. Run on a reversed tape it
::  drops the last character if it is multi-byte, whole or cut, and no
::  more. Dropping every byte past ASCII emptied a line with no ASCII
::  in it.
++  drop-high
  |=  t=tape
  ^-  tape
  =/  r=tape  (drop-cont t)
  ?~  r  ~
  ?:  (gte i.r 192)  t.r
  r
::  +term-set / +overlap: the duplicate test. Percent of distinct terms two
::  bodies share. On the live store every true duplicate pair scored 60 or
::  more and every distinct pair under 45.
++  term-set  |=(body=@t ^-((set @t) (silt (terms rest:(front body)))))
++  overlap
  |=  [a=(set @t) b=(set @t)]
  ^-  @ud
  =/  u=@ud  ~(wyt in (~(uni in a) b))
  ?:  =(0 u)  0
  (div (mul 100 ~(wyt in (~(int in a) b))) u)
++  dup-at  ^-(@ud 60)
::  +near: the entries whose bodies share +similar-at or more of body's
::  terms, most shared first. The cache rules most entries out without
::  tokenizing them: an entry whose cached terms (key, tags and body)
::  share under 30 with body cannot share 40 by body alone, near enough.
++  near
  |=  [es=(list [key=path e=know-entry]) tc=term-cache body=@t]
  ^-  (list [o=@ud k=path])
  =/  mine=(set @t)  (term-set body)
  %+  sort
    %+  murn  es
    |=  [k=path e=know-entry]
    ^-  (unit [o=@ud k=path])
    =/  r=(unit term-row)  (~(get by tc) k)
    =/  rough=@ud  ?.((fresh-row r e) 100 (overlap mine ~(key by tf.doc:(need r))))
    ?.  (gte rough 30)  ~
    =/  o=@ud  (overlap mine (term-set body.e))
    ?.((gte o similar-at) ~ `[o k])
  |=([a=[o=@ud *] b=[o=@ud *]] (gth o.a o.b))
++  similar-at  ^-(@ud 40)
::  +weak-at: a best hit under this strength is reported as weak, the way to
::  say "probably nothing stored about this" without hiding what there is.
++  weak-at  ^-(@ud 35)
::  +superseded: where an entry says its fact now lives. An empty
::  `superseded-by:` line (a hand edit, an import) names nowhere, and
::  the entry is live: read as superseded it left search, recall and
::  the index with nothing in its place.
::  An entry the reader before CRLF support read as superseded still is
::  (+front-v1), whatever this reader makes of its block.
++  superseded
  |=  e=know-entry
  ^-  (unit @t)
  =/  v=(unit @t)  (meta-get meta:(front body.e) 'superseded-by')
  =?  v  |(?=(~ v) =(`'' v))  (meta-get (front-v1 body.e) 'superseded-by')
  ?:(=(`'' v) ~ v)
::  +front-v1: the front matter fields as the reader before CRLF support
::  read them: from a first line of `---` to the next line that starts
::  with `---`, every line with a colon a field, its name and value
::  trimmed of spaces
++  front-v1
  |=  body=@t
  ^-  (list [k=@t v=@t])
  =/  t=tape  (trip body)
  ?.  =("---\0a" (scag 4 t))  ~
  =/  aft=tape  (slag 4 t)
  =/  e=(unit @ud)  (find "\0a---" aft)
  ?~  e  ~
  %+  murn  (to-wain:format (crip (scag u.e aft)))
  |=  l=@t
  ^-  (unit [k=@t v=@t])
  =/  lt=tape  (trip l)
  =/  c=(unit @ud)  (find ":" lt)
  ?~  c  ~
  `[(crip (trim-sp (scag u.c lt))) (crip (trim-sp (slag +(u.c) lt)))]
::  +search: the query path the tools and the routes share. Words rank by
::  BM25; a query in double quotes must appear verbatim (key or body) and
::  ranks by its words. Superseded entries are left out unless old. tc is
::  the term cache, or ~ to tokenize everything.
++  search
  |=  [es=(list [key=path e=know-entry]) tc=term-cache q=@t old=?]
  ^-  (list hit)
  =/  phrase=(unit tape)  (phrase-of q)
  =/  live=(list [key=path e=know-entry])
    %+  skim  es
    |=  [key=path e=know-entry]
    ?&  |(old !(sup-of tc key e))
        ?~  phrase  &
        =/  hay=tape  (cass :(weld (trip (spat key)) " " (trip body.e)))
        ?=(^ (find u.phrase hay))
    ==
  =/  ranked=(list hit)  (rank (docs-of live tc) ?~(phrase q (crip u.phrase)))
  ?~  phrase  ranked
  ::  every live entry holds the phrase. The ranker scores whole words
  ::  outside the front matter, and gives nothing for "C++", "to be" or
  ::  part of a word: those entries follow the ranked ones as full
  ::  matches rather than being dropped.
  =/  got=(set path)  (silt (turn ranked |=(h=hit key.h)))
  %+  weld  ranked
  %+  murn  live
  |=  [key=path e=know-entry]
  ^-  (unit hit)
  ?:((~(has in got) key) ~ `[0 100 key])
::  +phrase-of: the lower-cased text of a query in double quotes
++  phrase-of
  |=  q=@t
  ^-  (unit tape)
  =/  qt=tape  (trip q)
  ?.  ?=([%'"' * * *] qt)  ~
  ?.  =(`@`34 `@`(rear `tape`qt))  ~
  `(cass (snip `tape`t.qt))
::  +source-of: an entry's front-matter source (agent, user or ''). The
::  plugins quote what an agent wrote when they show it.
++  source-of
  |=  e=know-entry
  ^-  @t
  (fall (meta-get meta:(front body.e) 'source') '')
::  +hits-json: a search answer. weak marks a best hit under +weak-at.
++  hits-json
  |=  [es=(map path know-entry) hs=(list hit) q=@t k=@ud]
  ^-  json
  =/  best=@ud  ?~(hs 0 strength.i.hs)
  %-  pairs:enjs:format
  :~  ['query' s+q]
      ['count' (numb:enjs:format (lent hs))]
      ['strength' (numb:enjs:format best)]
      ['weak' b+(lth best weak-at)]
      :-  'results'
      :-  %a
      %+  turn  (scag k hs)
      |=  h=hit
      =/  e=know-entry  (~(got by es) key.h)
      =/  sup=(unit @t)  (superseded e)
      %-  pairs:enjs:format
      %+  weld
        ^-  (list [@t json])
        :~  ['key' s+(spat key.h)]
            ['score' (numb:enjs:format score.h)]
            ['strength' (numb:enjs:format strength.h)]
            ['updated' s+(scot %da updated.e)]
            ['tags' a+(turn ~(tap in tags.e) |=(t=@t s+t))]
            ['snippet' s+(snippet body.e q)]
            ['source' s+(source-of e)]
        ==
      ^-  (list [@t json])
      ?~(sup ~ ~[['superseded_by' s+u.sup]])
  ==
::  +recall-json: the hits for a task, plus what the best three link to:
::  one hop, live entries not already shown and not sensitive, five at
::  most. hs is the task's +search over es. The recall tool and the
::  /know-recall route both answer this.
++  recall-json
  |=  [es=(map path know-entry) hs=(list hit) task=@t k=@ud]
  ^-  json
  =/  shown=(set path)  (silt (turn (scag k hs) |=(h=hit key.h)))
  =/  hops=(list [to=path via=path])
    %+  scag  5
    =|  [out=(list [to=path via=path]) seen=(set path)]
    =/  top=(list hit)  (scag (min 3 k) hs)
    |-  ^-  (list [to=path via=path])
    ?~  top  (flop out)
    =/  ls=(list path)
      %+  skim  (links body:(~(got by es) key.i.top))
      |=  t=path
      ?&  (~(has by es) t)
          !(~(has in shown) t)
          !(~(has in seen) t)
          =(~ (superseded (~(got by es) t)))
          !(sensitive (~(got by es) t))
      ==
    $(top t.top, out (weld (flop (turn ls |=(t=path [t key.i.top]))) out), seen (~(gas in seen) ls))
  %-  pairs:enjs:format
  :~  ['recall' (hits-json es hs task k)]
      :-  'linked'
      :-  %a
      %+  turn  hops
      |=  [to=path via=path]
      %-  pairs:enjs:format
      :~  ['key' s+(spat to)]
          ['via' s+(spat via)]
          ['snippet' s+(snippet body:(~(got by es) to) task)]
          ['source' s+(source-of (~(got by es) to))]
      ==
  ==
::  +index-text: what an agent loads at session start: every live key by
::  area (the first segment, or two for a key three deep), then the core
::  entries in full, up to cap bytes; past it they are listed only. brief
::  gives each area's count instead of its keys, for a session hook, whose
::  added context Claude Code caps at 10,000 characters. A given world leads
::  the text, so the agent sees the day first. The index tool and
::  the /know-index route both answer this.
++  core-cap  ^-(@ud 14.000)
++  index-text
  |=  [es=(map path know-entry) brief=? cap=@ud world=(unit @t)]
  ^-  @t
  =/  live=(list [k=path e=know-entry])
    (skim ~(tap by es) |=([* e=know-entry] =(~ (superseded e))))
  =/  area
    |=  k=path
    ^-  [path path]
    ::  cast first: scag and slag are wet, and fail on a narrowed list
    =/  p=path  k
    ?:  ?=([@ @ @ *] k)  [(scag 2 p) (slag 2 p)]
    [(scag 1 p) (slag 1 p)]
  =/  groups=(map path (list path))
    %+  roll  live
    |=  [[k=path *] g=(map path (list path))]
    =/  [a=path r=path]  (area k)
    (~(put by g) a [r (~(gut by g) a ~)])
  =/  lines=(list tape)
    %+  turn  (sort ~(tap by groups) |=([a=[p=path *] b=[p=path *]] (aor p.a p.b)))
    |=  [a=path rs=(list path)]
    =/  head=tape  :(weld (slag 1 (spud a)) " (" (a-co:co (lent rs)) ")")
    ?:  brief  head
    =/  names=(list tape)  (turn (sort rs aor) |=(r=path (slag 1 (spud r))))
    ::  bound with its type: zing inline in a weld is a fuse-loop
    =/  joined=tape  (zing (join ", " names))
    :(weld head ": " joined)
  ::  the owner's core first, then core an agent wrote, each in key order.
  ::  Keys could once add core, and a key's entries filling the cap turned
  ::  every owner rule into a pointer. A key cannot forge the source:
  ::  +stamp writes source agent for every keyed save. An agent's entry is
  ::  marked in its heading and each body line starts "> ", so no line of
  ::  it can pose as a heading, and the plugins quote it (+agent-core).
  =/  by-agent
    |=(e=know-entry =(`'agent' (meta-get meta:(front body.e) 'source')))
  =/  core=(list [k=path e=know-entry])
    %+  sort  (skim live |=([* e=know-entry] (~(has in tags.e) 'core')))
    |=  [a=[k=path e=know-entry] b=[k=path e=know-entry]]
    =/  aa=?  (by-agent e.a)
    =/  ba=?  (by-agent e.b)
    ?.  =(aa ba)  ba
    (aor k.a k.b)
  =/  core-text=tape
    =|  [out=tape used=@ud]
    |-  ^-  tape
    ?~  core  out
    =/  ag=?  (by-agent e.i.core)
    =/  body=tape
      =/  b=tape  (trip rest:(front body.e.i.core))
      ?.(ag b (agent-core b))
    =/  key=tape  :(weld (spud k.i.core) ?:(ag " (written by an agent key)" ""))
    ?:  (gth (add used (lent body)) cap)
      $(core t.core, out :(weld out "## " key " (over the cap: read it)\0a\0a"))
    $(core t.core, out :(weld out "## " key "\0a" body "\0a\0a"), used (add used (lent body)))
  =/  index=tape  (zing (join "\0a" lines))
  %-  crip
  ;:  weld
    ?~(world "" :(weld "## World, from orrery\0a" (trip u.world) "\0a\0a"))
    (a-co:co (lent live))  " memories"
    ?:(brief " in these areas. Recall finds them by task; the full index lists every key.\0a\0a" ". Recall finds them by task; read opens one by key.\0a\0a")
    index
    ?~(core "" "\0a\0aCore (applies to every task):\0a\0a")
    core-text
  ==
::  +agent-core-keys: the live core entries an agent key wrote, in key
::  order. Keys could tag core once; these wait for the owner to keep or
::  untag them (the Knowledge view's notice).
++  agent-core-keys
  |=  es=(map path know-entry)
  ^-  (list path)
  %+  sort
    %+  murn  ~(tap by es)
    |=  [k=path e=know-entry]
    ?.  &((~(has in tags.e) 'core') =(~ (superseded e)) =('agent' (source-of e)))  ~
    `k
  aor
::  +agent-core: an agent's core text for the index, each line led by
::  "> ". The heading suffix " (written by an agent key)" cannot come
::  from a key name, which holds no space.
++  agent-core
  |=  b=tape
  ^-  tape
  %-  zing
  %+  join  "\0a"
  %+  turn  (to-wain:format (crip b))
  |=(l=@t `tape`(weld "> " (trip l)))
::  +stamp: the body a save stores: the prose under the old entry's front
::  matter, created kept (or set), author and source set when given,
::  verified today (by the author when there is one), and marked sensitive
::  or not as sens says.
::  The old entry's block passes through, every byte of it but the lines
::  of the fields set here (+front-put), so a YAML list, a comment or a
::  field this lib does not know survives a save.
++  stamp
  |=  [old=(unit know-entry) prose=@t author=@t source=@t now=@da sens=?]
  ^-  @t
  =/  meta=(list [k=@t v=@t])  ?~(old ~ meta:(front body.u.old))
  ::  an entry read as superseded only by the reader before CRLF support
  ::  (+superseded, a block closed by `----`) keeps that mark in a block
  ::  built here, so a save never makes it live
  =?  meta  ?&(?=(^ old) ?=(~ (meta-get meta 'superseded-by')))
    =/  sup=(unit @t)  (superseded u.old)
    ?~(sup meta (meta-put meta 'superseded-by' u.sup))
  =/  sets=(list [k=@t v=@t])
    ;:  weld
      ?^  (meta-get meta 'created')  ~
      ~[['created' (iso-day ?~(old now updated.u.old))]]
      ?:(=('' author) ~ ~[['author' author]])
      ?:(=('' source) ~ ~[['source' source]])
      ~[['verified' (iso-day now)]]
      ?:(=('' author) ~ ~[['verified-by' author]])
      ~[['sensitive' ?:(sens 'yes' '')]]
    ==
  =/  s  ?~(old ~ (front-split body.u.old))
  ?~  s
    (with-front (roll sets |=([[k=@t v=@t] m=_meta] (meta-put m k v))) prose)
  ::  the old block alone, its closing fence ended, then the fields set
  =/  eol=tape  ?:(?=(^ (find "\0d" open.u.s)) "\0d\0a" "\0a")
  =/  close=tape
    =/  fc=tape  (flop close.u.s)
    ?:  &(?=(^ fc) =('\0a' i.fc))  close.u.s
    (weld close.u.s eol)
  =/  blk=@t  (crip :(weld open.u.s `tape`(zing head.u.s) close))
  =.  blk  (roll sets |=([[k=@t v=@t] b=_blk] (front-put b k v)))
  (cat 3 blk prose)
::  +sensitive: marked `sensitive: yes` in its front matter. Only the owner
::  and keys cleared for it see such an entry (docs/agent-knowledge.md).
::  It fails closed. In doubt the entry is sensitive.
++  sensitive
  |=  e=know-entry
  ^-  ?
  (sens-text body.e)
::  +sens-leaf: the name of the record file kept beside a sensitive
::  memory's entry file.
++  sens-leaf  `@ta`%sensitive
::  +sens-plan: which records to write and which to drop. A key needs a
::  record exactly when its live entry is sensitive, or will not decode
::  (`~` in ents), which fails closed like +sensitive. Sensitivity is per
::  memory, so a sensitive memory that is also a folder marks nothing
::  under it. put: keys that need a record and lack one. cull: keys that
::  have one and should not, a plain entry or no entry at all.
++  sens-plan
  |=  [ents=(map path (unit know-entry)) recs=(set path)]
  ^-  [put=(set path) cull=(set path)]
  =/  want=(set path)
    %-  silt
    %+  murn  ~(tap by ents)
    |=  [k=path u=(unit know-entry)]
    ?:  |(?=(~ u) (sensitive u.u))  `k
    ~
  [(~(dif in want) recs) (~(dif in recs) want)]
::  +sens-text: does a body carry the mark? Every line from the opening
::  fence to the closing one is read with +field-of, as +front reads it,
::  so the name counts in any case and with CRLF line ends. It also
::  counts where +front sees no front matter: in a block with no field
::  or a line of prose in it, and under an opening fence that is never
::  closed. A rule right under the opening one closes nothing: the
::  reader before CRLF support read the mark below it.
++  sens-text
  |=  body=@t
  ^-  ?
  =/  a  (take-line (trip body))
  ?.  (fence-line l.a)  |
  =/  t=tape  r.a
  =/  top=?  &
  |-  ^-  ?
  ?~  t  |
  =/  b  (take-line t)
  ?:  &((fence-line l.b) !top)  |
  =/  f  (field-of l.b)
  ?:  &(?=(^ f) =('sensitive' k.u.f) (sens-on v.u.f))  &
  $(t r.b, top |)
::  +yes-word: a front-matter yes or true, in any case, with no tab or CR
++  yes-word
  |=  v=@t
  ^-  ?
  =/  w=tape  (cass (skip (trip v) |=(c=@tD |(=('\09' c) =('\0d' c)))))
  |(=("yes" w) =("true" w))
::  +sens-on: does a value of the mark set it? Anything but a plain no:
::  a quoted yes, a yes with a comment after it and a word we do not
::  know all leave the entry sensitive.
++  sens-on
  |=  v=@t
  ^-  ?
  =/  w=@t  (crip (cass (unq (trim-ws (trip v)))))
  !(~(has in (silt `(list @t)`~['' 'no' 'false' 'off' 'n' '0' 'null' '~'])) w)
::  +is-core: tagged core, so every session loads it (+index-text). Only
::  the owner adds or removes the tag. An agent key may not rewrite or
::  supersede an entry that has it.
++  is-core
  |=  e=know-entry
  ^-  ?
  (~(has in tags.e) 'core')
::  +key-save-check: the writer's second look at an agent key's save,
::  against the entry it replaces now (old), which may have changed since
::  the route read it. cleared: the key may read sensitive entries.
::  tainted: the key read sensitive text lately. The body to write, with
::  the sensitive mark raised when the entry has it, or why not.
++  key-save-check
  |=  [old=(unit know-entry) cleared=? tainted=? body=@t]
  ^-  (each @t tape)
  ?~  old  [%& ?:(tainted (raise-sens body) body)]
  ?:  (is-core u.old)  [%| "an agent key may not edit a core entry"]
  =/  sen=?  (sensitive u.old)
  ?:  &(sen !cleared)  [%| "the entry is not available to this agent key"]
  ?:  &(!sen tainted)  [%| "a tainted key may not edit an ordinary entry"]
  ?.  sen  [%& body]
  [%& (raise-sens body)]
::  +raise-sens: a body marked sensitive, as it is or with the mark set
++  raise-sens
  |=  body=@t
  ^-  @t
  ?:  (sens-text body)  body
  (front-put body 'sensitive' 'yes')
::  +core-tag: does a requested tag name core once the writer case-folds
::  it? An untag drops the folded tag, so 'Core' removes 'core' too.
++  core-tag
  |=  t=@t
  ^-  ?
  =('core' (crip (cass (trip t))))
::  ==  Lint: what a periodic tidy would fix, proposed, never applied here.
::
::  stale is an entry that names code (a file, an arm, a port, a commit) and
::  has not been verified, or edited, for +stale-days. Duplicates are found
::  without comparing every pair: each entry's eight rarest terms are its
::  signature, and only entries sharing three signature terms are compared.
::  On the live store that compared 38 pairs and found all 37 duplicates.
+$  lint
  $:  dups=(list [a=path b=path pct=@ud])
      broken=(list [from=path to=path])
      bad-super=(list [key=path to=@t])
      untagged=(list path)
      big=(list [key=path bytes=@ud])
      stale=(list [key=path days=@ud])
      orphans=(list path)
  ==
++  stale-days  ^-(@ud 30)
++  big-bytes  ^-(@ud 4.000)
::  +lint-without: the report with every item about a hidden entry left
::  out. Run over the whole store first, so a link to a hidden entry is
::  not reported as broken (and then "fixed" by deleting it).
++  lint-without
  |=  [l=lint hid=(set path)]
  ^-  lint
  =/  in  |=(k=path (~(has in hid) k))
  :*  (skip dups.l |=([a=path b=path *] |((in a) (in b))))
      (skip broken.l |=([f=path *] (in f)))
      (skip bad-super.l |=([k=path *] (in k)))
      (skip untagged.l in)
      (skip big.l |=([k=path *] (in k)))
      (skip stale.l |=([k=path *] (in k)))
      (skip orphans.l in)
  ==
::  +lint-with-pages: drop broken links whose target is an existing wiki page.
++  lint-with-pages
  |=  [l=lint pages=(set path)]
  ^-  lint
  l(broken (skip broken.l |=([* t=path] (~(has in pages) t))))
++  names-code
  |=  body=@t
  ^-  ?
  =/  low=tape  (cass (trip body))
  %+  lien
    `(list tape)`~[".hoon" ".js" ".py" ".rs" ".ts" ".json" "++" "localhost:" "commit "]
  |=(n=tape ?=(^ (find n low)))
::  +checked: when an entry was last known true, its verified date or else
::  its last edit.
++  checked
  |=  e=know-entry
  ^-  @da
  (fall (biff (meta-get meta:(front body.e) 'verified') from-iso-day) updated.e)
++  lint-run
  |=  [es=(list [key=path e=know-entry]) now=@da]
  ^-  lint
  =/  keys=(set path)  (silt (turn es |=([k=path *] k)))
  ::  a superseded entry is resolved. It still counts as a link target and
  ::  its own supersede link is checked, but nothing else in the tidy is
  ::  about it, or every pair a tidy resolved would be proposed again.
  =/  all=(list [key=path e=know-entry])  es
  =.  es  (skim es |=([* e=know-entry] =(~ (superseded e))))
  =/  sets=(map path (set @t))
    (malt (turn es |=([k=path e=know-entry] [k (term-set body.e)])))
  ::  bound before use: a zing straight into +roll is a fuse-loop
  =/  every=(list @t)  (zing (turn ~(val by sets) |=(s=(set @t) ~(tap in s))))
  =/  df=(map @t @ud)
    %+  roll  every
    |=  [t=@t m=(map @t @ud)]
    (~(put by m) t +((~(gut by m) t 0)))
  =/  sig=(list [t=@t k=path])
    %-  zing
    %+  turn  ~(tap by sets)
    |=  [k=path s=(set @t)]
    =/  ts=(list @t)
      %+  scag  8
      %+  sort  ~(tap in s)
      |=  [a=@t b=@t]
      =/  da=@ud  (~(got by df) a)
      =/  db=@ud  (~(got by df) b)
      ?:(=(da db) (aor a b) (lth da db))
    (turn ts |=(t=@t [t k]))
  =/  inv=(map @t (list path))
    %+  roll  sig
    |=  [[t=@t k=path] m=(map @t (list path))]
    (~(put by m) t [k (~(gut by m) t ~)])
  ::  a term on more than 20 signatures is not rare, and would cost its
  ::  square in pairs
  =/  prs=(list [path path])
    %-  zing
    %+  turn  ~(val by inv)
    |=  ks=(list path)
    ?:  (gth (lent ks) 20)  ~
    =/  s=(list path)  (sort ks aor)
    |-  ^-  (list [path path])
    ?~  s  ~
    (weld (turn t.s |=(b=path [i.s b])) $(s t.s))
  =/  cnt=(map [path path] @ud)
    %+  roll  prs
    |=  [p=[path path] m=(map [path path] @ud)]
    (~(put by m) p +((~(gut by m) p 0)))
  =/  dups=(list [a=path b=path pct=@ud])
    %+  sort
      %+  murn  ~(tap by cnt)
      |=  [[a=path b=path] n=@ud]
      ^-  (unit [a=path b=path pct=@ud])
      ?.  (gte n 3)  ~
      =/  o=@ud  (overlap (~(got by sets) a) (~(got by sets) b))
      ?.((gte o dup-at) ~ `[a b o])
    |=([x=[a=path b=path pct=@ud] y=[a=path b=path pct=@ud]] (gth pct.x pct.y))
  =/  outs=(list [from=path to=path])
    %-  zing
    (turn es |=([k=path e=know-entry] (turn (links body.e) |=(t=path [k t]))))
  =/  ends=(list path)  (zing (turn outs |=([f=path t=path] ~[f t])))
  =/  linked=(set path)  (silt ends)
  =/  by-key=(map path know-entry)  (malt all)
  :*  dups
      (skip outs |=([* t=path] (~(has in keys) t)))
    ::
      %+  murn  all
      |=  [k=path e=know-entry]
      ^-  (unit [key=path to=@t])
      =/  s=(unit @t)  (superseded e)
      ?~  s  ~
      =/  t=(unit path)  (key-of u.s)
      ?:  |(?=(~ t) !(~(has by by-key) u.t))  `[k u.s]
      =/  cur=path  u.t
      =/  seen=(set path)  (silt ~[k])
      |-  ^-  (unit [key=path to=@t])
      ?:  (~(has in seen) cur)  `[k u.s]
      =/  ne=(unit know-entry)  (~(get by by-key) cur)
      ?~  ne  ~
      =/  ns=(unit @t)  (superseded u.ne)
      ?~  ns  ~
      =/  nt=(unit path)  (key-of u.ns)
      ?~  nt  ~
      $(cur u.nt, seen (~(put in seen) cur))
    ::
      (murn es |=([k=path e=know-entry] ?.(=(~ tags.e) ~ `k)))
    ::
      %+  murn  es
      |=  [k=path e=know-entry]
      ^-  (unit [key=path bytes=@ud])
      =/  n=@ud  (met 3 body.e)
      ?.((gth n big-bytes) ~ `[k n])
    ::
      %+  murn  es
      |=  [k=path e=know-entry]
      ^-  (unit [key=path days=@ud])
      =/  c=@da  (checked e)
      =/  d=@ud  ?:((gth now c) (div (sub now c) ~d1) 0)
      ?.  &((gte d stale-days) (names-code body.e))  ~
      `[k d]
    ::
      (sort (murn es |=([k=path *] ?:((~(has in linked) k) ~ `k))) aor)
  ==
++  lint-json
  |=  l=lint
  ^-  json
  =/  ks  |=(p=path s+(spat p))
  =/  num  numb:enjs:format
  %-  pairs:enjs:format
  :~  :-  'counts'
      %-  pairs:enjs:format
      :~  ['duplicates' (num (lent dups.l))]
          ['broken_links' (num (lent broken.l))]
          ['bad_supersede' (num (lent bad-super.l))]
          ['untagged' (num (lent untagged.l))]
          ['oversized' (num (lent big.l))]
          ['stale' (num (lent stale.l))]
          ['orphans' (num (lent orphans.l))]
      ==
      :-  'duplicates'
      a+(turn dups.l |=([a=path b=path p=@ud] (pairs:enjs:format ~[['a' (ks a)] ['b' (ks b)] ['overlap' (num p)]])))
      :-  'broken_links'
      a+(turn broken.l |=([f=path t=path] (pairs:enjs:format ~[['from' (ks f)] ['to' (ks t)]])))
      :-  'bad_supersede'
      a+(turn bad-super.l |=([k=path t=@t] (pairs:enjs:format ~[['key' (ks k)] ['to' s+t]])))
      ['untagged' a+(turn untagged.l ks)]
      :-  'oversized'
      a+(turn big.l |=([k=path n=@ud] (pairs:enjs:format ~[['key' (ks k)] ['bytes' (num n)]])))
      :-  'stale'
      a+(turn stale.l |=([k=path d=@ud] (pairs:enjs:format ~[['key' (ks k)] ['days' (num d)]])))
      ['orphans' a+(turn orphans.l ks)]
  ==
::  +coalesce-key: the writer key fed to +coalesce-victim for revision `n`
::  with recorded `[who op]`. Only ordinary repeated saves ('save',
::  'remote-save', '') coalesce within one writer's run; creation,
::  conflicted saves ('conflict-save'), tag changes, verifies, supersedes,
::  restores, moves, and link rewrites are pinned so they are never
::  collapsed away inside the 5-minute history window.
++  coalesce-key
  |=  [n=@ud who=@t op=@t]
  ^-  @t
  ?:  |(=('' op) =('save' op) =('remote-save' op))  who
  (cat 3 'pin:' (scot %ud n))
::  +$  rev-meta: authenticated writer and operation for one stored revision
+$  rev-meta  [who=@t op=@t]
::  +decode-writers: decode a /writers grub noun, supporting both the
::  tagged [%1 (map @ud rev-meta)] shape and legacy (map @ud @t).
++  decode-writers
  |=  n=*
  ^-  (map @ud rev-meta)
  =/  v1=(unit [%1 m=(map @ud rev-meta)])
    (mole |.(;;([%1 m=(map @ud rev-meta)] n)))
  ?^  v1  m.u.v1
  =/  v0=(unit (map @ud @t))
    (mole |.(;;((map @ud @t) n)))
  ?~  v0  ~
  (~(run by u.v0) |=(w=@t [w 'save']))
::  +put-writer: record `[who op]` on revision `rev`, keeping the newest 64.
++  put-writer
  |=  [old=(map @ud rev-meta) rev=@ud who=@t op=@t]
  ^-  (map @ud rev-meta)
  =/  new=(map @ud rev-meta)  (~(put by old) rev [who op])
  =/  ks=(list @ud)  (sort ~(tap in ~(key by new)) gth)
  ?:  (lte (lent ks) 64)  new
  (malt (turn (scag 64 ks) |=(k=@ud [k (~(got by new) k)])))
::  +writer-display: map an internal writer id to its API `[writer kind]`.
::  `key-by` maps legacy agent key ids (`key-<id>`) to their human `by`.
++  writer-display
  |=  [who=@t key-by=(map @t @t)]
  ^-  (unit [writer=@t kind=@t])
  ?:  =('' who)  ~
  ?:  =('owner' who)  `['owner' 'owner']
  ?:  =('win-' (end [3 4] who))  `['owner' 'owner']
  ?:  =('~' (end [3 1] who))  `[who 'peer']
  ?:  =('key:' (end [3 4] who))  `[(rsh [3 4] who) 'agent']
  ?:  =('key-' (end [3 4] who))
    =/  kid=@t  (rsh [3 4] who)
    `[(~(gut by key-by) kid kid) 'agent']
  `[who 'owner']
::  +coalesce-victim: which revision a save's history prune drops, given
::  the live revisions [number date] NEWEST FIRST. The middle of three
::  goes when it sits inside one window of BOTH neighbours: it is then a
::  keystroke-scale intermediate of one burst. A revision that was the
::  head across a pause is the end of a session, so it stays, even when
::  it came soon after the one before it.
::
::
::  w: each revision's writer (+note-writer in app.hoon). prev goes only when the head is
::  the same writer's: a revision one window or writer made and another
::  then wrote over is the only copy of that writer's text, and is kept.
++  coalesce-victim
  |=  [live=(list [n=@ud d=@da w=@t]) window=@dr]
  ^-  (unit @ud)
  ?.  ?=([* * * *] live)  ~
  =/  top  i.live
  =/  prev  i.t.live
  =/  anchor  i.t.t.live
  ?.  =(w.top w.prev)  ~
  ::  a clock step backwards reads as no gap, rather than crashing sub
  =/  gap  |=([a=@da b=@da] ?:((lth a b) `@dr`0 (sub a b)))
  ?.  (lth (gap d.prev d.anchor) window)  ~
  ?.  (lth (gap d.top d.prev) window)  ~
  `n.prev
::  +rev-tag / +rev-at: a revision's own time. A move copies a page's
::  history to its new name one revision at a time, so each copy is dated
::  the move. It is tagged with the time it was first saved, and the
::  history list and the prune read that rather than the copy's date.
++  rev-tag
  |=  d=@da
  ^-  @t
  (cat 3 'at:' (scot %da d))
++  rev-at
  |=  [d=@da tags=(set @t)]
  ^-  @da
  =/  ts=(list @t)  ~(tap in tags)
  |-  ^-  @da
  ?~  ts  d
  ?.  =('at:' (end [3 3] i.ts))  $(ts t.ts)
  =/  t=(unit @da)  (slaw %da (rsh [3 3] i.ts))
  ?~  t  $(ts t.ts)
  u.t
--
