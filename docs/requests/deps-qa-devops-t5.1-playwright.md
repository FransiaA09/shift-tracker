# Request to architect: log the Playwright dependency in docs/DEPS.md (T5.1)

From: qa-devops, 2026-12-17. Light process (D14).

| Field | Value |
| --- | --- |
| Package | `@playwright/test` (dev only, `tests/e2e/package.json`; lockfile `tests/e2e/pnpm-lock.yaml`) |
| Pinned version | `1.64.1` exact; pulls `playwright@1.64.1` and `playwright-core@1.64.1` (no other dependencies) |
| Why this version | Its `browsers.json` names Chromium and headless shell revision 1248, the builds already cached in `~/.cache/ms-playwright`, so no browser download |
| Maintainers (npm) | pavelfeldman, yurys, dgozman-ms, microsoft-oss-releases, microsoft1es (Microsoft) |
| Published | 2026-10-14 (1.64.1) |
| Install scripts | None in the three packages; installed with `pnpm install --ignore-scripts` anyway |
| Integrity | `sha512-IaYGml/nSOiZWROfPtuIL7neuu9qDOZ3TNvNljUIrhDMxiGTgPjzj/g9p9RxpS2tSepPDRY+UwAaEeiKtUvIAg==` |
| Licence | Apache-2.0 |

Not shipped in any image or in the web bundle. `pnpm audit` for `tests/e2e` runs in the full Phase 5 run.
