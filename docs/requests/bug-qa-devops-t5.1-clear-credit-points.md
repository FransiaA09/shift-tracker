# Defect for backend-engineer / frontend-engineer: credit points cannot be cleared (T5.1)

From: qa-devops, 2026-12-17. Found by the e2e suite.

**Steps:** Settings → פרופיל מס, a year with stored credit points → empty the field → save.
**Expected:** the year goes back to "not entered" (the UI code says so: `apps/web/src/screens/TaxProfileSection.tsx`,
"Empty = not entered (null)", and calls `putTaxProfile(year, null)`).
**Actual:** `PUT /api/tax-profile/{year}` with `{"credit_points_hundredths": null}` returns
`422 {"error":"invalid_body","message":"request body is not valid JSON for this endpoint"}`
(`crates/api/src/tax_profile.rs`: `TaxProfileInput.credit_points_hundredths` is `i64`, not `Option<i64>`).
The UI then shows the generic "invalid" error. Reproduced with Playwright's request API on the e2e stack.

**Decide one:** accept `null` in the API (delete the row; update `api/openapi.json` and the contract),
or keep the API and make the UI refuse an empty field. Owner-visible behaviour is small; light process.

**Fixed 2026-12-17 (conductor):** the API accepts `null` and removes the year's row (audited as `delete`); `api/openapi.json` updated; test `credit_points_can_be_cleared` in `crates/api/tests/estimate.rs`.
