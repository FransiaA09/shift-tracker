#!/usr/bin/env bash
# Installs a systemd *user* timer that runs backup.sh nightly at 03:30 local time (T2.7).
#   infra/backup/install-timer.sh [staging|production]
# Persistent=true: a run missed while the machine was off happens at the next boot.
set -euo pipefail
ENV_NAME=${1:-staging}
SCRIPT=$(cd "$(dirname "$0")" && pwd)/backup.sh
U=$HOME/.config/systemd/user
mkdir -p "$U"
cat > "$U/shift-backup-$ENV_NAME.service" <<UNIT
[Unit]
Description=Shift tracker encrypted backup ($ENV_NAME)
After=docker.service

[Service]
Type=oneshot
ExecStart=$SCRIPT $ENV_NAME
UNIT
cat > "$U/shift-backup-$ENV_NAME.timer" <<UNIT
[Unit]
Description=Nightly shift tracker backup ($ENV_NAME)

[Timer]
OnCalendar=*-*-* 03:30:00
Persistent=true
RandomizedDelaySec=10m

[Install]
WantedBy=timers.target
UNIT
systemctl --user daemon-reload
systemctl --user enable --now "shift-backup-$ENV_NAME.timer"
systemctl --user list-timers "shift-backup-$ENV_NAME.timer" --no-pager
echo "Runs when you are logged out only after: loginctl enable-linger $USER"
