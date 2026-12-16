#!/bin/sh
# In-container backup/restore (T2.7). Owner: qa-devops. Called by backup.sh / restore.sh on the host.
#   shift-backup backup           AGE_RECIPIENT=age1...  -> stdout: age(tar{shift.db, manifest.txt})
#   shift-backup restore [force]  identity at /run/age/identity, stdin: the .tar.age file
#                                 -> /data/shift.db (refuses a non-empty target unless "force")
# manifest.txt: sha256 of the snapshot file plus a row count per table.
set -eu
DB=/data/shift.db
W=$(mktemp -d /tmp/shift-backup.XXXXXX)
trap 'rm -f "$W"/* 2>/dev/null; rmdir "$W" 2>/dev/null || true' EXIT
log() { echo "shift-backup: $*" >&2; }
die() { log "ERROR: $*"; exit 1; }

manifest() { # $1 = database file -> manifest text on stdout
  echo "sha256 $(sha256sum "$1" | cut -d' ' -f1)"
  for t in $(sqlite3 "$1" "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name;"); do
    echo "rows $t $(sqlite3 "$1" "SELECT count(*) FROM \"$t\";")"
  done
}
integrity() { [ "$(sqlite3 "$1" 'PRAGMA integrity_check;')" = ok ] || die "integrity_check failed on $1"; }

case "${1:-}" in
backup)
  [ -n "${AGE_RECIPIENT:-}" ] || die "AGE_RECIPIENT not set"
  [ -f "$DB" ] || die "no database at $DB"
  # Online, transactionally consistent copy while the API keeps running.
  sqlite3 -cmd '.timeout 30000' "$DB" "VACUUM INTO '$W/shift.db';"
  integrity "$W/shift.db"
  manifest "$W/shift.db" > "$W/manifest.txt"
  log "snapshot ok: $(head -1 "$W/manifest.txt")"
  tar -C "$W" -cf - shift.db manifest.txt | age -r "$AGE_RECIPIENT"
  ;;
restore)
  [ -r /run/age/identity ] || die "identity not mounted at /run/age/identity"
  if [ -e "$DB" ] && [ "${2:-}" != force ]; then die "$DB exists; target must be empty (or pass force)"; fi
  age -d -i /run/age/identity -o "$W/b.tar" || die "decryption failed (wrong key or damaged file)"
  tar -C "$W" -xf "$W/b.tar" shift.db manifest.txt
  rm -f "$W/b.tar"
  integrity "$W/shift.db"
  cp "$W/shift.db" "$DB.restore-tmp"
  rm -f "$DB-wal" "$DB-shm" "$DB-journal"
  mv -f "$DB.restore-tmp" "$DB"
  # Hand the volume to the api uid (a fresh volume is root-owned).
  chown 10001:10001 /data "$DB" && chmod 0700 /data && chmod 0600 "$DB"
  # Check the file now in the target against the manifest written at backup time.
  manifest "$DB" > "$W/after.txt"
  if cmp -s "$W/manifest.txt" "$W/after.txt"; then
    log "restore verified: checksum and row counts match the backup manifest"
    cat "$W/after.txt"
  else
    log "MISMATCH between backup manifest and restored database:"
    diff "$W/manifest.txt" "$W/after.txt" >&2 || true
    exit 1
  fi
  ;;
*) die "usage: shift-backup backup | restore [force]" ;;
esac
