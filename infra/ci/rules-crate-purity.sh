#!/usr/bin/env bash
# ADR-0001: crates/rules (package shift-rules) is a pure library: no async runtime,
# no database, no HTTP, no I/O crates in its normal or build dependency tree.
# Owner: qa-devops.
set -euo pipefail

pkg="${1:-shift-rules}"
forbidden='^(tokio|async-std|smol|mio|sqlx|sqlx-core|libsqlite3-sys|rusqlite|axum|hyper|reqwest|tower|tower-http|ureq|isahc|surf)$'

deps="$(cargo tree --locked -p "$pkg" -e normal,build --prefix none --format '{p}' \
  | awk '{print $1}' | sort -u)"

if bad="$(printf '%s\n' "$deps" | grep -E "$forbidden")"; then
  echo "rules-crate-purity: $pkg depends on forbidden crates:" >&2
  printf '  %s\n' $bad >&2
  exit 1
fi
echo "rules-crate-purity: OK ($(printf '%s\n' "$deps" | grep -c .) crates in $pkg tree, none forbidden)"
