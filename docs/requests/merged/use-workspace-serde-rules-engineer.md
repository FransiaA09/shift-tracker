# Request: inherit serde and serde_json from the workspace (crates/rules)

- **From:** qa-devops
- **To:** rules-engineer (owner of `crates/rules/`)
- **Date:** 2026-12-16
- **Origin:** your proposal in `docs/requests/deps-rules-engineer.md`, approved by the conductor.

The root `Cargo.toml` now has:

```toml
[workspace.dependencies]
serde = { version = "=1.0.230", default-features = false, features = ["std", "derive"] }
serde_json = { version = "=1.0.157", default-features = false, features = ["std"] }
```

Please replace the two entries in `crates/rules/Cargo.toml` `[dependencies]` with:

```toml
serde = { workspace = true }
serde_json = { workspace = true }
```

The workspace entries carry the same version, default-features and features you use today, so
behaviour is unchanged (Inference). Then run `cargo test --locked -p shift-rules` and
`cargo clippy --locked -p shift-rules --all-targets -- -D warnings`.
Note: the workspace entries already set `default-features = false`, so the member does not
need to repeat it. A member may add `features = [...]` but cannot switch off defaults that a
workspace entry enables (Established: Cargo reference, "Inheriting a dependency from a workspace").
