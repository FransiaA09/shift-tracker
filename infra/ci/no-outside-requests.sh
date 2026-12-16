#!/usr/bin/env bash
# Static "no outside requests" scan of the built web app (plan, Test strategy).
# Owner: qa-devops. Complements the Playwright network-interception test and the CSP.
#
# Usage: infra/ci/no-outside-requests.sh <dist-dir>
#
# Fails when:
#   1. any file in <dist-dir> names a known analytics, advertising or tracking
#      domain (always, no allow-list can override this), or
#   2. any absolute http(s):// or ws(s):// URL points to a host that is not in
#      infra/ci/allowed-url-hosts.txt.
# The app talks only to its own origin through relative URLs (/api/...), so an
# absolute URL in the bundle is either inert text (an XML namespace) that must
# be allow-listed with a reason, or a defect.
set -euo pipefail

dist="${1:-}"
if [[ -z "$dist" || ! -d "$dist" ]]; then
  echo "no-outside-requests: dist directory '$dist' not found; build first" >&2
  exit 2
fi
if [[ -z "$(find "$dist" -type f -print -quit)" ]]; then
  echo "no-outside-requests: '$dist' is empty" >&2
  exit 2
fi

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
allow_file="$here/allowed-url-hosts.txt"
deny_file="$here/denied-domains.txt"
fail=0

# 1. Known analytics / ad / tracking domains (substring match, case-insensitive).
while IFS= read -r domain; do
  [[ -z "$domain" || "$domain" == \#* ]] && continue
  if hits="$(grep -rIilF -- "$domain" "$dist")"; then
    echo "DENIED domain '$domain' found in:" >&2
    echo "$hits" | sed 's/^/  /' >&2
    fail=1
  fi
done < "$deny_file"

# 2. Absolute URLs to hosts outside the allow-list.
mapfile -t allowed < <(grep -vE '^\s*(#|$)' "$allow_file" | awk '{print tolower($1)}')
is_allowed() {
  local h="$1" a
  for a in "${allowed[@]}"; do
    [[ "$h" == "$a" ]] && return 0
  done
  return 1
}

# -a: also scan binary-looking files (source maps, wasm); -o: only the match.
while IFS= read -r line; do
  file="${line%%:*}"
  url="${line#*:}"
  host="$(printf '%s' "$url" | sed -E 's#^[A-Za-z]+://##; s#[/?\#:"'"'"'`\\) ].*$##' | tr 'A-Z' 'a-z')"
  [[ -z "$host" ]] && continue
  # Template placeholders such as http://${host} are not hosts.
  [[ "$host" == *'$'* || "$host" == *'{'* ]] && continue
  if ! is_allowed "$host"; then
    echo "OUTSIDE host '$host' in $file: $url" >&2
    fail=1
  fi
done < <(grep -raoE '(https?|wss?)://[A-Za-z0-9.$\{\}_-]+[^"'"'"'`[:space:]<>)]*' "$dist" | sort -u)

if [[ "$fail" -ne 0 ]]; then
  echo "no-outside-requests: FAILED" >&2
  exit 1
fi
echo "no-outside-requests: OK ($(find "$dist" -type f | wc -l) files scanned)"
