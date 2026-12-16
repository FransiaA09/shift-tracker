# Request: log API dependencies in docs/DEPS.md

From: backend-engineer. To: conductor (owner of `docs/DEPS.md`). Tasks: T1.1 skeleton (crate `shift-api`) and T1.2 (schema). Date: 2026-12-16.

Please merge the rows below into `docs/DEPS.md`. Evidence labels (rule 4): unless marked otherwise, every fact is **Established** from the crates.io API (`/api/v1/crates/<name>`, `/owners`, `/<version>/dependencies`) and the RustSec advisory database (github.com/rustsec/advisory-db, `crates/<name>/`), read 2026-12-16.

## Rows for docs/DEPS.md (direct dependencies of crates/api)

| Name (exact) | Ecosystem | Version (pinned) | Added by / task | Typosquat check | Maintainers | Publish history | Audit result | Build script / proc-macro / install script | First built in container stage | Date |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| axum | crates.io | `=0.8.9`, default-features off; `http1`, `json`, `tokio` | backend-engineer / T1.1 | Canonical name; repository github.com/tokio-rs/axum; `axum-rs`, `axumm` do not exist (404) | carllerche, davidpdrsn, teams github:tokio-rs:core, github:tokio-rs:axum-release | created 2021-07-22; 0.8.9 2026-04-14 (Darksonn), 0.8.8 2025-12-20, 0.8.7 2025-11-14; ~681 M downloads; MIT | No RustSec entry for axum; `cargo audit`: 0 vulnerabilities | none of its own (pulls hyper, tower, httparse which has a build script) | No: built in the owner's shell under D10 | 2026-12-16 |
| tokio | crates.io | `=1.54.2`; `rt-multi-thread`, `macros`, `net`, `signal` (+ dev: `io-util`, `time`, `sync`) | backend-engineer / T1.1 | Canonical; github.com/tokio-rs/tokio; `tokio-rs` 404; `tokyo` is an unrelated 2019 crate (15 k downloads) | carllerche, Darksonn, team github:tokio-rs:core | created 2016-07-01; 1.54.2, 1.53.4, 1.51.7 all 2026-12-11 (patch releases on three lines); 1.54.1 2026-10-21; ~1.35 B downloads; MIT | RUSTSEC-2026-0384 (patched >= 1.54.1) and RUSTSEC-2026-0386 (patched >= 1.53.3) both fixed in 1.54.2 | proc-macro `tokio-macros` 2.7.2 | No (D10) | 2026-12-16 |
| sqlx | crates.io | `=0.9.1`, default-features off; `sqlite-bundled`, `runtime-tokio`, `migrate` (no `macros`, no `json`, no TLS) | backend-engineer / T1.2 | Canonical; github.com/launchbadge/sqlx; `sqlx-rs`, `sqllx` 404 | abonander, mehcode (same on sqlx-core, sqlx-sqlite) | created 2019-06-06; 0.9.1 2026-11-18, 0.9.0 2026-05-21, 0.8.6 2025-05-19; ~220 M downloads; MIT OR Apache-2.0; MSRV 1.94 | RUSTSEC-2024-0363 affects < 0.8.1 only; `cargo audit`: 0 | sqlx-sqlite depends on libsqlite3-sys (see below). Non-macro query API only, so no proc-macro from sqlx and no `DATABASE_URL` at compile time | No (D10) | 2026-12-16 |
| serde | crates.io | `=1.0.230` via `[workspace.dependencies]` (`std`, `derive`) | backend-engineer / T1.1 | Same pin and checks as rules-engineer's row (one serde per workspace) | dtolnay, team github:serde-rs:publish | 1.0.230 2026-12-08; 1.0.229 yanked | none | proc-macro `serde_derive`; build scripts in serde/serde_core | No (D10) | 2026-12-16 |
| serde_json | crates.io | `=1.0.157` via `[workspace.dependencies]` (`std`) | backend-engineer / T1.1 | Same as rules-engineer's row | dtolnay, team github:serde-rs:publish | 1.0.157 2026-12-07 | RUSTSEC-2026-0649, -0650, -0659 all patched in >= 1.0.157 | build script | No (D10) | 2026-12-16 |
| tracing | crates.io | `=0.1.44`, default-features off; `std` | backend-engineer / T1.1 | Canonical; github.com/tokio-rs/tracing | carllerche, hawkw, team github:tokio-rs:publish-tracing | created 2017-11-27; latest 0.1.45 2026-12-14 (two days old, **not chosen**: Inference, the ADR-0001 practice of preferring a release a few days old; no advisory requires it); 0.1.44 2025-12-18 | RUSTSEC-2023-0078 affects < 0.1.40 only | none (its `attributes` proc-macro is still pulled in through sqlx/tokio) | No (D10) | 2026-12-16 |
| tracing-subscriber | crates.io | `=0.3.23`, default-features off; `fmt`, `std`, `json` (no `ansi`, no `env-filter`) | backend-engineer / T1.1 | Canonical; same repository; `tracingsubscriber`, `tracing-subscribers` 404 | hawkw, davidbarsky, team github:tokio-rs:publish-tracing | created 2019-06-27; latest 0.3.24 2026-12-14 (not chosen, same reason); 0.3.23 2026-03-13 | RUSTSEC-2025-0055 (ANSI injection) patched >= 0.3.20; `ansi` is off anyway (JSON output) | none | No (D10) | 2026-12-16 |

## Notable transitive crate

| Crate | Pulled by | Owners | Notes |
| --- | --- | --- | --- |
| libsqlite3-sys 0.40.0 | sqlx-sqlite (range `>= 0.30.1, < 0.41.0`) | thomcc, gwenn | **Build script compiles the bundled SQLite C source (via `cc`).** Bundles SQLite 3.54.1 (read from the crate's `sqlite3/sqlite3.h`). RUSTSEC-2026-0459 (CVE-2026-119375, WAL page-cache memory exposure) affects 0.6.0–0.38.2; patched >= 0.39.0. The lockfile resolves 0.40.0; the test `connection_settings_and_sqlite_version` fails if the linked SQLite is older than 3.54. Version 0.41.0 (2026-12-10) is outside sqlx's range. |

Other transitive crates with build scripts or proc-macros in the shift-api tree (from `cargo metadata` and `cargo tree`): libc, httparse, parking_lot_core, crossbeam-utils, num-traits, thiserror (+ thiserror-impl), proc-macro2, quote, zmij, icu_normalizer_data, icu_properties_data (via url/idna in sqlx-core), tokio-macros, tracing-attributes, displaydoc, yoke-derive, zerofrom-derive, zerovec-derive. Exact versions are in `Cargo.lock` (159 packages in the shift-api normal+build tree). sqlx-postgres, sqlx-mysql and sqlx-macros appear in `Cargo.lock` only as unused optional packages; `cargo tree -i` confirms they are not in the build.

## Audit evidence (2026-12-16)

- `cargo audit` (0.23.0, 1651 advisories loaded) on the workspace lockfile: no vulnerabilities, exit 0. Run before the first build (D10 mitigation).
- `cargo deny check`: `advisories ok, bans ok, licenses ok, sources ok`. Warnings only: duplicate `hashbrown` (0.16.1 and 0.17.2, both inside sqlx-core) and licence allowances in `deny.toml` not used by any crate.

## Notes for the conductor

- **Deviation (D10, accepted by the owner):** these crates were first built in the owner's shell, not in the container build stage. CI and the image still build with `--locked`.
- `Cargo.lock` (owned by qa-devops) was updated by cargo when `crates/api` joined the workspace; no hand edits.
- For qa-devops (Dockerfile, T1.5): `crates/api/src/db.rs` embeds `migrations/*.sql` with `include_str!`, so the build stage must copy `migrations/` next to `crates/`. The runtime stage needs no migrations folder.
