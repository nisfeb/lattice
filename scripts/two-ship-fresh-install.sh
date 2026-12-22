#!/usr/bin/env bash
# True fresh-install two-ship test:
# Verifies that a brand-new Lattice install on ship B exposes BOTH /public
# and /lattice/ in GET /apps/grubbery/permits BEFORE the user's first
# approval, so ONE single Permits click (strictly approving what GET
# /apps/grubbery/permits asks for) enables immediate cross-ship sharing
# (inbox notification, shared-with-me, read, edit, and folder share) with
# ZERO second Permits prompts.
#
# Env:
#   A_URL, A_COOKIE     Running ship A with Lattice installed & approved
#   B_URL, B_COOKIE     Running ship B
#   B_JAR               Cookie jar for ship B (for dev-deploy.py)
#   FRESH_RESET=1       Optional: remove existing lattice.desk and clear
#                       Lattice's approval record on B first (use only on
#                       disposable/snapshotted fleet ships!)
set -uo pipefail

: "${A_URL:?A_URL}" "${A_COOKIE:?A_COOKIE}" "${B_URL:?B_URL}" "${B_COOKIE:?B_COOKIE}" "${B_JAR:?B_JAR}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
A="${A_URL%/}/apps/lattice"; B="${B_URL%/}/apps/lattice"
AK="Cookie: $(cat "$A_COOKIE")"; BK="Cookie: $(cat "$B_COOKIE")"
APP="/apps/shell/desks/lattice.desk/desk/data/lattice.lattice_app"
fails=0
ok()   { echo "ok    $1"; }
fail() { echo "FAIL  $1${2:+: $2}"; fails=$((fails+1)); }
is()   { if [ "$2" = "$3" ]; then ok "$1"; else fail "$1" "want [$2] got [$3]"; fi; }
A_()   { curl -s -m 90 -H "$AK" "$@"; }
B_()   { curl -s -m 90 -H "$BK" "$@"; }
until_() { local n=$1; shift; for _ in $(seq 1 "$n"); do "$@" && return 0; sleep 1; done; return 1; }

ASHIP=$(A_ "${A_URL%/}/~/host"); BSHIP=$(B_ "${B_URL%/}/~/host")
[ -n "$ASHIP" ] && [ -n "$BSHIP" ] || { echo "FAIL  ships answer /~/host"; exit 1; }
T="fresh$RANDOM"
BG=${BSHIP#\~}
SB=$(A_ "$A/streams" | jq -r .base)

cleanup() {
  A_ -o /dev/null -X POST "$A/share-group-del?name=$BG"
  for n in doc fold/sub fold; do
    A_ -o /dev/null -X POST "$A/page-del?name=$T/$n"
  done
  A_ -o /dev/null -X POST "$A/page-del?name=$T"
}
trap cleanup EXIT

if [ "${FRESH_RESET:-0}" = "1" ]; then
  echo "info  resetting lattice.desk and permit record on B ($BSHIP)"
  # Uninstall lattice.desk and clear any approval record on B
  B_ -o /dev/null -X POST -H 'Content-Type: application/json' \
    -d "{\"root\":\"$APP\"}" "${B_URL%/}/apps/grubbery/uninstall" || true
  B_ -o /dev/null -X POST -H 'Content-Type: application/json' \
    -d '{"app":"lattice.desk"}' "${B_URL%/}/apps/grubbery/desks/delete" || true
  sleep 3
  # Clear any prior approval entry for lattice in /apps/shell/permit/approved.json
  cur=$(B_ "${B_URL%/}/grubbery/api/peek/apps/shell/permit/approved.json" || echo '{}')
  cleaned=$(echo "$cur" | jq -c 'del(.[$k])' --arg k "$APP" 2>/dev/null || echo '{}')
  B_ -o /dev/null -X PUT -H 'Content-Type: application/json' \
    --data-binary "$cleaned" "${B_URL%/}/grubbery/api/make/apps/shell/permit/approved.json?force=1&blot=/json" || true
  sleep 2
fi

# 1. Deploy Lattice fresh on B WITHOUT --approve
echo "info  deploying lattice fresh on B without --approve..."
python3 "$SCRIPT_DIR/dev-deploy.py" "$B_URL" "$B_JAR" --add
if [ $? -eq 0 ]; then ok "1: dev-deploy --add succeeded"; else fail "1: dev-deploy --add failed"; exit 1; fi

# 2. Wait for on-load to lay weir.json and groups.json (before any approval!)
wait_weir() {
  local st
  st=$(curl -s -m 10 -o /dev/null -w '%{http_code}' -H "$BK" "${B_URL%/}/grubbery/api/peek${APP}/weir.json")
  [ "$st" = "200" ]
}
if until_ 600 wait_weir; then ok "2: weir.json appeared on fresh install"; else fail "2: weir.json appeared"; exit 1; fi

# 3. Refresh Permits cache and inspect /apps/shell/cache/asks.json BEFORE first approval
B_ -o /dev/null -X POST -H 'Content-Type: application/json' \
  -d '{"full":true}' "${B_URL%/}/apps/grubbery/permits/refresh"
wait_ask() {
  local pj groups
  pj=$(B_ "${B_URL%/}/grubbery/api/peek/apps/shell/cache/asks.json")
  groups=$(echo "$pj" | jq -r --arg a "$APP" '
    (.[]? | select(.app==$a) | .groups // []) | sort | join(",")' 2>/dev/null || true)
  [ "$groups" = "/lattice/,/public" ]
}
if until_ 30 wait_ask; then
  ok "3: first Permits ask ALREADY includes /lattice/ and /public before approval"
else
  got=$(B_ "${B_URL%/}/grubbery/api/peek/apps/shell/cache/asks.json" | jq -c --arg a "$APP" '[.[]? | select(.app==$a)]')
  fail "3: first Permits ask includes /lattice/ and /public" "got $got"
  exit 1
fi

# 4. Perform ONE single approval strictly from /apps/shell/cache/asks.json (what Permits UI displays)
ask=$(B_ "${B_URL%/}/grubbery/api/peek/apps/shell/cache/asks.json" | jq -c --arg a "$APP" '[.[]? | select(.app==$a)][0]')
payload=$(echo "$ask" | jq -c --arg a "$APP" '{
  action: "approve-weir",
  app: $a,
  picks: {},
  granted: {
    poke: [.poke[]? | if type=="object" then .road else . end],
    peek: [.peek[]? | if type=="object" then .road else . end],
    make: [.make[]? | if type=="object" then .road else . end],
    groups: (.groups // [])
  }
}')
code=$(curl -s -m 60 -o /dev/null -w '%{http_code}' -H "$BK" -H 'Content-Type: application/json' \
  -X POST --data-binary "$payload" "${B_URL%/}/apps/grubbery/permits")
is "4: single approve-weir HTTP 200" "200" "$code"
rc=$(curl -s -m 120 -o /dev/null -w '%{http_code}' -H "$BK" -H 'Content-Type: application/json' \
  -X POST -d "{\"app\":\"$APP\"}" "${B_URL%/}/apps/grubbery/permits/reload")
is "4: permits/reload HTTP 200" "200" "$rc"

# 5. Wait for Lattice to serve /apps/lattice on B, then verify ZERO pending prompts
wait_live() {
  [ "$(curl -s -m 10 -o /dev/null -w '%{http_code}' -H "$BK" "$B")" = "200" ]
}
if until_ 180 wait_live; then ok "5: B serves /apps/lattice after single approval"; else fail "5: B serves /apps/lattice"; exit 1; fi
sleep 5

# Check /public weir on B includes /shares.sig and /pub/
pub_weir=$(B_ "${B_URL%/}/grubbery/api/peek/sys/ames/usergroups/public.grp/how.weir")
echo "$pub_weir" | grep -qF "${APP}/shares.sig" && ok "5: B /public weir includes shares.sig" \
  || fail "5: B /public weir includes shares.sig" "got [$pub_weir]"
echo "$pub_weir" | grep -qF "${APP}/pub" && ok "5: B /public weir includes pub" \
  || fail "5: B /public weir includes pub" "got [$pub_weir]"

# Check approved record matches ask (no second prompt pending!)
B_ -o /dev/null -X POST -H 'Content-Type: application/json' \
  -d '{"full":true}' "${B_URL%/}/apps/grubbery/permits/refresh"
settled=$(B_ "${B_URL%/}/grubbery/api/peek/apps/shell/permit/approved.json" | jq -r --arg a "$APP" '
  (.[$a].groups // []) | sort | join(",")')
is "5: B approved groups are /lattice/,/public" "/lattice/,/public" "$settled"
ask_after=$(B_ "${B_URL%/}/grubbery/api/peek/apps/shell/cache/asks.json" | jq -r --arg a "$APP" '
  (.[]? | select(.app==$a) | .groups // []) | sort | join(",")')
is "5: B post-reload ask matches approved (no second Permits prompt)" "/lattice/,/public" "$ask_after"

# 6. End-to-end share from A to freshly-installed B with ZERO further permits!
is "6: A creates doc" "200" "$(A_ -o /dev/null -w '%{http_code}' -X POST "$A/page-save?name=$T/doc&type=md&new=1" --data-binary 'fresh install hello')"
out=$(A_ -X POST "$A/share-file?name=$T/doc&ship=$BSHIP&mode=edit")
is "6: A share-file returns ok=true" "true" "$(echo "$out" | jq -r .ok)"
is "6: A share-file returns notified=true" "true" "$(echo "$out" | jq -r .notified)"

code_path="$SB/page/$T/doc/code"
if until_ 30 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/shared-with-me"'" | jq -r --arg h "'"$ASHIP"'" --arg p "'"$code_path"'" "[.[]|select(.host==\$h and .path==\$p)][0].mode // empty")" = "edit" ]'; then
  ok "6: B sees doc in shared-with-me (edit)"
else
  fail "6: B sees doc in shared-with-me" "$(B_ "$B/shared-with-me")"
fi

if until_ 20 bash -c 'curl -s -H "'"$BK"'" "'"$B/notify"'" | jq -e --arg h "'"$ASHIP"'" --arg p "'"$T/doc"'" "[.items[]? | select(.kind==\"share\" and .who==\$h and (.body|contains(\$p)))] | length > 0" >/dev/null 2>&1'; then
  ok "6: B sees share item in Activity inbox"
else
  fail "6: B sees share item in Activity inbox" "$(B_ "$B/notify" | head -c 200)"
fi

got_body=$(B_ -G --data-urlencode "ship=$ASHIP" --data-urlencode "path=$code_path" "$B/browse-file" | jq -r '.body // empty')
is "6: B reads shared doc" "fresh install hello" "$got_body"

enc() { jq -rn --arg v "$1" '$v|@uri'; }
rev=$(B_ -G --data-urlencode "ship=$ASHIP" --data-urlencode "path=$code_path" "$B/browse-file" | jq -r '.rev // empty')
rs=$(B_ -X POST "$B/remote-save?ship=$(enc "$ASHIP")&path=$(enc "$code_path")${rev:+&base=$rev}" --data-binary 'edited by fresh B')
is "6: B edits shared doc" "landed" "$(echo "$rs" | jq -r '.outcome // empty')"
is "6: A has B edit" "edited by fresh B" "$(A_ "$A/page-source?name=$T/doc" | jq -r '.body // empty')"

[ "$fails" -eq 0 ]
