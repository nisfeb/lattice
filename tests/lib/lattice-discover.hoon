::  Unit tests for /lib/lattice-discover. Run with:
::    scripts/offline-tests.sh lattice-discover
::
/+  *test, *lattice-discover
|%
++  test-curated-catalog-nonempty
  ;:  weld
    (expect-eq !>('/apps/lattice/pub') !>(pub-href))
    (expect-eq !>(&) !>((gth (lent curated-creators) 0)))
    (expect-eq !>(&) !>((gth (lent curated-featured) 0)))
    (expect-eq !>(&) !>((gth (lent curated-categories) 0)))
  ==
++  test-norm-cat
  ;:  weld
    (expect-eq !>('') !>((norm-cat '')))
    (expect-eq !>('') !>((norm-cat 'all')))
    (expect-eq !>('') !>((norm-cat 'ALL')))
    (expect-eq !>('software') !>((norm-cat 'Software')))
    (expect-eq !>('guides') !>((norm-cat 'GUIDES')))
  ==
++  test-tokenize
  ;:  weld
    (expect-eq !>(~) !>((tokenize '')))
    (expect-eq !>(~) !>((tokenize '   !!!   ')))
    (expect-eq !>(~["~nisfeb" "lattice" "guide"]) !>((tokenize '  ~Nisfeb, Lattice/Guide! ')))
    (expect-eq !>(~["~ricsul-bilwyt" "notes"]) !>((tokenize '~ricsul-bilwyt notes')))
  ==
++  test-tokenize-bounds
  =/  many=@t  'a b c d e f g h i j k l m n o p q r s t'
  (expect-eq !>(max-query-terms) !>((lent (tokenize many))))
++  test-search-creators-by-name-and-ship
  =/  by-name  (search-creators curated-creators 'nisfeb' '')
  =/  by-ship  (search-creators curated-creators '~ricsul-bilwyt' '')
  =/  by-tag   (search-creators curated-creators 'auspex' '')
  =/  miss     (search-creators curated-creators 'nonexistent-xyz' '')
  ;:  weld
    (expect-eq !>(1) !>((lent by-name)))
    (expect-eq !>(~nisfeb) !>(ship.item:(snag 0 by-name)))
    (expect-eq !>(1) !>((lent by-ship)))
    (expect-eq !>(~ricsul-bilwyt) !>(ship.item:(snag 0 by-ship)))
    (expect-eq !>(1) !>((lent by-tag)))
    (expect-eq !>(~nisfeb) !>(ship.item:(snag 0 by-tag)))
    (expect-eq !>(0) !>((lent miss)))
  ==
++  test-search-featured-ranking-and-multi-term
  =/  talon   (search-featured curated-featured 'talon' '')
  =/  multi   (search-featured curated-featured 'signed mail' '')
  =/  cat-sw  (search-featured curated-featured '' 'software')
  =/  cat-ft  (search-featured curated-featured '' 'featured')
  =/  both    (search-featured curated-featured 'lattice' 'guides')
  ;:  weld
    (expect-eq !>(1) !>((lent talon)))
    (expect-eq !>('nisfeb-talon') !>(id.item:(snag 0 talon)))
    (expect-eq !>(1) !>((lent multi)))
    (expect-eq !>('nisfeb-auspex') !>(id.item:(snag 0 multi)))
    (expect-eq !>(&) !>((gte (lent cat-sw) 3)))
    (expect-eq !>(&) !>((gte (lent cat-ft) 3)))
    (expect-eq !>(&) !>((gte (lent both) 1)))
    (expect-eq !>(&) !>((levy cat-sw |=([* f=featured-item] (cat-matches 'software' category.f media.f tags.f)))))
  ==
++  test-non-token-query-returns-empty
  =/  punct-c  (search-creators curated-creators '!!! ???' '')
  =/  punct-f  (search-featured curated-featured '!!! ???' '')
  =/  media-f  (search-featured curated-featured '' 'media')
  ;:  weld
    (expect-eq !>(0) !>((lent punct-c)))
    (expect-eq !>(0) !>((lent punct-f)))
    (expect-eq !>(0) !>((lent media-f)))
    (expect-eq !>(&) !>((cat-matches 'media' 'essays' 'audio' ~)))
    (expect-eq !>(&) !>((cat-matches 'media' 'essays' 'video' ~)))
    (expect-eq !>(|) !>((cat-matches 'media' 'essays' 'article' ~)))
  ==
++  test-search-empty-returns-all
  =/  all-c  (search-creators curated-creators '' 'all')
  =/  all-f  (search-featured curated-featured '' 'all')
  ;:  weld
    (expect-eq !>((lent curated-creators)) !>((lent all-c)))
    (expect-eq !>((lent curated-featured)) !>((lent all-f)))
  ==
++  test-discover-json-shape
  =/  j=json  (discover-json ~zod ~[~nisfeb] ~)
  =/  ok-obj=?  ?=([%o *] j)
  =/  has-our=?
    ?.  ?=([%o *] j)  |
    =([~ s+'~zod'] (~(get by p.j) 'our'))
  =/  has-creators=?
    ?.  ?=([%o *] j)  |
    ?=([~ %a *] (~(get by p.j) 'creators'))
  =/  has-featured=?
    ?.  ?=([%o *] j)  |
    ?=([~ %a *] (~(get by p.j) 'featured'))
  ;:  weld
    (expect-eq !>(&) !>(ok-obj))
    (expect-eq !>(&) !>(has-our))
    (expect-eq !>(&) !>(has-creators))
    (expect-eq !>(&) !>(has-featured))
  ==
++  test-search-curated-json-shape
  =/  j=json  (search-curated-json 'talon' 'software' ~ ~)
  =/  ok-q=?
    ?.  ?=([%o *] j)  |
    =([~ s+'talon'] (~(get by p.j) 'query'))
  =/  ok-cat=?
    ?.  ?=([%o *] j)  |
    =([~ s+'software'] (~(get by p.j) 'category'))
  ;:  weld
    (expect-eq !>(&) !>(ok-q))
    (expect-eq !>(&) !>(ok-cat))
  ==
++  test-non-ascii-tokenize
  =/  toks=(list tape)  (tokenize 'café résumé')
  ;:  weld
    (expect-eq !>(2) !>((lent toks)))
    (expect-eq !>(~["café" "résumé"]) !>(toks))
  ==
--
