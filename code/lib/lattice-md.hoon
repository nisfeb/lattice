::  /lib/lattice-md, a GitHub-Flavored Markdown -> HTML renderer (server-side).
::  Own-page content: raw HTML is escaped. Only safe link schemes become hrefs.
::
::  `outside` lets an image load from another host. Off by default: an
::  <img> from a remote http(s) source shows the reader's IP to that host
::  (a tracking pixel), so it renders as a link to the image instead.
::  ~(render-md gfm &) turns it on for a page the reader chose to load.
::
|_  outside=_|
+$  refm  (map tape [url=tape title=tape])
+$  footm  (map tape [num=@ud text=tape])
::  +esc: HTML-escape a tape.
++  esc
  |=  t=tape
  ^-  tape
  %-  zing
  %+  turn  t
  |=  c=@tD
  ?+  c  ~[c]
    %'&'  "&amp;"
    %'<'  "&lt;"
    %'>'  "&gt;"
    %'"'  "&quot;"
  ==
::  scag/slag widen their arg to a GENERAL (nullable) tape. Called on a
::  ?=/?~-refined non-null tape they mull-grow (scag/slag ^+ b, but can return ~).
++  sc  |=([n=@ud t=tape] ^-(tape (scag n t)))
++  sl  |=([n=@ud t=tape] ^-(tape (slag n t)))
++  sn  |=([n=@ud t=tape] ^-(@tD (snag n t)))
++  snl  |=([n=@ud t=(list tape)] ^-(tape (snag n t)))
++  rr  |=(t=tape ^-(@tD (rear t)))
++  has  |=([p=tape t=tape] =(p (sc (lent p) t)))
++  ltrm  |=(t=tape ^-(tape ?~(t t ?:(=(' ' i.t) $(t t.t) t))))
++  rtrm  |=(t=tape (flop (ltrm (flop t))))
++  trim  |=(t=tape (rtrm (ltrm t)))
++  lead  |=(t=tape =|(n=@ud |-(^-(@ud ?~(t n ?:(|(=(' ' i.t) =(`@tD`9 i.t)) $(t t.t, n +(n)) n))))))
::  +allrun: is `t` (after trimming) n>=need repeats of char set `cs`, nonempty?
++  allrun
  |=  [t=tape cs=tape need=@ud]
  ^-  ?
  =/  s=tape  (trim t)
  ?:  (lth (lent s) need)  |
  |-  ^-  ?  ?~(s & ?:((lien cs |=(c=@tD =(c i.s))) $(s t.s) |))
::  +safe-url: allow http(s)/urb/mailto/relative. Block javascript:/data:/etc.
::  A protocol-relative `//host` is another host, not a relative ref, and
::  a browser reads `/\host` and `\\host` the same way, tabs and line
::  breaks dropped: all refused.
++  safe-url
  |=  u=tape
  ^-  ?
  =/  l=tape  (cass u)
  ?:  |((has "http://" l) (has "https://" l) (has "urb://" l) (has "mailto:" l))  &
  =/  s=tape  (skip (lstrip u) |=(c=@tD |(=(c '\09') =(c '\0a') =(c '\0d'))))
  ?:  ?&  ?=([@ @ *] s)
          |(=('/' i.s) =('\\' i.s))
          |(=('/' i.t.s) =('\\' i.t.s))
      ==
    |
  ?:  ?|(?=(~ u) =('/' i.u) =('#' i.u))  &
  ::  a relative ref has no scheme: no ':' before the first '/'
  =/  col  (find ":" l)
  =/  sl   (find "/" l)
  ?~  col  &
  ?~  sl   |
  (lth u.sl u.col)
++  a-html
  |=  [inner=tape url=tape title=tape]
  ^-  tape
  ?.  (safe-url url)  inner
  ::  a footnote reference (rewritten to #fn-id by sub-foot-refs) is superscript.
  ?:  (has "#fn-" url)
    :(weld "<sup class=\"fnref\"><a href=\"" (esc url) "\">" inner "</a></sup>")
  =/  ti=tape  ?~(title "" :(weld " title=\"" (esc title) "\""))
  ;:  weld
    "<a href=\""  (esc url)  "\""  ti
    " target=\"_blank\" rel=\"noopener noreferrer\">"  inner  "</a>"
  ==
::  +lstrip: `u` without the leading spaces and control bytes a browser
::  drops before it reads a url
++  lstrip
  |=  u=tape
  ^-  tape
  ?~  u  u
  ?:  (lte i.u ' ')  $(u t.u)
  u
::  +remote-url: does `u` name another host over http(s)?
++  remote-url
  |=  u=tape
  ^-  ?
  =/  l=tape  (cass (lstrip u))
  |((has "http://" l) (has "https://" l))
::  +route-url: does `u` carry a query other than the bare `data` of a
::  file's raw view? On this host that is a request to a route.
++  route-url
  |=  u=tape
  ^-  ?
  =/  q  (find "?" u)
  ?~  q  |
  !=("data" (sl +(u.q) u))
::  +safe-img: +safe-url, no remote source unless `outside`, and no
::  source on this host that calls a route. The browser loads an <img>
::  as the page is drawn, with the reader's session, and the text may
::  be a peer's or a clipped page's: "/apps/lattice/clip?url=.." as an
::  image made the reader's ship fetch that url and file a page.
::  `outside` does not lift this. Such an image renders as a link.
++  safe-img
  |=  u=tape
  ^-  ?
  ?&  (safe-url u)
      |(outside !(remote-url u))
      |((remote-url u) !(route-url u))
  ==
++  ends-with
  |=  [suf=tape hay=tape]
  ^-  ?
  =/  sl=@ud  (lent suf)
  =/  hl=@ud  (lent hay)
  ?:  (gth sl hl)  |
  =(suf (slag (sub hl sl) hay))
::  +url-ext: lowercased file extension of a url's path (no query/frag).
::  Skips the authority of a scheme://host url so a bare hostname is never
::  mistaken for a media extension.
++  url-ext
  |=  u=tape
  ^-  tape
  =/  s=tape  (trim u)
  =/  h  (find "#" s)
  =?  s  ?=(^ h)  (sc u.h s)
  =/  q  (find "?" s)
  =?  s  ?=(^ q)  (sc u.q s)
  =/  sc-sep  (find "://" s)
  =?  s  ?=(^ sc-sep)
    =/  aft=tape  (sl (add u.sc-sep 3) s)
    =/  p  (find "/" aft)
    ?~(p "" (sl +(u.p) aft))
  =/  r=tape  (flop s)
  =/  d  (find "." r)
  ?~  d  ""
  ?:  =(0 u.d)  ""
  =/  slash  (find "/" r)
  ?:  &(?=(^ slash) (lth u.slash u.d))  ""
  ?:  ?=(^ slash)
    ?:  =(+(u.d) u.slash)  ""
    (cass (flop (sc u.d r)))
  ?:  =(+(u.d) (lent r))  ""
  (cass (flop (sc u.d r)))
::  +media-kind: classify an embed URL as %audio, %video, or %image by explicit
::  #audio / #video hash hint or path extension.
++  media-kind
  |=  u=tape
  ^-  ?(%audio %video %image)
  =/  lc=tape  (cass (trim u))
  ?:  (ends-with "#audio" lc)  %audio
  ?:  (ends-with "#video" lc)  %video
  =/  e=tape  (url-ext u)
  ?:  ?|  =("mp3" e)  =("wav" e)  =("ogg" e)  =("oga" e)
          =("opus" e)  =("flac" e)  =("m4a" e)  =("aac" e)  =("weba" e)
      ==
    %audio
  ?:  ?|  =("mp4" e)  =("m4v" e)  =("webm" e)  =("ogv" e)  =("mov" e)
      ==
    %video
  %image
++  img-html
  |=  [alt=tape url=tape title=tape]
  ^-  tape
  ?:  &((safe-url url) !(safe-img url))
    (a-html (esc ?~(alt url alt)) url title)
  ?.  (safe-img url)  (esc alt)
  =/  mk=?(%audio %video %image)  (media-kind url)
  =/  ti=tape  ?~(title "" :(weld " title=\"" (esc title) "\""))
  ?:  ?=(%audio mk)
    :(weld "<audio controls preload=\"metadata\" src=\"" (esc url) "\"" ti ">" (esc ?~(alt "Audio" alt)) "</audio>")
  ?:  ?=(%video mk)
    :(weld "<video controls playsinline preload=\"metadata\" src=\"" (esc url) "\"" ti ">" (esc ?~(alt "Video" alt)) "</video>")
  :(weld "<img src=\"" (esc url) "\" alt=\"" (esc alt) "\"" ti " loading=\"lazy\">")
::  +scan-cap: how far an INLINE scan looks for its closing delimiter before
::  giving up and treating the opener as literal text.
::
::  Every unmatched inline delimiter used to cost a scan of the whole rest of
::  the paragraph, at EVERY position. So a paragraph of repeated "[[" (or
::  "**", or backticks) was quadratic. That is reachable from an
::  unauthenticated page render. 20KB of "[[" wedged the ship for hours.
::  Capping the lookahead bounds the worst case to cap*n instead of n^2.
::  2K is far longer than any real link text, code span or emphasis run, so
::  no realistic document renders differently.
++  scan-cap  ^~((mul 2 1.024))
::  +link-scan-cap: lookahead for a link's ( ) or [ref] tail, as long as
::  the browser's preview looks (4,096 characters: a signed or tracking
::  url runs past 512). Each scan also stops where another link starts
::  (+find-stop), so "[a](" spam costs one pass, not a full cap per link.
++  link-scan-cap  ^~(4.096)
::  +stop-run: how many characters at the head of `t` are not in `stops`,
::  a bit mask of byte values (see +stop-mask).
++  stop-run
  |=  [t=tape stops=@]
  ^-  @ud
  =|  n=@ud
  |-  ^-  @ud
  ?~  t  n
  ?.  =(0 (cut 0 [`@`i.t 1] stops))  n
  $(t t.t, n +(n))
::  +stop-mask: the bit mask of a set of characters, for +stop-run.
++  stop-mask
  |=  cs=tape
  ^-  @
  (roll cs |=([c=@tD a=@] (con a (bex c))))
::  +ib-stop: every character that can start an inline construct in +ib-in
::  (\ ` ! < [ * _ ~ and the hard break) or that +esc rewrites (& < > ").
++  ib-stop  ^~((stop-mask "&<>\"\\`![*_~\0a"))
::  +find-cap: (find nedl hay), giving up after +scan-cap characters.
++  find-cap
  |=  [nedl=tape hay=tape cap=@ud]
  ^-  (unit @ud)
  =|  i=@ud
  |-  ^-  (unit @ud)
  ?:  (gth i cap)  ~
  ?~  hay  ~
  ?:  =(nedl (scag (lent nedl) `tape`hay))  `i
  $(hay t.hay, i +(i))
::  +find-stop: where the first `c` in `hay` is, giving up after `cap`
::  characters and at the first place `stop` starts. `stop` is the
::  opener of the construct `c` closes, so a run of openers with no
::  closer costs each scan the distance to the next opener, and the
::  run as a whole one pass. With the cap alone each opener paid the
::  whole cap: 1 MB of "[a](" was 262.000 scans of 512 characters.
++  find-stop
  |=  [c=@tD hay=tape cap=@ud stop=tape]
  ^-  (unit @ud)
  =|  i=@ud
  ?>  ?=(^ stop)
  |-  ^-  (unit @ud)
  ?:  (gth i cap)  ~
  ?~  hay  ~
  ?:  =(c i.hay)  `i
  ?:  &(=(i.stop i.hay) (has t.stop t.hay))  ~
  $(hay t.hay, i +(i))
::  +match-bracket: index of the ] that closes the [ at position 0 (t is after
::  the opening [), honoring one level of nested []. %| when there is none:
::  %| %.n when the scan reached the end and met no ']' on the way, which
::  holds for every suffix too, and %| %.y when it gave up past +scan-cap
::  characters or a second level of nesting, or met a ']' that closed a
::  nested '[', which says nothing about the rest: in "[ a [b](/u)" the
::  scan from the first '[' fails, and the rest still holds a ']' and a
::  link. Uncapped and at any depth, a paragraph of nested brackets was
::  rescanned at every '[' (security audit run-1). Now each scan stops at
::  the cap or the second '[' after it.
++  match-bracket
  |=  t=tape
  ^-  (each @ud ?)
  =|  [i=@ud d=@ud met=_|]
  |-  ^-  (each @ud ?)
  ?:  (gth i scan-cap)  [%| &]
  ?~  t  [%| met]
  ?:  =('[' i.t)  ?:((gte d 1) [%| &] $(t t.t, i +(i), d +(d)))
  ?:  =(']' i.t)  ?:(=(0 d) [%& i] $(t t.t, i +(i), d (dec d), met &))
  $(t t.t, i +(i))
::  +take-paren: parse (url "title") starting at t (after the [text]). Returns
::  [url title rest] where rest is after the closing ).
++  take-paren
  |=  t=tape
  ^-  (unit [url=tape title=tape rest=tape])
  ?~  t  ~
  ?.  =('(' i.t)  ~
  ::  a destination does not hold the start of another link
  =/  close  (find-stop ')' t.t link-scan-cap "](")
  ?~  close  ~
  =/  guts=tape  (trim (sc u.close t.t))
  =/  rest=tape  (sl +(u.close) t.t)
  ::  optional "title" or 'title' at the end of guts
  =/  q  (find "\"" guts)
  ?~  q
    [~ guts "" rest]
  =/  url=tape  (trim (sc u.q guts))
  =/  aft=tape  (sl +(u.q) guts)
  =/  q2  (find "\"" aft)
  ?~  q2  [~ url "" rest]
  [~ url (sc u.q2 aft) rest]
::  +take-ref: parse [ref] starting at t (after [text]). Look up in refs.
++  take-ref
  |=  [t=tape label=tape refs=refm]
  ^-  (unit [url=tape title=tape rest=tape])
  ?~  t  ~
  ?.  =('[' i.t)  ~
  =/  close  (find-stop ']' t.t link-scan-cap "[")
  ?~  close  ~
  =/  key0=tape  (sc u.close t.t)
  =/  rest=tape  (sl +(u.close) t.t)
  =/  key=tape  ?~(key0 label key0)         :: [text][] uses text as ref
  =/  hit  (~(get by refs) (cass key))
  ?~  hit  ~
  `[url.u.hit title.u.hit rest]
::  +word-char: a letter, a digit, or a byte of a character past ASCII.
::  An underscore beside one is part of a word, not emphasis.
++  word-char
  |=  c=@tD
  ^-  ?
  ?|  &((gte c 'a') (lte c 'z'))
      &((gte c 'A') (lte c 'Z'))
      &((gte c '0') (lte c '9'))
      (gte c 128)
  ==
++  word-next  |=(t=tape ^-(? &(?=(^ t) (word-char i.t))))
++  lead-under  |=(t=tape =|(n=@ud |-(^-(@ud ?~(t n ?:(=('_' i.t) $(t t.t, n +(n)) n))))))
::  +find-under: index of the first `d` ("_" or "__") in `hay` within `cap`
::  characters that closes emphasis (not followed by a word character, even
::  across adjacent underscores). Single "_" also requires index > 0.
++  find-under
  |=  [d=tape hay=tape cap=@ud]
  ^-  (unit @ud)
  =/  dl=@ud  (lent d)
  =/  off=@ud  0
  |-  ^-  (unit @ud)
  ?:  (gth off cap)  ~
  =/  cl  (find-cap d hay (sub cap off))
  ?~  cl  ~
  =/  pos=@ud  (add off u.cl)
  =/  rest=tape  (sl (add u.cl dl) hay)
  ?.  |((word-next (sl (lead-under rest) rest)) &(=(1 dl) =(0 pos)))
    `pos
  $(hay (sl +(u.cl) hay), off +(pos))
::  +ib: render inline markdown to HTML (with reference map).
++  ib
  |=  [t=tape refs=refm]
  ^-  tape
  (ib-in t refs *(set @tD))
::  +ib-in: +ib carrying `no`, the set of closing characters a previous scan
::  has PROVED absent from the rest of this tape.
::
::  The asymmetric delimiters ('[' needs ']', '<http' needs '>') were quadratic.
::  With no closer anywhere, every opener scanned the whole remaining paragraph
::  and failed, at every position. That is reachable from an unauthenticated
::  render. 20KB of '[[' wedged the ship for hours. A failed scan is conclusive
::  for the whole remaining tape (and for every suffix of it), so we record the
::  closer and skip the scan from then on. Output is byte-identical. The flag
::  only skips scans whose answer is already known. Symmetric delimiters (**,
::  ~~, backtick) are self-limiting (a repeated delimiter is its own closer)
::  and stay on the capped +find-cap.
++  ib-in
  |=  [t=tape refs=refm no=(set @tD)]
  ^-  tape
  ?~  t  ""
  ::  a run of plain characters comes out as it went in, copied whole.
  ::  Every branch below needs one of the +ib-stop characters at the head
  ::  to fire, and +esc leaves the rest alone, so for any other character
  ::  the old code took the literal branch and emitted it unchanged. It did
  ::  that one character at a time, through every test and a weld, which
  ::  was about 15 s of a 1.5 MB page's 20 s render.
  =/  n=@ud  (stop-run t ib-stop)
  ?.  =(0 n)
    ::  underscores right after a word character are inside a word
    ::  ("max_size"), and open nothing: they pass with the run
    =/  aft=tape  (sl n t)
    =/  u=@ud  ?:((word-char (sn (dec n) t)) (lead-under aft) 0)
    (weld (sc (add n u) t) (ib-in (sl u aft) refs no))
  =/  c=@tD  i.t
  ::  a hard line break, as +join-para marks it. A line never holds a
  ::  line feed of its own, so document text cannot spell one.
  ?:  =('\0a' c)  (weld "<br>" (ib-in t.t refs no))
  ::  backslash escape
  ?:  ?&(=('\\' c) ?=(^ t.t) !=('\0a' i.t.t))
    (weld (esc ~[i.t.t]) (ib-in t.t.t refs no))
  ::  code span (single or double backtick)
  ?:  =('`' c)
    =/  dbl=?  &(?=(^ t.t) =('`' i.t.t))
    =/  op=tape  ?:(dbl "``" "`")
    =/  aft=tape  (sl (lent op) t)
    =/  close  (find-cap op aft scan-cap)
    ?~  close  (weld "`" (ib-in t.t refs no))
    =/  code=tape  (sc u.close aft)
    %+  weld  :(weld "<code>" (esc (trim code)) "</code>")
    (ib-in (sl (add u.close (lent op)) aft) refs no)
  ::  image ![alt](url) or ![alt][ref]. Same no-set guard as the link branch
  ::  below. A failed bracket scan is conclusive for the whole remaining tape,
  ::  so record it instead of re-scanning at every later '![' (20KB of "!["
  ::  was the same unauthenticated quadratic the link fix closed).
  ?:  ?&(=('!' c) ?=(^ t.t) =('[' i.t.t))
    ?:  (~(has in no) ']')  (weld "!" (ib-in t.t refs no))
    =/  aft=tape  (sl 2 t)          :: after ![
    =/  mb  (match-bracket aft)
    ?.  ?=(%& -.mb)  (weld "!" (ib-in t.t refs ?:(p.mb no (~(put in no) ']'))))
    =/  alt=tape  (sc p.mb aft)
    =/  post=tape  (sl +(p.mb) aft)  :: after ]
    =/  p  (take-paren post)
    ?^  p
      (weld (img-html alt url.u.p title.u.p) (ib-in rest.u.p refs no))
    =/  r  (take-ref post alt refs)
    ?^  r
      (weld (img-html alt url.u.r title.u.r) (ib-in rest.u.r refs no))
    (weld "!" (ib-in t.t refs no))
  ::  autolink <http...>
  ?:  ?&(=('<' c) |((has "<http" t) (has "<https" t)) ?!((~(has in no) '>')))
    =/  close  (find ">" t.t)
    ?~  close  (weld "&lt;" (ib-in t.t refs (~(put in no) '>')))
    =/  url=tape  (sc u.close t.t)
    %+  weld  (a-html (esc url) url "")
    (ib-in (sl +(u.close) t.t) refs no)
  ::  link [text](url) or [text][ref] or [ref]
  ?:  =('[' c)
    ?:  (~(has in no) ']')  (weld "[" (ib-in t.t refs no))
    =/  mb  (match-bracket t.t)
    ?.  ?=(%& -.mb)  (weld "[" (ib-in t.t refs ?:(p.mb no (~(put in no) ']'))))
    =/  txt=tape  (sc p.mb t.t)
    =/  post=tape  (sl +(p.mb) t.t)
    =/  p  (take-paren post)
    ?^  p
      (weld (a-html (ib-in txt refs no) url.u.p title.u.p) (ib-in rest.u.p refs no))
    =/  r  (take-ref post txt refs)
    ?^  r
      (weld (a-html (ib-in txt refs no) url.u.r title.u.r) (ib-in rest.u.r refs no))
    (weld "[" (ib-in t.t refs no))
  ::  bold+italic ***text***
  ?:  (has "***" t)
    =/  aft=tape  (sl 3 t)
    =/  cl  (find-cap "***" aft scan-cap)
    ?~  cl  (weld (esc ~[c]) (ib-in t.t refs no))
    %+  weld  :(weld "<strong><em>" (ib-in (sc u.cl aft) refs no) "</em></strong>")
    (ib-in (sl (add u.cl 3) aft) refs no)
  ::  bold **text** or __text__
  ?:  |((has "**" t) (has "__" t))
    =/  d=tape  (sc 2 t)
    =/  aft=tape  (sl 2 t)
    =/  cl
      ?:(=('_' c) (find-under d aft scan-cap) (find-cap d aft scan-cap))
    ?~  cl
      ?:  =('_' c)
        =/  u=@ud  (lead-under t)
        (weld (sc u t) (ib-in (sl u t) refs no))
      (weld (esc ~[c]) (ib-in t.t refs no))
    %+  weld  :(weld "<strong>" (ib-in (sc u.cl aft) refs no) "</strong>")
    (ib-in (sl (add u.cl 2) aft) refs no)
  ::  strikethrough ~~text~~
  ?:  (has "~~" t)
    =/  aft=tape  (sl 2 t)
    =/  cl  (find-cap "~~" aft scan-cap)
    ?~  cl  (weld (esc ~[c]) (ib-in t.t refs no))
    %+  weld  :(weld "<del>" (ib-in (sc u.cl aft) refs no) "</del>")
    (ib-in (sl (add u.cl 2) aft) refs no)
  ::  italic *text* (asterisk: no intraword restriction)
  ?:  =('*' c)
    =/  cl  (find-cap "*" t.t scan-cap)
    ?~  cl  (weld "*" (ib-in t.t refs no))
    ?:  =(0 u.cl)  (weld "*" (ib-in t.t refs no))
    %+  weld  :(weld "<em>" (ib-in (sc u.cl t.t) refs no) "</em>")
    (ib-in (sl +(u.cl) t.t) refs no)
  ::  italic _text_ (underscore: only at word boundaries. An opener
  ::  after a word character never gets here: the plain run above took
  ::  it. A closer with a word character after it is skipped by +find-under.)
  ?:  =('_' c)
    =/  cl  (find-under "_" t.t scan-cap)
    ?~  cl  (weld "_" (ib-in t.t refs no))
    %+  weld  :(weld "<em>" (ib-in (sc u.cl t.t) refs no) "</em>")
    (ib-in (sl +(u.cl) t.t) refs no)
  ::  literal char
  (weld (esc ~[c]) (ib-in t.t refs no))
::  ── block level ────────────────────────────────────────────────────────────
::  +is-ref-def: a `[label]: url "title"` reference definition line -> entry.
++  is-ref-def
  |=  ln=tape
  ^-  (unit [key=tape url=tape title=tape])
  =/  s=tape  (trim ln)
  ?~  s  ~
  ?.  =('[' i.s)  ~
  =/  close  (find "]:" t.s)
  ?~  close  ~
  =/  key=tape  (sc u.close t.s)
  =/  rest=tape  (trim (sl (add u.close 2) t.s))
  ?~  rest  ~
  ::  the destination is one word, then nothing or a quoted title. Any
  ::  other line is prose that starts with a bracketed label ("[10:02]:
  ::  called Bob"), and taking it as a definition deleted it from the page.
  =/  sp  (find " " rest)
  ?~  sp  [~ (cass key) rest ""]
  =/  url=tape  (sc u.sp rest)
  =/  ti=tape  (ltrm (sl u.sp rest))
  ?.  &(?=(^ ti) =('"' i.ti))  ~
  =/  q2  (find "\"" t.ti)
  [~ (cass key) url ?~(q2 t.ti (sc u.q2 t.ti))]
::  +mark-code: each line with `v`, true when +rb reads it as code: a
::  fence line or a line inside a fenced block. Such a line passes
::  verbatim: the passes that run before +rb must not read a definition
::  out of it or rewrite a footnote mark in it. The lines are walked as
::  +rb takes them (+code-walk), so a line that only looks like a fence,
::  in a list item or a table row, opens nothing. +rb reads them with the
::  definitions taken out, so the walk does too, and a definition inside
::  a fenced block is code and stays.
::
::  Every line comes back with its quote markers capped (+cap-quote-depth)
::  but a line inside a fenced block, which is the block's to the byte.
::  The walk reads the capped lines, so it costs what +rb does.
++  mark-code
  |=  raw=(list tape)
  ^-  (list [v=? l=tape])
  =/  lines=(list tape)  (turn raw cap-quote-depth)
  =/  vis=(list [n=@ud l=tape])
    =|  [n=@ud out=(list [n=@ud l=tape])]
    |-  ^-  (list [n=@ud l=tape])
    ?~  lines  (flop out)
    ?:  |(?=(^ (is-foot-def i.lines)) ?=(^ (is-ref-def i.lines)))
      $(lines t.lines, n +(n))
    $(lines t.lines, n +(n), out [[n i.lines] out])
  =/  st=(list @ud)  (code-walk (turn vis tail))
  ::  a definition line taken out is code when the fence around it goes
  ::  on past it: the last line walked opened it or is inside it, at the
  ::  top (1 or 3)
  =|  [n=@ud last=@ud out=(list [v=? l=tape])]
  |-  ^-  (list [v=? l=tape])
  ?~  lines  (flop out)
  ?~  raw  (flop out)
  ?:  &(?=(^ vis) ?=(^ st) =(n n.i.vis))
    %=  $
      lines  t.lines
      raw    t.raw
      n      +(n)
      vis    t.vis
      st     t.st
      last   i.st
      out    [[!=(0 i.st) ?:((gte i.st 3) i.raw i.lines)] out]
    ==
  =/  c=?  |(=(1 last) =(3 last))
  $(lines t.lines, raw t.raw, n +(n), out [[c ?:(c i.raw i.lines)] out])
::  +code-walk: the blocks of `lines` as +rb takes them, a state a line:
::  0 not code, 1 a fence's opening line, 3 a line inside it, 2 its
::  closing line. In a quote, 1 and 2 read 2, and 3 reads 4.
++  code-walk
  |=  lines=(list tape)
  ^-  (list @ud)
  =|  out=(list @ud)
  |-  ^-  (list @ud)
  ?~  lines  (flop out)
  =/  s=tape  (trim i.lines)
  ?~  s  $(lines t.lines, out [0 out])
  ?:  |((has "```" s) (has "~~~" s))
    ::  the opener, then +take-fence's body and closing line
    =/  fence=tape  (sc 3 s)
    =/  r=(list tape)  t.lines
    =.  out  [1 out]
    |-  ^-  (list @ud)
    ?~  r  (flop out)
    ?:  (has fence (trim i.r))  ^$(lines t.r, out [2 out])
    $(r t.r, out [3 out])
  ?:  |((allrun s "-" 3) (allrun s "*" 3) (allrun s "_" 3))
    $(lines t.lines, out [0 out])
  ?:  (gth (atx i.lines) 0)  $(lines t.lines, out [0 out])
  ?:  ?&  ?=(^ t.lines)
          (gth (setext-under (trim i.t.lines)) 0)
          !=('>' i.s)
          ?=(~ (list-mark i.lines))
      ==
    $(lines t.t.lines, out [0 0 out])
  ?:  =('>' i.s)
    ::  +take-quote's lines, one marker off each, walked again
    =|  q=(list tape)
    =/  r=(list tape)  lines
    |-  ^-  (list @ud)
    ?:  ?&(?=(^ r) =('>' (trim-head i.r)))
      $(r t.r, q [(ltrm (sl 1 (ltrm i.r))) q])
    =/  qs=(list @ud)
      %+  turn  (code-walk (flop q))
      |=(c=@ud ?:(=(0 c) 0 ?:(|(=(3 c) =(4 c)) 4 2)))
    ^$(lines r, out (weld (flop qs) out))
  ?:  &(?=(^ (find "|" s)) ?=(^ t.lines) (table-sep (trim i.t.lines)))
    =/  tr  (take-table-rows t.t.lines)
    $(lines +.tr, out (weld (reap (add 2 (lent -.tr)) 0) out))
  =/  r=[n=@ud r=(list tape)]
    ?^  (list-mark i.lines)  (list-rest lines)
    (para-rest lines)
  $(lines r.r, out (weld (reap n.r 0) out))
::  +list-rest: how many lines +take-list takes, and the lines after
++  list-rest
  |=  lines=(list tape)
  ^-  [n=@ud r=(list tape)]
  =/  n=@ud  0
  =/  ind=@ud  0
  =/  blanks=@ud  0
  |-  ^-  [n=@ud r=(list tape)]
  ?~  lines  [n ~]
  =/  lm  (list-mark i.lines)
  ?^  lm  $(lines t.lines, n +(n), blanks 0, ind ind.u.lm)
  ?:  ?=(~ (trim i.lines))
    ?:  (gth blanks 0)  [n lines]
    ?~  t.lines  [n lines]
    ?~  (list-mark i.t.lines)  [n lines]
    $(lines t.lines, n +(n), blanks +(blanks))
  ?:  (gth (lead i.lines) ind)  $(lines t.lines, n +(n), blanks 0)
  [n lines]
::  +para-rest: how many lines +take-para takes, and the lines after
++  para-rest
  |=  lines=(list tape)
  ^-  [n=@ud r=(list tape)]
  ?~  lines  [0 ~]
  =/  n=@ud  1
  =/  r=(list tape)  t.lines
  |-  ^-  [n=@ud r=(list tape)]
  ?:  ?&(?=(^ r) ?=(^ (trim i.r)) !(block-start r))
    $(r t.r, n +(n))
  [n r]
::  +collect-refs: pull every reference-definition line out. Return [refs kept].
++  collect-refs
  |=  lines=(list [v=? l=tape])
  ^-  [refm (list tape)]
  =|  refs=refm
  =|  kept=(list tape)
  |-  ^-  [refm (list tape)]
  ?~  lines  [refs (flop kept)]
  =/  rd  ?:(v.i.lines ~ (is-ref-def l.i.lines))
  ?^  rd
    $(lines t.lines, refs (~(put by refs) key.u.rd [url.u.rd title.u.rd]))
  $(lines t.lines, kept [l.i.lines kept])
::  ── footnotes ─────────────────────────────────────────────────────────────
::  +is-foot-def: a `[^id]: text` footnote definition line -> [id text].
++  is-foot-def
  |=  ln=tape
  ^-  (unit [id=tape text=tape])
  =/  s=tape  (trim ln)
  ?.  (has "[^" s)  ~
  =/  close  (find "]:" s)
  ?~  close  ~
  =/  id=tape  (sc (sub u.close 2) (sl 2 s))
  ?~  id  ~
  `[id (trim (sl (add u.close 2) s))]
::  +collect-footnotes: pull `[^id]: text` definitions out and number them (in
::  order). The refs themselves are rewritten to links by +sub-foot-refs.
++  collect-footnotes
  |=  lines=(list [v=? l=tape])
  ^-  [footm (list [v=? l=tape])]
  =|  foot=footm
  =|  kept=(list [v=? l=tape])
  =/  n=@ud  0
  |-  ^-  [footm (list [v=? l=tape])]
  ?~  lines  [foot (flop kept)]
  =/  fd  ?:(v.i.lines ~ (is-foot-def l.i.lines))
  ?^  fd
    $(lines t.lines, n +(n), foot (~(put by foot) id.u.fd [+(n) text.u.fd]))
  $(lines t.lines, kept [i.lines kept])
::  +sub-foot-refs: rewrite each `[^id]` reference whose id has a definition to
::  a `[num](#fn-id)` link (which +ib renders and +a-html superscripts).
++  sub-foot-refs
  |=  [t=tape foot=footm]
  ^-  tape
  ::  no definitions -> nothing can rewrite. Skip the whole-document pass that
  ::  every footnote-free md render used to pay.
  ?:  =(0 ~(wyt by foot))  t
  |-  ^-  tape
  ?~  t  ""
  ::  an escaped character and a code span pass as written, read as
  ::  +ib-in reads them: a footnote mark in code is code
  ?:  &(=('\\' i.t) ?=(^ t.t))  [i.t i.t.t $(t t.t.t)]
  ?:  =('`' i.t)
    =/  op=tape  ?:(&(?=(^ t.t) =('`' i.t.t)) "``" "`")
    =/  aft=tape  (sl (lent op) t)
    =/  close  (find-cap op aft scan-cap)
    ?~  close  [i.t $(t t.t)]
    =/  n=@ud  (add u.close (lent op))
    :(weld op (sc n aft) $(t (sl n aft)))
  ?:  &(=('[' i.t) ?=(^ t.t) =('^' i.t.t))
    =/  aft=tape  (sl 2 t)
    ::  capped: a footnote id is short, and the uncapped find made 20KB of
    ::  "[^" spam quadratic on the unauthenticated render path.
    =/  close  (find-stop ']' aft link-scan-cap "[")
    ?~  close  (weld "[^" $(t t.t.t))
    =/  id=tape  (sc u.close aft)
    =/  hit  (~(get by foot) id)
    ?~  hit  (weld "[^" $(t aft))
    %+  weld  :(weld "[" (a-co:co num.u.hit) "](#fn-" id ")")
    $(t (sl +(u.close) aft))
  (weld ~[i.t] $(t t.t))
::  +render-footnotes: the numbered footnote list appended to the document.
++  render-footnotes
  |=  foot=footm
  ^-  tape
  ?:  =(0 ~(wyt by foot))  ""
  =/  items
    %+  sort  ~(tap by foot)
    |=([a=[id=tape num=@ud text=tape] b=[id=tape num=@ud text=tape]] (lth num.a num.b))
  =/  lis=tape
    %-  zing
    %+  turn  items
    |=  [id=tape num=@ud text=tape]
    ^-  tape
    (zing ~["<li id=\"fn-" (esc id) "\">" (ib text *refm) "</li>"])
  (zing ~["<hr class=\"fn-sep\"><ol class=\"footnotes\">" lis "</ol>"])
::  +setext-under: '===' -> 1 (h1), '---' -> 2 (h2), else 0.
++  setext-under
  |=  s=tape
  ^-  @ud
  ?:  (allrun s "=" 1)  1
  ?:  (allrun s "-" 2)  2
  0
::  +list-mark: parse a list-item line -> [indent ordered task content] or ~.
++  list-mark
  |=  ln=tape
  ^-  (unit [ind=@ud ord=? task=(unit ?) body=tape])
  =/  ind=@ud  (lead ln)
  =/  s=tape  (sl ind ln)
  ?~  s  ~
  ::  unordered: - * +  then a space
  ?:  &(?=(^ t.s) =(' ' i.t.s) |(=('-' i.s) =('*' i.s) =('+' i.s)))
    =/  rest=tape  (ltrm (sl 1 s))
    =^  task  rest  (take-task rest)
    [~ ind | task rest]
  ::  ordered: digits then . or ) then space
  =/  ds=@ud  (digs s)
  ?:  &((gth ds 0) (gth (lent s) ds) |(=('.' (sn ds s)) =(')' (sn ds s))))
    =/  aft=tape  (sl +(ds) s)
    ?.  ?|(?=(~ aft) =(' ' i.aft))  ~
    =/  rest=tape  (ltrm aft)
    =^  task  rest  (take-task rest)
    [~ ind & task rest]
  ~
++  digs  |=(t=tape =|(n=@ud |-(^-(@ud ?~(t n ?:(&((gte i.t '0') (lte i.t '9')) $(t t.t, n +(n)) n))))))
::  +take-task: strip a leading [ ] / [x] checkbox. Report its state.
++  take-task
  |=  t=tape
  ^-  [(unit ?) tape]
  ?.  ?&  (gte (lent t) 4)
          =('[' (sn 0 t))
          =(']' (sn 2 t))
          ?|(=(' ' (sn 1 t)) =('x' (sn 1 t)) =('X' (sn 1 t)))
      ==
    [~ t]
  [`(gth (sn 1 t) ' ') (ltrm (sl 3 t))]
::  +take-fence: gather raw lines until the closing fence. Return [body rest].
++  take-fence
  |=  [lines=(list tape) fence=tape]
  ^-  [(list tape) (list tape)]
  =|  body=(list tape)
  |-  ^-  [(list tape) (list tape)]
  ?~  lines  [(flop body) ~]
  ?:  (has fence (trim i.lines))  [(flop body) t.lines]
  $(lines t.lines, body [i.lines body])
++  fence-html
  |=  [lang=tape body=(list tape)]
  ^-  tape
  =/  cls=tape  ?~(lang "" :(weld " class=\"language-" (esc lang) "\""))
  =/  code=tape
    %-  zing
    %+  turn  body
    |=(l=tape (weld (esc l) "\0a"))
  :(weld "<pre><code" cls ">" code "</code></pre>")
::  +table-sep: is `s` a GFM table separator row (| :---: | --- |)?
++  table-sep
  |=  s=tape
  ^-  ?
  =/  t=tape  (trim s)
  ?:  ?=(~ (find "-" t))  |
  |-  ^-  ?
  ?~  t  &
  ?:  (lien "|:- " |=(c=@tD =(c i.t)))  $(t t.t)
  |
::  +split-row: split a `| a | b |` line into trimmed cells.
++  split-row
  |=  ln=tape
  ^-  (list tape)
  =/  s=tape  (trim ln)
  =.  s  ?:(&(?=(^ s) =('|' i.s)) (sl 1 s) s)
  =.  s  ?:(&(?=(^ s) =('|' (rr s))) (sc (dec (lent s)) s) s)
  %+  turn  (split-pipe s)
  |=(c=tape (trim c))
::  +split-pipe: split on unescaped '|'.
++  split-pipe
  |=  t=tape
  ^-  (list tape)
  =|  [cur=tape out=(list tape)]
  |-  ^-  (list tape)
  ?~  t  (flop [(flop cur) out])
  ?:  &(=('\\' i.t) ?=(^ t.t) =('|' i.t.t))
    $(t t.t.t, cur ['|' cur])
  ?:  =('|' i.t)  $(t t.t, cur ~, out [(flop cur) out])
  $(t t.t, cur [i.t cur])
::  +take-table: header line + separator + rows -> <table>; return [html rest].
++  take-table
  |=  [lines=(list tape) refs=refm]
  ^-  [tape (list tape)]
  ?~  lines  ["" ~]
  ::  a table needs a separator row. rb only calls us when one exists, but the
  ::  compiler needs the guard to reach i.t.lines / t.t.lines.
  ?~  t.lines  ["" lines]
  =/  heads=(list tape)  (split-row i.lines)
  =/  aligns=(list tape)
    %+  turn  (split-row i.t.lines)
    |=  c=tape
    ^-  tape
    =/  l=?  &(?=(^ c) =(':' i.c))
    =/  r=?  &(?=(^ c) =(':' (rr c)))
    ?:  &(l r)  " style=\"text-align:center\""
    ?:  r  " style=\"text-align:right\""
    ?:  l  " style=\"text-align:left\""
    ""
  ::  cells and aligns walk together. The old gulf+snag indexing re-walked
  ::  both lists per column, O(columns^2) per row on the unauthenticated
  ::  render path (a single 20KB row was ~100M steps).
  =/  hcells=tape  (zing (cells-html heads aligns refs "th"))
  =/  hd=tape  (zing ~["<thead><tr>" hcells "</tr></thead>"])
  =/  trr  (take-table-rows t.t.lines)
  =/  rows=(list tape)  -.trr
  =/  rest=(list tape)  +.trr
  =/  brows=tape
    %-  zing
    %+  turn  rows
    |=  r=tape
    ^-  tape
    =/  tds=tape  (zing (cells-html (split-row r) aligns refs "td"))
    (zing ~["<tr>" tds "</tr>"])
  =/  bd=tape  (zing ~["<tbody>" brows "</tbody>"])
  [(zing ~["<table>" hd bd "</table>"]) rest]
::  +cells-html: one <th>/<td> per cell, cells and aligns consumed in step.
++  cells-html
  |=  [cells=(list tape) aligns=(list tape) refs=refm tag=tape]
  ^-  (list tape)
  ?~  cells  ~
  :_  $(cells t.cells, aligns ?~(aligns ~ t.aligns))
  :(weld "<" tag ?~(aligns "" i.aligns) ">" (ib i.cells refs) "</" tag ">")
++  take-table-rows
  |=  lines=(list tape)
  ^-  [(list tape) (list tape)]
  =|  rows=(list tape)
  |-  ^-  [(list tape) (list tape)]
  ?~  lines  [(flop rows) ~]
  ?:  ?|(?=(~ (trim i.lines)) ?=(~ (find "|" i.lines)))  [(flop rows) lines]
  $(lines t.lines, rows [i.lines rows])
::  +take-quote: gather '>'-prefixed lines, strip one '>', recurse.
++  take-quote
  |=  [lines=(list tape) refs=refm]
  ^-  [tape (list tape)]
  =|  inner=(list tape)
  |-  ^-  [tape (list tape)]
  ?:  ?&(?=(^ lines) =('>' (trim-head i.lines)))
    =/  s=tape  (ltrm i.lines)
    =/  stripped=tape  (ltrm (sl 1 s))    :: drop one '>' and a space
    $(lines t.lines, inner [stripped inner])
  [:(weld "<blockquote>" (rb (flop inner) refs) "</blockquote>") lines]
++  trim-head  |=(t=tape =/(s (ltrm t) ?~(s '0' i.s)))
::  +take-para: gather consecutive plain lines into a paragraph. Return [html rest].
++  take-para
  |=  [lines=(list tape) refs=refm]
  ^-  [tape (list tape)]
  ::  the first line is the paragraph's whatever it looks like. +rb sends
  ::  it here because no other block took it, and a call that consumed
  ::  nothing would hand +rb the same lines again, forever.
  ?~  lines  ["" ~]
  =/  buf=(list tape)  ~[i.lines]
  =/  lines=(list tape)  t.lines
  |-  ^-  [tape (list tape)]
  ?:  ?&  ?=(^ lines)
          ?=(^ (trim i.lines))
          ?!((block-start lines))
      ==
    $(lines t.lines, buf [i.lines buf])
  =/  txt=tape  (join-para (flop buf))
  [:(weld "<p>" (ib txt refs) "</p>") lines]
::  +join-para: join lines with a space. A line that ends in two spaces
::  is joined with a line feed instead, which +ib-in draws as <br>. The
::  tag itself cannot be written here: the inline pass escapes every tag
::  in its input, so the break showed as the text "<br>".
++  join-para
  |=  ls=(list tape)
  ^-  tape
  ?~  ls  ""
  ?~  t.ls  (rtrm i.ls)
  =/  br=?  &((gte (lent i.ls) 2) =("  " (sl (sub (lent i.ls) 2) i.ls)))
  :(weld (rtrm i.ls) ?:(br "\0a" " ") $(ls t.ls))
::  +block-start: does the FIRST line begin a non-paragraph block?
++  block-start
  |=  lines=(list tape)
  ^-  ?
  ?~  lines  |
  =/  s=tape  (trim i.lines)
  ?~  s  &
  ?:  (gth (atx i.lines) 0)  &
  ?:  =('>' i.s)  &
  ?:  |((has "```" s) (has "~~~" s))  &
  ?:  |((allrun s "-" 3) (allrun s "*" 3) (allrun s "_" 3))  &
  ?:  ?=(^ (list-mark i.lines))  &
  ?:  &(?=(^ (find "|" s)) ?=(^ t.lines) (table-sep (trim i.t.lines)))  &
  ?:  &(?=(^ t.lines) (gth (setext-under (trim i.t.lines)) 0))  &
  |
::  +take-list: parse a list block into nested <ul>/<ol>. Return [html rest].
++  take-list
  |=  [lines=(list tape) refs=refm]
  ^-  [tape (list tape)]
  =|  items=(list [ind=@ud ord=? task=(unit ?) body=(list tape)])
  =/  blanks=@ud  0
  |^  ^-  [tape (list tape)]
      ?~  lines  [(render items) ~]
      =/  lm  (list-mark i.lines)
      ?^  lm
        %=  $
          lines   t.lines
          blanks  0
          items   [[ind.u.lm ord.u.lm task.u.lm ~[body.u.lm]] items]
        ==
      ?:  ?=(~ (trim i.lines))
        ?:  (gth blanks 0)  [(render items) lines]
        =/  nxt  ?~(t.lines ~ (list-mark i.t.lines))
        ?~  nxt  [(render items) lines]
        $(lines t.lines, blanks +(blanks))
      ::  an indented continuation line: accumulate in reverse, join once in +render
      ?:  &(?=(^ items) (gth (lead i.lines) ind.i.items))
        $(lines t.lines, blanks 0, items [i.items(body [(trim i.lines) body.i.items]) t.items])
      [(render items) lines]
  ::  +render: flat-stack nesting via deferred </li>. Output accumulates as a
  ::  LIST of chunks zinged once at the end. The old shape welded every item
  ::  onto one growing tape, re-copying the whole document per item (quadratic
  ::  in list size, reachable from the unauthenticated render).
  ++  render
    |=  its=(list [ind=@ud ord=? task=(unit ?) body=(list tape)])
    ^-  tape
    =/  seq  (flop its)
    =/  stack=(list [ind=@ud ord=?])  ~
    =/  acc=(list tape)  ~
    |-  ^-  tape
    ?~  seq
      ?~  stack  (zing (flop acc))
      $(stack t.stack, acc [:(weld "</li>" ?:(ord.i.stack "</ol>" "</ul>")) acc])
    =/  it  i.seq
    =/  aj  (adjust stack ind.it ord.it)
    =.  acc  (weld (flop -.aj) acc)
    =.  stack  +.aj
    =/  cb=tape
      ?~  task.it  ""
      ?:(u.task.it "<input type=\"checkbox\" checked disabled> " "<input type=\"checkbox\" disabled> ")
    =/  bt=tape  (zing (join " " (flop body.it)))
    =.  acc  [:(weld "<li>" cb (ib bt refs)) acc]
    $(seq t.seq)
  ::  +adjust: the chunks to emit (in order) + the new stack, so the top of
  ::  the stack matches [ind ord].
  ++  adjust
    |=  [stack=(list [ind=@ud ord=?]) ind=@ud ord=?]
    ^-  [(list tape) (list [ind=@ud ord=?])]
    =/  acc=(list tape)  ~
    |-  ^-  [(list tape) (list [ind=@ud ord=?])]
    ?~  stack
      [(flop [?:(ord "<ol>" "<ul>") acc]) [ind ord]~]
    ?:  (lth ind ind.i.stack)
      $(acc [:(weld "</li>" ?:(ord.i.stack "</ol>" "</ul>")) acc], stack t.stack)
    ?:  =(ind ind.i.stack)
      ::  same indent, same marker kind: next item of the same list.
      ?:  =(ord ord.i.stack)
        [(flop ["</li>" acc]) stack]
      ::  same indent, marker kind changed (bullet<->number): GFM starts a new
      ::  list. Close this one and open the other.
      :_  [[ind ord] t.stack]
      (flop [:(weld "</li>" ?:(ord.i.stack "</ol>" "</ul>") ?:(ord "<ol>" "<ul>")) acc])
    [(flop [?:(ord "<ol>" "<ul>") acc]) [[ind ord] stack]]
  --
::  +rb: render a list of block lines to HTML.
++  rb
  |=  [lines=(list tape) refs=refm]
  ^-  tape
  ?~  lines  ""
  =/  ln=tape  i.lines
  =/  s=tape  (trim ln)
  ?:  ?=(~ s)  (rb t.lines refs)
  ::  fenced code
  ?:  |((has "```" s) (has "~~~" s))
    =/  fence=tape  (sc 3 s)
    =/  lang=tape  (trim (sl 3 s))
    =/  fr=[(list tape) (list tape)]  (take-fence t.lines fence)
    (weld (fence-html lang -.fr) (rb +.fr refs))
  ::  hr
  ?:  |((allrun s "-" 3) (allrun s "*" 3) (allrun s "_" 3))
    (weld "<hr>" (rb t.lines refs))
  ::  atx heading
  =/  n=@ud  (atx ln)
  ?:  (gth n 0)
    =/  aft=tape  (sl n s)
    =/  txt=tape  (trim (hash-strip (sl (lead aft) aft)))
    =/  tag=tape  (weld "h" (a-co:co n))
    (weld :(weld "<" tag ">" (ib txt refs) "</" tag ">") (rb t.lines refs))
  ::  setext heading. A quote or a list item over a line of dashes is
  ::  that block and then a rule, not a heading made of its marker.
  ?:  ?&  ?=(^ t.lines)
          (gth (setext-under (trim i.t.lines)) 0)
          !=('>' i.s)
          ?=(~ (list-mark ln))
      ==
    =/  lvl=@ud  (setext-under (trim i.t.lines))
    =/  tag=tape  ?:(=(1 lvl) "h1" "h2")
    (weld :(weld "<" tag ">" (ib s refs) "</" tag ">") (rb t.t.lines refs))
  ::  blockquote
  ?:  =('>' i.s)
    =/  qr=[tape (list tape)]  (take-quote lines refs)
    (weld -.qr (rb +.qr refs))
  ::  table
  ?:  &(?=(^ (find "|" s)) ?=(^ t.lines) (table-sep (trim i.t.lines)))
    =/  tr=[tape (list tape)]  (take-table lines refs)
    (weld -.tr (rb +.tr refs))
  ::  list
  ?:  ?=(^ (list-mark ln))
    =/  lr=[tape (list tape)]  (take-list lines refs)
    (weld -.lr (rb +.lr refs))
  ::  paragraph
  =/  pr=[tape (list tape)]  (take-para lines refs)
  (weld -.pr (rb +.pr refs))
::  +atx: the level of the ATX heading the line `ln` is, 0 for none.
::  +rb and +block-start both ask here, so they cannot disagree about
::  which lines are headings. One to six hashes, then a space or a tab:
::  the rule of the browser preview and its outline, so "#tag" and "#12"
::  at the start of a line stay text on both sides.
++  atx
  |=  ln=tape
  ^-  @ud
  =/  s=tape  (ltrm ln)
  =/  n=@ud  (lead-hash s)
  ?.  &((gth n 0) (lte n 6))  0
  =/  aft=tape  (sl n s)
  ?:  &(?=(^ aft) |(=(' ' i.aft) =(`@tD`9 i.aft)))  n
  0
++  lead-hash  |=(t=tape =|(n=@ud |-(^-(@ud ?~(t n ?:(=('#' i.t) $(t t.t, n +(n)) n))))))
++  hash-strip  |=(t=tape (rtrm (flop (ltrm-hash (flop (rtrm t))))))
++  ltrm-hash  |=(t=tape ^-(tape ?~(t t ?:(|(=('#' i.t) =(' ' i.t)) $(t t.t) t))))
::  +render-md: markdown body -> HTML fragment.
::  +cap-quote-depth: bound a line's leading '>' run at 32. +take-quote strips
::  ONE '>' per full re-render pass, so an adversarial 20KB line of '>' was
::  ~400M steps (quadratic in depth) on the unauthenticated render. Capping
::  the depth bounds it at 32 passes and is byte-identical below the cap.
::  Spaced markers nest too ("> > >" is three levels), so spaces and tabs
::  between them are skipped. Counting only an unbroken run let spaced
::  nesting through uncapped (security audit run-1). +mark-code caps every
::  line but those inside a fenced block: +take-fence reads those raw, so
::  they cost no pass, and their bytes are the block's.
++  cap-quote-depth
  |=  l=tape
  ^-  tape
  =/  n=@ud  0
  =/  s=tape  l
  |-  ^-  tape
  =/  w=tape  s
  =.  w  |-(^-(tape ?~(w w ?:(|(=(' ' i.w) =(`@tD`9 i.w)) $(w t.w) w))))
  ?:  &(?=(^ w) =('>' i.w))  $(s t.w, n +(n))
  ?:  (lte n 32)  l
  (weld `tape`(reap 32 '>') `tape`s)
::  ── wikilinks ──────────────────────────────────────────────────────────────
::  +wikilinkify: rewrite [[name]] or [[name|label]] into a standard markdown
::  link [label](<base>name) BEFORE +render-md runs, so wikilinks work on
::  every md surface. Only path-ish names rewrite (a-z 0-9 - / . _ ~);
::  anything else passes through untouched. A label may follow a '|' and
::  stops at the first ']', the same charset the editor preview uses
::  (ui-app/src/59-md.js), so a labeled link parses the same shape on both
::  sides. `base` is the surface's link root: the editor for owner views,
::  /c/ for clearweb.
::
++  wiki-name-len
  |=  t=tape
  ^-  @ud
  =|  n=@ud
  |-  ^-  @ud
  ?~  t  n
  ?.  ?|  &((gte i.t 'a') (lte i.t 'z'))
          &((gte i.t '0') (lte i.t '9'))
          =(i.t '-')  =(i.t '/')  =(i.t '.')  =(i.t '_')  =(i.t '~')
      ==
    n
  $(t t.t, n +(n))
::  +wiki-label-len: length of a label run, everything up to the closing ']'.
::  A bare ']' can't appear in the label (it would collide with the closer),
::  so this stops there rather than trying to balance brackets.
::
++  wiki-label-len
  |=  t=tape
  ^-  @ud
  =|  n=@ud
  |-  ^-  @ud
  ?~  t  n
  ?:  =(']' i.t)  n
  $(t t.t, n +(n))
::  +wiki-last-seg: the part of a page name after the final '/', so a bare
::  [[a/b/c]] shows "c" (the filename people expect) not the whole path.
::  Trailing slashes are stripped; a name that is only slashes falls back
::  to itself. The href/target is unchanged, so backlinks and navigation
::  are unaffected: only the shown label changes.
++  wiki-last-seg
  |=  nam=tape
  ^-  tape
  =|  cur=tape   :: the segment being scanned, held reversed
  =|  last=tape  :: the last non-empty completed segment, reversed
  |-  ^-  tape
  ?~  nam
    =/  out=tape  (flop ?~(cur last cur))
    ?~(out nam out)
  ?:  =('/' i.nam)
    $(nam t.nam, last ?~(cur last cur), cur ~)
  $(nam t.nam, cur [i.nam cur])
::  +slug-seg: mirror of client slugSeg (10-shell.js, rune-ui/src/api.rs).
::  ASCII uppercase becomes lowercase. Runs of characters outside
::  [a-z0-9._~-] collapse to a single '-'. Leading and trailing '-' and '.'
::  are stripped.
++  slug-seg
  |=  t=tape
  ^-  tape
  =/  out=tape
    =|  acc=tape
    =|  oth=?
    |-  ^-  tape
    ?~  t  (flop acc)
    =/  c=@tD
      ?:  &((gte i.t 'A') (lte i.t 'Z'))  (add i.t 32)
      i.t
    ?:  ?|  &((gte c 'a') (lte c 'z'))
            &((gte c '0') (lte c '9'))
            =(c '.')  =(c '_')  =(c '~')  =(c '-')
        ==
      $(t t.t, acc [c acc], oth |)
    ?:  oth  $(t t.t)
    $(t t.t, acc ['-' acc], oth &)
  =/  a=tape
    |-  ^-  tape
    ?~  out  ~
    ?.  |(=('-' i.out) =('.' i.out))  out
    $(out t.out)
  %-  flop
  =/  b=tape  (flop a)
  |-  ^-  tape
  ?~  b  ~
  ?.  |(=('-' i.b) =('.' i.b))  b
  $(b t.b)
::  +wiki-split-slash: split `t` on '/' into segments (preserving empty ones).
++  wiki-split-slash
  |=  t=tape
  ^-  (list tape)
  =|  cur=tape
  =|  acc=(list tape)
  |-  ^-  (list tape)
  ?~  t  (flop [(flop cur) acc])
  ?:  =('/' i.t)
    $(t t.t, acc [(flop cur) acc], cur ~)
  $(t t.t, cur [i.t cur])
::  +slug-wiki: resolve a wikilink target tape to its canonical page path,
::  matching client wikiTarget (10-shell.js, rune-ui/src/api.rs). Pure
::  legal-charset paths keep trailing slashes and strip leading slashes.
::  Display names (spaces, capitals, punctuation) are slugged per segment.
++  slug-wiki
  |=  raw=tape
  ^-  (unit tape)
  =/  t=tape  (trim-wiki-sp raw)
  ?~  t  ~
  ?:  =((lent t) (wiki-name-len t))
    =/  h=tape  (strip-lead-slashes t)
    ?~(h ~ `h)
  ?:  =('/' i.t)  ~
  ?:  =('/' (rr t))  ~
  ?:  ?=(^ (find "://" t))  ~
  =/  segs=(list tape)  (wiki-split-slash t)
  =|  out=(list tape)
  |-  ^-  (unit tape)
  ?~  segs
    ?~  out  ~
    `(zing (join "/" (flop out)))
  =/  tr=tape  (trim-wiki-sp i.segs)
  ?~  tr  ~
  =/  sl=tape  (slug-seg tr)
  ?:  |(=(~ sl) =("." sl) =(".." sl))  ~
  $(segs t.segs, out [sl out])
::  +wiki-cand-len: bounded length of a wikilink target before ']', '[',
::  '|', LF or CR. Capped at 256 bytes (matching +dname-cap) so scanning
::  stays linear on unclosed "[[" runs.
++  wiki-cand-len
  |=  t=tape
  ^-  @ud
  =|  n=@ud
  |-  ^-  @ud
  ?:  =(256 n)  n
  ?~  t  n
  ?:  ?|  =(']' i.t)  =('[' i.t)  =('|' i.t)
          =('\0a' i.t)  =('\0d' i.t)
      ==
    n
  $(t t.t, n +(n))
::  +wiki-target-len: length of the target run after "[[": uses full
::  +wiki-name-len when it reaches ']' or '|', otherwise bounded
::  +wiki-cand-len for display names and padded targets.
++  wiki-target-len
  |=  t=tape
  ^-  @ud
  =/  nl=@ud  (wiki-name-len t)
  =/  af=tape  (slag nl t)
  ?:  &((gth nl 0) ?=(^ af) |(=(']' i.af) =('|' i.af)))
    nl
  (wiki-cand-len t)
::  +take-line-raw: split `t` into the first line (including trailing LF if
::  present) and the remainder.
++  take-line-raw
  |=  t=tape
  ^-  [line=tape rest=tape]
  =|  acc=tape
  |-  ^-  [line=tape rest=tape]
  ?~  t  [(flop acc) ~]
  ?:  =('\0a' i.t)  [(flop [i.t acc]) t.t]
  $(t t.t, acc [i.t acc])
::  +fence-open: if `t` starts a fenced code block line (0..3 spaces, then
::  3+ backticks with no backtick in info string, or 3+ tildes), return
::  `[ch len]`.
++  fence-open
  |=  t=tape
  ^-  (unit [ch=@tD len=@ud])
  =/  sp=@ud  0
  |-  ^-  (unit [ch=@tD len=@ud])
  ?~  t  ~
  ?:  &(=(' ' i.t) (lth sp 3))  $(t t.t, sp +(sp))
  ?.  |(=('`' i.t) =('~' i.t))  ~
  =/  ch=@tD  i.t
  =/  fn=@ud  0
  =/  s=tape  t
  |-  ^-  (unit [ch=@tD len=@ud])
  ?:  ?~(s | =(ch i.s))  $(s ?~(s ~ t.s), fn +(fn))
  ?:  (lth fn 3)  ~
  ?.  =('`' ch)  `[ch fn]
  ::  CommonMark: a backtick fence info string cannot contain another '`',
  ::  so ```code``` on one line is an inline code span, not a fence.
  |-  ^-  (unit [ch=@tD len=@ud])
  ?~  s  `[ch fn]
  ?:  =('\0a' i.s)  `[ch fn]
  ?:  =('`' i.s)  ~
  $(s t.s)
::  +is-fence-close: does `line` close a fenced block of `ch` with length >= `min`?
++  is-fence-close
  |=  [line=tape ch=@tD min=@ud]
  ^-  ?
  =/  sp=@ud  0
  |-  ^-  ?
  ?~  line  |
  ?:  &(=(' ' i.line) (lth sp 3))  $(line t.line, sp +(sp))
  =/  fn=@ud  0
  =/  s=tape  line
  |-  ^-  ?
  ?:  ?~(s | =(ch i.s))  $(s ?~(s ~ t.s), fn +(fn))
  ?:  (lth fn min)  |
  |-  ^-  ?
  ?~  s  &
  ?.  |(=(' ' i.s) =('\09' i.s) =('\0d' i.s) =('\0a' i.s))  |
  $(s t.s)
::  +skip-fenced: consume an entire fenced code block starting at `t`.
++  skip-fenced
  |=  [t=tape ch=@tD min=@ud]
  ^-  [chunk=tape rest=tape]
  =/  [l0=tape r=tape]  (take-line-raw t)
  =/  chunks=(list tape)  ~[l0]
  |-  ^-  [chunk=tape rest=tape]
  ?~  r  [(zing (flop chunks)) ~]
  =/  [ln=tape nxt=tape]  (take-line-raw r)
  ?:  (is-fence-close ln ch min)
    [(zing (flop [ln chunks])) nxt]
  $(r nxt, chunks [ln chunks])
::  +skip-code-span: consume a CommonMark inline code span starting with
::  one or more backticks at `t`. If unclosed, consumes only the opening
::  backtick run so the rest of the document is still processed.
++  skip-code-span
  |=  t=tape
  ^-  [chunk=tape rest=tape]
  =/  [bn=@ud s=tape]
    =/  n=@ud  0
    =/  q=tape  t
    |-  ^-  [@ud tape]
    ?~  q  [n ~]
    ?.  =('`' i.q)  [n q]
    $(q t.q, n +(n))
  =/  opn=tape  (sc bn t)
  =|  mid=tape
  =/  cur=tape  s
  |-  ^-  [chunk=tape rest=tape]
  ?~  cur  [opn s]
  ?.  =('`' i.cur)  $(cur t.cur, mid [i.cur mid])
  =/  [rn=@ud r=tape]
    =/  n=@ud  0
    =/  q=tape  cur
    |-  ^-  [@ud tape]
    ?~  q  [n ~]
    ?.  =('`' i.q)  [n q]
    $(q t.q, n +(n))
  =/  run=tape  (sc rn cur)
  ?:  =(rn bn)
    [:(weld opn (flop mid) run) r]
  $(cur r, mid (weld run mid))
::  +url-run-len: length of a URL/query/fragment run until a markdown/prose
::  delimiter (whitespace, ')', '>', '"', '\'', ']').
++  url-run-len
  |=  t=tape
  ^-  @ud
  =/  n=@ud  0
  |-  ^-  @ud
  ?~  t  n
  ?:  ?|  (lte i.t ' ')
          =(')' i.t)  =('>' i.t)  =('"' i.t)  =('\'' i.t)  =(']' i.t)
      ==
    n
  $(t t.t, n +(n))
::  +decode-url-slashes: replace %2F / %2f with '/', reporting separator
::  style (0 = '/', 1 = "%2F", 2 = "%2f").
++  decode-url-slashes
  |=  t=tape
  ^-  [dec=tape style=@ud]
  =|  acc=tape
  =/  sty=@ud  0
  |-  ^-  [dec=tape style=@ud]
  ?~  t  [(flop acc) sty]
  ?:  =("%2F" (scag 3 `tape`t))
    $(t (slag 3 `tape`t), acc ['/' acc], sty ?:(=(0 sty) 1 sty))
  ?:  =("%2f" (scag 3 `tape`t))
    $(t (slag 3 `tape`t), acc ['/' acc], sty ?:(=(0 sty) 2 sty))
  $(t t.t, acc [i.t acc])
::  +encode-url-slashes: re-encode '/' using `style` (0 = '/', 1 = "%2F", 2 = "%2f").
++  encode-url-slashes
  |=  [t=tape style=@ud]
  ^-  tape
  ?:  =(0 style)  t
  =/  sep=tape  ?:(=(1 style) "%2F" "%2f")
  =|  chunks=(list tape)
  |-  ^-  tape
  ?~  t  (zing (flop chunks))
  ?:  =('/' i.t)  $(t t.t, chunks [sep chunks])
  $(t t.t, chunks [~[i.t] chunks])
::  +rewrite-name-val: rewrite a `/apps/lattice/app?name=<val>` value if it
::  equals `from` or sits under `from/`, preserving leading slash and %2F style.
++  rewrite-name-val
  |=  [val=tape from=tape to=tape]
  ^-  tape
  =/  [dec=tape sty=@ud]  (decode-url-slashes val)
  =/  had-lead=?  ?~(dec | =('/' i.dec))
  =/  norm=tape  (strip-lead-slashes dec)
  =/  fl=@ud  (lent from)
  =/  fsl=tape  (weld from "/")
  =/  fsl-len=@ud  +(fl)
  =/  rew=(unit tape)
    ?:  =(from norm)  `to
    ?:  =(fsl (scag fsl-len norm))  `(weld to (slag fl norm))
    ~
  ?~  rew  val
  =/  out=tape  ?:(had-lead ['/' u.rew] u.rew)
  (encode-url-slashes out sty)
::  +qry-has-know: true if `qry` contains a `view=know` query segment.
++  qry-has-know
  |=  qry=tape
  ^-  ?
  =/  cur=tape  qry
  |-  ^-  ?
  =/  ai=(unit @ud)  (find "&" cur)
  =/  seg=tape  ?~(ai cur (sc u.ai cur))
  ?:  =("view=know" seg)  &
  ?~  ai  |
  $(cur (sl +(u.ai) cur))
::  +rewrite-app-url: rewrite the `name=` query param inside the query+fragment
::  portion following `/apps/lattice/app?`, leaving `view=know` URLs untouched.
++  rewrite-app-url
  |=  [url=tape from=tape to=tape]
  ^-  tape
  =/  hi=(unit @ud)  (find "#" url)
  =/  qry=tape   ?~(hi url (sc u.hi url))
  ?:  (qry-has-know qry)  url
  =/  frag=tape  ?~(hi ~ (sl u.hi url))
  =|  parts=(list tape)
  =/  cur=tape  qry
  |-  ^-  tape
  =/  ai=(unit @ud)  (find "&" cur)
  =/  seg=tape  ?~(ai cur (sc u.ai cur))
  =/  nseg=tape
    ?.  =("name=" (sc 5 seg))  seg
    (weld "name=" (rewrite-name-val (sl 5 seg) from to))
  ?~  ai
    =/  out=tape  (zing (flop `(list tape)`[nseg parts]))
    (weld out frag)
  =/  nxt=(list tape)  ["&" nseg parts]
  $(cur (sl +(u.ai) cur), parts nxt)
::  +extract-app-url-target: extract normalized page target from the
::  query+fragment portion after `/apps/lattice/app?` (skipping `view=know`).
++  extract-app-url-target
  |=  url=tape
  ^-  (unit @t)
  =/  hi=(unit @ud)  (find "#" url)
  =/  qry=tape  ?~(hi url (sc u.hi url))
  ?:  (qry-has-know qry)  ~
  =/  cur=tape  qry
  |-  ^-  (unit @t)
  =/  ai=(unit @ud)  (find "&" cur)
  =/  seg=tape  ?~(ai cur (sc u.ai cur))
  ?:  =("name=" (sc 5 seg))
    =/  [dec=tape *]  (decode-url-slashes (sl 5 seg))
    =/  norm=tape  (strip-wiki-slashes dec)
    ?~(norm ~ `(crip norm))
  ?~  ai  ~
  $(cur (sl +(u.ai) cur))
::  +rewrite-links-guarded: single-pass O(N) link rewriter skipping fenced
::  code blocks (``` and ~~~), inline code spans (`...`, ``...``), and any
::  wikilink whose normalized target is in `skip` (e.g. existing memory keys).
::  When `do-md` is true, also rewrites `/apps/lattice/app?name=...` URLs.
++  rewrite-links-guarded
  |=  [hay=tape from=tape to=tape skip=(set @t) do-md=?]
  ^-  tape
  ?~  from  hay
  =/  fl=@ud  (lent from)
  =/  fsl=tape  (weld from "/")
  =/  fsl-len=@ud  +(fl)
  =/  app-pre=tape  "/apps/lattice/app?"
  =/  app-len=@ud  (lent app-pre)
  =|  chunks=(list tape)
  =/  sol=?  &
  =/  t=tape  hay
  |-  ^-  tape
  ?~  t  (zing (flop chunks))
  ::  fenced code block at start of line
  =/  fo=(unit [ch=@tD len=@ud])  ?.(sol ~ (fence-open t))
  ?^  fo
    =/  [chk=tape rst=tape]  (skip-fenced t ch.u.fo len.u.fo)
    $(t rst, chunks [chk chunks], sol &)
  ::  inline code span (single or multi-backtick)
  ?:  =('`' i.t)
    =/  [chk=tape rst=tape]  (skip-code-span t)
    $(t rst, chunks [chk chunks], sol |)
  ::  newline resets start-of-line for next iteration
  ?:  =('\0a' i.t)
    $(t t.t, chunks ["\0a" chunks], sol &)
  ::  wikilink: [[from]], [[/from]], [[from/sub]], [[from|label]], display names
  ?:  =("[[" (sc 2 t))
    =/  aft=tape  (sl 2 t)
    =/  lead=tape  ?~(aft "" ?:(=('/' i.aft) "/" ""))
    =/  aft1=tape  ?~(aft ~ ?:(=('/' i.aft) t.aft aft))
    =/  cn=@ud  (wiki-cand-len aft1)
    =/  tail=tape  (sl cn aft1)
    =/  closed=?  &((gth cn 0) |(=("]]" (sc 2 tail)) =("|" (sc 1 tail))))
    =/  skip-hit=?
      ?.  &(closed !=(~ skip))  |
      =/  sl0=(unit tape)  (slug-wiki (sc cn aft1))
      ?~  sl0  |
      (~(has in skip) (crip (strip-wiki-slashes u.sl0)))
    ?:  skip-hit
      $(t aft, chunks ["[[" chunks], sol |)
    ?:  =(from (sc fl aft1))
      =/  rest=tape  (sl fl aft1)
      =/  nx=tape  (sc 1 rest)
      ?:  |(=(~ nx) =("]" nx) =("/" nx) =("|" nx))
        =/  nc=(list tape)  [to lead "[[" chunks]
        $(t rest, chunks nc, sol |)
      $(t aft, chunks ["[[" chunks], sol |)
    ?:  closed
      =/  slw=(unit tape)  (slug-wiki (sc cn aft1))
      ?^  slw
        =/  norm=tape  (strip-wiki-slashes u.slw)
        ?:  =(from norm)
          =/  nc=(list tape)  [to lead "[[" chunks]
          $(t tail, chunks nc, sol |)
        ?:  =(fsl (sc fsl-len norm))
          =/  nc=(list tape)  [(sl fl norm) to lead "[[" chunks]
          $(t tail, chunks nc, sol |)
        $(t aft, chunks ["[[" chunks], sol |)
      $(t aft, chunks ["[[" chunks], sol |)
    $(t aft, chunks ["[[" chunks], sol |)
  ::  internal Markdown link: /apps/lattice/app?name=...
  ?:  &(do-md =(app-pre (sc app-len t)))
    =/  aft=tape  (sl app-len t)
    =/  ulen=@ud  (url-run-len aft)
    =/  raw-url=tape  (sc ulen aft)
    =/  new-url=tape  (rewrite-app-url raw-url from to)
    =/  nc=(list tape)  [new-url app-pre chunks]
    $(t (sl ulen aft), chunks nc, sol |)
  ::  ordinary byte: batch until the next newline, backtick, '[', or '/'
  =/  [seg=tape nxt=tape]
    =/  run=tape  ~[i.t]
    =/  cur=tape  t.t
    |-  ^-  [tape tape]
    ?~  cur  [(flop run) ~]
    ?:  ?|  =('\0a' i.cur)
            =('`' i.cur)
            =('[' i.cur)
            &(do-md =('/' i.cur))
        ==
      [(flop run) cur]
    $(cur t.cur, run [i.cur run])
  $(t nxt, chunks [seg chunks], sol |)
::  +rewrite-links-opt: unguarded wrapper over +rewrite-links-guarded.
++  rewrite-links-opt
  |=  [hay=tape from=tape to=tape do-md=?]
  ^-  tape
  (rewrite-links-guarded hay from to ~ do-md)
::  +rewrite-wikilinks: rewrite [[from]] and [[from/...]] references in code
::  text to the new name, including leading-slash and display-name wikilinks
::  whose slug matches `from` or `from/...`. Skips fenced code blocks and
::  inline code spans. Boundary-checked so [[fromX]] is never clobbered.
++  rewrite-wikilinks
  |=  [hay=tape from=tape to=tape]
  ^-  tape
  (rewrite-links-opt hay from to |)
::  +rewrite-links: rewrite both wikilinks ([[old]], [[old|label]], [[old/sub]])
::  and internal Markdown links (/apps/lattice/app?name=old), skipping fenced
::  code blocks and inline code spans.
++  rewrite-links
  |=  [hay=tape from=tape to=tape]
  ^-  tape
  (rewrite-links-opt hay from to &)
::  +internal-link-targets: normalized page targets from `/apps/lattice/app?name=...`
::  links in `t`, in order, once each, skipping fenced code blocks and inline
::  code spans.
++  internal-link-targets
  |=  t=tape
  ^-  (list @t)
  =/  app-pre=tape  "/apps/lattice/app?"
  =/  app-len=@ud  (lent app-pre)
  =|  seen=(set @t)
  =|  out=(list @t)
  =/  sol=?  &
  |-  ^-  (list @t)
  ?~  t  (flop out)
  =/  fo=(unit [ch=@tD len=@ud])  ?.(sol ~ (fence-open t))
  ?^  fo
    =/  [* rst=tape]  (skip-fenced t ch.u.fo len.u.fo)
    $(t rst, sol &)
  ?:  =('`' i.t)
    =/  [* rst=tape]  (skip-code-span t)
    $(t rst, sol |)
  ?:  =('\0a' i.t)
    $(t t.t, sol &)
  ?:  =(app-pre (sc app-len t))
    =/  aft=tape  (sl app-len t)
    =/  ulen=@ud  (url-run-len aft)
    =/  tgt=(unit @t)  (extract-app-url-target (sc ulen aft))
    =?  out   &(?=(^ tgt) !(~(has in seen) u.tgt))  [u.tgt out]
    =?  seen  ?=(^ tgt)  (~(put in seen) u.tgt)
    $(t (sl ulen aft), sol |)
  $(t t.t, sol |)
::  +all-link-targets: deduplicated union of wikilink targets and internal
::  `/apps/lattice/app?name=...` link targets in `t`, in order.
++  all-link-targets
  |=  t=tape
  ^-  (list @t)
  =/  ws=(list @t)  (wikilink-targets t)
  =/  ms=(list @t)  (internal-link-targets t)
  =/  seen=(set @t)  (silt ws)
  %+  weld  ws
  %+  skip  ms
  |=(x=@t (~(has in seen) x))
::  +trim-wiki-sp: strip leading and trailing ASCII spaces or tabs.
++  trim-wiki-sp
  |=  t=tape
  ^-  tape
  =/  a=tape
    |-  ^-  tape
    ?~  t  ~
    ?.  |(=(' ' i.t) =('\09' i.t))  t
    $(t t.t)
  %-  flop
  =/  b=tape  (flop a)
  |-  ^-  tape
  ?~  b  ~
  ?.  |(=(' ' i.b) =('\09' i.b))  b
  $(b t.b)
::  +strip-lead-slashes: strip leading '/' so [[/a/b]] has href target "a/b"
::  while preserving trailing slashes like [[a/]] for +wikilinkify.
++  strip-lead-slashes
  |=  t=tape
  ^-  tape
  ?~  t  ~
  ?.  =('/' i.t)  t
  $(t t.t)
::  +strip-wiki-slashes: strip leading and trailing '/' from a wikilink target
::  so [[/work]], [[work/]] and [[work]] all normalize to "work".
++  strip-wiki-slashes
  |=  t=tape
  ^-  tape
  =/  a=tape  (strip-lead-slashes t)
  %-  flop
  =/  b=tape  (flop a)
  |-  ^-  tape
  ?~  b  ~
  ?.  =('/' i.b)  b
  $(b t.b)
::  +wikilink-targets: normalized wikilink targets in `t`, in order, once each.
::  Skips fenced code blocks (``` and ~~~) and inline code spans (matching
::  +rewrite-links and +internal-link-targets), accepts [[name]], [[/name]],
::  [[name|label]] and spaces inside brackets, and runs in linear time.
++  wikilink-targets
  |=  t=tape
  ^-  (list @t)
  =/  len=@ud  (lent t)
  =|  rb=(unit @ud)
  =/  nob=?  |
  =|  seen=(set @t)
  =|  out=(list @t)
  =/  sol=?  &
  |-  ^-  (list @t)
  ?~  t  (flop out)
  =/  fo=(unit [ch=@tD len=@ud])  ?.(sol ~ (fence-open t))
  ?^  fo
    =/  [chk=tape rst=tape]  (skip-fenced t ch.u.fo len.u.fo)
    $(t rst, len (sub len (lent chk)), sol &)
  ?:  =('`' i.t)
    =/  [chk=tape rst=tape]  (skip-code-span t)
    $(t rst, len (sub len (lent chk)), sol |)
  ?:  =('\0a' i.t)
    $(t t.t, len (dec len), sol &)
  ?.  =("[[" (sc 2 t))  $(t t.t, len (dec len), sol |)
  =/  aft0=tape  (sl 2 t)
  =/  n=@ud  (wiki-target-len aft0)
  ?:  =(0 n)  $(t t.t, len (dec len), sol |)
  =/  tail=tape  (sl n aft0)
  =/  slw=(unit tape)  (slug-wiki (sc n aft0))
  ?~  slw  $(t t.t, len (dec len), sol |)
  =/  norm=tape  (strip-wiki-slashes u.slw)
  ?:  =("]]" (sc 2 tail))
    =/  used=@ud  :(add 2 n 2)
    =/  ntgt=(unit @t)  ?~(norm ~ `(crip norm))
    =?  out   &(?=(^ ntgt) !(~(has in seen) u.ntgt))  [u.ntgt out]
    =?  seen  ?=(^ ntgt)  (~(put in seen) u.ntgt)
    $(t (sl 2 tail), len (sub len used), sol |)
  ?.  =("|" (sc 1 tail))  $(t t.t, len (dec len), sol |)
  ?:  nob  $(t t.t, len (dec len), sol |)
  =/  laft=tape  (sl 1 tail)
  =/  pre=@ud  :(add 2 n 1)
  =/  ll=@ud  (sub len pre)
  =/  ln=@ud
    ?:  &(?=(^ rb) (lte u.rb ll))  (sub ll u.rb)
    (wiki-label-len laft)
  =.  nob  =(ln ll)
  =.  rb   ?:(nob rb `(sub ll ln))
  ?:  =(0 ln)  $(t t.t, len (dec len), sol |)
  ?.  =("]]" (sc 2 (sl ln laft)))  $(t t.t, len (dec len), sol |)
  =/  ntgt=(unit @t)  ?~(norm ~ `(crip norm))
  =?  out   &(?=(^ ntgt) !(~(has in seen) u.ntgt))  [u.ntgt out]
  =?  seen  ?=(^ ntgt)  (~(put in seen) u.ntgt)
  $(t (sl (add ln 2) laft), len (sub len :(add pre ln 2)), sol |)
::  +backlink-hit: does `body` wikilink to page `name`? Matches plain [[name]],
::  leading-slash [[/name]], labelled [[name|label]], and ignores code spans.
::
++  backlink-hit
  |=  [name=tape body=tape]
  ^-  ?
  =/  want=tape  (strip-wiki-slashes (trim-wiki-sp name))
  ?~  want  |
  =/  wc=@t  (crip want)
  (lien (wikilink-targets body) |=(t=@t =(t wc)))
::  +next-at: where the next `c` in `t` is, as the length left there
::  (`t` is `len` long). `old` is the last answer: ~ for none yet, [~ ~]
::  for no `c` left at all, which holds for every suffix. An answer still
::  at or ahead of here stands, so +find runs again only once the last
::  hit is passed, and the finds cover `t` about once.
++  next-at
  |=  [c=@tD t=tape len=@ud old=(unit (unit @ud))]
  ^-  (unit (unit @ud))
  ?~  old  (find-at c t len)
  ?~  u.old  old
  ?:  (lte u.u.old len)  old
  (find-at c t len)
++  find-at
  |=  [c=@tD t=tape len=@ud]
  ^-  (unit (unit @ud))
  =/  k=(unit @ud)  (find ~[c] t)
  ?~  k  [~ ~]
  [~ ~ (sub len u.k)]
++  wikilinkify
  |=  [t=tape base=tape]
  ^-  tape
  ::  len: what is left of the input. rb: the `len` at which the next ']'
  ::  sits, as far as a label scan has looked. nob: no ']' is left at all.
  ::  A label runs to the first ']', so a scan from anywhere before a known
  ::  ']' ends at that one, and each stretch is scanned once. Scanning
  ::  again at every [[name| opener was quadratic (security audit run-1).
  =/  len=@ud  (lent t)
  =|  rb=(unit @ud)
  =/  nob=?  |
  ::  nb, nt: the `len` at the next [ and the next `, as +next-at last
  ::  found them
  =|  nb=(unit (unit @ud))
  =|  nt=(unit (unit @ud))
  |-  ^-  tape
  ?~  t  ~
  ::  a run with no ` or [ passes through whole. Each branch below needs
  ::  one of them at the head, so the old code copied such a run one
  ::  character at a time.
  =.  nb  (next-at '[' t len nb)
  =.  nt  (next-at '`' t len nt)
  =/  pn=@ud  (sub len (max (fall (need nb) 0) (fall (need nt) 0)))
  ?.  =(0 pn)  (weld (scag pn `tape`t) $(t (slag pn `tape`t), len (sub len pn)))
  ::  code is verbatim: skip a ``` fence or a ` span whole, so a wikilink
  ::  inside a code sample stays literal text. Without this there was no way
  ::  to SHOW [[x]] in a document, including documenting this syntax.
  ?:  =("```" (scag 3 `tape`t))
    =/  aft=tape  (slag 3 `tape`t)
    =/  end=(unit @ud)  (find "```" aft)
    ?~  end  t
    =/  n=@ud  (add u.end 3)
    (weld (scag 3 `tape`t) (weld (scag n aft) $(t (slag n aft), len (sub len (add 3 n)))))
  ?:  =('`' i.t)
    =/  aft=tape  (slag 1 `tape`t)
    =/  end=(unit @ud)  (find "`" aft)
    ?~  end  [i.t $(t t.t, len (dec len))]
    =/  n=@ud  (add u.end 1)
    (weld "`" (weld (scag n aft) $(t (slag n aft), len (sub len +(n)))))
  ?.  =("[[" (scag 2 `tape`t))  [i.t $(t t.t, len (dec len))]
  ::  scan ONLY the legal-charset run, then require "]]" (or "|label]]")
  ::  immediately after, so a candidate costs the length of its name. The
  ::  previous version searched the whole remaining document for "]]" at
  ::  every "[[" and, on a miss, dropped a single character and searched
  ::  again (quadratic). A body of repeated "[[" with no closer took ~6.5s
  ::  at 40KB and, through the render route, wedged the ship for hours from
  ::  an UNAUTHENTICATED page view. This version is flat (~0.5s at 100KB)
  ::  and byte-identical on every edge case tested.
  =/  aft=tape  (slag 2 `tape`t)
  =/  n=@ud  (wiki-target-len aft)
  ?:  =(0 n)  [i.t $(t t.t, len (dec len))]
  =/  raw=tape  (scag n aft)
  =/  tr=tape  (trim-wiki-sp raw)
  =/  sl=(unit tape)  (slug-wiki tr)
  ?~  sl  [i.t $(t t.t, len (dec len))]
  =/  href=tape  u.sl
  ?:  =("]]" (scag 2 (slag n aft)))
    =/  rest=tape  (slag (add n 2) aft)
    =/  tail=tape  $(t rest, len (sub len (add n 4)))
    =/  shown=tape  (wiki-last-seg (strip-lead-slashes tr))
    :(weld "[" ?~(shown href shown) "](" base href ")" tail)
  ::  a pipe after the name starts a label: [[target|shown text]]. Tested
  ::  with scag rather than a ?= on the head, since a ?= refinement inside
  ::  the irregular & does not survive mull and this file compiles as a lib.
  ?.  =("|" (scag 1 (slag n aft)))  [i.t $(t t.t, len (dec len))]
  ?:  nob  [i.t $(t t.t, len (dec len))]
  =/  laft=tape  (slag +(n) aft)
  =/  ll=@ud  (sub len (add n 3))
  =/  ln=@ud
    ?:  &(?=(^ rb) (lte u.rb ll))  (sub ll u.rb)
    (wiki-label-len laft)
  ::  a scan that ran out found no ']' anywhere after here
  =.  nob  =(ln ll)
  =.  rb   ?:(nob rb `(sub ll ln))
  ?:  =(0 ln)  [i.t $(t t.t, len (dec len))]
  ?.  =("]]" (scag 2 (slag ln laft)))  [i.t $(t t.t, len (dec len))]
  =/  label=tape  (scag ln laft)
  =/  rest=tape  (slag (add ln 2) laft)
  =/  tail=tape  $(t rest, len (sub len :(add n ln 5)))
  :(weld "[" label "](" base href ")" tail)
::  +strip-cr: a line without the CR that ends it, so a body with CRLF
::  line ends renders as the same body with LF. Left in, the CR made
::  every blank line a line of text and no rule or table row matched.
++  strip-cr
  |=  l=tape
  ^-  tape
  ?~  l  l
  ?.  =('\0d' (rr l))  l
  (sc (dec (lent l)) l)
++  render-md
  |=  body=@t
  ^-  tape
  =/  lines0=(list tape)
    %+  turn  (to-wain:format body)
    |=(l=@t (strip-cr (trip l)))
  =/  fn=[footm (list [v=? l=tape])]  (collect-footnotes (mark-code lines0))
  =/  foot=footm  -.fn
  =/  lines1=(list [v=? l=tape])
    %+  turn  +.fn
    |=([v=? l=tape] [v ?:(v l (sub-foot-refs l foot))])
  =/  cr=[refm (list tape)]  (collect-refs lines1)
  (weld (rb +.cr -.cr) (render-footnotes foot))
--

