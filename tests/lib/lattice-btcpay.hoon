::  Unit tests for /lib/lattice-btcpay: money formatting, Greenfield requests,
::  invoice parsing, webhook events, and RFC 4231 HMAC-SHA256 verification.
::
/+  *test, lbp=lattice-btcpay
|%
++  url    'http://127.0.0.1:3401'
++  store  'store1'
++  key    'k_test'
++  back   'https://ex.com/apps/lattice/paywall/return?tok=abc123'
++  body-json
  |=  req=request:http
  ^-  json
  =/  bod=(unit octs)  body.req
  ?~  bod  ~
  (fall (de:json:html q.u.bod) ~)
::  ==  RFC 4231 HMAC-SHA256 known-answer test
::
++  test-hmac-rfc4231
  %+  expect-eq
    !>('5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843')
  !>((hex-of:lbp (hmac-sha256:lbp 'Jefe' 'what do ya want for nothing?')))
::  ==  money formatting
::
++  test-cents-to-usd
  ;:  weld
    (expect-eq !>('0.00') !>((cents-to-usd:lbp 0)))
    (expect-eq !>('0.05') !>((cents-to-usd:lbp 5)))
    (expect-eq !>('1.00') !>((cents-to-usd:lbp 100)))
    (expect-eq !>('12.34') !>((cents-to-usd:lbp 1.234)))
  ==
++  test-sats-to-btc
  ;:  weld
    (expect-eq !>('0.00000000') !>((sats-to-btc:lbp 0)))
    (expect-eq !>('0.00000001') !>((sats-to-btc:lbp 1)))
    (expect-eq !>('0.00005000') !>((sats-to-btc:lbp 5.000)))
    (expect-eq !>('0.01000000') !>((sats-to-btc:lbp 1.000.000)))
    (expect-eq !>('1.00000000') !>((sats-to-btc:lbp 100.000.000)))
    (expect-eq !>('1.23456789') !>((sats-to-btc:lbp 123.456.789)))
  ==
::  ==  invoice builders
::
++  test-invoice-request-sats
  =/  req=request:http
    (invoice-request:lbp url store key 'posts/ep1' 'tok1' 5.000 %sats back)
  =/  jon=json  (body-json req)
  =/  meta=json  (gj:lbp jon 'metadata')
  =/  check=json  (gj:lbp jon 'checkout')
  ;:  weld
    (expect-eq !>(%'POST') !>(method.req))
    (expect-eq !>('http://127.0.0.1:3401/api/v1/stores/store1/invoices') !>(url.req))
    (expect-eq !>(`(unit @t)`[~ 'token k_test']) !>((get-header:http 'authorization' header-list.req)))
    (expect-eq !>('0.00005000') !>((gs:lbp jon 'amount')))
    (expect-eq !>('BTC') !>((gs:lbp jon 'currency')))
    (expect-eq !>('posts/ep1') !>((gs:lbp meta 'page')))
    (expect-eq !>('tok1') !>((gs:lbp meta 'tok')))
    (expect !>(!=('tok1' (gs:lbp meta 'orderId'))))
    (expect !>(!=('' (gs:lbp meta 'orderId'))))
    (expect-eq !>(back) !>((gs:lbp check 'redirectURL')))
    (expect-eq !>(`@ud`60) !>((gn:lbp check 'expirationMinutes')))
  ==
++  test-invoice-request-usd-and-slash
  =/  req=request:http
    (invoice-request:lbp 'https://btcpay.example.com/' store key 'posts/vid' 'tok2' 500 %usd back)
  =/  jon=json  (body-json req)
  ;:  weld
    (expect-eq !>('https://btcpay.example.com/api/v1/stores/store1/invoices') !>(url.req))
    (expect-eq !>('5.00') !>((gs:lbp jon 'amount')))
    (expect-eq !>('USD') !>((gs:lbp jon 'currency')))
  ==
++  test-invoice-get-request
  =/  req=request:http  (invoice-get-request:lbp url store key 'inv_9')
  ;:  weld
    (expect-eq !>(%'GET') !>(method.req))
    (expect-eq !>('http://127.0.0.1:3401/api/v1/stores/store1/invoices/inv_9') !>(url.req))
    (expect-eq !>(`(unit @t)`[~ 'token k_test']) !>((get-header:http 'authorization' header-list.req)))
    (expect-eq !>(`(unit octs)`~) !>(body.req))
  ==
::  ==  invoice & webhook parsing
::
++  settled-json
  '''
  {"id":"inv_1","checkoutLink":"https://btcpay.example.com/i/inv_1",
   "status":"Settled","amount":"0.00005000","currency":"BTC",
   "metadata":{"page":"posts/ep1","tok":"tok1"}}
  '''
++  test-read-invoice
  =/  got  (read-invoice:lbp settled-json)
  ?~  got  (expect !>(|))
  =/  non-obj-meta  (read-invoice:lbp '{"id":"inv_2","status":"New","metadata":"not-an-object"}')
  ?~  non-obj-meta  (expect !>(|))
  ;:  weld
    (expect-eq !>('inv_1') !>(id.u.got))
    (expect-eq !>('https://btcpay.example.com/i/inv_1') !>(link.u.got))
    (expect-eq !>('Settled') !>(status.u.got))
    (expect-eq !>('0.00005000') !>(amount.u.got))
    (expect-eq !>('BTC') !>(cur.u.got))
    (expect-eq !>('posts/ep1') !>(page.u.got))
    (expect-eq !>('tok1') !>(tok.u.got))
    (expect-eq !>('') !>(page.u.non-obj-meta))
    (expect-eq !>('') !>(tok.u.non-obj-meta))
  ==
++  test-read-invoice-junk
  ;:  weld
    (expect-eq !>(0) !>(?~((read-invoice:lbp 'not json') 0 1)))
    (expect-eq !>(0) !>(?~((read-invoice:lbp '{"status":"Settled"}') 0 1)))
  ==
++  test-settled
  ;:  weld
    (expect !>((settled:lbp 'Settled')))
    (expect !>(!(settled:lbp 'Processing')))
    (expect !>(!(settled:lbp 'New')))
    (expect !>(!(settled:lbp 'Expired')))
  ==
++  test-event-of
  ;:  weld
    %+  expect-eq
      !>(`(unit [type=@t id=@t])`[~ 'InvoiceSettled' 'inv_1'])
    !>((event-of:lbp '{"type":"InvoiceSettled","invoiceId":"inv_1"}'))
    (expect-eq !>(`(unit [type=@t id=@t])`~) !>((event-of:lbp '{"type":"InvoiceSettled"}')))
    (expect-eq !>(`(unit [type=@t id=@t])`~) !>((event-of:lbp 'junk')))
  ==
++  test-verify-sig
  =/  sec=@t  'Jefe'
  =/  bod=@t  'what do ya want for nothing?'
  =/  sig=@t  'sha256=5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843'
  ;:  weld
    (expect !>((verify-sig:lbp sec sig bod)))
    (expect !>(!(verify-sig:lbp 'wrong' sig bod)))
    (expect !>(!(verify-sig:lbp '' sig bod)))
    (expect !>(!(verify-sig:lbp sec 'sha256=deadbeef' bod)))
    (expect !>(!(verify-sig:lbp sec '5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843' bod)))
    (expect !>(!(verify-sig:lbp sec sig 'tampered')))
  ==
--
