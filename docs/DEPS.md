# Dependency log (rule 6)

Every crate, npm package, container base image and CI action is logged here before it is used.

| Name (exact) | Ecosystem | Version (pinned) | Added by / task | Typosquat check | Maintainers | Publish history | Audit result | Build script / proc-macro / install script | First built in container stage | Date |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |


## Phase 1 vetting records (merged by the conductor on 2026-12-16 from docs/requests/)

### From `deps-qa-devops.md`

### Request: add qa-devops tools and CI actions to docs/DEPS.md (T1.1)

- **From:** qa-devops
- **To:** conductor (owner of `docs/DEPS.md`)
- **Date:** 2026-12-16
- **Action:** merge the rows below into the table in `docs/DEPS.md`.

Evidence labels (rule 4): metadata below is **Established** from the crates.io API
(`/api/v1/crates/<name>` and `/owners`) and the GitHub API (`gh api`, read-only), queried 2026-12-16.

#### Rows for docs/DEPS.md

| Name (exact) | Ecosystem | Version (pinned) | Added by / task | Typosquat check | Maintainers | Publish history | Audit result | Build script / proc-macro / install script | First built in container stage | Date |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| cargo-audit | crates.io (dev tool, not linked) | 0.23.0 | qa-devops / T1.1 | Exact name; crates.io search for "cargo-audit" shows it as the only match of that name (17.0 M downloads); nearest names (`cargo-auditable`, `periodic-audit`) are different projects | owners: alex, tarcieri, djc, Shnatsel, team `github:rustsec:working-group`; repository github.com/rustsec/rustsec | created 2017-02-07; 0.23.0 2026-11-10 (by djc), 0.22.2 2026-06-05, 0.22.1 2026-02-04, 0.22.0 2025-11-07; none yanked in the last 8; licence Apache-2.0 OR MIT; MSRV 1.88 | Installed with `cargo install --locked`; its own lockfile used. `cargo audit` on our workspace: see T1.1 report | Its dependency tree has build scripts (compiled locally, D10 deviation accepted by the owner) | No: installed in the owner's shell under D10; CI installs it on the GitHub runner | 2026-12-16 |
| cargo-deny | crates.io (dev tool, not linked) | 0.22.3 | qa-devops / T1.1 | Exact name; crates.io search for "cargo-deny" shows it as the only match of that name (8.9 M downloads) | owner: embark-studios; repository github.com/EmbarkStudios/cargo-deny | created 2019-05-13; 0.22.3 2026-12-03, 0.22.2 2026-11-27, 0.22.1 2026-11-24, 0.22.0 2026-11-19, 0.21.0 2026-11-16, 0.20.x 2026-07-09; all by embark-studios; licence MIT OR Apache-2.0; MSRV 1.95.0 | Installed with `cargo install --locked` | Its dependency tree has build scripts (compiled locally, D10) | No (D10), as above | 2026-12-16 |
| actions/checkout | GitHub Action | v7.0.1 = `3d3c42e5aac5ba805825da76410c181273ba90b1` | qa-devops / T1.1 | Official `actions` org | GitHub | release 2026-07-20; tag resolves to a lightweight-tag commit dated 2026-07-17, GitHub signature verified=true; runtime node24 | n/a | JavaScript action (dist bundle) | n/a (runs on the CI runner) | 2026-12-16 |
| actions/setup-node | GitHub Action | v7.2.0 = `8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce` | qa-devops / T1.1 | Official `actions` org | GitHub | release 2026-12-02; commit dated 2026-12-02, verified=true; runtime node24 | n/a | JavaScript action | n/a | 2026-12-16 |
| actions/cache | GitHub Action | v6.1.0 = `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` | qa-devops / T1.1 | Official `actions` org | GitHub | release 2026-06-26; commit dated 2026-06-23, verified=true; runtime node24 | n/a | JavaScript action | n/a | 2026-12-16 |
| gitleaks (binary) | GitHub release asset | 8.30.1, `gitleaks_8.30.1_linux_x64.tar.gz`, sha256 `551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb` | qa-devops / T1.1 | Official repository github.com/gitleaks/gitleaks | gitleaks project | release v8.30.1 2026-03-21 (tag commit 83d9cd68, commit not GPG-signed: verified=false); previous 8.30.0 2025-11-26 | Checksum in the release's `checksums.txt` equals the digest GitHub records for the asset, and equals `sha256sum` of the downloaded file | Prebuilt Go binary, downloaded and checksum-verified in CI; not installed locally | n/a (CI runner only) | 2026-12-16 |
| Node.js | runtime (CI) | 24.20.0 | qa-devops / T1.1 | via actions/setup-node | Node.js project | matches the owner's local node v24.20.0 | n/a | Node 24 still ships corepack (Inference: corepack was unbundled from Node 25+; **To verify** if Node is ever upgraded past 24) | n/a | 2026-12-16 |

#### Notes

- **Not used on purpose:** `dtolnay/rust-toolchain`, `Swatinem/rust-cache`, `taiki-e/install-action`,
  `gitleaks/gitleaks-action`, `pnpm/action-setup`. Fewer third-party actions: the toolchain comes
  from `rustup toolchain install` reading `rust-toolchain.toml`, pnpm from corepack and the
  `packageManager` field, gitleaks from a checksum-verified release asset (Inference: smaller
  supply-chain surface than extra actions).
- **Side effect to record:** while checking local tools, `pnpm --version` outside `apps/web` made
  corepack download pnpm 12.29.0 into corepack's cache in the owner's home folder. No project file changed.

### From `deps-rules-engineer.md`

### Request: log rules-engine dependencies in docs/DEPS.md

From: rules-engineer. To: conductor (owner of `docs/DEPS.md`). Task: T1.1 (crate `shift-rules`). Date: 2026-12-16.

Please merge the rows below into `docs/DEPS.md`. Data was read from the crates.io API (`/api/v1/crates/<name>`, `/owners`, `/versions`, `/<version>/dependencies`), the GitHub release notes of serde-rs/serde and serde-rs/json, and the RustSec advisory database (github.com/rustsec/advisory-db, `crates/<name>/`) on 2026-12-16.

#### Direct dependencies of crates/rules

| Crate | Pin | Features | Purpose | Owners (crates.io) | First published | Downloads | Advisories |
| --- | --- | --- | --- | --- | --- | --- | --- |
| serde | `=1.0.230` (2026-12-08) | `std`, `derive` (default-features off) | Typed model of `params/<year>.json` | dtolnay, team github:serde-rs:publish | 2014-12-05 | ~1.94 billion | None in RustSec (no `crates/serde` directory) |
| serde_json | `=1.0.157` (2026-12-07) | `std` (default-features off) | Parse the params JSON text (pure, from `&str`) | dtolnay, team github:serde-rs:publish | 2015-08-07 | ~1.85 billion | RUSTSEC-2026-0649, -0650, -0659: all patched in `>= 1.0.157`, so 1.0.157 is the minimum safe version |

#### Transitive crates introduced

| Crate | Pulled by | Owners | First published | Downloads | RustSec |
| --- | --- | --- | --- | --- | --- |
| serde_core 1.0.230 | serde, serde_json | dtolnay, github:serde-rs:publish | 2025-09-13 | ~1.07 billion | none |
| serde_derive 1.0.230 (proc-macro) | serde `derive` | dtolnay, github:serde-rs:publish | 2016-08-29 | ~1.85 billion | none |
| proc-macro2, quote, syn 3, unicode-ident | serde_derive | dtolnay | 2016-2021 | 1.9-3.5 billion each | not checked individually (To verify with `cargo audit`) |
| itoa | serde_json | dtolnay | 2016-06-25 | ~1.88 billion | none |
| memchr | serde_json | BurntSushi | 2015-06-11 | ~1.99 billion | none |
| zmij | serde_json >= 1.0.154 (replaces ryu) | dtolnay | 2025-12-18 | ~0.88 billion | not checked (To verify with `cargo audit`) |

Exact transitive versions are recorded in `Cargo.lock`.

#### Vetting notes (rule 4 labels)

- **Established** (crates.io API): the names `serde` and `serde_json` are the canonical crates; repository links point to github.com/serde-rs/serde and github.com/serde-rs/json. Typosquat check: `serd`, `serdejson`, `serde_jsn` do not exist (404); `serde-json` resolves to the same crate as `serde_json` (crates.io treats `-` and `_` as equal), same owners and repository.
- **Established** (crates.io versions list): serde 1.0.229 (2026-07-18, "Update to syn 3") is **yanked**; 1.0.230 was published 2026-12-08, eight days ago.
- **Decision change during the task**: I first pinned serde `=1.0.228` (14 months old, syn 2 line, no advisory). crates/api (backend-engineer) pins `serde =1.0.230`, and Cargo resolves only one exact-pinned serde per workspace, so the build failed with a version conflict. I aligned crates/rules to `=1.0.230`. Trade-off (Inference): 1.0.230 is 8 days old and its serde_derive requires `syn ^3`; the yanked 1.0.229 was the first release on syn 3, and the reason for that yank is **To verify** (not stated in the release notes). The 1.0.230 changes themselves (remove an attribute on inherent impls; rust-version sync) do not affect this crate.
- **Proposal for the conductor**: list serde and serde_json once in `[workspace.dependencies]` (qa-devops owns the root Cargo.toml) so both crates share one pin by construction.
- **Established** (RustSec): serde_json versions before 1.0.157 are affected by RUSTSEC-2026-0649 (RawValue from Map skips validation), RUSTSEC-2026-0650 (stack overflow via nested RawValue, denial of service) and RUSTSEC-2026-0659 (bool map keys, undefined behaviour; patched 1.0.156). This crate uses neither RawValue nor bool map keys, but parses `Value`; the pin is the patched release.
- **Inference**: serde_json 1.0.157 is one day younger than 1.0.155 and 1.0.156 (rapid security releases); it is a fix release from the same maintainer, so the short soak time is accepted.
- **Inference**: serde_json >= 1.0.154 depends on `zmij` (float formatting, dtolnay, first published 2025-12-18) instead of `ryu`. It is a new crate in the tree, but from the same maintainer and very widely downloaded.
- **To verify**: `cargo audit` and `cargo deny check` are not installed on this machine (D10 mitigation requires both before every new crate). qa-devops should run them once installed and attach the output.
- **D10 deviation (accepted by the owner)**: serde_derive and its proc-macro dependencies were built on the owner's machine, not first in a container.

### From `deps-backend-engineer.md`

### Request: log API dependencies in docs/DEPS.md

From: backend-engineer. To: conductor (owner of `docs/DEPS.md`). Tasks: T1.1 skeleton (crate `shift-api`) and T1.2 (schema). Date: 2026-12-16.

Please merge the rows below into `docs/DEPS.md`. Evidence labels (rule 4): unless marked otherwise, every fact is **Established** from the crates.io API (`/api/v1/crates/<name>`, `/owners`, `/<version>/dependencies`) and the RustSec advisory database (github.com/rustsec/advisory-db, `crates/<name>/`), read 2026-12-16.

#### Rows for docs/DEPS.md (direct dependencies of crates/api)

| Name (exact) | Ecosystem | Version (pinned) | Added by / task | Typosquat check | Maintainers | Publish history | Audit result | Build script / proc-macro / install script | First built in container stage | Date |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| axum | crates.io | `=0.8.9`, default-features off; `http1`, `json`, `tokio` | backend-engineer / T1.1 | Canonical name; repository github.com/tokio-rs/axum; `axum-rs`, `axumm` do not exist (404) | carllerche, davidpdrsn, teams github:tokio-rs:core, github:tokio-rs:axum-release | created 2021-07-22; 0.8.9 2026-04-14 (Darksonn), 0.8.8 2025-12-20, 0.8.7 2025-11-14; ~681 M downloads; MIT | No RustSec entry for axum; `cargo audit`: 0 vulnerabilities | none of its own (pulls hyper, tower, httparse which has a build script) | No: built in the owner's shell under D10 | 2026-12-16 |
| tokio | crates.io | `=1.54.2`; `rt-multi-thread`, `macros`, `net`, `signal` (+ dev: `io-util`, `time`, `sync`) | backend-engineer / T1.1 | Canonical; github.com/tokio-rs/tokio; `tokio-rs` 404; `tokyo` is an unrelated 2019 crate (15 k downloads) | carllerche, Darksonn, team github:tokio-rs:core | created 2016-07-01; 1.54.2, 1.53.4, 1.51.7 all 2026-12-11 (patch releases on three lines); 1.54.1 2026-10-21; ~1.35 B downloads; MIT | RUSTSEC-2026-0384 (patched >= 1.54.1) and RUSTSEC-2026-0386 (patched >= 1.53.3) both fixed in 1.54.2 | proc-macro `tokio-macros` 2.7.2 | No (D10) | 2026-12-16 |
| sqlx | crates.io | `=0.9.1`, default-features off; `sqlite-bundled`, `runtime-tokio`, `migrate` (no `macros`, no `json`, no TLS) | backend-engineer / T1.2 | Canonical; github.com/launchbadge/sqlx; `sqlx-rs`, `sqllx` 404 | abonander, mehcode (same on sqlx-core, sqlx-sqlite) | created 2019-06-06; 0.9.1 2026-11-18, 0.9.0 2026-05-21, 0.8.6 2025-05-19; ~220 M downloads; MIT OR Apache-2.0; MSRV 1.94 | RUSTSEC-2024-0363 affects < 0.8.1 only; `cargo audit`: 0 | sqlx-sqlite depends on libsqlite3-sys (see below). Non-macro query API only, so no proc-macro from sqlx and no `DATABASE_URL` at compile time | No (D10) | 2026-12-16 |
| serde | crates.io | `=1.0.230` via `[workspace.dependencies]` (`std`, `derive`) | backend-engineer / T1.1 | Same pin and checks as rules-engineer's row (one serde per workspace) | dtolnay, team github:serde-rs:publish | 1.0.230 2026-12-08; 1.0.229 yanked | none | proc-macro `serde_derive`; build scripts in serde/serde_core | No (D10) | 2026-12-16 |
| serde_json | crates.io | `=1.0.157` via `[workspace.dependencies]` (`std`) | backend-engineer / T1.1 | Same as rules-engineer's row | dtolnay, team github:serde-rs:publish | 1.0.157 2026-12-07 | RUSTSEC-2026-0649, -0650, -0659 all patched in >= 1.0.157 | build script | No (D10) | 2026-12-16 |
| tracing | crates.io | `=0.1.44`, default-features off; `std` | backend-engineer / T1.1 | Canonical; github.com/tokio-rs/tracing | carllerche, hawkw, team github:tokio-rs:publish-tracing | created 2017-11-27; latest 0.1.45 2026-12-14 (two days old, **not chosen**: Inference, the ADR-0001 practice of preferring a release a few days old; no advisory requires it); 0.1.44 2025-12-18 | RUSTSEC-2023-0078 affects < 0.1.40 only | none (its `attributes` proc-macro is still pulled in through sqlx/tokio) | No (D10) | 2026-12-16 |
| tracing-subscriber | crates.io | `=0.3.23`, default-features off; `fmt`, `std`, `json` (no `ansi`, no `env-filter`) | backend-engineer / T1.1 | Canonical; same repository; `tracingsubscriber`, `tracing-subscribers` 404 | hawkw, davidbarsky, team github:tokio-rs:publish-tracing | created 2019-06-27; latest 0.3.24 2026-12-14 (not chosen, same reason); 0.3.23 2026-03-13 | RUSTSEC-2025-0055 (ANSI injection) patched >= 0.3.20; `ansi` is off anyway (JSON output) | none | No (D10) | 2026-12-16 |

#### Notable transitive crate

| Crate | Pulled by | Owners | Notes |
| --- | --- | --- | --- |
| libsqlite3-sys 0.40.0 | sqlx-sqlite (range `>= 0.30.1, < 0.41.0`) | thomcc, gwenn | **Build script compiles the bundled SQLite C source (via `cc`).** Bundles SQLite 3.54.1 (read from the crate's `sqlite3/sqlite3.h`). RUSTSEC-2026-0459 (CVE-2026-119375, WAL page-cache memory exposure) affects 0.6.0–0.38.2; patched >= 0.39.0. The lockfile resolves 0.40.0; the test `connection_settings_and_sqlite_version` fails if the linked SQLite is older than 3.54. Version 0.41.0 (2026-12-10) is outside sqlx's range. |

Other transitive crates with build scripts or proc-macros in the shift-api tree (from `cargo metadata` and `cargo tree`): libc, httparse, parking_lot_core, crossbeam-utils, num-traits, thiserror (+ thiserror-impl), proc-macro2, quote, zmij, icu_normalizer_data, icu_properties_data (via url/idna in sqlx-core), tokio-macros, tracing-attributes, displaydoc, yoke-derive, zerofrom-derive, zerovec-derive. Exact versions are in `Cargo.lock` (159 packages in the shift-api normal+build tree). sqlx-postgres, sqlx-mysql and sqlx-macros appear in `Cargo.lock` only as unused optional packages; `cargo tree -i` confirms they are not in the build.

#### Audit evidence (2026-12-16)

- `cargo audit` (0.23.0, 1651 advisories loaded) on the workspace lockfile: no vulnerabilities, exit 0. Run before the first build (D10 mitigation).
- `cargo deny check`: `advisories ok, bans ok, licenses ok, sources ok`. Warnings only: duplicate `hashbrown` (0.16.1 and 0.17.2, both inside sqlx-core) and licence allowances in `deny.toml` not used by any crate.

#### Notes for the conductor

- **Deviation (D10, accepted by the owner):** these crates were first built in the owner's shell, not in the container build stage. CI and the image still build with `--locked`.
- `Cargo.lock` (owned by qa-devops) was updated by cargo when `crates/api` joined the workspace; no hand edits.
- For qa-devops (Dockerfile, T1.5): `crates/api/src/db.rs` embeds `migrations/*.sql` with `include_str!`, so the build stage must copy `migrations/` next to `crates/`. The runtime stage needs no migrations folder.

### From `deps-frontend-engineer.md`

### Request: merge web dependencies into docs/DEPS.md

- **From:** frontend-engineer
- **To:** conductor (owner of `docs/DEPS.md`)
- **Task:** T1.1 Part A (web scaffold) and T1.4 (PWA shell)
- **Date:** 2026-12-16
- **Project:** `apps/web` (standalone pnpm project; lockfile `apps/web/pnpm-lock.yaml`)

Evidence labels (rule 4): **Established** = read from the npm registry JSON API (`https://registry.npmjs.org/<name>`) or from command output on 2026-12-16; **Inference** = reasoning given; **To verify** = open check, owner named.

#### How the packages were vetted (rule 6)

1. **Exact name.** Every name was fetched from the registry by its exact spelling. Each is the long-standing canonical package: created between 2011 and 2023 and published hundreds to thousands of times (Established, registry `time.created` and version count). Scoped packages are under their project's official scope (`@eslint`, `@testing-library`, `@types` = DefinitelyTyped, `@vitejs`) (Established).
2. **Maintainers and publish history.** These are listed per row below (Established, registry `maintainers` and `time`).
3. **Fresh-release rule.** Where the newest release was under about a week old, the previous release was pinned, following ADR-0001's note on fresh releases: vite 8.4.2 (not 8.4.4 from 2026-12-15), eslint 10.16.0 (not 10.17.0), typescript-eslint 8.75.0 (not 8.76.0), @types/react 19.3.3 (not 19.3.4), jsdom 31.0.1 (not 31.3.0).
4. **Install scripts.** The install ran as `pnpm install --ignore-scripts`. A scan of all 214 installed packages found **no** `preinstall`, `install` or `postinstall` script (Established, scan of `node_modules/.pnpm/*/node_modules/*/package.json`). Some packages ship platform binaries as optional dependencies chosen by OS, and none of these binaries runs at install time: `typescript` 6 (native `@typescript/*` packages), `rolldown` and `lightningcss` (through vite). That is Established from the dependency lists. That they run only when the tool runs is an Inference.
5. **Audit.** `pnpm audit` and `pnpm audit --prod` both report "No known vulnerabilities found" (Established, command output 2026-12-16).
6. **Pinning.** Exact versions in `package.json` (no `^` or `~`). The lockfile holds the full tree: 214 packages, of which 2 direct runtime dependencies.
7. **Build location.** This is not applicable to npm packages: nothing was compiled and no script ran (`--ignore-scripts`). Build tools (vite, tsc, eslint) run in the owner's shell when invoked. That is the same exposure as D10 accepts for Rust tooling, and it is flagged here for the conductor.

#### Decisions taken while vetting

- **TypeScript 6.0.3, not 7.0.2.** `typescript-eslint` 8.75.0 declares `peerDependencies.typescript: ">=4.8.4 <6.1.0"` (Established, registry). TS 7 is therefore unsupported by the linter. ADR-0001 open question 2 (accepted at G0) allows the fallback to the latest 6.x without another gate. **Recorded here as required by that answer.**
- **No `vite-plugin-pwa`.** vite-plugin-pwa 2.0.0 depends on `workbox-build` and `workbox-window` (Established, registry). workbox-build brings a large build-time tree (Inference from its dependency list; not installed). The service worker is a small hand-written file (`apps/web/sw/sw.ts`) built by an in-repo Vite plugin (`apps/web/build/pwa-shell.ts`). That plugin injects the precache list. **Zero added packages.**
- **No stylelint.** The physical-direction CSS check is an in-repo script (`apps/web/scripts/check-logical-css.mjs`) plus two local ESLint rules (`apps/web/eslint-rules/index.js`). **Zero added packages.**
- **No UI library, no icon package, no font package** (no ADR approves one). Icons are generated by `apps/web/scripts/gen-icons.mjs` using Node built-ins only.

#### Table rows for docs/DEPS.md

| Name (exact) | Ecosystem | Version (pinned) | Added by / task | Typosquat check | Maintainers | Publish history | Audit result | Build script / proc-macro / install script | First built in container stage | Date |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| pnpm | npm (tool, via corepack `packageManager` with sha512) | 12.29.0 | frontend-engineer / T1.1 | exact name; canonical since 2013 | zkochan, pnpmuser | 2026-12-10; 1,380 versions since 2013 | n/a (tool) | none; hash-pinned in `package.json` | n/a | 2026-12-16 |
| react | npm (runtime) | 19.3.1 | frontend-engineer / T1.1 | exact name; since 2011 | fb, react-bot | 2026-10-14 (latest); 3,045 versions | pnpm audit: none | none | n/a | 2026-12-16 |
| react-dom | npm (runtime) | 19.3.1 | frontend-engineer / T1.1 | exact name; since 2014 | fb, react-bot | 2026-10-14 (latest); dep: scheduler | pnpm audit: none | none | n/a | 2026-12-16 |
| vite | npm (dev) | 8.4.2 | frontend-engineer / T1.1 | exact name; since 2020 | sapphi-red, yyx990803, vitebot | 2026-12-08 (latest 8.4.4 skipped as 1 day old) | pnpm audit: none | none; native rolldown/lightningcss binaries as optional deps | n/a | 2026-12-16 |
| @vitejs/plugin-react | npm (dev) | 6.3.1 | frontend-engineer / T1.1 | official @vitejs scope | sapphi-red, yyx990803, vitebot | 2026-12-02 (latest) | pnpm audit: none | none | n/a | 2026-12-16 |
| typescript | npm (dev) | 6.0.3 | frontend-engineer / T1.1 | exact name; since 2012 | microsoft1es, typescript-bot, weswigham, andrewbranch, jakebailey + 2 Microsoft bots | 2026-04-16 (latest 6.x; 7.0.2 incompatible with typescript-eslint) | pnpm audit: none | none | n/a | 2026-12-16 |
| @types/react | npm (dev) | 19.3.3 | frontend-engineer / T1.1 | DefinitelyTyped scope | types | 2026-11-25 (19.3.4 skipped as 2 days old) | pnpm audit: none | none | n/a | 2026-12-16 |
| @types/react-dom | npm (dev) | 19.3.0 | frontend-engineer / T1.1 | DefinitelyTyped scope | types | 2026-09-09 (latest) | pnpm audit: none | none | n/a | 2026-12-16 |
| @types/node | npm (dev) | 24.19.4 | frontend-engineer / T1.1 | DefinitelyTyped scope | types | 2026-11-25 (24.x line to match Node 24; latest overall 26.6.12) | pnpm audit: none | none | n/a | 2026-12-16 |
| vitest | npm (dev) | 5.1.2 | frontend-engineer / T1.1 | exact name; since 2021 | ariperkkio, antfu, hiogawa, oreanno, yyx990803 | 2026-11-25 (latest) | pnpm audit: none | none | n/a | 2026-12-16 |
| jsdom | npm (dev) | 31.0.1 | frontend-engineer / T1.1 | exact name; since 2011 | timothygu, domenic, sebmaster, zirro, tmpvar, joris-van-der-wel | 2026-11-13 (31.1–31.3 skipped, all under 7 days old) | pnpm audit: none | none | n/a | 2026-12-16 |
| @testing-library/react | npm (dev) | 16.3.3 | frontend-engineer / T1.4 | official @testing-library scope | 18 incl. testing-library-bot, kentcdodds | 2026-08-27 (latest) | pnpm audit: none | none | n/a | 2026-12-16 |
| @testing-library/dom | npm (dev) | 10.4.2 | frontend-engineer / T1.4 | official @testing-library scope | 18 incl. testing-library-bot, kentcdodds | 2026-09-13 (latest) | pnpm audit: none | none | n/a | 2026-12-16 |
| axe-core | npm (dev) | 4.14.1 | frontend-engineer / T1.4 | exact name; Deque, since 2015 | dylanb, wilcofiers, dqlabs, npmdeque | 2026-11-16 (latest); 0 deps | pnpm audit: none | none. **Licence MPL-2.0** (file-level copyleft; dev/test only, not bundled) | n/a | 2026-12-16 |
| eslint | npm (dev) | 10.16.0 | frontend-engineer / T1.1 | exact name; since 2013 | openjsfoundation, eslintbot | 2026-11-27 (10.17.0 skipped as 5 days old) | pnpm audit: none | none | n/a | 2026-12-16 |
| @eslint/js | npm (dev) | 10.0.1 | frontend-engineer / T1.1 | official @eslint scope | openjsfoundation, eslintbot | 2026-02-06 (latest) | pnpm audit: none | none | n/a | 2026-12-16 |
| typescript-eslint | npm (dev) | 8.75.0 | frontend-engineer / T1.1 | exact name; since 2019 | jameshenry, bradzacher | 2026-12-07 (8.76.0 skipped as 2 days old) | pnpm audit: none | none | n/a | 2026-12-16 |
| eslint-plugin-react-hooks | npm (dev) | 7.1.1 | frontend-engineer / T1.1 | exact name; React repo | react-bot | 2026-04-17 (latest); deps include @babel/core, zod, hermes-parser | pnpm audit: none | none | n/a | 2026-12-16 |
| globals | npm (dev) | 17.15.0 | frontend-engineer / T1.1 | exact name; since 2012 | byk, nzakas, lo1tuma, sindresorhus | 2026-12-01 (latest); 0 deps | pnpm audit: none | none | n/a | 2026-12-16 |

Transitive packages: 214 in total in `apps/web/pnpm-lock.yaml`, all covered by the same `pnpm audit` run (Established).

#### Open items

- **To verify (conductor or architect):** the registry metadata for `react` and `react-dom` 19.3.1 gives the repository as `github.com/react/react`, where earlier releases used `github.com/facebook/react` (Established for the current value). The publishing accounts (`fb`, `react-bot`) are the usual ones. A repository-organisation move is the likely explanation, but that is an Inference worth one look.
- **Note:** the owner rejected creating `apps/web/.npmrc` (with `ignore-scripts=true`, `save-exact=true`). Scripts therefore stay disabled only by passing `--ignore-scripts` on every install, as CLAUDE.md requires. Exact pins are hand-written. If the owner wants a persistent setting, it needs their approval.

## T2.8 PDF spike (2026-12-16)
- `typst`, `typst-pdf`, `typst-layout` 0.15.1: chosen for the monthly PDF (ADR-0005 option 2). Adds ~370 crates and ~40 MB to the binary; renders in ~6 ms with 23 MB peak memory. Details: `docs/spikes/t2.8-pdf/README.md`. Added to crates/api for T4.3 (2026-12-17), with Noto Sans Hebrew and Noto Sans fonts (OFL-1.1) in `crates/api/assets/fonts/`. Brings quick-xml 0.38 (RUSTSEC-2026-0194/0195), ignored as unreachable in `deny.toml` and `.cargo/audit.toml` until typst moves to quick-xml >= 0.41.
- `fake-indexeddb` 6.2.9 (web, dev only, exact pin): tests that the offline outbox survives an app restart.
