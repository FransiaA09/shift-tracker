# ADR-0004: Rules-engine placement

- **Status:** Accepted by the owner on 2026-12-16 (gate G0), with the proposed answers to the open questions below.
- **Date:** 2026-12-16
- **Task:** T0.4
- **Deciders:** owner (approval), architect (proposal)

Evidence labels (rule 4): **Established** (source cited), **Inference** (reasoning given), **To verify** (check and owner named).

## Context

The rules engine turns shifts, rates, pay rules, bonuses, travel and the tax profile into gross and net figures under Israeli rules. Every rate lives in `crates/rules/params/` (rule 3). The same numbers appear on three surfaces: the screen (week and month totals, dashboard), the frozen `month_snapshot` row, and the monthly PDF rendered from that snapshot (plan, "How a shift travels", step 4). D1 requires an offline clock; D2 accepts a 7-day server outage; D7 adds night-shift and six-day-week thresholds per workplace, which makes the hours engine more complex.

The plan's default (`docs/plan.md`, "Rules engine placement"): the Rust crate runs on the server only, and the offline clock stores only start and end times.

## Decision drivers

1. **One source of truth:** the screen, the snapshot and the PDF must never disagree.
2. Test effort concentrated in one place (plan: most test effort goes to the rules package).
3. The offline clock must work for 7 days (D2) without any tax maths.
4. Bundle size and runtime count on the phone.
5. Parameter updates (every January, mid-year changes) reach every surface at once.

## Options considered

### Option 1: Server-only Rust crate (plan default)

- Pros: one implementation and one test suite. The API computes, stores and renders from the same call, so screen, snapshot and PDF agree by construction (Inference). A parameter update is one server deploy. No WebAssembly toolchain or extra bundle.
- Cons: no figures offline. During an outage the phone shows the running timer and the raw hours from queued shifts, but no gross or net estimate (plan: "The dashboard and the PDF stay unavailable during an outage"). Every recalculation is a network round trip.

### Option 2: Same Rust crate compiled to WebAssembly, also run in the browser

- Pros: instant offline estimates from the same source code.
- Cons: a second build target (wasm32) and a second runtime to test. A larger bundle, unmeasured here (To verify only if chosen). Parameters must also ship to the browser and stay in sync with the server's version, or the offline figure differs from the later snapshot (Inference). The crate must avoid anything that does not compile to wasm32 (Inference). The figure on screen while offline is still provisional, because the server recomputes on sync.

### Option 3: TypeScript port of the rules for the browser

- Pros: no wasm toolchain; normal web debugging.
- Cons: **two implementations** of the same law that can drift. It breaks driver 1 unless every golden test runs against both. JavaScript `number` is a float, so agorot need `bigint` or careful integer discipline (Inference; plan invariant 1). Double the test effort.

## Proposed decision

**Option 1: the Rust rules crate runs on the server only.**

- The web app displays only the numbers the API returns. It may do display arithmetic that is not pay arithmetic (elapsed time of the running shift, minutes summed for queued shifts, formatting agorot as shekels). It never applies a rate, a tier percentage, a threshold or a tax (rule 3; Inference: these are the values that would drift).
- Offline: the clock writes `{id, workplace, start}` and then `end` to IndexedDB (plan, "How a shift travels"). The UI shows the timer and an "unsynced" banner. Figures are shown again after sync.
- `month_snapshot` stores `params_version`, so a closed month records which parameter file produced it (plan, data model). The PDF is rendered from the snapshot, never recomputed.
- The API returns the `params_version` and each parameter's verification status, so the UI can show the "unverified" banner (plan, "Israeli rules engine").
- Revisit trigger: if the owner says offline estimates matter, reopen this ADR with option 2 (plan: "Revisit only if offline estimates matter to you").

## Consequences

- Positive: driver 1 holds by construction. Golden and property tests (plan, "Test strategy") cover the only implementation. D7's night-shift thresholds are written once.
- Negative: no estimates during an outage. On a weak mobile connection, totals appear after a round trip (Inference: small JSON payloads for one user, so the delay should be short).
- `crates/rules` stays pure: no I/O and no clock (rules-engineer limit in the plan). The API passes in the time zone data and the instants. This makes option 2 possible later without rewriting the crate (Inference: a pure crate with no OS dependencies is the main precondition for a wasm build).
- frontend-engineer reviews treat any rate or percentage literal in `apps/web/` as a defect (rule 3).

## Open questions for the owner

1. Is it acceptable that no gross or net estimate is shown while the server is unreachable (only hours and the timer)? If not, option 2 is the path, at the cost of a second build target.

## Sources

- `docs/plan.md` ("Architecture and stack": "Rules engine placement"; "How a shift travels"; "Israeli rules engine"; "Data model"; "Test strategy")
- `docs/DECISIONS.md` (D1, D2, D4, D7)
- No web sources were needed: this ADR rests on the project's own documents and on reasoning labelled Inference.
