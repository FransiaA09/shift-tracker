# Architecture decision records

Every ADR stays **Proposed** (ADRs 0001–0006 were accepted by the owner on 2026-12-16) until the owner approves it at a gate (ADRs for Phase 0 are approved at G0). The architect never approves its own ADR. Claims are labelled Established, Inference or To verify (rule 4).

| No. | Title | Status | Proposal in one line |
| --- | --- | --- | --- |
| [0001](0001-stack.md) | Stack, OpenAPI generation and Rust coverage tool | Accepted 2026-12-16 | Pinned stable Rust workspace (axum + tokio, sqlx + SQLite), React + Vite + strict TS PWA; utoipa generates `api/openapi.json`, openapi-typescript generates web types; cargo-llvm-cov for coverage. |
| [0002](0002-hosting-and-tunnel.md) | Hosting, tunnel and the Vercel rewrite | Accepted 2026-12-16 | Tailscale Funnel as the tunnel behind the Vercel `/api/*` rewrite (secret header, rewrite caching off, no analytics or drains); Cloudflare Tunnel as fallback; Tailscale-only (no Vercel) put to the owner. |
| [0003](0003-authentication.md) | Authentication, sessions and recovery | Accepted 2026-12-16 | Built-in password login (Argon2id above the OWASP minimum), 256-bit session token stored as SHA-256 in a `__Host-` strict cookie, persistent growing delay, single-use base32 recovery phrase (D6), console reset; passkeys later, email recovery deferred. |
| [0004](0004-rules-engine-placement.md) | Rules-engine placement | Accepted 2026-12-16 | The Rust rules crate runs on the server only; the offline clock stores times only; screen, snapshot and PDF share one implementation. |
| [0005](0005-pdf-engine.md) | PDF engine for the monthly Hebrew report | Accepted 2026-12-16 | Spike T2.8 tries Typst first (in-process, no browser) and falls back to headless Chromium (the plan's default) against one shared RTL checklist. |
| [0006](0006-chart-library.md) | Chart library for the dashboard | Accepted 2026-12-16 | Hand-drawn accessible SVG React components with no library; Chart.js via a new ADR only if needs grow. |
