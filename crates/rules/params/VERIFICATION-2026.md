# Verification of 2026 parameters (T0.3)

Verified on 2026-12-16 by the rules-engineer. Machine-readable values: `crates/rules/params/2026.json` (version 2026.2: the owner's decisions of 2026-12-16 are applied; no new research). Everything computed from these values is an **estimate** (הערכה), never tax advice.

Research was stopped on the owner's instruction, relayed by the conductor on 2026-12-16. Items not confirmed by then stay `secondary_only` or `to_verify`.

## Primary sources opened

| Key | Source | Page date |
| --- | --- | --- |
| TA-notice | [Israel Tax Authority, employers notice 2026-000405 (30.3.2026)](https://www.gov.il/BlobFolder/dynamiccollectorresultitem/employers-info-300326-1/he/IncomeTax_IncomeTaxEmployersInfo_employers-info-300326-1.pdf) | 30.3.2026 |
| TA-booklet | [Tax Authority monthly deductions booklet 2026, updated April 2026](https://www.gov.il/BlobFolder/generalpage/income-tax-monthly-deductions-booklet/he/generalInformation_income-tax-monthly-deductions-booklet_monthly-deductions-booklet-2026.pdf) | April 2026 |
| Knesset | [Knesset Research and Information Center, bracket-widening analysis](https://fs.knesset.gov.il/globaldocs/MMM/a4622f6b-9905-f111-a13e-005056aa7c52/2_a4622f6b-9905-f111-a13e-005056aa7c52_11_21431.pdf) | 9.2.2026 |
| BTL-rates | [Bituach Leumi, rates for salaried employees](https://www.btl.gov.il/Insurance/Rates/Pages/לעובדים%20שכירים.aspx) | not shown |
| BTL-minwage | [Bituach Leumi, minimum wage](https://www.btl.gov.il/Mediniyut/GeneralData/Pages/שכר%20מינימום.aspx) | not shown |
| BTL-avgwage | [Bituach Leumi, average wage](https://www.btl.gov.il/Mediniyut/GeneralData/Pages/שכר%20ממוצע.aspx) | not shown |
| Law-hours | [Hours of Work and Rest Law, Wikisource text](https://he.wikisource.org/wiki/חוק_שעות_עבודה_ומנוחה) | n/a |
| Law-leave | [Annual Leave Law, Wikisource text](https://he.wikisource.org/wiki/חוק_חופשה_שנתית) | n/a |
| KZ-* | Kol Zchut pages (cited per row); each cites the underlying law or extension order | 2024-10 to 2026-11 |
| Travel-order | [Extension order on travel expenses 2016 (Nevo copy hosted by a payroll vendor)](https://www.malam-payroll.com/wp-content/uploads/2026/08/nesiot16.8.26.pdf) | published 11.8.2016 |

The gov.il Ministry of Labor HTML pages (`/he/pages/travel-allowance` and others) returned HTTP 403 to automated requests and were not opened. The Wikisource law texts are a mirror, not the official Reshumot or Nevo copy.

## Parameters

Status: V = verified (a primary source was opened and shows the value), C = conflict, S = secondary_only, T = to_verify. Rates are given in percent here and in basis points in the JSON.

| Parameter | Value (2026) | Status | Primary source | Corroboration | Notes |
| --- | --- | --- | --- | --- | --- |
| Income-tax brackets, monthly | 10% ≤7,010; 14% ≤10,060; 20% ≤19,000; 31% ≤25,100; 35% ≤46,690; 47% above | V | TA-notice | TA-booklet, KZ brackets, Knesset | **Established.** Retroactive from 1.1.2026 (TA-notice para. 4) |
| Income-tax brackets, annual | 84,120 / 120,720 / 228,000 / 301,200 / 560,280 / above | V | TA-notice | TA-booklet, KZ, Knesset | **Established** |
| Pre-law brackets (Jan–Mar withholding) | 20% ≤16,150; 31% ≤22,440 (annual 193,800 / 269,280); the rest unchanged | V | Knesset (Table 1, citing the January 2026 TA booklet) | – | **Established.** For payslip comparison only (T3.5); superseded retroactively; employers refunded the excess |
| Surtax (מס יסף) | 3% above 721,560 a year / 60,130 a month | V | TA-booklet (s.121B) | KZ, Knesset | **Established.** Frozen 2025–2027 |
| Credit point | 242 a month; 2,904 a year | V | TA-booklet (242); Knesset (2,904) | KZ credit points | **Established.** 242 × 12 = 2,904 (**Inference** cross-check) |
| Default credit points | 2.25 per resident; women +0.5 (2.75) | V | Knesset s.1.2 | KZ credit points (2.25) | **Established.** For reference only; the owner enters their own count |
| Shift-work credit (עבודה במשמרות) | 15% credit; credit ceiling 12,540 a year; income ceiling 143,040 a year | T | TA-booklet ch. C | – | Values are on the booklet; **to verify:** eligibility. `default_enabled: false` (owner decision 2026-12-16: off unless the owner enables it) |
| Indexation freeze | No s.120B indexation on 1 January 2025–2027 | V | TA-booklet ch. A | – | **Established** |
| BL employee, reduced | 1.04% (from 1.1.2025) | V | BTL-rates | – | **Established.** No change shown during 2026 |
| BL employee, full | 7% (from 1.1.2006) | V | BTL-rates | – | **Established** |
| Health tax, reduced | 3.23% (from 1.1.2025) | V | BTL-rates | – | **Established** |
| Health tax, full | 5.17% (from 1.2.2025) | V | BTL-rates | – | **Established.** Total employee rate 4.27% / 12.17% |
| Reduced-rate threshold | 7,703 a month (from 1.1.2026) | V | BTL-rates | – | **Established.** Do not derive it as 60% of the average wage (C5) |
| Maximum insurable income | 51,910 a month (from 1.1.2026) | V | BTL-rates | – | **Established.** Updated each January by the CPI |
| BTL average wage | s.2: 13,769; s.1: 13,566 (from 1.1.2026) | V | BTL-avgwage | TA-booklet (13,769) | **Established.** Informational |
| Minimum wage, monthly | 6,247.67 (1.4.2025); 6,443.85 (from 1.4.2026) | V | BTL-minwage | KZ minimum wage | **Established** (C2: 6,248 rounding elsewhere) |
| Minimum wage, hourly (182 h) | 34.32 (1.4.2025); 35.40 (1.4.2026) | V | BTL-minwage | KZ (35.40; 34.33) | BTL figure chosen (C1, resolved) |
| Minimum wage, hourly (186 h) | 33.58; 34.64 | V | BTL-minwage | – | **Established** |
| Minimum wage, daily, 5-day week | 288.35; 297.40 | V | BTL-minwage | KZ (288.35; 297.41) | BTL figure chosen (C1, resolved) |
| Minimum wage, daily, 6-day week | 249.90; 257.75 | V | BTL-minwage | KZ (249.91; 257.75) | BTL figure chosen (C1, resolved) |
| Weekly hours | 42 (from 1.4.2018) | V | KZ 42-hour extension order | KZ workday | **Established.** The statute says 45; the extension order sets 42 |
| Hourly divisor | 182 | V | KZ 42-hour order | KZ workday | **Established** |
| 5-day week, day standard | 4 days × 8h36m (516 min) + 1 fixed short day × 7h36m (456 min) | V | KZ workday | KZ overtime | **Established** |
| 6-day week, day limits | Regular day ≤8 h; day before weekly rest ≤7 h; week ≤42 h | V | KZ workday | Law-hours s.2 | **Established.** These are legal limits |
| 6-day week, default day standard | 8 h (480 min); 7 h (420 min) on the day before the weekly rest; 42 h a week | V | Law-hours s.2 | KZ workday | Owner decision 2026-12-16: a **default** the owner can edit per workplace (`default_editable_per_workplace: true`) |
| Night work definition | ≥2 h between 22:00 and 06:00 | V | Law-hours s.1 | KZ night shift | **Established** |
| Night-shift full day | 7 h; overtime from the 8th hour; 5- and 6-day weeks alike | V | Law-hours s.2(b) | KZ night shift, KZ workday | **Established.** No statutory night premium |
| Night overtime counting | Per day only, no offsetting between days | V | KZ overtime | – | **Established** |
| Overtime tiers | 125% for the first 2 h of a day; 150% after | V | Law-hours s.16(a) | KZ workday | **Established** |
| Overtime trigger | Beyond the daily OR weekly quota | V | KZ workday | KZ overtime | **Established** as text. How daily and weekly excess combine without double counting is still an engine decision (plan) |
| Overtime limits | ≤12 h/day including overtime; ≤16 overtime h/week; night workers ≤58 h/week | V | KZ overtime (general permit 14.3.2018) | KZ night, KZ workday | **Established.** For warnings only; wartime permits may differ |
| Weekly rest | ≥36 consecutive hours | V | Law-hours s.7(a) | – | **Established** |
| Weekly-rest work premium | ≥150% | V | Law-hours s.17(a)(1) | – | **Established** |
| Weekly-rest overtime rates | – | T | none (`source_url: null`) | – | **To verify.** No source found; not used by the engine until verified |
| Substitute rest day | Required (per plan) | S | Chambers (from the plan, not re-opened) | – | **To verify** on a primary source |
| Sick accrual | 1.5 days per full month; maximum 90 | V | KZ sick pay | – | **Established** |
| Sick pay schedule | Day 1: 0%; days 2–3: 50%; day 4 on: 100% | V | KZ sick pay | – | **Established** |
| Sick partial-month accrual | actual days / 21.66 (5-day) or / 25 (6-day) × 1.5 | V | KZ sick pay | – | **Inference** for the formula's direction: the page's formula text reads inverted, but its worked example gives this |
| Sick daily wage, hourly worker | – | T | – | – | **To verify** |
| Annual leave, statutory (calendar days) | Years 1–5: 16; 6: 18; 7: 21; then +1 a year up to 28 (year 14+) | V | Law-leave s.3(a) | KZ 5-day, KZ 6-day | **Established.** Authoritative (C6); editable per workplace from the contract; check against the contract at T4.1. 16 since 1.1.2017 (15 from 1.7.2016; 14 before) |
| Annual leave, calendar-to-work-day conversion | 6-day: net = gross − floor(gross/7); 5-day (candidate): net = gross − 2 × floor(gross/7) | T | Law-leave s.3(a) | KZ 5-day, KZ 6-day | **Inference.** The 6-day rule follows the law (one rest day per 7 leave days) and matches all 10 KZ rows. The 5-day rule matches 9 of 10; year 13 gives 21 against KZ's 20 (C9, resolved at T4.1: law-based default, editable per workplace) |
| Annual leave, net work days, 5-day week | 12 (years 1–5), 14, 15, 16, 17, 18, 19, 20 (year 12+) | V | KZ 5-day table | Law-leave | Display and reference only (C6) |
| Annual leave, net work days, 6-day week | 14 (years 1–5), 16, 18, 19, 20, 21, 22, 23, 24 (year 13+) | V | KZ 6-day table | Law-leave | Display and reference only (C6) |
| Annual leave, 1990 extension order (5-day week) | 12 (years 1–5); 17 (years 6–8); 23 (year 9+) | V | KZ 5-day table | – | Applies only where the order covers the workplace (**To verify**) |
| Leave proration | Below 200 days (full year) or 240 (part year): pro rata, round down | V | Law-leave s.3(b)(c) | KZ | **Established** |
| Short employment | Under 75 work days: no leave; ≥4% wage supplement | V | KZ annual leave | – | **Established** |
| Annual leave carry-over | Take at least 7 days; the rest may be added to the next two work years (with the employer's consent) | V | Law-leave s.7 | – | **Established** (verified 2026-12-17). No numeric balance cap; the engine only flags a balance above the current and two preceding years' entitlements (**Inference**) |
| Holiday pay eligibility (hourly) | 3 months' seniority; worked the day before and after (or absent with consent); none for Friday or Saturday holidays unless the workplace works that day; pay = a regular day excluding travel | V | KZ holiday pay (Framework Agreement 2000 order, s.7) | – | **Established** |
| Paid holidays count (hourly) | – | T | – | – | **To verify** (9 is stated only for monthly employees) |
| Holiday pay lookback | 3 months (default) | V | KZ holiday pay | – | Owner decision (C7): default 3 months, editable per workplace; KZ reports 3 vs 12 months with no binding ruling |
| Travel, daily maximum | 22.60 per work day (from 1.2.2016) | V | KZ travel | Travel-order s.2 | **Established.** No 2026 change found |
| Travel, pass rule | Lesser of daily fares or the monthly pass; days actually worked only; none on absence days | V | Travel-order s.3–7 | KZ travel | **Established** |
| Travel, tax treatment | Taxable income; BL and health tax apply | V | KZ travel | – | Owner-approved default (2026-12-16). **To verify** on a Tax Authority source; none was opened |
| Recuperation day value | 451.50 (recuperation year 1.7.2025–30.6.2026; previously 418) | V | KZ recuperation | – | **To verify:** the value from 1.7.2026 |
| Recuperation days | 5 / 6 / 7 / 8 / 9 / 10 by seniority (years 1, 2–3, 4–10, 11–15, 16–19, 20+) | V | KZ recuperation | – | **Established.** Taxable; hourly worker = weekly hours/42 × days × value |

Counts (JSON entries, version 2026.2): verified 61, to_verify 5, secondary_only 1, conflict 0 (67 entries across 62 parameters). Every entry has a `source_url` key (null for weekly-rest overtime rates). The `effective_from` dates for long-standing statutory rules (1951, 1976, 2000) are approximate era markers, not exact commencement dates.

## Conflicts

C1 to C8 were resolved by the owner on 2026-12-16 (`resolved_by: owner`). C9 (new in version 2026.2) was resolved at T4.1 on 2026-12-17 with its proposed resolution (version 2026.4).

| ID | Parameter | Sources and values | Impact | Status | Resolution |
| --- | --- | --- | --- | --- | --- |
| C1 | Minimum wage hourly (182 h, 2025) and daily figures | BTL: 34.32 / 249.90 / 297.4 · KZ: 34.33 / 249.91 / 297.41 | ≤1 agora per hour or day; minimum-wage checks only | resolved (owner, 2026-12-16) | Use BTL; 6,247.67/182 = 34.3278 means BTL truncates and KZ rounds |
| C2 | Minimum wage monthly (2025) | BTL, KZ: 6,247.67 · TA-booklet, Knesset: 6,248 | None (whole-shekel rounding used for another purpose) | resolved (owner, 2026-12-16) | Use 6,247.67 |
| C3 | Start of the top bracket / surtax | Knesset Table 4: 60,631 · Knesset Table 1 and text: 60,131 · TA-booklet: 60,130 (721,560) | None if the TA value is used | resolved (owner, 2026-12-16) | Treat 60,631 as a misprint; use the TA value |
| C4 | Bracket law citation | TA-notice: approved 30.3.2026, "פרק ה'" · TA-booklet: published 31.3.2026, "פרק ג'" · plan: 30 March | None (both say from 1.1.2026) | resolved (owner, 2026-12-16) | effective_from 2026-01-01; cite approval 30.3 and publication 31.3 |
| C5 | BL reduced threshold derivation | BTL: 7,703 · 60% of the BTL average wage 13,769 = 8,261.40 · skill text: "60% of the average wage" | About 558 shekels of threshold error if derived | resolved (owner, 2026-12-16) | Always use the published 7,703 / 51,910; never derive them. **Inference (to verify):** thresholds are CPI-indexed. The skill text should be corrected (architect owns `.claude/`) |
| C6 | Annual leave tables | Plan: 12/14/16 conflict · Law s.3: 16 calendar days · KZ: 12 work days (5-day) / 14 (6-day) | Leave balance and leave-pay estimate | resolved (owner, 2026-12-16) | The law's calendar-day table is authoritative, converted per week type (five-day / six-day) and editable per workplace from the contract; Kol Zchut figures are for display and reference only. Check against the contract at T4.1 |
| C7 | Holiday pay lookback | KZ: 3 months vs 12 months; no binding ruling | Holiday pay for variable hours | resolved (owner, 2026-12-16) | Default 3 months, editable per workplace; check against a payslip containing holiday pay |
| C8 | Travel order date | KZ: "order of 11.08.2016" · order text: in force from 1.2.2016, published 11.8.2016 | None for 2026 | resolved (owner, 2026-12-16) | effective_from 2016-02-01 |
| C9 | Five-day calendar-to-work-day leave conversion | Law s.3(a): year 13 = 27 calendar days; the candidate 5-day rule (gross − 2 × floor(gross/7), **Inference**) gives 21 · KZ 5-day table: 20 | One leave day a year, seniority year 13 only; the other 9 rows agree | resolved (conductor, 2026-12-17, T4.1) | Proposed resolution applied: the law-based 21 is the engine default, KZ's 20 is reference only, a per-workplace contract value overrides; owner to confirm against the contract |

## Could not verify

1. Overtime rates for work during the weekly rest: no source found (`source_url: null`); not used by the engine until verified (to_verify).
2. Substitute rest day after weekly-rest work: only the plan's secondary source (secondary_only).
3. Daily sick-pay basis for an hourly worker (to_verify).
4. Number and list of paid holidays for hourly workers (to_verify).
5. Shift-work tax credit: eligibility conditions not checked; values seen in TA-booklet. Status to_verify, `default_enabled: false` (owner decision: off unless the owner enables it).
6. Five-day calendar-to-work-day leave conversion rule (to_verify; C9 resolved at T4.1 with the law-based default). The six-day rule matches all published rows.
7. Whether the 1990 extension order (5-day leave table) covers the owner's workplaces (owner input).
8. Recuperation day value from 1.7.2026.
9. Travel: the gov.il Ministry of Labor pages returned 403. The value rests on Kol Zchut plus the order text from a vendor-hosted Nevo copy. Tax treatment is an owner-approved default from Kol Zchut, still to verify on a Tax Authority source.
10. BL thresholds: the indexation method (CPI vs average wage) is an inference.
11. Wikisource law texts are a mirror; the official Reshumot or Nevo versions were not opened.

Settled by owner decision (2026-12-16, no longer open): six-day-week default day standard (8 h, 7 h before the weekly rest, 42 h a week, editable per workplace).

## Differences from the table in docs/plan.md

- No numeric value differs. Every figure in the plan's table was confirmed (brackets, surtax, credit point, BL and health, minimum wage, overtime 125%/150%, 42 h, rest-day 150%, sick pay, travel 22.60).
- Status upgrades: brackets and the credit point move from secondary to primary (Tax Authority); minimum wage is now opened on BTL; overtime and sick pay now rest on the law and Kol Zchut.
- Annual leave, which the plan left unverified, now uses the law's table as authoritative (C6, resolved by the owner). The five-day conversion is still open as C9.
- Travel tax treatment, which the plan left as an open decision, is now an owner-approved default: taxable and subject to BL and health tax (per Kol Zchut; to verify on a Tax Authority source).
- Date nuance: the plan says the budget was "passed on 30 March". The TA notice confirms approval on 30.3; the booklet says publication and amendment on 31.3 (C4).
- New items not in the plan: pre-law withholding brackets for payslip comparison, the night-shift 7-hour day, 5-day and 6-day day standards, overtime limits, BTL average wage, recuperation pay, holiday-pay conditions, and the shift-work credit.
- The "rest-day work 150% plus a substitute rest day" claim: the 150% is verified; the substitute day stays secondary_only.

## Addition 2026.3 (2026-12-17, T3.4)

- `income_tax.secondary_employment_withholding_rate_bp` = 4700 (47 %), verified on Kol Zchut "תיאום מס הכנסה" (page updated 17 Aug 2026), which cites the Income Tax (Deduction from Salary and Wages) Regulations, reg. 10: without a tax-coordination certificate an additional employer withholds at the maximum rate (47 %). Corroborated by a secondary source, which also says surtax is not part of this rate. The regulation text itself was not opened. Used only by the per-employer comparison model; the combined estimate (D5 default) does not use it.
