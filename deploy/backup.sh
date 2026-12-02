#!/bin/sh
# Dumps the Zenvora database (custom format, compressed) into /backups and
# removes dumps older than BACKUP_KEEP_DAYS. Uses the libpq PG* variables.
#
# Restore into an empty database:
#   pg_restore --clean --if-exists --no-owner -d zenvora /backups/zenvora-YYYYmmdd-HHMMSS.dump
# Copy /backups off the host (object storage) as well: a backup on the same
# disk as the database doesn't survive losing that disk.
set -eu

dir=/backups
keep="${BACKUP_KEEP_DAYS:-14}"
stamp=$(date -u +%Y%m%d-%H%M%S)
target="$dir/zenvora-$stamp.dump"

mkdir -p "$dir"
pg_dump --format=custom --compress=6 --no-owner --file="$target.partial"
mv "$target.partial" "$target"
# A dump that pg_restore can't list is not a backup.
pg_restore --list "$target" > /dev/null
find "$dir" -name 'zenvora-*.dump' -type f -mtime +"$keep" -delete
echo "backup written: $target"
