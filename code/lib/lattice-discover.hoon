::  lattice-discover: curated creator directory and fast search for the
::  consumer-friendly Lattice publishing and reading front-end (/pub).
::
::  Pure library with no IO so it can be unit-tested offline through
::  scripts/offline-tests.sh lattice-discover.
::
|%
+$  creator
  $:  ship=@p
      name=@t
      handle=@t
      bio=@t
      category=@t
      accent=@t
      home=@t
      tags=(list @t)
  ==
+$  featured-item
  $:  id=@t
      ship=@p
      author=@t
      title=@t
      summary=@t
      url=@t
      clearweb=@t
      category=@t
      media=@t
      tags=(list @t)
  ==
++  pub-href  ^-(@t '/apps/lattice/pub')
++  max-query-bytes  ^-(@ud 256)
++  max-query-terms  ^-(@ud 12)
++  curated-categories
  ^-  (list @t)
  ~['all' 'featured' 'software' 'guides' 'essays' 'media' 'community']
++  curated-creators
  ^-  (list creator)
  :~  :*  ~nisfeb
          'Nisfeb'
          '~nisfeb'
          'Sovereign personal software: Lattice publishing, Talon chat and calls, and Auspex mail.'
          'software'
          '#4a7c59'
          'urb://~nisfeb/start'
          ~['lattice' 'talon' 'auspex' 'software' 'publishing' 'featured']
      ==
      :*  ~ricsul-bilwyt
          'Ricsul'
          '~ricsul-bilwyt'
          'Groundwire and Urbit engineering dispatches, system architecture notes, and release logs.'
          'guides'
          '#2f6f9f'
          'urb://~ricsul-bilwyt/index'
          ~['groundwire' 'urbit' 'engineering' 'guides' 'essays' 'featured']
      ==
  ==
++  curated-featured
  ^-  (list featured-item)
  :~  :*  'nisfeb-start'
          ~nisfeb
          'Nisfeb'
          'Welcome to Lattice: The internet you own'
          'How personal servers turn notes, posts, and publications into an open network you actually control.'
          'urb://~nisfeb/start'
          'https://lattice.nisfeb.com'
          'guides'
          'guide'
          ~['start' 'onboarding' 'lattice' 'sovereign' 'featured']
      ==
      :*  'nisfeb-lattice'
          ~nisfeb
          'Nisfeb'
          'Lattice, up close'
          'A walkthrough of publishing pages, sharing folders, following creators, and keeping AI memory on your own node.'
          'urb://~nisfeb/site/lattice/lattice'
          'https://lattice.nisfeb.com'
          'software'
          'article'
          ~['lattice' 'publishing' 'wiki' 'memory' 'featured']
      ==
      :*  'nisfeb-talon'
          ~nisfeb
          'Nisfeb'
          'Talon: Private chat and voice calls'
          'Messaging, voice, and video calls hosted directly on your own server across mobile and desktop.'
          'urb://~nisfeb/site/talon/index'
          ''
          'software'
          'article'
          ~['talon' 'chat' 'calls' 'messaging' 'mobile']
      ==
      :*  'nisfeb-auspex'
          ~nisfeb
          'Nisfeb'
          'Auspex: Signed peer-to-peer mail'
          'End-to-end signed correspondence between personal servers without handing your inbox to big tech.'
          'urb://~nisfeb/site/auspex/index'
          ''
          'software'
          'article'
          ~['auspex' 'mail' 'email' 'privacy']
      ==
      :*  'nisfeb-directory'
          ~nisfeb
          'Nisfeb'
          'Nisfeb Software Directory'
          'Browse the full collection of Groundwire and Urbit applications, guides, and project pages from ~nisfeb.'
          'urb://~nisfeb/site/index'
          ''
          'community'
          'guide'
          ~['directory' 'apps' 'community' 'ecosystem']
      ==
      :*  'ricsul-lattice'
          ~ricsul-bilwyt
          'Ricsul'
          'Lattice Architecture and Publishing Guide'
          'How published pages, remote reads, and live subscriptions work under the hood on Grubbery.'
          'urb://~ricsul-bilwyt/lattice'
          ''
          'guides'
          'guide'
          ~['architecture' 'grubbery' 'publishing' 'technical' 'featured']
      ==
      :*  'ricsul-home'
          ~ricsul-bilwyt
          'Ricsul'
          'Ricsul Dispatches and Notes'
          'Engineering notes, platform updates, and essays from the Groundwire production ship.'
          'urb://~ricsul-bilwyt/index'
          ''
          'essays'
          'article'
          ~['dispatches' 'essays' 'groundwire' 'notes']
      ==
  ==
::  +norm-cat: normalize a category filter; empty or 'all' means unfiltered.
++  norm-cat
  |=  cat=@t
  ^-  @t
  =/  c=@t  (crip (cass (trip (end [3 32] cat))))
  ?:  |(=(c '') =(c 'all'))  ''
  c
::  +is-word-char: letters, digits, tilde, hyphen, underscore, or UTF-8 non-ASCII byte.
++  is-word-char
  |=  c=@tD
  ^-  ?
  ?|  &((gte c 'a') (lte c 'z'))
      &((gte c '0') (lte c '9'))
      =(c '~')
      =(c '-')
      =(c '_')
      (gte c 0x80)
  ==
::  +tokenize: lowercase query into bounded list of non-empty terms.
++  tokenize
  |=  raw=@t
  ^-  (list tape)
  =/  s=tape  (cass (trip (end [3 max-query-bytes] raw)))
  =|  acc=(list tape)
  =|  cur=tape
  |-  ^-  (list tape)
  ?~  s
    =/  out=(list tape)
      (flop ?~(cur acc [(flop cur) acc]))
    (scag max-query-terms out)
  ?:  (is-word-char i.s)
    $(s t.s, cur [i.s cur])
  ?~  cur
    $(s t.s)
  $(s t.s, cur ~, acc [(flop cur) acc])
::  +starts-with: does `hay` begin with `nedl`?
++  starts-with
  |=  [nedl=tape hay=tape]
  ^-  ?
  ?~  nedl  &
  ?~  hay  |
  ?.  =(i.nedl i.hay)  |
  $(nedl t.nedl, hay t.hay)
::  +score-field: score one lowercase term against a field cord, scaled by weight.
++  score-field
  |=  [term=tape field=@t weight=@ud]
  ^-  @ud
  ?~  term  0
  =/  hay=tape  (cass (trip field))
  ?:  =(term hay)  (mul 4 weight)
  ?:  (starts-with term hay)  (mul 3 weight)
  ?:  ?=(^ (find term hay))  (mul 2 weight)
  0
::  +score-tags: best match score for one term across a tag list.
++  score-tags
  |=  [term=tape tags=(list @t) weight=@ud]
  ^-  @ud
  %+  roll  tags
  |=  [tg=@t best=@ud]
  (max best (score-field term tg weight))
::  +has-non-space: does `raw` contain any character above ASCII space?
++  has-non-space
  |=  raw=@t
  ^-  ?
  =/  s=tape  (trip (end [3 max-query-bytes] raw))
  |-  ^-  ?
  ?~  s  |
  ?:  (gth i.s ' ')  &
  $(s t.s)
::  +cat-matches: does an item with `cat`, `media`, and `tags` satisfy filter `want`?
++  cat-matches
  |=  [want=@t cat=@t media=@t tags=(list @t)]
  ^-  ?
  =/  w=@t  (norm-cat want)
  ?:  =('' w)  &
  ?:  =(w 'media')
    =/  m=@t  (crip (cass (trip media)))
    ?|  =(m 'audio')
        =(m 'video')
        =((crip (cass (trip cat))) 'media')
        (lien tags |=(tg=@t =((crip (cass (trip tg))) 'media')))
    ==
  ?:  =((crip (cass (trip cat))) w)  &
  %+  lien  tags
  |=(tg=@t =((crip (cass (trip tg))) w))
::  +score-creator: require every query term to match; return total score.
++  score-creator
  |=  [c=creator terms=(list tape)]
  ^-  @ud
  ?:  =(~ terms)  1
  =/  shp=@t  (scot %p ship.c)
  =|  total=@ud
  |-  ^-  @ud
  ?~  terms  total
  =/  s=@ud
    ;:  add
      (score-field i.terms name.c 10)
      (score-field i.terms handle.c 9)
      (score-field i.terms shp 9)
      (score-field i.terms category.c 5)
      (score-tags i.terms tags.c 6)
      (score-field i.terms bio.c 3)
      (score-field i.terms home.c 2)
    ==
  ?:  =(0 s)  0
  $(terms t.terms, total (add total s))
::  +score-featured: require every query term to match; return total score.
++  score-featured
  |=  [f=featured-item terms=(list tape)]
  ^-  @ud
  ?:  =(~ terms)  1
  =/  shp=@t  (scot %p ship.f)
  =|  total=@ud
  |-  ^-  @ud
  ?~  terms  total
  =/  s=@ud
    ;:  add
      (score-field i.terms title.f 10)
      (score-field i.terms author.f 7)
      (score-field i.terms shp 7)
      (score-field i.terms category.f 5)
      (score-field i.terms media.f 4)
      (score-tags i.terms tags.f 6)
      (score-field i.terms summary.f 3)
      (score-field i.terms url.f 2)
    ==
  ?:  =(0 s)  0
  $(terms t.terms, total (add total s))
::  +search-creators: filter and rank creators by category and query.
++  search-creators
  |=  [cs=(list creator) q=@t cat=@t]
  ^-  (list [score=@ud item=creator])
  =/  terms=(list tape)  (tokenize q)
  ?:  &((has-non-space q) =(~ terms))  ~
  =/  hits=(list [score=@ud item=creator])
    %+  murn  cs
    |=  c=creator
    ?.  (cat-matches cat category.c '' tags.c)  ~
    =/  sc=@ud  (score-creator c terms)
    ?:  =(0 sc)  ~
    `[sc c]
  %+  sort  hits
  |=  [a=[score=@ud item=creator] b=[score=@ud item=creator]]
  ?:  =(score.a score.b)
    (aor name.item.a name.item.b)
  (gth score.a score.b)
::  +search-featured: filter and rank featured items by category and query.
++  search-featured
  |=  [fs=(list featured-item) q=@t cat=@t]
  ^-  (list [score=@ud item=featured-item])
  =/  terms=(list tape)  (tokenize q)
  ?:  &((has-non-space q) =(~ terms))  ~
  =/  hits=(list [score=@ud item=featured-item])
    %+  murn  fs
    |=  f=featured-item
    ?.  (cat-matches cat category.f media.f tags.f)  ~
    =/  sc=@ud  (score-featured f terms)
    ?:  =(0 sc)  ~
    `[sc f]
  %+  sort  hits
  |=  [a=[score=@ud item=featured-item] b=[score=@ud item=featured-item]]
  ?:  =(score.a score.b)
    (aor title.item.a title.item.b)
  (gth score.a score.b)
::  +creator-json: serialize one creator record.
++  creator-json
  |=  c=creator
  ^-  json
  %-  pairs:enjs:format
  :~  ['ship' s+(scot %p ship.c)]
      ['name' s+name.c]
      ['handle' s+handle.c]
      ['bio' s+bio.c]
      ['category' s+category.c]
      ['accent' s+accent.c]
      ['home' s+home.c]
      ['tags' a+(turn tags.c |=(t=@t s+t))]
  ==
::  +featured-json: serialize one featured publication item.
++  featured-json
  |=  f=featured-item
  ^-  json
  %-  pairs:enjs:format
  :~  ['id' s+id.f]
      ['ship' s+(scot %p ship.f)]
      ['author' s+author.f]
      ['title' s+title.f]
      ['summary' s+summary.f]
      ['url' s+url.f]
      ['clearweb' s+clearweb.f]
      ['category' s+category.f]
      ['media' s+media.f]
      ['tags' a+(turn tags.f |=(t=@t s+t))]
  ==
::  +discover-json: payload for GET /apps/lattice/discover.
++  discover-json
  |=  [our=@p follows=(list @p) folder-follows=(list json)]
  ^-  json
  %-  pairs:enjs:format
  :~  ['our' s+(scot %p our)]
      ['categories' a+(turn curated-categories |=(c=@t s+c))]
      ['creators' a+(turn curated-creators creator-json)]
      ['featured' a+(turn curated-featured featured-json)]
      ['follows' a+(turn follows |=(s=@p s+(scot %p s)))]
      ['folder_follows' a+folder-follows]
  ==
::  +search-curated-json: payload for curated portion of /discover-search.
++  search-curated-json
  |=  [q=@t cat=@t local=(list json) bookmarks=(list json)]
  ^-  json
  =/  cs  (search-creators curated-creators q cat)
  =/  fs  (search-featured curated-featured q cat)
  %-  pairs:enjs:format
  :~  ['query' s+q]
      ['category' s+(norm-cat cat)]
      ['creators' a+(turn cs |=([sc=@ud c=creator] (creator-json c)))]
      ['featured' a+(turn fs |=([sc=@ud f=featured-item] (featured-json f)))]
      ['local' a+local]
      ['bookmarks' a+bookmarks]
  ==
--
