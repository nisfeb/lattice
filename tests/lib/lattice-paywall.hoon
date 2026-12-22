::  Unit tests for /lib/lattice-paywall: validation, hashing, cookies,
::  unlock idempotency, safe media-free teaser extraction, pub stubs, and config.
::
/+  *test, lpw=lattice-paywall
|%
++  test-active-and-sane
  ;:  weld
    (expect !>((active:lpw [& 5.000 %sats ''])))
    (expect !>(!(active:lpw [| 5.000 %sats ''])))
    (expect !>(!(active:lpw [& 0 %sats ''])))
    (expect !>((sane-cfg:lpw [& 5.000 %sats 'Listen to ep 1'])))
    (expect !>((sane-cfg:lpw [& 500 %usd ''])))
    (expect !>((sane-cfg:lpw [| 0 %sats ''])))
    (expect !>(!(sane-cfg:lpw [& 0 %sats ''])))
    (expect !>(!(sane-cfg:lpw [& 3.000.000.000 %sats ''])))
    (expect !>(!(sane-cfg:lpw [& 20.000.000 %usd ''])))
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
++  test-cookie-and-unlocks
  =/  pax=path  /posts/ep-1
  =/  other=path  /posts/ep-2
  =/  code=@uv  0v1a2b3.4c5d6
  =/  cn=@t  (cookie-name:lpw pax)
  =/  hdr=@t  (rap 3 'urbauth=~zod=abc; ' cn '=' (scot %uv code) '; theme=dark' ~)
  =/  rec0=unlock-rec:lpw  *unlock-rec:lpw
  =/  rec1=unlock-rec:lpw  (record-unlock:lpw rec0 code 5.000 %sats)
  ::  re-recording the same code (e.g. webhook + return) must be idempotent
  =/  rec2=unlock-rec:lpw  (record-unlock:lpw rec1 code 5.000 %sats)
  ;:  weld
    (expect-eq !>(`(unit @uv)`[~ code]) !>((cookie-code:lpw hdr pax)))
    (expect-eq !>(`(unit @uv)`~) !>((cookie-code:lpw hdr other)))
    (expect-eq !>(`(unit @uv)`[~ code]) !>((parse-code:lpw (rap 3 '  ' (scot %uv code) '  ' ~))))
    (expect !>(!(is-unlocked:lpw rec0 code)))
    (expect !>((is-unlocked:lpw rec1 code)))
    (expect !>(!(is-unlocked:lpw rec1 0v9999)))
    (expect-eq !>(1) !>(count.rec2))
    (expect-eq !>(5.000) !>(sats-total.rec2))
  ==
++  test-safe-teaser-strips-media-urls
  =/  body=@t
    '''
    # Secret Podcast Episode

    > A deep dive into sovereign publishing.

    ![Episode 1 Audio](https://s3.example.com/lattice/secret-file.m4a)

    Listen here: https://s3.example.com/lattice/secret-video.mp4
    '''
  =/  auto=@t  (safe-teaser:lpw [& 5.000 %sats ''] body)
  =/  custom=@t  (safe-teaser:lpw [& 5.000 %sats 'Custom preview text'] body)
  ;:  weld
    (expect-eq !>('A deep dive into sovereign publishing.') !>(auto))
    (expect-eq !>('Custom preview text') !>(custom))
    (expect !>(?=(~ (find "s3.example.com" (trip auto)))))
  ==
++  test-pub-stub
  =/  body=@t  '# Ep 1\0a\0a![Audio](https://s3.example.com/secret.m4a)\0a\0aGreat episode.'
  =/  stub=@t  (pub-stub:lpw 'Ep 1' [& 2.500 %sats 'Bonus episode preview'] body 'https://ship.test/apps/lattice/c/posts/ep1')
  =/  st=tape  (trip stub)
  ;:  weld
    (expect !>(?=(^ (find "# Ep 1" st))))
    (expect !>(?=(^ (find "Bonus episode preview" st))))
    (expect !>(?=(^ (find "2,500 sats" st))))
    (expect !>(?=(^ (find "https://ship.test/apps/lattice/c/posts/ep1" st))))
    (expect !>(?=(~ (find "s3.example.com" st))))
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
++  test-config-merge-and-masking
  =/  r1  (merge-config:lpw ~ '{"btcpay_url":"https://btc.ex","btcpay_store":"st1","btcpay_key":"secret1","btcpay_hook":"wh1","site_url":"https://ship.ex"}')
  ?.  ?=(%& -.r1)  (expect !>(|))
  ::  blank key/hook on second save preserves stored secrets
  =/  r2  (merge-config:lpw p.r1 '{"btcpay_url":"https://btc.ex","btcpay_store":"st2","btcpay_key":"","btcpay_hook":"","site_url":"https://ship.ex"}')
  ?.  ?=(%& -.r2)  (expect !>(|))
  ::  bad URL scheme is rejected
  =/  r3  (merge-config:lpw p.r2 '{"btcpay_url":"javascript:alert(1)","btcpay_store":"st2"}')
  ::  status JSON must never contain secrets
  =/  st=@t  (en:json:html (config-status-json:lpw p.r2))
  ::  clear_bitcoin wipes BTCPay fields
  =/  r4  (merge-config:lpw p.r2 '{"clear_bitcoin":true,"site_url":"https://ship.ex"}')
  ?.  ?=(%& -.r4)  (expect !>(|))
  ;:  weld
    (expect !>((takes-bitcoin:lpw p.r2)))
    (expect-eq !>('secret1') !>((~(gut by p.r2) 'btcpay-key' '')))
    (expect-eq !>('wh1') !>((~(gut by p.r2) 'btcpay-hook' '')))
    (expect-eq !>('st2') !>((~(gut by p.r2) 'btcpay-store' '')))
    (expect !>(?=(%| -.r3)))
    (expect !>(?=(~ (find "secret1" (trip st)))))
    (expect !>(?=(~ (find "wh1" (trip st)))))
    (expect !>(!(takes-bitcoin:lpw p.r4)))
  ==
--
