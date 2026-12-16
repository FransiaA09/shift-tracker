# Request: add qa-devops tools and CI actions to docs/DEPS.md (T1.1)

- **From:** qa-devops
- **To:** conductor (owner of `docs/DEPS.md`)
- **Date:** 2026-12-16
- **Action:** merge the rows below into the table in `docs/DEPS.md`.

Evidence labels (rule 4): metadata below is **Established** from the crates.io API
(`/api/v1/crates/<name>` and `/owners`) and the GitHub API (`gh api`, read-only), queried 2026-12-16.

## Rows for docs/DEPS.md

| Name (exact) | Ecosystem | Version (pinned) | Added by / task | Typosquat check | Maintainers | Publish history | Audit result | Build script / proc-macro / install script | First built in container stage | Date |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| cargo-audit | crates.io (dev tool, not linked) | 0.23.0 | qa-devops / T1.1 | Exact name; crates.io search for "cargo-audit" shows it as the only match of that name (17.0 M downloads); nearest names (`cargo-auditable`, `periodic-audit`) are different projects | owners: alex, tarcieri, djc, Shnatsel, team `github:rustsec:working-group`; repository github.com/rustsec/rustsec | created 2017-02-07; 0.23.0 2026-11-10 (by djc), 0.22.2 2026-06-05, 0.22.1 2026-02-04, 0.22.0 2025-11-07; none yanked in the last 8; licence Apache-2.0 OR MIT; MSRV 1.88 | Installed with `cargo install --locked`; its own lockfile used. `cargo audit` on our workspace: see T1.1 report | Its dependency tree has build scripts (compiled locally, D10 deviation accepted by the owner) | No: installed in the owner's shell under D10; CI installs it on the GitHub runner | 2026-12-16 |
| cargo-deny | crates.io (dev tool, not linked) | 0.22.3 | qa-devops / T1.1 | Exact name; crates.io search for "cargo-deny" shows it as the only match of that name (8.9 M downloads) | owner: embark-studios; repository github.com/EmbarkStudios/cargo-deny | created 2019-05-13; 0.22.3 2026-12-03, 0.22.2 2026-11-27, 0.22.1 2026-11-24, 0.22.0 2026-11-19, 0.21.0 2026-11-16, 0.20.x 2026-07-09; all by embark-studios; licence MIT OR Apache-2.0; MSRV 1.95.0 | Installed with `cargo install --locked` | Its dependency tree has build scripts (compiled locally, D10) | No (D10), as above | 2026-12-16 |
| actions/checkout | GitHub Action | v7.0.1 = `3d3c42e5aac5ba805825da76410c181273ba90b1` | qa-devops / T1.1 | Official `actions` org | GitHub | release 2026-07-20; tag resolves to a lightweight-tag commit dated 2026-07-17, GitHub signature verified=true; runtime node24 | n/a | JavaScript action (dist bundle) | n/a (runs on the CI runner) | 2026-12-16 |
| actions/setup-node | GitHub Action | v7.2.0 = `8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce` | qa-devops / T1.1 | Official `actions` org | GitHub | release 2026-12-02; commit dated 2026-12-02, verified=true; runtime node24 | n/a | JavaScript action | n/a | 2026-12-16 |
| actions/cache | GitHub Action | v6.1.0 = `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` | qa-devops / T1.1 | Official `actions` org | GitHub | release 2026-06-26; commit dated 2026-06-23, verified=true; runtime node24 | n/a | JavaScript action | n/a | 2026-12-16 |
| gitleaks (binary) | GitHub release asset | 8.30.1, `gitleaks_8.30.1_linux_x64.tar.gz`, sha256 `551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb` | qa-devops / T1.1 | Official repository github.com/gitleaks/gitleaks | gitleaks project | release v8.30.1 2026-03-21 (tag commit 83d9cd68, commit not GPG-signed: verified=false); previous 8.30.0 2025-11-26 | Checksum in the release's `checksums.txt` equals the digest GitHub records for the asset, and equals `sha256sum` of the downloaded file | Prebuilt Go binary, downloaded and checksum-verified in CI; not installed locally | n/a (CI runner only) | 2026-12-16 |
| Node.js | runtime (CI) | 24.20.0 | qa-devops / T1.1 | via actions/setup-node | Node.js project | matches the owner's local node v24.20.0 | n/a | Node 24 still ships corepack (Inference: corepack was unbundled from Node 25+; **To verify** if Node is ever upgraded past 24) | n/a | 2026-12-16 |

## Notes

- **Not used on purpose:** `dtolnay/rust-toolchain`, `Swatinem/rust-cache`, `taiki-e/install-action`,
  `gitleaks/gitleaks-action`, `pnpm/action-setup`. Fewer third-party actions: the toolchain comes
  from `rustup toolchain install` reading `rust-toolchain.toml`, pnpm from corepack and the
  `packageManager` field, gitleaks from a checksum-verified release asset (Inference: smaller
  supply-chain surface than extra actions).
- **Side effect to record:** while checking local tools, `pnpm --version` outside `apps/web` made
  corepack download pnpm 12.29.0 into corepack's cache in the owner's home folder. No project file changed.
