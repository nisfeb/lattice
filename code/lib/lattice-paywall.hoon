::  lattice-paywall: pure Bitcoin paywall logic for /apps/lattice/pub pages.
::
::  Simple, single-price per-page unlock via BTCPay Server (on-chain Bitcoin
::  and Lightning). No multi-tier commerce or subscription machinery.
::  Import-free so the same file compiles in both Clay (tests/lib) and
::  Grubbery's app code namespace.
::
|%
+$  currency  ?(%sats %usd)
::  +$  paywall-cfg: stored at /page/<pax>/paywall as [%1 paywall-cfg].
::  pid is a stable random id minted when first enabled and carried across
::  page moves so existing buyer cookies and unlock codes survive renames.
::
+$  paywall-cfg
  $:  enabled=?
      amount=@ud
      =currency
      teaser=@t
      pid=@uv
  ==
::  +$  pending-pay: stored at /paywall/pending/<tok> as [%1 pending-pay].
::  Retained up to pending-ttl (48h) while open so slow on-chain
::  confirmations settle, up to pending-closed-ttl (7d) after closing
::  (anchored to close/settle time), and 5m for unfilled reservations (inv='').
::  Carries checkout link for same-browser invoice reuse, hashed client key who
::  for per-client rate limiting, and paid=? to protect Processing on-chain
::  payments from eviction. Transient unlock codes live here (owner-only
::  /paywall) until pruned; permanent unlock records store only hashes.
::
+$  pending-pay
  $:  pax=path
      pid=@uv
      inv=@t
      link=@t
      who=@t
      code=@uv
      amount=@ud
      =currency
      at=@da
      paid=?
      settled=?
  ==
::  +$  unlock-rec: stored at /paywall/unlocks/<pid-key> as [%1 unlock-rec].
::  Permanent unlock records store only SHA-256 hashes of bearer unlock codes.
::
+$  unlock-rec
  $:  hashes=(set @uv)
      count=@ud
      sats-total=@ud
      cents-total=@ud
  ==
::  caps and limits
::  Note: 30 checkouts / 5m = at most 390 checkouts over the 65m eviction age,
::  which is strictly below pending-total-max (400), so no caller can fill all
::  400 slots with un-evictable records.
::
++  pending-total-max     400
++  pending-burst-max     30
++  pending-burst-window  ~m5
++  pending-client-max    10
++  pending-window        ~h1
++  pending-reuse-window  ~m45
++  pending-evict-age     ~m65
++  pending-claim-grace   ~d1
++  pending-reserve-ttl   ~m5
++  pending-closed-ttl    ~d7
++  pending-ttl           ~d2
++  max-sats              2.100.000.000
++  max-cents             10.000.000
++  max-teaser            600
::  +active: whether a page paywall actually gates access.
::
++  active
  |=  cfg=paywall-cfg
  ^-  ?
  &(enabled.cfg (gth amount.cfg 0))
::  +sane-cfg: validate a paywall config before saving.
::
++  sane-cfg
  |=  cfg=paywall-cfg
  ^-  ?
  ?:  (gth (met 3 teaser.cfg) max-teaser)  |
  ?.  enabled.cfg  &
  ?:  =(0 amount.cfg)  |
  ?-  currency.cfg
    %sats  (lte amount.cfg max-sats)
    %usd   (lte amount.cfg max-cents)
  ==
::  +hex-16: 16 lowercase hex chars from the low 64 bits of an atom.
::
++  hex-16
  |=  n=@
  ^-  tape
  =/  i=@ud  0
  =/  out=tape  ~
  |-  ^-  tape
  ?:  =(16 i)  out
  =/  nib=@  (cut 2 [i 1] n)
  =/  c=@t  ?:((lth nib 10) (add '0' nib) (add 87 nib))
  $(i +(i), out [c out])
::  +pid-key: stable @ta grub name under /paywall/unlocks/ keyed by pid
::  (falling back to path hash when pid is 0v0 for backward compatibility).
::
++  pid-key
  |=  [pid=@uv pax=path]
  ^-  @ta
  =/  seed=@  ?:(=(0v0 pid) (shax (jam pax)) (shax (jam [%pid pid])))
  (crip (weld "p-" (hex-16 seed)))
::  +cookie-name: per-paywall cookie name so readers can unlock multiple posts
::  and keep access when a paid page is renamed or moved.
::
++  cookie-name
  |=  [pid=@uv pax=path]
  ^-  @t
  =/  seed=@  ?:(=(0v0 pid) (shax (jam pax)) (shax (jam [%pid pid])))
  (crip (weld "lattice_pw_" (hex-16 seed)))
::  +checkout-cookie-name: short-lived cookie holding a browser's open checkout
::  token so repeated clicks reuse the existing BTCPay invoice instead of
::  minting duplicates.
::
++  checkout-cookie-name
  |=  [pid=@uv pax=path]
  ^-  @t
  =/  seed=@  ?:(=(0v0 pid) (shax (jam pax)) (shax (jam [%pid pid])))
  (crip (weld "lattice_pwc_" (hex-16 seed)))
::  +code-hash: hash a bearer unlock code before storing or checking it.
::
++  code-hash
  |=  code=@uv
  ^-  @uv
  `@uv`(shax (jam [%lattice-paywall code]))
::  +is-unlocked: does unlock-rec hold the hash of code?
::
++  is-unlocked
  |=  [rec=unlock-rec code=@uv]
  ^-  ?
  (~(has in hashes.rec) (code-hash code))
::  +record-unlock: idempotently record a settled unlock. Calling it twice
::  with the same code (e.g. webhook + return URL) counts it only once.
::
++  record-unlock
  |=  [rec=unlock-rec code=@uv amount=@ud =currency]
  ^-  unlock-rec
  =/  h=@uv  (code-hash code)
  ?:  (~(has in hashes.rec) h)  rec
  %=  rec
    hashes       (~(put in hashes.rec) h)
    count        +(count.rec)
    sats-total   ?:(?=(%sats currency) (add sats-total.rec amount) sats-total.rec)
    cents-total  ?:(?=(%usd currency) (add cents-total.rec amount) cents-total.rec)
  ==
::  +pending-live: whether a pending record is still within its retention TTL.
::  - Unfilled reservations (inv='') expire after 5 minutes (mid-HTTP crash).
::  - Closed records (settled=&, anchored to close/settle time) stay up to 7d
::    (evicted oldest-first if pending-total-max is reached) so slow on-chain
::    buyers can still claim via /paywall/return.
::  - Unsettled live invoices stay for 48 hours for slow on-chain confirmations.
::
++  pending-live
  |=  [p=pending-pay now=@da]
  ^-  ?
  =/  ttl=@dr
    ?:  =('' inv.p)  pending-reserve-ttl
    ?:  settled.p    pending-closed-ttl
    pending-ttl
  (gth (add at.p ttl) now)
::  +evict-candidates: when live pending count reaches pending-total-max,
::  return oldest tokens eligible for eviction in strict safety order:
::  1) expired/invalid closed records (settled=&, paid=|),
::  2) abandoned unpaid invoices (!settled, !paid, older than 65m),
::  3) paid settled records (settled=&, paid=&) ONLY past a 24h claim grace.
::  Paid-but-unconfirmed Processing invoices (!settled, paid=&) are NEVER
::  evicted before pending-ttl (48h).
::
++  evict-candidates
  |=  [live=(list [tok=@ta p=pending-pay]) now=@da]
  ^-  (list @ta)
  =/  n=@ud  (lent live)
  ?:  (lth n pending-total-max)  ~
  =/  need=@ud  +((sub n pending-total-max))
  =/  by-age
    |=  [a=[tok=@ta p=pending-pay] b=[tok=@ta p=pending-pay]]
    (lth at.p.a at.p.b)
  =/  expired=(list [tok=@ta p=pending-pay])
    (sort (skim live |=([@ta p=pending-pay] &(settled.p !paid.p))) by-age)
  =/  abandoned=(list [tok=@ta p=pending-pay])
    %+  sort
      %+  skim  live
      |=  [@ta p=pending-pay]
      &(!settled.p !paid.p !=('' inv.p) (lte (add at.p pending-evict-age) now))
    by-age
  =/  old-paid=(list [tok=@ta p=pending-pay])
    %+  sort
      %+  skim  live
      |=  [@ta p=pending-pay]
      &(settled.p paid.p (lte (add at.p pending-claim-grace) now))
    by-age
  (turn (scag need :(weld expired abandoned old-paid)) head)
::  +can-checkout: enforce short-window global burst cap (30 / 5 min, which
::  protects BTCPay even behind loopback proxies and stays below the 400-slot
::  eviction threshold over 65m), per-client hourly cap (10 / 1h for non-loopback
::  IPs), and storage bound (checked after pruning and evicting old/closed records).
::
++  can-checkout
  |=  [live=(list pending-pay) who=@t now=@da]
  ^-  ?
  =/  kept=(list pending-pay)
    (skim live |=(p=pending-pay (pending-live p now)))
  ?:  (gte (lent kept) pending-total-max)  |
  =/  burst=@ud
    %-  lent
    %+  skim  kept
    |=(p=pending-pay &(!settled.p (gth (add at.p pending-burst-window) now)))
  ?:  (gte burst pending-burst-max)  |
  ?:  =('' who)  &
  =/  for-client=@ud
    %-  lent
    %+  skim  kept
    |=(p=pending-pay &(!settled.p =(who who.p) (gth (add at.p pending-window) now)))
  (lth for-client pending-client-max)
::  +reusable-pending: whether an open pending record referenced by a browser's
::  checkout cookie can be reused directly instead of creating a new invoice.
::
++  reusable-pending
  |=  [p=pending-pay pid=@uv pax=path amount=@ud =currency now=@da]
  ^-  ?
  ?&  !settled.p
      !=('' inv.p)
      !=('' link.p)
      (http-url-ok link.p)
      =(pid pid.p)
      =(pax pax.p)
      =(amount amount.p)
      =(currency currency.p)
      (gth (add at.p pending-reuse-window) now)
  ==
::  +trim-ws: strip leading and trailing ASCII spaces and tabs.
::
++  trim-ws
  |=  t=tape
  ^-  tape
  =.  t
    |-  ^-  tape
    ?~  t  ~
    ?:(|(=(' ' i.t) =('\09' i.t)) $(t t.t) t)
  %-  flop
  =/  r=tape  (flop t)
  |-  ^-  tape
  ?~  r  ~
  ?:(|(=(' ' i.r) =('\09' i.r)) $(r t.r) r)
::  +split-char: split a tape on a single delimiter character.
::
++  split-char
  |=  [sep=@tD t=tape]
  ^-  (list tape)
  =/  cur=tape  ~
  =/  out=(list tape)  ~
  |-  ^-  (list tape)
  ?~  t  (flop [(flop cur) out])
  ?:  =(sep i.t)
    $(t t.t, cur ~, out [(flop cur) out])
  $(t t.t, cur [i.t cur])
::  +cookie-val: extract a named cookie's trimmed (and unquoted) value.
::
++  cookie-val
  |=  [header=@t want=tape]
  ^-  (unit @t)
  =/  parts=(list tape)  (split-char ';' (trip header))
  |-  ^-  (unit @t)
  ?~  parts  ~
  =/  pair=tape  (trim-ws i.parts)
  =/  eq=(unit @ud)  (find "=" pair)
  ?~  eq  $(parts t.parts)
  =/  k=tape  (trim-ws (scag u.eq pair))
  ?.  =(want k)  $(parts t.parts)
  =/  v=tape  (trim-ws (slag +(u.eq) pair))
  =?  v  ?~(v | &((gte (lent v) 2) =('"' i.v) =('"' (rear v))))
    (scag (sub (lent v) 2) (slag 1 v))
  ?:(=(~ v) ~ `(crip v))
::  +cookie-code: extract the @uv unlock code for [pid pax] from a Cookie header.
::
++  cookie-code
  |=  [header=@t pid=@uv pax=path]
  ^-  (unit @uv)
  =/  v=(unit @t)  (cookie-val header (trip (cookie-name pid pax)))
  ?~  v  ~
  (slaw %uv u.v)
::  +checkout-cookie-tok: extract the @ta checkout token from a Cookie header.
::
++  checkout-cookie-tok
  |=  [header=@t pid=@uv pax=path]
  ^-  (unit @ta)
  =/  v=(unit @t)  (cookie-val header (trip (checkout-cookie-name pid pax)))
  ?~  v  ~
  ?.  ((sane %ta) u.v)  ~
  ``@ta`u.v
::  +parse-code: parse a user-pasted unlock code (trims whitespace).
::
++  parse-code
  |=  raw=@t
  ^-  (unit @uv)
  (slaw %uv (crip (trim-ws (trip raw))))
::  +commas: format an unsigned integer with US thousands commas (5000 -> "5,000").
::
++  commas
  |=  n=@ud
  ^-  tape
  =/  s=tape  (flop (a-co:co n))
  =/  i=@ud  0
  =/  out=tape  ~
  |-  ^-  tape
  ?~  s  out
  =/  next=tape
    ?:(&((gth i 0) =(0 (mod i 3))) [i.s ',' out] [i.s out])
  $(s t.s, i +(i), out next)
::  +format-price: human-readable price string (e.g. "5,000 sats" or "$5.00").
::
++  format-price
  |=  [amount=@ud =currency]
  ^-  tape
  ?-    currency
      %sats
    (weld (commas amount) " sats")
      %usd
    =/  whole=tape  (commas (div amount 100))
    =/  rest=@ud  (mod amount 100)
    =/  pair=tape  ?:((lth rest 10) ['0' (a-co:co rest)] (a-co:co rest))
    :(weld "$" whole "." pair)
  ==
::  +takes-bitcoin: whether /paywall/config has enough fields (including an
::  explicit public site URL so checkout never trusts a request Host header).
::
++  takes-bitcoin
  |=  cfg=(map @t @t)
  ^-  ?
  =/  site=@t  (~(gut by cfg) 'site' '')
  ?&  !=('' (~(gut by cfg) 'btcpay-url' ''))
      !=('' (~(gut by cfg) 'btcpay-store' ''))
      !=('' (~(gut by cfg) 'btcpay-key' ''))
      !=('' site)
      (http-url-ok site)
  ==
::  +http-url-ok: check that a non-empty URL starts with http:// or https://
::  and contains no whitespace or control characters.
::
++  http-url-ok
  |=  u=@t
  ^-  ?
  =/  t=tape  (trip u)
  ?:  =(~ t)  &
  ?.  ?|  &(=("https://" (cass (scag 8 t))) (gth (lent t) 8))
          &(=("http://" (cass (scag 7 t))) (gth (lent t) 7))
      ==
    |
  %+  levy  t
  |=(c=@tD &((gth c 32) (lth c 127)))
::  +has-url-word: detect markdown/HTML embeds, links, protocol-relative URLs,
::  or bare web addresses so auto-extracted teasers never leak paid media links.
::
++  has-url-word
  |=  t=tape
  ^-  ?
  =/  lc=tape  (cass t)
  ?|  ?=(^ (find "://" lc))
      ?=(^ (find "//" lc))
      ?=(^ (find "![" lc))
      ?=(^ (find "](" lc))
      ?=(^ (find "src=" lc))
      ?=(^ (find "href=" lc))
      ?=(^ (find "<" lc))
      ?=(^ (find "www." lc))
      ?=(^ (find "/apps/lattice/" lc))
  ==
::  +utf8-clip: truncate a UTF-8 tape to at most `lim` bytes without splitting
::  a multibyte UTF-8 sequence (drops any trailing continuation bytes and their
::  dangling lead byte when the cut lands inside a code point).
::
++  utf8-clip
  |=  [lim=@ud t=tape]
  ^-  tape
  ?:  (lte (lent t) lim)  t
  =/  cut=tape  (scag lim t)
  =/  next=@  (snag lim t)
  ?.  =(0x80 (dis next 0xc0))  cut
  =/  rev=tape  (flop cut)
  |-  ^-  tape
  ?~  rev  ~
  =/  b=@  i.rev
  ?:  =(0x80 (dis b 0xc0))
    $(rev t.rev)
  (flop t.rev)
::  +safe-teaser: return the creator's custom teaser (if set) or a safe,
::  URL-free plain-text excerpt from the page body. Paid S3 audio/video URLs
::  never appear in an auto-extracted teaser.
::
++  safe-teaser
  |=  [cfg=paywall-cfg body=@t]
  ^-  @t
  =/  custom=tape  (trim-ws (trip teaser.cfg))
  ?:  ?=(^ custom)  (crip (utf8-clip max-teaser `tape`custom))
  =/  lines=(list tape)  (split-char '\0a' (trip body))
  =/  acc=tape  ~
  |-  ^-  @t
  ?~  lines
    (crip (utf8-clip 240 acc))
  =/  ln=tape  (trim-ws i.lines)
  ?:  ?|  =(~ ln)
          =("#" (scag 1 ln))
          =("=>" (scag 2 ln))
          =("```" (scag 3 ln))
          (has-url-word ln)
      ==
    $(lines t.lines)
  =?  ln  =("> " (scag 2 ln))  (trim-ws (slag 2 ln))
  =?  ln  =(">" (scag 1 ln))   (trim-ws (slag 1 ln))
  ?:  =(~ ln)  $(lines t.lines)
  =/  joined=tape  ?:(=(~ acc) ln (weld acc `tape`[' ' ln]))
  ?:  (gte (lent joined) 240)
    (crip (weld (utf8-clip 237 joined) `tape`"..."))
  $(lines t.lines, acc joined)
::  +pub-stub: safe Markdown preview published to /pub/vault for paywalled pages
::  so Urbit Ames scries never leak the paid content or S3 media URLs.
::
++  pub-stub
  |=  [title=@t cfg=paywall-cfg body=@t web-url=@t]
  ^-  @t
  =/  t=tape  (trip title)
  =/  ts=tape  (trip (safe-teaser cfg body))
  =/  pr=tape  (format-price amount.cfg currency.cfg)
  =/  wu=tape  (trip web-url)
  %-  crip
  ;:  weld
    `tape`"# "  ?:(=(~ t) `tape`"Paid Post" t)  `tape`"\0a\0a"
    ?:(=(~ ts) `tape`"" (weld ts `tape`"\0a\0a"))
    `tape`"> Paid content ("  pr  `tape`" via Bitcoin / Lightning)\0a\0a"
    ?:  =(~ wu)
      `tape`"Unlock this post on the creator's web publication."
    :(weld `tape`"[Unlock with Bitcoin](" wu `tape`")")
    `tape`"\0a"
  ==
::  ==  JSON codecs
::
++  gj
  |=  [jon=json k=@t]
  ^-  json
  ?.  ?=([%o *] jon)  ~
  (fall (~(get by p.jon) k) ~)
++  gs
  |=  [jon=json k=@t]
  ^-  @t
  =/  v=json  (gj jon k)
  ?:(?=([%s *] v) p.v '')
++  gn
  |=  [jon=json k=@t]
  ^-  @ud
  =/  v=json  (gj jon k)
  ?.  ?=([%n *] v)  0
  (fall (rush p.v dem) 0)
++  gb
  |=  [jon=json k=@t]
  ^-  ?
  =/  v=json  (gj jon k)
  ?:(?=([%b *] v) p.v |)
++  cfg-to-json
  |=  [cfg=paywall-cfg unlocks=@ud]
  ^-  json
  %-  pairs:enjs:format
  :~  ['enabled' b+enabled.cfg]
      ['amount' (numb:enjs:format amount.cfg)]
      ['currency' s+currency.cfg]
      ['teaser' s+teaser.cfg]
      ['price_label' s+(crip (format-price amount.cfg currency.cfg))]
      ['unlocks' (numb:enjs:format unlocks)]
  ==
++  parse-cfg-json
  |=  body=@t
  ^-  (unit paywall-cfg)
  =/  jon=(unit json)  (de:json:html body)
  ?.  ?=([~ %o *] jon)  ~
  =/  en=?   (gb u.jon 'enabled')
  =/  amt=@ud  (gn u.jon 'amount')
  =/  cur-t=@t  (gs u.jon 'currency')
  =/  cur=(unit currency)
    ?:  =('sats' cur-t)  `%sats
    ?:  =('usd' cur-t)   `%usd
    ?:  =('' cur-t)      `%sats
    ~
  ?~  cur  ~
  =/  ts=@t  (crip (trim-ws (trip (gs u.jon 'teaser'))))
  =/  cfg=paywall-cfg  [en amt u.cur ts 0v0]
  ?.  (sane-cfg cfg)  ~
  `cfg
::  +config-status-json: safe owner read of /paywall/config. Never returns secrets.
::
++  config-status-json
  |=  cfg=(map @t @t)
  ^-  json
  =/  url=@t    (~(gut by cfg) 'btcpay-url' '')
  =/  store=@t  (~(gut by cfg) 'btcpay-store' '')
  =/  key=@t    (~(gut by cfg) 'btcpay-key' '')
  =/  hook=@t   (~(gut by cfg) 'btcpay-hook' '')
  =/  site=@t   (~(gut by cfg) 'site' '')
  %-  pairs:enjs:format
  :~  ['configured' b+(takes-bitcoin cfg)]
      ['btcpay_url' s+url]
      ['btcpay_store' s+store]
      ['key_set' b+!=('' key)]
      ['hook_set' b+!=('' hook)]
      ['site_url' s+site]
      ['webhook_path' s+'/apps/lattice/hooks/btcpay']
  ==
::  +norm-url: normalize URL case and trailing slashes before comparing URLs.
::
++  norm-url
  |=  u=@t
  ^-  tape
  =/  t=tape  (cass (trim-ws (trip u)))
  |-  ^-  tape
  ?:  &(?=(^ t) =('/' (rear `tape`t)))
    $(t (snip `tape`t))
  t
::  +merge-config: merge owner POST JSON into stored /paywall/config.
::  Blank secret fields keep stored values ONLY when normalized btcpay_url is
::  unchanged; changing btcpay_url drops the old API key and webhook secret so
::  stored credentials can never be exfiltrated to a newly pointed host.
::
++  merge-config
  |=  [old=(map @t @t) body=@t]
  ^-  (each (map @t @t) @t)
  =/  jon=(unit json)  (de:json:html body)
  ?.  ?=([~ %o *] jon)  [%| 'invalid json body']
  ?:  (gb u.jon 'clear_bitcoin')
    =/  site=@t  (crip (trim-ws (trip (gs u.jon 'site_url'))))
    ?.  (http-url-ok site)  [%| 'site_url must start with http:// or https://']
    ?:  =('' site)  [%& ~]
    [%& (my ~[['site' site]])]
  =/  url=@t    (crip (trim-ws (trip (gs u.jon 'btcpay_url'))))
  =/  store=@t  (crip (trim-ws (trip (gs u.jon 'btcpay_store'))))
  =/  key=@t    (crip (trim-ws (trip (gs u.jon 'btcpay_key'))))
  =/  hook=@t   (crip (trim-ws (trip (gs u.jon 'btcpay_hook'))))
  =/  site=@t   (crip (trim-ws (trip (gs u.jon 'site_url'))))
  ?.  (http-url-ok url)   [%| 'btcpay_url must start with http:// or https://']
  ?.  (http-url-ok site)  [%| 'site_url must start with http:// or https://']
  =/  old-url=@t  (~(gut by old) 'btcpay-url' '')
  =/  url-changed=?  &(!=('' old-url) !=((norm-url url) (norm-url old-url)))
  =/  has-k=?   (~(has by p.u.jon) 'btcpay_key')
  =/  has-h=?   (~(has by p.u.jon) 'btcpay_hook')
  =/  clear-h=?  (gb u.jon 'clear_hook')
  =/  final-k=@t
    ?:  !=('' key)  key
    ?:  url-changed  ''
    ?:  &(has-k ?=([~ ~] (~(get by p.u.jon) 'btcpay_key')))  ''
    (~(gut by old) 'btcpay-key' '')
  =/  final-h=@t
    ?:  clear-h  ''
    ?:  !=('' hook)  hook
    ?:  url-changed  ''
    ?:  &(has-h ?=([~ ~] (~(get by p.u.jon) 'btcpay_hook')))  ''
    (~(gut by old) 'btcpay-hook' '')
  =/  next=(map @t @t)  old
  =.  next  ?:(=('' url) (~(del by next) 'btcpay-url') (~(put by next) 'btcpay-url' url))
  =.  next  ?:(=('' store) (~(del by next) 'btcpay-store') (~(put by next) 'btcpay-store' store))
  =.  next  ?:(=('' final-k) (~(del by next) 'btcpay-key') (~(put by next) 'btcpay-key' final-k))
  =.  next  ?:(=('' final-h) (~(del by next) 'btcpay-hook') (~(put by next) 'btcpay-hook' final-h))
  =.  next  ?:(=('' site) (~(del by next) 'site') (~(put by next) 'site' site))
  [%& next]
::  +parse-ipv4: parse dotted-quad IPv4 tape ("a.b.c.d") into @if.
::
++  parse-ipv4
  |=  t=tape
  ^-  (unit @if)
  =/  parts=(list tape)  (split-sep t '.')
  ?.  =(4 (lent parts))  ~
  =/  octs=(list (unit @ud))
    %+  turn  parts
    |=  p=tape
    ^-  (unit @ud)
    ?:  |(=(~ p) (gth (lent p) 3))  ~
    =/  v=(unit @ud)  (rush (crip p) dem)
    ?~(v ~ ?:(|(=(0 (lent p)) (gth u.v 255)) ~ v))
  =/  ok=(list @ud)  (murn octs same)
  ?.  =(4 (lent ok))  ~
  ?.  ?=([@ @ @ @ ~] ok)  ~
  ``@if`(add (lsh [3 3] i.ok) (add (lsh [3 2] i.t.ok) (add (lsh [3 1] i.t.t.ok) i.t.t.t.ok)))
::  +split-sep: split a tape on a single ASCII separator character.
::
++  split-sep
  |=  [t=tape sep=@tD]
  ^-  (list tape)
  =/  cur=tape  ~
  =/  out=(list tape)  ~
  |-
  ?~  t  (flop [(flop cur) out])
  ?:  =(sep i.t)
    $(t t.t, cur ~, out [(flop cur) out])
  $(t t.t, cur [i.t cur])
::  +parse-hex16: parse 1..4 ASCII hex digits into a 16-bit @ud.
::
++  parse-hex16
  |=  t=tape
  ^-  (unit @ud)
  ?:  |(=(~ t) (gth (lent t) 4))  ~
  =/  acc=@ud  0
  |-
  ?~  t  `acc
  =/  c=@tD  i.t
  =/  d=(unit @ud)
    ?:  &((gte c '0') (lte c '9'))  `(sub c '0')
    ?:  &((gte c 'a') (lte c 'f'))  `(add 10 (sub c 'a'))
    ?:  &((gte c 'A') (lte c 'F'))  `(add 10 (sub c 'A'))
    ~
  ?~  d  ~
  $(t t.t, acc (add (mul acc 16) u.d))
::  +parse-ipv6: parse an RFC 4291 IPv6 literal (with optional :: compression
::  and optional trailing IPv4 dotted quad) into @is.
::
++  parse-ipv6
  |=  t=tape
  ^-  (unit @is)
  ?~  t  ~
  =/  raw=(list tape)  (split-sep t ':')
  ::  Handle IPv4-embedded suffix (e.g. ::ffff:203.0.113.5).
  =/  expanded=(unit (list tape))
    =/  rev=(list tape)  (flop raw)
    ?~  rev  ~
    ?~  (find "." i.rev)  `raw
    =/  v4=(unit @if)  (parse-ipv4 i.rev)
    ?~  v4  ~
    =/  hi=tape  (hex-4 (rsh [4 1] u.v4))
    =/  lo=tape  (hex-4 (end [4 1] u.v4))
    `(weld (flop t.rev) ~[hi lo])
  ?~  expanded  ~
  =/  segs=(list tape)  u.expanded
  =/  empty-seg=(list tape)  ~[""]
  ::  Locate optional :: compression (at most one).
  =/  cut=(unit [left=(list tape) right=(list tape)])
    ?:  ?=([~ ~ *] segs)
      ::  Leading "::" (either "::" alone or "::rest").
      =/  rest=(list tape)  t.t.segs
      ?:  ?=([~ ~] rest)  `[~ ~]
      ?^  (find empty-seg rest)  ~
      `[~ rest]
    =/  idx=(unit @ud)  (find empty-seg segs)
    ?~  idx  ~
    =/  l=(list tape)  (scag u.idx segs)
    =/  r=(list tape)  (slag +(u.idx) segs)
    ?:  ?=([~ ~] r)  `[l ~]
    ?^  (find empty-seg r)  ~
    `[l r]
  =/  groups=(unit (list @ud))
    ?^  cut
      =/  ls=(list @ud)  (murn left.u.cut parse-hex16)
      =/  rs=(list @ud)  (murn right.u.cut parse-hex16)
      ?.  &(=((lent ls) (lent left.u.cut)) =((lent rs) (lent right.u.cut)))  ~
      =/  tot=@ud  (add (lent ls) (lent rs))
      ?.  (lth tot 8)  ~
      `(weld ls (weld (reap (sub 8 tot) 0) rs))
    ?.  =(8 (lent segs))  ~
    =/  gs=(list @ud)  (murn segs parse-hex16)
    ?.  =(8 (lent gs))  ~
    `gs
  ?~  groups  ~
  ``@is`(roll u.groups |=([g=@ud acc=@ud] (add (lsh [4 1] acc) g)))
::  +hex-4: render a 16-bit value as 1..4 lowercase hex digits.
::
++  hex-4
  |=  v=@ud
  ^-  tape
  =/  h=tape  "0123456789abcdef"
  :~  (snag (end [2 1] (rsh [2 3] v)) h)
      (snag (end [2 1] (rsh [2 2] v)) h)
      (snag (end [2 1] (rsh [2 1] v)) h)
      (snag (end [2 1] v) h)
  ==
::  +parse-ip-text: parse an IP literal from X-Real-IP or X-Forwarded-For,
::  stripping whitespace, quotes, [brackets]:port, a.b.c.d:port, or %zone.
::
++  parse-ip-text
  |=  raw=@t
  ^-  (unit address:eyre)
  =/  t=tape  (trim-ws (trip raw))
  =?  t  &((gte (lent t) 2) =('"' (snag 0 t)) =('"' (rear `tape`t)))
    (scag (sub (lent t) 2) (slag 1 t))
  =.  t  (trim-ws t)
  ?:  =(~ t)  ~
  ::  Bracketed IPv6 "[...]" with optional ":port".
  ?:  ?=([%'[' *] t)
    =/  cl=(unit @ud)  (find "]" t.t)
    ?~  cl  ~
    =/  inner=tape  (scag u.cl t.t)
    =/  pct=(unit @ud)  (find "%" inner)
    =?  inner  ?=(^ pct)  (scag u.pct inner)
    (bind (parse-ipv6 inner) |=(ip=@is [%ipv6 ip]))
  =/  pct=(unit @ud)  (find "%" t)
  =?  t  ?=(^ pct)  (scag u.pct t)
  ::  Single colon implies IPv4:port; multiple colons implies IPv6.
  =/  colons=(list @ud)  (fand ":" t)
  ?:  (gth (lent colons) 1)
    (bind (parse-ipv6 t) |=(ip=@is [%ipv6 ip]))
  =?  t  ?=([@ ~] colons)  (scag i.colons t)
  (bind (parse-ipv4 t) |=(ip=@if [%ipv4 ip]))
::  +addr-bucket: map an IP address to a rate-limit bucket, returning ~ for
::  loopback/unspecified addresses. IPv6 addresses bucket by their /64 prefix
::  (except IPv4-mapped ::ffff:a.b.c.d, which extracts the IPv4 address).
::
++  addr-bucket
  |=  addr=address:eyre
  ^-  (unit $%([%v4 @ud] [%v6 @ud]))
  ?-  -.addr
      %ipv4
    ?:  |(=(0 +.addr) =(127 (rsh [3 3] +.addr)))  ~
    `[%v4 `@ud`+.addr]
      %ipv6
    ?:  |(=(0 +.addr) =(1 +.addr))  ~
    ?:  =(0xffff (rsh [5 1] +.addr))
      =/  v4=@ud  (end [5 1] +.addr)
      ?:  |(=(0 v4) =(127 (rsh [3 3] v4)))  ~
      `[%v4 v4]
    `[%v6 (rsh [6 1] +.addr)]
  ==
::  +header-last: value of the last header matching lowercase name `want`.
::
++  header-last
  |=  [headers=header-list:http want=tape]
  ^-  (unit @t)
  =/  found=(unit @t)  ~
  |-
  ?~  headers  found
  =/  nm=tape  (cass (trip key.i.headers))
  $(headers t.headers, found ?:(=(want nm) `value.i.headers found))
::  +rightmost-xff: rightmost non-empty comma-separated token from
::  X-Forwarded-For (appended by the trusted reverse proxy, never leftmost).
::
++  rightmost-xff
  |=  val=@t
  ^-  (unit @t)
  =/  parts=(list tape)  (flop (split-sep (trip val) ','))
  |-
  ?~  parts  ~
  =/  tr=tape  (trim-ws i.parts)
  ?~(tr $(parts t.parts) `(crip tr))
::  +client-bucket-key: per-client rate-limit hash for checkout throttling.
::  Uses address.req when non-loopback (bucketing IPv6 by /64). When the
::  direct peer is loopback (reverse proxy without RFC 7239 Forwarded), falls
::  back to X-Real-IP, then the rightmost X-Forwarded-For entry. Returns ''
::  only when no non-loopback IP is available.
::
++  client-bucket-key
  |=  [addr=address:eyre headers=header-list:http]
  ^-  @t
  =/  direct=(unit $%([%v4 @ud] [%v6 @ud]))  (addr-bucket addr)
  ?^  direct  (crip (hex-16 (shax (jam u.direct))))
  =/  from-real=(unit $%([%v4 @ud] [%v6 @ud]))
    =/  h=(unit @t)  (header-last headers "x-real-ip")
    ?~  h  ~
    =/  p=(unit address:eyre)  (parse-ip-text u.h)
    ?~(p ~ (addr-bucket u.p))
  ?^  from-real  (crip (hex-16 (shax (jam u.from-real))))
  =/  from-xff=(unit $%([%v4 @ud] [%v6 @ud]))
    =/  h=(unit @t)  (header-last headers "x-forwarded-for")
    ?~  h  ~
    =/  tok=(unit @t)  (rightmost-xff u.h)
    ?~  tok  ~
    =/  p=(unit address:eyre)  (parse-ip-text u.tok)
    ?~(p ~ (addr-bucket u.p))
  ?~  from-xff  ''
  (crip (hex-16 (shax (jam u.from-xff))))
--
