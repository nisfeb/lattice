::  /lib/lattice-notify: the owner's inbox, held comet comments and activity.
::
::  Held comet comments live under /comments-held/<page>/<id> and are listed
::  across every page by +held-sorted. Activity is a small store of items,
::  one grub each under /notify/items/<id>: a comment from another ship on
::  one of our pages, a reply to our post or comment on a board we host,
::  and a reply on another ship's board that its host told us about. Read
::  state is one grub, /notify/seen: a high-water mark (mark all read) and
::  the ids read one by one since. Pure here, so the suites can test it.
::
/<  lc  /lib/lattice-comment.hoon
/<  ft  /lib/lattice-forum-types.hoon
/<  ls  /lib/lattice-share.hoon
|%
::  +$  kind: what an item is about
::    %comment  a comment from another ship on one of our pages
::    %reply    a reply to our post or comment on a board we host
::    %remote   a reply to our post or comment on another ship's board,
::              told to us by its host (+reply-note)
::    %folder   a folder we follow on another ship has new pages
::              (+folder-item): one item per folder, filed again as the
::              count grows, `post` the count and `where` the folder
::    %share    a ship shared a page or folder with us: `where` the path
::              its notice named, `title` how it reads, `body` the line
::    %reshare  a ship changed the mode of one it shared (quiet)
::    %unshare  a ship stopped sharing one (quiet)
::    %ask      a ship asks us for edit access: `where` the path, `body`
::              its note
::    %asked    a host answered our ask: `title` 'yes' or 'no'
+$  kind  ?(%comment %reply %remote %folder %share %reshare %unshare %ask %asked)
::  +quiet: the kinds that list in Activity but never count as unread
++  quiet  |=(k=kind ?=(?(%reshare %unshare) k))
::  +$  item: one activity item. `host` is the ship it happened on (us for
::  our own pages and boards), `where` a page path or a board name, `post`
::  the forum post id (0 for a page), `title` the post title when known.
+$  item
  $:  %1
      =kind
      when=@da
      who=@p
      host=@p
      where=@t
      post=@ud
      title=@t
      body=@t
  ==
::  +$  seen: read state. An item is read when it is no newer than `mark`
::  or its id is in `ids`.
+$  seen  [%1 mark=@da ids=(set @ta)]
::  +$  reply-note: what a host pokes a poster, under the %forum-note mark
::  its refusal notes ride. A build before this one molds a note as
::  [board reason] and drops this shape (its tail is a cell, not a cord).
+$  reply-note  [%reply-1 board=@tas post=@ud title=@t who=@p body=@t]
::  +item-cap: activity items kept, newest first. Remote ships can add to
::  the store, so it is bounded on write.
++  item-cap  ^-(@ud 300)
::  +body-cap: bytes of a body kept in an item, a preview not a copy
++  body-cap  ^-(@ud 280)
::  +make: an item, its body clipped
++  make
  |=  [=kind when=@da who=@p host=@p where=@t post=@ud title=@t body=@t]
  ^-  item
  [%1 kind when who host where post (clip title) (clip body)]
++  clip
  |=  t=@t
  ^-  @t
  (utf8-cut:ls body-cap t)
::  +item-id: an item's grub name, by its content
++  item-id
  |=  i=item
  ^-  @ta
  (scot %uv (sham i))
::  +comment-notify-ok: should a comment by `author` on `our`'s page
::  create an activity item and stamp /beacon/comments? Never for our own
::  ship (exact @p match, matching +reply-targets); yes for every other
::  ship.
++  comment-notify-ok
  |=  [our=@p author=@p]
  ^-  ?
  !=(author our)
::  +self-comment: is `i` a self-generated comment or reply notification
::  authored by `our`? Such items are never filed, shown, or counted as
::  unread. Other kinds (%folder, %share, %reshare, %unshare, %ask,
::  %asked) and activity from other ships are unaffected.
++  self-comment
  |=  [our=@p i=item]
  ^-  ?
  ?&  ?=(?(%comment %reply %remote) kind.i)
      =(who.i our)
  ==
::  +drop-self-comments: drop any stored self-comment or self-reply
::  notifications authored by `our` so legacy or stray items never show
::  in Activity or count as unread.
++  drop-self-comments
  |=  [our=@p items=(list [id=@ta i=item])]
  ^-  (list [id=@ta i=item])
  (skip items |=([@ta i=item] (self-comment our i)))
::  +self-comment-ids: ids of any stored self-comment or self-reply items
::  authored by `our`, so write paths can purge legacy grubs off disk
::  alongside +overflow.
++  self-comment-ids
  |=  [our=@p items=(list [id=@ta i=item])]
  ^-  (list @ta)
  %+  murn  items
  |=  [id=@ta i=item]
  ^-  (unit @ta)
  ?.((self-comment our i) ~ `id)
::  +is-read: whether an item counts as read
++  is-read
  |=  [s=seen id=@ta i=item]
  ^-  ?
  |((quiet kind.i) (lte when.i mark.s) (~(has in ids.s) id))
::  +unread: how many of `items` are unread
++  unread
  |=  [s=seen items=(list [id=@ta i=item])]
  ^-  @ud
  %-  lent
  %+  skip  items
  |=([id=@ta i=item] (is-read s id i))
::  +newest-first: items by time, newest first, ties by id so the order is
::  the same on every build
++  newest-first
  |=  items=(list [id=@ta i=item])
  ^-  (list [id=@ta i=item])
  %+  sort  items
  |=  [a=[id=@ta i=item] b=[id=@ta i=item]]
  ?.  =(when.i.a when.i.b)  (gth when.i.a when.i.b)
  (aor id.a id.b)
::  +source-cap: items kept from one source, so one ship cannot push
::  everyone else's out of the store
++  source-cap  ^-(@ud 50)
::  +source-of: whose item it is: the host that told us of a remote
::  reply, else the ship that did it
++  source-of
  |=  i=item
  ^-  @p
  ?:(?=(%remote kind.i) host.i who.i)
::  +overflow: the ids to cull, oldest first among them last: each past
::  +source-cap from its source, and each past +item-cap overall
++  overflow
  |=  items=(list [id=@ta i=item])
  ^-  (list @ta)
  =/  all  (newest-first items)
  =|  per=(map @p @ud)
  =|  kept=@ud
  =|  out=(list @ta)
  |-  ^-  (list @ta)
  ?~  all  (flop out)
  =/  s=@p  `@p`(family:ls (source-of i.i.all))
  =/  n=@ud  (~(gut by per) s 0)
  ?:  |((gte n source-cap) (gte kept item-cap))
    $(all t.all, out [id.i.all out])
  $(all t.all, kept +(kept), per (~(put by per) s +(n)))
::
::  ==  note gate  ==
::
::  Any ship may poke a note (+reply-note, or a refusal) at our
::  /forum.sig. Each sender files at most +note-cap in a rolling
::  +note-window, as the comet gate counts comets. Past it, a note is
::  held back and counted, and one item per sender says how many
::  (+flood-item), so nothing is dropped unseen.
::
::  +board-cap: bytes of a board name kept in a refusal note
++  board-cap  ^-(@ud 64)
::  +refusal: a refusal note's [board reason] as it is stored, ~ for one
::  to drop. Any ship may send one, so both fields are cut to size before
::  they are kept: the board to +board-cap and then held to a board
::  name's shape, the reason to +body-cap as every other inbox clips.
++  refusal
  |=  [board=@ reason=@]
  ^-  (unit [board=@tas reason=@t])
  =/  b=@  (end [3 board-cap] board)
  ?.  &(!=(0 b) ((sane %tas) b))  ~
  `[`@tas`b (clip `@t`reason)]
::  +notes-cap, +notes-family-cap: refusal notes kept in all, and from
::  one sender's family, so one sender cannot fill the store and have
::  every other host's refusal dropped
++  notes-cap         ^-(@ud 100)
++  notes-family-cap  ^-(@ud 25)
::  +notes-full: is the store full for a note from family `fam`, given
::  the family of each stored note's host
++  notes-full
  |=  [fams=(list @) fam=@]
  ^-  ?
  ?|  (gte (lent fams) notes-cap)
      (gte (lent (skim fams |=(f=@ =(f fam)))) notes-family-cap)
  ==
::  +$  note-hits: per sender, the stamps of the notes it filed (newest
::  first, at most +note-cap), and how many it sent past the cap since
+$  note-hits  (map @p [at=(list @da) over=@ud])
++  note-cap       ^-(@ud 30)
++  note-window    ^-(@dr ~h1)
++  note-hits-cap  ^-(@ud 1.000)
::  +note-gate: may `who` file a note at `now`? ok, the count held back
::  (when not ok), and the new state, senders with nothing live dropped
++  note-gate
  |=  [hits=note-hits who=@p now=@da]
  ^-  [ok=? over=@ud hits=note-hits]
  =/  fam=@p  `@p`(family:ls who)
  =/  from=@da  ?:((lth now note-window) *@da (sub now note-window))
  =/  live  |=(at=(list @da) (skim at |=(t=@da (gth t from))))
  =/  cur=[at=(list @da) over=@ud]  (~(gut by hits) fam [~ 0])
  =/  lv=(list @da)  (live at.cur)
  =/  kept=note-hits
    %-  ~(gas by *note-hits)
    %+  murn  ~(tap by (~(del by hits) fam))
    |=  [s=@p r=[at=(list @da) over=@ud]]
    ^-  (unit [@p [at=(list @da) over=@ud]])
    =/  l=(list @da)  (live at.r)
    ?~(l ~ `[s l over.r])
  ?:  &(?=(~ lv) (gte ~(wyt by kept) note-hits-cap))
    [| 0 kept]
  ?:  (lth (lent lv) note-cap)
    [& 0 (~(put by kept) fam [(scag note-cap `(list @da)`[now lv]) 0])]
  =/  ov=@ud  +(over.cur)
  [| ov (~(put by kept) fam [lv ov])]
::  +flood-title: the title of the item that counts a sender's held notes
++  flood-title  'more notes held back'
::  +flood-item: that item, about the last note `rn` held back from `host`
++  flood-item
  |=  [now=@da host=@p board=@tas post=@ud n=@ud]
  ^-  item
  %-  make
  :*  %remote  now  host  host  board  post  flood-title
      %+  rap  3
      :~  (crip ((d-co:co 1) n))
          ?:(=(1 n) ' note from ' ' notes from ')
          (scot %p host)
          ' held back: it sent more than '
          (crip ((d-co:co 1) note-cap))
          ' in an hour'
      ==
  ==
::  +flood-ids: the ids of the items counting `host`'s held notes
++  flood-ids
  |=  [items=(list [id=@ta i=item]) host=@p]
  ^-  (list @ta)
  %+  murn  items
  |=  [id=@ta i=item]
  ^-  (unit @ta)
  ?.  &(?=(%remote kind.i) =(host host.i) =(flood-title title.i))  ~
  `id
::  +mark-ids: `ids` read, and ids of items gone dropped from the set so it
::  stays as small as the store
++  mark-ids
  |=  [s=seen ids=(list @ta) live=(set @ta)]
  ^-  seen
  =/  all=(set @ta)  (~(gas in ids.s) ids)
  [%1 mark.s (~(int in all) live)]
::  +mark-all: everything up to `now` read
++  mark-all
  |=  now=@da
  ^-  seen
  [%1 now ~]
::  +folder-item: the one item a followed folder `rel` on `host` keeps,
::  `n` pages new in it. The writer culls the folder's older item
::  (+folder-ids) before it files this one, so a folder that gains pages
::  across reads is still one item, unread again with the new count.
++  folder-item
  |=  [now=@da host=@p rel=path n=@ud]
  ^-  item
  =/  where=@t  (spat rel)
  %-  make
  :*  %folder  now  host  host  where  n
      %+  rap  3
      :~  (crip ((d-co:co 1) n))
          ?:(=(1 n) ' new page in ' ' new pages in ')
          where  ' from '  (scot %p host)
      ==
      ''
  ==
::  +folder-ids: the ids of the %folder items about `rel` on `host`
++  folder-ids
  |=  [items=(list [id=@ta i=item]) host=@p rel=path]
  ^-  (list @ta)
  =/  where=@t  (spat rel)
  %+  murn  items
  |=  [id=@ta i=item]
  ^-  (unit @ta)
  ?.  &(?=(%folder kind.i) =(host host.i) =(where where.i))  ~
  `id
::  +held-sorted: held comet comments across pages, newest first
++  held-sorted
  |=  held=(list [pax=path id=@ta c=comment:lc])
  ^-  (list [pax=path id=@ta c=comment:lc])
  %+  sort  held
  |=  [a=[pax=path id=@ta c=comment:lc] b=[pax=path id=@ta c=comment:lc]]
  ?.  =(when.c.a when.c.b)  (gth when.c.a when.c.b)
  (aor id.a id.b)
::  +reply-targets: whom a new comment on `post` (under `parent`, if any)
::  by `src` is a reply to: the post's author and the parent comment's,
::  never the replier itself. Read from the board as it was before the
::  comment landed.
++  reply-targets
  |=  [brd=board:ft post=post-id:ft parent=(unit comment-id:ft) src=@p]
  ^-  (set @p)
  =/  p=(unit post:ft)  (~(get by posts.brd) post)
  ?~  p  ~
  =/  out=(set @p)  (sy ~[author.u.p])
  =?  out  ?=(^ parent)
    =/  c=(unit comment:ft)
      (~(get by (~(gut by comments.brd) post ~)) u.parent)
    ?~(c out (~(put in out) author.u.c))
  (~(del in out) src)
::  +reply-tell-ok: may a reply note for a board go to `who`? The note
::  carries the thread's title and a clip of the reply, so it goes only
::  to a ship that may read the board now: never one the owner banned
::  (`banned`, +is-banned:lattice-share), and on a private board only a
::  ship its read group holds (`readers`). An author who was revoked, or
::  who posted while the board was public, stays in the stored posts
::  and must hear nothing more.
++  reply-tell-ok
  |=  [public=? readers=(set @p) banned=? who=@p]
  ^-  ?
  ?:  banned  |
  |(public (~(has in readers) who))
::  +post-title: a post's title, '' when it is gone
++  post-title
  |=  [brd=board:ft post=post-id:ft]
  ^-  @t
  =/  p=(unit post:ft)  (~(get by posts.brd) post)
  ?~(p '' title.u.p)
::  +move-items: the items about one of our own pages at or under `from`
::  (a page path as `where` holds it, a/b), changed to name the same page
::  under `to`, by id. A move takes a page's comments with it, and these
::  are what the inbox lists them by. Items about another ship's page or
::  a board stay as they are.
++  move-items
  |=  [items=(list [id=@ta i=item]) our=@p from=@t to=@t]
  ^-  (list [id=@ta i=item])
  =/  f=tape  (trip from)
  %+  murn  items
  |=  [id=@ta i=item]
  ^-  (unit [id=@ta i=item])
  ?.  &(?=(%comment kind.i) =(our host.i))  ~
  =/  w=tape  (trip where.i)
  ?:  =(w f)  `[id i(where to)]
  =/  pre=tape  (weld f "/")
  ?.  =(pre (scag (lent pre) w))  ~
  `[id i(where (crip (weld (trip to) (slag (lent f) w))))]
--
