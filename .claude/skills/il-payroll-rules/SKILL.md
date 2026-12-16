---
name: il-payroll-rules
description: Israeli payroll and tax parameter rules for the shift-tracker project. Use when reading, verifying or editing crates/rules/params/*.json, ranking sources for Israeli tax, Bituach Leumi, minimum wage, overtime, leave or travel parameters, or labelling evidence.
---

# Israeli payroll rules: parameters, sources, evidence

## Parameter file format (`crates/rules/params/<year>.json`)

Every value is an object, never a bare number:

```json
{
  "value": 7010,
  "unit": "ILS_per_month",
  "effective_from": "2026-01-01",
  "status": "verified",
  "source_url": "https://...",
  "source_type": "primary",
  "source_title": "...",
  "verified_at": "2026-12-16",
  "corroborated_by": ["https://..."],
  "notes": "..."
}
```

- `status`: `verified` (a primary source was opened and shows the value) · `secondary_only` (only secondary sources show it) · `to_verify` (not confirmed) · `conflict` (sources disagree; see `conflicts`).
- Money thresholds in shekels in the file; the engine converts to integer agorot on load. Percentages as `"rate_bp"` (basis points, integer) to avoid floats: 1.04 % = 104.
- Top-level `conflicts` array: `{ "parameter", "sources": [{url, value}], "impact", "proposed_resolution", "status": "open" }`. A conflict is never resolved without the owner.
- A mid-year change is a second entry with a later `effective_from`, not an overwrite.

## Source ranking (highest first)

1. Law and regulation text; Israel Tax Authority (gov.il/he/departments/taxes); Bituach Leumi (btl.gov.il); Ministry of Labor (gov.il); Kol Zchut (kolzchut.org.il, maintained with government data, treat as primary-adjacent and cite the underlying law it names).
2. Big-4 and CPA firm summaries (PwC, Deloitte, KPMG, EY), law-firm client updates.
3. Press and blogs: corroboration only, never the sole source.

Prefer Hebrew government pages; English pages can lag. Record the page's own "updated" date when shown.

## Evidence labels (rule 4)

- **Established** — with a source URL you opened.
- **Inference** — with the reasoning (for example "monthly bracket × 12").
- **To verify** — not yet confirmed; the app shows an "unverified" banner for it.

## Pitfalls

- Bituach Leumi and health tax use a reduced-rate threshold and a ceiling that change every January; always use the **published** monthly values from Bituach Leumi as stored in the params file, never derive them from the average wage (conflict C5 in `crates/rules/params/2026.json`: the derivation does not match the published threshold); brackets and the credit-point value are indexed every January and can change mid-year by legislation (2026: widened by the budget passed on 30 March, applied from January).
- Overtime: the statutory day is shorter for night work and differs for five- versus six-day weeks; weekly limits apply too (D7).
- Travel: the employer's daily obligation is separate from its income-tax treatment.
- Credit points are applied once across all employers in the combined estimate (D5).
