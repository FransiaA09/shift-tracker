---
name: hebrew-rtl-ui
description: Hebrew right-to-left UI and PDF conventions for the shift-tracker project. Use when writing or reviewing anything in apps/web/ (components, CSS, he.json strings, dates, money formatting) or the Hebrew PDF template and font setup in crates/api/.
---

# Hebrew RTL UI conventions

## Layout
- Root: `<html lang="he" dir="rtl">`. Never set `dir` per component except for isolated LTR content.
- CSS logical properties only: `margin-inline-start`, `padding-inline-end`, `inset-inline-start`, `border-inline-*`, `text-align: start`. Never `left`, `right`, `margin-left`, `float: left`. A lint rule enforces this.
- Icons that imply direction (arrows, chevrons, "back") are mirrored; clocks, the fingerprint art and charts' time axes are not.
- Touch targets ≥ 44 × 44 px.

## Strings (`apps/web/src/he.json`)
- Every user-visible string lives in `he.json`, keyed by screen and purpose (`clock.hold_to_start`). No Hebrew literals in components; no English UI text.
- Address the user consistently; agree on gender form once (owner preference) and apply it everywhere. Register: plain, polite, short.
- Interpolate with named placeholders (`{hours}`), never concatenation.
- Net figures are labelled "הערכה" (estimate); never tax advice.

## Numbers, money, dates
- Money from the server is integer agorot; format with `Intl.NumberFormat('he-IL', { style: 'currency', currency: 'ILS' })` after dividing by 100 in one helper.
- Dates and times: `Intl.DateTimeFormat('he-IL', { timeZone: 'Asia/Jerusalem' })`; Sunday-first week; Hebrew date via `calendar: 'hebrew'` next to the Gregorian date (D9).
- Mixed Hebrew + numbers: wrap numbers, times and currency in `<bdi>` (or `unicode-bidi: isolate`) so `₪1,234.50` and `08:00–16:30` never reorder. Use U+2013 for ranges inside isolated spans.

## PDF
- Embed an open-licence Hebrew font (subset) in the template; no remote fonts.
- Verify by text extraction (logical order, ₪ and digits intact) and by page images.

## No third parties
- Fonts, icons and images are self-hosted. No CDN, analytics, ads or tracking.
