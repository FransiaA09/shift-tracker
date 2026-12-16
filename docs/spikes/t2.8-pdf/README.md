# Spike T2.8: Hebrew RTL PDF with Typst (ADR-0005)

Result: **Typst passes; Chromium fallback not needed.** Run 2026-12-16 by the conductor.

Standalone crate (`typst`, `typst-pdf`, `typst-layout` 0.15.1). `src/main.rs` implements `World` with
exactly two files (the template and `data.json`), four embedded fonts, no disk, no network, no clock.

| ADR-0005 check | Result |
| --- | --- |
| 1 Sample page (title, shift table, `08:00–16:30`, 125%/150%, ₪ with separators, negative adjustment, mixed Hebrew/Latin name) | `sample.pdf`, `sample-page.png` |
| 2 Text extraction | `pdftotext -layout`: Hebrew in logical order with bidi marks; `₪1,234.50`, `-₪120.00`, `08:00–16:30`, `125%` intact |
| 3 Visual check | `sample-page.png` checked by the conductor |
| 4 Fonts | Noto Sans Hebrew + Noto Sans (Latin/digits; Hebrew font has ₪ but no digits), OFL; `pdffonts`: all embedded and subset |
| 5 Measurements | render ~6 ms; peak RSS 23 MB; stripped spike binary 41 MB (fonts ~1 MB of it); 372 crates in `cargo tree` |
| 6 Template injection | workplace name `... #set text(red) ]] #panic("x")` printed literally (data comes via `json()`) |
| 7 Determinism | two renders byte-identical (`cmp`) |

Lesson for T4.3: inside an RTL paragraph, wrap every number, time range and amount in an LTR box
(`#let n(x) = box(text(dir: ltr, x))`). Without it `08:00–16:30` renders as `16:30–08:00` and a minus sign
jumps to the wrong side. Known cosmetic: centred lines in RTL need a check in the real layout.
