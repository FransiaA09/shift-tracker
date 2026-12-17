# Runbook (staging and production)

Run from the repo root. Shortcut: `C="docker compose -f infra/compose.staging.yml"`

## Build and run
1. Once: create the env file (git-ignored) with a random origin secret:
   `umask 077; { printf 'SHIFT_API_ORIGIN_SECRET=%s\n' "$(openssl rand -hex 32)"; echo SHIFT_API_LOG_LEVEL=info; } > infra/staging.env`
2. `$C up -d --build` (rebuild after code changes). App: http://127.0.0.1:8180
3. Stop: `$C stop` | Logs: `$C logs -f api` | Status: `$C ps`. Never `$C down -v` (deletes the database).

## Health
`curl -s http://127.0.0.1:8180/api/health` -> `{"status":"ok"}`

## Origin secret (ADR-0002)
- The API refuses every request (404, empty body) whose `x-origin-secret` header does not match
  `SHIFT_API_ORIGIN_SECRET` (at least 32 characters). Unset = no check (local `cargo run` only;
  the API logs a warning). Startup log shows `origin-secret check on` when set.
- Who adds it: Caddy in the web container (staging and the production local front) and the Vercel
  rewrite (`ORIGIN_SECRET`). The browser never sees it. Same value in the env file and in Vercel.
- Check: `curl -s http://127.0.0.1:8180/api/health` → `{"status":"ok"}` (through Caddy).
  A direct call to the api container or the ts.net address without the header → 404.
- Rotation without downtime:
  1. Put the old value in `SHIFT_API_ORIGIN_SECRET_PREVIOUS`, a new one in
     `SHIFT_API_ORIGIN_SECRET` (`openssl rand -hex 32`), then `$C up -d` (api and web restart).
  2. Set the new value as `ORIGIN_SECRET` in Vercel and redeploy.
  3. Remove `SHIFT_API_ORIGIN_SECRET_PREVIOUS` and `$C up -d` again.
- `SHIFT_API_ORIGIN_SECRET_PREVIOUS` alone (without the current one) is a startup error.

## Create the first user / emergency reset (after T1.3)
- `$C exec api shift-api user create <username>` (password asked on the terminal; recovery phrase shown once, keep it off the phone)
- `$C exec api shift-api user reset-password`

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

## Production deploy (T2.9)
Stack: `infra/compose.production.yml`, project `shift-production`, volume `shift-production_data`,
local port http://127.0.0.1:8280, tunnel machine `st-prod`. Never `docker compose ... down -v` on it.

Once: `cp infra/production.env.example infra/production.env` and put a NEW origin secret in it
(same command as staging step 1, different value).

Deploy: commit first, then `infra/deploy.sh production` (staging: `infra/deploy.sh staging`). The script:
refuses a dirty tree and lists (warning only) any parameter in `crates/rules/params/` that is not `verified`;
takes an encrypted backup (skipped with a WARNING until the backup key is set up); builds the images
from the commit (`git archive`, local edits never enter) tagged with the short SHA; starts them and
waits for `/api/health`; on failure rolls back to the previous tag by itself. Deployed tags are
listed in `~/.local/state/shift-tracker/shift-production.deploys`.

Checklist (every deploy):
- [ ] Changes committed; tests of what changed pass (CI green once the repo runs CI).
- [ ] Deployed to staging first and tried there.
- [ ] Backup line printed by the script ("backup written: ..."), not "backup SKIPPED".
- [ ] "health OK ... tag <sha>" printed.
- [ ] Login works on the phone (through Vercel).
- [ ] Totals screen loads and shows the expected month.

First production start, once: `docker compose -p shift-production exec api shift-api user create <username>`
(password typed on the terminal; write the recovery phrase on paper). Then the tunnel:
`cp infra/tailscale.env.example infra/tailscale-production.env` (new one-off key), and
`IMAGE_TAG=<current tag> docker compose -f infra/compose.production.yml --profile tunnel up -d tunnel`.
Vercel production project: as staging, with `infra/vercel/vercel.production.json.template` and the
production `ORIGIN_SECRET`.

## Rollback
- Automatic: `deploy.sh` returns to the previous tag when the new one is not healthy.
- Manual: `infra/rollback.sh production` (previous tag) or `infra/rollback.sh production <tag>`
  (`docker image ls shift-tracker/api` lists the tags). Takes a backup first, no rebuild.
- If the bad release added a database migration, the old image refuses the newer schema
  (inference from sqlx's default; not tried yet). Then: `docker compose -p shift-production stop api`,
  `infra/backup/restore.sh <backup taken just before that deploy> <key file> shift-production_data force`,
  then `infra/rollback.sh production <old tag>`.
- Rehearsed 2026-12-16 on a throwaway project: deploy A, deploy B, rollback to A, and a broken
  tag rolled back automatically; health OK each step.

## Still needed from the owner
1. Tailscale account (steps above) and a one-off auth key for `st-prod`.
2. Vercel account and production project (`ORIGIN_SECRET` = value in `infra/production.env`).
3. Backup key on a USB stick + `~/.config/shift-tracker/backup-recipient.txt` (section "Backup"),
   then `infra/backup/install-timer.sh production`.
4. Create the production user (above) and keep the recovery phrase on paper.
5. Six parameters are not `verified` yet; `deploy.sh production` lists them as a warning and the
   app flags any total that uses one (light process, D14). Verify them at the yearly params review.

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

## End-to-end suite (T5.1)
The app has one user per database, so the suite runs against its own stack: the staging images
(no rebuild) under another compose project, port 8181, own volume `shift-e2e_data`.
1. Start (after a staging rebuild, the images are current): `IMAGE_TAG=local STAGING_PORT=8181 docker compose -p shift-e2e -f infra/compose.staging.yml up -d --no-build`
2. Once per fresh volume, create the user `e2e` with a random password kept only in the git-ignored
   `tests/e2e/.env` (`E2E_USERNAME=e2e`, `E2E_PASSWORD=...`). `shift-api` reads the password from
   `/dev/tty`, so feed it through a pseudo-terminal:
   `( sleep 3; printf '%s\n' "$PW"; sleep 2; printf '%s\n' "$PW"; sleep 15 ) | script -qec "docker compose -p shift-e2e -f infra/compose.staging.yml exec api shift-api user create e2e" /dev/null > /dev/null`
3. Run: `cd tests/e2e && pnpm install --ignore-scripts --frozen-lockfile && pnpm test` (projects `phone`
   = Pixel 7, `desktop`; he-IL, Asia/Jerusalem). Another stack: `BASE_URL=http://127.0.0.1:8180 E2E_PASSWORD=... pnpm test`.
   Playwright 1.64.1 uses the cached Chromium 1248 in `~/.cache/ms-playwright` (no download).
4. Tests create uniquely named workplaces and delete or archive what they create; reruns are safe.
   Every page is also checked to make no request outside its own origin.
