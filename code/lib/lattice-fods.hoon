::  /lib/lattice-fods: flat ODS (a .fods page body) on the ship.
::
::  A spreadsheet page holds LibreOffice Calc's flat XML. +fods-text is
::  its words for search, +fods-title the page title, and +fods-html
::  each sheet as a safe HTML table for the reader, the preview and the
::  published views. The XML is read by /lib/lattice-fodt's scanner
::  (+scan, +tree), so the same refusals hold: no DTD, no entity
::  declaration, at most 2 MB, at most 256 deep, and every entry point
::  runs under +mule, so a hostile document gives the note, never a
::  crash.
::
::  No formula is evaluated. A cell shows the text Calc cached in its
::  text:p children, and table:formula is never read.
::
::  The HTML is built, never copied. The tags are div, h3, table, tbody,
::  tr, td, p and br, the only attributes are colspan, rowspan and two
::  fixed strings, and every sheet name and cell text is escaped.
::
::  REPEATS. Calc writes runs: table:number-rows-repeated can be 1048576
::  and table:number-columns-repeated 16384, and a sheet is padded with
::  empty runs to those sizes. A run is never expanded past what is
::  shown. A row element is rendered once and its tape reused, a sheet
::  shows at most +max-rows rows and +max-cols columns, a document
::  +max-sheets sheets, and the whole output is at most +max-out bytes
::  of rows. Empty rows and columns after the last cell with text are
::  not shown at all. What is cut is counted in a note.
::
::  Not shown: hidden sheets, rows and columns, covered cells, comments,
::  drawings, charts, macros and settings. Search reads hidden sheets
::  too: it is the owner's.
::
/<  lf  /lib/lattice-fodt.hoon
|%
+$  node  node:lf
+$  attr  attr:lf
::  a cell: covered by a merge, or its escaped text, whether it holds a
::  number, and its spans
+$  cell  $%([%cov ~] [%td html=tape num=? cs=@ud rs=@ud])
::  `n` cells alike, and `n` rows alike. `used` is one past the row's
::  last column with text, 0 when it has none.
+$  run  [n=@ud c=cell]
+$  row  [n=@ud used=@ud hid=? cells=(list run)]
++  max-size    max-size:lf
++  max-rows    500
++  max-cols    50
++  max-sheets  20
++  max-out     ^~((mul 2 (bex 20)))
::  a repeat or span count is read up to this, more than any sheet has
++  max-rep     ^~((bex 28))
++  note-html  "<p class=\"fods-note\">page too large or not previewable</p>"
::  +html-pres: how every +fods-html output starts, the sheets or the
::  note, as +html-pres:lf is for a Writer document
++  html-pres  `(list @t)`~['<div class="fods">' '<p class="fods-note">']
++  note
  |=  t=tape
  ^-  tape
  :(weld "<p class=\"fods-note\">" t "</p>")
::
::  +rep: a count attribute, 1 when absent, zero or not a number
++  rep
  |=  [n=@t as=(list attr)]
  ^-  @ud
  =/  v  (ga:lf n as)
  ?~  v  1
  ?:  (gth (lent u.v) 12)  max-rep
  =/  r  (rush (crip u.v) dem)
  ?~  r  1
  ?:  =(0 u.r)  1
  (min u.r max-rep)
::  +hidden: a row or a column Calc hides or filters out
++  hidden
  |=  as=(list attr)
  ^-  ?
  =/  v  (ga:lf 'table:visibility' as)
  ?~  v  |
  |(=("collapse" u.v) =("filter" u.v))
::  +numeric: a cell whose value is a number, shown right-aligned
++  numeric
  |=  as=(list attr)
  ^-  ?
  =/  v  (ga:lf 'office:value-type' as)
  ?~  v  |
  ?|  =("float" u.v)  =("percentage" u.v)  =("currency" u.v)
      =("date" u.v)  =("time" u.v)
  ==
++  row-groups
  ^~  ^-  (set @t)
  (silt `(list @t)`~['table:table-header-rows' 'table:table-rows' 'table:table-row-group'])
++  col-groups
  ^~  ^-  (set @t)
  %-  silt
  ^-  (list @t)
  :~  'table:table-header-columns'  'table:table-columns'
      'table:table-column-group'
  ==
::
::  +sheets-of: the table:table elements of office:body >
::  office:spreadsheet, ~ when the document is not a spreadsheet
++  sheets-of
  |=  d=(unit node)
  ^-  (unit (list node))
  ?~  d  ~
  ?.  ?=(%e -.u.d)  ~
  =/  b  (kid:lf 'office:body' k.u.d)
  ?~  b  ~
  ?.  ?=(%e -.u.b)  ~
  =/  s  (kid:lf 'office:spreadsheet' k.u.b)
  ?~  s  ~
  ?.  ?=(%e -.u.s)  ~
  :-  ~
  %+  skim  `(list node)`k.u.s
  |=(k=node &(?=(%e -.k) =('table:table' n.k)))
::  +sheet-name: a sheet's table:name
++  sheet-name
  |=  k=node
  ^-  tape
  ?.  ?=(%e -.k)  ~
  (fall (ga:lf 'table:name' a.k) ~)
::
::  +cell-text: a cell's cached text: its own text:p children, one line
::  each. A comment (office:annotation) and a drawing have text:p of
::  their own, further down, and are not read.
++  cell-text
  |=  ks=(list node)
  ^-  tape
  =|  out=(list tape)
  |-  ^-  tape
  ?~  ks  (trim:lf (join:lf "\0a" (flop out)))
  =*  k  i.ks
  ?.  &(?=(%e -.k) =('text:p' n.k))  $(ks t.ks)
  $(ks t.ks, out [(zing (flop (itext:lf k.k ~))) out])
::  +esb: HTML escaping, with a line end as <br>
++  esb
  |=  t=tape
  ^-  tape
  =|  acc=tape
  |-  ^-  tape
  ?~  t  (flop acc)
  =*  c  i.t
  ?:  =(10 c)   $(t t.t, acc (weld ">rb<" acc))
  ?:  =('&' c)  $(t t.t, acc (weld ";pma&" acc))
  ?:  =('<' c)  $(t t.t, acc (weld ";tl&" acc))
  ?:  =('>' c)  $(t t.t, acc (weld ";tg&" acc))
  ?:  =('"' c)  $(t t.t, acc (weld ";touq&" acc))
  $(t t.t, acc [c acc])
::
::  +fods-text: the sheet names and the cells' text, one line per row
::  with tabs between its cells, for search. A run counts once.
++  fods-text
  |=  f=@t
  ^-  @t
  =/  r  (mule |.((text-of (doc-of:lf f))))
  ?:(?=(%& -.r) p.r '')
::  +fods-title: dc:title when set, else the first sheet's name
++  fods-title
  |=  f=@t
  ^-  (unit @t)
  =/  r  (mule |.((title-of (doc-of:lf f))))
  ?:(?=(%& -.r) p.r ~)
::  +fods-html: the sheets as safe HTML, or the note when refused
++  fods-html
  |=  f=@t
  ^-  tape
  ?:  (gth (met 3 f) max-size)  note-html
  =/  r  (mule |.((html-of (doc-of:lf f))))
  ?:(?=(%& -.r) p.r note-html)
::  +fods-all: the HTML, the text and the title from ONE parse, for the
::  ship's render cache, as +fodt-all:lf is
++  fods-all
  |=  f=@t
  ^-  [html=tape text=@t title=(unit @t)]
  ?:  (gth (met 3 f) max-size)  [note-html '' ~]
  =/  d  (mule |.((doc-of:lf f)))
  ?:  ?=(%| -.d)  [note-html '' ~]
  =/  h  (mule |.((html-of p.d)))
  =/  t  (mule |.((text-of p.d)))
  =/  l  (mule |.((title-of p.d)))
  :+  ?:(?=(%& -.h) p.h note-html)
    ?:(?=(%& -.t) p.t '')
  ?:(?=(%& -.l) p.l ~)
::
++  text-of
  |=  d=(unit node)
  ^-  @t
  =/  ss  (sheets-of d)
  ?~  ss  ''
  =/  ts=(list node)  u.ss
  =|  out=(list tape)
  |-  ^-  @t
  ?~  ts  (crip (join:lf "\0a" (flop out)))
  =*  k  i.ts
  ?.  ?=(%e -.k)  $(ts t.ts)
  =/  nm=tape  (sheet-name k)
  =?  out  ?=(^ nm)  [nm out]
  $(ts t.ts, out (row-lines k.k out))
::  +row-lines: a line for each row with text under `ks`, newest first
++  row-lines
  |=  [ks=(list node) out=(list tape)]
  ^-  (list tape)
  ?~  ks  out
  =*  k  i.ks
  ?.  ?=(%e -.k)  $(ks t.ks)
  ?:  (~(has in row-groups) n.k)  $(ks t.ks, out (row-lines k.k out))
  ?.  =('table:table-row' n.k)  $(ks t.ks)
  =/  l=tape  (row-line k.k)
  ?~  l  $(ks t.ks)
  $(ks t.ks, out [l out])
++  row-line
  |=  ks=(list node)
  ^-  tape
  =|  out=(list tape)
  |-  ^-  tape
  ?~  ks  (join:lf "\09" (flop out))
  =*  k  i.ks
  ?.  &(?=(%e -.k) =('table:table-cell' n.k))  $(ks t.ks)
  =/  t=tape  (cell-text k.k)
  ?~  t  $(ks t.ks)
  $(ks t.ks, out [t out])
::
++  title-of
  |=  d=(unit node)
  ^-  (unit @t)
  ?~  d  ~
  ?.  ?=(%e -.u.d)  ~
  =/  dt=tape
    =/  m  (kid:lf 'office:meta' k.u.d)
    ?~  m  ~
    ?.  ?=(%e -.u.m)  ~
    =/  t  (kid:lf 'dc:title' k.u.m)
    ?~  t  ~
    ?.  ?=(%e -.u.t)  ~
    (trim:lf (zing (flop (itext:lf k.u.t ~))))
  ?^  dt  `(crip dt)
  =/  ss  (sheets-of d)
  ?~  ss  ~
  ?~  u.ss  ~
  =/  nm=tape  (trim:lf (sheet-name i.u.ss))
  ?~(nm ~ `(crip nm))
::
::  +hid-tabs: the names of the table styles that hide their sheet
::  (table:display="false"), from office:document's children
++  hid-tabs
  |=  ks=(list node)
  ^-  (set @t)
  =|  hid=(set @t)
  |-  ^-  (set @t)
  ?~  ks  hid
  =*  k  i.ks
  ?.  ?&  ?=(%e -.k)
          |(=('office:automatic-styles' n.k) =('office:styles' n.k))
      ==
    $(ks t.ks)
  $(ks t.ks, hid (hid-styles k.k hid))
++  hid-styles
  |=  [ks=(list node) hid=(set @t)]
  ^-  (set @t)
  ?~  ks  hid
  =*  k  i.ks
  ?.  &(?=(%e -.k) =('style:style' n.k))  $(ks t.ks)
  ?.  =(`"table" (ga:lf 'style:family' a.k))  $(ks t.ks)
  =/  nm  (ga:lf 'style:name' a.k)
  ?~  nm  $(ks t.ks)
  =/  p  (kid:lf 'style:table-properties' k.k)
  ?~  p  $(ks t.ks)
  ?.  ?=(%e -.u.p)  $(ks t.ks)
  ?.  =(`"false" (ga:lf 'table:display' a.u.p))  $(ks t.ks)
  $(ks t.ks, hid (~(put in hid) (crip u.nm)))
++  tab-hidden
  |=  [k=node hid=(set @t)]
  ^-  ?
  ?.  ?=(%e -.k)  &
  =/  s  (ga:lf 'table:style-name' a.k)
  ?~  s  |
  (~(has in hid) (crip u.s))
::  +hid-cols: the hidden columns among the first +max-cols, from a
::  sheet's children
++  hid-cols
  |=  ks=(list node)
  ^-  (set @ud)
  hid:(hid-walk ks 0 ~)
++  hid-walk
  |=  [ks=(list node) col=@ud hid=(set @ud)]
  ^-  [col=@ud hid=(set @ud)]
  ?~  ks  [col hid]
  ?:  (gte col max-cols)  [col hid]
  =*  k  i.ks
  ?.  ?=(%e -.k)  $(ks t.ks)
  ?:  (~(has in col-groups) n.k)
    =/  r  (hid-walk k.k col hid)
    $(ks t.ks, col col.r, hid hid.r)
  ?.  =('table:table-column' n.k)  $(ks t.ks)
  =/  end=@ud  (min max-cols (add col (rep 'table:number-columns-repeated' a.k)))
  ?.  (hidden a.k)  $(ks t.ks, col end)
  $(ks t.ks, col end, hid (~(gas in hid) (gulf col (dec end))))
::
::  +rows-of: the rows under `ks` in document order, newest first,
::  through the row groups. Each is read once, whatever it repeats.
++  rows-of
  |=  [ks=(list node) out=(list row)]
  ^-  (list row)
  ?~  ks  out
  =*  k  i.ks
  ?.  ?=(%e -.k)  $(ks t.ks)
  ?:  =('table:table-row' n.k)  $(ks t.ks, out [(row-of a.k k.k) out])
  ?:  (~(has in row-groups) n.k)  $(ks t.ks, out (rows-of k.k out))
  $(ks t.ks)
::  +row-of: a row's runs of cells. Only the runs that start inside the
::  first +max-cols columns are kept; `used` counts them all.
++  row-of
  |=  [as=(list attr) ks=(list node)]
  ^-  row
  =|  [col=@ud used=@ud cells=(list run)]
  |-  ^-  row
  ?~  ks
    [(rep 'table:number-rows-repeated' as) used (hidden as) (flop cells)]
  =*  k  i.ks
  ?.  ?=(%e -.k)  $(ks t.ks)
  =/  cov=?  =('table:covered-table-cell' n.k)
  ?.  |(cov =('table:table-cell' n.k))  $(ks t.ks)
  =/  n=@ud  (rep 'table:number-columns-repeated' a.k)
  =/  end=@ud  (add col n)
  =/  keep=?  (lth col max-cols)
  ?:  cov
    $(ks t.ks, col end, cells ?.(keep cells [[n %cov ~] cells]))
  =/  t=tape  (cell-text k.k)
  =/  c=cell
    :*  %td  (esb t)  (numeric a.k)
        (rep 'table:number-columns-spanned' a.k)
        (rep 'table:number-rows-spanned' a.k)
    ==
  %=  $
    ks     t.ks
    col    end
    used   ?~(t used end)
    cells  ?.(keep cells [[n c] cells])
  ==
::  +extent: one past the last row with text, and one past the last
::  column with text. Sums of runs, nothing expanded.
++  extent
  |=  rs=(list row)
  ^-  [nr=@ud uc=@ud]
  =|  [pos=@ud nr=@ud uc=@ud]
  |-  ^-  [nr=@ud uc=@ud]
  ?~  rs  [nr uc]
  =/  end=@ud  (add pos n.i.rs)
  ?:  =(0 used.i.rs)  $(rs t.rs, pos end)
  $(rs t.rs, pos end, nr end, uc (max uc used.i.rs))
::
::  +td: a cell with `room` columns left in its row. A span is clamped
::  to what is shown.
++  td
  |=  [c=cell room=@ud]
  ^-  tape
  ?:  ?=(%cov -.c)  ~
  ;:  weld
    "<td"
    `tape`?.((gth cs.c 1) ~ :(weld " colspan=\"" (a-co:co (min cs.c room)) "\""))
    `tape`?.((gth rs.c 1) ~ :(weld " rowspan=\"" (a-co:co (min rs.c max-rows)) "\""))
    `tape`?.(num.c ~ " style=\"text-align:right\"")
    ">"
    html.c
    "</td>"
  ==
::  +row-html: a row as `w` columns: its cells, then empty ones. A
::  covered cell and a hidden column give nothing.
++  row-html
  |=  [cs=(list run) w=@ud hc=(set @ud)]
  ^-  tape
  =|  col=@ud
  =/  out=(list tape)  ~["<tr>"]
  |-  ^-  tape
  ?:  (gte col w)  (zing (flop ["</tr>" out]))
  ?~  cs
    $(col +(col), out ?:((~(has in hc) col) out ["<td></td>" out]))
  ?:  =(0 n.i.cs)  $(cs t.cs)
  =.  out
    ?:  (~(has in hc) col)  out
    [(td c.i.cs (sub w col)) out]
  $(col +(col), cs [i.cs(n (dec n.i.cs)) t.cs])
::
::  +html-of: +fods-html of a parsed document
++  html-of
  |=  d=(unit node)
  ^-  tape
  =/  ss  (sheets-of d)
  ?~  ss  note-html
  ?~  d  note-html
  ?.  ?=(%e -.u.d)  note-html
  =/  hid=(set @t)  (hid-tabs k.u.d)
  =/  all=(list node)  (skip `(list node)`u.ss |=(k=node (tab-hidden k hid)))
  =/  ts=(list node)  (scag max-sheets all)
  =/  more=@ud  (sub (lent all) (lent ts))
  =/  out=(list tape)  ~["<div class=\"fods\">"]
  =/  left=@ud  max-out
  |-  ^-  tape
  ?~  ts
    =?  out  (gth more 0)
      [(note (weld (a-co:co more) " more sheets not shown")) out]
    (zing (flop ["</div>" out]))
  =/  r  (sheet-html i.ts left out)
  $(ts t.ts, left left.r, out out.r)
::  +sheet-html: a sheet's name and its table onto `out` (newest
::  first), within `left` bytes of rows, and what is left of them
++  sheet-html
  |=  [k=node left=@ud out=(list tape)]
  ^-  [left=@ud out=(list tape)]
  ?.  ?=(%e -.k)  [left out]
  =.  out  [:(weld "<h3>" (esc:lf (sheet-name k)) "</h3>") out]
  =/  rs=(list row)  (skip (flop (rows-of k.k ~)) |=(r=row hid.r))
  =/  ex=[nr=@ud uc=@ud]  (extent rs)
  ?:  |(=(0 nr.ex) =(0 uc.ex))  [left [(note "empty sheet") out]]
  =/  w=@ud  (min uc.ex max-cols)
  =/  lim=@ud  (min nr.ex max-rows)
  =/  hc=(set @ud)  (hid-cols k.k)
  =.  out  ["<table><tbody>" out]
  =|  pos=@ud
  =/  full=?  |
  |-  ^-  [left=@ud out=(list tape)]
  =/  end=?  ?~(rs & |(full (gte pos lim)))
  ?:  end
    =.  out  ["</tbody></table>" out]
    =/  ns=(list tape)
      ;:  weld
        `(list tape)`?.(full ~ ~["output limit reached"])
        ^-  (list tape)
        ?.  (gth nr.ex pos)  ~
        ~[(weld (a-co:co (sub nr.ex pos)) " more rows not shown")]
        ^-  (list tape)
        ?.  (gth uc.ex w)  ~
        ~[(weld (a-co:co (sub uc.ex w)) " more columns not shown")]
      ==
    ?~  ns  [left out]
    [left [(note (join:lf ", " ns)) out]]
  ?~  rs  [left out]
  =/  t=tape  (row-html cells.i.rs w hc)
  =/  len=@ud  (lent t)
  =/  cnt=@ud  (min n.i.rs (sub lim pos))
  =/  can=@ud  (div left len)
  =?  full  (lth can cnt)  &
  =.  cnt  (min cnt can)
  %=  $
    rs    t.rs
    pos   (add pos cnt)
    left  (sub left (mul cnt len))
    out   (weld (reap cnt t) out)
  ==
::
::  ── structured board table read / template / minimal-cell patch ──────
::
+$  board-row
  $:  row=@ud
      id=@t
      ready=@t
      status=@t
      project=@t
      title=@t
      spec=@t
      priority=@t
      notes=@t
  ==
+$  row-patch  [row=@ud cells=(map @t @t)]
+$  span       [s=@ud e=@ud]
+$  span-tok
  $%  [%open s=@ud e=@ud n=@t a=(list attr) empty=?]
      [%close s=@ud e=@ud n=@t]
  ==
+$  row-elem
  $:  s=@ud
      oe=@ud
      cs=@ud
      e=@ud
      a=(list attr)
      empty=?
      inner=(list span-tok)
  ==
+$  cell-elem
  $:  s=@ud
      oe=@ud
      cs=@ud
      e=@ud
      a=(list attr)
      empty=?
      cov=?
      keep=(list span)
  ==
++  max-board-rows  2.000
++  max-board-cols  256
++  canonical-headers
  ^-  (list @t)
  ~['ID' 'Ready' 'Status' 'Project' 'Title' 'Spec' 'Priority' 'Notes']
++  reins-owned-cols
  ^~  ^-  (set @t)
  (silt `(list @t)`~['id' 'status' 'notes'])
++  cell-val-attrs
  ^~  ^-  (set @t)
  %-  silt
  ^-  (list @t)
  :~  'table:number-columns-repeated'
      'office:value-type'
      'office:value'
      'office:date-value'
      'office:time-value'
      'office:boolean-value'
      'office:string-value'
      'office:currency'
      'calcext:value-type'
      'table:formula'
  ==
::  +is-c0-bad: XML 1.0 forbids C0 control bytes (< 0x20) other than TAB/LF/CR
++  is-c0-bad
  |=  c=@
  ^-  ?
  ?&((lth c 32) !=(9 c) !=(10 c) !=(13 c))
::  +xml-esc: escape XML text / attribute values, stripping illegal C0 bytes
++  xml-esc
  |=  [t=tape is-attr=?]
  ^-  tape
  =|  acc=tape
  |-  ^-  tape
  ?~  t  (flop acc)
  =*  c  i.t
  ?:  (is-c0-bad c)  $(t t.t)
  ?:  =('&' c)  $(t t.t, acc (weld ";pma&" acc))
  ?:  =('<' c)  $(t t.t, acc (weld ";tl&" acc))
  ?:  =('>' c)  $(t t.t, acc (weld ";tg&" acc))
  ?:  =('"' c)  $(t t.t, acc (weld ";touq&" acc))
  ?:  =('\'' c)  $(t t.t, acc (weld ";sopa&" acc))
  ?:  &(is-attr =(10 c))  $(t t.t, acc (weld ";01#&" acc))
  ?:  &(is-attr =(13 c))  $(t t.t, acc (weld ";31#&" acc))
  ?:  &(is-attr =(9 c))   $(t t.t, acc (weld ";9#&" acc))
  $(t t.t, acc [c acc])
::  +attrs-xml: serialize XML attributes with leading space on each
++  attrs-xml
  |=  as=(list attr)
  ^-  tape
  %-  zing
  %+  turn  as
  |=  a=attr
  ^-  tape
  :(weld " " (trip n.a) "=\"" (xml-esc v.a &) "\"")
::  +odf-line: serialize one line inside <text:p>...</text:p>, preserving
::  tabs and leading/trailing/multiple spaces with ODF <text:s/> elements
++  odf-line
  |=  t=tape
  ^-  tape
  =|  acc=(list tape)
  =/  at-start=?  &
  |-  ^-  tape
  ?~  t  (zing (flop acc))
  =*  c  i.t
  ?:  (is-c0-bad c)  $(t t.t)
  ?:  =(13 c)  $(t t.t)
  ?:  =(9 c)   $(t t.t, at-start |, acc ["<text:tab/>" acc])
  ?:  =(' ' c)
    =/  u=tape  t
    =/  [k=@ud rest=tape]
      =|  n=@ud
      |-  ^-  [@ud tape]
      ?~  u  [n ~]
      ?.  =(' ' i.u)  [n u]
      $(u t.u, n +(n))
    =/  at-end=?  =(~ rest)
    ?:  &(=(1 k) !at-start !at-end)
      $(t rest, at-start |, acc [" " acc])
    =/  sp-tag
      |=  n=@ud
      ^-  tape
      ?:  =(1 n)  "<text:s/>"
      :(weld "<text:s text:c=\"" (a-co:co n) "\"/>")
    ?:  |(at-start at-end)
      $(t rest, at-start |, acc [(sp-tag k) acc])
    ::  internal run of k >= 2 spaces: one literal space + (k - 1) text:s
    $(t rest, at-start |, acc [(sp-tag (dec k)) " " acc])
  ?:  =('&' c)  $(t t.t, at-start |, acc ["&amp;" acc])
  ?:  =('<' c)  $(t t.t, at-start |, acc ["&lt;" acc])
  ?:  =('>' c)  $(t t.t, at-start |, acc ["&gt;" acc])
  ?:  =('"' c)  $(t t.t, at-start |, acc ["&quot;" acc])
  ?:  =('\'' c)  $(t t.t, at-start |, acc ["&apos;" acc])
  $(t t.t, at-start |, acc [~[c] acc])
::  +split-lines: split tape on LF (10), keeping empty lines
++  split-lines
  |=  t=tape
  ^-  (list tape)
  =|  cur=tape
  =|  out=(list tape)
  |-  ^-  (list tape)
  ?~  t  (flop [(flop cur) out])
  ?:  =(10 i.t)  $(t t.t, cur ~, out [(flop cur) out])
  $(t t.t, cur [i.t cur])
::  +odf-text-ps: serialize a cord into <text:p> elements
++  odf-text-ps
  |=  v=@t
  ^-  tape
  %-  zing
  %+  turn  (split-lines (trip v))
  |=  l=tape
  ^-  tape
  ?:  =(~ l)  "<text:p/>"
  :(weld "<text:p>" (odf-line l) "</text:p>")
::
::  +fods-board-template: canonical minimal Flat ODS spreadsheet with
::  worksheet `Board`, bold header row, and clean column widths.
++  fods-board-template
  |=  [title=@t headers=(list @t)]
  ^-  @t
  =/  hs=(list @t)  ?:(=(~ headers) canonical-headers headers)
  =/  col-style
    |=  h=@t
    ^-  tape
    =/  k=tape  (cass (trim:lf (trip h)))
    ?:  =("id" k)        "co1"
    ?:  =("ready" k)     "co2"
    ?:  =("status" k)    "co3"
    ?:  =("project" k)   "co4"
    ?:  =("title" k)     "co5"
    ?:  =("spec" k)      "co6"
    ?:  =("priority" k)  "co7"
    ?:  =("notes" k)     "co8"
    "co9"
  =/  cols-xml=tape
    %-  zing
    %+  turn  hs
    |=  h=@t
    ^-  tape
    :(weld "    <table:table-column table:style-name=\"" (col-style h) "\" table:default-cell-style-name=\"Default\"/>\0a")
  =/  hdr-cells-xml=tape
    %-  zing
    %+  turn  hs
    |=  h=@t
    ^-  tape
    :(weld "     <table:table-cell table:style-name=\"ce1\" office:value-type=\"string\" calcext:value-type=\"string\"><text:p>" (odf-line (trip h)) "</text:p></table:table-cell>\0a")
  =/  meta-xml=tape
    =/  tt=tape  (trim:lf (skip (trip title) is-c0-bad))
    ?~  tt  " <office:meta><meta:generator>Lattice/Reins</meta:generator></office:meta>\0a"
    :(weld " <office:meta><dc:title>" (xml-esc tt |) "</dc:title><meta:generator>Lattice/Reins</meta:generator></office:meta>\0a")
  %-  crip
  ;:  weld
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\0a"
    "<office:document"
    " xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\""
    " xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\""
    " xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\""
    " xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\""
    " xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\""
    " xmlns:dc=\"http://purl.org/dc/elements/1.1/\""
    " xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\""
    " xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\""
    " xmlns:calcext=\"urn:org:documentfoundation:names:experimental:calc:xmlns:calcext:1.0\""
    " xmlns:of=\"urn:oasis:names:tc:opendocument:xmlns:of:1.2\""
    " office:version=\"1.3\""
    " office:mimetype=\"application/vnd.oasis.opendocument.spreadsheet\">\0a"
    meta-xml
    " <office:font-face-decls>\0a"
    "  <style:font-face style:name=\"Liberation Sans\" svg:font-family=\"&apos;Liberation Sans&apos;\" style:font-family-generic=\"swiss\" style:font-pitch=\"variable\"/>\0a"
    " </office:font-face-decls>\0a"
    " <office:styles>\0a"
    "  <style:default-style style:family=\"table-cell\">\0a"
    "   <style:table-cell-properties fo:wrap-option=\"wrap\"/>\0a"
    "   <style:text-properties style:font-name=\"Liberation Sans\" fo:font-size=\"10pt\"/>\0a"
    "  </style:default-style>\0a"
    "  <style:style style:name=\"Default\" style:family=\"table-cell\"/>\0a"
    " </office:styles>\0a"
    " <office:automatic-styles>\0a"
    "  <style:style style:name=\"co1\" style:family=\"table-column\"><style:table-column-properties fo:break-before=\"auto\" style:column-width=\"0.9in\"/></style:style>\0a"
    "  <style:style style:name=\"co2\" style:family=\"table-column\"><style:table-column-properties fo:break-before=\"auto\" style:column-width=\"0.75in\"/></style:style>\0a"
    "  <style:style style:name=\"co3\" style:family=\"table-column\"><style:table-column-properties fo:break-before=\"auto\" style:column-width=\"1.05in\"/></style:style>\0a"
    "  <style:style style:name=\"co4\" style:family=\"table-column\"><style:table-column-properties fo:break-before=\"auto\" style:column-width=\"1.3in\"/></style:style>\0a"
    "  <style:style style:name=\"co5\" style:family=\"table-column\"><style:table-column-properties fo:break-before=\"auto\" style:column-width=\"2.4in\"/></style:style>\0a"
    "  <style:style style:name=\"co6\" style:family=\"table-column\"><style:table-column-properties fo:break-before=\"auto\" style:column-width=\"4.5in\"/></style:style>\0a"
    "  <style:style style:name=\"co7\" style:family=\"table-column\"><style:table-column-properties fo:break-before=\"auto\" style:column-width=\"0.85in\"/></style:style>\0a"
    "  <style:style style:name=\"co8\" style:family=\"table-column\"><style:table-column-properties fo:break-before=\"auto\" style:column-width=\"3.0in\"/></style:style>\0a"
    "  <style:style style:name=\"co9\" style:family=\"table-column\"><style:table-column-properties fo:break-before=\"auto\" style:column-width=\"1.2in\"/></style:style>\0a"
    "  <style:style style:name=\"ro1\" style:family=\"table-row\"><style:table-row-properties style:row-height=\"0.24in\" fo:break-before=\"auto\" style:use-optimal-row-height=\"true\"/></style:style>\0a"
    "  <style:style style:name=\"ta1\" style:family=\"table\"><style:table-properties table:display=\"true\" style:writing-mode=\"lr-tb\"/></style:style>\0a"
    "  <style:style style:name=\"ce1\" style:family=\"table-cell\" style:parent-style-name=\"Default\">"
    "<style:table-cell-properties fo:background-color=\"#f1f5f9\" fo:border-bottom=\"1pt solid #94a3b8\" fo:wrap-option=\"wrap\"/>"
    "<style:text-properties fo:font-weight=\"bold\" style:font-weight-asian=\"bold\" style:font-weight-complex=\"bold\"/></style:style>\0a"
    " </office:automatic-styles>\0a"
    " <office:body>\0a"
    "  <office:spreadsheet>\0a"
    "   <table:table table:name=\"Board\" table:style-name=\"ta1\">\0a"
    cols-xml
    "    <table:table-row table:style-name=\"ro1\">\0a"
    hdr-cells-xml
    "    </table:table-row>\0a"
    "   </table:table>\0a"
    "  </office:spreadsheet>\0a"
    " </office:body>\0a"
    "</office:document>\0a"
  ==
::
::  +find-board-sheet: locate worksheet `Board` (exact match first,
::  falling back to case-insensitive trimmed `board`).
++  find-board-sheet
  |=  ss=(list node)
  ^-  (unit node)
  =/  ex=(list node)
    (skim ss |=(k=node =("Board" (sheet-name k))))
  ?^  ex  `i.ex
  =/  ci=(list node)
    (skim ss |=(k=node =("board" (cass (trim:lf (sheet-name k))))))
  ?^  ci  `i.ci
  ~
::  +raw-row-nodes: all table:table-row nodes under `ks` in document order
++  raw-row-nodes
  |=  [ks=(list node) out=(list node)]
  ^-  (list node)
  ?~  ks  out
  =*  k  i.ks
  ?.  ?=(%e -.k)  $(ks t.ks)
  ?:  =('table:table-row' n.k)  $(ks t.ks, out [k out])
  ?:  (~(has in row-groups) n.k)  $(ks t.ks, out (raw-row-nodes k.k out))
  $(ks t.ks)
::  +header-map: map lowercased trimmed Row 1 header names to 0-based col
++  header-map
  |=  ks=(list node)
  ^-  (map @t @ud)
  =|  col=@ud
  =|  m=(map @t @ud)
  |-  ^-  (map @t @ud)
  ?~  ks  m
  ?:  (gte col max-board-cols)  m
  =*  k  i.ks
  ?.  ?=(%e -.k)  $(ks t.ks)
  =/  cov=?  =('table:covered-table-cell' n.k)
  ?.  |(cov =('table:table-cell' n.k))  $(ks t.ks)
  =/  n=@ud  (rep 'table:number-columns-repeated' a.k)
  =/  end=@ud  (add col n)
  ?:  cov  $(ks t.ks, col end)
  =/  txt=tape  (cass (trim:lf (cell-text k.k)))
  =?  m  &(?=(^ txt) !(~(has by m) (crip txt)))
    (~(put by m) (crip txt) col)
  $(ks t.ks, col end)
::  +row-col-vals: extract cell texts for the requested 0-based column set
++  row-col-vals
  |=  [ks=(list node) want=(set @ud) lim=@ud]
  ^-  (map @ud @t)
  =|  col=@ud
  =|  out=(map @ud @t)
  |-  ^-  (map @ud @t)
  ?~  ks  out
  ?:  (gth col lim)  out
  =*  k  i.ks
  ?.  ?=(%e -.k)  $(ks t.ks)
  =/  cov=?  =('table:covered-table-cell' n.k)
  ?.  |(cov =('table:table-cell' n.k))  $(ks t.ks)
  =/  n=@ud  (rep 'table:number-columns-repeated' a.k)
  =/  end=@ud  (add col n)
  ?:  cov  $(ks t.ks, col end)
  =/  hit=(list @ud)
    %+  skim  ~(tap in want)
    |=(c=@ud &((gte c col) (lth c end)))
  ?~  hit  $(ks t.ks, col end)
  =/  txt=@t  (crip (cell-text k.k))
  =/  hs=(list @ud)  hit
  =.  out
    |-  ^-  (map @ud @t)
    ?~  hs  out
    $(hs t.hs, out (~(put by out) i.hs txt))
  $(ks t.ks, col end)
::  +fods-read-board: header-based table reader for worksheet `Board`.
::  Expands repeated columns and repeated rows safely, maps columns
::  case-insensitively by Row 1 header name, and skips rows where both
::  Title and Spec are blank.
++  fods-read-board
  |=  f=@t
  ^-  (each (list board-row) @t)
  ?:  (gth (met 3 f) max-size)  [%| 'fods too large']
  =/  r  (mule |.((read-board-inner f)))
  ?:  ?=(%| -.r)  [%| 'failed to parse fods']
  p.r
++  read-board-inner
  |=  f=@t
  ^-  (each (list board-row) @t)
  =/  d=(unit node)  (doc-of:lf f)
  =/  ss=(unit (list node))  (sheets-of d)
  ?~  ss  [%| 'invalid fods spreadsheet']
  =/  bd=(unit node)  (find-board-sheet u.ss)
  ?~  bd  [%| 'missing Board worksheet']
  ?.  ?=(%e -.u.bd)  [%| 'missing Board worksheet']
  =/  rns=(list node)  (flop (raw-row-nodes k.u.bd ~))
  ?~  rns  [%| 'missing required header: ID']
  ?.  ?=(%e -.i.rns)  [%| 'missing required header: ID']
  =/  hm=(map @t @ud)  (header-map k.i.rns)
  =/  req=(list [@t @t])
    :~  ['id' 'ID']
        ['ready' 'Ready']
        ['status' 'Status']
        ['title' 'Title']
        ['spec' 'Spec']
        ['notes' 'Notes']
    ==
  =/  miss=(unit @t)
    |-  ^-  (unit @t)
    ?~  req  ~
    ?.  (~(has by hm) -.i.req)  `+.i.req
    $(req t.req)
  ?^  miss  [%| (cat 3 'missing required header: ' u.miss)]
  =/  c-id=(unit @ud)   (~(get by hm) 'id')
  =/  c-rdy=(unit @ud)  (~(get by hm) 'ready')
  =/  c-sts=(unit @ud)  (~(get by hm) 'status')
  =/  c-prj=(unit @ud)  (~(get by hm) 'project')
  =/  c-ttl=(unit @ud)  (~(get by hm) 'title')
  =/  c-spc=(unit @ud)  (~(get by hm) 'spec')
  =/  c-pri=(unit @ud)  (~(get by hm) 'priority')
  =/  c-nts=(unit @ud)  (~(get by hm) 'notes')
  =/  wl=(list @ud)
    (murn `(list (unit @ud))`~[c-id c-rdy c-sts c-prj c-ttl c-spc c-pri c-nts] same)
  =/  want=(set @ud)  (silt wl)
  =/  lim=@ud  (roll wl max)
  =/  get-v
    |=  [vals=(map @ud @t) c=(unit @ud)]
    ^-  @t
    ?~  c  ''
    (~(gut by vals) u.c '')
  =/  r1-rep=@ud  (rep 'table:number-rows-repeated' a.i.rns)
  =/  rnum=@ud  +(r1-rep)
  =/  rest=(list node)  t.rns
  =|  out=(list board-row)
  =|  cnt=@ud
  |-  ^-  (each (list board-row) @t)
  ?~  rest  [%& (flop out)]
  =*  rn  i.rest
  ?.  ?=(%e -.rn)  $(rest t.rest)
  =/  rr=@ud  (rep 'table:number-rows-repeated' a.rn)
  =/  vals=(map @ud @t)  (row-col-vals k.rn want lim)
  =/  ttl=@t  (get-v vals c-ttl)
  =/  spc=@t  (get-v vals c-spc)
  ::  skip blank rows (both Title and Spec blank after trimming) in O(1)
  ?:  &(=("" (trim:lf (trip ttl))) =("" (trim:lf (trip spc))))
    $(rest t.rest, rnum (add rnum rr))
  ?:  (gth (add cnt rr) max-board-rows)
    [%| 'sheet exceeds 2000 row limit']
  =/  base=board-row
    :*  0
        (get-v vals c-id)
        (get-v vals c-rdy)
        (get-v vals c-sts)
        (get-v vals c-prj)
        ttl
        spc
        (get-v vals c-pri)
        (get-v vals c-nts)
    ==
  =|  k=@ud
  |-  ^-  (each (list board-row) @t)
  ?:  =(k rr)
    ^$(rest t.rest, rnum (add rnum rr), cnt (add cnt rr), out out)
  $(k +(k), out [base(row (add rnum k)) out])
::
::  ── span-preserving XML scanner and minimal-cell patcher ─────────────
::
::  +scan-spans: bounded XML tokenizer recording exact byte offsets of
::  every open and close tag in `raw`. Refuses DTD internal subsets and
::  ENTITY declarations identically to /lib/lattice-fodt.
++  scan-spans
  |=  raw=@t
  ^-  (each (list span-tok) @t)
  ?:  (gth (met 3 raw) max-size)  [%| 'fods too large']
  =/  r  (mule |.((scan-spans-raw (trip raw))))
  ?:  ?=(%& -.r)  p.r
  [%| 'malformed xml']
++  scan-spans-raw
  |=  s=tape
  ^-  (each (list span-tok) @t)
  =|  out=(list span-tok)
  =|  pos=@ud
  =|  dep=@ud
  =|  stk=(list @t)
  |-  ^-  (each (list span-tok) @t)
  ?~  s
    ?^  stk  [%| 'unclosed xml tag']
    [%& (flop out)]
  ?.  =('<' i.s)
    =/  [p2=@ud r=tape]  (skip-to-lt pos s)
    $(pos p2, s r)
  =/  st=@ud  pos
  =/  q=tape  t.s
  =/  qp=@ud  +(pos)
  ?~  q  !!
  ?:  =('?' i.q)
    =/  [p2=@ud r=tape]  (skip-past "?>" +(qp) t.q)
    $(pos p2, s r)
  ?:  =('!' i.q)
    ?:  (pre:lf "--" t.q)
      =/  [p2=@ud r=tape]  (skip-past "-->" (add qp 3) (sl:lf 2 t.q))
      $(pos p2, s r)
    ?:  (pre:lf "[CDATA[" t.q)
      =/  [p2=@ud r=tape]  (skip-past "]]>" (add qp 8) (sl:lf 7 t.q))
      $(pos p2, s r)
    ?:  (pre:lf "DOCTYPE" t.q)
      =/  [body=tape p2=@ud r=tape]  (scan-past-gt +(qp) t.q)
      ?^  (find "[" body)  [%| 'a DOCTYPE with an internal subset']
      $(pos p2, s r)
    ?:  (pre:lf "ENTITY" t.q)  [%| 'an entity declaration']
    [%| 'a markup declaration']
  ?:  =('/' i.q)
    =/  [body=tape p2=@ud r=tape]  (scan-past-gt +(qp) t.q)
    =/  cn=@t  (crip (trim:lf body))
    ?~  stk  [%| 'mismatched closing tag']
    ?.  =(cn i.stk)  [%| 'mismatched closing tag']
    $(pos p2, s r, dep (dec dep), stk t.stk, out [[%close st p2 cn] out])
  =/  [nm=@t as=(list attr) em=? p2=@ud r=tape]  (scan-open-tag qp q)
  ?:  em  $(pos p2, s r, out [[%open st p2 nm as &] out])
  ?:  (gte dep max-depth:lf)  [%| 'nested too deep']
  $(pos p2, s r, dep +(dep), stk [nm stk], out [[%open st p2 nm as |] out])
++  skip-to-lt
  |=  [pos=@ud s=tape]
  ^-  [@ud tape]
  |-  ^-  [@ud tape]
  ?~  s  [pos ~]
  ?:  =('<' i.s)  [pos s]
  $(pos +(pos), s t.s)
++  skip-past
  |=  [d=tape pos=@ud s=tape]
  ^-  [@ud tape]
  ?>  ?=(^ d)
  =/  dl=@ud  (lent d)
  |-  ^-  [@ud tape]
  ?~  s  ~|(%unterminated !!)
  ?:  &(=(i.d i.s) (pre:lf d s))  [(add pos dl) (sl:lf dl s)]
  $(pos +(pos), s t.s)
++  scan-past-gt
  |=  [pos=@ud s=tape]
  ^-  [tape @ud tape]
  =|  acc=tape
  |-  ^-  [tape @ud tape]
  ?~  s  ~|(%unterminated !!)
  ?:  =('>' i.s)  [(flop acc) +(pos) t.s]
  $(pos +(pos), s t.s, acc [i.s acc])
++  skip-ws-pos
  |=  [pos=@ud s=tape]
  ^-  [@ud tape]
  |-  ^-  [@ud tape]
  ?~  s  [pos ~]
  ?.  (ws:lf i.s)  [pos s]
  $(pos +(pos), s t.s)
++  scan-name-pos
  |=  [pos=@ud s=tape]
  ^-  [tape @ud tape]
  =|  acc=tape
  |-  ^-  [tape @ud tape]
  ?~  s  [(flop acc) pos ~]
  =*  c  i.s
  ?:  |(=(32 c) =(10 c) =(9 c) =(13 c) =('=' c) =('>' c) =('/' c) =('<' c))
    [(flop acc) pos s]
  $(pos +(pos), s t.s, acc [c acc])
++  scan-attr-val-pos
  |=  [qc=@ pos=@ud s=tape]
  ^-  [tape @ud tape]
  =|  acc=tape
  |-  ^-  [tape @ud tape]
  ?~  s  ~|(%unterminated !!)
  ?:  =(qc i.s)  [(flop acc) +(pos) t.s]
  ?.  =('&' i.s)  $(pos +(pos), s t.s, acc [i.s acc])
  =/  win=tape  (sc:lf 16 t.s)
  =/  [d=tape wr=tape]  (entity:lf win)
  =/  adv=@ud  +((sub (lent win) (lent wr)))
  $(pos (add pos adv), s (sl:lf adv s), acc (weld (flop d) acc))
++  scan-open-tag
  |=  [pos=@ud q=tape]
  ^-  [@t (list attr) ? @ud tape]
  =/  [n=tape p1=@ud r=tape]  (scan-name-pos pos q)
  ?<  =(~ n)
  =|  as=(list attr)
  |-  ^-  [@t (list attr) ? @ud tape]
  =/  [p2=@ud r1=tape]  (skip-ws-pos p1 r)
  ?~  r1  ~|(%unterminated !!)
  ?:  =('>' i.r1)  [(crip n) (flop as) | +(p2) t.r1]
  ?:  =('/' i.r1)
    ?>  ?=([%'>' *] t.r1)
    [(crip n) (flop as) & (add p2 2) t.t.r1]
  =/  [an=tape p3=@ud r2=tape]  (scan-name-pos p2 r1)
  ?<  =(~ an)
  =/  [p4=@ud r3=tape]  (skip-ws-pos p3 r2)
  ?>  ?=([%'=' *] r3)
  =/  [p5=@ud r4=tape]  (skip-ws-pos +(p4) t.r3)
  ?>  ?=(^ r4)
  ?>  |(=('"' i.r4) =('\'' i.r4))
  =/  [v=tape p6=@ud r5=tape]  (scan-attr-val-pos i.r4 +(p5) t.r4)
  $(p1 p6, r r5, as [[(crip an) v] as])
::
::  +board-span-toks: extract the inner token list of the `Board` table
::  element plus whether the document declares `xmlns:calcext`.
++  board-span-toks
  |=  ts=(list span-tok)
  ^-  (unit [calcext=? toks=(list span-tok)])
  =/  has-cx=?  |
  =/  ex=(unit (list span-tok))  ~
  =/  ci=(unit (list span-tok))  ~
  =|  stk=(list @t)
  |-  ^-  (unit [calcext=? toks=(list span-tok)])
  ?~  ts
    =/  pick=(unit (list span-tok))  ?^(ex ex ci)
    ?~  pick  ~
    `[has-cx u.pick]
  =*  t  i.ts
  ?-    -.t
      %close
    $(ts t.ts, stk ?~(stk ~ t.stk))
  ::
      %open
    =?  has-cx  &(=(~ stk) =('office:document' n.t))
      ?=(^ (ga:lf 'xmlns:calcext' a.t))
    ::  direct child of office:spreadsheet under office:body > office:document
    ?:  ?&  =('table:table' n.t)
            =(~['office:spreadsheet' 'office:body' 'office:document'] stk)
        ==
      =/  nm=tape  (fall (ga:lf 'table:name' a.t) ~)
      =/  is-ex=?  =("Board" nm)
      =/  is-ci=?  =("board" (cass (trim:lf nm)))
      ?:  empty.t
        =?  ex  &(is-ex ?=(~ ex))  `~
        =?  ci  &(is-ci ?=(~ ci))  `~
        $(ts t.ts)
      =/  [inner=(list span-tok) rest=(list span-tok)]
        (collect-to-close t.ts 0 ~)
      =?  ex  &(is-ex ?=(~ ex))  `inner
      =?  ci  &(is-ci ?=(~ ci))  `inner
      $(ts rest)
    ?:  empty.t  $(ts t.ts)
    $(ts t.ts, stk [n.t stk])
  ==
::  +collect-to-close: gather tokens up to the matching close tag at depth 0
++  collect-to-close
  |=  [ts=(list span-tok) dep=@ud acc=(list span-tok)]
  ^-  [(list span-tok) (list span-tok)]
  ?~  ts  [(flop acc) ~]
  =*  t  i.ts
  ?-    -.t
      %open
    ?:  empty.t  $(ts t.ts, acc [t acc])
    $(ts t.ts, dep +(dep), acc [t acc])
  ::
      %close
    ?:  =(0 dep)  [(flop acc) t.ts]
    $(ts t.ts, dep (dec dep), acc [t acc])
  ==
::  +collect-to-close-end: like +collect-to-close, also returning the
::  matching close tag's [cs e] byte offsets
++  collect-to-close-end
  |=  [ts=(list span-tok) dep=@ud acc=(list span-tok) def=@ud]
  ^-  [(list span-tok) @ud @ud (list span-tok)]
  ?~  ts  [(flop acc) def def ~]
  =*  t  i.ts
  ?-    -.t
      %open
    ?:  empty.t  $(ts t.ts, acc [t acc])
    $(ts t.ts, dep +(dep), acc [t acc])
  ::
      %close
    ?:  =(0 dep)  [(flop acc) s.t e.t t.ts]
    $(ts t.ts, dep (dec dep), acc [t acc])
  ==
::  +extract-row-elems: collect all <table:table-row> spans inside Board,
::  descending into row-groups (table:table-header-rows, etc.)
++  extract-row-elems
  |=  ts=(list span-tok)
  ^-  (list row-elem)
  =|  stk=(list @t)
  =|  out=(list row-elem)
  |-  ^-  (list row-elem)
  ?~  ts  (flop out)
  =*  t  i.ts
  ?-    -.t
      %close
    $(ts t.ts, stk ?~(stk ~ t.stk))
  ::
      %open
    ?:  &(=('table:table-row' n.t) (levy stk |=(g=@t (~(has in row-groups) g))))
      ?:  empty.t
        $(ts t.ts, out [[s.t e.t e.t e.t a.t & ~] out])
      =/  [inner=(list span-tok) cs=@ud en=@ud rest=(list span-tok)]
        (collect-to-close-end t.ts 0 ~ e.t)
      $(ts rest, out [[s.t e.t cs en a.t | inner] out])
    ?:  empty.t  $(ts t.ts)
    $(ts t.ts, stk [n.t stk])
  ==
::  +extract-cell-elems: collect direct <table:table-cell> and
::  <table:covered-table-cell> elements inside one row's inner tokens
++  extract-cell-elems
  |=  ts=(list span-tok)
  ^-  (list cell-elem)
  =|  out=(list cell-elem)
  |-  ^-  (list cell-elem)
  ?~  ts  (flop out)
  =*  t  i.ts
  ?.  ?=(%open -.t)  $(ts t.ts)
  =/  cov=?  =('table:covered-table-cell' n.t)
  ?.  |(cov =('table:table-cell' n.t))
    ?:  empty.t  $(ts t.ts)
    =/  [* rest=(list span-tok)]  (collect-to-close t.ts 0 ~)
    $(ts rest)
  ?:  empty.t
    $(ts t.ts, out [[s.t e.t e.t e.t a.t & cov ~] out])
  =/  [inner=(list span-tok) cs=@ud en=@ud rest=(list span-tok)]
    (collect-to-close-end t.ts 0 ~ e.t)
  =/  kept=(list span)  (non-textp-spans inner)
  $(ts rest, out [[s.t e.t cs en a.t | cov kept] out])
::  +non-textp-spans: byte spans of direct child elements of a cell that
::  are NOT <text:p> (e.g. <office:annotation> comments), preserved on patch
++  non-textp-spans
  |=  ts=(list span-tok)
  ^-  (list span)
  =|  out=(list span)
  |-  ^-  (list span)
  ?~  ts  (flop out)
  =*  t  i.ts
  ?.  ?=(%open -.t)  $(ts t.ts)
  ?:  empty.t
    =?  out  !=('text:p' n.t)  [[s.t e.t] out]
    $(ts t.ts)
  =/  [* * en=@ud rest=(list span-tok)]  (collect-to-close-end t.ts 0 ~ e.t)
  =?  out  !=('text:p' n.t)  [[s.t en] out]
  $(ts rest)
::  +set-rep-attr: strip `attr-name` and append it iff k > 1
++  set-rep-attr
  |=  [as=(list attr) an=@t k=@ud]
  ^-  (list attr)
  =/  clean=(list attr)  (skip as |=(a=attr =(an n.a)))
  ?:  (lte k 1)  clean
  (snoc clean [an (a-co:co k)])
::  +emit-elem-rep: re-emit a row or cell element with adjusted repeat count,
::  copying its inner bytes verbatim from `raw`
++  emit-elem-rep
  |=  [raw=@t tag=@t rep-attr=@t a=(list attr) empty=? oe=@ud cs=@ud k=@ud]
  ^-  @t
  =/  na=(list attr)  (set-rep-attr a rep-attr k)
  ?:  empty
    (crip :(weld "<" (trip tag) (attrs-xml na) "/>"))
  %-  rap
  :-  3
  :~  (crip :(weld "<" (trip tag) (attrs-xml na) ">"))
      (cut 3 [oe (sub cs oe)] raw)
      (crip :(weld "</" (trip tag) ">"))
  ==
::  +emit-patched-cell: emit one patched Reins-owned cell, preserving its
::  non-value attributes (style-name, spans, etc.) and non-text:p children
++  emit-patched-cell
  |=  [raw=@t a=(list attr) kept=(list span) val=@t has-cx=?]
  ^-  @t
  =/  base-a=(list attr)
    (skip a |=(at=attr (~(has in cell-val-attrs) n.at)))
  =/  kept-cords=(list @t)
    (turn kept |=(sp=span (cut 3 [s.sp (sub e.sp s.sp)] raw)))
  ?:  =('' val)
    ?~  kept-cords
      (crip :(weld "<table:table-cell" (attrs-xml base-a) "/>"))
    %-  rap
    :-  3
    ;:  weld
      ~[(crip :(weld "<table:table-cell" (attrs-xml base-a) ">"))]
      kept-cords
      ~['</table:table-cell>']
    ==
  =/  val-a=(list attr)
    %+  weld  base-a
    ?.  has-cx  ~[['office:value-type' "string"]]
    ~[['office:value-type' "string"] ['calcext:value-type' "string"]]
  %-  rap
  :-  3
  ;:  weld
    ~[(crip :(weld "<table:table-cell" (attrs-xml val-a) ">"))]
    kept-cords
    ~[(crip (odf-text-ps val)) '</table:table-cell>']
  ==
::  +emit-pad-cells: emit `k` empty padding cells
++  emit-pad-cells
  |=  k=@ud
  ^-  @t
  ?:  =(0 k)  ''
  ?:  =(1 k)  '<table:table-cell/>'
  (crip :(weld "<table:table-cell table:number-columns-repeated=\"" (a-co:co k) "\"/>"))
::  +patch-one-row: rewrite one single (unrepeated) row element, copying
::  every untouched cell byte-for-byte and patching only target cols in `pm`.
::  Refuses with an error if the target ID cell is covered/merged.
++  patch-one-row
  |=  [raw=@t re=row-elem rnum=@ud pm=(map @ud @t) has-cx=? id-col=(unit @ud)]
  ^-  (each @t @t)
  =/  ra=(list attr)  (set-rep-attr a.re 'table:number-rows-repeated' 1)
  =/  ces=(list cell-elem)  (extract-cell-elems inner.re)
  =/  targs=(list [c=@ud v=@t])
    %+  sort  ~(tap by pm)
    |=([a=[c=@ud *] b=[c=@ud *]] (lth c.a c.b))
  =|  col=@ud
  =|  acc=(list @t)
  =.  acc  [(crip :(weld "<table:table-row" (attrs-xml ra) ">")) acc]
  |-  ^-  (each @t @t)
  ?~  ces
    ::  any remaining target columns beyond existing cells in this row
    |-  ^-  (each @t @t)
    ?~  targs
      [%& (rap 3 (flop ['</table:table-row>' acc]))]
    =/  gap=@ud  ?:((gth c.i.targs col) (sub c.i.targs col) 0)
    =?  acc  (gth gap 0)  [(emit-pad-cells gap) acc]
    =.  acc  [(emit-patched-cell raw ~ ~ v.i.targs has-cx) acc]
    $(targs t.targs, col +(c.i.targs))
  =*  ce  i.ces
  =/  n=@ud  (rep 'table:number-columns-repeated' a.ce)
  =/  end=@ud  (add col n)
  ::  drop any targets strictly before `col` (defensive)
  =.  targs  (skip targs |=([c=@ud *] (lth c col)))
  ::  check if any target falls in [col, end)
  =/  in-run=(list [c=@ud v=@t])
    (skim targs |=([c=@ud *] &((gte c col) (lth c end))))
  ?~  in-run
    ::  UNTOUCHED cell: copy verbatim bytes!
    $(ces t.ces, col end, acc [(cut 3 [s.ce (sub e.ce s.ce)] raw) acc])
  ::  split cell run around targets in [col, end)
  =/  tag=@t  ?:(cov.ce 'table:covered-table-cell' 'table:table-cell')
  =/  cur=@ud  col
  =/  ir=(list [c=@ud v=@t])  in-run
  |-  ^-  (each @t @t)
  ?~  ir
    =?  acc  (lth cur end)
      :_  acc
      (emit-elem-rep raw tag 'table:number-columns-repeated' a.ce empty.ce oe.ce cs.ce (sub end cur))
    ^$(ces t.ces, col end, targs (skip targs |=([c=@ud *] (lth c end))), acc acc)
  ?:  &(cov.ce =(id-col `c.i.ir))
    [%| (crip :(weld "cannot write ID cell at row " (a-co:co rnum) ": target cell is covered or merged"))]
  =?  acc  (gth c.i.ir cur)
    :_  acc
    (emit-elem-rep raw tag 'table:number-columns-repeated' a.ce empty.ce oe.ce cs.ce (sub c.i.ir cur))
  =.  acc
    ?:  cov.ce
      ::  never overwrite a covered (merged) cell for optional Status/Notes
      [(emit-elem-rep raw tag 'table:number-columns-repeated' a.ce empty.ce oe.ce cs.ce 1) acc]
    [(emit-patched-cell raw a.ce keep.ce v.i.ir has-cx) acc]
  $(ir t.ir, cur +(c.i.ir))
::  +fods-patch-board: minimal-cell patcher for Reins-owned columns
::  (`ID`, `Status`, `Notes`) inside worksheet `Board`. Preserves all
::  collaborator cells, extra columns, styles, column widths, formulas,
::  and extra worksheets byte-for-byte.
++  fods-patch-board
  |=  [f=@t patches=(list row-patch)]
  ^-  (each @t @t)
  ?:  (gth (met 3 f) max-size)  [%| 'fods too large']
  ?~  patches  [%& f]
  =/  r  (mule |.((patch-board-inner f patches)))
  ?:  ?=(%| -.r)  [%| 'failed to patch fods']
  p.r
++  patch-board-inner
  |=  [f=@t patches=(list row-patch)]
  ^-  (each @t @t)
  ::  1. Parse Row 1 headers via standard safe parser to get column map
  =/  d=(unit node)  (doc-of:lf f)
  =/  ss=(unit (list node))  (sheets-of d)
  ?~  ss  [%| 'invalid fods spreadsheet']
  =/  bd=(unit node)  (find-board-sheet u.ss)
  ?~  bd  [%| 'missing Board worksheet']
  ?.  ?=(%e -.u.bd)  [%| 'missing Board worksheet']
  =/  rns=(list node)  (flop (raw-row-nodes k.u.bd ~))
  =/  hm=(map @t @ud)
    ?~  rns  ~
    ?.  ?=(%e -.i.rns)  ~
    (header-map k.i.rns)
  =/  id-col=(unit @ud)  (~(get by hm) 'id')
  ::  2. Filter patches strictly to Reins-owned columns present in Row 1,
  ::     and only target rows >= 2 (never overwrite header Row 1!).
  ::     Fail explicitly if a patch requests writing ID and ID col is absent.
  =/  built=(each (map @ud (map @ud @t)) @t)
    =|  by-row=(map @ud (map @ud @t))
    |-  ^-  (each (map @ud (map @ud @t)) @t)
    ?~  patches  [%& by-row]
    =*  rp  i.patches
    ?:  (lth row.rp 2)  $(patches t.patches)
    =/  prev=(map @ud @t)  (~(gut by by-row) row.rp ~)
    =/  cs=(list [@t @t])  ~(tap by cells.rp)
    =/  upd=(each (map @ud @t) @t)
      |-  ^-  (each (map @ud @t) @t)
      ?~  cs  [%& prev]
      =/  cn=@t  (crip (cass (trim:lf (trip -.i.cs))))
      ?.  (~(has in reins-owned-cols) cn)  $(cs t.cs)
      =/  ci=(unit @ud)  (~(get by hm) cn)
      ?~  ci
        ?:  =('id' cn)
          [%| (crip :(weld "cannot write ID cell at row " (a-co:co row.rp) ": missing ID column"))]
        $(cs t.cs)
      $(cs t.cs, prev (~(put by prev) u.ci +.i.cs))
    ?:  ?=(%| -.upd)  upd
    =?  by-row  !=(~ p.upd)  (~(put by by-row) row.rp p.upd)
    $(patches t.patches)
  ?:  ?=(%| -.built)  built
  =/  by-row=(map @ud (map @ud @t))  p.built
  ?:  =(~ by-row)  [%& f]
  ::  3. Scan exact XML byte spans inside worksheet `Board`
  =/  st  (scan-spans f)
  ?:  ?=(%| -.st)  [%| p.st]
  =/  bt  (board-span-toks p.st)
  ?~  bt  [%| 'missing Board worksheet']
  =/  has-cx=?  calcext.u.bt
  =/  res=(list row-elem)  (extract-row-elems toks.u.bt)
  ::  4. Sort target rows once and walk alongside `rnum` in O(R + P log P)
  =/  rem=(list [r=@ud pm=(map @ud @t)])
    %+  sort  ~(tap by by-row)
    |=([a=[r=@ud *] b=[r=@ud *]] (lth r.a r.b))
  =/  rnum=@ud  1
  =/  reps-res=(each (list [sp=span txt=@t]) @t)
    =|  reps=(list [sp=span txt=@t])
    |-  ^-  (each (list [sp=span txt=@t]) @t)
    ?~  res
      ::  If any unvisited target row requested writing ID, fail explicitly
      =/  miss-id=(unit @ud)
        ?~  id-col  ~
        |-  ^-  (unit @ud)
        ?~  rem  ~
        ?:  (~(has by pm.i.rem) u.id-col)  `r.i.rem
        $(rem t.rem)
      ?^  miss-id
        [%| (crip :(weld "cannot write ID cell at row " (a-co:co u.miss-id) ": target row not found"))]
      [%& (flop reps)]
    ?~  rem  [%& (flop reps)]
    =*  re  i.res
    =/  rr=@ud  (rep 'table:number-rows-repeated' a.re)
    =/  rend=@ud  (add rnum rr)
    ::  take sorted targets in [rnum, rend), dropping any < rnum
    =/  [hits=(list [r=@ud pm=(map @ud @t)]) rem2=(list [r=@ud pm=(map @ud @t)])]
      =/  cur-rem=(list [r=@ud pm=(map @ud @t)])  rem
      =|  acc=(list [r=@ud pm=(map @ud @t)])
      |-  ^-  [(list [r=@ud pm=(map @ud @t)]) (list [r=@ud pm=(map @ud @t)])]
      ?~  cur-rem  [(flop acc) ~]
      ?:  (lth r.i.cur-rem rnum)  $(cur-rem t.cur-rem)
      ?.  (lth r.i.cur-rem rend)  [(flop acc) cur-rem]
      $(cur-rem t.cur-rem, acc [i.cur-rem acc])
    ?~  hits
      $(res t.res, rnum rend, rem rem2)
    ::  split row run around targeted rows
    =/  cur=@ud  rnum
    =|  parts=(list @t)
    =/  hs=(list [r=@ud pm=(map @ud @t)])  hits
    =/  rep-txt=(each @t @t)
      |-  ^-  (each @t @t)
      ?~  hs
        =?  parts  (lth cur rend)
          :_  parts
          (emit-elem-rep f 'table:table-row' 'table:number-rows-repeated' a.re empty.re oe.re cs.re (sub rend cur))
        [%& (rap 3 (flop parts))]
      =?  parts  (gth r.i.hs cur)
        :_  parts
        (emit-elem-rep f 'table:table-row' 'table:number-rows-repeated' a.re empty.re oe.re cs.re (sub r.i.hs cur))
      =/  pr=(each @t @t)  (patch-one-row f re r.i.hs pm.i.hs has-cx id-col)
      ?:  ?=(%| -.pr)  pr
      $(hs t.hs, cur +(r.i.hs), parts [p.pr parts])
    ?:  ?=(%| -.rep-txt)  rep-txt
    $(res t.res, rnum rend, rem rem2, reps [[[s.re e.re] p.rep-txt] reps])
  ?:  ?=(%| -.reps-res)  reps-res
  ?:  =(~ p.reps-res)  [%& f]
  ::  5. Splice replacement spans into `f`, copying everything else verbatim
  =/  rps=(list [sp=span txt=@t])  p.reps-res
  =/  flen=@ud  (met 3 f)
  =|  at=@ud
  =|  chunks=(list @t)
  |-  ^-  (each @t @t)
  ?~  rps
    =?  chunks  (lth at flen)  [(cut 3 [at (sub flen at)] f) chunks]
    [%& (rap 3 (flop chunks))]
  =*  rp  i.rps
  =?  chunks  (gth s.sp.rp at)  [(cut 3 [at (sub s.sp.rp at)] f) chunks]
  $(rps t.rps, at e.sp.rp, chunks [txt.rp chunks])
--
