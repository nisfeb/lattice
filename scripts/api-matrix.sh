#!/usr/bin/env bash
# HTTP API integration matrix for the lattice nexus. Exercises the editor
# routes, sharing (page + tree), recursive delete, the knowledge store, the
# compile-error surface, redirects, the auth boundary, the write and publish
# lifecycle and display names against a running ship (the tyr harness by
# default). Never run against production.
#
# Usage:  scripts/api-matrix.sh
# Env:    LATTICE_URL     ship base (required, a throwaway ship)
#         LATTICE_COOKIE  cookie file (required)
set -uo pipefail

. "$(dirname "${BASH_SOURCE[0]}")/lib/matrix.sh"
need_cookie
P="apimx-$$"                 # per-run namespace, deleted at the end

code(){ curl -s -o /dev/null -w '%{http_code}' "$@"; }
G()   { curl -s -H "$CK" "$@"; }
sc()  { code -H "$CK" "$@"; }
# field <route> <path> <key>: one node's field, as page-tree or page-dump
# reports it. <none> when the node has no such key, <missing> when there is
# no such node.
field() { G "$B/$1" | python3 -c "
import json,sys
ns=[n for n in json.load(sys.stdin)['nodes'] if n['path']=='$2']
print(ns[0].get('$3','<none>') if ns else '<missing>')"; }

# settle gate: right after a deploy the pier answers at 5-10s and every
# timing-adjacent assertion below would measure churn instead of behavior
okr=0
for i in $(seq 1 40); do
  t0=$(date +%s%N)
  curl -s -m 30 -o /dev/null -H "$CK" "$B"
  el=$(( ($(date +%s%N) - t0) / 1000000 ))
  if [ "$el" -lt 4000 ]; then okr=$((okr+1)); [ $okr -ge 3 ] && break; else okr=0; fi
  sleep 5
done
[ $okr -lt 3 ] && { echo "ship never settled"; exit 1; }

echo "==> editor routes"
is "folder-new"            200 "$(sc -X POST "$B/folder-new?name=$P")"
is "page-save type=md"     200 "$(sc -X POST "$B/page-save?name=$P/note&type=md&new=1" --data-binary '# api matrix')"
is "page-save no type"     200 "$(sc -X POST "$B/page-save?name=$P/untyped&new=1" --data-binary '(add 2 2)')"
is "create-only conflict"  409 "$(sc -X POST "$B/page-save?name=$P/note&type=md&new=1" --data-binary 'dupe')"
has "page-source body"     '# api matrix' "$(G "$B/page-source?name=$P/note")"
is "kind round-trips (md)" md    "$(G "$B/page-source?name=$P/note" | python3 -c 'import json,sys;print(json.load(sys.stdin)["kind"])')"
is "no type stores hoon"   hoon  "$(G "$B/page-source?name=$P/untyped" | python3 -c 'import json,sys;print(json.load(sys.stdin)["kind"])')"
is "tree carries the node" md    "$(field page-tree "$P/note" kind)"
has "page-preview renders" '<h1' "$(curl -s -H "$CK" -X POST "$B/page-preview?type=md" --data-binary '# preview probe')"

echo "==> sharing: page"
is "share=shared"          200 "$(sc -X POST "$B/page-share?name=$P/note&mode=shared")"
is "source sees shared"    shared "$(G "$B/page-source?name=$P/note" | python3 -c 'import json,sys;print(json.load(sys.stdin)["share"])')"
is "tree sees shared"      shared "$(field page-tree "$P/note" share)"
# an unknown mode is refused, and the page keeps the share it had (the
# server has answered 400 since 2026-07-30). Pin that so a client sending a
# bad mode can never silently *publish*
is "unknown mode refused" 400 "$(sc -X POST "$B/page-share?name=$P/note&mode=public")"
is "  ...and the share is unchanged" shared "$(G "$B/page-source?name=$P/note" | python3 -c 'import json,sys;print(json.load(sys.stdin)["share"])')"
is "share on missing page" 404 "$(sc -X POST "$B/page-share?name=$P/ghost&mode=shared")"

echo "==> sharing: tree (clearweb site publish)"
is "share-tree clearweb"   200 "$(sc -X POST "$B/page-share-tree?name=$P&mode=clearweb")"
sleep 2
is "public /c/ read, no cookie" 200 "$(code "$B/c/$P/note")"
is "tree reflects clearweb" clearweb "$(field page-tree "$P/note" share)"
is "share-tree private"    200 "$(sc -X POST "$B/page-share-tree?name=$P&mode=private")"
sleep 2
is "public read revoked"   404 "$(code "$B/c/$P/note")"

echo "==> compile errors (hoon page)"
is "save broken hoon"      200 "$(sc -X POST "$B/page-save?name=$P/broken&type=hoon&new=1" --data-binary '|=(x=@ (undefined-arm x))')"
sleep 3
errs="$(G "$B/page-errors?name=$P/broken")"
if [ -n "$(printf '%s' "$errs" | tr -d '[:space:]')" ]; then ok "page-errors reports the failure"; else bad "page-errors reports the failure" "empty"; fi

echo "==> a new page holds only the grubs it needs"
# gls <name>: the grubs in a page's dir, sorted, on one line
GB=$(G "$B/streams" | python3 -c 'import json,sys;print(json.load(sys.stdin)["base"])')
gls() { G "$URL/grubbery/api/peek$GB/page/$1/" | python3 -c 'import json,sys;print(" ".join(sorted(json.load(sys.stdin).get("files",[]))))'; }
# haveg <name> <grub>: yes when the page's dir holds the grub
haveg() { case " $(gls "$1") " in *" $2 "*) echo yes;; *) echo no;; esac; }
# waitg <name> <grub> [secs]: wait until the page's dir holds the grub
waitg() { local i; for i in $(seq 1 "${3:-30}"); do [ "$(haveg "$1" "$2")" = yes ] && return 0; sleep 1; done; return 1; }
# shown <name>: the page's view, as the reader serves it (a hoon page has no
# page-source render, and a content page's body is in the same view)
GS=$(G "$URL/~/host")
shown() { G "$B/x/$GS$GB/page/$1/"; }
# untilshown <name> <text> [secs]: wait until the render holds the text
showhas() { local t; t=$(shown "$1"); case "$t" in *"$2"*) echo yes;; *) echo no;; esac; }
untilshown() { local i; for i in $(seq 1 "${3:-30}"); do [ "$(showhas "$1" "$2")" = yes ] && return 0; sleep 1; done; return 1; }
PRE='|=  [cmd=(unit @t) dat=(unit *) now=@da deps=(list [path *])]  ^-  result  '
is "save a content page"   200 "$(sc -X POST "$B/page-save?name=$P/lean&type=md&new=1" --data-binary '# lean body')"
waitg "$P/lean" show
is "  it renders"          yes "$(showhas "$P/lean" 'lean body')"
is "  it has no cmd grub"  no  "$(haveg "$P/lean" cmd)"
is "  and no deps grub"    no  "$(haveg "$P/lean" deps)"
is "  and no err grub, as it ran clean" no "$(haveg "$P/lean" err)"
# a command on it makes the cmd grub and runs
is "save a hoon page"      200 "$(sc -X POST "$B/page-save?name=$P/cmdp&type=hoon&new=1" --data-binary "$PRE(text ?~(cmd 'zidle' u.cmd))")"
waitg "$P/cmdp" show
is "  no cmd grub yet"     no  "$(haveg "$P/cmdp" cmd)"
untilshown "$P/cmdp" zidle
is "  it shows its idle text" yes "$(showhas "$P/cmdp" zidle)"
is "  a command is taken"  200 "$(sc -X POST "$B/page-cmd?name=$P/cmdp" --data-binary 'cmd=zfirst')"
untilshown "$P/cmdp" zfirst
is "  and the page ran it" yes "$(showhas "$P/cmdp" zfirst)"
is "  the cmd grub now exists" yes "$(haveg "$P/cmdp" cmd)"
is "  a second command is taken" 200 "$(sc -X POST "$B/page-cmd?name=$P/cmdp" --data-binary 'cmd=zsecond')"
untilshown "$P/cmdp" zsecond
is "  and run too"         yes "$(showhas "$P/cmdp" zsecond)"
# deps declared later: a page saved without deps, then saved with them
is "save a source page"    200 "$(sc -X POST "$B/page-save?name=$P/dsrc&type=hoon&new=1" --data-binary "$PRE(text 'zv1')")"
untilshown "$P/dsrc" zv1
is "  and a page with no deps" 200 "$(sc -X POST "$B/page-save?name=$P/dlate&type=hoon&new=1" --data-binary "$PRE(text 'znodeps')")"
waitg "$P/dlate" show
is "  has no deps grub"    no  "$(haveg "$P/dlate" deps)"
is "  saved again with a dep" 200 "$(sc -X POST "$B/page-save?name=$P/dlate&type=hoon" --data-binary "$PRE(needs (text ?~(deps 'zwaiting' ;;(@t +.i.deps))) ~[/page/$P/dsrc/data])")"
untilshown "$P/dlate" zv1
is "  it reads the source" yes "$(showhas "$P/dlate" zv1)"
is "  and the deps grub exists" yes "$(haveg "$P/dlate" deps)"
is "  the source changes"  200 "$(sc -X POST "$B/page-save?name=$P/dsrc" --data-binary "$PRE(text 'zv2')")"
untilshown "$P/dlate" zv2
is "  and the dependent follows" yes "$(showhas "$P/dlate" zv2)"
# an error shows, and clearing it works. The first run of a clean page
# writes no err grub (checked above), a failing one writes it, a good
# save clears it
is "save a broken page"    200 "$(sc -X POST "$B/page-save?name=$P/errp&type=hoon&new=1" --data-binary '|=(x=@ (undefined-arm x))')"
waitg "$P/errp" err
is "  its error shows"     yes "$(G "$B/page-errors?name=$P/errp" | grep -q 'compile failed' && echo yes || echo no)"
is "  fixed and saved"     200 "$(sc -X POST "$B/page-save?name=$P/errp" --data-binary "$PRE(text 'zfixed')")"
untilshown "$P/errp" zfixed
is "  the error is cleared" "" "$(G "$B/page-errors?name=$P/errp" | tr -d '[:space:]')"
is "  a page that never failed reports none" "" "$(G "$B/page-errors?name=$P/lean" | tr -d '[:space:]')"
# a copy and a move of a page with and without the lazy grubs
is "move a lean page"      200 "$(sc -X POST "$B/page-move?from=$P/lean&to=$P/lean2")"
untilshown "$P/lean2" 'lean body'
is "  it renders where it landed" yes "$(showhas "$P/lean2" 'lean body')"
is "move a page that has run a command" 200 "$(sc -X POST "$B/page-move?from=$P/cmdp&to=$P/cmdp2")"
untilshown "$P/cmdp2" zidle
is "  it renders where it landed (a move carries no command)" yes "$(showhas "$P/cmdp2" zidle)"
is "  and takes a command there" 200 "$(sc -X POST "$B/page-cmd?name=$P/cmdp2" --data-binary 'cmd=zthird')"
untilshown "$P/cmdp2" zthird
is "  which it runs"       yes "$(showhas "$P/cmdp2" zthird)"

echo "==> knowledge store"
K="apimx/$$"
is "know-save"    200 "$(sc -X POST "$B/know-save?key=$K" --data-binary 'api matrix memory')"
has "know-read"   'api matrix memory' "$(G "$B/know-read?key=$K")"
is "know-tag"     200 "$(sc -X POST "$B/know-tag?key=$K&tag=APIMX")"
has "tags case-fold" '"apimx"' "$(G "$B/know-read?key=$K")"
has "know-explore by tag" "$K" "$(G "$B/know-explore?tags=apimx&match=all")"
is "know-move"    200 "$(sc -X POST "$B/know-move?from=$K&to=$K-moved")"
has "moved body"  'api matrix memory' "$(G "$B/know-read?key=$K-moved")"
has "history exists" '"revisions"' "$(G "$B/know-history?key=$K-moved")"
is "know-delete"  200 "$(sc -X POST "$B/know-delete?key=$K-moved")"
is "read after delete" 404 "$(sc "$B/know-read?key=$K-moved")"
is "know-restore" 200 "$(sc -X POST "$B/know-restore?key=$K-moved")"
has "restored body" 'api matrix memory' "$(G "$B/know-read?key=$K-moved")"
is "cleanup memory" 200 "$(sc -X POST "$B/know-delete?key=$K-moved")"

echo "==> expected_updated apply-and-flag (H1)"
# A stale expected_updated no longer 409s: the save lands and is flagged
# conflicted, with the replaced rev in prior. A matching expected is not
# flagged. The losing body stays recoverable in history either way.
KC="$K-conflict"
is  "conflict seed"              200 "$(sc -X POST "$B/know-save?key=$KC" --data-binary 'seed body')"
R1="$(G -X POST "$B/know-save?key=$KC&expected_updated=~2020.1.1" --data-binary 'stale body')"
has "conflict stale flagged"     '"conflicted":true'  "$R1"
has "conflict stale still saved" '"ok":true'          "$R1"
has "conflict stale body landed" 'stale body'         "$(G "$B/know-read?key=$KC")"
T1="$(G "$B/know-read?key=$KC" | python3 -c 'import json,sys;print(json.load(sys.stdin)["updated"])')"
R2="$(G -X POST "$B/know-save?key=$KC&expected_updated=$T1" --data-binary 'fresh body')"
has "conflict match not flagged" '"conflicted":false' "$R2"
has "conflict match body landed" 'fresh body'         "$(G "$B/know-read?key=$KC")"
is  "cleanup conflict key"       200 "$(sc -X POST "$B/know-delete?key=$KC")"

echo "==> delete past a stray trash copy, and a delete that cannot"
# A trash grub with no row in the trash index (a culled one an upgrade
# brought back) is no deleted memory the owner is offered. A delete runs
# over it, and a delete refused for a real trashed copy answers an error.
KB=$(G "$B/streams" | python3 -c 'import json,sys;print(json.load(sys.stdin)["base"])')
kex() { curl -s -o /dev/null -w '%{http_code}' -H "$CK" -X POST "$URL/grubbery/ball$KB$1" --data-urlencode "action=$2" "${@:3}"; }
KO="$K-orphan"
is "orphan: seed"     200 "$(sc -X POST "$B/know-save?key=$KO" --data-binary 'orphan seed')"
kex /know/trash-vault/apimx create-folder --data-urlencode "foldername=$$-orphan" >/dev/null
kex "/know/vault/apimx/$$-orphan" copy-grub --data-urlencode filename=entry --data-urlencode "dest=$KB/know/trash-vault/apimx/$$-orphan/entry" >/dev/null
hasnt "orphan: not in the trash list" "$KO" "$(G "$B/know-trash")"
is "orphan: delete answers ok"   200 "$(sc -X POST "$B/know-delete?key=$KO")"
is "orphan: and deleted"         404 "$(sc "$B/know-read?key=$KO")"
has "orphan: now in the trash"   "$KO" "$(G "$B/know-trash")"
is "orphan: restores"            200 "$(sc -X POST "$B/know-restore?key=$KO")"
has "orphan: restored body"      'orphan seed' "$(G "$B/know-read?key=$KO")"
is "orphan: cleanup"             200 "$(sc -X POST "$B/know-delete?key=$KO")"
KT="$K-held"
is "held: seed"            200 "$(sc -X POST "$B/know-save?key=$KT" --data-binary 'first')"
is "held: delete"          200 "$(sc -X POST "$B/know-delete?key=$KT")"
is "held: save again"      200 "$(sc -X POST "$B/know-save?key=$KT" --data-binary 'second')"
is "held: delete refused"  409 "$(sc -X POST "$B/know-delete?key=$KT")"
has "held: new one stays"  'second' "$(G "$B/know-read?key=$KT")"
has "held: trash copy kept" "$KT" "$(G "$B/know-trash")"
is "held: restore refused" 409 "$(sc -X POST "$B/know-restore?key=$KT")"
has "held: restore says why" 'holds that key' "$(G -X POST "$B/know-restore?key=$KT")"
has "held: restore left it" 'second' "$(G "$B/know-read?key=$KT")"
has "held: trash copy still kept" "$KT" "$(G "$B/know-trash")"
is "held: move aside"      200 "$(sc -X POST "$B/know-move?from=$KT&to=$KT-aside")"
is "held: restore"         200 "$(sc -X POST "$B/know-restore?key=$KT")"
has "held: restored body"  'first' "$(G "$B/know-read?key=$KT")"
is "restore twice: second refused" 409 "$(sc -X POST "$B/know-restore?key=$KT")"
is "restore of a key never in the trash" 404 "$(sc -X POST "$B/know-restore?key=$KT-never")"
for x in "$KT" "$KT-aside"; do sc -o /dev/null -X POST "$B/know-delete?key=$x" >/dev/null; done

echo "==> batch save"
# two new notes, a bad key, and a third that repeats the first: one writer
# poke, checked like single saves, including against earlier items
BB="$(G -X POST "$B/know-save-batch" -H 'content-type: application/json' --data-binary "$(python3 -c "
import json, sys
k = sys.argv[1]
body = 'batch matrix quokka lantern orchard ferry basalt meridian'
print(json.dumps({'items': [
  {'key': k + '/a', 'body': body, 'author': 'apimx'},
  {'key': k + '/b', 'body': 'batch matrix second note, unrelated words entirely', 'author': 'apimx'},
  {'key': 'Bad Key', 'body': 'x'},
  {'key': k + '/c', 'body': body, 'author': 'apimx'}]}))" "$K-batch")")"
batch_field() { printf '%s' "$BB" | python3 -c "import json,sys; d=json.load(sys.stdin); print(eval(sys.argv[1]))" "$1" 2>/dev/null; }
is "batch saved two"            2   "$(batch_field "d['saved']")"
is "batch results in order"     4   "$(batch_field "len(d['results'])")"
is "batch: bad key refused"     400 "$(batch_field "d['results'][2]['status']")"
is "batch: in-batch duplicate"  409 "$(batch_field "d['results'][3]['status']")"
has "batch item landed"         'quokka lantern' "$(G "$B/know-read?key=$K-batch/a")"
is "batch: refused not written" 404 "$(sc "$B/know-read?key=$K-batch/c")"
is "batch: over 50 refused"     400 "$(sc -X POST "$B/know-save-batch" -H 'content-type: application/json' --data-binary "$(python3 -c "import json; print(json.dumps({'items': [{'key': '/x%d' % i, 'body': 'x'} for i in range(51)]}))")")"
is "batch: bad shape refused"   400 "$(sc -X POST "$B/know-save-batch" -H 'content-type: application/json' --data-binary '{"items":[{"body":"no key"}]}')"
for x in a b; do sc -o /dev/null -X POST "$B/know-delete?key=$K-batch/$x" >/dev/null; done

echo "==> redirects"
loc="$(curl -s -o /dev/null -w '%{redirect_url}' -H "$CK" "$B/edit?name=$P/note")"
has "/edit redirects to /app with name" "app?name=$P/note" "$loc"

echo "==> auth boundary (no cookie)"
is "page-tree gated"    403 "$(code "$B/page-tree")"
is "know-list gated"    403 "$(code "$B/know-list")"
is "page-save gated"    403 "$(code -X POST "$B/page-save?name=$P/evil&type=md" --data-binary 'x')"
is "manifest public (PWA)" 200 "$(code "$B/manifest.webmanifest")"
is "icon-192 public (PWA)"      200 "$(code "$B/icon-192.png")"

echo "==> version history + backlinks (new routes)"
is "page-history"          200 "$(sc "$B/page-history?name=$P/note")"
has "history has revisions" '"revisions"' "$(G "$B/page-history?name=$P/note")"
R1=$(G "$B/page-history?name=$P/note" | python3 -c 'import json,sys; print(json.load(sys.stdin)["revisions"][-1]["rev"])')
has "page-source-at reads a revision" '"body"' "$(G "$B/page-source-at?name=$P/note&rev=$R1")"
is "page-source-at bad rev"    400 "$(sc "$B/page-source-at?name=$P/note&rev=notanumber")"
is "page-source-at absent rev"   404 "$(sc "$B/page-source-at?name=$P/note&rev=999999")"
is "page-source-at 4-digit rev parses" 404 "$(sc "$B/page-source-at?name=$P/note&rev=1000")"
is "page-backlinks"        200 "$(sc "$B/page-backlinks?name=$P/note")"
has "backlinks shape"      '"links"' "$(G "$B/page-backlinks?name=$P/note")"
has "backlinks memories"   '"memories"' "$(G "$B/page-backlinks?name=$P/note")"
is "know-backlinks"        200 "$(sc "$B/know-backlinks?key=$K")"
has "know-backlinks shape" '"memories"' "$(G "$B/know-backlinks?key=$K")"

echo "==> page-source render=1 (editor single-request open)"
has "render=1 carries html" '"html"' "$(G "$B/page-source?name=$P/note&render=1")"
r=$(G "$B/page-source?name=$P/note")
if printf '%s' "$r" | grep -qF '"html"'; then bad "plain page-source omits html"; else ok "plain page-source omits html"; fi

echo "==> page-move (server-side rename, one request)"
is "seed a page to move"   200 "$(sc -X POST "$B/page-save?name=$P/mv-src&type=md&new=1" --data-binary "see [[$P/mv-src]]")"
is "single page move"      200 "$(sc -X POST "$B/page-move?from=$P/mv-src&to=$P/mv-dst")"
sleep 2
is "  old name gone"       404 "$(sc "$B/page-source?name=$P/mv-src")"
has "  body moved + self-wikilink rewritten" "[[$P/mv-dst]]" "$(G "$B/page-source?name=$P/mv-dst")"
is "folder move"           200 "$(sc -X POST "$B/folder-new?name=$P/mvdir")"
is "  page inside"         200 "$(sc -X POST "$B/page-save?name=$P/mvdir/x&type=md&new=1" --data-binary 'inside')"
is "  move the folder"     200 "$(sc -X POST "$B/page-move?from=$P/mvdir&to=$P/mvdir2")"
sleep 2
has "  page landed"        'inside' "$(G "$B/page-source?name=$P/mvdir2/x")"
is "  old folder gone"     "<missing>" "$(field page-tree "$P/mvdir/x" kind)"
is "move under itself 400" 400 "$(sc -X POST "$B/page-move?from=$P/mvdir2&to=$P/mvdir2/sub")"
is "move missing 404"      404 "$(sc -X POST "$B/page-move?from=$P/ghost-move&to=$P/anywhere")"
# a move follows path literals in code and wikilinks. A content page's
# body is the writer's own text: the old path spelled in it is prose
is "seed prose that spells its folder's path" 200 "$(sc -X POST "$B/page-save?name=$P/mvp/readme&type=md&new=1" --data-binary "Call GET /$P/mvp/users (see /$P/mvp) and [[$P/mvp/readme]]")"
is "  a folder index beside it" 200 "$(sc -X POST "$B/page-save?name=$P/mvp/index&type=index&new=1")"
is "  a hoon page with a path literal" 200 "$(sc -X POST "$B/page-save?name=$P/mvp/code&new=1" --data-binary "|=(* [/$P/mvp/readme \"/$P/mvp\"])")"
is "  move the folder"     200 "$(sc -X POST "$B/page-move?from=$P/mvp&to=$P/mvq")"
sleep 2
r=$(G "$B/page-source?name=$P/mvq/readme")
has "  prose spelling the old path is left as written" "Call GET /$P/mvp/users (see /$P/mvp) and" "$r"
has "  its wikilink follows the move" "[[$P/mvq/readme]]" "$r"
has "  the folder index lists the new folder" "folder-index deps /$P/mvq)" "$(G "$B/page-source?name=$P/mvq/index")"
has "  the hoon page's path literals follow" "[/$P/mvq/readme \\\"/$P/mvq\\\"]" "$(G "$B/page-source?name=$P/mvq/code")"
is "  rename the page alone" 200 "$(sc -X POST "$B/page-move?from=$P/mvq/readme&to=$P/mvq/guide")"
sleep 2
r=$(G "$B/page-source?name=$P/mvq/guide")
has "  a renamed page keeps its prose" "Call GET /$P/mvp/users (see /$P/mvp) and" "$r"
has "  and its link to itself follows" "[[$P/mvq/guide]]" "$r"

echo "==> a move asked twice keeps an edit made at the destination"
# the same move asked again while the first still runs is run again, to
# finish it. The second run must not copy over a page the first already
# copied: an edit made there since would go under the old text.
M="$P-mv2"
T=$(mktemp -d)
python3 -c "
import json
print(json.dumps([{'name':'$M/src/p%02d'%i,'type':'md','body':'original %d'%i} for i in range(16)]))" > "$T/seed"
is "seed a folder of pages" 200 "$(sc -X POST "$B/page-save-batch" -H 'content-type: application/json' --data-binary @"$T/seed")"
sc -X POST "$B/page-move?from=$M/src&to=$M/dst" > "$T/m1" &
# once the first run has copied its last page, and before it deletes
# the source, the same move again, and an edit of that page
for i in $(seq 1 120); do
  [ "$(sc "$B/page-source?name=$M/dst/p15")" = 200 ] && break
  sleep 0.5
done
sc -X POST "$B/page-move?from=$M/src&to=$M/dst" > "$T/m2" &
e=$(sc -X POST "$B/page-save?name=$M/dst/p15&type=md" --data-binary 'edited at the destination')
wait
is "the first run answers"  200 "$(cat "$T/m1")"
is "the second run answers" 200 "$(cat "$T/m2")"
is "the edit is taken"      200 "$e"
sleep 2
has "the edit is still the page's text" 'edited at the destination' "$(G "$B/page-source?name=$M/dst/p15")"
has "a page nobody edited moved whole"  'original 3' "$(G "$B/page-source?name=$M/dst/p03")"
is "the source is gone"     404 "$(sc "$B/page-source?name=$M/src/p15")"
rm -rf "$T"
sc -X POST "$B/page-del?name=$M" >/dev/null

echo "==> create-only (?new=1) is decided where the write lands"
# two creates of one name at once: one makes the page, the other is told
# it exists, and the page holds one revision
T=$(mktemp -d)
both=0; lost=0; extra=0
for i in 1 2 3 4 5 6; do
  for k in a b; do
    sc -X POST "$B/page-save?name=$P/race/n$i&type=md&new=1" --data-binary "body $k $i" > "$T/$k" &
  done
  wait
  cs="$(sort "$T/a" "$T/b" | tr '\n' ' ')"
  [ "$cs" = "200 409 " ] || both=$((both+1))
  w=a; [ "$(cat "$T/b")" = 200 ] && w=b
  G "$B/page-source?name=$P/race/n$i" | grep -qF "body $w $i" || lost=$((lost+1))
  n=$(G "$B/page-history?name=$P/race/n$i" | python3 -c 'import json,sys;print(len(json.load(sys.stdin)["revisions"]))')
  [ "$n" = 1 ] || extra=$((extra+1))
done
rm -rf "$T"
is "one of two racing creates is refused, every round" 0 "$both"
is "  the page holds the body of the create that was answered 200" 0 "$lost"
is "  and one revision, not the loser's under it" 0 "$extra"
is "a create at a taken name is still refused" 409 "$(sc -X POST "$B/page-save?name=$P/race/n1&type=md&new=1" --data-binary 'late')"
is "a plain save over it still lands" 200 "$(sc -X POST "$B/page-save?name=$P/race/n1&type=md" --data-binary 'plain')"
has "  with its body" 'plain' "$(G "$B/page-source?name=$P/race/n1")"
has "a lone create answers its rev" '"rev":0' "$(G -X POST "$B/page-save?name=$P/race/solo&type=md&new=1" --data-binary 'solo')"

echo "==> page-del of a page leaves the pages under it"
D="$P-del"
revs() { G "$B/page-history?name=$1" | python3 -c 'import json,sys;print(len(json.load(sys.stdin)["revisions"]))'; }
for n in top top/kid top/sub/deep bare bare/kid; do
  sc -X POST "$B/page-save?name=$D/$n&type=md&new=1" --data-binary "first $n" >/dev/null
done
sc -X POST "$B/page-save?name=$D/top/kid&type=md" --data-binary "second top/kid" >/dev/null
sc -X POST "$B/page-save?name=$D/top&type=md" --data-binary "second top" >/dev/null
for n in top top/kid bare/kid; do sc -X POST "$B/page-share?name=$D/$n&mode=clearweb" >/dev/null; done
sleep 3
is "seeded: the parent is published"   200 "$(code "$B/c/$D/top")"
is "seeded: the page under it too"     200 "$(code "$B/c/$D/top/kid")"
is "delete a page that has pages under it" 200 "$(sc -X POST "$B/page-del?name=$D/top")"
sleep 2
is "  the page is gone"                404 "$(sc "$B/page-source?name=$D/top")"
is "  and no longer published"         404 "$(code "$B/c/$D/top")"
has "  the page under it is still there" 'second top/kid' "$(G "$B/page-source?name=$D/top/kid")"
is "  with its history"                2 "$(revs "$D/top/kid")"
is "  still published"                 200 "$(code "$B/c/$D/top/kid")"
has "  and the page two levels down"   'first top/sub/deep' "$(G "$B/page-source?name=$D/top/sub/deep")"
is "  the name is a folder now"        False "$(field page-tree "$D/top" page)"
is "an unpublished parent goes alone too" 200 "$(sc -X POST "$B/page-del?name=$D/bare")"
sleep 2
is "  it is gone"                      404 "$(sc "$B/page-source?name=$D/bare")"
is "  the published page under it stays published" 200 "$(code "$B/c/$D/bare/kid")"
is "a new page at the freed name"      200 "$(sc -X POST "$B/page-save?name=$D/top&type=md&new=1" --data-binary 'top again')"
has "  holds the new body"             'top again' "$(G "$B/page-source?name=$D/top")"
is "  starts with no history of the old one" 1 "$(revs "$D/top")"
is "  is private, as a new page is"    private "$(field page-tree "$D/top" share)"
is "tree=1 takes the page and all under it" 200 "$(sc -X POST "$B/page-del?name=$D/top&tree=1")"
sleep 2
is "  the page under it is gone"       404 "$(sc "$B/page-source?name=$D/top/kid")"
is "  and unpublished"                 404 "$(code "$B/c/$D/top/kid")"
is "  the name is gone from the tree"  "<missing>" "$(field page-tree "$D/top" page)"
is "a folder's delete takes all under it" 200 "$(sc -X POST "$B/page-del?name=$D")"
sleep 2
is "  nothing of it is left"           "<missing>" "$(field page-tree "$D/bare/kid" kind)"
is "  and its page is unpublished"     404 "$(code "$B/c/$D/bare/kid")"
is "page-move gated"       403 "$(code -X POST "$B/page-move?from=$P/mvdir2&to=$P/free")"

echo "==> public forms: the unauthenticated write surface"
# the gate walk is the security boundary. Every refusal below must hold
is "forms flag on"         200 "$(sc -X POST "$B/page-forms?name=$P/note&on=1")"
sleep 2
is "  submit to a NON-clearweb page -> 404" 404 "$(code -X POST "$B/f/$P/note" --data-binary 'entry=x')"
is "clearweb on"           200 "$(sc -X POST "$B/page-share-tree?name=$P&mode=clearweb")"
sleep 2
is "  submit with clearweb+flag -> 303"     303 "$(code -X POST "$B/f/$P/note" --data-binary 'entry=probe')"
is "forms flag off"        200 "$(sc -X POST "$B/page-forms?name=$P/note&on=0")"
sleep 2
is "  submit with forms OFF -> 403"         403 "$(code -X POST "$B/f/$P/note" --data-binary 'entry=x')"
is "forms flag back on"    200 "$(sc -X POST "$B/page-forms?name=$P/note&on=1")"
sleep 2
python3 -c "print('entry=' + 'x'*9000)" > /tmp/apimx-big-$$.txt
is "  oversize body -> 413"                 413 "$(code -X POST "$B/f/$P/note" --data-binary @/tmp/apimx-big-$$.txt)"
rm -f /tmp/apimx-big-$$.txt
is "  submit to a nonexistent page -> 404"  404 "$(code -X POST "$B/f/$P/ghost" --data-binary 'entry=x')"
tc=$(code -X POST "$B/f/$P/../../etc" --data-binary 'entry=x')
case "$tc" in 200|303) bad "  path traversal refused" "accepted with $tc" ;; *) ok "  path traversal refused ($tc)" ;; esac
echo "==> form limits: absolute cap + cooldown"
is "set cap=2 gap=0"       200 "$(sc -X POST "$B/page-forms?name=$P/note&on=1&cap=2&gap=0")"
# an earlier assertion in this file already submitted once. Start from zero
is "zero the counter first" 200 "$(sc -X POST "$B/page-forms-reset?name=$P/note")"
sleep 2
has "status reports the cap" '"cap":2' "$(G "$B/page-forms?name=$P/note")"
is "  submission 1 -> 303"  303 "$(code -X POST "$B/f/$P/note" --data-binary 'entry=1')"
sleep 2
is "  submission 2 -> 303"  303 "$(code -X POST "$B/f/$P/note" --data-binary 'entry=2')"
sleep 2
is "  over the cap -> 429"  429 "$(code -X POST "$B/f/$P/note" --data-binary 'entry=3')"
is "reset the counter"      200 "$(sc -X POST "$B/page-forms-reset?name=$P/note")"
sleep 2
has "  counter is zero"    '"count":0' "$(G "$B/page-forms?name=$P/note")"
is "set gap=30 cap=0"      200 "$(sc -X POST "$B/page-forms?name=$P/note&on=1&cap=0&gap=30")"
sleep 2
is "  first submission -> 303" 303 "$(code -X POST "$B/f/$P/note" --data-binary 'entry=x')"
is "  inside cooldown -> 429"  429 "$(code -X POST "$B/f/$P/note" --data-binary 'entry=y')"
is "page-forms-reset gated"    403 "$(code -X POST "$B/page-forms-reset?name=$P/note")"
is "clear limits"          200 "$(sc -X POST "$B/page-forms?name=$P/note&on=1&cap=0&gap=0")"

is "private again"         200 "$(sc -X POST "$B/page-share-tree?name=$P&mode=private")"

echo "==> auth boundary on the NEW owner routes"
is "page-history gated"     403 "$(code "$B/page-history?name=$P/note")"
is "page-source-at gated"   403 "$(code "$B/page-source-at?name=$P/note&rev=1")"
is "page-backlinks gated"   403 "$(code "$B/page-backlinks?name=$P/note")"
is "page-forms gated"       403 "$(code -X POST "$B/page-forms?name=$P/note&on=1")"

echo "==> deleting a page purges its comments"
# Comments live under /comments, not /page, so a page delete used to leave them
# in the moderation inbox attached to a path a NEW page could reuse.
cmt_count() { G "$B/comments-inbox" | python3 -c "
import json,sys
d=json.load(sys.stdin); i=d if isinstance(d,list) else d.get('items',[])
print(sum(1 for c in i if str(c.get('page','')).startswith('$1')))"; }
is "comment page created"   200 "$(sc -X POST "$B/page-save?name=$P-cmt&type=md&new=1" --data-binary '# c')"
is "comments enabled"       200 "$(sc -X POST "$B/page-comments?name=$P-cmt&on=1")"
sleep 2
# the body is a urlencoded form, so the space has to be encoded: a raw space
# makes the parse yield nothing and the route answers 400 'missing body'
is "comment accepted"       303 "$(sc -X POST "$B/comment?page=$P-cmt" --data 'body=purge+regression')"
sleep 3
is "comment is in the inbox"  1 "$(cmt_count "$P-cmt")"
is "page deleted"           200 "$(sc -X POST "$B/page-del?name=$P-cmt")"
sleep 4
is "and its comments went with it" 0 "$(cmt_count "$P-cmt")"
# the guard matters: cull-soft on an absent dir veto-crashes the writer, and
# most pages never had a comment
is "deleting a page with no comments still works" 200 "$(sc -X POST "$B/page-save?name=$P-nocmt&type=md&new=1" --data-binary '# n')"
sleep 2
is "  delete"               200 "$(sc -X POST "$B/page-del?name=$P-nocmt")"
sleep 2
is "  writer survived"      200 "$(sc "$B/page-tree")"

echo "==> page names: dot segments are refused (fuzz-api finding)"
# '.' and '..' are ordinary @ta knots, so the sanity check alone admits them and
# page-tree then hands clients a path that walks out of its own directory when
# joined onto a real filesystem path.
is "'..' segment refused"       400 "$(sc -X POST "$B/page-save?name=..%2Fetc&type=md&new=1" --data-binary '# x')"
is "'.' segment refused"        400 "$(sc -X POST "$B/page-save?name=.%2F$P-dot&type=md&new=1" --data-binary '# x')"
is "deep traversal refused"     400 "$(sc -X POST "$B/page-save?name=..%2F..%2F..%2Fetc%2Fpasswd&type=md&new=1" --data-binary '# x')"
is "bare '..' refused"          400 "$(sc -X POST "$B/page-save?name=..&type=md&new=1" --data-binary '# x')"
is "folder-new refuses too"     400 "$(sc -X POST "$B/folder-new?name=..%2Fetc")"
NOESC="$(G "$B/page-tree")"
if printf '%s' "$NOESC" | grep -qF '"../'; then bad "no traversal path in the tree" "found one"; else ok "no traversal path in the tree"; fi
# deletion stays permissive on purpose, so a page that predates the rule is
# still removable rather than stranded forever
is "page-del still accepts a dot name" 200 "$(sc -X POST "$B/page-del?name=..%2Fnonexistent")"

echo "==> bookmarks (folders + list + marks page)"
BM="urb://~zod/$P-mark"
is "bookmark with folder"   200 "$(sc -X POST "$B/bookmark?url=$BM&title=$P-title&folder=intel")"
sleep 2
has "list carries the url"    "$BM"       "$(G "$B/bookmarks")"
has "list carries the folder" '"intel"'   "$(G "$B/bookmarks")"
is "bookmark-move"          200 "$(sc -X POST "$B/bookmark-move?url=$BM&folder=osint")"
sleep 2
has "move refiles it"         '"osint"'   "$(G "$B/bookmarks")"
has "marks page groups by folder" '<h3 class="qh">osint</h3>' "$(G "$B/marks")"
has "marks page is searchable"    'id="bmq"'                  "$(G "$B/marks")"
has "marks page row carries search text" "$P-title"           "$(G "$B/marks")"
is "bookmarks gated"        403 "$(code "$B/bookmarks")"
is "marks page gated"       403 "$(code "$B/marks")"
# real urb:// pages (e.g. the explorer) offer the bookmark star.
# Non-page views (settings, not-published errors, and the built-in default
# home view when no /index is published) must not.
has "reader offers the bookmark star on a real page" 'class="bm"' "$(G -L "$B/x")"
HOME_HTML="$(G "$B")"
if printf '%s' "$HOME_HTML" | grep -qF 'class="apps"'; then
  hasnt "default home view omits the bookmark star" 'class="bm"' "$HOME_HTML"
  hasnt "default home view does not prefill urb:// in the bar" 'value="urb://' "$HOME_HTML"
  has "default home view leaves the omnibar empty" 'name="url" value=""' "$HOME_HTML"
fi
hasnt "empty ?url= stays off not-published error" 'not published here' "$(G "$B?url=")"
MISS_HTML="$(G "$B?url=urb%3A%2F%2F$(G "$URL/~/host")%2F$P-no-such-page")"
has "missing page says not published here" 'not published here' "$MISS_HTML"
hasnt "no star on not-published error" 'class="bm"' "$MISS_HTML"
# the marks link must live in the BAR (not only the generated home), because
# an authored /index replaces the home view entirely
has "bar links to the bookmark list" 'href="/apps/lattice/marks"' "$(G "$B/settings")"
UBAR="$(G "$B/settings")"
if printf '%s' "$UBAR" | grep -qF 'class="bm"'; then bad "no star on settings" "starred"; else ok "no star on settings"; fi
is "unbookmark"             200 "$(sc -X POST "$B/unbookmark?url=$BM")"
sleep 2
UB="$(G "$B/bookmarks")"
if printf '%s' "$UB" | grep -qF -- "$BM"; then bad "unbookmark removes it" "still listed"; else ok "unbookmark removes it"; fi

echo "==> write lifecycle: moves, CAS, names"
# Each of these is a bug that shipped and was caught later by a review pass
# (#173-#178): silent move clobbering, the missing no-CAS spelling, invalid
# names answered 400 after the client queued them.
G -X POST "$B/page-save?name=$P/lc-src&type=md" --data-binary '# src' >/dev/null
G -X POST "$B/page-save?name=$P/lc-dst&type=md" --data-binary '# dst' >/dev/null
is "move onto an existing page is refused" 409 "$(sc -X POST "$B/page-move?from=$P/lc-src&to=$P/lc-dst")"
is "move to a fresh name lands"            200 "$(sc -X POST "$B/page-move?from=$P/lc-src&to=$P/lc-moved")"
has "batch base 0 is a no-CAS claim (applies clean)" '"conflicted":false' \
  "$(G -X POST "$B/page-save-batch?report=1" --data-binary "[{\"name\":\"$P/lc-dst\",\"type\":\"md\",\"body\":\"# dst base0\",\"base\":0}]")"
has "a genuinely stale base still conflicts (CAS intact)" '"conflicted":true' \
  "$(G -X POST "$B/page-save-batch?report=1" --data-binary "[{\"name\":\"$P/lc-dst\",\"type\":\"md\",\"body\":\"# dst stale\",\"base\":999}]")"
is "an invalid name is refused with 400"   400 "$(sc -X POST "$B/page-save?name=$P/Bad%20Name&type=md" --data-binary '# nope')"
is "a create onto a taken name is refused with 409" 409 "$(sc -X POST "$B/page-save?name=$P/lc-dst&type=md&new=1" --data-binary '# claim')"

echo "==> publish lifecycle: a shared page serves, moves and unpublishes"
# deleted pages left published, moved shared pages left unpublished, and the
# 'urbit' scope label privatizing restores. Read back through the reader at
# this ship's own urb:// key.
SHIP="$(G "$URL/~/host")"
view() { G "$B?url=urb%3A%2F%2F$SHIP%2F$1&u=lc$RANDOM"; }
G -X POST "$B/page-save?name=$P/lc-pub&type=md" --data-binary '# lifecycle pub body' >/dev/null
is "the archive label 'urbit' is accepted as shared" 200 "$(sc -X POST "$B/page-share?name=$P/lc-pub&mode=urbit")"
sleep 3
has "a shared page serves at its urb:// key" 'lifecycle pub body' "$(view "$P%2Flc-pub")"
G -X POST "$B/page-move?from=$P/lc-pub&to=$P/lc-pub2" >/dev/null
sleep 3
has "a MOVED shared page serves at its NEW key" 'lifecycle pub body' "$(view "$P%2Flc-pub2")"
G -X POST "$B/page-del?name=$P/lc-pub2" >/dev/null
sleep 3
hasnt "a DELETED shared page stops serving" 'lifecycle pub body' "$(view "$P%2Flc-pub2")"

echo "==> mesa: the remote-scry namespace backfill"
# backfill answers and reports a count. Harmless to re-run (the route's own
# comment): each re-grow lands a fresh case on the same rev spur.
r="$(G -X POST "$B/pub-regrow")"
has "pub-regrow answers ok" '"ok":true' "$r"
has "pub-regrow reports a grown count" '"grown":' "$r"
# The rest of mesa needs a second ship, so it is a manual procedure, not a
# check. Do not fake it with a single-ship curl.
#
# A publish must land a namespace binding readable by keen. The spar path
# the reader builds is +keen-path. Note the EMPTY SEGMENT after the agent
# name. It is load-bearing. Without it gall routes into the agent's
# +on-peek instead of the scry farm, and the keen parks forever. The path:
#     /g/x/1/grubbery//1/pub/page/<name>/<rev>
# From a peer's dojo (a keen is answered by the OTHER ship's kernel):
#     -keen [~tyr /g/x/1/grubbery//1/pub/page/<name>/<rev>]
#   expect a [%gmi body] page. After page-del, a keen at the NEXT cass
#   (rev+1) answers the [%del ''] tombstone the delete grew.
#
# READ side (phase C), peer reads:
#   1. on ~peer (running the same lattice): page-save a page, page-share it.
#   2. on this ship: POST /follow?ship=~peer. GET /follows must list the
#      peer, and the entry must survive a restart. The follow set is one
#      covering grub, not fiber state.
#   3. read the page here (GET /apps/lattice?url=urb://~peer/<name>). Expect
#      the body.
#   4. edit the page on ~peer, re-read here. The new body must come back.
#      The reader holds no cache, so there is nothing to invalidate.
#   5. stop ~peer entirely and read. +read-pub-index-remote answers ~ and
#      the read fails bounded, on +peek-remote-wait's own deadline. It must
#      never park the request fiber waiting on a ship that is gone.
#
# NOT converted, and not pending: /fetch, the web reader and the /x/
# explorer stay on peek-remote, since no rev is knowable in a per-request
# fiber (see the comment on +read-page-body). Every write path (comments,
# /remote-save, share notices) stays on the weir-gated poke by design.
#
# SUBSCRIPTION leg (mesa D2), wave -> keen. The reader rides ONE keep on the
# peer's page gmi grub. The keep's wave (the initial bond AND every edit)
# carries the grub's cass = the rev the publisher last grew, and the fiber
# keens the body at exactly that rev. No pointer, no seq, no peek fallback.
# With ~peer running this same overlay:
#   1. on ~peer: page-save + page-share a page P.
#   2. on this ship: POST /sub?url=urb://~peer/P. The BOND wave alone must
#      carry P's current cass and fetch the body at that rev, with NO edit
#      on ~peer. That is the initial-bond leg. /subs must list P.
#   3. edit P on ~peer. Expect here: the wave carries P's new cass, the
#      fiber keens /pub/page/P/<rev> (publisher log shows NO lattice peek),
#      and lrev advances to that rev.
#   4. reboot THIS ship, then edit P on ~peer while it is down, restart.
#      The re-armed keep's bond wave carries the newest cass and the missed
#      edit lands. Offline catch-up rides the same bond leg as step 2.
#   5. page-del P on ~peer. The delete grows a [%del ''] tombstone at the
#      post-cull cass. The wave names it and the keen here hits it, so the
#      delete is noticed as it happens. A re-save of P after that must
#      still be picked up (rev keeps rising past the tombstone).
#   6. the mixed-fleet limitation, BY DESIGN: subscribe to a peer that
#      does not mirror (old lattice / never regrown). Every wave keens an
#      unbound spur. Each wave costs one retry then a give-up (~20s in the
#      fiber, lrev NOT advanced) and nothing lands. The abandoned
#      request is %yawn-cancelled, so parked keens never pile up on the
#      publisher. The subscription starts working the moment the peer runs
#      /pub-regrow.

echo "==> display names: create"
# folder-new and page-save take ?dname=. page-tree and page-dump carry it,
# and a name that was valid as typed carries none.
R="dn$$"                     # its own namespace, deleted at the end of this
is "folder-new with a dname"      200 "$(sc -X POST "$B/folder-new?name=$R/my-folder&dname=My%20Folder")"
sleep 1
is "dump: folder dname"           "My Folder" "$(field page-dump "$R/my-folder" dname)"
is "tree: folder dname"           "My Folder" "$(field page-tree "$R/my-folder" dname)"
is "page-save with a dname"       200 "$(sc -X POST "$B/page-save?name=$R/my-folder/my-page&type=md&new=1&dname=My%20Page" --data-binary '# hi')"
is "plain page-save"              200 "$(sc -X POST "$B/page-save?name=$R/my-folder/plain&type=md&new=1" --data-binary '# plain')"
sleep 1
is "dump: page dname"             "My Page" "$(field page-dump "$R/my-folder/my-page" dname)"
is "a valid name stores no dname" "<none>" "$(field page-dump "$R/my-folder/plain" dname)"
is "page fields intact"           md "$(field page-dump "$R/my-folder/my-page" kind)"

echo "==> display names: page-move"
# '' clears, a new dname applies, a same-path move sets the name alone, and
# a folder move carries the names of everything under it
is "move (clear)"                 200 "$(sc -X POST "$B/page-move?from=$R/my-folder/my-page&to=$R/my-folder/renamed&dname=")"
sleep 1
is "'' cleared the dname"         "<none>" "$(field page-dump "$R/my-folder/renamed" dname)"
is "move (set)"                   200 "$(sc -X POST "$B/page-move?from=$R/my-folder/renamed&to=$R/my-folder/other-name&dname=Other%20Name")"
sleep 1
is "new dname applied"            "Other Name" "$(field page-dump "$R/my-folder/other-name" dname)"
is "same-path move"               200 "$(sc -X POST "$B/page-move?from=$R/my-folder/plain&to=$R/my-folder/plain&dname=Plain%20Page")"
is "same-path folder move"        200 "$(sc -X POST "$B/page-move?from=$R/my-folder&to=$R/my-folder&dname=Folder%20Renamed")"
is "same-path without dname still 400" 400 "$(sc -X POST "$B/page-move?from=$R/my-folder/plain&to=$R/my-folder/plain")"
sleep 1
is "page dname set in place"      "Plain Page" "$(field page-dump "$R/my-folder/plain" dname)"
is "folder dname set in place"    "Folder Renamed" "$(field page-dump "$R/my-folder" dname)"
is "sub folder with a dname"      200 "$(sc -X POST "$B/folder-new?name=$R/my-folder/sub&dname=Sub%20Folder")"
is "folder move"                  200 "$(sc -X POST "$B/page-move?from=$R/my-folder&to=$R/moved&dname=Moved%20Folder")"
sleep 2
is "moved folder has the new dname" "Moved Folder" "$(field page-dump "$R/moved" dname)"
is "subfolder dname carried"      "Sub Folder" "$(field page-dump "$R/moved/sub" dname)"
is "page dname carried"           "Other Name" "$(field page-dump "$R/moved/other-name" dname)"
is "second page dname carried"    "Plain Page" "$(field page-dump "$R/moved/plain" dname)"
is "source is gone"               "<missing>" "$(field page-dump "$R/my-folder/plain" dname)"

echo "==> display names: per segment, the folders a save creates get theirs too"
# "$R/Sub Folder/Deep Page" typed -> name $R/sub-folder/deep-page, dnames "/Sub Folder/Deep Page"
is "nested page-save"             200 "$(sc -X POST "$B/page-save?name=$R/sub-folder/deep-page&type=md&new=1&dname=Deep%20Page&dnames=%2FSub%20Folder%2FDeep%20Page" --data-binary '# deep')"
sleep 1
is "the folder the save made has its display name" "Sub Folder" "$(field page-dump "$R/sub-folder" dname)"
is "the page has its display name" "Deep Page" "$(field page-dump "$R/sub-folder/deep-page" dname)"
is "a segment that was fine as typed gets none" "<none>" "$(field page-dump "$R" dname)"
# a second page inside, typed with the plain slug, must not clear the folder's name
is "a second page inside"         200 "$(sc -X POST "$B/page-save?name=$R/sub-folder/more&type=md&new=1" --data-binary '# more')"
sleep 1
is "a plain save inside keeps the folder's name" "Sub Folder" "$(field page-dump "$R/sub-folder" dname)"
# a move into a new typed folder names that folder
is "move into a new folder"       200 "$(sc -X POST "$B/page-move?from=$R/sub-folder/more&to=$R/new-dir/more&dname=&dnames=%2FNew%20Dir%2F")"
sleep 1
is "the folder the move made has its display name" "New Dir" "$(field page-dump "$R/new-dir" dname)"
is "the moved page has none"      "<none>" "$(field page-dump "$R/new-dir/more" dname)"
# moving a single plain page into a nested destination whose parents do not exist yet
is "move into nested new folders" 200 "$(sc -X POST "$B/page-move?from=$R/new-dir/more&to=$R/deep/nested/leaf")"
sleep 1
is "nested moved page landed"     "True" "$(field page-dump "$R/deep/nested/leaf" page)"
# nested folder-new names every new segment
is "nested folder-new"            200 "$(sc -X POST "$B/folder-new?name=$R/alpha-one/beta-two&dnames=%2FAlpha%20One%2FBeta%20Two&dname=Beta%20Two")"
sleep 1
is "outer folder named"           "Alpha One" "$(field page-dump "$R/alpha-one" dname)"
is "inner folder named"           "Beta Two" "$(field page-dump "$R/alpha-one/beta-two" dname)"
is "display-name pages deleted"   200 "$(sc -X POST "$B/page-del?name=$R")"

echo "==> scoped agent key (pages)"
# mint: read = $P (the test namespace), write = $P/out
# seed the note and out folder before the recursive-delete block clears them
is "seed note for scoped read" 200 "$(sc -X POST "$B/page-save?name=$P/note&type=md" --data-binary '# scope test')"
is "seed out/s1 for scoped write" 200 "$(sc -X POST "$B/folder-new?name=$P/out")"
KEYJSON="$(G -X POST "$B/key-mint" -H 'content-type: application/json' --data-binary "$(python3 -c "import json,sys;print(json.dumps({'name':'apimx-scoped','by':'apimx','scope':{'memory':'none','pages':{'some':{'read':['/'+sys.argv[1]],'write':['/'+sys.argv[1]+'/out']}},'web':{'off':None},'sensitive':False}}))" "$P")")"
TOK="$(printf '%s' "$KEYJSON" | python3 -c 'import json,sys;print(json.load(sys.stdin)["token"])')"
# keyed curl helpers: no cookie, only the Bearer token
BG() { curl -s -H "Authorization: Bearer $TOK" "$@"; }
BC() { curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $TOK" "$@"; }
is  "scoped read granted"      200 "$(BC "$B/page-source?name=$P/note")"
is  "scoped read ungranted"    403 "$(BC "$B/page-source?name=other/page")"
is  "scoped write granted"     200 "$(BC -X POST "$B/page-save?name=$P/out/s1&type=md" --data-binary 'scoped write')"
is  "scoped write ungranted"   403 "$(BC -X POST "$B/page-save?name=$P/note&type=md" --data-binary 'nope')"
# ?dnames= names every folder on the saved path. A key names only the
# folders its write scope covers: $P is above it, $P/out and below are in it
is  "scoped save with dnames"  200 "$(BC -X POST "$B/page-save?name=$P/out/dn/leaf&type=md&dnames=PWNED%2FOut%20Dir%2FDn%20Dir%2FLeaf%20Page" --data-binary 'x')"
sleep 1
is  "  a folder above the scope is not named" "<none>" "$(field page-dump "$P" dname)"
is  "  the scope's own folder is named" "Out Dir" "$(field page-dump "$P/out" dname)"
is  "  a folder under it is named"  "Dn Dir" "$(field page-dump "$P/out/dn" dname)"
is  "  the leaf is named"           "Leaf Page" "$(field page-dump "$P/out/dn/leaf" dname)"
BIGNAME="$(printf 'n%.0s' $(seq 1 300))"
is  "scoped save with an oversize dname" 200 "$(BC -X POST "$B/page-save?name=$P/out/dn/leaf&type=md&dname=$BIGNAME&dnames=%2F$BIGNAME" --data-binary 'x')"
sleep 1
is  "  the leaf keeps its name"     "Leaf Page" "$(field page-dump "$P/out/dn/leaf" dname)"
is  "  and so does the folder"      "Out Dir" "$(field page-dump "$P/out" dname)"
is  "the owner still names any folder" 200 "$(sc -X POST "$B/page-save?name=$P/out/dn/leaf&type=md&dnames=Top%20Dir" --data-binary 'x')"
sleep 1
is  "  the top folder is named"     "Top Dir" "$(field page-dump "$P" dname)"
has "tree hides ungranted"     "$P/out" "$(BG "$B/page-tree")"
is  "tree omits other ns"      "" "$(BG "$B/page-tree" | python3 -c 'import json,sys;print("".join(n["path"] for n in json.load(sys.stdin).get("nodes",[]) if not n["path"].startswith(sys.argv[1])))' "$P")"
is  "scoped write unknown type refused" 403 "$(BC -X POST "$B/page-save?name=$P/out/bad&type=nope" --data-binary 'x')"
is  "scoped write hoon granted" 200 "$(BC -X POST "$B/page-save?name=$P/out/x&type=hoon" --data-binary '|=(x=@ x)')"
is  "scoped write html granted" 200 "$(BC -X POST "$B/page-save?name=$P/out/h&type=html" --data-binary '<h1>hi</h1>')"
is  "  it is an html page" html "$(field page-tree "$P/out/h" kind)"
is  "scoped write js granted" 200 "$(BC -X POST "$B/page-save?name=$P/out/j&type=js" --data-binary 'console.log(1);')"
is  "scoped batch html and js granted" 200 "$(BC -X POST "$B/page-save-batch" -H 'content-type: application/json' --data-binary "[{\"name\":\"$P/out/bh\",\"type\":\"html\",\"body\":\"<p>ok</p>\"},{\"name\":\"$P/out/bj\",\"type\":\"js\",\"body\":\"1+1\"}]")"
# a key may write fodt and fods pages, and may not change an existing one's kind
WF="$(dirname "${BASH_SOURCE[0]}")/../tests/writer/corpus/01-paragraphs.fodt"
is  "scoped write fodt granted" 200 "$(BC -X POST "$B/page-save?name=$P/out/w&type=fodt" --data-binary @"$WF")"
is  "  it is a fodt page" fodt "$(field page-tree "$P/out/w" kind)"
is  "scoped batch fodt granted" 200 "$(BC -X POST "$B/page-save-batch" -H 'content-type: application/json' --data-binary "$(python3 -c 'import json,sys;print(json.dumps([{"name":sys.argv[1],"type":"fodt","body":open(sys.argv[2]).read()}]))' "$P/out/wb" "$WF")")"
is  "owner seeds a fodt page in scope" 200 "$(sc -X POST "$B/page-save?name=$P/out/doc&type=fodt&new=1" --data-binary @"$WF")"
is  "scoped fodt save onto fodt granted" 200 "$(BC -X POST "$B/page-save?name=$P/out/doc&type=fodt" --data-binary @"$WF")"
is  "scoped md save onto fodt refused" 403 "$(BC -X POST "$B/page-save?name=$P/out/doc&type=md" --data-binary '# over')"
is  "scoped text save onto fodt refused" 403 "$(BC -X POST "$B/page-save?name=$P/out/doc&type=text" --data-binary 'over')"
is  "scoped batch md onto fodt refused" 403 "$(BC -X POST "$B/page-save-batch" -H 'content-type: application/json' --data-binary "[{\"name\":\"$P/out/s1\",\"type\":\"md\",\"body\":\"ok\"},{\"name\":\"$P/out/doc\",\"type\":\"md\",\"body\":\"x\"}]")"
is  "  the fodt page keeps its kind" fodt "$(field page-tree "$P/out/doc" kind)"
is  "  and its body" True "$(G "$B/page-source?name=$P/out/doc" | python3 -c 'import json,sys;print(json.load(sys.stdin).get("body","").encode()==open(sys.argv[1],"rb").read())' "$WF")"
# a spreadsheet works the same way
WS="$(dirname "${BASH_SOURCE[0]}")/../tests/sheet/ship/01-budget.fods"
is  "scoped write fods granted" 200 "$(BC -X POST "$B/page-save?name=$P/out/sh&type=fods" --data-binary @"$WS")"
is  "  it is a fods page" fods "$(field page-tree "$P/out/sh" kind)"
is  "scoped batch fods granted" 200 "$(BC -X POST "$B/page-save-batch" -H 'content-type: application/json' --data-binary "$(python3 -c 'import json,sys;print(json.dumps([{"name":sys.argv[1],"type":"fods","body":open(sys.argv[2]).read()}]))' "$P/out/shb" "$WS")")"
is  "owner seeds a fods page in scope" 200 "$(sc -X POST "$B/page-save?name=$P/out/sheet&type=fods&new=1" --data-binary @"$WS")"
is  "scoped fods save onto fods granted" 200 "$(BC -X POST "$B/page-save?name=$P/out/sheet&type=fods" --data-binary @"$WS")"
is  "scoped md save onto fods refused" 403 "$(BC -X POST "$B/page-save?name=$P/out/sheet&type=md" --data-binary '# over')"
has "  and the refusal names a spreadsheet" 'spreadsheet' "$(BG -X POST "$B/page-save?name=$P/out/sheet&type=md" --data-binary '# over')"
is  "scoped batch md onto fods refused" 403 "$(BC -X POST "$B/page-save-batch" -H 'content-type: application/json' --data-binary "[{\"name\":\"$P/out/s1\",\"type\":\"md\",\"body\":\"ok\"},{\"name\":\"$P/out/sheet\",\"type\":\"md\",\"body\":\"x\"}]")"
is  "  the fods page keeps its kind" fods "$(field page-tree "$P/out/sheet" kind)"
is  "scoped md save beside it still lands" 200 "$(BC -X POST "$B/page-save?name=$P/out/s1&type=md" --data-binary 'still fine')"
# an OpenSCAD model renders escaped, so a key may write one
is  "scoped write scad granted" 200 "$(BC -X POST "$B/page-save?name=$P/out/part&type=scad" --data-binary 'cube([10, 20, 30]);')"
is  "  it is a scad page" scad "$(field page-tree "$P/out/part" kind)"
is  "scoped batch scad granted" 200 "$(BC -X POST "$B/page-save-batch" -H 'content-type: application/json' --data-binary "[{\"name\":\"$P/out/part2\",\"type\":\"scad\",\"body\":\"sphere(5);\"}]")"

echo "==> sensitive pages"
is "mark sensitive (owner)"          200 "$(sc -X POST "$B/page-sensitive?name=$P/note&on=1")"
# a page under a marked one: its own mark is off, and `any` still says so
is "page under a marked one"         200 "$(sc -X POST "$B/page-save?name=$P/note/under&type=md" --data-binary 'x')"
sleep 2
# uncleared scoped key: sensitive page is hidden/refused
is "  its own mark is off, the one above counts" '{"on":false,"any":true}' "$(G "$B/page-sensitive?name=$P/note/under")"
is "sensitive read blocked (uncleared)"  403 "$(BC "$B/page-source?name=$P/note")"
is "sensitive write blocked (uncleared)" 403 "$(BC -X POST "$B/page-save?name=$P/note&type=md" --data-binary 'nope')"
is "tree hides sensitive (uncleared)"    "" "$(BG "$B/page-tree" | python3 -c 'import json,sys;print("".join(str(1) for n in json.load(sys.stdin).get("nodes",[]) if n["path"]==sys.argv[1]))' "$P/note")"

# cross-surface taint, aligned with the memory surface: reading the sensitive
# page taints the CLEARED key, after which it may write only to a sensitive
# destination. A NEW page is created and force-marked sensitive; an EXISTING
# non-sensitive page is refused. $P/note is still marked sensitive here.
CKEYJSON="$(G -X POST "$B/key-mint" -H 'content-type: application/json' --data-binary "$(python3 -c "import json,sys;print(json.dumps({'name':'apimx-cleared','by':'apimx-cleared','scope':{'memory':'none','pages':{'some':{'read':['/'+sys.argv[1]],'write':['/'+sys.argv[1]+'/out']}},'web':{'off':None},'sensitive':True}}))" "$P")")"
CTOK="$(printf '%s' "$CKEYJSON" | python3 -c 'import json,sys;print(json.load(sys.stdin)["token"])')"
CC() { curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $CTOK" "$@"; }
# an existing, non-sensitive page written BEFORE the key is tainted
is "cleared plain write before taint"   200 "$(CC -X POST "$B/page-save?name=$P/out/pre&type=md" --data-binary 'ok')"
is "cleared reads sensitive page"        200 "$(CC "$B/page-source?name=$P/note")"
sleep 2
# tainted: flipping the existing non-sensitive page is refused
is "tainted flip existing nonsensitive refused" 403 "$(CC -X POST "$B/page-save?name=$P/out/pre&type=md" --data-binary 'nope')"
# tainted: a NEW page is allowed and force-marked sensitive
is "tainted write to new page allowed"   200 "$(CC -X POST "$B/page-save?name=$P/out/post&type=md" --data-binary 'secret')"
sleep 1
is "tainted new page force-marked sensitive" '{"on":true,"any":true}' "$(G "$B/page-sensitive?name=$P/out/post")"
# a tainted key names no folder that is not sensitive: the name of a
# plain folder is listed to every key, so it would carry what the key read
is "tainted save with dnames"            200 "$(CC -X POST "$B/page-save?name=$P/out/post&type=md&dnames=%2FLEAKED%2FSecret%20Page" --data-binary 'more')"
sleep 1
is "  the plain folder keeps its name"   "Out Dir" "$(field page-dump "$P/out" dname)"
is "  the sensitive leaf is named"       "Secret Page" "$(field page-dump "$P/out/post" dname)"
# the now-sensitive page may be rewritten by the tainted key
is "tainted rewrite of sensitive page allowed" 200 "$(CC -X POST "$B/page-save?name=$P/out/post&type=md" --data-binary 'more')"
CKID="$(printf '%s' "$CKEYJSON" | python3 -c 'import json,sys;print(json.load(sys.stdin)["key"]["id"])')"
sc -o /dev/null -X POST "$B/key-revoke?id=$CKID" >/dev/null

# clear the mark and confirm access restored
is "unmark sensitive (owner)"        200 "$(sc -X POST "$B/page-sensitive?name=$P/note&on=0")"
sleep 2
is "nothing above marks it now" '{"on":false,"any":false}' "$(G "$B/page-sensitive?name=$P/note/under")"
is "uncleared key reads after unmark" 200 "$(BC "$B/page-source?name=$P/note")"

# revoke the test key
KID="$(printf '%s' "$KEYJSON" | python3 -c 'import json,sys;print(json.load(sys.stdin)["key"]["id"])')"
sc -o /dev/null -X POST "$B/key-revoke?id=$KID" >/dev/null

echo "==> fodt: a Writer document is a content page"
# The body is stored inside a hoon cord, so every byte that cord escapes
# (quote, backslash, control bytes) has to come back exactly. The corpus
# files are real LibreOffice saves.
CORPUS="$(dirname "${BASH_SOURCE[0]}")/../tests/writer/corpus"
same_body() { # same_body <page> <file>: page-source's body equals the file
  G "$B/page-source?name=$1" | python3 -c "
import json,sys
d=json.load(sys.stdin)
print(d.get('kind'), d.get('body','').encode()==open(sys.argv[1],'rb').read())" "$2"; }
for f in "$CORPUS"/[01]*.fodt; do
  n=$(basename "$f" .fodt); [ "$n" = 13-large ] && continue
  sc -X POST "$B/page-save?name=$P/fodt/$n&type=fodt&new=1" --data-binary @"$f" >/dev/null
  is "fodt $n reads back byte-identical" "fodt True" "$(same_body "$P/fodt/$n" "$f")"
done
FX="/tmp/apimx-fodt-$$.fodt"
# (the renderer shows office:body only, so the paragraph sits in one)
printf '<office:document a='"'"'1'"'"'>\t<office:body><office:text><text:p>C:\\\\x \\'"'"' it'"'"'s\r\x01\x1f &lt;script&gt;alert(1)&lt;/script&gt;</text:p><script>alert(2)</script></office:text></office:body></office:document>\n' > "$FX"
is "fodt with quotes, backslashes and control bytes saves" 200 \
  "$(sc -X POST "$B/page-save?name=$P/fodt/esc&type=fodt&new=1" --data-binary @"$FX")"
is "  and reads back byte-identical" "fodt True" "$(same_body "$P/fodt/esc" "$FX")"
is "tree reports kind fodt"  fodt "$(field page-tree "$P/fodt/esc" kind)"
is "dump reports kind fodt"  fodt "$(field page-dump "$P/fodt/esc" kind)"
r=$(G "$B/page-source?name=$P/fodt/esc&render=1" | python3 -c 'import json,sys;print(json.load(sys.stdin)["html"])')
has   "render=1 shows the paragraph text escaped" '&lt;script&gt;alert(1)' "$r"
hasnt "render=1 runs no script from the body"     '<script>alert' "$r"
r=$(G -X POST "$B/page-preview?type=fodt" --data-binary @"$FX")
has   "page-preview shows the paragraph text"     'alert(1)' "$r"
hasnt "page-preview runs no script from the body" '<script>alert' "$r"
hasnt "page-preview drops the markup"             'office:document' "$r"
is "/f/ serves the flat ODT type" 'application/vnd.oasis.opendocument.text-flat-xml' \
  "$(curl -s -o /dev/null -w '%{content_type}' -H "$CK" "$B/f/$P/fodt/esc")"
# a stale base keeps the losing body under conflicts/, as a fodt page
RV=$(G "$B/page-source?name=$P/fodt/esc" | python3 -c 'import json,sys;print(json.load(sys.stdin)["rev"])')
sc -X POST "$B/page-save?name=$P/fodt/esc&type=fodt&base=$RV" --data-binary @"$CORPUS/01-paragraphs.fodt" >/dev/null
R=$(G -X POST "$B/page-save?name=$P/fodt/esc&type=fodt&base=$RV" --data-binary @"$CORPUS/02-headings.fodt")
has "a stale fodt save conflicts" '"conflicted":true' "$R"
KEPT=$(printf '%s' "$R" | python3 -c 'import json,sys;print(json.load(sys.stdin)["kept"])')
is "  its conflicts/ copy is a fodt page with the losing body" "fodt True" \
  "$(same_body "$KEPT" "$CORPUS/01-paragraphs.fodt")"
G -X POST "$B/page-del?name=$KEPT" >/dev/null
# the clearweb view renders the page's data by its view-mode (+render-shown)
sc -X POST "$B/page-save?name=$P/fodt/esc&type=fodt" --data-binary @"$FX" >/dev/null
sc -X POST "$B/page-share?name=$P/fodt/esc&mode=clearweb" >/dev/null
sleep 2
r=$(G "$B/c/$P/fodt/esc")
has   "clearweb view shows the text escaped" '&lt;script&gt;alert(1)' "$r"
hasnt "clearweb view runs no script from the body" '<script>alert' "$r"
sc -X POST "$B/page-share?name=$P/fodt/esc&mode=private" >/dev/null
rm -f "$FX"

echo "==> fods: a spreadsheet is a content page"
SHEETS="$(dirname "${BASH_SOURCE[0]}")/../tests/sheet/ship"
sc -X POST "$B/page-save?name=$P/fods/budget&type=fods&new=1" --data-binary @"$SHEETS/01-budget.fods" >/dev/null
is "fods reads back byte-identical" "fods True" "$(same_body "$P/fods/budget" "$SHEETS/01-budget.fods")"
is "tree reports kind fods"  fods "$(field page-tree "$P/fods/budget" kind)"
is "dump reports kind fods"  fods "$(field page-dump "$P/fods/budget" kind)"
r=$(G "$B/page-source?name=$P/fods/budget&render=1" | python3 -c 'import json,sys;print(json.load(sys.stdin)["html"])')
has   "render=1 shows a sheet as a table"        '<h3>Stock</h3><table><tbody><tr><td colspan="4">Fruit &amp; veg &lt;2026&gt;</td></tr>' "$r"
has   "render=1 shows a formula's cached result" '<td style="text-align:right">8.5</td>' "$r"
hasnt "render=1 shows no formula"                'of:=' "$r"
hasnt "render=1 shows no hidden sheet"           'hidden words' "$r"
r=$(G -X POST "$B/page-preview?type=fods" --data-binary @"$SHEETS/02-hostile.fods")
has   "page-preview escapes the cell text"       '&lt;script&gt;alert(document.cookie)' "$r"
has   "page-preview escapes the sheet name"      '<h3>&lt;img src=x onerror=alert(1)&gt;</h3>' "$r"
hasnt "page-preview runs no script from a cell"  '<script>alert' "$r"
hasnt "page-preview makes no element of a name"  '<img' "$r"
has   "page-preview caps a million rows"         '1048076 more rows not shown, 16334 more columns not shown' "$r"
is    "  in a small answer" yes "$([ "${#r}" -lt 400000 ] && echo yes || echo "${#r} bytes")"
has   "page-preview refuses a Writer document as a sheet" 'fods-note' \
  "$(G -X POST "$B/page-preview?type=fods" --data-binary @"$CORPUS/01-paragraphs.fodt")"
has   "page-preview refuses an entity declaration" 'fods-note' \
  "$(G -X POST "$B/page-preview?type=fods" --data-binary '<!DOCTYPE d [<!ENTITY e "x">]><office:document><office:body><office:spreadsheet/></office:body></office:document>')"
is "/f/ serves the flat ODS type" 'application/vnd.oasis.opendocument.spreadsheet-flat-xml' \
  "$(curl -s -o /dev/null -w '%{content_type}' -H "$CK" "$B/f/$P/fods/budget")"
# search reads the cells' words, never the markup
has   "page-search finds a cell's word"   "\"$P/fods/budget\"" "$(G "$B/page-search?q=apple")"
hasnt "page-search does not find markup"  "\"$P/fods/budget\"" "$(G "$B/page-search?q=calcext")"
# the clearweb view renders it, and the published copy is that HTML
sc -X POST "$B/page-share?name=$P/fods/budget&mode=clearweb" >/dev/null
sleep 2
r=$(G "$B/c/$P/fods/budget")
has   "clearweb view shows the table"           '<td>apple</td>' "$r"
hasnt "clearweb view shows no office: tags"     'office:' "$r"
hasnt "clearweb view shows no hidden sheet"     'hidden words' "$r"
sc -X POST "$B/page-share?name=$P/fods/budget&mode=private" >/dev/null

echo "==> scad: an OpenSCAD model is a content page"
# The ship never runs OpenSCAD: it keeps the source, shows it escaped under
# a note, serves it as text and indexes its words.
SX="$(dirname "${BASH_SOURCE[0]}")/../tests/scad/ship/01-hostile.scad"
is "scad saves" 200 "$(sc -X POST "$B/page-save?name=$P/scad/box&type=scad&new=1" --data-binary @"$SX")"
is "scad reads back byte-identical" "scad True" "$(same_body "$P/scad/box" "$SX")"
is "tree reports kind scad"  scad "$(field page-tree "$P/scad/box" kind)"
is "dump reports kind scad"  scad "$(field page-dump "$P/scad/box" kind)"
r=$(G "$B/page-source?name=$P/scad/box&render=1" | python3 -c 'import json,sys;print(json.load(sys.stdin)["html"])')
has   "render=1 shows the source as openscad" '<code class="language-openscad">' "$r"
has   "render=1 carries the 3D note"          'An OpenSCAD model' "$r"
has   "render=1 escapes the source"           '&lt;/pre&gt;&lt;script&gt;alert(1)' "$r"
hasnt "render=1 runs no script from it"       '<script>alert' "$r"
r=$(G -X POST "$B/page-preview?type=scad" --data-binary @"$SX")
has   "page-preview escapes it too"           '&lt;script&gt;alert(1)' "$r"
hasnt "page-preview runs no script"           '<script>alert' "$r"
is "/f/ serves it as text" 'text/plain; charset=utf-8' \
  "$(curl -s -o /dev/null -w '%{content_type}' -H "$CK" "$B/f/$P/scad/box")"
has   "page-search finds a word of the source" "\"$P/scad/box\"" "$(G "$B/page-search?q=lid")"
sc -X POST "$B/page-share?name=$P/scad/box&mode=clearweb" >/dev/null
sleep 2
r=$(G "$B/c/$P/scad/box")
has   "clearweb view shows the source"         'cube([width, 20, 10])' "$r"
hasnt "clearweb view runs no script from it"   '<script>alert' "$r"
sc -X POST "$B/page-share?name=$P/scad/box&mode=private" >/dev/null

echo "==> archive routes act on a navigation only"
# /clip and /share archive on a GET, so they must not answer a load a
# page makes on its own: an <img> in a page the owner reads is sent with
# the session. A share with no web address archives nothing, so these
# make no request to any site.
is "share as an image is refused"       403 "$(sc -H 'Sec-Fetch-Dest: image' "$B/share?text=hello")"
is "share as a frame is refused"        403 "$(sc -H 'Sec-Fetch-Dest: iframe' "$B/share?url=https://lattice.invalid/a")"
is "share as a page fetch is refused"   403 "$(sc -H 'Sec-Fetch-Dest: empty' "$B/share?title=hello")"
is "share as a navigation arrives"      200 "$(sc -H 'Sec-Fetch-Dest: document' "$B/share?text=hello")"
has "  ...and reads the share"          'Nothing to archive' "$(G -H 'Sec-Fetch-Dest: document' "$B/share?text=hello")"
is "share with no such header arrives"  200 "$(sc "$B/share?text=hello")"
is "clip as an image is refused"        403 "$(sc -H 'Sec-Fetch-Dest: image' "$B/clip")"
is "clip as a navigation arrives"       400 "$(sc -H 'Sec-Fetch-Dest: document' "$B/clip")"

echo "==> page-del: tree= is read for its value, and a delete sent again is that delete"
E="$P-tree"
for n in z0 z0/k zf zf/k zb zb/k tw tw/k tw/sub/deep; do
  sc -X POST "$B/page-save?name=$E/$n&type=md&new=1" --data-binary "body $n" >/dev/null
done
is "tree=0 deletes the page alone"          200 "$(sc -X POST "$B/page-del?name=$E/z0&tree=0")"
has "  the page under it stays"             'body z0/k' "$(G "$B/page-source?name=$E/z0/k")"
is "tree=false deletes the page alone"      200 "$(sc -X POST "$B/page-del?name=$E/zf&tree=false")"
has "  the page under it stays"             'body zf/k' "$(G "$B/page-source?name=$E/zf/k")"
is "tree=yes is refused"                    400 "$(sc -X POST "$B/page-del?name=$E/zb&tree=yes")"
is "an empty tree= is refused"              400 "$(sc -X POST "$B/page-del?name=$E/zb&tree=")"
has "  and nothing went"                    'body zb' "$(G "$B/page-source?name=$E/zb")"
is "a page with pages under it, alone"      200 "$(sc -X POST "$B/page-del?name=$E/tw")"
is "  the same delete again is refused"     409 "$(sc -X POST "$B/page-del?name=$E/tw")"
has "  and says how to take what is under it" 'send tree=1 with the delete' "$(G -X POST "$B/page-del?name=$E/tw")"
has "  the page under it stays"             'body tw/k' "$(G "$B/page-source?name=$E/tw/k")"
has "  and the one two down"                'body tw/sub/deep' "$(G "$B/page-source?name=$E/tw/sub/deep")"
is "  tree=1 takes them"                    200 "$(sc -X POST "$B/page-del?name=$E/tw&tree=1")"
is "  and they are gone"                    404 "$(sc "$B/page-source?name=$E/tw/k")"
is "the page left under a deleted one goes" 200 "$(sc -X POST "$B/page-del?name=$E/z0/k")"
is "  then the emptied name goes too"       200 "$(sc -X POST "$B/page-del?name=$E/z0")"
is "  and is gone"                          "<missing>" "$(field page-tree "$E/z0" page)"
is "a folder that was never a page goes whole" 200 "$(sc -X POST "$B/page-del?name=$E")"
is "  with what a deleted page left in it"  "<missing>" "$(field page-tree "$E/zf/k" kind)"

echo "==> group lists: folder lines, stale lists, and what a grant may name"
H="$P-grp"
SB=$(G "$B/streams" | python3 -c 'import json,sys;print(json.load(sys.stdin)["base"])')
# gin <group> <peek|make> <path under SB>: yes when the group list holds the line
gin() { G "$B/share-groups" | python3 -c "
import json,sys
g=[x for x in json.load(sys.stdin) if x['name']==sys.argv[1]]
print('yes' if g and sys.argv[4]+sys.argv[3] in g[0][sys.argv[2]] else 'no')" "$1" "$2" "$3" "$SB"; }
# glist <group>: the group as listed, ready to save back
glist() { G "$B/share-groups" | python3 -c "
import json,sys
g=[x for x in json.load(sys.stdin) if x['name']==sys.argv[1]]
g=g[0] if g else {'ships':[],'peek':[],'make':[]}
print(json.dumps({'ships':g['ships'],'peek':g['peek'],'make':g['make']}))" "$1"; }
# gdrop <json> <path under SB>: that list with the line taken out
gdrop() { python3 -c "
import json,sys
g=json.loads(sys.argv[1]); p=sys.argv[3]+sys.argv[2]
print(json.dumps({'ships':g['ships'],'peek':[x for x in g['peek'] if x!=p],'make':[x for x in g['make'] if x!=p]}))" "$1" "$2" "$SB"; }
gsave() { sc -X POST "$B/share-group-save?name=$1" --data-binary "$2"; }
# wroads <group>: the roads the group's weir holds, as grubbery stores them
wroads() { G "$URL/grubbery/api/peek$SB/ug/$1.grp/how.weir"; }
# wline <group> <peek|make> <path under SB>: yes when the weir holds that road
wline() { wroads "$1" | python3 -c "import sys; print('yes' if sys.argv[1] in sys.stdin.read().split(chr(10)) else 'no')" "$2 $SB$3"; }
for n in f/a f/b g/a g/b s1 sf/a sf/b g9/a; do
  sc -X POST "$B/page-save?name=$H/$n&type=md&new=1" --data-binary "body $n" >/dev/null
done
# a folder shared with a ship, then a page made at its name and deleted
has "share a folder with a ship"            '"folder":true' "$(G -X POST "$B/share-file?ship=~nus&name=$H/f&mode=read")"
is "  the list holds its line"              yes "$(gin nus peek "/page/$H/f")"
is "  and its index line"                   yes "$(gin nus peek "/page/$H/f/dir-index")"
is "a page made at the folder's name"       200 "$(sc -X POST "$B/page-save?name=$H/f&type=md&new=1" --data-binary 'index page')"
is "  is not granted by the folder"         no "$(gin nus peek "/page/$H/f/code")"
is "  and deleted alone"                    200 "$(sc -X POST "$B/page-del?name=$H/f")"
is "  the folder keeps its line"            yes "$(gin nus peek "/page/$H/f")"
is "  and its index"                        yes "$(gin nus peek "/page/$H/f/dir-index")"
is "  the index road stays in the group"    yes "$(wline nus peek "/page/$H/f/dir-index")"
is "  and its pages"                        yes "$(gin nus peek "/page/$H/f/a")"
# a group's folder with a page made at its name, saved back as listed
is "a group shares a folder"                200 "$(gsave sef "{\"ships\":[\"~sef\"],\"peek\":[\"$SB/page/$H/g\"],\"make\":[\"$SB/page/$H/g\"]}")"
is "a page made at the folder's name"       200 "$(sc -X POST "$B/page-save?name=$H/g&type=md&new=1" --data-binary 'g index page')"
is "the group saved as listed"              200 "$(gsave sef "$(glist sef)")"
is "  keeps the folder line"                yes "$(gin sef peek "/page/$H/g")"
is "  and edit on it"                       yes "$(gin sef make "/page/$H/g")"
is "  and its pages"                        yes "$(gin sef make "/page/$H/g/a")"
is "  grants nobody the page at its name"   no "$(gin sef peek "/page/$H/g/code")"
is "  and holds no road on it"              no "$(wline sef peek "/page/$H/g/code")"
is "  the folder's index road stays"        yes "$(wline sef peek "/page/$H/g/dir-index")"
L=$(glist sef); L=$(python3 -c "
import json,sys; g=json.loads(sys.argv[1]); g['peek'].append(sys.argv[2]); print(json.dumps(g))" "$L" "$SB/page/$H/g/code")
is "that page granted by its code path"     200 "$(gsave sef "$L")"
is "  is listed by it"                      yes "$(gin sef peek "/page/$H/g/code")"
is "  and the folder line stays"            yes "$(gin sef peek "/page/$H/g")"
# a list read before a folder was shared cannot unshare it
has "a page shared with a ship"             '"ok":true' "$(G -X POST "$B/share-file?ship=~ped&name=$H/s1&mode=read")"
L0=$(glist ped)
has "then a folder"                         '"folder":true' "$(G -X POST "$B/share-file?ship=~ped&name=$H/sf&mode=read")"
is "the list read before it, saved"         200 "$(gsave ped "$L0")"
is "  keeps the folder"                     yes "$(gin ped peek "/page/$H/sf")"
is "  and its pages"                        yes "$(gin ped peek "/page/$H/sf/a")"
L1=$(python3 -c "
import json,sys; g=json.loads(sys.argv[1]); g['peek']=[sys.argv[2]+'/s1',sys.argv[2]+'/sf/a',sys.argv[2]+'/sf/b']; print(json.dumps(g))" "$L0" "$SB/page/$H")
is "a list that names its pages but has no folder line" 200 "$(gsave ped "$L1")"
is "  keeps the folder too"                 yes "$(gin ped peek "/page/$H/sf")"
is "its line taken out of the list as read" 200 "$(gsave ped "$(gdrop "$(glist ped)" "/page/$H/sf")")"
is "  unshares it"                          no "$(gin ped peek "/page/$H/sf")"
is "  and its pages"                        no "$(gin ped peek "/page/$H/sf/a")"
is "  and leaves the page shared by itself" yes "$(gin ped peek "/page/$H/s1")"
# what a grant may name
g9() { gsave apimx-g9 "{\"ships\":[\"~bud\"],\"peek\":[\"$1\"],\"make\":[]}"; }
is "a grant on the whole page tree is refused" 400 "$(g9 "$SB/page")"
is "  and on a dir above it"                400 "$(g9 "$SB")"
is "  and on a path that names nothing"     400 "$(g9 "$SB/page/$H/nothere")"
is "  and on the code of no page"           400 "$(g9 "$SB/page/$H/nothere/code")"
is "a grant on a folder that is there"      200 "$(g9 "$SB/page/$H/g9")"
is "  and no road on its dir"               no "$(wline apimx-g9 peek "/page/$H/g9")"
is "  is a folder share, with its index"    yes "$(gin apimx-g9 peek "/page/$H/g9/dir-index")"
is "  and its page"                         yes "$(gin apimx-g9 peek "/page/$H/g9/a")"
# a save that says v 2 is every line the client showed: what it leaves out goes
gv() { python3 -c "
import json,sys
g=json.loads(sys.argv[1]); g['v']=2; print(json.dumps(g))" "$1"; }
for n in v2f/a v2f/b ix/dir-index ix/other st/p st/q; do
  sc -X POST "$B/page-save?name=$H/$n&type=md&new=1" --data-binary "body $n" >/dev/null
done
is "the group list says it takes v 2"       2 "$(G "$B/share-groups" | python3 -c "
import json,sys; print([g.get('v') for g in json.load(sys.stdin) if g['name']=='sef'][0])")"
has "a folder shared with a ship"           '"folder":true' "$(G -X POST "$B/share-file?ship=~mer&name=$H/v2f&mode=read")"
is "a save of no lines and no v"            200 "$(gsave mer '{"ships":["~mer"],"peek":[],"make":[]}')"
is "  changes nothing, as for an old client" yes "$(gin mer peek "/page/$H/v2f")"
is "v 3 is refused"                         400 "$(gsave mer '{"v":3,"ships":["~mer"],"peek":[],"make":[]}')"
is "v as a string is refused"               400 "$(gsave mer '{"v":"2","ships":["~mer"],"peek":[],"make":[]}')"
is "  and changes nothing"                  yes "$(gin mer peek "/page/$H/v2f")"
is "a v 2 save with a folder line and its index line left out" 200 "$(gsave mer '{"v":2,"ships":["~mer"],"peek":[],"make":[]}')"
is "  unshares the folder"                  no "$(gin mer peek "/page/$H/v2f")"
is "  and its pages"                        no "$(gin mer peek "/page/$H/v2f/a")"
is "  and leaves no road"                   no "$(wline mer peek "/page/$H/v2f/a/code")"
has "the folder shared again"               '"folder":true' "$(G -X POST "$B/share-file?ship=~mer&name=$H/v2f&mode=read")"
is "a v 2 save with only the folder line out" 200 "$(gsave mer "$(gv "$(gdrop "$(glist mer)" "/page/$H/v2f")")")"
is "  unshares it"                          no "$(gin mer peek "/page/$H/v2f")"
has "shared again"                          '"folder":true' "$(G -X POST "$B/share-file?ship=~mer&name=$H/v2f&mode=read")"
is "a v 2 save with the list as read"       200 "$(gsave mer "$(gv "$(glist mer)")")"
is "  keeps the folder"                     yes "$(gin mer peek "/page/$H/v2f")"
is "  and its page"                         yes "$(gin mer peek "/page/$H/v2f/b")"
is "a v 2 save with the index line left out" 200 "$(gsave mer "$(gv "$(gdrop "$(glist mer)" "/page/$H/v2f/dir-index")")")"
is "  keeps the folder, which names it"     yes "$(gin mer peek "/page/$H/v2f")"
# a page named dir-index is granted by its dir path
g4() { gsave apimx-ix "{\"ships\":[\"~bud\"],\"peek\":[\"$SB/page/$H/ix/dir-index\"],\"make\":[]}"; }
is "a page named dir-index, granted by its path" 200 "$(g4)"
is "  holds the road on its code"           yes "$(wline apimx-ix peek "/page/$H/ix/dir-index/code")"
is "  and is listed"                        yes "$(gin apimx-ix peek "/page/$H/ix/dir-index")"
is "a page beside it, granted by its path"  200 "$(gsave apimx-ix "{\"ships\":[\"~bud\"],\"peek\":[\"$SB/page/$H/ix/dir-index\",\"$SB/page/$H/ix/other\"],\"make\":[]}")"
is "  holds both"                           yes "$(wline apimx-ix peek "/page/$H/ix/other/code")"
# a stored line a save may not add, but may take out or leave to a revoke
gs3() { gsave apimx-st "{\"ships\":[\"$1\"],\"peek\":[\"$SB/page/$H/st/p\",\"$SB/page/$H/st/q\"],\"make\":[]}"; }
is "a group of two pages"                   200 "$(gs3 "~bud")"
is "a page deleted that it held"            200 "$(sc -X POST "$B/page-del?name=$H/st/p")"
is "  a stale road on a new path is still refused" 400 "$(gsave apimx-st "{\"ships\":[\"~bud\"],\"peek\":[\"$SB/page/$H/st/gone\"],\"make\":[]}")"
is "a save that only changes the ships, the list as read" 200 "$(gsave apimx-st "$(glist apimx-st | python3 -c "
import json,sys; g=json.load(sys.stdin); g['ships']=['~nus']; print(json.dumps(g))")")"
is "  and the stale line is gone"           no "$(gin apimx-st peek "/page/$H/st/p")"
is "  the live one stays"                   yes "$(gin apimx-st peek "/page/$H/st/q")"
for g in mer apimx-ix apimx-st nus sef ped apimx-g9; do sc -X POST "$B/share-group-del?name=$g" >/dev/null; done
sc -X POST "$B/page-del?name=$H&tree=1" >/dev/null

echo "==> memory saves keep a block of the sender's own"
KF="apimx/$$-f6"
is "a keyed-style save of a body with its own block" 200 "$(sc -X POST "$B/know-save?key=$KF&author=apimx&force_new=1" --data-binary $'---\nNote: intro\n---\nrest of the f6 note')"
has "  keeps the block's line"              'Note: intro' "$(G "$B/know-read?key=$KF")"
has "  and the text under it"               'rest of the f6 note' "$(G "$B/know-read?key=$KF")"
sc -X POST "$B/know-delete?key=$KF" >/dev/null
KS="apimx/$$-f4"
is "an entry superseded, its block with a stray line" 200 "$(sc -X POST "$B/know-save?key=$KS" --data-binary $'---\ntags: [\n  a\n]\nsuperseded-by: /apimx/elsewhere\n---\nqornflaxe superseded body')"
hasnt "  stays out of search"               "$KS" "$(G "$B/know-search?q=qornflaxe")"
has "  and is found with superseded=1"      "$KS" "$(G "$B/know-search?q=qornflaxe&superseded=1")"
sc -X POST "$B/know-delete?key=$KS" >/dev/null
KV="apimx/$$-r2"
is "an entry superseded, its block closed by ---x" 200 "$(sc -X POST "$B/know-save?key=$KV" --data-binary $'---\nsuperseded-by: /apimx/elsewhere\ncreated: 2020-01-01\n---x\nvornflaxe old body')"
hasnt "  stays out of search"               "$KV" "$(G "$B/know-search?q=vornflaxe")"
is "  a save of it by an author"            200 "$(sc -X POST "$B/know-save?key=$KV&author=bob" --data-binary 'edited vornflaxe body')"
hasnt "  does not make it live"             "$KV" "$(G "$B/know-search?q=vornflaxe")"
sc -X POST "$B/know-delete?key=$KV" >/dev/null

echo "==> a create that loses the race leaves the winner's display name"
# a folder move keeps the writer busy, so two creates of one name both
# pass the checks before either lands. The one written wins, and the
# page holds its body and its display name, not the loser's.
R="$P-race"
python3 -c "
import json,sys; print(json.dumps([{'name':sys.argv[1]+'/big/p%02d'%i,'type':'md','body':'big %d'%i,'base':None} for i in range(40)]))" "$R" |
  sc -X POST "$B/page-save-batch" -H 'content-type: application/json' --data-binary @- >/dev/null
RT=$(mktemp -d)
( sc -X POST "$B/page-move?from=$R/big&to=$R/big2" > "$RT/mv" ) &
sleep 0.3
( G -X POST "$B/page-save?name=$R/n&type=md&new=1&dname=Alpha%20Name" --data-binary 'alpha body' > "$RT/a" ) &
( G -X POST "$B/page-save?name=$R/n&type=md&new=1&dname=Beta%20Name" --data-binary 'beta body' > "$RT/b" ) &
wait
won=none; grep -q '"ok":true' "$RT/a" && won=alpha; grep -q '"ok":true' "$RT/b" && won="${won/none/}beta"
is "one of the two creates is answered 200"  1 "$(cat "$RT/a" "$RT/b" | grep -c '"ok":true')"
has "  the page holds the winner's body"     "$won body" "$(G "$B/page-source?name=$R/n")"
w=$(tr '[:lower:]' '[:upper:]' <<<"${won:0:1}")${won:1}
is "  and the winner's display name"         "$w Name" "$(field page-tree "$R/n" dname)"
rm -rf "$RT"
sc -X POST "$B/page-del?name=$R&tree=1" >/dev/null

echo "==> recursive folder delete"
is "page-del on folder" 200 "$(sc -X POST "$B/page-del?name=$P")"
sleep 2
is "subtree gone from tree" "<missing>" "$(field page-tree "$P/note" kind)"
is "page-tree healthy after everything" 200 "$(sc "$B/page-tree")"

finish
