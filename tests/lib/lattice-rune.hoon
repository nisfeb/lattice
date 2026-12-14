::  Unit tests for /lib/lattice-rune. Run with:
::    scripts/offline-tests.sh lattice-rune
::
/+  *test, *lattice-rune
|%
++  sample-sha-a
  '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef'
++  sample-sha-b
  'fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210'
++  sample-sha-c
  'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
++  mk-file-json
  |=  [nam=@t fil=@t sha=@t len=@ud typ=@t enc=(unit @t)]
  ^-  json
  %-  pairs:enjs:format
  :~  ['name' s+nam]
      ['file' s+fil]
      ['sha256' s+sha]
      ['size' (numb:enjs:format len)]
      ['type' s+typ]
      ['encoding' ?~(enc ~ s+u.enc)]
  ==
++  test-default-routes
  ;:  weld
    (expect-eq !>('/apps/lattice/rune') !>(default-ui-href))
    (expect-eq !>('/apps/lattice/app') !>(classic-ui-href))
  ==
++  test-safe-asset-name
  ;:  weld
    (expect-eq !>(&) !>((safe-asset-name 'app.js')))
    (expect-eq !>(&) !>((safe-asset-name 'app_bg.wasm.gz')))
    (expect-eq !>(&) !>((safe-asset-name 's-rune-bridge.js')))
    (expect-eq !>(&) !>((safe-asset-name 'Inter-Regular.ttf.gz')))
    (expect-eq !>(|) !>((safe-asset-name '')))
    (expect-eq !>(|) !>((safe-asset-name '.hidden')))
    (expect-eq !>(|) !>((safe-asset-name '-flag')))
    (expect-eq !>(|) !>((safe-asset-name '../secret')))
    (expect-eq !>(|) !>((safe-asset-name 'a/b.js')))
    (expect-eq !>(|) !>((safe-asset-name 'a..b.js')))
    (expect-eq !>(|) !>((safe-asset-name 'bad name.js')))
  ==
++  test-is-sha256
  ;:  weld
    (expect-eq !>(&) !>((is-sha256 sample-sha-a)))
    (expect-eq !>(|) !>((is-sha256 '0123')))
    (expect-eq !>(|) !>((is-sha256 'ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789')))
    (expect-eq !>(|) !>((is-sha256 'zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz')))
  ==
++  test-parse-manifest-valid-and-roundtrip
  =/  j=json
    %-  pairs:enjs:format
    :~  ['version' s+'1.0.61']
        :-  'files'
        :-  %a
        :~  (mk-file-json 'app.js' 'app.js' sample-sha-a 150.000 'application/javascript' ~)
            (mk-file-json 'app_bg.wasm' 'app_bg.wasm.gz' sample-sha-b 5.900.000 'application/wasm' `'gzip')
            (mk-file-json 'Inter-Regular.ttf' 'Inter-Regular.ttf.gz' sample-sha-c 180.000 'font/ttf' `'gzip')
        ==
    ==
  =/  parsed=(unit rune-manifest)  (parse-manifest j)
  =/  ok=?  ?=(^ parsed)
  =/  files=(list rune-file)  ?~(parsed ~ files.u.parsed)
  =/  rt=(list rune-file)  (files-from-json `(files-to-json files))
  ;:  weld
    (expect-eq !>(&) !>(ok))
    (expect-eq !>('1.0.61') !>(?~(parsed '' ver.u.parsed)))
    (expect-eq !>(3) !>((lent files)))
    (expect-eq !>(6.230.000) !>((total-bytes files)))
    (expect-eq !>(files) !>(rt))
    (expect-eq !>(`sample-sha-b) !>((bind (find-file files %'app_bg.wasm') |=(f=rune-file sha.f))))
    (expect-eq !>(~) !>((find-file files %'missing.js')))
  ==
++  test-parse-manifest-rejects-invalid
  =/  no-wasm=json
    %-  pairs:enjs:format
    :~  ['version' s+'1.0.61']
        ['files' [%a ~[(mk-file-json 'app.js' 'app.js' sample-sha-a 100 'application/javascript' ~)]]]
    ==
  =/  bad-path=json
    %-  pairs:enjs:format
    :~  ['version' s+'1.0.61']
        :-  'files'
        :-  %a
        :~  (mk-file-json 'app.js' '../app.js' sample-sha-a 100 'application/javascript' ~)
            (mk-file-json 'app_bg.wasm' 'app_bg.wasm.gz' sample-sha-b 200 'application/wasm' `'gzip')
        ==
    ==
  =/  bad-mime=json
    %-  pairs:enjs:format
    :~  ['version' s+'1.0.61']
        :-  'files'
        :-  %a
        :~  (mk-file-json 'app.js' 'app.js' sample-sha-a 100 'text/html' ~)
            (mk-file-json 'app_bg.wasm' 'app_bg.wasm.gz' sample-sha-b 200 'application/wasm' `'gzip')
        ==
    ==
  =/  dup-name=json
    %-  pairs:enjs:format
    :~  ['version' s+'1.0.61']
        :-  'files'
        :-  %a
        :~  (mk-file-json 'app.js' 'app.js' sample-sha-a 100 'application/javascript' ~)
            (mk-file-json 'app.js' 'app2.js' sample-sha-c 100 'application/javascript' ~)
            (mk-file-json 'app_bg.wasm' 'app_bg.wasm.gz' sample-sha-b 200 'application/wasm' `'gzip')
        ==
    ==
  =/  bad-enc=json
    %-  pairs:enjs:format
    :~  ['version' s+'1.0.61']
        :-  'files'
        :-  %a
        :~  (mk-file-json 'app.js' 'app.js' sample-sha-a 100 'application/javascript' `'br')
            (mk-file-json 'app_bg.wasm' 'app_bg.wasm.gz' sample-sha-b 200 'application/wasm' `'gzip')
        ==
    ==
  ;:  weld
    (expect-eq !>(~) !>((parse-manifest no-wasm)))
    (expect-eq !>(~) !>((parse-manifest bad-path)))
    (expect-eq !>(~) !>((parse-manifest bad-mime)))
    (expect-eq !>(~) !>((parse-manifest dup-name)))
    (expect-eq !>(~) !>((parse-manifest bad-enc)))
  ==
++  test-cache-control-and-mite
  ;:  weld
    (expect-eq !>('private, max-age=31536000, immutable') !>((cache-control sample-sha-a `sample-sha-a)))
    (expect-eq !>('no-cache') !>((cache-control sample-sha-a `sample-sha-b)))
    (expect-eq !>('no-cache') !>((cache-control sample-sha-a ~)))
    (expect-eq !>('no-cache') !>((cache-control '' `'')))
    (expect-eq !>(/application/wasm) !>((rune-mite 'application/wasm')))
    (expect-eq !>(/application/javascript) !>((rune-mite 'application/javascript')))
    (expect-eq !>(/font/ttf) !>((rune-mite 'font/ttf')))
  ==
++  test-should-auto-install
  ;:  weld
    ::  no source -> never install
    (expect-eq !>(|) !>((should-auto-install | | ~ '1.0.61' |)))
    ::  source present, nothing installed -> auto-install
    (expect-eq !>(&) !>((should-auto-install & | ~ '1.0.61' |)))
    ::  already busy -> do not double-start
    (expect-eq !>(|) !>((should-auto-install & & ~ '1.0.61' |)))
    ::  prior error -> wait for manual retry or reload
    (expect-eq !>(|) !>((should-auto-install & | ~ '1.0.61' &)))
    ::  already at pinned version -> no-op
    (expect-eq !>(|) !>((should-auto-install & | `'1.0.61' '1.0.61' |)))
    ::  outdated installed version -> auto-update
    (expect-eq !>(&) !>((should-auto-install & | `'1.0.60' '1.0.61' |)))
    ::  installed with empty pin (source.json dev override) -> stay installed
    (expect-eq !>(|) !>((should-auto-install & | `'1.0.61' '' |)))
  ==
++  test-rune-hex
  ::  SHA-256("") = e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
  (expect-eq !>('e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855') !>((rune-hex [0 0])))
++  test-join-url
  ;:  weld
    (expect-eq !>('http://127.0.0.1:8765/manifest.json') !>((join-url 'http://127.0.0.1:8765/' 'manifest.json')))
    (expect-eq !>('http://127.0.0.1:8765/manifest.json') !>((join-url 'http://127.0.0.1:8765' 'manifest.json')))
    (expect-eq !>('app.js') !>((join-url '' 'app.js')))
  ==
--
