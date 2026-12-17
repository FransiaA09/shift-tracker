# shift-tracker

A personal, single-user Hebrew app for clocking shifts and estimating income under Israeli rules.
It shows gross pay per week, month and workplace, and an **estimate** of net income after income
tax, Bituach Leumi and health tax. It is not a payroll system and does not give tax advice.

- Source of truth: `docs/plan.md`. Decisions: `docs/DECISIONS.md`. ADRs: `docs/adr/`.
- Operations (deploy, backup, restore, rollback, secrets): `infra/runbook.md`.
- API contract: `api/openapi.json` (hand-maintained; `crates/api/tests/openapi.rs` checks it against the routes).

## Layout

| Path | What |
| --- | --- |
| `crates/rules/` | Pure Rust rules: hours tiers, gross pay, tax, deductions, annual estimate. No I/O. |
| `crates/rules/params/<year>.json` | Every rate and threshold, with source and verification status. The only place a number may live. |
| `crates/api/` | axum API over SQLite (sqlx), login, shifts, totals, estimate, PDF (Typst), export/import. |
| `migrations/` | sqlx migrations (reversible). |
| `apps/web/` | React + Vite PWA, Hebrew RTL. All UI text in `apps/web/src/he.json`. |
| `tests/golden/` | Hand-checked golden cases for the rules. |
| `infra/` | Docker compose for staging and production, Caddy, Tailscale, Vercel templates, backup scripts. |

## Build and test

Needs the Rust toolchain in `rust-toolchain.toml`, Node 24 with corepack (pnpm), and Docker for staging.

```sh
# Rust (use few jobs: Typst is heavy; on 15 GB RAM a full parallel build can run out of memory)
export CARGO_BUILD_JOBS=2
cargo fmt --check
cargo clippy --locked -- -D warnings
cargo test --locked
cargo audit && cargo deny check

# Web
cd apps/web
pnpm install --ignore-scripts
pnpm lint && pnpm typecheck && pnpm test && pnpm build
```

Run locally: `docker compose -f infra/compose.staging.yml up -d --build`, then open http://127.0.0.1:8180.
First user: `docker compose -f infra/compose.staging.yml exec api shift-api user create <username>`.
Deploying to production: `infra/deploy.sh production` (see `infra/runbook.md`).

## Invariants

Money in integer agorot; durations in integer minutes; instants stored in UTC and shown in
Asia/Jerusalem; at most one open shift. Net figures are always labelled as an estimate.

## Yearly update (every January)

The app keeps using the last year's values for a new year until a new parameter file exists, so
January figures are close but not exact until this is done.

1. **Parameters.** Copy `crates/rules/params/2026.json` to `<year>.json`, set `meta.year` and
   `meta.version`, and update each entry from primary sources (Israel Tax Authority, Bituach Leumi,
   Ministry of Labor, Kol Zchut): tax brackets, credit point value, surtax threshold, BL and health
   tax thresholds and rates, minimum wage, travel cap. Each verified entry needs `source_url`,
   `source_type: primary`, `verified_at` and `effective_from`; anything not confirmed stays
   `to_verify` (the app flags totals that use it). The `il-payroll-rules` skill describes the rules.
2. **Loader.** `crates/rules/src/params.rs` embeds the file with `include_str!` (today only
   `params_2026`); add the new year and make the API pick the file by the date of the period
   (`crates/api/src/minimum_wage.rs::params`, `crates/api/src/estimate.rs`).
3. **Holidays.** `crates/api/src/holidays.rs` holds a static table for 2026–2027
   (`COVERED_YEARS`). Add the next year from a Hebrew calendar source before it starts.
4. **Tests.** Add a golden case for the new year in `tests/golden/`, checked by hand; run
   `cargo test -p shift-rules --locked` and the API tests with `-j 2`.
5. **Credit points.** Enter the year's credit points in the app under Settings → פרופיל מס.
6. Commit, deploy to staging, check one month, then `infra/deploy.sh production`.
