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

Later parts: the writer keeps grants in step with saves, moves, deletes
and restores, and B's edits land through A's writer. B's shared with me
lists each memory and memory folder with its kind, key and whether it is
a folder, /folder-pages?kind=know and urb_read read them, and a ban
clears the list. B's agent keys meet the sensitive rule on /browse-file
and /remote-save as on urb_read. A share lowered to read, or a share for
read after a ban or a group delete, leaves B unable to edit. B cannot
save a memory empty. A group named like a ship lists as a group.
Unsharing a folder inside a shared folder takes back a sensitive memory
only the inner folder granted, and its index stops listing it. A folder
that granted a memory to one group gives it to no other group, for read,
edit or after a hand unshare, and deleting that group unlists it from
the folder's index. urb_read with list=1 reads the folder at
a key that is a memory too.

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
        # A answers a denied read with no file (404) or not at all (504).
        # 415 would be a grub B could read that is not text: open all the same
        return st in (404, 504), f'{st} {txt[:200]}'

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
    st, j = shares('two', 0)
    check('key cannot share: two has no grant', st == 200 and j and j.get('ships') == [], f'{st} {j}')
    check_closed('key cannot share: B gains nothing', entry('two'))
    until('key cannot share: B still reads one', lambda: reads('one', 'memshare one body'))

    # ── revoke ──
    st, txt = share('one', 0, WHO, verb='unshare-file')
    check('revoke: unshare answers 200', st == 200, f'{st} {txt[:200]}')
    until('revoke', lambda: True if closed(entry('one'))[0] else closed(entry('one'))[1], secs=240)

    # ── part 2: the writer keeps grants in step ──
    # f is shared with B for read. Owner saves do not wait for the writer,
    # so a check that B cannot read something comes after a later save B
    # can read: the writer takes them in order.
    def kpost(path, body=None, auth=None):
        st, txt = lat('POST', path, body, auth=auth)
        if st != 200:
            check(f'POST {path}', False, f'{st} {txt[:200]}')

    def gone(k):
        return lambda: True if closed(entry(k))[0] else closed(entry(k))[1]

    def roads_on(k):
        pre = f'{sb}/know/vault/{NS}/{k}/'
        out = []
        for g in js(lat('GET', 'share-groups')[1]) or []:
            st, w = a('GET', f'/grubbery/api/peek{sb}/ug/{g["name"]}.grp/how.weir')
            out += [ln for ln in w.split('\n') if pre in ln]
        return out

    def no_roads(k):
        return lambda: True if not roads_on(k) else roads_on(k)

    def not_listed(row):
        st, j, txt = bread(f'{sb}/know/vault/{NS}/f/dir-index')
        ok = st == 200 and j and f'/{NS}/{row}\t' not in (j.get('body') or '')
        check(f'later sensitive stays private: f/dir-index does not list {row}', ok, f'{st} {txt[:300]}')

    st, txt = share('one', 0, WHO)
    check('part 2: one shared with B again', st == 200, f'{st} {txt[:200]}')
    until('part 2: B reads one again', lambda: reads('one', 'memshare one body'))

    # owner saves: the sensitive one first, the plain one behind it
    save('f/s3', SEN + 's3')
    save('f/p2', 'memshare plain p2')
    until('later plain shared: B reads f/p2', lambda: reads('f/p2', 'plain p2'))
    until("later plain shared: f's index lists f/p2", lambda: index_has('f', 'f/p2'))
    check_closed('later sensitive stays private: B cannot read f/s3', entry('f/s3'))
    not_listed('f/s3')
    # agent key saves (they wait for the writer). A key's mark comes from
    # sensitive=1, not the body, and force_new passes the duplicate check.
    if tok:
        kpost(f'know-save?key={q(NS + "/f/s4")}&sensitive=1&force_new=1', 'secret s4', auth=tok)
        kpost(f'know-save?key={q(NS + "/f/p3")}&force_new=1', 'memshare plain p3', auth=tok)
        until('later plain shared: B reads f/p3 (agent key)', lambda: reads('f/p3', 'plain p3'))
        until("later plain shared: f's index lists f/p3 (agent key)", lambda: index_has('f', 'f/p3'))
        check_closed('later sensitive stays private: B cannot read f/s4 (agent key)', entry('f/s4'))
        not_listed('f/s4')

    # ── becomes sensitive ──
    kpost(f'know-save?key={q(NS + "/f/p")}&sensitive=1', 'memshare plain p')
    until('becomes sensitive: raised f/p closes to B', gone('f/p'), secs=240)
    # a is shared with B by hand: raising it keeps that grant
    kpost(f'know-save?key={q(NS + "/a")}&sensitive=1', 'memshare memory a')
    kpost(f'know-save?key={q(NS + "/f/p")}&sensitive=0', 'memshare plain p')
    until('becomes sensitive: lowered f/p reads again', lambda: reads('f/p', 'plain p'))
    check('becomes sensitive: raised hand share a keeps its road', bool(roads_on('a')), 'no road on a')
    until('becomes sensitive: B still reads raised a', lambda: reads('a', 'memshare memory a'))

    # ── move ──
    kpost(f'know-move?from={q(NS + "/one")}&to={q(NS + "/one-moved")}')
    until('move: B reads one-moved', lambda: reads('one-moved', 'memshare one body'))
    def moved_to_new():
        st, j, txt = bread(entry('one'))
        return True if st == 200 and j and j.get('moved') == entry('one-moved') and 'memshare one body' in (j.get('body') or '') else f'{st} {txt[:200]}'
    until('move: B reading old path follows share-moved to one-moved', moved_to_new, secs=240)
    until('move: no road left on one', no_roads('one'))
    kpost(f'know-move?from={q(NS + "/f/p")}&to={q(NS + "/g/p")}')
    until('move: f/p out of f closes to B', gone('f/p'), secs=240)
    check_closed('move: B cannot read g/p', entry('g/p'))
    check('move: no road on g/p', not roads_on('g/p'), roads_on('g/p'))

    # ── delete ──
    kpost(f'know-delete?key={q(NS + "/f/p2")}')
    until('delete: B cannot read f/p2', gone('f/p2'), secs=240)
    until('delete: no group weir holds a road on f/p2', no_roads('f/p2'))

    # ── restore ──
    kpost(f'know-restore?key={q(NS + "/f/p2")}')
    until('restore: B reads f/p2 again', lambda: reads('f/p2', 'plain p2'))
    save('h', 'memshare hand h')
    st, txt = share('h', 0, WHO)
    check('restore: h shared with B', st == 200, f'{st} {txt[:200]}')
    until('restore: B reads h', lambda: reads('h', 'memshare hand h'))
    kpost(f'know-delete?key={q(NS + "/h")}')
    until('restore: deleted h closes to B', gone('h'), secs=240)
    kpost(f'know-restore?key={q(NS + "/h")}')
    check('restore: restored h has no road', not roads_on('h'), roads_on('h'))
    check_closed('restore: B cannot read restored h', entry('h'))

    # ── vault walks unchanged ──
    want = {f'/{NS}/{k}' for k in (
        'one-moved', 'two', 'a', 'a/b', 'c', 'c/d', 'f/s1', 'f/s2', 's', 'f/x/dir-index',
        'f/x/entry', 'f/x/sensitive', 'one2', 'f/s3', 'f/p2', 'g/p', 'h')}
    if tok:
        want |= {f'/{NS}/f/s4', f'/{NS}/f/p3'}
    st, txt = lat('GET', 'know-list')
    got = {r.get('key') for r in (js(txt) or {}).get('keys') or [] if (r.get('key') or '').startswith(f'/{NS}/')}
    check('vault walks unchanged: know-list', got == want, f'{st} extra {got - want} missing {want - got}')
    st, txt = lat('GET', 'know-all')
    got = {r.get('key') for r in (js(txt) or {}).get('items') or [] if (r.get('key') or '').startswith(f'/{NS}/')}
    check('vault walks unchanged: know-all', got == want, f'{st} extra {got - want} missing {want - got}')

    # ── part 3: a receiver's edit goes through the owner's writer ──
    # B saves through its /remote-save with the rev its browse-file gave.
    # A save that should not land answers after B's wait for a new rev, and
    # settle() then puts an owner save behind it in A's writer, so a late
    # landing would show before A's body is checked.
    WORD = 'zorbq' + ''.join(chr(97 + int(c)) for c in str(os.getpid()))

    def aread(k):
        st, txt = lat('GET', f'know-read?key={q(NS + "/" + k)}')
        return (js(txt) or {}).get('body') if st == 200 else f'{st} {txt[:200]}'

    def brev(k):
        st, j, txt = bread(entry(k))
        return (j or {}).get('rev') if st == 200 else None

    def rsave(k, body, rev, auth=None):
        st, txt = b('POST', f'/apps/lattice/remote-save?ship={q(ship_a)}&path={q(entry(k))}&base={rev}', body,
                    auth=auth)
        return st, js(txt) or {}, txt

    def landed(st, j):
        return st == 200 and j.get('outcome') == 'landed'

    def settle(tag):
        body = f'memshare settle {tag}'
        save('settle', body)
        until(f'part 3: settled after {tag}', lambda: True if aread('settle') == body else aread('settle'))

    def rec(k):
        st, txt = a('GET', f'/grubbery/api/peek{sb}/know/vault/{NS}/{k}/')
        return st == 200 and 'sensitive' in ((js(txt) or {}).get('files') or [])

    # A's writer records each refusal as the 'refused' row of faults.json.
    # No new peer save row across a refused save means the save never
    # reached the writer. A new row naming the cap means the writer
    # refused it.
    def refused():
        st, txt = a('GET', f'/grubbery/api/peek{sb}/faults.json')
        return ((js(txt) or {}).get('refused') or {}) if st == 200 else {}

    def refused_for(why, was):
        # one row holds the last refusal: it must have changed since `was`
        def seen():
            now = refused()
            return True if now != was and why in (now.get('what') or '') else now
        return seen

    def unverified(st, j):
        return st == 202 and j.get('outcome') == 'unverified'

    save('e1', 'memshare e1 body')
    save('r1', 'memshare r1 body')
    save('e2', SEN + 'e2')
    st, txt = share('e1', 0, WHO, mode='edit')
    check('part 3: e1 shared with B for edit', st == 200, f'{st} {txt[:200]}')
    st, txt = share('r1', 0, WHO)
    check('part 3: r1 shared with B for read', st == 200, f'{st} {txt[:200]}')
    st, txt = share('e2', 0, WHO, mode='edit', sens=1)
    check('part 3: e2 shared with B for edit', st == 200, f'{st} {txt[:200]}')
    until('part 3: B reads e1', lambda: reads('e1', 'memshare e1 body'))
    until('part 3: B reads r1', lambda: reads('r1', 'memshare r1 body'))
    until('part 3: B reads e2', lambda: reads('e2', 'e2'))

    # ── edit lands ──
    old_e1_rev = brev('e1')
    new1 = f'memshare e1 edited by B {WORD}'
    st, j, txt = rsave('e1', new1, brev('e1'))
    check('edit lands', landed(st, j), f'{st} {txt[:200]}')
    check("edit lands: A's know-read has the new body", aread('e1') == new1, aread('e1'))

    # ── report: old revisions, from B ──
    # Report-only, never a failure. B has no peer route that takes a
    # revision: page-history, know-read-at and page-source-at are the
    # owner's, and /browse-file reads only ship and path (it always peeks
    # the latest). So the probe passes the rev and case anyway and says
    # "readable" only if the OLD body really comes back; otherwise it says
    # what it saw, no peer route takes a revision. It says "unknown" when
    # the probe never got going (no old rev, or B's edit did not land).
    def old_rev_report(label, path, old_rev, old_text, edited):
        if old_rev is None:
            word = 'unknown (no rev to ask for)'
        elif not edited:
            word = "unknown (B's edit did not land)"
        else:
            try:
                hits = []
                for param in ('rev', 'case'):
                    st, txt = b('GET', f'/apps/lattice/browse-file?ship={q(ship_a)}&path={q(path)}&{param}={old_rev}')
                    hits.append(st == 200 and old_text in txt)
                word = ('readable' if any(hits) else
                        'unreachable from a peer: /browse-file takes no revision')
            except Exception as e:
                word = f'unknown ({e})'
        print(f'report: old revisions {word} ({label})')

    old_rev_report('memory', entry('e1'), old_e1_rev, 'memshare e1 body', landed(st, j))
    pg = f'{NS}/pg'
    try:
        pg_old = f'memshare pg original {NS}'
        lat('POST', f'page-save?name={q(pg)}&type=md&new=1', pg_old)
        pcode = f'{sb}/page/{pg}/code'
        lat('POST', f'share-file?name={q(pg)}&{WHO}&mode=edit')
        pj, arrived = {}, False
        for _ in range(60):
            st3, txt3 = b('GET', f'/apps/lattice/browse-file?ship={q(ship_a)}&path={q(pcode)}')
            pj = js(txt3) or {}
            if st3 == 200 and pg_old in txt3:
                arrived = True
                break
            time.sleep(2)
        if not arrived:
            print('report: old revisions unknown (page never arrived) (page)')
        else:
            pg_rev = pj.get('rev')
            st4, txt4 = b('POST', f'/apps/lattice/remote-save?ship={q(ship_a)}&path={q(pcode)}&base={pg_rev}',
                          f'memshare pg edited by B {WORD}')
            old_rev_report('page', pcode, pg_rev, pg_old, landed(st4, js(txt4) or {}))
    except Exception as ex:
        print(f'report: old revisions unknown (page probe broke: {ex}) (page)')
    finally:
        lat('POST', f'unshare-file?name={q(pg)}&{WHO}')
        lat('POST', f'page-del?name={q(pg)}')

    def found():
        st, txt = lat('GET', f'know-search?q={WORD}')
        keys = [r.get('key') for r in (js(txt) or {}).get('results') or []]
        return True if f'/{NS}/e1' in keys else f'{st} {txt[:200]}'
    until("edit lands: A's search finds the new word", found)

    # ── stale is 409 ──
    old = brev('e1')
    mine = 'memshare e1 changed by A'
    save('e1', mine)
    until('stale is 409: A changed e1', lambda: True if aread('e1') == mine else aread('e1'))
    st, j, txt = rsave('e1', 'memshare e1 stale from B', old)
    check('stale is 409', st == 409, f'{st} {txt[:200]}')
    check("stale is 409: A's body is A's", aread('e1') == mine, aread('e1'))

    # ── read cannot edit ──
    was = refused()
    st, j, txt = rsave('r1', 'memshare r1 from B', brev('r1'))
    check('read cannot edit: unverified', unverified(st, j), f'{st} {txt[:200]}')
    settle('read cannot edit')
    check("read cannot edit: A's body is unchanged", aread('r1') == 'memshare r1 body', aread('r1'))
    # main.sig also refuses stray poke-acks, so only a peer save row counts
    now = refused()
    check("read cannot edit: A's writer never saw it",
          now == was or 'peer save' not in (now.get('what') or ''), f'{was} then {now}')

    # ── edit keeps sensitive ──
    plain = 'memshare e2 plain from B'
    st, j, txt = rsave('e2', plain, brev('e2'))
    check('edit keeps sensitive: landed', landed(st, j), f'{st} {txt[:200]}')
    body2 = aread('e2')
    check("edit keeps sensitive: A's e2 is still sensitive",
          plain in body2 and body2.startswith('---') and 'sensitive: yes' in body2, body2)
    check("edit keeps sensitive: A's e2 has its record", rec('e2'), 'no sensitive record on e2')

    # ── empty refused ── an empty body would leave a sensitive memory only
    # its front matter, so A's writer refuses it as it does the owner's
    was = refused()
    st, j, txt = rsave('e2', '', brev('e2'))
    check('empty refused: unverified', unverified(st, j), f'{st} {txt[:200]}')
    settle('empty refused')
    until("empty refused: A's writer refused it", refused_for('body is empty', was))
    check("empty refused: A's e2 is unchanged", aread('e2') == body2, aread('e2'))

    # ── oversize refused ── a 1 MB body can take longer to cross than the
    # 10 s B waits for the ack. Then the answer is a 504 (A may not have
    # it) and not a 202 (A has it). Neither one says it was saved.
    was = refused()
    st, j, txt = rsave('e1', 'x' * 1048577, brev('e1'))
    check('oversize refused: not saved', unverified(st, j) or st == 504, f'{st} {txt[:200]}')
    # so the refusal comes first here: before it, unchanged proves nothing
    until("oversize refused: A's writer refused it", refused_for('over the cap', was))
    check("oversize refused: A's body is unchanged", aread('e1') == mine, str(aread('e1'))[:200])

    # ── banned cannot edit ── (last: a ban takes away every grant B had)
    rev = brev('e1')
    st, txt = lat('POST', f'ban?ship={q(ship_b)}')
    try:
        check('banned cannot edit: ban answers 200', st == 200, f'{st} {txt[:200]}')
        st, j, txt = rsave('e1', 'memshare e1 from banned B', rev)
    finally:
        lat('POST', f'unban?ship={q(ship_b)}')
    # Both answers come only from B's peek of e1, before any poke: A
    # answers a denied peek with no file (404), or not at all (504).
    err = j.get('error') or ''
    denied = (st == 404 and 'no such file' in err) or (st == 504 and 'denies the read' in err)
    check('banned cannot edit: B cannot read it', denied, f'{st} {txt[:200]}')
    settle('banned cannot edit')
    check("banned cannot edit: A's body is unchanged", aread('e1') == mine, aread('e1'))

    # ── part 4: the receiver lists, opens and reads memories ──
    # The ban in part 3 took every grant B had, and a move or a delete
    # tells B nothing, so B's list still names keys from parts 1-3. Those
    # rows go first. one (moved to one-moved in part 2) is shared again.
    # A fresh folder f4 stands in for f, which shared again now would take
    # in f/s3: f4/p, f4/s1 and f4/s2 at share time, f4/s3 sensitive after.
    def swm():
        st, txt = b('GET', '/apps/lattice/shared-with-me')
        rows = js(txt)
        return [e for e in rows if e.get('host') == ship_a and f'/know/vault/{NS}/' in (e.get('path') or '')] \
            if isinstance(rows, list) else []

    for e in swm():
        b('POST', f'/apps/lattice/shared-with-me-del?host={q(ship_a)}&path={q(e["path"])}')
    save('f4/p', 'memshare plain f4 p')
    save('f4/s1', SEN + 'f4 s1')
    save('f4/s2', SEN + 'f4 s2')
    until('part 4: f4 seeded', lambda: True if lat('GET', f'know-read?key={q(NS + "/f4/s2")}')[0] == 200
          else lat('GET', f'know-read?key={q(NS + "/f4/s2")}')[0])
    st, txt = share('one-moved', 0, WHO)
    check('part 4: one-moved shared with B again', st == 200, f'{st} {txt[:200]}')
    st, txt = share('f4', 1, WHO, sens=2)
    check('part 4: f4 shared with B', st == 200, f'{st} {txt[:200]}')
    save('f4/s3', SEN + 'f4 s3')
    save('f4/p2', 'memshare plain f4 p2')
    until('part 4: B reads f4/p2', lambda: reads('f4/p2', 'plain f4 p2'))
    KS = SEN + 'memshare ks body'
    save('ks', KS)
    st, txt = share('ks', 0, WHO, mode='edit', sens=1)
    check('part 4: ks shared with B for edit', st == 200, f'{st} {txt[:200]}')
    until('part 4: B reads ks', lambda: reads('ks', 'memshare ks body'))

    # ── listed ──
    def row(k):
        return next((e for e in swm() if e.get('rel') == f'/{NS}/{k}'), None)

    def listed():
        m, f = row('one-moved'), row('f4')
        ok = (m and m.get('kind') == 'know' and m.get('dir') is False
              and f and f.get('kind') == 'know' and f.get('dir') is True)
        return True if ok else f'one-moved {m} f4 {f} of {swm()}'
    until('listed', listed, secs=60)

    # ── folder rows ── (s1 and s2 were there at share time, s3 came later)
    f4 = {f'/{NS}/f4/{k}' for k in ('p', 's1', 's2', 'p2')}
    st, txt = b('GET', f'/apps/lattice/folder-pages?host={q(ship_a)}&path={q("/" + NS + "/f4")}&kind=know')
    got = {r.get('key') for r in js(txt)} if isinstance(js(txt), list) else None
    check('folder rows', got == f4, f'{st} {txt[:300]}')

    # ── urb_read ──
    def uread(u):
        st, txt = b('GET', f'/apps/lattice/urb-read?url={q(u, safe="")}')
        return st, js(txt) or {}, txt
    st, j, txt = uread(f'urb://{ship_a}/k/{NS}/one-moved')
    check('urb_read memory', st == 200 and j.get('mode') == 'md' and 'memshare one body' in (j.get('body') or ''),
          f'{st} {txt[:300]}')
    st, j, txt = uread(f'urb://{ship_a}/k/{NS}/f4/')
    urls = {e.get('url') for e in j.get('entries') or []}
    check('urb_read folder', st == 200 and j.get('kind') == 'folder'
          and urls == {f'urb://{ship_a}/k{k}' for k in f4}, f'{st} {txt[:300]}')
    st, j, txt = uread(f'urb://{ship_a}/k/{NS}/f4/s1')
    check("urb_read folder: a row's address reads its memory", st == 200 and 'f4 s1' in (j.get('body') or ''),
          f'{st} {txt[:300]}')
    st, j, txt = uread(f'urb://{ship_a}/k/{NS}/two')
    check('urb_read: a memory never shared answers 404', st == 404, f'{st} {txt[:300]}')

    # ── sensitive gate ── An agent key on B reads A's shared memories by its
    # web scope. A sensitive one reads only to a cleared key, which it taints.
    # A's index marks a sensitive memory's row, so the folder lists it to a
    # cleared key only.
    def bkey(name, sens):
        st, txt = b('POST', '/apps/lattice/key-mint', json.dumps({
            'name': name, 'by': f'two-ship-{name}-{os.getpid()}',
            'scope': {'memory': 'none', 'pages': {'all': 'none'}, 'web': {'all': None}, 'sensitive': sens}}))
        m = js(txt) or {}
        return m.get('token'), (m.get('key') or {}).get('id'), f'{st} {txt[:200]}'

    def tainted(kid):
        rows = js(b('GET', '/apps/lattice/keys')[1])
        r = next((k for k in rows if k.get('id') == kid), {}) if isinstance(rows, list) else {}
        return r.get('tainted_until') is not None

    def kread(u, tok):
        st, txt = b('GET', f'/apps/lattice/urb-read?url={q(u, safe="")}', auth=tok)
        return st, js(txt) or {}, txt

    utok, ukid, why = bkey('memshare-plain', False)
    check('sensitive gate: B mints an uncleared key', bool(utok), why)
    ctok, ckid, why = bkey('memshare-cleared', True)
    check('sensitive gate: B mints a cleared key', bool(ctok), why)
    if utok and ctok:
        st, j, txt = kread(f'urb://{ship_a}/k/{NS}/f4/p', utok)
        check('sensitive gate: an uncleared key reads a plain memory',
              st == 200 and 'plain f4 p' in (j.get('body') or ''), f'{st} {txt[:300]}')
        st, j, txt = kread(f'urb://{ship_a}/k/{NS}/f4/s1', utok)
        check('sensitive gate: an uncleared key cannot read a sensitive memory',
              st == 404 and 'f4 s1' not in txt, f'{st} {txt[:300]}')
        check('sensitive gate: the uncleared key is not tainted', not tainted(ukid), 'tainted')
        plain = {f'urb://{ship_a}/k/{NS}/f4/{k}' for k in ('p', 'p2')}
        sens = {f'urb://{ship_a}/k/{NS}/f4/{k}' for k in ('s1', 's2')}
        st, j, txt = kread(f'urb://{ship_a}/k/{NS}/f4/', utok)
        urls = {e.get('url') for e in j.get('entries') or []}
        check('sensitive gate: the folder lists only plain memories to an uncleared key',
              st == 200 and urls == plain, f'{st} {txt[:300]}')
        st, j, txt = kread(f'urb://{ship_a}/k/{NS}/f4/', ctok)
        urls = {e.get('url') for e in j.get('entries') or []}
        check('sensitive gate: the folder lists every memory to a cleared key',
              st == 200 and urls == plain | sens, f'{st} {txt[:300]}')
        st, j, txt = kread(f'urb://{ship_a}/k/{NS}/f4/s1', ctok)
        check('sensitive gate: a cleared key reads a sensitive memory',
              st == 200 and 'f4 s1' in (j.get('body') or ''), f'{st} {txt[:300]}')
        until('sensitive gate: the cleared key is tainted', lambda: tainted(ckid) or 'not tainted', secs=30)
        # the /t/ address in A's physical desk-base form names the same
        # memories as /k, so it answers as /k does
        tk = f'urb://{ship_a}/t{sb}/know/vault/{NS}/f4'
        st, j, txt = kread(tk + '/p', utok)
        check('desk-base: an uncleared key reads a plain memory',
              st == 200 and 'plain f4 p' in (j.get('body') or ''), f'{st} {txt[:300]}')
        for u in ('s1', 's1/entry'):
            st, j, txt = kread(f'{tk}/{u}', utok)
            check(f'desk-base: {u} gives an uncleared key no sensitive body',
                  st == 404 and 'f4 s1' not in txt, f'{st} {txt[:300]}')
        st, j, txt = kread(tk + '/dir-index', utok)
        leak = [s for s in (f'/{NS}/f4/s1', f'/{NS}/f4/s2', 'f4 s1', 'f4 s2') if s in txt]
        check('desk-base: dir-index gives an uncleared key no sensitive row',
              st == 404 and not leak, f'{st} {leak} {txt[:300]}')

    # ── keyed reads and saves ── /browse-file and /remote-save are the other
    # routes B's keys reach A's memories by, and they keep the same rule. An
    # uncleared key reads no sensitive memory, sees no sensitive row of a
    # folder's index and writes over no sensitive memory, not even a no-op
    # that would confirm a guessed body. A cleared key reads one and is
    # tainted by it.
    def kbread(path, tok):
        st, txt = b('GET', f'/apps/lattice/browse-file?ship={q(ship_a)}&path={q(path)}', auth=tok)
        return st, js(txt) or {}, txt

    def wkey(name, sens=False):
        st, txt = b('POST', '/apps/lattice/key-mint', json.dumps({
            'name': name, 'by': f'two-ship-{name}-{os.getpid()}',
            'scope': {'memory': 'none', 'pages': {'all': 'none'},
                      'web': {'some': {ship_a: {'read': [sb], 'write': [sb]}}}, 'sensitive': sens}}))
        m = js(txt) or {}
        return m.get('token'), (m.get('key') or {}).get('id'), f'{st} {txt[:200]}'

    wtok, wkid, why = wkey('memshare-write')
    check('keyed: B mints an uncleared key that writes to A', bool(wtok), why)
    c2tok, c2kid, why = bkey('memshare-cleared2', True)
    check('keyed: B mints a second cleared key', bool(c2tok), why)
    if utok and wtok and c2tok:
        st, j, txt = kbread(entry('f4/s1'), utok)
        check('keyed: browse-file gives an uncleared key no sensitive memory',
              st == 404 and 'f4 s1' not in txt, f'{st} {txt[:300]}')
        st, j, txt = kbread(entry('f4/p'), utok)
        check('keyed: browse-file gives an uncleared key a plain memory',
              st == 200 and 'plain f4 p' in (j.get('body') or ''), f'{st} {txt[:300]}')
        ix = f'{sb}/know/vault/{NS}/f4/dir-index'
        st, j, txt = kbread(ix, utok)
        body = j.get('body') or ''
        check("keyed: browse-file lists an uncleared key only f4's plain rows",
              st == 200 and f'/{NS}/f4/p\t' in body and f'/{NS}/f4/s1\t' not in body
              and f'/{NS}/f4/s2\t' not in body, f'{st} {txt[:300]}')
        st, j, txt = kbread(ix, c2tok)
        check("keyed: browse-file lists a cleared key f4's sensitive rows",
              st == 200 and f'/{NS}/f4/s1\t' in (j.get('body') or ''), f'{st} {txt[:300]}')
        check('keyed: the second cleared key is not tainted yet', not tainted(c2kid), 'tainted')
        st, j, txt = kbread(entry('f4/s1'), c2tok)
        check('keyed: browse-file gives a cleared key a sensitive memory',
              st == 200 and 'f4 s1' in (j.get('body') or ''), f'{st} {txt[:300]}')
        until('keyed: browse-file taints the cleared key', lambda: tainted(c2kid) or 'not tainted', secs=30)
        rv = brev('ks')
        st, j, txt = rsave('ks', KS, rv, auth=wtok)
        check("keyed: remote-save will not confirm a sensitive memory's body to an uncleared key",
              st == 403, f'{st} {txt[:200]}')
        st, j, txt = rsave('ks', 'memshare ks from an uncleared key', rv, auth=wtok)
        check('keyed: remote-save refuses an uncleared key over a sensitive memory', st == 403,
              f'{st} {txt[:200]}')
        settle('keyed remote-save')
        check("keyed: A's ks is unchanged", aread('ks') == KS, aread('ks'))
    # a cleared key that saves over a sensitive memory has read its body,
    # even when the save is a no-op that changes nothing
    cwtok, cwkid, why = wkey('memshare-cwrite', True)
    check('keyed: B mints a cleared key that writes to A', bool(cwtok), why)
    if cwtok:
        check('keyed: the cleared write key is not tainted yet', not tainted(cwkid), 'tainted')
        st, j, txt = rsave('ks', KS, brev('ks'), auth=cwtok)
        check('keyed: a no-op remote-save by a cleared key lands', landed(st, j), f'{st} {txt[:200]}')
        until('keyed: remote-save taints the cleared key', lambda: tainted(cwkid) or 'not tainted', secs=30)
    for k in (ukid, ckid, wkid, c2kid, cwkid):
        if k:
            b('POST', f'/apps/lattice/key-revoke?id={q(k)}')

    # ── ban clears ──
    check('ban clears: B lists rows from A before the ban', bool(swm()), 'no rows')
    st, txt = lat('POST', f'ban?ship={q(ship_b)}')
    try:
        check('ban clears: ban answers 200', st == 200, f'{st} {txt[:200]}')
        until('ban clears', lambda: True if not swm() else [e.get('path') for e in swm()], secs=60)
    finally:
        st, txt = lat('POST', f'unban?ship={q(ship_b)}')
    check('ban clears: unban answers 200', st == 200, f'{st} {txt[:200]}')

    # ── part 5: a lowered or lost grant takes edit away ──
    # Edit lives in A's grant records: own-grants for a memory and
    # share-grants for a folder. A share for read sets a memory's own grant
    # to read. A ban or a group delete drops the group's own grants with
    # its roads, so a later share for read gives read. Each drop shows in
    # know-shares before anything is shared again.
    def refused_save(k, label):
        was = aread(k)
        st, j, txt = rsave(k, f'memshare {k} from B after {label}', brev(k))
        check(f'{label}: B cannot edit {k}', unverified(st, j), f'{st} {txt[:200]}')
        settle(f'{label} {k}')
        check(f"{label}: A's {k} is unchanged", aread(k) == was, aread(k))

    def granted(k, side):
        st, j = shares(k, 0)
        return (j or {}).get(side) if st == 200 else f'{st} {j}'

    def none_on(k, side):
        return lambda: True if granted(k, side) == [] else granted(k, side)

    # ── edit lowered to read ──
    save('lo', 'memshare lo body')
    st, txt = share('lo', 0, WHO, mode='edit')
    check('lowered: lo shared with B for edit', st == 200, f'{st} {txt[:200]}')
    until('lowered: B reads lo', lambda: reads('lo', 'memshare lo body'))
    st, j, txt = rsave('lo', 'memshare lo edited by B', brev('lo'))
    check('lowered: B edits lo', landed(st, j), f'{st} {txt[:200]}')
    st, txt = share('lo', 0, WHO)
    check('lowered: share for read answers 200', st == 200, f'{st} {txt[:200]}')
    check('lowered: know-shares says read', granted('lo', 'ships') == [{'ship': ship_b, 'mode': 'read'}],
          granted('lo', 'ships'))
    refused_save('lo', 'lowered')

    # ── ban, unban, share for read ──
    save('bn', 'memshare bn body')
    st, txt = share('bn', 0, WHO, mode='edit')
    check('banned: bn shared with B for edit', st == 200, f'{st} {txt[:200]}')
    until('banned: B reads bn', lambda: reads('bn', 'memshare bn body'))
    st, txt = lat('POST', f'ban?ship={q(ship_b)}')
    try:
        check('banned: ban answers 200', st == 200, f'{st} {txt[:200]}')
        until('banned: know-shares drops B from bn', none_on('bn', 'ships'), secs=60)
    finally:
        st, txt = lat('POST', f'unban?ship={q(ship_b)}')
    check('banned: unban answers 200', st == 200, f'{st} {txt[:200]}')
    st, txt = share('bn', 0, WHO)
    check('banned: bn shared with B for read', st == 200, f'{st} {txt[:200]}')
    until('banned: B reads bn again', lambda: reads('bn', 'memshare bn body'))
    check('banned: know-shares says read for bn', granted('bn', 'ships') == [{'ship': ship_b, 'mode': 'read'}],
          granted('bn', 'ships'))
    refused_save('bn', 'banned')

    # ── group delete and recreate ──
    G2 = f'mh{os.getpid()}'

    def make_g2():
        return lat('POST', f'share-group-save?name={G2}',
                   json.dumps({'ships': [ship_b], 'peek': [], 'make': [], 'v': 2}))
    st, txt = make_g2()
    check('group gone: group made', st == 200, f'{st} {txt[:200]}')
    save('gd', 'memshare gd body')
    st, txt = share('gd', 0, f'group={G2}', mode='edit')
    check('group gone: gd shared with the group for edit', st == 200, f'{st} {txt[:200]}')
    until('group gone: B reads gd', lambda: reads('gd', 'memshare gd body'))
    st, txt = lat('POST', f'share-group-del?name={G2}')
    check('group gone: delete answers 200', st == 200, f'{st} {txt[:200]}')
    until('group gone: know-shares drops the group from gd', none_on('gd', 'groups'), secs=60)
    st, txt = make_g2()
    check('group gone: group made again', st == 200, f'{st} {txt[:200]}')
    st, txt = share('gd', 0, f'group={G2}')
    check('group gone: gd shared with the group for read', st == 200, f'{st} {txt[:200]}')
    until('group gone: B reads gd again', lambda: reads('gd', 'memshare gd body'))
    check('group gone: know-shares says read for gd', granted('gd', 'groups') == [{'name': G2, 'mode': 'read'}],
          granted('gd', 'groups'))
    refused_save('gd', 'group gone')

    # ── a group named like a ship ── dev is a galaxy's name too. A group
    # the owner named dev that holds B is a group, not the ship ~dev.
    st, txt = lat('POST', 'share-group-save?name=dev', json.dumps({'ships': [ship_b], 'peek': [], 'make': [], 'v': 2}))
    check('ship-like group: dev made', st == 200, f'{st} {txt[:200]}')
    save('gv', 'memshare gv body')
    st, txt = share('gv', 0, 'group=dev')
    check('ship-like group: gv shared with dev', st == 200, f'{st} {txt[:200]}')
    st, j = shares('gv', 0)
    check('ship-like group: know-shares lists dev under groups',
          st == 200 and (j or {}).get('groups') == [{'name': 'dev', 'mode': 'read'}]
          and (j or {}).get('ships') == [], f'{st} {j}')
    # /share-groups marks B's own group with its ship, and dev with none
    by = {g.get('name'): g for g in js(lat('GET', 'share-groups')[1]) or []}
    check('ship-like group: share-groups gives ship for B\'s group and null for dev',
          (by.get(ship_b[1:]) or {}).get('ship') == ship_b
          and 'ship' in (by.get('dev') or {}) and by['dev']['ship'] is None,
          {n: g.get('ship', 'absent') for n, g in by.items()})

    # ── nested unshare ── A memory under two shared folders keeps only what
    # the folders that granted it give. nf is shared with B. nf/b/s, saved
    # sensitive after, is in no grant of nf's. nf/b is then shared with its
    # count confirmed. Unsharing nf/b takes nf/b/s back while nf still
    # shares with B, and leaves nf/b/q, which nf granted as well.
    save('nf/p', 'memshare nf p')
    st, txt = share('nf', 1, WHO)
    check('nested unshare: nf shared with B', st == 200, f'{st} {txt[:200]}')
    until('nested unshare: B reads nf/p', lambda: reads('nf/p', 'memshare nf p'))
    save('nf/b/s', SEN + 'nf b s')
    save('nf/b/q', 'memshare nf b q')
    until('nested unshare: B reads nf/b/q', lambda: reads('nf/b/q', 'memshare nf b q'))
    check_closed('nested unshare: B cannot read nf/b/s before nf/b is shared', entry('nf/b/s'))
    st, txt = share('nf/b', 1, WHO, sens=1)
    check('nested unshare: nf/b shared with B', st == 200, f'{st} {txt[:200]}')
    until('nested unshare: B reads nf/b/s', lambda: reads('nf/b/s', 'nf b s'))
    st, txt = share('nf/b', 1, WHO, verb='unshare-file')
    check('nested unshare: nf/b unshared', st == 200, f'{st} {txt[:200]}')
    until('nested unshare: B cannot read nf/b/s', lambda: closed(entry('nf/b/s'))[0] or closed(entry('nf/b/s'))[1],
          secs=60)
    until('nested unshare: B still reads nf/b/q', lambda: reads('nf/b/q', 'memshare nf b q'))
    until('nested unshare: B still reads nf/p', lambda: reads('nf/p', 'memshare nf p'))

    # B still holds nf/b's index through nf. Once no grant of nf/b/s is
    # left, that index stops listing it.
    def lists(d, q, k, want):
        # B reads folder d's index with plain q in it, and k listed if want
        def f():
            st, j, txt = bread(f'{sb}/know/vault/{NS}/{d}/dir-index')
            body = (j or {}).get('body') or ''
            if st != 200 or f'/{NS}/{q}\t' not in body:
                return f'{st} {txt[:200]}'
            return True if (f'/{NS}/{k}\t' in body) == want else body[:300]
        return f
    until('nested unshare: nf/b/dir-index stops listing nf/b/s',
          lists('nf/b', 'nf/b/q', 'nf/b/s', False), secs=60)

    # ── two groups ── A folder gives a memory only to the groups it granted
    # it to. ng is shared with B for edit. ng/b/s, saved sensitive after,
    # is then granted by ng's share with group H, its count confirmed: H
    # gets it and B does not. ng/b is shared with B for read, its count
    # confirmed. B may read ng/b/s and may not edit it, and loses it when
    # ng/b is unshared. A hand share of it to B goes with its hand unshare.
    H = f'mi{os.getpid()}'
    st, txt = lat('POST', f'share-group-save?name={H}', json.dumps({'ships': ['~nec'], 'peek': [], 'make': [], 'v': 2}))
    check('two groups: H made', st == 200, f'{st} {txt[:200]}')
    save('ng/p', 'memshare ng p')
    st, txt = share('ng', 1, WHO, mode='edit')
    check('two groups: ng shared with B for edit', st == 200, f'{st} {txt[:200]}')
    until('two groups: B reads ng/p', lambda: reads('ng/p', 'memshare ng p'))
    save('ng/b/s', SEN + 'ng b s')
    save('ng/b/q', 'memshare ng b q')
    until('two groups: B reads ng/b/q', lambda: reads('ng/b/q', 'memshare ng b q'))
    st, txt = share('ng', 1, f'group={H}', sens=1)
    check('two groups: ng shared with H, its count confirmed', st == 200, f'{st} {txt[:200]}')
    check_closed("two groups: H's share gives B nothing", entry('ng/b/s'))
    st, txt = share('ng/b', 1, WHO, sens=1)
    check('two groups: ng/b shared with B for read', st == 200, f'{st} {txt[:200]}')
    until('two groups: B reads ng/b/s', lambda: reads('ng/b/s', 'ng b s'))
    refused_save('ng/b/s', 'two groups')
    st, txt = share('ng/b', 1, WHO, verb='unshare-file')
    check('two groups: ng/b unshared', st == 200, f'{st} {txt[:200]}')
    until('two groups: B cannot read ng/b/s', gone('ng/b/s'), secs=60)
    until('two groups: B still reads ng/b/q', lambda: reads('ng/b/q', 'memshare ng b q'))
    until('two groups: B still reads ng/p', lambda: reads('ng/p', 'memshare ng p'))
    st, txt = share('ng/b/s', 0, WHO, sens=1)
    check('two groups: ng/b/s shared with B by hand', st == 200, f'{st} {txt[:200]}')
    until('two groups: B reads ng/b/s by hand', lambda: reads('ng/b/s', 'ng b s'))
    st, txt = share('ng/b/s', 0, WHO, verb='unshare-file')
    check('two groups: the hand share undone', st == 200, f'{st} {txt[:200]}')
    until('two groups: B loses ng/b/s with its hand share', gone('ng/b/s'), secs=60)
    # Deleting H takes ng's grant to H out of grant-via as an unshare
    # does, so ng's index, which B holds, stops listing ng/b/s.
    until('two groups: ng/dir-index lists ng/b/s while H holds it',
          lists('ng', 'ng/b/q', 'ng/b/s', True), secs=60)
    st, txt = lat('POST', f'share-group-del?name={H}')
    check('two groups: H deleted', st == 200, f'{st} {txt[:200]}')
    until('two groups: ng/dir-index stops listing ng/b/s once H is gone',
          lists('ng', 'ng/b/q', 'ng/b/s', False), secs=60)
    until('two groups: B still reads ng/b/q once H is gone', lambda: reads('ng/b/q', 'memshare ng b q'))

    # ── list=1 ── dl is a memory and a folder. Its address reads the memory,
    # and with list=1 the folder, as a trailing / does and as for a /p address.
    save('dl', 'memshare dl body')
    save('dl/x', 'memshare dl x')
    st, txt = share('dl', 0, WHO)
    check('list=1: dl shared with B', st == 200, f'{st} {txt[:200]}')
    st, txt = share('dl', 1, WHO)
    check('list=1: dl folder shared with B', st == 200, f'{st} {txt[:200]}')
    until('list=1: B reads dl/x', lambda: reads('dl/x', 'memshare dl x'))
    du = f'urb://{ship_a}/k/{NS}/dl'
    st, j, txt = uread(du)
    check('list=1: the address reads the memory', st == 200 and 'memshare dl body' in (j.get('body') or ''),
          f'{st} {txt[:300]}')
    st, txt = b('GET', f'/apps/lattice/urb-read?url={q(du, safe="")}&list=1')
    j = js(txt) or {}
    urls = {e.get('url') for e in j.get('entries') or []}
    check('list=1: lists the folder', st == 200 and j.get('kind') == 'folder' and urls == {f'{du}/x'},
          f'{st} {txt[:300]}')

    # ── clean up ──
    if kid:
        lat('POST', f'key-revoke?id={q(kid)}')
    share('one2', 0, f'group={G}', verb='unshare-file')
    for k, d in (('a', 0), ('c', 1), ('f', 1), ('s', 0), ('one-moved', 0), ('e1', 0), ('e2', 0), ('r1', 0),
                 ('f4', 1), ('ks', 0), ('lo', 0), ('bn', 0), ('nf', 1), ('dl', 0), ('dl', 1), ('ng', 1)):
        share(k, d, WHO, verb='unshare-file')
    share('gv', 0, 'group=dev', verb='unshare-file')
    lat('POST', f'share-group-del?name={G}')
    lat('POST', f'share-group-del?name={G2}')
    lat('POST', 'share-group-del?name=dev')
    lat('POST', f'share-group-del?name={H}')
    for k in ('one', 'two', 'a', 'a/b', 'c', 'c/d', 'f/p', 'f/s1', 'f/s2', 's',
              'f/x/dir-index', 'f/x/entry', 'f/x/sensitive', 'one2',
              'one-moved', 'f/s3', 'f/s4', 'f/p2', 'f/p3', 'g/p', 'h',
              'e1', 'e2', 'r1', 'settle', 'f4/p', 'f4/s1', 'f4/s2', 'f4/s3', 'f4/p2',
              'ks', 'lo', 'bn', 'gd', 'gv', 'nf/p', 'nf/b/s', 'nf/b/q', 'dl', 'dl/x',
              'ng/p', 'ng/b/s', 'ng/b/q'):
        lat('POST', f'know-delete?key={q(NS + "/" + k)}')

    print(f'{len(fails)} failure(s)' if fails else 'all ok')
    sys.exit(1 if fails else 0)


if __name__ == '__main__':
    main()
