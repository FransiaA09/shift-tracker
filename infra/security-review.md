# Security review (T5.3), 2026-12-17

Owner: qa-devops. Scope is light (D14): this is a private app for one user, so findings are
triaged for that context. Nothing was compiled for this review (no cargo build, test or clippy:
the machine runs out of memory on Typst). Everything below comes from reading the code and running
the audit tools.

## Threat model (short)

- **Assets:** shift and income data, the tax profile, the password and recovery phrase hashes, the
  session cookie, and the backups.
- **Entry points:** the public Vercel URL (`/api/*` is rewritten to the Tailscale Funnel), the Funnel
  hostname itself (it points straight at the API, so the origin secret is the only gate), the
  installed PWA on the owner's phone, and the host machine (Docker volume, backup directory).
- **Attackers that matter:** anonymous internet callers (password guessing, lockout, calling the
  tunnel directly), a malicious web page the owner visits (CSRF), and someone who picks up an
  unlocked device or steals a backup file. Out of scope: anyone with root on the host, and a
  compromised Vercel or Tailscale account.

## Tool results (Established; commands run on 2026-12-17)

| Command | Result |
| --- | --- |
| `cargo audit` | exit 0. 413 crates. 0 vulnerabilities. 6 "unmaintained" warnings, all allowed and all from the Typst tree: bincode, paste, rustybuzz, ttf-parser, unsafe-libyaml, yaml-rust. The quick-xml ignores (RUSTSEC-2026-0194/0195) are documented in `docs/requests/deps-backend-engineer-t4.3-typst.md`. |
| `cargo deny check` | `advisories ok, bans ok, licenses ok, sources ok`. The only warnings are unused license allowances (ISC, MPL-2.0). |
| `pnpm audit --prod` (apps/web) | `No known vulnerabilities found` |
| Secret scan | gitleaks is not installed. Instead, `git grep` on the tree and `git log --all -p` across history for private-key headers, `AGE-SECRET-KEY-1…`, `tskey-auth-…`, AWS/GitHub/Slack tokens and filled `SHIFT_API_ORIGIN_SECRET=` values. The only match is the placeholder `TS_AUTHKEY=tskey-auth-replace-me` in `infra/tailscale.env.example`. `infra/staging.env` is git-ignored (`.gitignore:29`) and has mode 0600. |
| Built bundle URLs (`apps/web/dist/assets/*.js`) | The only URLs are XML namespace strings (w3.org) and the `react.dev/errors` message text. Neither causes a request. |

## Findings

Count: critical 0, high 0, medium 2 (one mitigated in this change), low 4, info 3.

### M1 (medium): one global failure counter lets any caller lock the owner out of sign-in and recovery
- **Where:** `crates/api/src/auth/limit.rs:1-6` (design) and `:557-565`; `crates/api/src/auth/handlers.rs:303-304` (login) and `:458-459` (recover).
- **Scenario:** Anyone who knows the public Vercel URL can send 6 wrong logins, and then one more every ≤15 minutes. The counter is shared by everyone, so the owner gets `429` on both login and recovery for as long as this goes on. Sessions that already exist keep working, so a new phone, a cleared browser or an expired session means no access. Every call also holds `auth_gate` for one Argon2 verify, so all sign-in attempts are handled one at a time.
- **Fix (pick one, cheapest first):**
  1. Key the limiter by client address only when the origin secret is enabled and matched. Vercel and Caddy set `x-real-ip` / `x-forwarded-for` themselves, and the matched secret proves the request came through them. Keep the global counter as a backstop with a much higher threshold, for example 50.
     *To verify:* that Vercel overwrites `x-real-ip` (instead of passing on a client-supplied value) for external rewrites. If it does not, use the right-most `x-forwarded-for` entry.
  2. Or count only failures for the username that exists, so random usernames never lock the real account. This makes it visible whether a username exists, which is acceptable for a single user.
- If key 1 is chosen, update `origin.rs:13-14` and ADR-0002 item 6.

### M2 (medium, mitigated in this change): production could start without the origin secret
- **Where:** `crates/api/src/config.rs:108-121` (no secret means no check, by design for local development); `infra/tailscale/serve-production.json` (the Funnel proxies straight to `api:8080`).
- **Scenario:** If `infra/production.env` loses the `SHIFT_API_ORIGIN_SECRET` line (commented out or deleted), the API logs a warning and accepts every caller on the Funnel hostname. The session check is then the only protection left, and the hostname can be found in certificate-transparency logs.
- **Done (qa-devops path):** `infra/deploy.sh` now refuses a production deploy unless the env file sets `SHIFT_API_ORIGIN_SECRET` to at least 32 bytes. The value is never printed.
- **Optional code fix:** add `SHIFT_API_REQUIRE_ORIGIN_SECRET=1` (set in `production.env.example`). With it set, the API refuses to start when no secret is configured.

### L1 (low): a wrong current password on change-password is not rate-limited
- **Where:** `crates/api/src/auth/handlers.rs:412-414`.
- **Scenario:** Someone who stole the cookie can guess the current password without limit, at about one Argon2 verify per request. Knowing the password lets them survive the owner's "sign out everywhere".
- **Fix:** before the verify call `check_limit(&state)?`, and on a mismatch call `record_failure(&state, now, "change_password_failure")`.

### L2 (low): CSRF protection relies on SameSite=Strict alone for requests with no body
- **Where:** `crates/api/src/auth/handlers.rs:240-259` (`require_session`); routes in `crates/api/src/routes.rs:29-91`.
- **Scenario:** Requests with a JSON body are safe, because `ApiJson` requires `application/json`, which a cross-site form cannot send without a CORS preflight, and the API has no CORS. Body-less `POST` and `DELETE` requests (logout, logout-all, archive, unarchive, delete shift/bonus/rate/mark) are protected only by the cookie's `SameSite=Strict`. That holds for `*.vercel.app` (it is on the Public Suffix List). With a custom domain, a compromised sibling subdomain counts as the same site.
- **Fix (a few lines):** in `require_session`, for methods other than GET/HEAD, refuse with 403 when `Sec-Fetch-Site` is present and is not `same-origin` or `none`.

### L3 (low): import accepts a 64 MiB body and parses it all into `serde_json::Value`
- **Where:** `crates/api/src/routes.rs:19,89`; `crates/api/src/export.rs:191-194`.
- **Scenario:** Only a signed-in caller can do this. A 64 MiB JSON parsed into `Value` takes several hundred MB of memory and can push the container (or the host, which has 15 GB and also builds Rust) into an OOM kill.
- **Fix:** lower `IMPORT_MAX_BYTES` to 16 MiB. Many years of one person's shifts are well under 5 MB.

### L4 (low, fixed in this change): Vercel headers lacked HSTS, COOP and CORP
- **Where:** `infra/vercel/vercel.{production,staging}.json.template`.
- **Scenario:** If the app moves to a custom domain, there is no HSTS. A first visit over plain http on a hostile network could then be downgraded. COOP and CORP were set in Caddy but not on Vercel.
- **Done:** added `Strict-Transport-Security: max-age=63072000`, `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Resource-Policy: same-origin` to both templates. (*Established* that Vercel sends HSTS for `*.vercel.app`; the header now covers custom domains too.)

### I1 (info): sign-out does not clear the offline queue or preferences on the device
`apps/web` keeps queued shifts in IndexedDB and preferences in localStorage after logout. This matters only on a shared device. Optionally, clear the IndexedDB queue on an explicit sign-out once the queue is empty.

### I2 (info): the parameter check in deploy only warns
`infra/deploy.sh:26-49` lists unverified tax parameters but still deploys (owner decision D14). The app shows an "unverified" banner. This is recorded here because it differs from the qa-devops limit "never deploy with unverified parameters". The owner's decision applies.

### I3 (info): `has_cookie` uses a substring match
`crates/api/src/auth/token.rs:103-109`. It only decides whether the 401 response also clears the cookie. No security effect.

## Checked and fine (Established, from reading the code)
- **Auth**
  - Passwords and phrases are hashed with Argon2id at the crate defaults (19 MiB, t=2), with a unique salt.
  - An unknown username or missing phrase is verified against a dummy hash, so timing does not reveal it.
  - Input length caps bound the hashing cost.
  - The session token is 256 bits from the OS CSPRNG. Only its SHA-256 is stored, and `Debug` redacts it.
  - The cookie is `__Host-session; HttpOnly; Secure; SameSite=Strict; Path=/`.
  - Sessions expire after 14 days idle and 60 days absolute.
  - Logout-all deletes every session. Change-password signs out the other sessions.
  - Recovery is one-time: a compare-and-swap on the old phrase hash replaces the phrase in the same transaction, deletes all sessions and issues a new 130-bit phrase.
- **Origin secret:** only SHA-256 digests are kept, the comparison is constant-time, every configured secret is checked, the response is an empty 404, and the check runs before any route (health included). The container health check sends the secret.
- **SQL:** all values are bound parameters. Dynamic SQL in `export.rs` uses only the static `TABLES` names and column names read from `pragma_table_info`. Import rejects unknown tables and columns.
- **PDF:** user text reaches Typst only as data through `json("data.json")`. The `World` denies every other file, there is no `eval`, and no clock. The work runs on the blocking pool.
- **CSV:** cells that start with `= + - @ \t \r` get a `'` prefix, and RFC 4180 quoting is applied.
- **Errors:** responses carry fixed codes and messages. Serde rejections are never echoed. There is no request-tracing layer, so URLs, cookies and bodies are not logged. Database errors are logged without bound values.
- **Web:**
  - The CSP is strict (`'self'` only, `object-src 'none'`, `frame-ancestors 'none'`) in the built HTML, in Caddy and on Vercel.
  - There are no third-party scripts.
  - The service worker never caches `/api/*`.
  - `/api/*` is sent with `Cache-Control: no-store` in Caddy and Vercel, Vercel rewrite caching is off, and export and PDF responses are `no-store`.
- **Infra:**
  - Base images are pinned by digest.
  - The API runtime runs as uid 10001 on debian-slim with no added packages.
  - Containers run with `read_only`, `cap_drop: ALL` and `no-new-privileges`, with tmpfs `noexec`. The backend network is `internal` and the port is bound to 127.0.0.1.
  - Backups are encrypted with age to a public recipient only (the key stays offline), written under `umask 077`.
  - Env files are git-ignored.
