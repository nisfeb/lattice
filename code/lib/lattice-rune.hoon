::  lattice-rune: pure helpers for the Rune Wasm32 web UI runtime.
::
::  The rewritten Lattice UI (rune-ui, compiled to wasm32) supports
::  real-time multi-cursor presence and live streaming. Its binary
::  assets live in /rune/* grubs (installed automatically or via
::  provisioning) and are served at /apps/lattice/rune/<file>.
::  This lib holds the pure manifest validation, cache policy,
::  auto-install decision, and default-route constants so they can
::  be unit-tested directly with hoon-test-kit.
|%
+$  rune-file
  $:  nam=@ta
      fil=@ta
      sha=@t
      len=@ud
      typ=@t
      enc=(unit @t)
  ==
+$  rune-manifest
  $:  ver=@t
      files=(list rune-file)
  ==
::  Default UI entry route for provisioned ships (tile.json and PWA
::  start_url point here). Classic JS UI stays available as fallback.
++  default-ui-href  ^-(@t '/apps/lattice/rune')
++  classic-ui-href  ^-(@t '/apps/lattice/app')
::  Bounds for manifest validation: 32 MiB per file, at most 64 files.
++  max-file-bytes  ^-(@ud 33.554.432)
++  max-manifest-files  ^-(@ud 64)
::  +safe-asset-name: flat filename safe for a single /rune/<file> grub.
::  Allows [a-zA-Z0-9._-], no leading dot or dash, no "..", 1..128 bytes.
++  safe-asset-name
  |=  t=@t
  ^-  ?
  =/  s=tape  (trip t)
  ?~  s  |
  ?:  (gth (lent s) 128)  |
  ?:  |(=('.' i.s) =('-' i.s))  |
  =/  cur=tape  s
  =|  prev-dot=?
  |-  ^-  ?
  ?~  cur  &
  =/  c=@tD  i.cur
  =/  ok=?
    ?|  &((gte c 'a') (lte c 'z'))
        &((gte c 'A') (lte c 'Z'))
        &((gte c '0') (lte c '9'))
        =(c '.')
        =(c '_')
        =(c '-')
    ==
  ?.  ok  |
  ?:  &(prev-dot =(c '.'))  |
  $(cur t.cur, prev-dot =(c '.'))
::  +is-sha256: 64 lowercase hexadecimal characters.
++  is-sha256
  |=  t=@t
  ^-  ?
  =/  s=tape  (trip t)
  ?.  =(64 (lent s))  |
  |-  ^-  ?
  ?~  s  &
  =/  c=@tD  i.s
  ?.  ?|  &((gte c '0') (lte c '9'))
          &((gte c 'a') (lte c 'f'))
      ==
    |
  $(s t.s)
::  +allowed-type: whitelisted MIME types for Rune Wasm32 runtime assets.
++  allowed-type
  |=  t=@t
  ^-  ?
  ?|  =('application/wasm' t)
      =('application/javascript' t)
      =('font/ttf' t)
  ==
::  +rune-mite: MIME type cord to grubbery mite.
++  rune-mite
  |=  t=@t
  ^-  mite
  ?:  =('application/wasm' t)  /application/wasm
  ?:  =('application/javascript' t)  /application/javascript
  ?:  =('font/ttf' t)  /font/ttf
  /text/plain
::  +rune-hex: SHA-256 of octs as 64 lowercase hex chars.
++  rune-hex
  |=  o=octs
  ^-  @t
  (en:base16:mimes:html [32 (rev 3 32 (shay p.o q.o))])
::  +find-file: look up a served asset by filename.
++  find-file
  |=  [files=(list rune-file) nam=@ta]
  ^-  (unit rune-file)
  ?~  files  ~
  ?:  =(nam.i.files nam)  `i.files
  $(files t.files)
::  +total-bytes: sum of byte lengths across a file list.
++  total-bytes
  |=  files=(list rune-file)
  ^-  @ud
  (roll files |=([f=rune-file a=@ud] (add a len.f)))
::  +join-url: append a filename to a base URL, inserting a single '/' if needed.
++  join-url
  |=  [base=@t fil=@t]
  ^-  @t
  =/  b=tape  (trip base)
  ?~  b  fil
  ?:  =('/' (rear b))  (cat 3 base fil)
  (rap 3 ~[base '/' fil])
::  +cache-control: immutable for 1 year only when ?h= matches the
::  installed SHA-256 digest.
++  cache-control
  |=  [sha=@t h=(unit @t)]
  ^-  @t
  ?:  &(?=(^ h) !=('' sha) =(u.h sha))
    'private, max-age=31536000, immutable'
  'no-cache'
::  +parse-file: validate one file record from manifest.json.
++  parse-file
  |=  j=json
  ^-  (unit rune-file)
  ?.  ?=([%o *] j)  ~
  =/  m=(map @t json)  p.j
  =/  jn=(unit json)  (~(get by m) 'name')
  =/  jf=(unit json)  (~(get by m) 'file')
  =/  js=(unit json)  (~(get by m) 'sha256')
  =/  jl=(unit json)  (~(get by m) 'size')
  =/  jt=(unit json)  (~(get by m) 'type')
  =/  je=(unit json)  (~(get by m) 'encoding')
  ?.  ?=([~ %s @] jn)  ~
  ?.  ?=([~ %s @] jf)  ~
  ?.  ?=([~ %s @] js)  ~
  ?.  ?=([~ %n @] jl)  ~
  ?.  ?=([~ %s @] jt)  ~
  ?.  (safe-asset-name p.u.jn)  ~
  ?.  (safe-asset-name p.u.jf)  ~
  ?.  (is-sha256 p.u.js)  ~
  =/  len=(unit @ud)  (rush p.u.jl dem)
  ?~  len  ~
  ?:  |(=(0 u.len) (gth u.len max-file-bytes))  ~
  ?.  (allowed-type p.u.jt)  ~
  =/  enc=(unit (unit @t))
    ?~  je  `~
    ?~  u.je  `~
    ?.  ?=([%s @] u.je)  ~
    ?:  =('' p.u.je)  `~
    ?:  =('gzip' p.u.je)  ``'gzip'
    ~
  ?~  enc  ~
  `[`@ta`p.u.jn `@ta`p.u.jf p.u.js u.len p.u.jt u.enc]
::  +parse-manifest: validate manifest.json for a packed Rune web build.
::  Requires version string, 1..64 valid files, unique served names, and
::  both app.js and app_bg.wasm.
++  parse-manifest
  |=  j=json
  ^-  (unit rune-manifest)
  ?.  ?=([%o *] j)  ~
  =/  jv=(unit json)  (~(get by p.j) 'version')
  =/  jf=(unit json)  (~(get by p.j) 'files')
  ?.  ?=([~ %s @] jv)  ~
  ?:  =('' p.u.jv)  ~
  ?.  ?=([~ %a *] jf)  ~
  =/  n=@ud  (lent p.u.jf)
  ?:  |(=(0 n) (gth n max-manifest-files))  ~
  =|  out=(list rune-file)
  =|  seen=(set @ta)
  =/  xs=(list json)  p.u.jf
  |-  ^-  (unit rune-manifest)
  ?~  xs
    =/  fin=(list rune-file)  (flop out)
    ?.  ?&  ?=(^ (find-file fin %'app.js'))
            ?=(^ (find-file fin %'app_bg.wasm'))
        ==
      ~
    `[p.u.jv fin]
  =/  pf=(unit rune-file)  (parse-file i.xs)
  ?~  pf  ~
  ?:  (~(has in seen) nam.u.pf)  ~
  $(xs t.xs, out [u.pf out], seen (~(put in seen) nam.u.pf))
::  +files-to-json: encode a file list for /rune/state.json.
++  files-to-json
  |=  files=(list rune-file)
  ^-  json
  :-  %a
  %+  turn  files
  |=  f=rune-file
  %-  pairs:enjs:format
  :~  ['name' s+nam.f]
      ['file' s+fil.f]
      ['sha256' s+sha.f]
      ['size' (numb:enjs:format len.f)]
      ['type' s+typ.f]
      ['encoding' ?~(enc.f ~ s+u.enc.f)]
  ==
::  +files-from-json: decode a file list from /rune/state.json.
++  files-from-json
  |=  j=(unit json)
  ^-  (list rune-file)
  ?.  ?=([~ %a *] j)  ~
  =|  out=(list rune-file)
  =/  xs=(list json)  p.u.j
  |-  ^-  (list rune-file)
  ?~  xs  (flop out)
  =/  pf=(unit rune-file)  (parse-file i.xs)
  ?~  pf  ~
  $(xs t.xs, out [u.pf out])
::  +file-hashes-json: {name: sha256} map for /rune-status.
++  file-hashes-json
  |=  files=(list rune-file)
  ^-  json
  %-  pairs:enjs:format
  (turn files |=(f=rune-file [nam.f s+sha.f]))
::  +stale-files: storage filenames (fil) present in old but absent from new.
++  stale-files
  |=  [old=(list rune-file) new=(list rune-file)]
  ^-  (list @ta)
  =/  keep=(set @ta)
    (silt (turn new |=(f=rune-file fil.f)))
  =|  seen=(set @ta)
  =|  out=(list @ta)
  |-  ^-  (list @ta)
  ?~  old  (flop out)
  ?:  |((~(has in keep) fil.i.old) (~(has in seen) fil.i.old))
    $(old t.old)
  $(old t.old, seen (~(put in seen) fil.i.old), out [fil.i.old out])
::  +tried: whether the install of this pin was already started once, by
::  /rune/state.json. A state from before it was kept says no.
++  tried
  |=  [st=(unit json) pin=@t]
  ^-  ?
  ?.  ?=([~ %o *] st)  |
  =(`[%s pin] (~(get by p.u.st) 'tried'))
::  +held-by-error: whether the last error stops the ship from installing by
::  itself. Only for the pin that failed: a new release is tried again, once,
::  so a release that cannot install never loops.
++  held-by-error
  |=  [st=(unit json) pin=@t]
  ^-  ?
  ?.  ?=([~ %o *] st)  |
  =/  ev=(unit json)  (~(get by p.u.st) 'error')
  &(?=([~ %s @] ev) !=('' p.u.ev) (tried st pin))
::  +should-auto-install: whether a ship should kick off /rune-job/install
::  on startup. Installs when nothing is installed unless the owner opted
::  out via Uninstall (opt-out=&); only auto-updates an existing install
::  when using the pinned source (not a source.json override, whose
::  manifest version may legitimately differ from +rune-ver).
++  should-auto-install
  |=  $:  has-source=?
          is-override=?
          busy=?
          have=(unit @t)
          pin=@t
          held=?
          opt-out=?
      ==
  ^-  ?
  ?.  has-source  |
  ?:  opt-out  |
  ?:  busy  |
  ?:  held  |
  ?~  have  &
  ?:  is-override  |
  ?:  =('' pin)  |
  !=(u.have pin)
::  +status-json: shape of GET /apps/lattice/rune-status.
++  status-json
  |=  $:  pin=@t
          size=@ud
          have=json
          files=json
          err=json
          busy=?
          has-source=?
          is-override=?
          opt-out=?
      ==
  ^-  json
  %-  pairs:enjs:format
  :~  ['pin' s+pin]
      ['size' (numb:enjs:format size)]
      ['have' have]
      ['files' files]
      ['error' err]
      ['busy' b+busy]
      ['source' b+has-source]
      ['override' b+is-override]
      ['off' b+opt-out]
      ['defaultHref' s+default-ui-href]
      ['classicHref' s+classic-ui-href]
  ==
--
