::  Unit tests for /lib/lattice-paywall: validation, hashing, cookies,
::  stable pid survival across moves, caps, safe teaser extraction, and config.
::
/+  *test, lpw=lattice-paywall
|%
++  test-active-and-sane
  ;:  weld
    (expect !>((active:lpw [& 5.000 %sats '' 0v1])))
    (expect !>(!(active:lpw [| 5.000 %sats '' 0v1])))
    (expect !>(!(active:lpw [& 0 %sats '' 0v1])))
    (expect !>((sane-cfg:lpw [& 5.000 %sats 'Listen to ep 1' 0v1])))
    (expect !>((sane-cfg:lpw [& 500 %usd '' 0v1])))
    (expect !>((sane-cfg:lpw [| 0 %sats '' 0v0])))
    (expect !>(!(sane-cfg:lpw [& 0 %sats '' 0v0])))
    (expect !>(!(sane-cfg:lpw [& 3.000.000.000 %sats '' 0v0])))
    (expect !>(!(sane-cfg:lpw [& 20.000.000 %usd '' 0v0])))
  ==
++  test-format-price
  ;:  weld
    (expect-eq !>("500 sats") !>((format-price:lpw 500 %sats)))
    (expect-eq !>("5,000 sats") !>((format-price:lpw 5.000 %sats)))
    (expect-eq !>("1,250,000 sats") !>((format-price:lpw 1.250.000 %sats)))
    (expect-eq !>("$5.00") !>((format-price:lpw 500 %usd)))
    (expect-eq !>("$0.99") !>((format-price:lpw 99 %usd)))
    (expect-eq !>("$1,234.05") !>((format-price:lpw 123.405 %usd)))
  ==
++  test-cookie-pid-and-unlocks
  =/  pax=path  /posts/ep-1
  =/  moved=path  /archive/ep-1
  =/  pid=@uv  0v12345.abcde
  =/  other-pid=@uv  0v99999.11111
  =/  code=@uv  0v1a2b3.4c5d6
  =/  code2=@uv  0v2b3c4.5d6e7
  =/  cn=@t  (cookie-name:lpw pid pax)
  ::  cookie survives rename when pid is carried; quoted values and spaces work
  =/  hdr=@t  (rap 3 'urbauth=~zod=abc;  ' cn ' = "' (scot %uv code) '" ; theme=dark' ~)
  =/  rec0=unlock-rec:lpw  *unlock-rec:lpw
  =/  rec1=unlock-rec:lpw  (record-unlock:lpw rec0 code 5.000 %sats)
  ::  re-recording the same code (e.g. webhook + return) must be idempotent
  =/  rec2=unlock-rec:lpw  (record-unlock:lpw rec1 code 5.000 %sats)
  ::  USD unlock increments cents-total cleanly
  =/  rec3=unlock-rec:lpw  (record-unlock:lpw rec2 code2 500 %usd)
  ;:  weld
    (expect-eq !>((pid-key:lpw pid pax)) !>((pid-key:lpw pid moved)))
    (expect-eq !>(`(unit @uv)`[~ code]) !>((cookie-code:lpw hdr pid moved)))
    (expect-eq !>(`(unit @uv)`~) !>((cookie-code:lpw hdr other-pid pax)))
    (expect-eq !>(`(unit @uv)`[~ code]) !>((parse-code:lpw (rap 3 '  ' (scot %uv code) '  ' ~))))
    (expect !>(!(is-unlocked:lpw rec0 code)))
    (expect !>((is-unlocked:lpw rec1 code)))
    (expect !>(!(is-unlocked:lpw rec1 0v9999)))
    (expect-eq !>(1) !>(count.rec2))
    (expect-eq !>(5.000) !>(sats-total.rec2))
    (expect-eq !>(2) !>(count.rec3))
    (expect-eq !>(500) !>(cents-total.rec3))
  ==
++  test-checkout-caps
  =/  now=@da  ~2026.12.21..12.00.00
  =/  lnk=@t   'https://btc.ex/i/1'
  =/  fresh=pending-pay:lpw       [/posts/a 0v1 'i1' lnk 'cli1' 0v2 5.000 %sats (sub now ~m2) | |]
  =/  settled-p=pending-pay:lpw   [/posts/a 0v1 'i2' lnk 'cli1' 0v3 5.000 %sats (sub now ~m10) & &]
  =/  expired-p=pending-pay:lpw   [/posts/a 0v1 'i9' lnk 'cli1' 0v9 5.000 %sats (sub now ~m10) | &]
  =/  stale-p=pending-pay:lpw     [/posts/a 0v1 'i3' lnk 'cli1' 0v4 5.000 %sats (sub now ~h3) | |]
  =/  proc-p=pending-pay:lpw      [/posts/a 0v1 'i6' lnk 'cli1' 0v8 5.000 %sats (sub now ~h3) & |]
  =/  old-open=pending-pay:lpw    [/posts/a 0v1 'i4' lnk 'cli1' 0v5 5.000 %sats (sub now ~d3) | |]
  =/  old-closed=pending-pay:lpw  [/posts/a 0v1 'i5' lnk 'cli1' 0v6 5.000 %sats (sub now ~d8) & &]
  =/  old-res=pending-pay:lpw     [/posts/a 0v1 '' '' 'cli1' 0v7 5.000 %sats (sub now ~m10) | |]
  =/  cli-full=(list pending-pay:lpw)    (reap pending-client-max:lpw fresh)
  =/  burst-full=(list pending-pay:lpw)  (reap pending-burst-max:lpw fresh(who 'other'))
  =/  total-full=(list pending-pay:lpw)  (reap pending-total-max:lpw settled-p)
  =/  ev-list=(list [tok=@ta p=pending-pay:lpw])
    [[%t-oldest stale-p(at (sub now ~h4))] [%t-proc proc-p(at (sub now ~h6))] [%t-paid settled-p] (reap (sub pending-total-max:lpw 3) [%t-new fresh])]
  =/  ev-expired-first=(list [tok=@ta p=pending-pay:lpw])
    [[%t-exp expired-p] [%t-oldest stale-p(at (sub now ~h4))] [%t-paid settled-p] (reap (sub pending-total-max:lpw 3) [%t-new fresh])]
  =/  ck-name=@t  (checkout-cookie-name:lpw 0v1 /posts/a)
  =/  ck-hdr=@t   (rap 3 ck-name '=t-abc123; other=1' ~)
  ;:  weld
    (expect !>((pending-live:lpw fresh now)))
    (expect !>((pending-live:lpw settled-p now)))
    (expect !>(!(pending-live:lpw old-open now)))
    (expect !>(!(pending-live:lpw old-closed now)))
    (expect !>(!(pending-live:lpw old-res now)))
    (expect !>((can-checkout:lpw (reap pending-client-max:lpw settled-p) 'cli1' now)))
    (expect !>((can-checkout:lpw (reap pending-client-max:lpw stale-p) 'cli1' now)))
    (expect !>(!(can-checkout:lpw cli-full 'cli1' now)))
    ::  per-client cap on cli1 never locks out cli2 or loopback ('')
    (expect !>((can-checkout:lpw cli-full 'cli2' now)))
    (expect !>((can-checkout:lpw cli-full '' now)))
    ::  short-window global burst cap protects BTCPay even for loopback ('')
    (expect !>(!(can-checkout:lpw burst-full '' now)))
    (expect !>((can-checkout:lpw (reap pending-burst-max:lpw stale-p) '' now)))
    ::  total retained cap bounds live records, never deadlocking on expired records
    (expect !>(!(can-checkout:lpw total-full 'cli2' now)))
    (expect !>((can-checkout:lpw (reap pending-total-max:lpw old-open) 'cli1' now)))
    (expect !>((can-checkout:lpw (reap pending-total-max:lpw old-closed) 'cli1' now)))
    (expect !>((can-checkout:lpw (reap pending-total-max:lpw old-res) 'cli1' now)))
    ::  eviction prioritizes expired (!paid) first, then abandoned unpaid (>65m),
    ::  protects fresh paid unlocks (<24h claim grace) and Processing invoices
    (expect-eq !>(`(list @ta)`~[%t-oldest]) !>((evict-candidates:lpw ev-list now)))
    (expect-eq !>(`(list @ta)`~[%t-exp]) !>((evict-candidates:lpw ev-expired-first now)))
    (expect-eq !>(`(list @ta)`~) !>((evict-candidates:lpw (reap pending-total-max:lpw [%t-paid settled-p]) now)))
    (expect-eq !>(`(list @ta)`~) !>((evict-candidates:lpw (reap pending-total-max:lpw [%t-proc proc-p]) now)))
    ::  checkout cookie parsing and same-browser open invoice reuse
    (expect-eq !>(`(unit @ta)`[~ %t-abc123]) !>((checkout-cookie-tok:lpw ck-hdr 0v1 /posts/a)))
    (expect !>((reusable-pending:lpw fresh 0v1 /posts/a 5.000 %sats now)))
    (expect !>(!(reusable-pending:lpw settled-p 0v1 /posts/a 5.000 %sats now)))
    (expect !>(!(reusable-pending:lpw stale-p 0v1 /posts/a 5.000 %sats now)))
    (expect !>(!(reusable-pending:lpw fresh 0v1 /posts/a 9.000 %sats now)))
  ==
++  test-safe-teaser-strips-media-and-html
  =/  body=@t
    '''
    # Secret Podcast Episode

    > A deep dive into sovereign publishing.

    ![Episode 1 Audio](https://s3.example.com/lattice/secret-file.m4a)
    <audio controls src="media/ep1.mp3"></audio>
    <a href="https://s3.example.com/v.mp4">Watch</a>
    Protocol relative //cdn.example.com/audio.ogg
    Bare www.example.com/secret.mp4
    Listen here: https://s3.example.com/lattice/secret-video.mp4
    '''
  =/  auto=@t  (safe-teaser:lpw [& 5.000 %sats '' 0v1] body)
  =/  long-t=@t  (crip (reap 700 'x'))
  =/  capped=@t  (safe-teaser:lpw [& 5.000 %sats long-t 0v1] body)
  ::  UTF-8 multibyte sequence clipping (3-byte CJK chars: 0xe3 0x81 0x82 + 0xe3 0x81 0x84)
  =/  one=tape  (trip 0x82.81e3)
  =/  cjk=tape  (weld one (trip 0x84.81e3))
  ;:  weld
    (expect-eq !>('A deep dive into sovereign publishing.') !>(auto))
    (expect !>(?=(~ (find "s3.example.com" (trip auto)))))
    (expect !>(?=(~ (find "media/ep1" (trip auto)))))
    (expect !>(?=(~ (find "cdn.example.com" (trip auto)))))
    (expect !>(?=(~ (find "www.example.com" (trip auto)))))
    (expect-eq !>(max-teaser:lpw) !>((met 3 capped)))
    (expect-eq !>(~) !>((utf8-clip:lpw 2 cjk)))
    (expect-eq !>(one) !>((utf8-clip:lpw 3 cjk)))
    (expect-eq !>(one) !>((utf8-clip:lpw 4 cjk)))
    (expect-eq !>(one) !>((utf8-clip:lpw 5 cjk)))
    (expect-eq !>(cjk) !>((utf8-clip:lpw 6 cjk)))
  ==
++  test-pub-stub
  =/  body=@t  '# Ep 1\0a\0a![Audio](https://s3.example.com/secret.m4a)\0a\0aGreat episode.'
  =/  stub=@t  (pub-stub:lpw 'Ep 1' [& 2.500 %sats 'Bonus episode preview' 0v1] body 'https://ship.test/apps/lattice/c/posts/ep1')
  =/  stub-no-url=@t  (pub-stub:lpw 'Ep 1' [& 2.500 %sats '' 0v1] body '')
  =/  st=tape  (trip stub)
  ;:  weld
    (expect !>(?=(^ (find "# Ep 1" st))))
    (expect !>(?=(^ (find "Bonus episode preview" st))))
    (expect !>(?=(^ (find "2,500 sats" st))))
    (expect !>(?=(^ (find "https://ship.test/apps/lattice/c/posts/ep1" st))))
    (expect !>(?=(~ (find "s3.example.com" st))))
    (expect !>(?=(^ (find "creator's web publication" (trip stub-no-url)))))
  ==
++  test-cfg-json-roundtrip
  =/  raw=@t  '{"enabled":true,"amount":5000,"currency":"sats","teaser":"Free intro"}'
  =/  parsed=(unit paywall-cfg:lpw)  (parse-cfg-json:lpw raw)
  ?~  parsed  (expect !>(|))
  =/  bad=@t  '{"enabled":true,"amount":0,"currency":"sats","teaser":""}'
  ;:  weld
    (expect !>(enabled.u.parsed))
    (expect-eq !>(5.000) !>(amount.u.parsed))
    (expect-eq !>(%sats) !>(currency.u.parsed))
    (expect-eq !>('Free intro') !>(teaser.u.parsed))
    (expect-eq !>(`(unit paywall-cfg:lpw)`~) !>((parse-cfg-json:lpw bad)))
  ==
++  test-http-url-ok
  ;:  weld
    (expect !>((http-url-ok:lpw '')))
    (expect !>((http-url-ok:lpw 'https://btcpay.example.com')))
    (expect !>((http-url-ok:lpw 'http://127.0.0.1:3401')))
    (expect !>(!(http-url-ok:lpw 'https://')))
    (expect !>(!(http-url-ok:lpw 'http://')))
    (expect !>(!(http-url-ok:lpw 'javascript:alert(1)')))
    (expect !>(!(http-url-ok:lpw 'https://bad url.example.com')))
    (expect !>(!(http-url-ok:lpw 'https://bad\0a.example.com')))
  ==
++  test-config-merge-url-change-and-nulls
  =/  r1  (merge-config:lpw ~ '{"btcpay_url":"https://btc.ex","btcpay_store":"st1","btcpay_key":"secret1","btcpay_hook":"wh1","site_url":"https://ship.ex"}')
  ?.  ?=(%& -.r1)  (expect !>(|))
  ::  same URL (ignoring trailing slash/case) with blank key/hook preserves stored secrets
  =/  r2  (merge-config:lpw p.r1 '{"btcpay_url":"HTTPS://BTC.EX/","btcpay_store":"st2","btcpay_key":"","btcpay_hook":"","site_url":"https://ship.ex"}')
  ?.  ?=(%& -.r2)  (expect !>(|))
  ::  changing btcpay_url drops stored key and hook unless newly provided (prevents exfiltration)
  =/  r-swap  (merge-config:lpw p.r2 '{"btcpay_url":"https://evil.ex","btcpay_store":"st2","btcpay_key":"","btcpay_hook":"","site_url":"https://ship.ex"}')
  ?.  ?=(%& -.r-swap)  (expect !>(|))
  ::  null key and clear_hook explicitly clear secrets
  =/  r-null  (merge-config:lpw p.r2 '{"btcpay_url":"https://btc.ex","btcpay_store":"st2","btcpay_key":null,"clear_hook":true}')
  ?.  ?=(%& -.r-null)  (expect !>(|))
  ::  bad URL scheme is rejected
  =/  r3  (merge-config:lpw p.r2 '{"btcpay_url":"javascript:alert(1)","btcpay_store":"st2"}')
  ::  status JSON must never contain secrets
  =/  st=@t  (en:json:html (config-status-json:lpw p.r2))
  ::  clear_bitcoin wipes BTCPay fields
  =/  r4  (merge-config:lpw p.r2 '{"clear_bitcoin":true,"site_url":"https://ship.ex"}')
  ?.  ?=(%& -.r4)  (expect !>(|))
  ::  missing site_url must not be marked ready (prevents Host-header redirects)
  =/  r-nosite  (merge-config:lpw ~ '{"btcpay_url":"https://btc.ex","btcpay_store":"st1","btcpay_key":"secret1","site_url":""}')
  ?.  ?=(%& -.r-nosite)  (expect !>(|))
  ;:  weld
    (expect !>((takes-bitcoin:lpw p.r2)))
    (expect !>(!(takes-bitcoin:lpw p.r-nosite)))
    (expect-eq !>('secret1') !>((~(gut by p.r2) 'btcpay-key' '')))
    (expect-eq !>('wh1') !>((~(gut by p.r2) 'btcpay-hook' '')))
    (expect-eq !>('') !>((~(gut by p.r-swap) 'btcpay-key' '')))
    (expect-eq !>('') !>((~(gut by p.r-swap) 'btcpay-hook' '')))
    (expect !>(!(takes-bitcoin:lpw p.r-swap)))
    (expect-eq !>('') !>((~(gut by p.r-null) 'btcpay-key' '')))
    (expect-eq !>('') !>((~(gut by p.r-null) 'btcpay-hook' '')))
    (expect !>(?=(%| -.r3)))
    (expect !>(?=(~ (find "secret1" (trip st)))))
    (expect !>(?=(~ (find "wh1" (trip st)))))
    (expect !>(!(takes-bitcoin:lpw p.r4)))
  ==
++  test-client-bucket-key-proxy-and-ipv6
  =/  k-v4=@t    (client-bucket-key:lpw [%ipv4 .203.0.113.5] ~)
  =/  k-loop=@t  (client-bucket-key:lpw [%ipv4 .127.0.0.1] ~)
  =/  k-real=@t
    (client-bucket-key:lpw [%ipv4 .127.0.0.1] ~[['X-Real-IP' '203.0.113.5']])
  ::  Rightmost X-Forwarded-For entry wins over attacker-supplied leftmost entry
  =/  k-xff-a=@t
    (client-bucket-key:lpw [%ipv4 .127.0.0.1] ~[['X-Forwarded-For' '198.51.100.1, 203.0.113.5']])
  =/  k-xff-b=@t
    (client-bucket-key:lpw [%ipv6 `@is`1] ~[['x-forwarded-for' '198.51.100.99, 203.0.113.5']])
  ::  Two IPv6 hosts in the same /64 prefix map to the same bucket; different /64 differs
  =/  k-v6-a=@t
    (client-bucket-key:lpw [%ipv6 .2001.db8.0.1.0.0.0.1] ~)
  =/  k-v6-b=@t
    (client-bucket-key:lpw [%ipv6 .2001.db8.0.1.ffff.ffff.ffff.fffe] ~)
  =/  k-v6-c=@t
    (client-bucket-key:lpw [%ipv6 .2001.db8.0.2.0.0.0.1] ~)
  =/  k-v6-hdr=@t
    (client-bucket-key:lpw [%ipv4 .127.0.0.1] ~[['x-real-ip' '[2001:db8:0:1::42]:54321']])
  ::  IPv4-mapped IPv6 ::ffff:203.0.113.5 matches direct IPv4 203.0.113.5
  =/  k-v4m=@t
    (client-bucket-key:lpw [%ipv4 .127.0.0.1] ~[['x-real-ip' '::ffff:203.0.113.5']])
  ;:  weld
    (expect !>(!=('' k-v4)))
    (expect-eq !>('') !>(k-loop))
    (expect-eq !>(k-v4) !>(k-real))
    (expect-eq !>(k-v4) !>(k-xff-a))
    (expect-eq !>(k-v4) !>(k-xff-b))
    (expect !>(!=('' k-v6-a)))
    (expect-eq !>(k-v6-a) !>(k-v6-b))
    (expect !>(!=(k-v6-a k-v6-c)))
    (expect-eq !>(k-v6-a) !>(k-v6-hdr))
    (expect-eq !>(k-v4) !>(k-v4m))
  ==
--
