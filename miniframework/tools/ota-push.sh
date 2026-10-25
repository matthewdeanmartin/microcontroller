#!/usr/bin/env bash
# Usage: bash tools/ota-push.sh <https://board> <bundle.mfw> <env-file> <ADMIN_VAR> <ca.crt>
#
# Sends a signed update bundle to a board's POST /api/v1/ota as its admin,
# over HTTPS verified against the household CA, then waits for the board to
# come back on the new version and finish its trial minute. The admin
# password is read from <env-file> (KEY=value) and never printed or put on
# a command line: curl reads the header from a temporary file.
set -euo pipefail
[[ $# -eq 5 ]] || { echo 'Usage: bash tools/ota-push.sh <https://board> <bundle.mfw> <env-file> <ADMIN_VAR> <ca.crt>' >&2; exit 2; }
base=${1%/}
bundle=$2
env_file=$3
var=$4
ca=$5
[[ -f $bundle ]] || { echo "No bundle $bundle" >&2; exit 1; }
password=$(sed -n "s/^\(export \)\?$var=//p" "$env_file" | head -1 | tr -d '\r' | sed 's/^"\(.*\)"$/\1/')
[[ -n $password ]] || { echo "$var is not set in $env_file" >&2; exit 1; }
headers=$(mktemp)
trap 'rm -f "$headers"' EXIT
chmod 600 "$headers"
printf 'Authorization: Bearer %s\nAccept: application/json\nContent-Type: application/octet-stream\n' "$password" >"$headers"
# Windows curl (schannel) cannot check revocation for the household CA.
revoke=()
curl --help all 2>/dev/null | grep -q -- --ssl-no-revoke && revoke=(--ssl-no-revoke)
# mDNS (.local) is the first thing to fail on a weak link: resolve the name
# once, with retries, and pin that address for the whole session. TLS still
# checks the certificate against the name, so a wrong address cannot pass.
host=${base#https://}
host=${host%%/*}
pin=()
if [[ $host == *.local ]]; then
  for _ in $(seq 1 10); do
    ip=$(ping -n 1 -w 2000 "$host" 2>/dev/null | sed -n 's/^Pinging [^ ]* \[\([0-9.]*\)\].*/\1/p' | head -1)
    [[ -n $ip ]] && break
    sleep 2
  done
  [[ -n ${ip:-} ]] || { echo "Could not resolve $host (mDNS); is the board on the network?" >&2; exit 1; }
  echo "$host is $ip (pinned for this push)"
  pin=(--resolve "$host:443:$ip")
fi
c() { curl -sS "${revoke[@]}" "${pin[@]}" --cacert "$ca" "$@"; }

before=$(c --max-time 30 "$base/api/v1/ota")
echo "Before: $before"
old=$(sed -n 's/.*"version":"\([^"]*\)".*/\1/p' <<<"$before")
echo "Uploading $(stat -c %s "$bundle") bytes to $base ..."
answer=$(c --max-time 600 -H @"$headers" --data-binary @"$bundle" -w '\n%{http_code}' "$base/api/v1/ota")
code=${answer##*$'\n'}
echo "${answer%$'\n'*}"
[[ $code == 200 ]] || { echo "Refused (HTTP $code); the board keeps its running image." >&2; exit 1; }
want=$(sed -n 's/.*"version":"\([^"]*\)".*/\1/p' <<<"${answer%$'\n'*}")
echo "Installed $want; waiting for the restart and the trial minute ..."
# Watch it: away (restarting), the new image on trial, kept, or the old
# image back (a rollback). Every change is printed, so a miss can be read.
away=0
seen_new=0
last=
for _ in $(seq 1 60); do
  sleep 5
  now=$(c --max-time 10 "$base/api/v1/ota" 2>/dev/null || true)
  if [[ -z $now ]]; then
    state=away
    away=1
  elif [[ $now == *"\"version\":\"$want\""* ]]; then
    seen_new=1
    [[ $now == *'"trial":false'* ]] && state=kept || state=trial
  elif [[ -n $old && $now == *"\"version\":\"$old\""* ]]; then
    state=old
  else
    state=other
  fi
  [[ $state == "$last" ]] || echo "  $(date +%H:%M:%S) $state"
  last=$state
  if [[ $state == kept ]]; then
    echo "After: $now"
    echo "Kept: $want is running and committed."
    exit 0
  fi
  if [[ $state == old && ( $away == 1 || $seen_new == 1 ) ]]; then
    echo "After: $now"
    echo "Rolled back: the board restarted and runs $old again; $want was not kept." >&2
    exit 3
  fi
done
echo "The board did not report $want as kept within 5 minutes. If it rolled back it runs the old version; see $base/api/v1/log.txt" >&2
exit 1
