#!/bin/bash
# Container health check for shift-api (Dockerfile HEALTHCHECK). Owner: qa-devops.
# Uses bash's /dev/tcp so the runtime image needs no curl or wget.
# Healthy only on "HTTP/1.x 200" from GET /api/health, which answers 200 only when SQLite answers.
# The origin secret, if configured, is sent over loopback only and never printed.
set -uo pipefail

port="${SHIFT_API_BIND##*:}"
port="${port:-8080}"

exec 3<>"/dev/tcp/127.0.0.1/${port}" || exit 1
{
  printf 'GET /api/health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n'
  if [[ -n "${SHIFT_API_ORIGIN_SECRET:-}" ]]; then
    printf 'x-origin-secret: %s\r\n' "$SHIFT_API_ORIGIN_SECRET"
  fi
  printf '\r\n'
} >&3

IFS= read -r -t 4 status_line <&3 || exit 1
exec 3<&-
[[ "$status_line" =~ ^HTTP/1\.[01]\ 200 ]] || exit 1
exit 0
