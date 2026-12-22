::  lattice-btcpay: BTCPay Server Greenfield API requests and responses, pure.
::
::  Adopted from armillary's /lib/armillary-btcpay for Lattice Bitcoin paywalls.
::  Every arm builds a request:http a fiber may send, or parses a response body
::  a fiber received. Nothing performs IO, and no secrets are hardcoded.
::  Import-free so the same file compiles in both Clay (tests/lib) and
::  Grubbery's app code namespace.
::
|%
+$  currency  ?(%sats %usd)
::  ==  HMAC-SHA256 + constant-time hex comparison (from armillary-http)
::
++  hmac-sha256
  |=  [key=@t msg=@t]
  ^-  @ux
  ::  sha-256l reads a byts with its first byte most significant, while a
  ::  cord holds its first byte least significant, so swap both sides on input.
  (hmac-sha256l:hmac:crypto [(met 3 key) (swp 3 key)] [(met 3 msg) (swp 3 msg)])
++  hex-of
  |=  h=@ux
  ^-  @t
  =/  i=@ud  0
  =/  out=tape  ~
  |-  ^-  @t
  ?:  =(64 i)  (crip out)
  =/  nib=@  (cut 2 [i 1] h)
  =/  c=@t  ?:((lth nib 10) (add '0' nib) (add 87 nib))
  $(i +(i), out [c out])
++  same-hex
  |=  [a=@t b=@t]
  ^-  ?
  =/  x=tape  (trip a)
  =/  y=tape  (trip b)
  ?.  =((lent x) (lent y))  |
  =/  acc=@  0
  |-  ^-  ?
  ?~  x  =(0 acc)
  ?~  y  =(0 acc)
  $(x t.x, y t.y, acc (con acc (mix i.x i.y)))
::  ==  safe JSON getters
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
++  de-body  |=(body=@t ^-(json (fall (de:json:html body) ~)))
::  ==  money formatting for BTCPay invoices
::
::  +cents-to-usd: integer US cents as a 2-decimal string (e.g. 500 -> '5.00').
::
++  cents-to-usd
  |=  cents=@ud
  ^-  @t
  =/  whole=tape  (a-co:co (div cents 100))
  =/  rest=@ud  (mod cents 100)
  =/  pair=tape  ?:((lth rest 10) ['0' (a-co:co rest)] (a-co:co rest))
  (crip :(weld whole "." pair))
::  +sats-to-btc: integer satoshis as an 8-decimal BTC string (e.g. 5000 -> '0.00005000').
::  Using BTC with 8 decimal places works universally across all BTCPay versions
::  for both on-chain Bitcoin and Lightning invoices.
::
++  sats-to-btc
  |=  sats=@ud
  ^-  @t
  =/  whole=tape  (a-co:co (div sats 100.000.000))
  =/  rem=@ud  (mod sats 100.000.000)
  =/  raw=tape  (a-co:co rem)
  =/  pad=@ud  ?:((gte (lent raw) 8) 0 (sub 8 (lent raw)))
  (crip :(weld whole "." (reap pad '0') raw))
::  ==  HTTP helpers
::
++  heads
  |=  key=@t
  ^-  (list [@t @t])
  :~  ['authorization' (rap 3 'token ' key ~)]
      ['content-type' 'application/json']
  ==
++  auth-only
  |=  key=@t
  ^-  (list [@t @t])
  ~[['authorization' (rap 3 'token ' key ~)]]
++  at
  |=  [base=@t leaf=@t]
  ^-  @t
  =/  b=tape  (trip base)
  =/  trimmed=tape  ?:(&(?=(^ b) =('/' (rear `tape`b))) (snip `tape`b) b)
  (crip (weld trimmed (trip leaf)))
++  invoices-at
  |=  [url=@t store=@t]
  ^-  @t
  (at url (rap 3 '/api/v1/stores/' store '/invoices' ~))
::  ==  invoices
::
::  +invoice-request: create one BTCPay invoice to unlock a paywalled page.
::  page and tok ride in metadata so return/webhook verification binds the
::  settled invoice strictly to the requested page and unlock token.
::
++  invoice-request
  |=  $:  url=@t
          store=@t
          key=@t
          page=@t
          tok=@t
          amount=@ud
          =currency
          redirect=@t
      ==
  ^-  request:http
  =/  amt=@t
    ?-  currency
      %sats  (sats-to-btc amount)
      %usd   (cents-to-usd amount)
    ==
  =/  cur=@t
    ?-  currency
      %sats  'BTC'
      %usd   'USD'
    ==
  ::  Use an HMAC-derived orderId for buyer-facing receipts and order summaries;
  ::  metadata.tok stays internal to the merchant's BTCPay invoice record for
  ::  server-side webhook reconciliation.
  =/  oid=@t  (crip (scag 16 (trip (hex-of (hmac-sha256 'lattice-order' tok)))))
  =/  meta=json
    %-  pairs:enjs:format
    :~  ['page' s+page]
        ['tok' s+tok]
        ['orderId' s+oid]
        ['itemDesc' s+(rap 3 'Unlock ' page ~)]
    ==
  =/  check=json
    %-  pairs:enjs:format
    :~  ['redirectURL' s+redirect]
        ['redirectAutomatically' b+&]
        ['expirationMinutes' (numb:enjs:format 60)]
    ==
  =/  doc=json
    %-  pairs:enjs:format
    :~  ['amount' s+amt]
        ['currency' s+cur]
        ['metadata' meta]
        ['checkout' check]
    ==
  =/  body=octs  (as-octs:mimes:html (en:json:html doc))
  [%'POST' (invoices-at url store) (heads key) `body]
::  +invoice-get-request: read an invoice back directly from BTCPay.
::  This is the source of truth; webhook and redirect params are never trusted.
::
++  invoice-get-request
  |=  [url=@t store=@t key=@t id=@t]
  ^-  request:http
  =/  full=@t  (rap 3 (invoices-at url store) '/' id ~)
  [%'GET' full (auth-only key) ~]
::  +read-invoice: parse a BTCPay invoice JSON body.
::
++  read-invoice
  |=  body=@t
  ^-  (unit [id=@t link=@t status=@t amount=@t cur=@t page=@t tok=@t])
  =/  jon=json  (de-body body)
  ?.  ?=([%o *] jon)  ~
  =/  id=@t  (gs jon 'id')
  ?:  =('' id)  ~
  =/  meta=json  (gj jon 'metadata')
  :-  ~
  :*  id
      (gs jon 'checkoutLink')
      (gs jon 'status')
      (gs jon 'amount')
      (gs jon 'currency')
      (gs meta 'page')
      (gs meta 'tok')
  ==
::  +settled: only Settled means payment is final (Processing is unconfirmed).
::
++  settled     |=(status=@t ^-(? =('Settled' status)))
++  processing  |=(status=@t ^-(? =('Processing' status)))
::  ==  webhooks
::
::  +event-of: extract only the event type and invoiceId from a webhook body.
::  The invoice is always read back from BTCPay by id before unlocking anything.
::
++  event-of
  |=  body=@t
  ^-  (unit [type=@t id=@t])
  =/  jon=json  (de-body body)
  ?.  ?=([%o *] jon)  ~
  =/  type=@t  (gs jon 'type')
  ?:  =('' type)  ~
  =/  id=@t  (gs jon 'invoiceId')
  ?:  =('' id)  ~
  `[type id]
::  +verify-sig: verify BTCPay-Sig header ("sha256=<hex>") in constant time.
::
++  verify-sig
  |=  [secret=@t header=@t body=@t]
  ^-  ?
  ?:  =('' secret)  |
  =/  h=tape  (trip header)
  ?.  =("sha256=" (scag 7 h))  |
  =/  got=@t  (crip (cass (slag 7 h)))
  (same-hex (hex-of (hmac-sha256 secret body)) got)
--
