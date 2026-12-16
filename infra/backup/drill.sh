#!/usr/bin/env bash
# Restore drill (T2.7). Owner: qa-devops. Restores a backup (default: the newest) into a fresh,
# empty, throwaway volume and checks checksum + row counts against the backup manifest.
#   infra/backup/drill.sh <age identity file> [staging|production] [backup.tar.age]
set -euo pipefail
[[ $# -ge 1 ]] || { echo "usage: $0 <identity file> [env] [backup.tar.age]" >&2; exit 1; }
IDENTITY=$1 ENV_NAME=${2:-staging}
DIR=${SHIFT_BACKUP_DIR:-$HOME/shift-backups}/$ENV_NAME
FILE=${3:-$( (ls -1 "$DIR"/shift-"$ENV_NAME"-*.tar.age 2>/dev/null || true) | sort | tail -n 1)}
[[ -n $FILE ]] || { echo "no backup found in $DIR" >&2; exit 1; }
VOL=shift-restore-drill-$$
trap 'docker volume rm -f "$VOL" >/dev/null' EXIT
docker volume create "$VOL" >/dev/null
echo "drill: $FILE -> empty volume $VOL"
"$(dirname "$0")/restore.sh" "$FILE" "$IDENTITY" "$VOL"
echo "drill: PASS ($(date -u +%Y-%m-%dT%H:%M:%SZ))"
