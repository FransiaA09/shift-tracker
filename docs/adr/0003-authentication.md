# ADR-0003: Authentication, sessions and recovery

- **Status:** Accepted by the owner on 2026-12-16 (gate G0), with the proposed answers to the open questions below.
- **Date:** 2026-12-16
- **Task:** T0.4 (built in T1.3 by backend-engineer)
- **Deciders:** owner (approval), architect (proposal)

Evidence labels (rule 4): **Established** (source cited), **Inference** (reasoning given), **To verify** (check and owner named).

## Context

D6 (`docs/DECISIONS.md`): one user; username and password; Argon2id with a unique salt per password; SHA-256 only for token lookup; AES-256-GCM only for backups. **Recovery at start is a one-time offline recovery phrase only**, with no email and no SMTP. Email recovery may be added later through a gate. An emergency reset from the server console stays documented in the runbook. The plan's security baseline adds: HttpOnly, Secure, SameSite=Strict cookies; a rate limit with a growing delay; re-entering the password for export and password change; sign-out everywhere; and changing the password signs out every other session.

ADR-0002 places the API behind a Vercel rewrite, so the browser sees one origin and the session cookie is first-party (plan, "Access from the phone").

## Decision drivers

1. Nothing readable at rest: no password, phrase or token in the database or logs (CLAUDE.md "Never").
2. No third party in the sign-in path (no-third-party rule; the CSP allows only the app's own origin).
3. Hard to lock the owner out, hard for anyone else to get in.
4. Daily use on an Android phone (D8): the clock must not ask for the password every few minutes.
5. Small dependency surface (rule 6).

## Options considered

### Sign-in mechanism

| Option | Pros | Cons / trade-offs |
| --- | --- | --- |
| **1. Built-in username + password (Argon2id), server-side sessions, recovery phrase** (plan default, D6) | No third party; full control; works over every option in ADR-0002 | We own the security-sensitive code: rate limiting, session handling, recovery. Phishable like any password (Inference) |
| 2. Managed identity provider (Auth0 or similar) | Hardened, managed MFA and recovery | A third party sees every sign-in; redirects to an outside domain break the "own origin only" CSP and the no-third-party rule (Inference); an account and a dependency for one user. The plan already lists `auth0:auth0` as "considered and not used" |
| 3. Passkeys (WebAuthn) | Phishing-resistant; no shared secret on the server; Android supports passkeys (Inference: platform feature; To verify on the owner's phone) | Adds a WebAuthn library; the relying-party ID is tied to the web hostname, so changing the Vercel hostname (ADR-0002) invalidates passkeys (Inference from the WebAuthn origin model); still needs a fallback. **Proposed as a later addition** behind a gate, not for R1 |

### Recovery phrase format

| Option | Pros | Cons / trade-offs |
| --- | --- | --- |
| **A. Crockford base32, 26 characters in groups (for example `7KQ2-…`), 130 bits from the OS CSPRNG** | No wordlist and no extra crate; easy to type; Crockford's alphabet avoids I/L/O/U and maps look-alikes on input (Inference from the alphabet design; To verify at T1.3) | Harder to read aloud or copy by hand than words |
| B. BIP-39-style 12 words (128 bits + checksum) | Words are easy to write down; built-in checksum catches typos | Needs the 2048-word list (a crate such as `bip39` 3.0.0, Established on crates.io, or an embedded list with its licence checked); English words for a Hebrew-only UI; whether a Hebrew list exists is To verify |

## Proposed decision

Option 1 with recovery format A, as below. Every parameter value that is not marked Established is a proposal for the owner to accept at G0.

### Password storage

- **Argon2id** through the RustCrypto `argon2` crate (version per ADR-0001). The OWASP minimum is **m = 19 MiB, t = 2, p = 1** (Established: OWASP Password Storage Cheat Sheet as cited in `docs/plan.md` Sources, opened 2026-12-15; not re-opened for this ADR at the owner's request). OWASP's list of equivalent trade-off configurations is To verify at T1.3.
- **Proposed:** m = 64 MiB, t = 3, p = 1, tuned at T1.3 so that one hash takes about 0.5 s on the owner's computer, and never below the OWASP minimum (Inference: one user signs in rarely, so a slower hash costs nothing and multiplies an attacker's cost).
- A unique random 16-byte salt per hash from the OS CSPRNG. The PHC string (`$argon2id$v=19$m=…,t=…,p=…$salt$hash`) stores the algorithm, parameters and salt with the hash, so parameters can be raised later by rehashing on the next successful sign-in (Inference from the PHC format).
- Passwords are accepted up to a fixed maximum length (proposed 256 bytes) to bound hashing cost. Unicode is normalised (NFC) before hashing (Inference: the same password typed on phone and computer must produce the same bytes).
- No pepper in R1 (Inference: a pepper only helps if the database leaks without the server's secrets. On a single computer they are usually stolen together, and a lost pepper locks the owner out).

### Sessions

- Token: 256 bits from the OS CSPRNG, sent to the browser once. Only `SHA-256(token)` is stored in `session.token_hash`. OWASP requires at least 64 bits of entropy (128 bits for custom IDs) and advises storing "a one-way verifier" when disclosure of the session store is in scope (Established, OWASP Session Management Cheat Sheet). A fast hash suits a random token because it cannot be guessed (plan, "Assumptions"). Lookup by hash; compare in constant time.
- Cookie: `__Host-session`, `HttpOnly`, `Secure`, `SameSite=Strict`, `Path=/`, no `Domain` (Established: OWASP recommends `SameSite=Strict` as preferred, no `Domain`, a restrictive `Path`, and the `__Host-` prefix "for session IDs"). The cookie is set by the API response through the Vercel rewrite. That Vercel passes `Set-Cookie` through unchanged is To verify at T1.5.
- A new token is issued at sign-in, password change and recovery (OWASP: regenerate "after any privilege level change", Established).
- Timeouts, enforced server-side (OWASP, Established): **proposed idle timeout 14 days, absolute 60 days**. This is far longer than OWASP's examples ("15-30 minutes for low risk applications"; Established). Reason (Inference): the app is an installed PWA for clocking shifts on the owner's own phone, and a short timeout would force a password prompt at every clock-in. Compensations: `SameSite=Strict`, sign-out everywhere, re-entering the password for export, password change and recovery-phrase rotation, and a session list showing `last_seen`. **Owner decision** (open question 1).
- CSRF: `SameSite=Strict`, plus every state-changing request must carry `Content-Type: application/json` and a matching `Origin` header (Inference: defence in depth if a browser mishandles SameSite).
- Sign-out everywhere: delete every `session` row for the user. Changing the password and using recovery do this for every session except the one just created.

### Rate limit and growing delay

- The counter is persisted in SQLite so a container restart does not reset it (Inference: `unless-stopped` restarts would otherwise give an attacker fresh attempts).
- Two keys: per account and per client IP. The IP comes from `x-real-ip` only when the origin secret is valid (ADR-0002); otherwise the request is refused before authentication.
- Growing delay, not lockout: after 5 consecutive failures, each further attempt must wait 2^(n−5) seconds, capped at 15 minutes; a success resets the counter. **No permanent lockout** (Inference: a hard lockout would let any stranger lock the only user out).
- The same limiter covers the recovery endpoint. Failures are written to `audit_log` without the submitted value.
- Responses do not reveal whether the username or the password was wrong.

### Recovery phrase (D6)

- Generated at first set-up and after every use: 130 bits from the OS CSPRNG, encoded as 26 Crockford base32 characters in groups. It is **shown once** and the owner is told to store it outside the phone (T6.3).
- Stored only as an Argon2id hash with the same parameters as the password, in `user.recovery_phrase_hash`. The input is normalised (case, separators, look-alike characters) before hashing.
- **Single use:** one transaction (1) verifies the phrase, (2) requires a new password, (3) deletes every session, (4) generates and shows a new phrase and replaces the hash, (5) writes an audit entry. If the transaction fails, nothing changes.
- Rotation without loss: the owner can regenerate the phrase from settings after re-entering the password.
- Never logged; request bodies of authentication endpoints are excluded from any request logging.

### Server-console emergency reset

- A subcommand of the API binary run through `docker exec -it <container> … admin reset-password`. It reads the new password from the terminal with echo off (never from arguments or environment variables, which can end up in shell history and process lists; Inference), deletes every session, rotates the recovery phrase and writes an audit entry.
- Rationale: whoever can run `docker exec` on the owner's computer already controls the data, so this adds no new trust (Inference). Documented in `infra/runbook.md` by qa-devops.

### Email recovery (deferred)

Not built (D6). If added later through a gate: a single-use token of at least 256 bits, stored as SHA-256 with a short expiry (the plan proposes 30 minutes) and rate limited; outbound SMTP with credentials as runtime secrets; the mailbox then becomes a key to the app and needs two-step verification (plan, risk "Mailbox takeover"). The `recovery_token` table in the plan's data model is not needed for R1. The migration may omit it, and adding it later is an additive change (Inference).

## Consequences

- No third party in the sign-in path; the CSP stays "own origin only".
- The owner must keep two secrets outside the phone: the password (in a password manager) and the recovery phrase. If both are lost, only the console reset remains, and it needs access to the computer.
- Long sessions trade a smaller attack window for daily usability. A stolen unlocked phone gives access until "sign out everywhere" is used from the computer (plan threat list).
- backend-engineer must test, at T1.3: a wrong password is rejected and delayed; the delay survives a restart; the phrase works once; a reused or guessed phrase is refused; recovery signs out every other session; the database holds no readable password, phrase or token (`TASKS.md` T1.3 criterion).
- Data-model change against the plan: `user.recovery_email` and the `recovery_token` table become unnecessary in R1 (follows from D6; see the open questions).

## Open questions for the owner

1. Accept long sessions (idle 14 days, absolute 60 days) for the installed app? Shorter alternative: idle 1 day, absolute 14 days.
2. Recovery phrase as 26 base32 characters (proposed) or as 12 English words?
3. Should passkeys be scheduled as a later addition (after G6), or dropped?
4. Confirm that `recovery_email` and `recovery_token` are dropped from the R1 schema (D6), to be added only if email recovery is approved later.

## Sources

- OWASP, Session Management Cheat Sheet (opened 2026-12-16): https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html
- OWASP, Password Storage Cheat Sheet (cited from `docs/plan.md` Sources, opened by the plan author 2026-12-15; not re-opened at the owner's request): https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html
- crates.io API (opened 2026-12-16): https://crates.io/api/v1/crates/argon2, …/sha2, …/getrandom, …/bip39
- `docs/plan.md` ("Architecture and stack", "Data model", "Deployment and security", "Risks"); `docs/DECISIONS.md` (D6, D8)
