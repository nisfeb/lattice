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
::
+$  paywall-cfg
  $:  enabled=?
      amount=@ud
      =currency
      teaser=@t
  ==
::  +$  pending-pay: stored at /paywall/pending/<tok> as [%1 pending-pay].
::
+$  pending-pay
  $:  pax=path
      inv=@t
      code=@uv
      amount=@ud
      =currency
      at=@da
  ==
::  +$  unlock-rec: stored at /paywall/unlocks/<page-key> as [%1 unlock-rec].
::  Only SHA-256 hashes of bearer unlock codes are stored, never raw codes.
::
+$  unlock-rec
  $:  hashes=(set @uv)
      count=@ud
      sats-total=@ud
      cents-total=@ud
  ==
::  caps and limits
::
++  pending-max  50
++  pending-ttl  ~h2
++  max-sats     2.100.000.000
++  max-cents    10.000.000
++  max-teaser   600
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
::  +page-key: stable @ta grub name for a page path under /paywall/unlocks/.
::
++  page-key
  |=  pax=path
  ^-  @ta
  (crip (weld "p-" (hex-16 (shax (jam pax)))))
::  +cookie-name: per-page cookie name so readers can unlock multiple posts.
::
++  cookie-name
  |=  pax=path
  ^-  @t
  (crip (weld "lattice_pw_" (hex-16 (shax (jam pax)))))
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
::  +cookie-code: extract the @uv unlock code for pax from an HTTP Cookie header.
::
++  cookie-code
  |=  [header=@t pax=path]
  ^-  (unit @uv)
  =/  want=tape  (trip (cookie-name pax))
  =/  parts=(list tape)  (split-char ';' (trip header))
  |-  ^-  (unit @uv)
  ?~  parts  ~
  =/  pair=tape  (trim-ws i.parts)
  =/  eq=(unit @ud)  (find "=" pair)
  ?~  eq  $(parts t.parts)
  =/  k=tape  (trim-ws (scag u.eq pair))
  ?.  =(want k)  $(parts t.parts)
  =/  v=tape  (trim-ws (slag +(u.eq) pair))
  ::  strip optional surrounding quotes
  =?  v  ?~(v | &((gte (lent v) 2) =('"' i.v) =('"' (rear v))))
    (scag (sub (lent v) 2) (slag 1 v))
  (slaw %uv (crip v))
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
::  +takes-bitcoin: whether /paywall/config has enough fields to create invoices.
::
++  takes-bitcoin
  |=  cfg=(map @t @t)
  ^-  ?
  ?&  !=('' (~(gut by cfg) 'btcpay-url' ''))
      !=('' (~(gut by cfg) 'btcpay-store' ''))
      !=('' (~(gut by cfg) 'btcpay-key' ''))
  ==
::  +http-url-ok: check that a non-empty URL starts with http:// or https://
::  and contains no whitespace or control characters.
::
++  http-url-ok
  |=  u=@t
  ^-  ?
  =/  t=tape  (trip u)
  ?:  =(~ t)  &
  ?.  |(=("https://" (scag 8 t)) =("http://" (scag 7 t)))  |
  %+  levy  t
  |=(c=@tD &((gth c 32) (lth c 127)))
::  +has-url-word: detect any token containing :// or /apps/lattice/ so
::  auto-generated teasers never leak paid media links.
::
++  has-url-word
  |=  t=tape
  ^-  ?
  ?|  ?=(^ (find "://" t))
      ?=(^ (find "![" t))
      ?=(^ (find "](" t))
      ?=(^ (find "/apps/lattice/" t))
  ==
::  +safe-teaser: return the creator's custom teaser (if set) or a safe,
::  URL-free plain-text excerpt from the page body. Paid S3 audio/video URLs
::  never appear in an auto-extracted teaser.
::
++  safe-teaser
  |=  [cfg=paywall-cfg body=@t]
  ^-  @t
  =/  custom=tape  (trim-ws (trip teaser.cfg))
  ?:  ?=(^ custom)  (crip (scag max-teaser `tape`custom))
  =/  lines=(list tape)  (split-char '\0a' (trip body))
  =/  acc=tape  ~
  |-  ^-  @t
  ?~  lines
    (crip (scag 240 acc))
  =/  ln=tape  (trim-ws i.lines)
  ?:  ?|  =(~ ln)
          =("#" (scag 1 ln))
          =("=>" (scag 2 ln))
          =("```" (scag 3 ln))
          (has-url-word ln)
      ==
    $(lines t.lines)
  ::  strip leading blockquote marker for clean preview text
  =?  ln  =("> " (scag 2 ln))  (trim-ws (slag 2 ln))
  =?  ln  =(">" (scag 1 ln))   (trim-ws (slag 1 ln))
  ?:  =(~ ln)  $(lines t.lines)
  =/  joined=tape  ?:(=(~ acc) ln (weld acc `tape`[' ' ln]))
  ?:  (gte (lent joined) 240)
    (crip (weld (scag 237 joined) `tape`"..."))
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
  =/  cfg=paywall-cfg  [en amt u.cur ts]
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
::  +merge-config: merge owner POST JSON into stored /paywall/config.
::  Blank secret fields keep stored values; clear_bitcoin=true wipes BTCPay.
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
  ::  keep existing secrets when incoming field is blank, unless explicitly cleared
  =/  has-k=?   (~(has by p.u.jon) 'btcpay_key')
  =/  has-h=?   (~(has by p.u.jon) 'btcpay_hook')
  =/  clear-h=?  (gb u.jon 'clear_hook')
  =/  final-k=@t
    ?:  !=('' key)  key
    ?:  &(has-k ?=([~ ~] (~(get by p.u.jon) 'btcpay_key')))  ''
    (~(gut by old) 'btcpay-key' '')
  =/  final-h=@t
    ?:  clear-h  ''
    ?:  !=('' hook)  hook
    ?:  &(has-h ?=([~ ~] (~(get by p.u.jon) 'btcpay_hook')))  ''
    (~(gut by old) 'btcpay-hook' '')
  =/  next=(map @t @t)  old
  =.  next  ?:(=('' url) (~(del by next) 'btcpay-url') (~(put by next) 'btcpay-url' url))
  =.  next  ?:(=('' store) (~(del by next) 'btcpay-store') (~(put by next) 'btcpay-store' store))
  =.  next  ?:(=('' final-k) (~(del by next) 'btcpay-key') (~(put by next) 'btcpay-key' final-k))
  =.  next  ?:(=('' final-h) (~(del by next) 'btcpay-hook') (~(put by next) 'btcpay-hook' final-h))
  =.  next  ?:(=('' site) (~(del by next) 'site') (~(put by next) 'site' site))
  [%& next]
--
