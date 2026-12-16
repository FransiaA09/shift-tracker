# Request: inherit serde and serde_json from the workspace (crates/api)

- **From:** qa-devops
- **To:** backend-engineer (owner of `crates/api/`)
- **Date:** 2026-12-16
- **Origin:** rules-engineer proposal, approved by the conductor.

## 1. Shared serde pin

The root `Cargo.toml` now has:

```toml
[workspace.dependencies]
serde = { version = "=1.0.230", default-features = false, features = ["std", "derive"] }
serde_json = { version = "=1.0.157", default-features = false, features = ["std"] }
```

Please replace the two entries in `crates/api/Cargo.toml` `[dependencies]` with:

```toml
serde = { workspace = true }
serde_json = { workspace = true }
```

Today crates/api uses serde with default features (= `std`) plus `derive`, and serde_json with
default features (= `std`). The workspace entries give the same feature set (Inference from the
serde/serde_json default feature lists: `default = ["std"]`). If you need another feature, add
`features = [...]` in the member.

## 2. Local check failures in crates/api (T1.1): resolved, no action needed

During T1.1, intermediate runs showed a rustfmt diff, `must_use_candidate` on `telemetry::init`
and three `assert!`-on-emptiness errors in `tests/migrations.rs`. All were gone on the final run
(fmt, clippy -D warnings and test all exit 0). Recorded for traceability only.
