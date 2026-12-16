::  Unit tests for /lib/lattice-orrery (pure orrery read-side helpers).
::
/+  *test, lo=lattice-orrery, gj=lattice-geojson
|%
++  test-rewrite-id
  %+  expect-eq  !>("[[situation/x]]")
  !>((brief-link-rewrite:lo "[situation/x]"))
++  test-rewrite-skips-tag
  %+  expect-eq  !>("[tag] [a1]")
  !>((brief-link-rewrite:lo "[tag] [a1]"))
++  test-rewrite-mixed
  %+  expect-eq  !>("see [[person/sarah]] and [tag] on [[situation/x]].")
  !>((brief-link-rewrite:lo "see [person/sarah] and [tag] on [situation/x]."))
++  test-rewrite-no-double
  %+  expect-eq  !>("[[situation/x]] [t](a/b)")
  !>((brief-link-rewrite:lo "[[situation/x]] [t](a/b)"))
++  test-journal-body
  %+  expect-eq  !>('# Brief, 2026.10.19\0a\0asee [[situation/x]]')
  !>((journal-body:lo "Brief" '2026.10.19' 'see [situation/x]'))
++  test-fresh-yes
  %+  expect-eq  !>(&)
  !>((fresh-world:lo '2026-10-19T10:00:00Z' ~2026.10.19..12.00.00 ~d1))
++  test-fresh-no
  %+  expect-eq  !>(|)
  !>((fresh-world:lo '2026-10-17T10:00:00Z' ~2026.10.19..12.00.00 ~d1))
++  test-fresh-skew
  %+  expect-eq  !>(&)
  !>((fresh-world:lo '2026-10-19T13:00:00Z' ~2026.10.19..12.00.00 ~d1))
++  test-fresh-malformed
  %+  expect-eq  !>(|)
  !>((fresh-world:lo 'garbage' ~2026.10.19..12.00.00 ~d1))
::  journal-fold: a new brief folded into a page the owner edited. All
::  owner text stays; only [T<n>] lines move.
++  test-fold-keeps-tick
  %+  expect-eq
    !>('# Brief, d\0a\0a- [x] Call Sam [T1]\0a- [ ] Ship it [T2]')
  !>  %+  journal-fold:lo
    '# Brief, d\0a\0a- [x] Call Sam [T1]\0a- [ ] Ship it [T2]'
  '# Brief, d\0a\0a- [ ] Call Sam [T1]\0a- [ ] Ship it [T2]'
++  test-fold-capital-x
  %+  expect-eq  !>('- [x] a [T3]')
  !>((journal-fold:lo '- [X] a [T3]' '- [ ] a [T3]'))
++  test-fold-new-text-drops-tick
  ::  a remade brief gave T1 to another task: its line, unticked
  %+  expect-eq  !>('- [ ] Other task [T1]')
  !>((journal-fold:lo '- [x] Call Sam [T1]' '- [ ] Other task [T1]'))
++  test-fold-orrery-done-stays
  %+  expect-eq  !>('- [x] a [T1]')
  !>((journal-fold:lo '- [ ] a [T1]' '- [x] a [T1]'))
++  test-fold-crlf
  ;:  weld
    (expect-eq !>('- [x] a [T1]\0a') !>((journal-fold:lo '- [x] a [T1]\0d\0a' '- [ ] a [T1]')))
    (expect-eq !>('- [x] a [T1]') !>((journal-fold:lo '- [x] a [T1]' '- [ ] a [T1]\0d')))
  ==
++  test-fold-quoted-and-numbered
  %+  expect-eq  !>('> 1. [x] a [T4]')
  !>((journal-fold:lo '> 1. [x] a [T4]' '> 1. [ ] a [T4]'))
::  the owner's own lines, headings and notes all stay, wherever they are
++  test-fold-keeps-owner-text
  %+  expect-eq
    !>('# My day\0a\0amy edit\0a- [x] a [T1]\0aplain owner line\0a\0a## Notes\0a\0acalled at 3')
  !>  %+  journal-fold:lo
    '# My day\0a\0amy edit\0a- [x] a [T1]\0aplain owner line\0a\0a## Notes\0a\0acalled at 3'
  '# Brief\0a\0afresh text\0a- [ ] a [T1]'
::  a tag the page lacks goes in before its Notes heading, any level or case
++  test-fold-new-tag-before-notes
  ;:  weld
    %+  expect-eq  !>('- [ ] a [T1]\0a- [ ] b [T2]\0a### notes \0amine')
    !>((journal-fold:lo '- [ ] a [T1]\0a### notes \0amine' '- [ ] a [T1]\0a- [ ] b [T2]'))
    %+  expect-eq  !>('x\0a- [ ] b [T2]\0a# NOTES\0amine')
    !>((journal-fold:lo 'x\0a# NOTES\0amine' '- [ ] b [T2]'))
    ::  no heading: at the end
    %+  expect-eq  !>('x\0a- [ ] b [T2]')
    !>((journal-fold:lo 'x' '- [ ] b [T2]'))
  ==
::  a tag the brief no longer has keeps the owner's line
++  test-fold-dropped-tag-kept
  %+  expect-eq  !>('- [x] a [T1]\0a- [ ] b [T2]')
  !>((journal-fold:lo '- [x] a [T1]' '- [ ] b [T2]'))
++  test-notes-head
  ;:  weld
    (expect-eq !>(&) !>((notes-head:lo "## Notes")))
    (expect-eq !>(&) !>((notes-head:lo "### NOTES  ")))
    (expect-eq !>(&) !>((notes-head:lo "  # notes")))
    (expect-eq !>(|) !>((notes-head:lo "##Notes")))
    (expect-eq !>(|) !>((notes-head:lo "####### Notes")))
    (expect-eq !>(|) !>((notes-head:lo "## Notes on x")))
  ==
++  test-tag-of
  ;:  weld
    (expect-eq !>(`"T12") !>((tag-of:lo "- [ ] a [T12] [T3]")))
    (expect-eq !>(~) !>((tag-of:lo "a [T] [Tx]")))
    (expect-eq !>(`"T3") !>((tag-of:lo "[T] [T3]")))
    (expect-eq !>(`"S-a4f2") !>((tag-of:lo "- [ ] **reins** [S-a4f2]")))
    (expect-eq !>(`"S-a4f2") !>((tag-of:lo "- [ ] **reins** [S-A4F2]")))
    (expect-eq !>(`"S-a4f2b9") !>((tag-of:lo "x [S-a4f2b9]")))
    (expect-eq !>(`"S-b91c") !>((tag-of:lo "[S-xyz] [S-b91c]")))
    (expect-eq !>(~) !>((tag-of:lo "a [S-] [S-abc] [S-zzzz] [S-a4f2g]")))
  ==
++  test-task-at
  ;:  weld
    (expect-eq !>(`3) !>((task-at:lo "- [ ] a")))
    (expect-eq !>(`5) !>((task-at:lo "> * [x] a")))
    (expect-eq !>(`5) !>((task-at:lo "12) [ ] a")))
    (expect-eq !>(~) !>((task-at:lo "- [ ]")))
    (expect-eq !>(~) !>((task-at:lo "-[ ] a")))
    (expect-eq !>(~) !>((task-at:lo "- [y] a")))
    (expect-eq !>(~) !>((task-at:lo "text [ ] a")))
  ==
++  test-has-tag
  ;:  weld
    (expect-eq !>(&) !>((has-tag:lo "a [T12]")))
    (expect-eq !>(|) !>((has-tag:lo "a [T]")))
    (expect-eq !>(|) !>((has-tag:lo "a [Tx]")))
    (expect-eq !>(&) !>((has-tag:lo "a [S-a4f2]")))
    (expect-eq !>(|) !>((has-tag:lo "a [S-abc]")))
  ==
++  test-rewrite-keeps-s-tag
  %+  expect-eq
    !>("- [ ] **lattice: folder ACLs** (`feat/folder-acl`, active) [S-b91c]")
  !>((brief-link-rewrite:lo "- [ ] **lattice: folder ACLs** (`feat/folder-acl`, active) [S-b91c]"))
++  test-active-head
  ;:  weld
    (expect-eq !>(&) !>((active-head:lo "## Active Work")))
    (expect-eq !>(&) !>((active-head:lo "### ACTIVE WORK  ")))
    (expect-eq !>(&) !>((active-head:lo "  # active work")))
    (expect-eq !>(|) !>((active-head:lo "##Active Work")))
    (expect-eq !>(|) !>((active-head:lo "## Active Work Extra")))
  ==
::  Active Work fold: updates multi-line [S-xxxx] items, preserves owner
::  [x] ticks across metadata changes, keeps Orrery [x] auto-close, drops
::  removed [S-xxxx] items, preserves owner untagged tasks and notes, and
::  is idempotent on repeat folds.
++  test-fold-active-updates-multiline
  =/  own=@t
    %^  cat  3
      '# Brief, 2026-12-16\0a\0a## Active Work\0a'
    %^  cat  3
      '- [x] **reins: alerts** (`watchdog`, active) [S-a4f2]\0a  Old desc. Status: in progress.\0a'
    %^  cat  3
      '- [ ] **lattice: ACLs** (`feat/acl`, active) [S-b91c]\0a  Inheriting read grants.\0a'
    %^  cat  3
      '- [ ] **old: dropped** (`old`, cleared) [S-9999]\0a  Gone now.\0a'
    %^  cat  3
      '- [ ] look into backup cron\0a  check beast logs\0a'
    'my note inside active\0a\0a## Notes\0a\0acalled Sam at 3'
  =/  new=@t
    %^  cat  3
      '# Brief, 2026-12-16\0a\0a## Active Work\0a'
    %^  cat  3
      '- [ ] **reins: alerts** (`watchdog`, session cleared) [S-a4f2]\0a  Dead-man switch. Status: committed locally.\0a'
    %^  cat  3
      '- [x] **lattice: ACLs** (`feat/acl`, session cleared) [S-b91c]\0a  Inheriting read grants. Status: merged.\0a'
    '- [ ] **orrery: reader** (`feat/reins`, active) [S-c3d4]\0a  Hourly polling. Status: writing tests.\0a\0a## Notes\0a'
  =/  want=@t
    %^  cat  3
      '# Brief, 2026-12-16\0a\0a## Active Work\0a'
    %^  cat  3
      '- [x] **reins: alerts** (`watchdog`, session cleared) [S-a4f2]\0a  Dead-man switch. Status: committed locally.\0a'
    %^  cat  3
      '- [x] **lattice: ACLs** (`feat/acl`, session cleared) [S-b91c]\0a  Inheriting read grants. Status: merged.\0a'
    %^  cat  3
      '- [ ] **orrery: reader** (`feat/reins`, active) [S-c3d4]\0a  Hourly polling. Status: writing tests.\0a'
    %^  cat  3
      '- [ ] look into backup cron\0a  check beast logs\0a'
    'my note inside active\0a\0a## Notes\0a\0acalled Sam at 3'
  =/  r1=@t  (journal-fold:lo own new)
  =/  r2=@t  (journal-fold:lo r1 new)
  ;:  weld
    (expect-eq !>(want) !>(r1))
    (expect-eq !>(want) !>(r2))
  ==
::  Active Work missing on owner's page: inserted before Notes (or at end
::  when no Notes), idempotent on subsequent refreshes.
++  test-fold-active-inserts-before-notes
  =/  new=@t
    '# Brief\0a\0a## Active Work\0a- [ ] **reins: alerts** (`main`, active) [S-a4f2]\0a  Status: active.'
  =/  own1=@t  '# My day\0a\0a- [ ] Call Sam [T1]\0a\0a## Notes\0a\0amine'
  =/  want1=@t
    '# My day\0a\0a- [ ] Call Sam [T1]\0a\0a## Active Work\0a- [ ] **reins: alerts** (`main`, active) [S-a4f2]\0a  Status: active.\0a\0a## Notes\0a\0amine'
  =/  own2=@t  '- [ ] Call Sam [T1]\0a## Notes\0amine'
  =/  want2=@t
    '- [ ] Call Sam [T1]\0a\0a## Active Work\0a- [ ] **reins: alerts** (`main`, active) [S-a4f2]\0a  Status: active.\0a\0a## Notes\0amine'
  =/  own3=@t  '# My day\0a\0amy note\0a'
  =/  want3=@t
    '# My day\0a\0amy note\0a\0a## Active Work\0a- [ ] **reins: alerts** (`main`, active) [S-a4f2]\0a  Status: active.\0a'
  ;:  weld
    (expect-eq !>(want1) !>((journal-fold:lo own1 new)))
    (expect-eq !>(want1) !>((journal-fold:lo want1 new)))
    (expect-eq !>(want2) !>((journal-fold:lo own2 new)))
    (expect-eq !>(want2) !>((journal-fold:lo want2 new)))
    (expect-eq !>(want3) !>((journal-fold:lo own3 new)))
    (expect-eq !>(want3) !>((journal-fold:lo want3 new)))
  ==
::  new [T<n>] todos land before Active Work rather than inside it
++  test-fold-active-and-todos-together
  =/  own=@t
    '# Brief\0a\0a## Today\0a- [ ] Call Sam [T1]\0a\0a## Active Work\0a- [ ] **a** [S-a4f2]\0a  Status: old\0a\0a## Notes\0amine'
  =/  new=@t
    '# Brief\0a\0a## Today\0a- [ ] Call Sam [T1]\0a- [ ] Email Bob [T2]\0a\0a## Active Work\0a- [ ] **a** [S-a4f2]\0a  Status: new'
  =/  want=@t
    '# Brief\0a\0a## Today\0a- [ ] Call Sam [T1]\0a- [ ] Email Bob [T2]\0a\0a## Active Work\0a- [ ] **a** [S-a4f2]\0a  Status: new\0a\0a## Notes\0amine'
  ;:  weld
    (expect-eq !>(want) !>((journal-fold:lo own new)))
    (expect-eq !>(want) !>((journal-fold:lo want new)))
  ==
::  emptied Active Work clears managed [S-xxxx] items and keeps owner tasks;
::  a brief without Active Work leaves owner's Active Work alone.
++  test-fold-active-empty-and-absent
  =/  own=@t
    '## Active Work\0a- [ ] **a** [S-a4f2]\0a  Status: old\0a- [ ] owner task\0a\0a## Notes\0amine'
  =/  emptied=@t  '## Active Work\0a\0a## Notes\0a'
  =/  absent=@t   '# Brief\0a\0a- [ ] Call Sam [T1]'
  ;:  weld
    (expect-eq !>('## Active Work\0a- [ ] owner task\0a\0a## Notes\0amine') !>((journal-fold:lo own emptied)))
    (expect-eq !>('- [ ] Call Sam [T1]\0a## Active Work\0a- [ ] **a** [S-a4f2]\0a  Status: old\0a- [ ] owner task\0a\0a## Notes\0amine') !>((journal-fold:lo own absent)))
  ==
::  s-head-tag: only a task line ending in a space and [S-<4+hex>] is a
::  managed Active Work item head.
++  test-s-head-tag
  ;:  weld
    (expect-eq !>(`"S-a4f2") !>((s-head-tag:lo "- [ ] **reins** [S-a4f2]")))
    (expect-eq !>(`"S-a4f2") !>((s-head-tag:lo "- [X] **reins** [S-A4F2]  ")))
    (expect-eq !>(~) !>((s-head-tag:lo "  Blocked on [S-b91c].")))
    (expect-eq !>(~) !>((s-head-tag:lo "  Blocked on [S-b91c]")))
    (expect-eq !>(~) !>((s-head-tag:lo "- [ ] ask Bob about [S-a4f2] tomorrow")))
    (expect-eq !>(~) !>((s-head-tag:lo "- [ ] glued[S-a4f2]")))
    (expect-eq !>(~) !>((s-head-tag:lo "- [ ] short [S-abc]")))
  ==
::  prose mentioning [S-...] in a description line does not shadow the
::  real item; an owner task mentioning [S-...] in the middle stays and
::  ticking it does not tick the managed item.
++  test-fold-active-tag-in-prose-and-owner-task
  =/  own=@t
    %^  cat  3
      '## Active Work\0a'
    %^  cat  3
      '- [ ] **a** [S-a4f2]\0a  Blocked on [S-b91c].\0a'
    %^  cat  3
      '- [x] **b** [S-b91c]\0a  old b\0a'
    '- [x] ask Bob about [S-a4f2] tomorrow\0a\0a## Notes\0amine'
  =/  new=@t
    %^  cat  3
      '## Active Work\0a'
    %^  cat  3
      '- [ ] **a** [S-a4f2]\0a  Blocked on [S-b91c].\0a'
    '- [ ] **b** [S-b91c]\0a  new b'
  =/  want=@t
    %^  cat  3
      '## Active Work\0a'
    %^  cat  3
      '- [ ] **a** [S-a4f2]\0a  Blocked on [S-b91c].\0a'
    %^  cat  3
      '- [x] **b** [S-b91c]\0a  new b\0a'
    '- [x] ask Bob about [S-a4f2] tomorrow\0a\0a## Notes\0amine'
  =/  r1=@t  (journal-fold:lo own new)
  =/  r2=@t  (journal-fold:lo r1 new)
  ;:  weld
    (expect-eq !>(want) !>(r1))
    (expect-eq !>(want) !>(r2))
  ==
::  indented owner notes (at top of Active Work or as a second line under
::  a managed item) and owner paragraphs stay separated by a blank line
::  and survive repeated folds without being eaten as continuations.
++  test-fold-active-indented-owner-notes
  =/  own=@t
    %^  cat  3
      '## Active Work\0a  top indented note\0a'
    %^  cat  3
      '- [ ] **a** [S-a4f2]\0a  old desc\0a  my annotation under a\0a'
    'plain owner note\0a\0a## Notes\0amine'
  =/  new=@t
    '## Active Work\0a- [ ] **a** [S-a4f2]\0a  new desc'
  =/  want=@t
    %^  cat  3
      '## Active Work\0a- [ ] **a** [S-a4f2]\0a  new desc\0a\0a'
    '  top indented note\0a  my annotation under a\0aplain owner note\0a\0a## Notes\0amine'
  =/  r1=@t  (journal-fold:lo own new)
  =/  r2=@t  (journal-fold:lo r1 new)
  ;:  weld
    (expect-eq !>(want) !>(r1))
    (expect-eq !>(want) !>(r2))
  ==
::  uppercase [X] and uppercase hex [S-A4F2] inside Active Work match
::  and normalize to [x], idempotently across folds.
++  test-fold-active-uppercase-hex-and-x
  =/  own=@t  '## Active Work\0a- [X] **a** (`b1`, active) [S-A4F2]\0a  old\0a\0a## Schedule\0a10am sync'
  =/  new=@t  '## Active Work\0a- [ ] **a** (`b1`, cleared) [S-a4f2]\0a  new\0a\0a## Schedule\0aignored'
  =/  want=@t  '## Active Work\0a- [x] **a** (`b1`, cleared) [S-a4f2]\0a  new\0a\0a## Schedule\0a10am sync'
  =/  r1=@t  (journal-fold:lo own new)
  =/  r2=@t  (journal-fold:lo r1 new)
  ;:  weld
    (expect-eq !>(want) !>(r1))
    (expect-eq !>(want) !>(r2))
  ==
::  Active Work placed above Today: new [T<n>] still lands right after
::  existing [T<n>] lines inside Today.
++  test-fold-active-above-today
  =/  own=@t
    '# Brief\0a\0a## Active Work\0a- [ ] **a** [S-a4f2]\0a  old\0a\0a## Today\0a- [ ] Call Sam [T1]\0a\0a## Notes\0amine'
  =/  new=@t
    '# Brief\0a\0a## Active Work\0a- [ ] **a** [S-a4f2]\0a  new\0a\0a## Today\0a- [ ] Call Sam [T1]\0a- [ ] Email Bob [T2]'
  =/  want=@t
    '# Brief\0a\0a## Active Work\0a- [ ] **a** [S-a4f2]\0a  new\0a\0a## Today\0a- [ ] Call Sam [T1]\0a- [ ] Email Bob [T2]\0a\0a## Notes\0amine'
  ;:  weld
    (expect-eq !>(want) !>((journal-fold:lo own new)))
    (expect-eq !>(want) !>((journal-fold:lo want new)))
  ==
::  CRLF in Active Work on either side folds as LF and is idempotent
++  test-fold-active-crlf
  =/  own=@t  '## Active Work\0d\0a- [x] **a** [S-a4f2]\0d\0a  old\0d\0a\0d\0a## Notes\0d\0amine'
  =/  new=@t  '## Active Work\0d\0a- [ ] **a** (cleared) [S-a4f2]\0d\0a  new\0d\0a'
  =/  want=@t  '## Active Work\0a- [x] **a** (cleared) [S-a4f2]\0a  new\0a\0a## Notes\0amine'
  =/  r1=@t  (journal-fold:lo own new)
  ;:  weld
    (expect-eq !>(want) !>(r1))
    (expect-eq !>(want) !>((journal-fold:lo r1 new)))
  ==
::  journal-next: unedited pages rewrite whole with a stored hash; once
::  edited, refresh #1 folds and clears the hash so refresh #2 keeps
::  folding; when Orrery absorbs the edit (folded == fresh), the hash
::  re-arms; an existing page with last=~ also folds safely.
++  test-journal-next-multi-refresh
  =/  b0=@t  '# Brief, 2026-12-16\0a\0a## Active Work\0a- [ ] **a** (`m`, active) [S-a4f2]\0a  Status: s0'
  =/  b1=@t  '# Brief, 2026-12-16\0a\0a## Active Work\0a- [ ] **a** (`m`, active) [S-a4f2]\0a  Status: s1'
  =/  b2=@t  '# Brief, 2026-12-16\0a\0a## Active Work\0a- [ ] **a** (`m`, cleared) [S-a4f2]\0a  Status: s2\0a- [ ] **b** [S-b91c]\0a  Status: new'
  =/  b3=@t  '# Brief, 2026-12-16\0a\0a## Active Work\0a- [x] **a** (`m`, cleared) [S-a4f2]\0a  Status: done\0a- [ ] **b** [S-b91c]\0a  Status: testing'
  ::  initial write and unedited refresh take fresh whole and keep hash
  =/  s0  (journal-next:lo ~ ~ b0)
  =/  s1  (journal-next:lo hash.s0 `body.s0 b1)
  ::  owner ticks [S-a4f2], adds untagged task and ## Notes
  =/  edited=@t
    '# Brief, 2026-12-16\0a\0a## Active Work\0a- [x] **a** (`m`, active) [S-a4f2]\0a  Status: s1\0a- [ ] my queued item\0a\0a## Notes\0akeep this note'
  ::  refresh #1 folds and clears hash to ~
  =/  s2  (journal-next:lo hash.s1 `edited b2)
  ::  refresh #2 (owner made no further edits) MUST keep folding
  =/  s3  (journal-next:lo hash.s2 `body.s2 b3)
  ::  owner only ticked [S-a4f2]; once Orrery absorbs the tick (folded == fresh), hash re-arms
  =/  tick-only=@t  '# Brief, 2026-12-16\0a\0a## Active Work\0a- [x] **a** (`m`, active) [S-a4f2]\0a  Status: s1'
  =/  b-closed=@t   '# Brief, 2026-12-16\0a\0a## Active Work\0a- [x] **a** (`m`, cleared) [S-a4f2]\0a  Status: done'
  =/  sa  (journal-next:lo hash.s1 `tick-only b-closed)
  ::  existing page with last=~ folds instead of overwriting
  =/  sb  (journal-next:lo ~ `edited b2)
  =/  want2=@t
    '# Brief, 2026-12-16\0a\0a## Active Work\0a- [x] **a** (`m`, cleared) [S-a4f2]\0a  Status: s2\0a- [ ] **b** [S-b91c]\0a  Status: new\0a- [ ] my queued item\0a\0a## Notes\0akeep this note'
  =/  want3=@t
    '# Brief, 2026-12-16\0a\0a## Active Work\0a- [x] **a** (`m`, cleared) [S-a4f2]\0a  Status: done\0a- [ ] **b** [S-b91c]\0a  Status: testing\0a- [ ] my queued item\0a\0a## Notes\0akeep this note'
  ;:  weld
    (expect-eq !>(b0) !>(body.s0))
    (expect-eq !>(`(sham b0)) !>(hash.s0))
    (expect-eq !>(b1) !>(body.s1))
    (expect-eq !>(`(sham b1)) !>(hash.s1))
    (expect-eq !>(want2) !>(body.s2))
    (expect-eq !>(~) !>(hash.s2))
    (expect-eq !>(want3) !>(body.s3))
    (expect-eq !>(~) !>(hash.s3))
    (expect-eq !>(b-closed) !>(body.sa))
    (expect-eq !>(`(sham b-closed)) !>(hash.sa))
    (expect-eq !>(want2) !>(body.sb))
    (expect-eq !>(~) !>(hash.sb))
  ==
::  map-body: orrery's map.json as the orrery/map page body
++  map-head
  '{"type":"FeatureCollection","lattice":{"title":"Orrery","layers":["orrery/map-notes"]},"features":['
++  map-f1
  (need (de:json:html '{"type":"Feature","geometry":{"type":"Point","coordinates":[-73.98,40.75]},"properties":{"name":"Home","kind":"place","orrery":"place/home"}}'))
++  map-f2
  (need (de:json:html '{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[-73.99,40.74],[-73.97,40.74],[-73.97,40.76],[-73.99,40.74]]]},"properties":{"name":"Home","kind":"area","orrery":"place/home"}}'))
++  map-doc
  |=  fs=(list json)
  ^-  json
  (pairs:enjs:format ~[['type' s+'FeatureCollection'] ['features' a+fs]])
++  test-map-body-two
  %+  expect-eq
    !>  ^-  (unit @t)
    :-  ~
    %-  crip
    ;:  weld
      (trip map-head)  "\0a"
      (trip (en:json:html map-f1))  ",\0a"
      (trip (en:json:html map-f2))  "\0a]}\0a"
    ==
  !>((map-body:lo (map-doc ~[map-f1 map-f2])))
++  test-map-body-none
  %+  expect-eq
    !>  ^-  (unit @t)
    `'{"type":"FeatureCollection","lattice":{"title":"Orrery","layers":["orrery/map-notes"]},"features":[\0a]}\0a'
  !>((map-body:lo (map-doc ~)))
++  test-map-body-refuses
  ;:  weld
    (expect-eq !>(~) !>((map-body:lo s+'x')))
    (expect-eq !>(~) !>((map-body:lo a+~)))
    (expect-eq !>(~) !>((map-body:lo (pairs:enjs:format ~[['type' s+'FeatureCollection']]))))
    %+  expect-eq  !>(~)
    !>((map-body:lo (pairs:enjs:format ~[['type' s+'FeatureCollection'] ['features' s+'no']])))
    %+  expect-eq  !>(~)
    !>((map-body:lo (pairs:enjs:format ~[['type' s+'Feature'] ['features' a+~]])))
  ==
::  what the mirror writes is a map page lattice will save
++  test-map-body-checks
  ;:  weld
    (expect-eq !>(~) !>((gj-check:gj (need (map-body:lo (map-doc ~[map-f1 map-f2]))))))
    (expect-eq !>(~) !>((gj-check:gj (need (map-body:lo (map-doc ~))))))
    (expect-eq !>(~) !>((gj-check:gj notes-body:lo)))
  ==
++  test-notes-body
  %+  expect-eq
    !>('{"type":"FeatureCollection","lattice":{"title":"Orrery notes","layers":["orrery/map"]},"features":[\0a]}\0a')
  !>(notes-body:lo)
::  the map pass skips only when orrery's map.json is the version the
::  mirror last wrote from and the page is still what it wrote
++  map-src  'page source'
++  test-map-skip
  =/  doc=[@ud @da]  [7 ~2026.11.1]
  =/  rec  (map-rec:lo doc map-src)
  ;:  weld
    (expect-eq !>(&) !>((map-skip:lo `rec doc `map-src)))
    ::  orrery's map moved on
    (expect-eq !>(|) !>((map-skip:lo `rec [8 ~2026.11.2] `map-src)))
    (expect-eq !>(|) !>((map-skip:lo `rec [7 ~2026.11.2] `map-src)))
    ::  a hand edit, or no page
    (expect-eq !>(|) !>((map-skip:lo `rec doc `'edited')))
    (expect-eq !>(|) !>((map-skip:lo `rec doc ~)))
    ::  no record, or one the journal shape left without a hash
    (expect-eq !>(|) !>((map-skip:lo ~ doc `map-src)))
    (expect-eq !>(|) !>((map-skip:lo `[at.rec ~] doc `map-src)))
    (expect-eq !>(|) !>((map-skip:lo `['' hash.rec] doc `map-src)))
  ==
::  the record's key in journal-synced.json: a slash, so no journal
::  day or week-<day> can take it
++  test-map-key
  (expect-eq !>('orrery/map') !>(map-key:lo))
::  orrery keeps orrery/map while the mirror is live, and no other page
++  test-map-kept
  =/  why=(unit @t)  `'orrery keeps this page: draw on orrery/map-notes'
  ;:  weld
    (expect-eq !>(why) !>((map-kept:lo /orrery/map & &)))
    ::  no orrery, or a mirror that never wrote it: an ordinary page
    (expect-eq !>(~) !>((map-kept:lo /orrery/map | &)))
    (expect-eq !>(~) !>((map-kept:lo /orrery/map & |)))
    (expect-eq !>(~) !>((map-kept:lo /orrery/map-notes & &)))
    (expect-eq !>(~) !>((map-kept:lo /orrery & &)))
    (expect-eq !>(~) !>((map-kept:lo /orrery/map/x & &)))
  ==
::  a map lattice refuses is mirrored as a small map that says why
++  test-map-notice
  =/  b=@t  (map-notice:lo 'that map is over 4 MB')
  ;:  weld
    (expect-eq !>(~) !>((gj-check:gj b)))
    %+  expect-eq
      !>(`(unit @t)``'The map from orrery was too large to mirror: that map is over 4 MB')
    !>((gj-title:gj b))
    (expect-eq !>((map-doc ~)) !>((cut-lattice b)))
    ::  a reason that needs escaping stays one string
    (expect-eq !>(~) !>((gj-check:gj (map-notice:lo 'a "quoted" \\ reason'))))
  ==
::  the body with its lattice member taken out
++  cut-lattice
  |=  b=@t
  ^-  json
  =/  j=json  (need (de:json:html b))
  ?>  ?=([%o *] j)
  ?>  =(`[%a ~[s+'orrery/map-notes']] (biff (~(get by p.j) 'lattice') |=(l=json ?.(?=([%o *] l) ~ (~(get by p.l) 'layers')))))
  [%o (~(del by p.j) 'lattice')]
++  test-travel-token
  ;:  weld
    (expect-eq !>(`'pk.abc') !>((travel-token:lo (pairs:enjs:format ~[['enabled' b+&] ['token' s+'pk.abc']]))))
    ::  orrery with travel off still holds its token
    (expect-eq !>(`'pk.abc') !>((travel-token:lo (pairs:enjs:format ~[['enabled' b+|] ['token' s+'pk.abc']]))))
    (expect-eq !>(~) !>((travel-token:lo (pairs:enjs:format ~[['token' s+'']]))))
    (expect-eq !>(~) !>((travel-token:lo (pairs:enjs:format ~[['enabled' b+&]]))))
    (expect-eq !>(~) !>((travel-token:lo (pairs:enjs:format ~[['token' n+'1']]))))
    (expect-eq !>(~) !>((travel-token:lo s+'pk.abc')))
  ==
++  test-world-has-text
  ;:  weld
    (expect-eq !>(|) !>((world-has-text:lo ~)))
    (expect-eq !>(|) !>((world-has-text:lo `(need (de:json:html '{}')))))
    (expect-eq !>(|) !>((world-has-text:lo `(need (de:json:html '{"text":""}')))))
    (expect-eq !>(|) !>((world-has-text:lo `(need (de:json:html '{"text":123}')))))
    (expect-eq !>(&) !>((world-has-text:lo `(need (de:json:html '{"text":"today"}')))))
  ==
++  test-orrery-used
  ;:  weld
    ::  uninstalled is never used even if stale flags were set
    (expect-eq !>(|) !>((orrery-used:lo | & & & & & &)))
    ::  installed with no signals stays hidden
    (expect-eq !>(|) !>((orrery-used:lo & | | | | | |)))
    ::  any single signal marks orrery as used
    (expect-eq !>(&) !>((orrery-used:lo & & | | | | |)))
    (expect-eq !>(&) !>((orrery-used:lo & | & | | | |)))
    (expect-eq !>(&) !>((orrery-used:lo & | | & | | |)))
    (expect-eq !>(&) !>((orrery-used:lo & | | | & | |)))
    (expect-eq !>(&) !>((orrery-used:lo & | | | | & |)))
    (expect-eq !>(&) !>((orrery-used:lo & | | | | | &)))
  ==
++  test-orrery-status-json
  ;:  weld
    %+  expect-eq  !>('{"installed":false,"used":false}')
    !>((en:json:html (orrery-status-json:lo | &)))
    %+  expect-eq  !>('{"installed":true,"used":false}')
    !>((en:json:html (orrery-status-json:lo & |)))
    %+  expect-eq  !>('{"installed":true,"used":true}')
    !>((en:json:html (orrery-status-json:lo & &)))
  ==
--
