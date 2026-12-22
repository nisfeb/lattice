#!/usr/bin/env bash
# Two-ship check for reliable share delivery and recovery:
#   1. Both ships have zero pending Permits and /public + /lattice/ granted.
#   2. Mode upgrade: sharing 'read' then re-sharing 'edit' updates B's
#      shared-with-me entry to 'edit' (while preserving two-ship-links'
#      read-re-share link contract).
#   3. Explicit folder re-share: after B removes a shared folder from
#      shared-with-me, A re-sharing the same folder at the same mode brings
#      it back to B's shared-with-me.
#   4. Linked page recovery: B links a shared page, A unshares it (link
#      fails), A re-shares it -> B's link recovers (seen.ok == true).
#   5. Offline %add delivery + /share-dels cancellation (when B_SET is set):
#      a. Bring B down; A shares a fresh page with B -> notified is false
#         (honest, never a false positive) and queued in /share-adds. Bring
#         B back up -> B receives it in shared-with-me and reads it without
#         any manual re-share.
#      b. Bring B down; A unshares a previously shared page (queues
#         /share-dels), then re-shares it before B comes back up -> the
#         pending revoke is cancelled and B keeps the page once back up.
#
# Fake fleet ships only, never a real one. Cleans up after itself.
set -uo pipefail

: "${A_URL:?A_URL}" "${A_COOKIE:?A_COOKIE}" "${B_URL:?B_URL}" "${B_COOKIE:?B_COOKIE}"
A="${A_URL%/}/apps/lattice"; B="${B_URL%/}/apps/lattice"
AK="Cookie: $(cat "$A_COOKIE")"; BK="Cookie: $(cat "$B_COOKIE")"
F=${FLEET:-$HOME/software/personal/hoon-development/fleet/fleet}
fails=0
ok()   { echo "ok    $1"; }
fail() { echo "FAIL  $1${2:+: $2}"; fails=$((fails+1)); }
is()   { if [ "$2" = "$3" ]; then ok "$1"; else fail "$1" "want [$2] got [$3]"; fi; }
A_()   { curl -s -m 90 -H "$AK" "$@"; }
B_()   { curl -s -m 90 -H "$BK" "$@"; }
until_() { local n=$1; shift; for _ in $(seq 1 "$n"); do "$@" && return 0; sleep 1; done; return 1; }

ASHIP=$(A_ "${A_URL%/}/~/host"); BSHIP=$(B_ "${B_URL%/}/~/host")
[ -n "$ASHIP" ] && [ -n "$BSHIP" ] || { echo "FAIL  ships answer /~/host"; exit 1; }
T="sdel$RANDOM"
BG=${BSHIP#\~}
SB=$(A_ "$A/streams" | jq -r .base)
[ -n "$SB" ] && [ "$SB" != null ] || { echo "FAIL  A's base from /streams"; exit 1; }

cleanup() {
  A_ -o /dev/null -X POST "$A/share-group-del?name=$BG"
  for n in eff fold/p fold lnk off cancel; do
    A_ -o /dev/null -X POST "$A/page-del?name=$T/$n"
  done
  A_ -o /dev/null -X POST "$A/page-del?name=$T"
  B_ -o /dev/null -X POST "$B/link-unmake?name=$T/lnk"
  B_ "$B/shared-with-me" | jq -r --arg h "$ASHIP" --arg t "/page/$T/" \
    '.[] | select(.host==$h and (.path|contains($t))) | .path' |
  while read -r pa; do
    B_ -o /dev/null -X POST -G --data-urlencode "host=$ASHIP" --data-urlencode "path=$pa" "$B/shared-with-me-del"
  done
}
trap cleanup EXIT

code_of() { echo "$SB/page/$T/$1/code"; }
dir_of()  { echo "$SB/page/$T/$1/dir-index"; }
mkpage()  { A_ -o /dev/null -w '%{http_code}' -X POST "$A/page-save?name=$T/$1&type=md&new=1" --data-binary "$2"; }
share()   { A_ -X POST "$A/share-file?name=$T/$1&ship=$BSHIP&mode=$2"; }
unshare() { A_ -X POST "$A/unshare-file?name=$T/$1&ship=$BSHIP"; }
swm_mode() { B_ "$B/shared-with-me" | jq -r --arg h "$ASHIP" --arg p "$1" \
  '[.[] | select(.host==$h and .path==$p)][0].mode // empty'; }
body() { B_ -G --data-urlencode "ship=$ASHIP" --data-urlencode "path=$(code_of "$1")" "$B/browse-file" | jq -r '.body // empty' 2>/dev/null; }
link_ok() { B_ "$B/page-tree" | jq -r --arg n "$T/lnk" '[.nodes[]? | select(.path==$n)][0].link.seen.ok | if . == null then "" else tostring end'; }

# --- 1. Permits settled with /public and /lattice/ on both ships ------------
for label in A B; do
  if [ "$label" = A ]; then url="$A_URL"; hdr="$AK"; else url="$B_URL"; hdr="$BK"; fi
  pj=$(curl -s -m 30 -H "$hdr" "${url%/}/grubbery/api/peek/apps/shell/permit/approved.json")
  grp=$(echo "$pj" | jq -r '
    (to_entries[] | select(.key | endswith("/lattice.lattice_app")) | .value.groups // [])
    | sort | join(",")' 2>/dev/null || true)
  if [ "$grp" = "/lattice/,/public" ]; then
    ok "1: $label has /lattice/ and /public approved"
  else
    fail "1: $label approved groups" "got [$grp]"
  fi
done

# --- 2. Mode updates and honest notified on live peer -----------------------
is "2: create eff page" "200" "$(mkpage eff 'effective mode body')"
out=$(share eff read)
is "2: read share notified" "true" "$(echo "$out" | jq -r .notified)"
if until_ 30 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/shared-with-me"'" | jq -r --arg h "'"$ASHIP"'" --arg p "'"$(code_of eff)"'" "[.[]|select(.host==\$h and .path==\$p)][0].mode // empty")" = "read" ]'; then
  ok "2: B sees read mode"
else
  fail "2: B sees read mode" "got [$(swm_mode "$(code_of eff)")]"
fi
out=$(share eff edit)
is "2: edit upgrade notified" "true" "$(echo "$out" | jq -r .notified)"
if until_ 30 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/shared-with-me"'" | jq -r --arg h "'"$ASHIP"'" --arg p "'"$(code_of eff)"'" "[.[]|select(.host==\$h and .path==\$p)][0].mode // empty")" = "edit" ]'; then
  ok "2: B sees edit upgrade"
else
  fail "2: B sees edit upgrade" "got [$(swm_mode "$(code_of eff)")]"
fi

# --- 3. Explicit folder re-share recovers dismissed shared-with-me entry ----
is "3: create fold/p page" "200" "$(mkpage fold/p 'folder reshare body')"
share fold read >/dev/null
if until_ 45 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/shared-with-me"'" | jq -r --arg h "'"$ASHIP"'" --arg p "'"$(dir_of fold)"'" "[.[]|select(.host==\$h and .path==\$p)][0].mode // empty")" = "read" ]'; then
  ok "3: B receives initial folder share"
else
  fail "3: B receives initial folder share" "got [$(swm_mode "$(dir_of fold)")]"
fi
B_ -o /dev/null -X POST -G --data-urlencode "host=$ASHIP" --data-urlencode "path=$(dir_of fold)" "$B/shared-with-me-del"
is "3: B dismissed folder entry" "" "$(swm_mode "$(dir_of fold)")"
share fold read >/dev/null
if until_ 45 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/shared-with-me"'" | jq -r --arg h "'"$ASHIP"'" --arg p "'"$(dir_of fold)"'" "[.[]|select(.host==\$h and .path==\$p)][0].mode // empty")" = "read" ]'; then
  ok "3: explicit folder re-share restores B entry"
else
  fail "3: explicit folder re-share restores B entry" "got [$(swm_mode "$(dir_of fold)")]"
fi

# --- 4. Revoked then re-shared linked page recovers -------------------------
is "4: create lnk page" "200" "$(mkpage lnk 'linked recovery body')"
share lnk read >/dev/null
until_ 30 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/shared-with-me"'" | jq -r --arg h "'"$ASHIP"'" --arg p "'"$(code_of lnk)"'" "[.[]|select(.host==\$h and .path==\$p)][0].mode // empty")" = "read" ]'
B_ -o /dev/null -X POST -G --data-urlencode "to=$T/lnk" --data-urlencode "host=$ASHIP" --data-urlencode "path=$(code_of lnk)" "$B/link-make"
if until_ 20 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/page-tree"'" | jq -r --arg n "'"$T/lnk"'" "[.nodes[]?|select(.path==\$n)][0].link.seen.ok | if . == null then \"\" else tostring end")" = "true" ]'; then
  ok "4: B linked page is ok"
else
  fail "4: B linked page is ok" "got [$(link_ok)]"
fi
unshare lnk >/dev/null
if until_ 30 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/page-tree"'" | jq -r --arg n "'"$T/lnk"'" "[.nodes[]?|select(.path==\$n)][0].link.seen.ok | if . == null then \"\" else tostring end")" = "false" ]'; then
  ok "4: unshare marks B link failed"
else
  fail "4: unshare marks B link failed" "got [$(link_ok)]"
fi
share lnk read >/dev/null
if until_ 30 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/page-tree"'" | jq -r --arg n "'"$T/lnk"'" "[.nodes[]?|select(.path==\$n)][0].link.seen.ok | if . == null then \"\" else tostring end")" = "true" ]'; then
  ok "4: re-share recovers B link to ok"
else
  fail "4: re-share recovers B link to ok" "got [$(link_ok)]"
fi

# --- 5. Offline %add delivery retry & /share-dels cancellation --------------
if [ -n "${B_SET:-}" ]; then
  is "5: create off page" "200" "$(mkpage off 'offline delivery body')"
  is "5: create cancel page" "200" "$(mkpage cancel 'cancel revoke body')"
  share cancel read >/dev/null
  until_ 30 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/shared-with-me"'" | jq -r --arg h "'"$ASHIP"'" --arg p "'"$(code_of cancel)"'" "[.[]|select(.host==\$h and .path==\$p)][0].mode // empty")" = "read" ]'

  FLEET_ARGS=()
  [ -n "${FLEET_AS:-}" ] && FLEET_ARGS=(--as "$FLEET_AS")
  if ! "$F" "${FLEET_ARGS[@]}" down "$B_SET" >/dev/null 2>&1; then
    fail "5: bring B down" "fleet down $B_SET failed (set FLEET_AS if claimed)"
  fi
  # 5a: share new page while B is offline -> notified MUST be false
  out=$(share off read)
  is "5a: offline share returns ok=true" "true" "$(echo "$out" | jq -r .ok)"
  is "5a: offline share returns notified=false honestly" "false" "$(echo "$out" | jq -r .notified)"

  # 5b: unshare then re-share 'cancel' while B is offline
  unshare cancel >/dev/null
  sleep 2
  out2=$(share cancel edit)
  is "5b: offline re-share returns ok=true" "true" "$(echo "$out2" | jq -r .ok)"
  is "5b: offline re-share returns notified=false honestly" "false" "$(echo "$out2" | jq -r .notified)"

  sleep 10
  "$F" "${FLEET_ARGS[@]}" up "$B_SET" >/dev/null 2>&1
  for _ in $(seq 1 120); do curl -s -m 5 -o /dev/null "${B_URL%/}/~/host" && break; sleep 1; done

  if until_ 180 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/shared-with-me"'" | jq -r --arg h "'"$ASHIP"'" --arg p "'"$(code_of off)"'" "[.[]|select(.host==\$h and .path==\$p)][0].mode // empty")" = "read" ]'; then
    ok "5a: B automatically receives queued offline share"
  else
    fail "5a: B automatically receives queued offline share" "got [$(swm_mode "$(code_of off)")]"
  fi
  is "5a: B reads offline-delivered page" "offline delivery body" "$(body off)"

  if until_ 180 bash -c '[ "$(curl -s -H "'"$BK"'" "'"$B/shared-with-me"'" | jq -r --arg h "'"$ASHIP"'" --arg p "'"$(code_of cancel)"'" "[.[]|select(.host==\$h and .path==\$p)][0].mode // empty")" = "edit" ]'; then
    ok "5b: cancelled /share-dels did not erase re-shared page; B sees edit"
  else
    fail "5b: B sees edit on re-shared page" "got [$(swm_mode "$(code_of cancel)")]"
  fi
else
  echo "skip  5: no B_SET"
fi

[ "$fails" -eq 0 ]
