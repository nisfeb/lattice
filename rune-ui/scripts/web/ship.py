#!/usr/bin/env python3
"""Puts the web build on a ship as pages of the owner's, and takes it off.

A ship has no route for a folder of files, but it serves an owner's own html
and js pages as they are, at /apps/lattice/f/<page>, with the right type and
in the ship's own origin. So the build goes up as pages under one folder:

  <under>/index      html: the page to open, /apps/lattice/f/<under>/index
  <under>/app        js: wasm-bindgen's loader, its imports pointed at the pages below
  <under>/s-<name>   js: each of Rune's snippets
  <under>/w0, w1...  js: the wasm, gzipped, as base64 text in pieces

  ship.py install URL COOKIE_FILE [--web target/web]         installs into the ship's /rune runtime (default UI at /apps/lattice/rune)
  ship.py put  URL COOKIE_FILE [--under rune] [--web target/web] [--piece 900000]
  ship.py drop URL COOKIE_FILE [--under rune]
  ship.py pack OUT_DIR [--under rune] [--web target/web]     writes the pages as files, to look at

Nothing is written outside <under>. `drop` deletes that folder's pages and nothing else.
"""
import argparse, base64, gzip, os, re, sys, urllib.parse, urllib.request

INDEX = """<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no,viewport-fit=cover">
<meta name="color-scheme" content="light dark">
<title>lattice</title>
<style>:root{--bg:#f0f1f4;--text:#1a1c1f;--scrollbar-track:#ffffff;--scrollbar-thumb:#c2cbd9}@media(prefers-color-scheme:dark){:root{--bg:#121314;--text:#eff0f2;--scrollbar-track:#1c1d20;--scrollbar-thumb:#3a3f4b}}html,body{margin:0;width:100%;height:100%;overflow:hidden;overscroll-behavior:none;touch-action:none;background:var(--bg);color:var(--text)}*{scrollbar-width:thin;scrollbar-color:var(--scrollbar-thumb) var(--scrollbar-track)}*::-webkit-scrollbar{width:8px;height:8px}*::-webkit-scrollbar-track,*::-webkit-scrollbar-corner{background:var(--scrollbar-track)}*::-webkit-scrollbar-thumb{background:var(--scrollbar-thumb);border-radius:999px;border:2px solid var(--scrollbar-track)}#status{font:16px system-ui;padding:24px;line-height:1.5}</style>
<div id="status">Loading…</div>
<script type="module">
const status = document.querySelector('#status');
if (!navigator.gpu || typeof WebAssembly.Suspending !== 'function') {
    // this client draws with WebGPU and suspends async requests with JSPI
    status.innerHTML = 'This browser lacks WebGPU or WebAssembly JSPI, which this version of lattice requires. <a id="classic" href="/apps/lattice/app">Open lattice in the usual web client</a>.';
} else {
    try {
        const { default: init, boot } = await import('./app');
        const parts = await Promise.all([...Array(PIECES).keys()].map((i) => import('./w' + i)));
        const gz = Uint8Array.from(atob(parts.map((p) => p.default).join('')), (c) => c.charCodeAt(0));
        const wasm = await new Response(new Blob([gz]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
        await init({ module_or_path: wasm });
        await boot();
        status.remove();
    } catch (error) {
        status.textContent = String(error);
        console.error(error);
    }
}
</script>
</html>
"""

def pages(web, piece):
    """The build as pages: name (under the folder), kind, text."""
    out = []
    app = open(os.path.join(web, 'app.js'), encoding='utf-8').read()
    snippets = {}
    for root, _, files in os.walk(os.path.join(web, 'snippets')):
        for f in sorted(files):
            if f.endswith('.js'):
                rel = './' + os.path.relpath(os.path.join(root, f), web).replace(os.sep, '/')
                rel_parts = os.path.relpath(os.path.join(root, f), os.path.join(web, 'snippets')).replace(os.sep, '/').split('/')
                crate = re.sub(r'-[0-9a-f]{16}$', '', rel_parts[0]) if len(rel_parts) > 1 else ''
                stem = '-'.join(p for p in (crate, f[:-3]) if p)
                name = 's-' + re.sub(r'[^a-z0-9]+', '-', stem.lower()).strip('-')
                assert name not in [n for n, _ in snippets.values()], 'two snippets with one name: ' + name
                snippets[rel] = (name, open(os.path.join(root, f), encoding='utf-8').read())
    for rel, (name, text) in snippets.items():
        assert not re.search(r"""^\s*import\s.*from\s+['"]\.""", text, re.M), 'a snippet imports a file beside it: ' + rel
        # only where a file is imported from. The same text is also the name the wasm asks for its imports by, which must stay
        app = re.sub(r'''(\bfrom\s*)(['"])''' + re.escape(rel) + r'''\2''', lambda m: m.group(1) + m.group(2) + './' + name + m.group(2), app)
        out.append((name, 'js', text))
    assert not re.search(r'''\bfrom\s*['"]\./snippets/''', app), 'an import of a snippet was not pointed at its page'
    # a multiple of four characters a piece, so the pieces join into one base64 text
    b64 = base64.b64encode(gzip.compress(open(os.path.join(web, 'app_bg.wasm'), 'rb').read(), 9, mtime=0)).decode()
    piece -= piece % 4
    parts = [b64[i:i + piece] for i in range(0, len(b64), piece)]
    out += [('w%d' % i, 'js', 'export default "%s";\n' % p) for i, p in enumerate(parts)]
    out.append(('app', 'js', app))
    # last, so the page to open is there only once everything it loads is
    out.append(('index', 'html', INDEX.replace('PIECES', str(len(parts)))))
    return out

def call(url, cookie, method, path, body=None):
    req = urllib.request.Request(url + '/apps/lattice/' + path, data=body, method=method, headers={'cookie': cookie, 'origin': url})
    try:
        with urllib.request.urlopen(req, timeout=300) as r: return r.status, r.read().decode('utf-8', 'replace')
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode('utf-8', 'replace')

def install_runtime(url, cookie, web_dir):
    """Pack target/web and install into the ship's /rune runtime via /rune-install."""
    import functools, http.server, json, subprocess, tempfile, threading, time
    repo_root = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
    packer = os.path.join(repo_root, 'scripts', 'build-rune-web.mjs')
    with tempfile.TemporaryDirectory(prefix='lattice-rune-web-') as tmp:
        subprocess.run(['node', packer, '--pack', tmp, '--web', web_dir], check=True)
        handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=tmp)
        srv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), handler)
        port = srv.server_address[1]
        t = threading.Thread(target=srv.serve_forever, daemon=True)
        t.start()
        try:
            st, body = call(url, cookie, 'GET', 'streams')
            if st != 200:
                sys.exit(f'stopped: GET /apps/lattice/streams answered {st}: {body[:160]}')
            base_path = json.loads(body).get('base')
            if not base_path:
                sys.exit('stopped: /apps/lattice/streams returned no base path')
            src_url = f'http://127.0.0.1:{port}/'
            req_mk = urllib.request.Request(
                url + '/grubbery/ball' + base_path + '/rune',
                data=urllib.parse.urlencode({'action': 'create-file', 'filename': 'source.json', 'blot': '/json'}).encode(),
                method='POST',
                headers={'cookie': cookie, 'content-type': 'application/x-www-form-urlencoded'},
            )
            try:
                urllib.request.urlopen(req_mk, timeout=60).read()
            except urllib.error.HTTPError:
                pass  # already exists
            req_wr = urllib.request.Request(
                url + '/grubbery/ball' + base_path + '/rune/source.json',
                data=urllib.parse.urlencode({'action': 'write-text', 'content': json.dumps({'url': src_url})}).encode(),
                method='POST',
                headers={'cookie': cookie, 'content-type': 'application/x-www-form-urlencoded'},
            )
            with urllib.request.urlopen(req_wr, timeout=60) as r:
                if r.status not in (200, 303):
                    sys.exit(f'stopped: writing source.json answered {r.status}')
            st, said = call(url, cookie, 'POST', 'rune-install', b'')
            if st != 200:
                sys.exit(f'stopped: POST /apps/lattice/rune-install answered {st}: {said[:160]}')
            for _ in range(180):
                time.sleep(1.5)
                st, text = call(url, cookie, 'GET', 'rune-status')
                if st != 200:
                    continue
                d = json.loads(text)
                if d.get('busy'):
                    continue
                if d.get('error'):
                    sys.exit('stopped: rune-install failed: ' + str(d['error']))
                if d.get('have'):
                    print('installed Rune UI %s. Open %s/apps/lattice/rune' % (d['have'], url))
                    return
            sys.exit('stopped: timed out waiting for rune-install')
        finally:
            srv.shutdown()

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('what', choices=['install', 'put', 'drop', 'pack'])
    ap.add_argument('where')
    ap.add_argument('cookie_file', nargs='?')
    ap.add_argument('--under', default='rune')
    ap.add_argument('--web', default='target/web')
    ap.add_argument('--piece', type=int, default=900000)
    a = ap.parse_args()
    assert re.fullmatch(r'[a-z0-9-]+', a.under), 'the folder is one plain name'
    if a.what == 'pack':
        os.makedirs(a.where, exist_ok=True)
        for name, kind, text in pages(a.web, a.piece):
            open(os.path.join(a.where, name + '.' + kind), 'w', encoding='utf-8').write(text)
            print('%-14s %9d' % (name + '.' + kind, len(text.encode())))
        return
    url = a.where.rstrip('/'); cookie = open(a.cookie_file).read().strip()
    if a.what == 'install':
        install_runtime(url, cookie, a.web)
        return
    if a.what == 'drop':
        code, text = call(url, cookie, 'POST', 'page-del?name=' + a.under)
        print('drop', a.under, code, text[:120]); sys.exit(0 if code == 200 else 1)
    call(url, cookie, 'POST', 'folder-new?name=' + a.under)
    total = 0
    # each put is marked with its time. A ship does not bring a deleted page back when it is saved again with the very
    # text it had: it answers 200, serves it, and leaves it out of the tree. The mark makes the text new every time
    import time
    mark = 'put %d' % time.time()
    for name, kind, text in pages(a.web, a.piece):
        text = ('<!-- %s -->\n' if kind == 'html' else '// %s\n') % mark + text
        body = text.encode(); total += len(body)
        code, said = call(url, cookie, 'POST', 'page-save?name=%s&type=%s' % (urllib.parse.quote(a.under + '/' + name, safe=''), kind), body)
        print('%-22s %9d  %s %s' % (a.under + '/' + name, len(body), code, '' if code == 200 else said[:160]))
        if code != 200: sys.exit('stopped: the ship refused ' + name)
    print('put %d bytes. Open %s/apps/lattice/f/%s/index' % (total, url, a.under))

main()
