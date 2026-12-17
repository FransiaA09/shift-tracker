# Request to architect: log the Typst dependencies in docs/DEPS.md (T4.3)

From: backend-engineer, 2026-12-17. Light process (D14).

`crates/api/Cargo.toml` now depends on `typst`, `typst-pdf` and `typst-layout`, each pinned `=0.15.1`,
as chosen in ADR-0005 and measured in spike T2.8 (`docs/spikes/t2.8-pdf/README.md`; the DEPS.md line
"Not yet added to the workspace (T4.3)" can now say "added to crates/api for T4.3").

Fonts embedded in the binary: Noto Sans Hebrew Regular/Bold and Noto Sans Regular/Bold (OFL-1.1),
copied from the system `fonts-noto-core` package into `crates/api/assets/fonts/` with its copyright
file `LICENSE-noto-OFL-1.1.txt`.

To do on your side: add the entry to `docs/DEPS.md`; run `cargo audit` and `cargo deny check` in the
full run at the end of Phase 5 (not run here: targeted tests only, per the owner's instruction).

## cargo audit findings brought in by Typst (for qa-devops / architect decision)
- RUSTSEC-2026-0194 and RUSTSEC-2026-0195, `quick-xml` 0.38.4 (fixed in >= 0.41.0), pulled by
  `typst-library -> hayagriva -> citationberg` (bibliography / CSL styles). Not reachable in our use
  (Inference): the template never calls `bibliography()` or `xml()`, and the `World` in
  `crates/api/src/pdf.rs` refuses every file except the template and `data.json`. Typst 0.15.1 pins
  quick-xml ^0.38, so no upgrade is possible now. Proposal: ignore both IDs in the audit/deny config
  with this reason until a Typst release moves to quick-xml >= 0.41.
- Unmaintained warnings (allowed): bincode, paste, rustybuzz, ttf-parser, unsafe-libyaml, yaml-rust.
- `cargo deny check licenses bans`: ok.
