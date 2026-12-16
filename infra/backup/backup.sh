#!/usr/bin/env bash
# Nightly encrypted backup (T2.7). Owner: qa-devops. Runbook: infra/runbook.md "Backup".
#   infra/backup/backup.sh [staging|production]
# Snapshot of the live database (VACUUM INTO) -> tar -> age (public recipient only) ->
# $SHIFT_BACKUP_DIR/<env>/shift-<env>-<UTC time>.tar.age, keeping the newest $SHIFT_BACKUP_KEEP.
# Overrides: SHIFT_BACKUP_VOLUME (default shift-<env>_data), SHIFT_BACKUP_DIR (~/shift-backups),
#   SHIFT_BACKUP_KEEP (14), SHIFT_BACKUP_RECIPIENT (~/.config/shift-tracker/backup-recipient.txt).
set -euo pipefail
ENV_NAME=${1:-staging}
VOLUME=${SHIFT_BACKUP_VOLUME:-shift-${ENV_NAME}_data}
DIR=${SHIFT_BACKUP_DIR:-$HOME/shift-backups}/$ENV_NAME
KEEP=${SHIFT_BACKUP_KEEP:-14}
RECIPIENT_FILE=${SHIFT_BACKUP_RECIPIENT:-$HOME/.config/shift-tracker/backup-recipient.txt}
IMAGE=shift-tracker/backup:local
HERE=$(cd "$(dirname "$0")" && pwd)

[[ $KEEP =~ ^[1-9][0-9]*$ ]] || { echo "SHIFT_BACKUP_KEEP must be a positive integer" >&2; exit 1; }
RECIPIENT=$(grep -m1 -o 'age1[0-9a-z]*' "$RECIPIENT_FILE") \
  || { echo "no age1... public key in $RECIPIENT_FILE (see runbook)" >&2; exit 1; }
docker volume inspect "$VOLUME" >/dev/null || { echo "volume $VOLUME not found" >&2; exit 1; }
docker image inspect "$IMAGE" >/dev/null 2>&1 || docker build -q -t "$IMAGE" "$HERE" >/dev/null

umask 077
mkdir -p "$DIR"
OUT="$DIR/shift-$ENV_NAME-$(date -u +%Y%m%dT%H%M%SZ).tar.age"
TMP="$OUT.part"
trap 'rm -f "$TMP"' EXIT

docker run --rm --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
  --tmpfs /tmp:rw,nosuid,nodev,size=1g -v "$VOLUME:/data" -e AGE_RECIPIENT="$RECIPIENT" \
  "$IMAGE" backup > "$TMP"
[[ -s $TMP ]] || { echo "empty backup output" >&2; exit 1; }
mv "$TMP" "$OUT"
echo "backup written: $OUT ($(stat -c %s "$OUT") bytes)"

# Rotation: keep the newest $KEEP files (names sort by time).
mapfile -t OLD < <(ls -1 "$DIR"/shift-"$ENV_NAME"-*.tar.age | sort -r | tail -n +"$((KEEP + 1))")
for f in "${OLD[@]}"; do rm -f -- "$f" && echo "rotated out: $f"; done
