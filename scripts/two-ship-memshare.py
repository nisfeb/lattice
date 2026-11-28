#!/usr/bin/env python3
"""Memory sharing from the owner's routes, across two FAKE ships.

usage: A_URL=... A_COOKIE=<raw cookie file> B_URL=... B_COOKIE=... two-ship-memshare.py

Ship A shares memories and memory folders with ship B through
/share-file?kind=know, and B reads each entry over /browse-file. A memory
grant opens that one entry, a folder grant the memories under the folder
and not the one at it. Sensitive memories need their count confirmed.
Nothing else under A's /know opens: not a sibling, the trash, the terms
or a record. A group grant works, and the group editor neither shows nor
takes /know lines. No weir on A holds a make road under /know. An agent
key cannot share. An unshare closes the entry again.

Seeds memories under memshare-<pid>/ and deletes them at the end.
gate.mjs runs it with --two-ship. Exits non-zero on any failure.
"""
import json
import os, re, sys, time, urllib.error, urllib.parse, urllib.request

NS = f'memshare-{os.getpid()}'
SEN = '---\nsensitive: yes\n---\nsecret '
NEVER = ('~mec', '~mun', '~hus', '~ricsul-bilwyt-dozzod-nisfeb', '~ricsul-bilwyt', '~tyr')


def ship(url, cookie_file):
    ck = open(cookie_file).read().strip()
    base = url.rstrip('/')
    if not re.match(r'https?://(localhost|127\.0\.0\.1)(:\d+)?$', base):
        sys.exit(f'refusing {base}: a fake ship on localhost only')

    def req(meth, path, body=None, timeout=150, auth=None):
        h = {'Authorization': 'Bearer ' + auth} if auth else {'Cookie': ck}
        r = urllib.request.Request(base + path, data=body.encode() if body is not None else None,
                                   method=meth, headers=h)
        try:
            with urllib.request.urlopen(r, timeout=timeout) as resp:
                return resp.status, resp.read().decode('utf8', 'replace')
        except urllib.error.HTTPError as e:
            return e.code, e.read().decode('utf8', 'replace')
        except Exception as e:  # a reader timeout is a miss, not a crash
            return 0, str(e)
    return req


def js(txt):
    try:
        return json.loads(txt)
    except ValueError:
        return None


def main():
    sys.stdout.reconfigure(line_buffering=True)
    a = ship(os.environ['A_URL'], os.environ['A_COOKIE'])
    b = ship(os.environ['B_URL'], os.environ['B_COOKIE'])
    fails = []

    def check(name, ok, why=''):
        print(('ok   ' if ok else 'FAIL ') + name + ('' if ok else ': ' + str(why)[:300]))
        if not ok:
            fails.append(name)

    def until(name, fn, secs=180):
        t, last = time.time(), None
        while time.time() - t < secs:
            last = fn()
            if last is True:
                return check(name, True)
            time.sleep(2)
        check(name, False, f'not within {secs} s: {str(last)[:300]}')

    ship_a = a('GET', '/~/host')[1].strip()
    ship_b = b('GET', '/~/host')[1].strip()
    if ship_a in NEVER or ship_b in NEVER:
        sys.exit(f'refusing {ship_a} and {ship_b}: fake ships only')
    sb = (js(a('GET', '/apps/lattice/streams')[1]) or {}).get('base')
    if not sb:
        sys.exit('no base from A /streams')
    q = urllib.parse.quote

    def lat(meth, path, body=None, auth=None):
        return a(meth, '/apps/lattice/' + path, body, auth=auth)

    def save(k, body):
        st, txt = lat('POST', f'know-save?key={q(NS + "/" + k)}', body)
        if st != 200:
            fails.append(f'save {k}: {st} {txt[:200]}')

    def share(k, dir_, who, mode='read', sens=None, verb='share-file', auth=None):
        p = f'{verb}?kind=know&name={q(NS + "/" + k)}&dir={dir_}&{who}'
        if verb == 'share-file':
            p += f'&mode={mode}'
        if sens is not None:
            p += f'&sens={sens}'
        return lat('POST', p, auth=auth)

    def shares(k, dir_, auth=None):
        st, txt = a('GET', f'/apps/lattice/know-shares?key={q(NS + "/" + k)}&dir={dir_}', auth=auth)
        return st, js(txt)

    def entry(k):
        return f'{sb}/know/vault/{NS}/{k}/entry'

    def bread(path):
        st, txt = b('GET', f'/apps/lattice/browse-file?ship={q(ship_a)}&path={q(path)}')
        return st, js(txt), txt

    def reads(k, text):
        st, j, txt = bread(entry(k))
        return True if st == 200 and j and text in (j.get('body') or '') else f'{st} {txt[:200]}'

    def closed(path):
        st, j, txt = bread(path)
        # 415 would be a grub B could read that is not text: open all the same
        return st not in (200, 415), f'{st} {txt[:200]}'

    def check_closed(name, path):
        ok, why = closed(path)
        check(name, ok, why)

    WHO = f'ship={q(ship_b)}'
    G = f'mg{os.getpid()}'

    # ── seed ──
    save('one', f'memshare one body {NS}')
    save('two', 'memshare two body')
    save('tdel', 'memshare trashed body')
    save('a', 'memshare memory a')
    save('a/b', 'memshare memory a/b')
    save('c', 'memshare memory c')
    save('c/d', 'memshare memory c/d')
    save('f/p', 'memshare plain p')
    save('f/s1', SEN + 's1')
    save('f/s2', SEN + 's2')
    save('s', SEN + 'lone sensitive')
    for r in ('dir-index', 'entry', 'sensitive'):
        save(f'f/x/{r}', f'memshare record-named {r}')
    save('one2', 'memshare one2 body')
    lat('POST', f'know-delete?key={q(NS + "/tdel")}')
    until('seeded', lambda: True if lat('GET', f'know-read?key={q(NS + "/one2")}')[0] == 200
          else lat('GET', f'know-read?key={q(NS + "/one2")}')[0])

    # ── memory read ──
    st, txt = share('one', 0, WHO)
    check('memory read: share answers 200', st == 200, f'{st} {txt[:200]}')
    until('memory read', lambda: reads('one', 'memshare one body'))
    st, j, txt = bread(entry('one'))
    check('memory read: builder md, mark know-entry, not editable, a rev',
          bool(j) and j.get('builder') == 'md' and j.get('mark') == 'know-entry'
          and j.get('editable') is False and isinstance(j.get('rev'), int), txt[:300])
    if 'memory read' in fails:
        # every check after this one stands on a memory share working
        print('stopping: memory read failed')
        sys.exit(1)

    # ── sibling, trash, terms and records closed ──
    check_closed('sibling closed', entry('two'))
    check_closed('trash and terms closed: trash', f'{sb}/know/trash-vault/{NS}/tdel/entry')
    check_closed('trash and terms closed: terms', f'{sb}/know/terms')
    check_closed('trash and terms closed: one/sensitive', f'{sb}/know/vault/{NS}/one/sensitive')
    check_closed('trash and terms closed: one/own-grants', f'{sb}/know/vault/{NS}/one/own-grants')

    # ── memory not folder ──
    st, txt = share('a', 0, WHO)
    check('memory not folder: share answers 200', st == 200, f'{st} {txt[:200]}')
    until('memory not folder: B reads a', lambda: reads('a', 'memshare memory a'))
    check_closed('memory not folder: a/b closed', entry('a/b'))

    # ── folder not memory ──
    st, txt = share('c', 1, WHO)
    check('folder not memory: share answers 200', st == 200, f'{st} {txt[:200]}')
    until('folder not memory: B reads c/d', lambda: reads('c/d', 'memshare memory c/d'))
    check_closed('folder not memory: c closed', entry('c'))

    # ── sens count ──
    st, j = shares('f', 1)
    check('sens count: know-shares says 2', st == 200 and j and j.get('sensitive') == 2, f'{st} {j}')
    st, txt = share('f', 1, WHO)
    check('sens count: no sens answers 409', st == 409 and (js(txt) or {}).get('sensitive') == 2, f'{st} {txt[:200]}')
    st, txt = share('f', 1, WHO, sens=1)
    check('sens count: sens=1 answers 409 with 2', st == 409 and (js(txt) or {}).get('sensitive') == 2,
          f'{st} {txt[:200]}')
    st, j = shares('f', 1)
    check('sens count: 409 granted nothing', st == 200 and j and j.get('ships') == [] and j.get('groups') == [],
          f'{st} {j}')
    check_closed('sens count: 409 left f/s1 closed', entry('f/s1'))
    st, txt = share('f', 1, WHO, sens=2)
    check('sens count: sens=2 answers 200', st == 200, f'{st} {txt[:200]}')
    for k, t in (('f/p', 'plain p'), ('f/s1', 's1'), ('f/s2', 's2')):
        until(f'sens count: B reads {k}', lambda k=k, t=t: reads(k, t))
    st, j = shares('f', 1)
    check('sens count: know-shares lists B', st == 200 and j and {'ship': ship_b, 'mode': 'read'} in (j.get('ships') or []),
          f'{st} {j}')
    check_closed('sens count: f/s1/sensitive closed', f'{sb}/know/vault/{NS}/f/s1/sensitive')

    # ── sensitive memory ──
    st, j = shares('s', 0)
    check('sensitive memory: know-shares says 1', st == 200 and j and j.get('sensitive') == 1, f'{st} {j}')
    st, txt = share('s', 0, WHO)
    check('sensitive memory: no sens answers 409 with 1', st == 409 and (js(txt) or {}).get('sensitive') == 1,
          f'{st} {txt[:200]}')
    st, j = shares('s', 0)
    check('sensitive memory: 409 granted nothing', st == 200 and j and j.get('ships') == [], f'{st} {j}')
    check_closed('sensitive memory: 409 left s closed', entry('s'))
    st, txt = share('s', 0, WHO, sens=1)
    check('sensitive memory: sens=1 answers 200', st == 200, f'{st} {txt[:200]}')
    until('sensitive memory: B reads s', lambda: reads('s', 'lone sensitive'))

    # ── record-named keys ──
    for r in ('dir-index', 'entry', 'sensitive'):
        until(f'record-named keys: B reads f/x/{r}', lambda r=r: reads(f'f/x/{r}', f'record-named {r}'))

    def index_has(rel, row):
        st, j, txt = bread(f'{sb}/know/vault/{NS}/{rel}/dir-index')
        return True if st == 200 and j and f'/{NS}/{row}\t' in (j.get('body') or '') else f'{st} {txt[:200]}'
    until("record-named keys: f's own dir-index reads as an index", lambda: index_has('f', 'f/p'))
    until("record-named keys: f/x's dir-index lists f/x/dir-index", lambda: index_has('f/x', 'f/x/dir-index'))

    # ── group grant ──
    st, txt = lat('POST', f'share-group-save?name={G}', json.dumps({'ships': [ship_b], 'peek': [], 'make': [], 'v': 2}))
    check('group grant: group made', st == 200, f'{st} {txt[:200]}')
    st, txt = share('one2', 0, f'group=nosuch{os.getpid()}')
    check('group grant: no such group answers 404', st == 404, f'{st} {txt[:200]}')
    st, txt = share('one2', 0, f'group={G}')
    check('group grant: share answers 200', st == 200, f'{st} {txt[:200]}')
    until('group grant: B reads one2', lambda: reads('one2', 'memshare one2 body'))
    st, j = shares('one2', 0)
    check('group grant: know-shares lists the group',
          st == 200 and j and {'name': G, 'mode': 'read'} in (j.get('groups') or []), f'{st} {j}')
    st, txt = share('s', 0, f'group={G}')
    check('group grant: a sensitive memory answers 409 with 1',
          st == 409 and (js(txt) or {}).get('sensitive') == 1, f'{st} {txt[:200]}')
    st, j = shares('s', 0)
    check('group grant: the 409 granted the group nothing', st == 200 and j and j.get('groups') == [], f'{st} {j}')

    # ── no make road ──
    st, txt = share('one', 0, WHO, mode='edit')
    check('no make road: edit share answers 200', st == 200, f'{st} {txt[:200]}')
    st, j = shares('one', 0)
    check('no make road: know-shares says edit', st == 200 and j and {'ship': ship_b, 'mode': 'edit'} in (j.get('ships') or []),
          f'{st} {j}')
    groups = js(lat('GET', 'share-groups')[1]) or []
    bad = []
    for g in groups:
        st, w = a('GET', f'/grubbery/api/peek{sb}/ug/{g["name"]}.grp/how.weir')
        bad += [ln for ln in w.split('\n') if ln.startswith('make ') and f'{sb}/know' in ln]
    check('no make road', bool(groups) and not bad, bad or 'no groups listed')

    def editable():
        st, j, txt = bread(entry('one'))
        return True if j and j.get('editable') is True else f'{st} {txt[:200]}'
    until('no make road: B sees one as editable', editable)

    # ── group editor ──
    st, txt = lat('POST', f'share-group-save?name={G}',
                  json.dumps({'ships': [ship_b], 'peek': [f'{sb}/know/vault/{NS}/two/entry'], 'make': [], 'v': 2}))
    check('group editor refuses', st == 400 and 'Knowledge tab' in txt, f'{st} {txt[:200]}')
    g = next((x for x in (js(lat('GET', 'share-groups')[1]) or []) if x.get('name') == G), None)
    lines = [] if g is None else (g.get('peek') or []) + (g.get('make') or []) + (g.get('poke') or [])
    check('group editor still saves: no /know line listed', g is not None and not [l for l in lines if '/know' in l],
          g)
    if g is not None:
        body = {'ships': g.get('ships') or [], 'peek': g.get('peek') or [], 'make': g.get('make') or []}
        if 'v' in g:
            body['v'] = g['v']
        st, txt = lat('POST', f'share-group-save?name={G}', json.dumps(body))
        check('group editor still saves: save back answers 200', st == 200, f'{st} {txt[:200]}')
    until('group editor still saves: B still reads one2', lambda: reads('one2', 'memshare one2 body'))

    # ── key cannot share ──
    st, txt = lat('POST', 'key-mint', json.dumps({'name': 'memshare', 'by': f'two-ship-memshare-{os.getpid()}',
                                                   'scope': {'memory': 'write', 'sensitive': True}}))
    mint = js(txt) or {}
    tok, kid = mint.get('token'), (mint.get('key') or {}).get('id')
    check('key cannot share: key minted', bool(tok), f'{st} {txt[:200]}')
    if tok:
        st1, _ = share('two', 0, WHO, auth=tok)
        st2, _ = share('one', 0, WHO, verb='unshare-file', auth=tok)
        st3, _ = shares('one', 0, auth=tok)
        check('key cannot share: 403 on share, unshare and know-shares', (st1, st2, st3) == (403, 403, 403),
              (st1, st2, st3))
        lat('POST', f'key-revoke?id={q(kid)}')
    st, j = shares('two', 0)
    check('key cannot share: two has no grant', st == 200 and j and j.get('ships') == [], f'{st} {j}')
    check_closed('key cannot share: B gains nothing', entry('two'))
    until('key cannot share: B still reads one', lambda: reads('one', 'memshare one body'))

    # ── revoke ──
    st, txt = share('one', 0, WHO, verb='unshare-file')
    check('revoke: unshare answers 200', st == 200, f'{st} {txt[:200]}')
    until('revoke', lambda: True if closed(entry('one'))[0] else closed(entry('one'))[1], secs=240)

    # ── clean up ──
    share('one2', 0, f'group={G}', verb='unshare-file')
    for k, d in (('a', 0), ('c', 1), ('f', 1), ('s', 0)):
        share(k, d, WHO, verb='unshare-file')
    lat('POST', f'share-group-del?name={G}')
    for k in ('one', 'two', 'a', 'a/b', 'c', 'c/d', 'f/p', 'f/s1', 'f/s2', 's',
              'f/x/dir-index', 'f/x/entry', 'f/x/sensitive', 'one2'):
        lat('POST', f'know-delete?key={q(NS + "/" + k)}')

    print(f'{len(fails)} failure(s)' if fails else 'all ok')
    sys.exit(1 if fails else 0)


if __name__ == '__main__':
    main()
