#!/usr/bin/env bash
# Restore an encrypted backup into a docker volume (T2.7). Owner: qa-devops.
#   infra/backup/restore.sh <backup.tar.age> <age identity file> <volume> [force]
# The target volume must hold no shift.db unless "force". Stop the api container first when
# restoring over a live environment. Verifies checksum and row counts against the backup manifest.
set -euo pipefail
[[ $# -ge 3 ]] || { echo "usage: $0 <backup.tar.age> <identity file> <volume> [force]" >&2; exit 1; }
FILE=$1 IDENTITY=$2 VOLUME=$3 FORCE=${4:-}
IMAGE=shift-tracker/backup:local
HERE=$(cd "$(dirname "$0")" && pwd)
[[ -f $FILE && -f $IDENTITY ]] || { echo "backup or identity file missing" >&2; exit 1; }
docker image inspect "$IMAGE" >/dev/null 2>&1 || docker build -q -t "$IMAGE" "$HERE" >/dev/null
# Root inside a throwaway, network-less container: needed to read the owner's 0600 key file
# and to hand the restored file to the api uid (10001).
docker run --rm -i --network none --read-only --user 0:0 \
  --cap-drop ALL --cap-add DAC_OVERRIDE --cap-add CHOWN --cap-add FOWNER \
  --security-opt no-new-privileges:true --tmpfs /tmp:rw,nosuid,nodev,size=1g \
  -v "$(realpath "$IDENTITY"):/run/age/identity:ro" -v "$VOLUME:/data" \
  "$IMAGE" restore $FORCE < "$FILE"
