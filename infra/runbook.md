# Runbook (staging)

Run from the repo root. Shortcut: `C="docker compose -f infra/compose.staging.yml"`

## Build and run
1. Once: create the env file (git-ignored) with a random origin secret:
   `umask 077; { printf 'SHIFT_API_ORIGIN_SECRET=%s\n' "$(openssl rand -hex 32)"; echo SHIFT_API_LOG_LEVEL=info; } > infra/staging.env`
2. `$C up -d --build` (rebuild after code changes). App: http://127.0.0.1:8180
3. Stop: `$C stop` | Logs: `$C logs -f api` | Status: `$C ps`. Never `$C down -v` (deletes the database).

## Health
`curl -s http://127.0.0.1:8180/api/health` -> `{"status":"ok"}`

## Create the first user / emergency reset (after T1.3)
- `$C exec api shift-api user create` (password asked on the terminal; recovery phrase shown once, keep it off the phone)
- `$C exec api shift-api admin reset-password`
(Command names to confirm against T1.3; rebuild the image after T1.3.)

## Backup (T2.7)
Nightly at 03:30: a consistent snapshot of the live database (`VACUUM INTO`, no downtime), encrypted
with age to a public key, written to `~/shift-backups/<env>/`, newest 14 kept. Scripts: `infra/backup/`.
The private key never stays on this machine, so a stolen laptop or a copied backup folder reveals nothing.

Owner, once per machine:
1. `docker build -t shift-tracker/backup:local infra/backup`
2. Key on a USB stick (not on the laptop):
   `docker run --rm --entrypoint age-keygen shift-tracker/backup:local > /media/$USER/<usb>/shift-backup-key.txt`
   Keep a second copy (print it or a password manager). Lose every copy = backups are unreadable.
3. Public half on the machine:
   `mkdir -p ~/.config/shift-tracker && grep -o 'age1[0-9a-z]*' /media/$USER/<usb>/shift-backup-key.txt > ~/.config/shift-tracker/backup-recipient.txt`
4. `infra/backup/backup.sh staging` (first run by hand), then `infra/backup/install-timer.sh staging`
   and `loginctl enable-linger $USER` (so it runs while logged out). Production: same with `production`.
5. Optional but wise: sync `~/shift-backups` to a cloud drive or second disk (files are encrypted).

Checks: `journalctl --user -u shift-backup-staging -n 20` | `ls -l ~/shift-backups/staging`.
Before every deploy: `infra/backup/backup.sh <env>` by hand.

Restore drill (monthly, USB key plugged in): `infra/backup/drill.sh /media/$USER/<usb>/shift-backup-key.txt staging`
restores the newest backup into a fresh throwaway volume and must print `drill: PASS` (sha256 and row
count per table match the manifest written at backup time).

Real restore: `$C stop api`, then
`infra/backup/restore.sh ~/shift-backups/staging/<file>.tar.age <key file> shift-staging_data force`, then `$C start api`.

## Rollback
`docker tag shift-tracker/api:local shift-tracker/api:prev` (same for web-staging) before a rebuild; roll back with `IMAGE_TAG=prev $C up -d --no-build`.

## Owner setup: Tailscale
1. Sign up at https://login.tailscale.com (free).
2. Admin console > DNS: MagicDNS on, Enable HTTPS. Note the tailnet name (`tailXXXX.ts.net`).
3. Access controls: add `"nodeAttrs": [{"target": ["autogroup:member"], "attr": ["funnel"]}]`.
4. Settings > Keys > Generate auth key (one-off). `cp infra/tailscale.env.example infra/tailscale.env`, paste the key.
5. `$C --profile tunnel up -d`. Machine `st-staging` appears; disable its key expiry.
   The API is then at `https://st-staging.<tailnet>.ts.net/api/...`.

## Owner setup: Vercel
1. New project from the GitHub repo; Root Directory `apps/web`; Install `pnpm install --frozen-lockfile --ignore-scripts`; Build `pnpm build`; Output `dist`; Node 24.
2. Env var `ORIGIN_SECRET` = the value in `infra/staging.env`.
3. `vercel.json`: copy `infra/vercel/vercel.staging.json.template` to `apps/web/vercel.json`, replacing `TAILNET_NAME`. It rewrites `/api/*` to the tunnel with the secret header and no caching.
4. Leave Analytics, Speed Insights and Log Drains off.
5. Check `https://<project>.vercel.app/api/health` on phone and computer.
