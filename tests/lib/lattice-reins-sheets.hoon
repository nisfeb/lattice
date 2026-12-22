::  Unit tests for /lib/lattice-fods board extensions and
::  /lib/lattice-reins-sheets (template, reader, minimal-cell patcher,
::  Calc-saved round-trips, path validation, JSON wire codecs, outbox).
::
/+  *test, fs=lattice-fods, rs=lattice-reins-sheets
|%
++  has  |=([n=tape h=tape] ^-(? ?=(^ (find n h))))
++  yes  |=(c=? (expect-eq !>(&) !>(c)))
++  no   |=(c=? (expect-eq !>(|) !>(c)))
::  realistic Calc-saved fods with styles, formulas, extra columns,
::  repeated cells, repeated rows, annotations, and extra worksheets
++  calc-fods
  ^-  @t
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
    " xmlns:calcext=\"urn:org:documentfoundation:names:experimental:calc:xmlns:calcext:1.0\""
    " xmlns:of=\"urn:oasis:names:tc:opendocument:xmlns:of:1.2\""
    " office:version=\"1.4\""
    " office:mimetype=\"application/vnd.oasis.opendocument.spreadsheet\">\0a"
    " <office:meta><dc:title>Q1 Launch</dc:title></office:meta>\0a"
    " <office:settings><config:item>keep-me</config:item></office:settings>\0a"
    " <office:automatic-styles>\0a"
    "  <style:style style:name=\"co1\" style:family=\"table-column\"><style:table-column-properties style:column-width=\"1.25in\"/></style:style>\0a"
    "  <style:style style:name=\"ce-note\" style:family=\"table-cell\"><style:text-properties fo:color=\"#334155\"/></style:style>\0a"
    "  <style:style style:name=\"ro-custom\" style:family=\"table-row\"><style:table-row-properties style:row-height=\"0.33in\"/></style:style>\0a"
    " </office:automatic-styles>\0a"
    " <office:body>\0a"
    "  <office:spreadsheet>\0a"
    "   <table:table table:name=\"Board\" table:style-name=\"ta1\">\0a"
    "    <table:table-column table:style-name=\"co1\" table:number-columns-repeated=\"10\"/>\0a"
    "    <table:table-header-rows>\0a"
    "     <table:table-row table:style-name=\"ro-custom\">\0a"
    "      <table:table-cell office:value-type=\"string\"><text:p> id </text:p></table:table-cell>\0a"
    "      <table:table-cell office:value-type=\"string\"><text:p>Ready</text:p></table:table-cell>\0a"
    "      <table:table-cell office:value-type=\"string\"><text:p>Requester</text:p></table:table-cell>\0a"
    "      <table:table-cell office:value-type=\"string\"><text:p>STATUS</text:p></table:table-cell>\0a"
    "      <table:table-cell office:value-type=\"string\"><text:p>Project</text:p></table:table-cell>\0a"
    "      <table:table-cell office:value-type=\"string\"><text:p>Title</text:p></table:table-cell>\0a"
    "      <table:table-cell office:value-type=\"string\"><text:p>Spec</text:p></table:table-cell>\0a"
    "      <table:table-cell office:value-type=\"string\"><text:p>Priority</text:p></table:table-cell>\0a"
    "      <table:table-cell office:value-type=\"string\"><text:p>Score</text:p></table:table-cell>\0a"
    "      <table:table-cell office:value-type=\"string\"><text:p>Notes</text:p></table:table-cell>\0a"
    "     </table:table-row>\0a"
    "    </table:table-header-rows>\0a"
    ::  Row 2: repeated empty cells for ID+Ready? No, ID blank, Ready="yes", Requester="alice", Status blank, Project="reins", Title, Spec, Priority, formula Score with '>' in formula, Notes with style + annotation!
    "    <table:table-row table:style-name=\"ro-custom\">\0a"
    "     <table:table-cell table:style-name=\"ce-note\"/>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>yes</text:p></table:table-cell>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>alice</text:p></table:table-cell>\0a"
    "     <table:table-cell table:style-name=\"ce-note\"/>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>reins</text:p></table:table-cell>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>Add filters</text:p></table:table-cell>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>Line one</text:p><text:p>Line two</text:p></table:table-cell>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>high</text:p></table:table-cell>\0a"
    "     <table:table-cell table:formula=\"of:=IF([.H2]&gt;0;10;5)\" office:value-type=\"float\" office:value=\"10\"><text:p>10</text:p></table:table-cell>\0a"
    "     <table:table-cell table:style-name=\"ce-note\" office:value-type=\"string\"><office:annotation><text:p>human note</text:p></office:annotation><text:p>old note</text:p></table:table-cell>\0a"
    "    </table:table-row>\0a"
    ::  Row 3: collapsed empty cells (4 cols repeated: ID, Ready, Requester, Status), short row (no Priority/Score/Notes!)
    "    <table:table-row table:visibility=\"filter\">\0a"
    "     <table:table-cell table:number-columns-repeated=\"4\"/>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>lattice</text:p></table:table-cell>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>Short row</text:p></table:table-cell>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>Draft spec</text:p></table:table-cell>\0a"
    "    </table:table-row>\0a"
    ::  Rows 4..6: repeated 3x identical collaborator rows!
    "    <table:table-row table:number-rows-repeated=\"3\">\0a"
    "     <table:table-cell table:number-columns-repeated=\"5\"/>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>Repeated task</text:p></table:table-cell>\0a"
    "     <table:table-cell office:value-type=\"string\"><text:p>Do work</text:p></table:table-cell>\0a"
    "    </table:table-row>\0a"
    ::  Rows 7..1048576: Calc empty padding bomb!
    "    <table:table-row table:number-rows-repeated=\"1048570\">\0a"
    "     <table:table-cell table:number-columns-repeated=\"16384\"/>\0a"
    "    </table:table-row>\0a"
    "   </table:table>\0a"
    ::  Extra collaborator worksheet (must be preserved byte-for-byte!)
    "   <table:table table:name=\"Scratch\" table:style-name=\"ta1\">\0a"
    "    <table:table-row><table:table-cell table:formula=\"of:=SUM([.A1:.A9])\" office:value-type=\"float\" office:value=\"42\"><text:p>42</text:p></table:table-cell></table:table-row>\0a"
    "   </table:table>\0a"
    "   <table:named-expressions><table:named-range table:name=\"KeepRange\"/></table:named-expressions>\0a"
    "  </office:spreadsheet>\0a"
    " </office:body>\0a"
    "</office:document>\0a"
  ==
::
::  1. Template generation
::
++  test-template-canonical
  =/  xml=@t  (make-board-fods:rs 'Mobile & <Redesign>' ~)
  =/  t=tape  (trip xml)
  =/  rows  (read-board-rows:rs xml)
  =/  html=tape  (fods-html:fs xml)
  ;:  weld
    (yes (has "table:name=\"Board\"" t))
    (yes (has "<dc:title>Mobile &amp; &lt;Redesign&gt;</dc:title>" t))
    (yes (has "fo:font-weight=\"bold\"" t))
    (yes (has "style:column-width=\"4.5in\"" t))
    (yes (has "<text:p>ID</text:p>" t))
    (yes (has "<text:p>Ready</text:p>" t))
    (yes (has "<text:p>Notes</text:p>" t))
    (expect-eq !>(`(unit @t)`(some 'Mobile & <Redesign>')) !>((fods-title:fs xml)))
    (yes (has "<h3>Board</h3>" html))
    (yes (has "<td>ID</td><td>Ready</td><td>Status</td><td>Project</td><td>Title</td><td>Spec</td><td>Priority</td><td>Notes</td>" html))
    (expect-eq !>(`(each (list board-row:rs) @t)`[%& ~]) !>(rows))
  ==
::
::  2. Header-based reader with extra cols, repeats, filter visibility, Calc bomb
::
++  test-read-calc-fods
  =/  res  (read-board-rows:rs calc-fods)
  ?>  ?=(%& -.res)
  =/  rows=(list board-row:rs)  p.res
  ;:  weld
    ::  Row 2 + Row 3 (filtered!) + Rows 4, 5, 6 (repeated 3x) = 5 rows;
    ::  1048570 empty padding rows skipped in O(1)
    (expect-eq !>(5) !>((lent rows)))
    (expect-eq !>(2) !>(row:(snag 0 rows)))
    (expect-eq !>('') !>(id:(snag 0 rows)))
    (expect-eq !>('yes') !>(ready:(snag 0 rows)))
    (expect-eq !>('reins') !>(project:(snag 0 rows)))
    (expect-eq !>('Add filters') !>(title:(snag 0 rows)))
    (expect-eq !>('Line one\0aLine two') !>(spec:(snag 0 rows)))
    (expect-eq !>('high') !>(priority:(snag 0 rows)))
    ::  annotation text ("human note") must NOT leak into Notes
    (expect-eq !>('old note') !>(notes:(snag 0 rows)))
    ::  Row 3 (filtered visibility, collapsed empty leading cols, short row)
    (expect-eq !>(3) !>(row:(snag 1 rows)))
    (expect-eq !>('lattice') !>(project:(snag 1 rows)))
    (expect-eq !>('Short row') !>(title:(snag 1 rows)))
    (expect-eq !>('Draft spec') !>(spec:(snag 1 rows)))
    (expect-eq !>('') !>(notes:(snag 1 rows)))
    ::  Rows 4, 5, 6 expanded from table:number-rows-repeated="3"
    (expect-eq !>(4) !>(row:(snag 2 rows)))
    (expect-eq !>(5) !>(row:(snag 3 rows)))
    (expect-eq !>(6) !>(row:(snag 4 rows)))
    (expect-eq !>('Repeated task') !>(title:(snag 3 rows)))
  ==
::
::  3. Minimal-cell patcher round-trip on Calc-saved fods
::
++  test-patch-calc-roundtrip
  =/  patches=(list row-patch:rs)
    :~  :-  2
        %-  ~(gas by *(map @t @t))
        :~  ['ID' 'K-4f9a']
            ['Status' 'Working']
            ['Notes' 'Line 1 & <ok>\0aLine 2  two\09tab']
            ::  collaborator columns MUST be ignored by patcher!
            ['Ready' 'NO-HACK']
            ['Spec' 'OVERWRITTEN']
            ['Requester' 'mallory']
        ==
        :-  3
        %-  ~(gas by *(map @t @t))
        :~  ['ID' 'K-b102']
            ['Status' 'Draft']
            ['Notes' 'Waiting for Ready']
        ==
        ::  patch middle row of a 3x repeated row run (row 5 of rows 4..6)
        :-  5
        %-  ~(gas by *(map @t @t))
        :~  ['ID' 'K-5555']
            ['Status' 'Queued']
        ==
        ::  Row 1 (header) MUST be ignored!
        :-  1
        (~(gas by *(map @t @t)) ~[['ID' 'CLOBBER']])
    ==
  =/  pr  (patch-board-fods:rs calc-fods patches)
  ?>  ?=(%& -.pr)
  =/  out=@t  p.pr
  =/  ot=tape  (trip out)
  =/  rr  (read-board-rows:rs out)
  ?>  ?=(%& -.rr)
  =/  rows=(list board-row:rs)  p.rr
  ;:  weld
    ::  Preserves XML header, settings, styles, formulas, annotations, extra sheet, named ranges byte-for-byte
    (yes (has "<?xml version=\"1.0\" encoding=\"UTF-8\"?>" ot))
    (yes (has "<config:item>keep-me</config:item>" ot))
    (yes (has "style:column-width=\"1.25in\"" ot))
    (yes (has "table:style-name=\"ro-custom\"" ot))
    (yes (has "table:style-name=\"ce-note\"" ot))
    (yes (has "<office:annotation><text:p>human note</text:p></office:annotation>" ot))
    (yes (has "table:formula=\"of:=IF([.H2]&gt;0;10;5)\"" ot))
    (yes (has "<text:p>alice</text:p>" ot))
    (yes (has "<table:table table:name=\"Scratch\" table:style-name=\"ta1\">\0a    <table:table-row><table:table-cell table:formula=\"of:=SUM([.A1:.A9])\" office:value-type=\"float\" office:value=\"42\"><text:p>42</text:p></table:table-cell></table:table-row>\0a   </table:table>" ot))
    (yes (has "<table:named-expressions><table:named-range table:name=\"KeepRange\"/></table:named-expressions>" ot))
    (no (has "NO-HACK" ot))
    (no (has "OVERWRITTEN" ot))
    (no (has "mallory" ot))
    (no (has "CLOBBER" ot))
    ::  Re-read rows verify exact patched values AND untouched collaborator cells
    (expect-eq !>(5) !>((lent rows)))
    ::  Row 2
    (expect-eq !>('K-4f9a') !>(id:(snag 0 rows)))
    (expect-eq !>('yes') !>(ready:(snag 0 rows)))
    (expect-eq !>('Working') !>(status:(snag 0 rows)))
    (expect-eq !>('reins') !>(project:(snag 0 rows)))
    (expect-eq !>('Add filters') !>(title:(snag 0 rows)))
    (expect-eq !>('Line one\0aLine two') !>(spec:(snag 0 rows)))
    (expect-eq !>('high') !>(priority:(snag 0 rows)))
    (expect-eq !>('Line 1 & <ok>\0aLine 2  two\09tab') !>(notes:(snag 0 rows)))
    ::  Row 3 (short row padded to Notes col; repeated leading empty cells split cleanly)
    (expect-eq !>('K-b102') !>(id:(snag 1 rows)))
    (expect-eq !>('') !>(ready:(snag 1 rows)))
    (expect-eq !>('Draft') !>(status:(snag 1 rows)))
    (expect-eq !>('lattice') !>(project:(snag 1 rows)))
    (expect-eq !>('Short row') !>(title:(snag 1 rows)))
    (expect-eq !>('Draft spec') !>(spec:(snag 1 rows)))
    (expect-eq !>('Waiting for Ready') !>(notes:(snag 1 rows)))
    ::  Rows 4, 5, 6: only Row 5 patched; Rows 4 & 6 still blank ID/Status
    (expect-eq !>('') !>(id:(snag 2 rows)))
    (expect-eq !>('K-5555') !>(id:(snag 3 rows)))
    (expect-eq !>('Queued') !>(status:(snag 3 rows)))
    (expect-eq !>('Repeated task') !>(title:(snag 3 rows)))
    (expect-eq !>('') !>(id:(snag 4 rows)))
    (expect-eq !>('Repeated task') !>(title:(snag 4 rows)))
  ==
++  test-patch-clear-cell-keeps-style-and-annotation
  =/  patches=(list row-patch:rs)
    ~[[2 (~(gas by *(map @t @t)) ~[['Notes' '']])]]
  =/  pr  (patch-board-fods:rs calc-fods patches)
  ?>  ?=(%& -.pr)
  =/  ot=tape  (trip p.pr)
  =/  rr  (read-board-rows:rs p.pr)
  ?>  ?=(%& -.rr)
  ;:  weld
    (expect-eq !>('') !>(notes:(snag 0 p.rr)))
    (yes (has "<office:annotation><text:p>human note</text:p></office:annotation>" ot))
    (yes (has "table:style-name=\"ce-note\"" ot))
  ==
++  test-patch-noop-returns-identical
  =/  patches=(list row-patch:rs)
    ~[[2 (~(gas by *(map @t @t)) ~[['Ready' 'yes'] ['Spec' 'nope']])]]
  (expect-eq !>([%& calc-fods]) !>((patch-board-fods:rs calc-fods patches)))
++  test-reader-and-patcher-refuse-hostile
  =/  dtd=@t  '<!DOCTYPE a [<!ENTITY x "y">]><office:document/>'
  =/  no-bd=@t
    '<?xml version="1.0"?><office:document office:mimetype="application/vnd.oasis.opendocument.spreadsheet"><office:body><office:spreadsheet><table:table table:name="Other"/></office:spreadsheet></office:body></office:document>'
  =/  r1  (read-board-rows:rs dtd)
  =/  r2  (patch-board-fods:rs dtd ~[[2 (~(gas by *(map @t @t)) ~[['ID' 'K-1']])]])
  =/  r3  (read-board-rows:rs no-bd)
  =/  r4  (patch-board-fods:rs no-bd ~[[2 (~(gas by *(map @t @t)) ~[['ID' 'K-1']])]])
  ;:  weld
    (yes ?=(%| -.r1))
    (yes ?=(%| -.r2))
    (yes ?=(%| -.r3))
    (yes ?=(%| -.r4))
  ==
::
::  4. Path validation under boards/<slug>
::
++  test-parse-board-path
  ;:  weld
    (expect-eq !>(`(unit path)`(some /boards/mobile-redesign)) !>((parse-board-path:rs 'boards/mobile-redesign')))
    (expect-eq !>(`(unit path)`(some ~[%boards 'q1_2026'])) !>((parse-board-path:rs 'boards/q1_2026')))
    (expect-eq !>(`(unit path)`(some /boards/0)) !>((parse-board-path:rs 'boards/0')))
    ::  reject traversal, extra segments, wrong prefix, bad chars, empty, overlength
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs 'boards/')))
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs 'boards/..')))
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs 'boards/.')))
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs 'boards/../secret')))
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs 'boards/a/b')))
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs '/boards/ok')))
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs 'notes/ok')))
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs 'boards/Upper')))
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs 'boards/-dash')))
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs 'boards/has space')))
    (expect-eq !>(`(unit path)`~) !>((parse-board-path:rs (crip (weld "boards/" (reap 65 'a'))))))
  ==
::
::  5. JSON wire codecs & outbox
::
++  test-decode-sheet-intents
  =/  j-snap=json
    %-  need  %-  de:json:html
    '{"type":"sheets-snapshot","at":1700000000000,"sheets":[{"sheetId":"0v1.abc","page":"boards/sprint-1","name":"Sprint 1","rev":3,"status":"active"},{"sheetId":"0v2.def","page":"boards/old","name":"Old","rev":9,"status":"archived"}]}'
  =/  j-create=json
    %-  need  %-  de:json:html
    '{"type":"create-sheet","at":1700000000001,"sheetId":"0v1.abc","page":"boards/sprint-2","name":"Sprint 2","headers":["ID","Ready","Status","Project","Title","Spec","Priority","Notes"]}'
  =/  j-patch=json
    %-  need  %-  de:json:html
    '{"type":"patch-sheet","at":1700000000002,"sheetId":"0v1.abc","page":"boards/sprint-1","baseRev":14,"patches":[{"row":2,"cells":{"ID":"K-4f9a","Status":"Working","Notes":"ok"}}]}'
  =/  j-sync=json
    %-  need  %-  de:json:html
    '{"type":"sync-request","at":1700000000003,"sheetId":"0v1.abc","page":"boards/sprint-1"}'
  =/  j-unwatch=json
    %-  need  %-  de:json:html
    '{"type":"unwatch-sheet","at":1700000000004,"sheetId":"0v1.abc","page":"boards/sprint-1"}'
  =/  s1  (de-sheet-intent:rs j-snap)
  =/  s2  (de-sheet-intent:rs j-create)
  =/  s3  (de-sheet-intent:rs j-patch)
  =/  s4  (de-sheet-intent:rs j-sync)
  =/  s5  (de-sheet-intent:rs j-unwatch)
  ?>  ?=([~ %sheets-snapshot *] s1)
  ?>  ?=([~ %create-sheet *] s2)
  ?>  ?=([~ %patch-sheet *] s3)
  ?>  ?=([~ %sync-request *] s4)
  ?>  ?=([~ %unwatch-sheet *] s5)
  =/  wm=(map path @t)  (snapshot-to-watches:rs sheets.u.s1)
  ;:  weld
    ::  archived sheet excluded from watch map
    (expect-eq !>((~(gas by *(map path @t)) ~[[/boards/sprint-1 '0v1.abc']])) !>(wm))
    (expect-eq !>('Sprint 2') !>(name.u.s2))
    (expect-eq !>(8) !>((lent headers.u.s2)))
    (expect-eq !>(14) !>(base.u.s3))
    (expect-eq !>(1) !>((lent patches.u.s3)))
    (expect-eq !>(2) !>(row:(snag 0 patches.u.s3)))
    (expect-eq !>(`'K-4f9a') !>((~(get by cells:(snag 0 patches.u.s3)) 'ID')))
    (expect-eq !>('boards/sprint-1') !>(page.u.s4))
    (expect-eq !>('boards/sprint-1') !>(page.u.s5))
  ==
++  test-encode-bridge-messages
  =/  r=board-row:rs  [2 'K-4f9a' 'yes' 'Working' 'reins' 'Title' 'Spec' 'high' 'Note']
  =/  c=tape  (trip (en:json:html (en-bridge-created:rs '0v1' 'boards/a' 0)))
  =/  e=tape  (trip (en:json:html (en-bridge-error:rs '0v1' 'bad path')))
  =/  rj=tape  (trip (en:json:html (en-bridge-rows:rs '0v1' 5 ~[r])))
  =/  p=tape   (trip (en:json:html (en-bridge-patched:rs '0v1' 6)))
  =/  st=tape  (trip (en:json:html (en-bridge-stale:rs '0v1' 7 ~[r])))
  ;:  weld
    (yes (has "\"bridge\":\"created\"" c))
    (yes (has "\"sheetId\":\"0v1\"" c))
    (yes (has "\"page\":\"boards/a\"" c))
    (yes (has "\"rev\":0" c))
    (yes (has "\"bridge\":\"error\"" e))
    (yes (has "\"detail\":\"bad path\"" e))
    (yes (has "\"bridge\":\"rows\"" rj))
    (yes (has "\"rev\":5" rj))
    (yes (has "\"row\":2" rj))
    (yes (has "\"id\":\"K-4f9a\"" rj))
    (yes (has "\"ready\":\"yes\"" rj))
    (yes (has "\"status\":\"Working\"" rj))
    (yes (has "\"project\":\"reins\"" rj))
    (yes (has "\"title\":\"Title\"" rj))
    (yes (has "\"spec\":\"Spec\"" rj))
    (yes (has "\"priority\":\"high\"" rj))
    (yes (has "\"notes\":\"Note\"" rj))
    (yes (has "\"bridge\":\"patched\"" p))
    (yes (has "\"rev\":6" p))
    (yes (has "\"bridge\":\"stale\"" st))
    (yes (has "\"rev\":7" st))
  ==
++  test-outbox-order-and-cap
  =/  ob=outbox:rs  *outbox:rs
  =.  ob  (outbox-push:rs ob s+'a')
  =.  ob  (outbox-push:rs ob s+'b')
  =.  ob  (outbox-push:rs ob s+'c')
  =/  got  (outbox-since:rs ob 1)
  ::  pruning delivered items removes id <= sent while preserving seq
  =/  pr=outbox:rs  (outbox-prune:rs ob 2)
  =/  pp=outbox:rs  (outbox-push-pruned:rs ob 2 s+'d')
  ::  clamping sent > seq.ob (e.g. after outbox reset) preserves all items
  =/  cl-pr=outbox:rs  (outbox-prune:rs ob 99)
  =/  cl-pp=outbox:rs  (outbox-push-pruned:rs ob 99 s+'e')
  =/  cl-sn  (outbox-since:rs ob 99)
  ::  verify cap > 64 and pushing past outbox-cap retains newest outbox-cap entries
  =/  n=@ud  (add 20 outbox-cap:rs)
  =/  big=outbox:rs  *outbox:rs
  =/  i=@ud  0
  =.  big
    |-  ^-  outbox:rs
    ?:  =(n i)  big
    $(i +(i), big (outbox-push:rs big (numb:enjs:format i)))
  ;:  weld
    (expect-eq !>(3) !>(seq.ob))
    (expect-eq !>(~[[2 s+'b'] [3 s+'c']]) !>(got))
    (expect-eq !>(3) !>(seq.pr))
    (expect-eq !>(~[[3 s+'c']]) !>(items.pr))
    (expect-eq !>(4) !>(seq.pp))
    (expect-eq !>(~[[3 s+'c'] [4 s+'d']]) !>((outbox-since:rs pp 2)))
    (expect-eq !>(items.ob) !>(items.cl-pr))
    (expect-eq !>(4) !>(seq.cl-pp))
    (expect-eq !>(4) !>((lent items.cl-pp)))
    (expect-eq !>(~[[1 s+'a'] [2 s+'b'] [3 s+'c']]) !>(cl-sn))
    (expect-eq !>(n) !>(seq.big))
    (yes (gth outbox-cap:rs 64))
    (expect-eq !>(outbox-cap:rs) !>((lent items.big)))
    (expect-eq !>(21) !>(id:(snag 0 (outbox-since:rs big 0))))
    (expect-eq !>(n) !>(id:(rear (outbox-since:rs big 0))))
  ==
++  test-second-tab-board-and-missing-notes-col
  ::  Board is the 2nd worksheet (after Overview) and lacks Ready/Spec/Notes:
  ::  patch-board-fods still writes ID/Status and silently skips missing Notes,
  ::  while read-board-rows refuses because required headers are missing.
  =/  xml=@t
    %-  crip
    ;:  weld
      "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
      "<office:document xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:mimetype=\"application/vnd.oasis.opendocument.spreadsheet\">"
      "<office:body><office:spreadsheet>"
      "<table:table table:name=\"Overview\"><table:table-row><table:table-cell office:value-type=\"string\"><text:p>Intro</text:p></table:table-cell></table:table-row></table:table>"
      "<table:table table:name=\"Board\">"
      "<table:table-row>"
      "<table:table-cell office:value-type=\"string\"><text:p>Title</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>ID</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Status</text:p></table:table-cell>"
      "</table:table-row>"
      "<table:table-row>"
      "<table:table-cell office:value-type=\"string\"><text:p>Only title</text:p></table:table-cell>"
      "<table:table-cell/>"
      "<table:table-cell/>"
      "</table:table-row>"
      "</table:table>"
      "</office:spreadsheet></office:body></office:document>"
    ==
  =/  pr
    %+  patch-board-fods:rs  xml
    ~[[2 (~(gas by *(map @t @t)) ~[['ID' 'K-9a01'] ['Status' 'Parked'] ['Notes' 'ignored because no Notes col']])]]
  ?>  ?=(%& -.pr)
  =/  rr  (read-board-rows:rs p.pr)
  =/  ot=tape  (trip p.pr)
  ;:  weld
    (yes (has "<table:table table:name=\"Overview\"><table:table-row><table:table-cell office:value-type=\"string\"><text:p>Intro</text:p></table:table-cell></table:table-row></table:table>" ot))
    ::  no xmlns:calcext in doc -> patcher must NOT introduce calcext:value-type
    (no (has "calcext:" ot))
    (yes (has "<text:p>K-9a01</text:p>" ot))
    (yes (has "<text:p>Parked</text:p>" ot))
    ::  reader rejects sheet missing required headers (Ready/Spec/Notes)
    (yes ?=(%| -.rr))
    (yes (has "missing required header:" (trip ?:(?=(%| -.rr) p.rr ''))))
  ==
++  test-missing-required-headers-error
  =/  mk
    |=  hdrs=(list tape)
    ^-  @t
    =/  cells=tape
      %-  zing
      %+  turn  hdrs
      |=(h=tape :(weld "<table:table-cell office:value-type=\"string\"><text:p>" h "</text:p></table:table-cell>"))
    %-  crip
    ;:  weld
      "<?xml version=\"1.0\"?><office:document xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:mimetype=\"application/vnd.oasis.opendocument.spreadsheet\"><office:body><office:spreadsheet><table:table table:name=\"Board\">"
      "<table:table-row>"
      cells
      "</table:table-row>"
      "<table:table-row><table:table-cell office:value-type=\"string\"><text:p>K-1</text:p></table:table-cell></table:table-row>"
      "</table:table></office:spreadsheet></office:body></office:document>"
    ==
  =/  r-noid    (read-board-rows:rs (mk ~["Ready" "Status" "Title" "Spec" "Notes"]))
  =/  r-nordy   (read-board-rows:rs (mk ~["ID" "Status" "Title" "Spec" "Notes"]))
  =/  r-nosts   (read-board-rows:rs (mk ~["ID" "Ready" "Title" "Spec" "Notes"]))
  =/  r-nottl   (read-board-rows:rs (mk ~["ID" "Ready" "Status" "Spec" "Notes"]))
  =/  r-nospc   (read-board-rows:rs (mk ~["ID" "Ready" "Status" "Title" "Notes"]))
  =/  r-nonts   (read-board-rows:rs (mk ~["ID" "Ready" "Status" "Title" "Spec"]))
  ::  row inserted above Row 1 pushes headers to Row 2
  =/  shifted=@t
    '<?xml version="1.0"?><office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:mimetype="application/vnd.oasis.opendocument.spreadsheet"><office:body><office:spreadsheet><table:table table:name="Board"><table:table-row><table:table-cell office:value-type="string"><text:p>Banner</text:p></table:table-cell></table:table-row><table:table-row><table:table-cell office:value-type="string"><text:p>ID</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Ready</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Status</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Title</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Spec</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Notes</text:p></table:table-cell></table:table-row></table:table></office:spreadsheet></office:body></office:document>'
  =/  r-shift   (read-board-rows:rs shifted)
  ::  all 6 required headers (without optional Project/Priority) succeeds
  =/  r-ok      (read-board-rows:rs (mk ~["ID" "Ready" "Status" "Title" "Spec" "Notes"]))
  ;:  weld
    (expect-eq !>([%| 'missing required header: ID']) !>(r-noid))
    (expect-eq !>([%| 'missing required header: Ready']) !>(r-nordy))
    (expect-eq !>([%| 'missing required header: Status']) !>(r-nosts))
    (expect-eq !>([%| 'missing required header: Title']) !>(r-nottl))
    (expect-eq !>([%| 'missing required header: Spec']) !>(r-nospc))
    (expect-eq !>([%| 'missing required header: Notes']) !>(r-nonts))
    (expect-eq !>([%| 'missing required header: ID']) !>(r-shift))
    (yes ?=(%& -.r-ok))
  ==
++  test-row-cap-error-and-exact-limit
  =/  mk-n
    |=  n=@ud
    ^-  @t
    %-  crip
    ;:  weld
      "<?xml version=\"1.0\"?><office:document xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:mimetype=\"application/vnd.oasis.opendocument.spreadsheet\"><office:body><office:spreadsheet><table:table table:name=\"Board\">"
      "<table:table-row>"
      "<table:table-cell office:value-type=\"string\"><text:p>ID</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Ready</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Status</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Title</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Spec</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Notes</text:p></table:table-cell>"
      "</table:table-row>"
      "<table:table-row table:number-rows-repeated=\""
      (a-co:co n)
      "\">"
      "<table:table-cell table:number-columns-repeated=\"3\"/>"
      "<table:table-cell office:value-type=\"string\"><text:p>Task</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Do it</text:p></table:table-cell>"
      "</table:table-row>"
      "<table:table-row table:number-rows-repeated=\"1046575\"><table:table-cell table:number-columns-repeated=\"6\"/></table:table-row>"
      "</table:table></office:spreadsheet></office:body></office:document>"
    ==
  =/  r-over  (read-board-rows:rs (mk-n 2.001))
  =/  r-ok    (read-board-rows:rs (mk-n 2.000))
  ?>  ?=(%& -.r-ok)
  ;:  weld
    (expect-eq !>([%| 'sheet exceeds 2000 row limit']) !>(r-over))
    (expect-eq !>(2.000) !>((lent p.r-ok)))
  ==
++  test-id-cell-patch-strict-errors
  ::  1. Covered/merged ID cell must return error (not silent patched)
  =/  cov-xml=@t
    %-  crip
    ;:  weld
      "<?xml version=\"1.0\"?><office:document xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:mimetype=\"application/vnd.oasis.opendocument.spreadsheet\"><office:body><office:spreadsheet><table:table table:name=\"Board\">"
      "<table:table-row>"
      "<table:table-cell office:value-type=\"string\"><text:p>ID</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Ready</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Status</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Title</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Spec</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Notes</text:p></table:table-cell>"
      "</table:table-row>"
      "<table:table-row>"
      "<table:covered-table-cell/>"
      "<table:table-cell office:value-type=\"string\"><text:p>yes</text:p></table:table-cell>"
      "<table:table-cell/>"
      "<table:table-cell office:value-type=\"string\"><text:p>Merged row</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Spec</text:p></table:table-cell>"
      "<table:covered-table-cell/>"
      "</table:table-row>"
      "</table:table></office:spreadsheet></office:body></office:document>"
    ==
  =/  p-cov-id
    (patch-board-fods:rs cov-xml ~[[2 (~(gas by *(map @t @t)) ~[['ID' 'K-1111']])]])
  ::  Covered Notes cell (without ID) still skips cleanly
  =/  p-cov-notes
    (patch-board-fods:rs cov-xml ~[[2 (~(gas by *(map @t @t)) ~[['Notes' 'hi']])]])
  ::  2. Missing ID column when patching ID must return error
  =/  noid-xml=@t
    '<?xml version="1.0"?><office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:mimetype="application/vnd.oasis.opendocument.spreadsheet"><office:body><office:spreadsheet><table:table table:name="Board"><table:table-row><table:table-cell office:value-type="string"><text:p>Title</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Status</text:p></table:table-cell></table:table-row><table:table-row><table:table-cell office:value-type="string"><text:p>Task</text:p></table:table-cell><table:table-cell/></table:table-row></table:table></office:spreadsheet></office:body></office:document>'
  =/  p-noid
    (patch-board-fods:rs noid-xml ~[[2 (~(gas by *(map @t @t)) ~[['ID' 'K-2222']])]])
  ::  3. Target row out of bounds when patching ID must return error
  =/  p-oob
    (patch-board-fods:rs cov-xml ~[[99 (~(gas by *(map @t @t)) ~[['ID' 'K-3333']])]])
  ;:  weld
    (expect-eq !>([%| 'cannot write ID cell at row 2: target cell is covered or merged']) !>(p-cov-id))
    (yes ?=(%& -.p-cov-notes))
    (expect-eq !>([%| 'cannot write ID cell at row 2: missing ID column']) !>(p-noid))
    (expect-eq !>([%| 'cannot write ID cell at row 99: target row not found']) !>(p-oob))
  ==
++  test-entity-heavy-attribute-linear-scan
  ::  M1 regression: 500 entities inside a single formula attribute must scan
  ::  in linear time (O(n)) and patch accurately without losing bytes.
  =/  ents=tape  (zing (reap 500 "&gt;&quot;"))
  =/  xml=@t
    %-  crip
    ;:  weld
      "<?xml version=\"1.0\"?><office:document xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:mimetype=\"application/vnd.oasis.opendocument.spreadsheet\"><office:body><office:spreadsheet><table:table table:name=\"Board\">"
      "<table:table-row>"
      "<table:table-cell office:value-type=\"string\"><text:p>ID</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Ready</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Status</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Title</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Spec</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Notes</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Formula</text:p></table:table-cell>"
      "</table:table-row>"
      "<table:table-row>"
      "<table:table-cell/>"
      "<table:table-cell office:value-type=\"string\"><text:p>yes</text:p></table:table-cell>"
      "<table:table-cell/>"
      "<table:table-cell office:value-type=\"string\"><text:p>Entity test</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Spec</text:p></table:table-cell>"
      "<table:table-cell/>"
      "<table:table-cell table:formula=\"of:="
      ents
      "\" office:value-type=\"string\"><text:p>x</text:p></table:table-cell>"
      "</table:table-row>"
      "</table:table></office:spreadsheet></office:body></office:document>"
    ==
  =/  pr  (patch-board-fods:rs xml ~[[2 (~(gas by *(map @t @t)) ~[['ID' 'K-e001'] ['Status' 'Working']])]])
  ?>  ?=(%& -.pr)
  =/  rr  (read-board-rows:rs p.pr)
  ?>  ?=(%& -.rr)
  ;:  weld
    (yes (has ents (trip p.pr)))
    (expect-eq !>(1) !>((lent p.rr)))
    (expect-eq !>('K-e001') !>(id:(snag 0 p.rr)))
    (expect-eq !>('Working') !>(status:(snag 0 p.rr)))
  ==
++  test-duplicate-board-sheets-first-wins
  ::  When two worksheets are named "Board", BOTH reader and patcher must pick
  ::  the FIRST exact match so headers and splice always agree.
  =/  xml=@t
    %-  crip
    ;:  weld
      "<?xml version=\"1.0\"?><office:document xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:mimetype=\"application/vnd.oasis.opendocument.spreadsheet\"><office:body><office:spreadsheet>"
      "<table:table table:name=\"Board\">"
      "<table:table-row>"
      "<table:table-cell office:value-type=\"string\"><text:p>ID</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Ready</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Status</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Title</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Spec</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>Notes</text:p></table:table-cell>"
      "</table:table-row>"
      "<table:table-row>"
      "<table:table-cell/>"
      "<table:table-cell office:value-type=\"string\"><text:p>yes</text:p></table:table-cell>"
      "<table:table-cell/>"
      "<table:table-cell office:value-type=\"string\"><text:p>First board task</text:p></table:table-cell>"
      "<table:table-cell office:value-type=\"string\"><text:p>First spec</text:p></table:table-cell>"
      "<table:table-cell/>"
      "</table:table-row>"
      "</table:table>"
      "<table:table table:name=\"Board\">"
      "<table:table-row><table:table-cell office:value-type=\"string\"><text:p>Decoy</text:p></table:table-cell></table:table-row>"
      "<table:table-row><table:table-cell office:value-type=\"string\"><text:p>Second board untouched</text:p></table:table-cell></table:table-row>"
      "</table:table>"
      "</office:spreadsheet></office:body></office:document>"
    ==
  =/  pr  (patch-board-fods:rs xml ~[[2 (~(gas by *(map @t @t)) ~[['ID' 'K-1st'] ['Status' 'Queued']])]])
  ?>  ?=(%& -.pr)
  =/  rr  (read-board-rows:rs p.pr)
  ?>  ?=(%& -.rr)
  ;:  weld
    (expect-eq !>(1) !>((lent p.rr)))
    (expect-eq !>('K-1st') !>(id:(snag 0 p.rr)))
    (expect-eq !>('Queued') !>(status:(snag 0 p.rr)))
    (expect-eq !>('First board task') !>(title:(snag 0 p.rr)))
    (yes (has "<text:p>Second board untouched</text:p>" (trip p.pr)))
  ==
++  test-c0-control-chars-stripped
  ::  M4: C0 bytes < 0x20 other than TAB(9)/LF(10)/CR(13) must be stripped
  ::  from template title, xml-esc, odf-line, and patched cell text.
  =/  ansi-title=@t  (crip ~['A' `@tD`27 '[' '3' '1' 'm' 'B' `@tD`7 'C'])
  =/  ansi-note=@t   (crip ~['o' 'k' `@tD`27 '[' '0' 'm' `@tD`0 `@tD`8 '\09' 'x' '\0a' 'y'])
  =/  tmpl=@t  (make-board-fods:rs ansi-title ~)
  =/  pr  (patch-board-fods:rs calc-fods ~[[2 (~(gas by *(map @t @t)) ~[['Notes' ansi-note]])]])
  ?>  ?=(%& -.pr)
  =/  rr  (read-board-rows:rs p.pr)
  ?>  ?=(%& -.rr)
  =/  no-bad-c0
    |=  t=tape
    ^-  ?
    %+  levy  t
    |=(c=@tD !(is-c0-bad:fs c))
  ;:  weld
    (yes (no-bad-c0 (trip tmpl)))
    (yes (no-bad-c0 (trip p.pr)))
    (yes (has "<dc:title>A[31mBC</dc:title>" (trip tmpl)))
    (expect-eq !>('ok[0m\09x\0ay') !>(notes:(snag 0 p.rr)))
  ==
++  test-mismatched-closing-tags-refused
  =/  bad1=@t
    '<?xml version="1.0"?><office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:mimetype="application/vnd.oasis.opendocument.spreadsheet"><office:body><office:spreadsheet><table:table table:name="Board"><table:table-row><table:table-cell office:value-type="string"><text:p>ID</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Ready</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Status</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Title</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Spec</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Notes</text:p></table:table-cell></table:table-row><table:table-row><table:table-cell><text:p>x</wrong:tag></table:table-cell></table:table-row></table:table></office:spreadsheet></office:body></office:document>'
  =/  r1  (patch-board-fods:rs bad1 ~[[2 (~(gas by *(map @t @t)) ~[['ID' 'K-bad']])]])
  =/  s1  (scan-spans:fs '<a><b></a></b>')
  =/  s2  (scan-spans:fs '<a><b></b>')
  ;:  weld
    (yes ?=(%| -.r1))
    (expect-eq !>([%| 'mismatched closing tag']) !>(s1))
    (expect-eq !>([%| 'unclosed xml tag']) !>(s2))
  ==
++  test-owned-guard-and-snapshot-filtering
  =/  snaps=(list sheet-snap-item:rs)
    :~  ['0v1.a' 'boards/live' 'Live' 1 'active']
        ['0v2.b' 'boards/pending' 'Pending' 0 'creating']
        ['0v3.c' 'boards/broken' 'Broken' 0 'error']
        ['0v4.d' 'boards/old' 'Old' 5 'archived']
        ['0v5.e' 'boards/unowned' 'Unowned' 2 'active']
    ==
  =/  raw-w=(map path @t)  (snapshot-to-watches:rs snaps)
  =/  owned=(map @t @t)
    %-  ~(gas by *(map @t @t))
    ~[['boards/live' '0v1.a'] ['boards/broken' '0v3.c'] ['boards/archived-owned' '0v9.z']]
  =/  filt=(map path @t)  (filter-owned-watches:rs owned raw-w)
  =/  ws=watch-state:rs  [0v0 filt owned]
  ;:  weld
    ::  snapshot-to-watches drops only archived (keeping active and error)
    (expect-eq !>(4) !>(~(wyt by raw-w)))
    (yes (~(has by raw-w) /boards/live))
    (yes (~(has by raw-w) /boards/pending))
    (yes (~(has by raw-w) /boards/broken))
    (no (~(has by raw-w) /boards/old))
    ::  filter-owned-watches keeps owned active + error, refuses unowned/uncreated
    (expect-eq !>((~(gas by *(map path @t)) ~[[/boards/live '0v1.a'] [/boards/broken '0v3.c']])) !>(filt))
    ::  is-owned-board & is-guarded-board (C3 agent-key guard)
    (expect-eq !>(`'0v1.a') !>((is-owned-board:rs ws /boards/live)))
    (expect-eq !>(`'0v9.z') !>((is-owned-board:rs ws /boards/archived-owned)))
    (expect-eq !>(~) !>((is-owned-board:rs ws /boards/unowned)))
    (yes (is-guarded-board:rs ws /boards/live))
    (yes (is-guarded-board:rs ws /boards/archived-owned))
    (no (is-guarded-board:rs ws /boards/unowned))
    (no (is-guarded-board:rs ws /notes/live))
    ::  idempotent create vs pre-existing page collision (M2/M3)
    (expect-eq !>(%idempotent) !>((create-on-existing:rs ws 'boards/live' '0v1.a')))
    (expect-eq !>(%conflict) !>((create-on-existing:rs ws 'boards/live' '0v9.other')))
    (expect-eq !>(%conflict) !>((create-on-existing:rs ws 'boards/unowned' '0v5.e')))
  ==
++  test-decode-sheet-batch
  =/  j-batch=json
    %-  need  %-  de:json:html
    '{"type":"batch","at":1700000000099,"items":[{"type":"sync-request","sheetId":"0v1.aaa","page":"boards/alpha"},{"type":"patch-sheet","sheetId":"0v2.bbb","page":"boards/beta","baseRev":4,"patches":[{"row":2,"cells":{"Status":"Done"}}]},{"type":"unwatch-sheet","sheetId":"0v3.ccc","page":"boards/gamma"}]}'
  =/  j-single=json
    %-  need  %-  de:json:html
    '{"type":"sync-request","at":1700000000100,"sheetId":"0v1.aaa","page":"boards/alpha"}'
  =/  j-empty=json
    %-  need  %-  de:json:html
    '{"type":"batch","at":1700000000101,"items":[]}'
  =/  b=(list sheet-intent:rs)  (de-sheet-intents:rs j-batch)
  =/  s=(list sheet-intent:rs)  (de-sheet-intents:rs j-single)
  =/  e=(list sheet-intent:rs)  (de-sheet-intents:rs j-empty)
  =/  p1=sheet-intent:rs  (snag 1 b)
  ;:  weld
    (expect-eq !>(3) !>((lent b)))
    (expect-eq !>(`sheet-intent:rs`[%sync-request '0v1.aaa' 'boards/alpha']) !>((snag 0 b)))
    (expect-eq !>(%patch-sheet) !>(-.p1))
    (expect-eq !>(`sheet-intent:rs`[%unwatch-sheet '0v3.ccc' 'boards/gamma']) !>((snag 2 b)))
    (expect-eq !>(1) !>((lent s)))
    (expect-eq !>(`sheet-intent:rs`[%sync-request '0v1.aaa' 'boards/alpha']) !>((snag 0 s)))
    (expect-eq !>(~) !>(e))
  ==
--
