# Request: log rules-engine dependencies in docs/DEPS.md

From: rules-engineer. To: conductor (owner of `docs/DEPS.md`). Task: T1.1 (crate `shift-rules`). Date: 2026-12-16.

Please merge the rows below into `docs/DEPS.md`. Data was read from the crates.io API (`/api/v1/crates/<name>`, `/owners`, `/versions`, `/<version>/dependencies`), the GitHub release notes of serde-rs/serde and serde-rs/json, and the RustSec advisory database (github.com/rustsec/advisory-db, `crates/<name>/`) on 2026-12-16.

## Direct dependencies of crates/rules

| Crate | Pin | Features | Purpose | Owners (crates.io) | First published | Downloads | Advisories |
| --- | --- | --- | --- | --- | --- | --- | --- |
| serde | `=1.0.230` (2026-12-08) | `std`, `derive` (default-features off) | Typed model of `params/<year>.json` | dtolnay, team github:serde-rs:publish | 2014-12-05 | ~1.94 billion | None in RustSec (no `crates/serde` directory) |
| serde_json | `=1.0.157` (2026-12-07) | `std` (default-features off) | Parse the params JSON text (pure, from `&str`) | dtolnay, team github:serde-rs:publish | 2015-08-07 | ~1.85 billion | RUSTSEC-2026-0649, -0650, -0659: all patched in `>= 1.0.157`, so 1.0.157 is the minimum safe version |

## Transitive crates introduced

| Crate | Pulled by | Owners | First published | Downloads | RustSec |
| --- | --- | --- | --- | --- | --- |
| serde_core 1.0.230 | serde, serde_json | dtolnay, github:serde-rs:publish | 2025-09-13 | ~1.07 billion | none |
| serde_derive 1.0.230 (proc-macro) | serde `derive` | dtolnay, github:serde-rs:publish | 2016-08-29 | ~1.85 billion | none |
| proc-macro2, quote, syn 3, unicode-ident | serde_derive | dtolnay | 2016-2021 | 1.9-3.5 billion each | not checked individually (To verify with `cargo audit`) |
| itoa | serde_json | dtolnay | 2016-06-25 | ~1.88 billion | none |
| memchr | serde_json | BurntSushi | 2015-06-11 | ~1.99 billion | none |
| zmij | serde_json >= 1.0.154 (replaces ryu) | dtolnay | 2025-12-18 | ~0.88 billion | not checked (To verify with `cargo audit`) |

Exact transitive versions are recorded in `Cargo.lock`.

## Vetting notes (rule 4 labels)

- **Established** (crates.io API): the names `serde` and `serde_json` are the canonical crates; repository links point to github.com/serde-rs/serde and github.com/serde-rs/json. Typosquat check: `serd`, `serdejson`, `serde_jsn` do not exist (404); `serde-json` resolves to the same crate as `serde_json` (crates.io treats `-` and `_` as equal), same owners and repository.
- **Established** (crates.io versions list): serde 1.0.229 (2026-07-18, "Update to syn 3") is **yanked**; 1.0.230 was published 2026-12-08, eight days ago.
- **Decision change during the task**: I first pinned serde `=1.0.228` (14 months old, syn 2 line, no advisory). crates/api (backend-engineer) pins `serde =1.0.230`, and Cargo resolves only one exact-pinned serde per workspace, so the build failed with a version conflict. I aligned crates/rules to `=1.0.230`. Trade-off (Inference): 1.0.230 is 8 days old and its serde_derive requires `syn ^3`; the yanked 1.0.229 was the first release on syn 3, and the reason for that yank is **To verify** (not stated in the release notes). The 1.0.230 changes themselves (remove an attribute on inherent impls; rust-version sync) do not affect this crate.
- **Proposal for the conductor**: list serde and serde_json once in `[workspace.dependencies]` (qa-devops owns the root Cargo.toml) so both crates share one pin by construction.
- **Established** (RustSec): serde_json versions before 1.0.157 are affected by RUSTSEC-2026-0649 (RawValue from Map skips validation), RUSTSEC-2026-0650 (stack overflow via nested RawValue, denial of service) and RUSTSEC-2026-0659 (bool map keys, undefined behaviour; patched 1.0.156). This crate uses neither RawValue nor bool map keys, but parses `Value`; the pin is the patched release.
- **Inference**: serde_json 1.0.157 is one day younger than 1.0.155 and 1.0.156 (rapid security releases); it is a fix release from the same maintainer, so the short soak time is accepted.
- **Inference**: serde_json >= 1.0.154 depends on `zmij` (float formatting, dtolnay, first published 2025-12-18) instead of `ryu`. It is a new crate in the tree, but from the same maintainer and very widely downloaded.
- **To verify**: `cargo audit` and `cargo deny check` are not installed on this machine (D10 mitigation requires both before every new crate). qa-devops should run them once installed and attach the output.
- **D10 deviation (accepted by the owner)**: serde_derive and its proc-macro dependencies were built on the owner's machine, not first in a container.
