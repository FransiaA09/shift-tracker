# ADR-0001: Stack, OpenAPI generation and Rust coverage tool

- **Status:** Accepted by the owner on 2026-12-16 (gate G0), with the proposed answers to the open questions below.
- **Date:** 2026-12-16
- **Task:** T0.4
- **Deciders:** owner (approval), architect (proposal)

Evidence labels (rule 4): **Established** = confirmed on the cited source; **Inference** = reasoned, reasoning given; **To verify** = not yet confirmed, owner of the check named.

## Context

`docs/plan.md` ("Architecture and stack") fixes a default stack: a Rust server and rules crate, a TypeScript React PWA, SQLite through sqlx. It leaves three choices to this ADR: the OpenAPI generator (Rust side and web side), the Rust coverage tool used for the 95% / 80% targets in the test strategy, and the pinned toolchain. Decisions D1 (PWA), D2 (one container on the owner's computer), D7 (per-workplace schedule type) and D8 (Android phone) constrain it.

This ADR adds no dependency. Versions below are a snapshot from the registries on 2026-12-16 and are **to verify at T1.1 per rule 6** (name check, maintainers, publish history, audit, pinning, first build inside the container stage, `docs/DEPS.md` entry).

## Decision drivers

1. Correct integer money and minute arithmetic, checked at compile time where possible (plan invariants 1 and 2).
2. One server binary in one container (D2); small runtime image.
3. A single API contract (`api/openapi.json`) from which web types are generated, so the two sides cannot drift.
4. Few dependencies, all maintained (rule 6); dev-only tools preferred over runtime libraries.
5. Coverage measurable per crate, so the rules crate can be held to 95%.

## Options considered

### A. Server language and layout

| Option | Pros | Cons / trade-offs |
| --- | --- | --- |
| **A1. Rust stable, pinned in `rust-toolchain.toml`; cargo workspace `crates/api` (axum + tokio, sqlx + SQLite) and `crates/rules` (pure library)** (plan default) | Strong types for agorot and minutes; one static-ish binary; the rules crate can be kept free of I/O by its dependency list | Two languages in the repository; compile times; proc-macro crates run code at build time (rule 6 container build) |
| A2. TypeScript end to end (Node server, shared rules package) | One language; rules could run in the browser too | Weaker compile-time guarantees on arithmetic (JS `number` is a float; needs `bigint` discipline); larger runtime image; rejected in plan |

### B. OpenAPI generation, Rust side

| Option | Pros | Cons / trade-offs |
| --- | --- | --- |
| **B1. utoipa + utoipa-axum (code-first, derive macros)** | Most used Rust OpenAPI generator: 75.9 M downloads, `utoipa` 6.0.0 and `utoipa-axum` 0.3.0 published 2026-09-22 (Established, crates.io API). Spec derived from the same serde types the handlers use | Proc macros (build-time code, rule 6); annotations can drift from handler behaviour unless a test checks it |
| B2. aide (code-first, schemars-based, axum-integrated) | Tight axum integration; spec built from handler types, less annotation duplication | Smaller user base: 5.4 M downloads, last release 0.15.1 on 2026-04-14 (Established, crates.io API); depends on schemars major-version alignment (Inference: usual cause of upgrade friction for schemars-based crates) |
| B3. Hand-written `api/openapi.json` (spec-first) | No generator dependency; contract is reviewed as a document | Spec and handlers drift silently unless a contract test is written; more manual work per endpoint |

### C. OpenAPI consumption, web side

| Option | Pros | Cons / trade-offs |
| --- | --- | --- |
| **C1. openapi-typescript (types only, dev dependency) + a small hand-written `fetch` wrapper** | Generates `.d.ts` types only, no runtime code shipped; 7.13.0, MIT (Established, npm registry, published 2026-02-11) | The wrapper (auth errors, offline detection, idempotency key) is ours to write and test |
| C2. openapi-typescript + openapi-fetch (typed runtime client) | Typed request/response at the call site; 0.17.0, MIT, 1 dependency (Established, npm registry) | One more runtime package in the bundle; still need our own offline/queue logic around it |
| C3. orval / openapi-generator (full client and hooks) | Generates more code | Heavy output, more dependencies; unnecessary for one user |

### D. Rust coverage tool

| Option | Pros | Cons / trade-offs |
| --- | --- | --- |
| **D1. cargo-llvm-cov** | Uses rustc's source-based (LLVM) instrumentation; per-crate reports; actively released (0.9.4 on 2026-12-06, Established, crates.io API) | Needs the `llvm-tools-preview` component in the pinned toolchain (Inference from how source-based coverage works; to verify at T1.1) |
| D2. cargo-tarpaulin | Simple one-command use; actively released (0.38.1 on 2026-12-07, Established, crates.io API) | Linux-centred; its default ptrace engine is historically less precise than LLVM instrumentation (Inference, to verify at T1.1 if chosen) |

### E. Web app

| Option | Pros | Cons / trade-offs |
| --- | --- | --- |
| **E1. React + Vite + strict TypeScript, PWA via a service worker, pnpm** (plan default) | Plan default; large ecosystem; Vite builds a static bundle Vercel can serve (D2) | React runtime weight; PWA tooling choice (vite-plugin-pwa vs hand-written worker) still open for T1.4 |
| E2. Next.js | Framework routing | Server rendering is unnecessary for a private single-user app (plan) |

## Proposed decision

- **Toolchain:** Rust stable pinned to an exact version in `rust-toolchain.toml` (stable was 1.100.1, dated 2026-11-25, per the channel manifest on 2026-12-16 — Established; the exact pin is chosen at T1.1), with components `rustfmt`, `clippy`, `llvm-tools-preview`. Edition 2024 (Inference: current edition; to verify at T1.1).
- **Workspace:** `crates/api` (binary + library) and `crates/rules` (library). `crates/rules` may depend only on serde and a date/time crate; no tokio, no sqlx, no I/O. A CI step asserts this with `cargo tree -p rules` (Inference: cheaper than a cargo-deny rule scoped per crate).
- **Server:** axum on tokio; sqlx with SQLite and versioned, reversible migrations in `migrations/` (to verify at T1.2 that reversible up/down migrations are supported by the pinned sqlx), offline query metadata committed so CI builds without a live database (Inference: needed because sqlx's compile-time checked queries otherwise need `DATABASE_URL`; to verify at T1.1).
- **OpenAPI (Rust):** B1 utoipa + utoipa-axum. `api/openapi.json` is generated by a test or a small binary target and committed; CI fails when the committed file differs from the generated one.
- **OpenAPI (web):** C1 openapi-typescript as a dev dependency, generating `apps/web/src/api/types.ts`; a hand-written fetch wrapper. C2 stays an option if the wrapper grows.
- **Coverage:** D1 cargo-llvm-cov, reporting `crates/rules` separately (target 95%) from the rest (80%).
- **Web:** E1. React, Vite, strict TypeScript, pnpm with `--ignore-scripts`, Vitest, Playwright.

### Registry snapshot (2026-12-16) — to verify at T1.1 per rule 6

| Package | Registry | Latest seen | Last publish | Notes |
| --- | --- | --- | --- | --- |
| axum | crates.io | 0.8.9 | 2026-04-14 | tokio-rs organisation (matches plan) |
| tokio | crates.io | 1.54.2 | 2026-12-11 | |
| tower-http | crates.io | 0.7.1 | 2026-08-31 | static files (if the Tailscale-only option of ADR-0002 is chosen), headers |
| sqlx | crates.io | 0.9.1 | 2026-11-18 | plan names no version; note 0.9 is a newer minor line than older tutorials use |
| argon2 | crates.io | 0.6.0 | 2026-08-27 | RustCrypto (matches plan) |
| sha2 | crates.io | 0.11.3 | 2026-11-30 | RustCrypto; session-token hashing (ADR-0003) |
| getrandom | crates.io | 0.4.4 | 2026-12-07 | OS CSPRNG for tokens and the recovery phrase |
| utoipa / utoipa-axum | crates.io | 6.0.0 / 0.3.0 | 2026-09-22 | |
| aide | crates.io | 0.15.1 | 2026-04-14 | not proposed |
| cargo-llvm-cov | crates.io | 0.9.4 | 2026-12-06 | CI tool, not a library |
| cargo-tarpaulin | crates.io | 0.38.1 | 2026-12-07 | not proposed |
| react / react-dom | npm | 19.3.1 | 2026-10-14 | MIT |
| vite | npm | 8.4.4 | 2026-12-15 | MIT; published the day before this ADR — prefer a release at least a few days old at T1.1 (Inference: reduces exposure to a bad or hijacked fresh release) |
| typescript | npm | 7.0.2 | 2026-07-08 | Apache-2.0. A new major line: compatibility of typescript-eslint, Vitest and openapi-typescript with TS 7 is **to verify at T1.1**; fall back to the latest 6.x if any is incompatible |
| openapi-typescript | npm | 7.13.0 | 2026-02-11 | dev dependency only |
| openapi-fetch | npm | 0.17.0 | 2026-02-11 | not proposed (option C2) |
| vite-plugin-pwa | npm | 2.0.0 | 2026-10-03 | candidate for T1.4, decided there |

Source for every row: the crates.io and npm registry JSON APIs listed under Sources (Established for the version and date only; maintainers and audits are the T1.1 check).

## Consequences

- Positive: one contract file drives both sides; the rules crate is testable without a database or clock; coverage is measurable per crate.
- Negative: utoipa, sqlx macros and serde derive are proc macros, and sqlx's SQLite driver compiles C code through a build script (Inference from the `libsqlite3-sys` design; to verify at T1.1). Per rule 6 the first build happens inside the container build stage.
- The committed `openapi.json` is owned by backend-engineer; the generated TypeScript types are owned by frontend-engineer and regenerated, never hand-edited.
- D7 (night shifts, six-day week) does not change the stack; it changes the rules crate and the schema (T1.2, T2.2).
- D9 (Hebrew date): `Intl.DateTimeFormat` with `calendar: 'hebrew'` (already in the `hebrew-rtl-ui` skill) needs no package (Inference: built into the browser's ICU data; to verify on Chrome for Android at T2.5). Note for the calendar-data decision: `@hebcal/core` 6.17.1 is licensed GPL-2.0-or-later (Established, npm registry), which matters if it is ever bundled into the web app. Holiday data is outside the six ADRs and stays with T2.5.

## Open questions for the owner

1. Accept utoipa (code-first) over a hand-written spec? The trade-off is a proc-macro dependency against manual spec upkeep.
2. If TypeScript 7 tooling is not ready at T1.1, is falling back to the latest TypeScript 6.x acceptable without another gate? (Proposed: yes, recorded in `docs/DEPS.md`.)

## Sources (opened 2026-12-16)

- crates.io API: https://crates.io/api/v1/crates/axum, …/tokio, …/sqlx, …/argon2, …/sha2, …/getrandom, …/utoipa, …/utoipa-axum, …/aide, …/cargo-llvm-cov, …/cargo-tarpaulin, …/tower-http
- npm registry: https://registry.npmjs.org/react, …/react-dom, …/vite, …/typescript, …/openapi-typescript, …/openapi-fetch, …/vite-plugin-pwa, …/@hebcal/core
- Rust stable channel manifest: https://static.rust-lang.org/dist/channel-rust-stable.toml
- `docs/plan.md` ("Architecture and stack", "Test strategy"); `docs/DECISIONS.md` (D1, D2, D7, D8, D9)
