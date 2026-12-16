# ADR-0005: PDF engine for the monthly Hebrew report

- **Status:** Accepted by the owner on 2026-12-16 (gate G0), with the proposed answers to the open questions below.
- **Date:** 2026-12-16
- **Task:** T0.4 (spike T2.8 and report T4.3 by backend-engineer)
- **Deciders:** owner (approval), architect (proposal)

Evidence labels (rule 4): **Established** (source cited), **Inference** (reasoning given), **To verify** (check and owner named).

## Context

Each closed month is frozen into a `month_snapshot` row and a Hebrew RTL PDF rendered **from that snapshot** (plan, "How a shift travels", step 4; requirement 13). The PDF mixes Hebrew text with numbers, shekel amounts (`₪1,234.50`), times (`08:00–16:30`) and percentages. Right-to-left order and number placement are a named risk (plan, "Risks": "Hebrew PDF renders badly"). The plan's default is headless Chromium bundled in the image, "to be proven by a spike in Phase 2", with a Rust PDF crate as the alternative if Chromium proves too heavy. The container runs as a non-root user with a read-only filesystem except the data volume (plan, "Security baseline"). Fonts are self-hosted and embedded (the `hebrew-rtl-ui` skill).

## Decision drivers

1. **Correct Hebrew RTL with mixed numbers**, checked by text extraction (logical order) and page images (T2.8 criterion).
2. Attack surface inside the container: the server already holds all of the owner's pay data.
3. Image size and memory on the owner's computer.
4. Font embedding with an open licence and offline operation (no remote fonts).
5. Determinism: the same snapshot gives the same PDF, so a revision can be compared with the original.
6. Dependency surface (rule 6).

## Options considered

### Option 1: Headless Chromium in the container (plan default)

- Pros: a full browser text engine, so Unicode bidi, shaping and CSS (`direction: rtl`, `unicode-bidi: isolate`) behave as on screen. One HTML/CSS skill set for the UI and the report (Inference). Rust drivers exist and are maintained: `chromiumoxide` 0.9.1 (2026-02-25) and `headless_chrome` 1.0.22 (2026-06-11) (Established, crates.io API).
- Cons: the largest attack surface of the options. A whole browser runs inside the server container, and browser security releases are frequent, so the image needs rebuilding often (Inference). Image size and memory are the largest; the exact size is To verify in T2.8. Running Chromium as non-root on a read-only filesystem usually needs a writable temporary directory and sandbox decisions (often `--no-sandbox` in containers), which weakens isolation (Inference; To verify in T2.8). Network access from the renderer must be blocked so a template can never fetch a remote resource (Inference).

### Option 2: Typst compiled in as a Rust library (`typst` + `typst-pdf`)

- Pros: no external process and no browser. The compiler reads files only through a `World` interface that we implement, so it can be given exactly one template and one font and nothing else (Inference from the library design; To verify in T2.8). Actively released: `typst` and `typst-pdf` 0.15.1 (2026-07-17) (Established, crates.io API). RTL support is documented: the `dir` parameter takes `auto` (inferred from `lang`), `ltr` or `rtl` and "gives the bidirectional reordering algorithm the necessary information to correctly place punctuation and inline objects". "Individual runs of text are automatically layouted in the correct direction", and setting the dominant direction is recommended for Hebrew (Established, Typst `text` reference). Fonts are chosen by family, with fallback that can be disabled (Established, same page). Embedding in the output PDF is To verify in T2.8.
- Cons: a large dependency tree compiled into the API binary, with proc macros and build scripts (Inference; counted with `cargo tree` in T2.8). The library API is less stable than the Typst language. The convenience wrapper `typst-as-lib` 0.18.0 is a separate third-party crate (Established, crates.io API) and is not proposed: we implement `World` directly (Inference: one fewer maintainer to trust). **Template injection risk:** user text such as workplace names and notes must be passed as data (a JSON input read by the template), never pasted into Typst markup (Inference). Correct handling of mixed numbers in Hebrew lines is documented only in general terms and is To verify in T2.8.

### Option 3: Pure Rust PDF crate (`printpdf` or `genpdf`)

- `printpdf` 0.13.2, published 2026-12-14 and maintained (Established, crates.io API). Whether it does Hebrew shaping and bidi reordering is To verify. If it does not, we would have to run the Unicode bidi algorithm ourselves and lay out every line (Inference; the plan says "right-to-left support needs manual work").
- `genpdf` 0.2.0, last published 2021-06-17 (Established, crates.io API): **excluded as unmaintained** (rule 6).
- Pros: smallest image and attack surface. Cons: we would own bidi and layout correctness, the highest risk for driver 1.

### Option 4: Client-side print (browser "Save as PDF" from a print-styled page)

- Pros: no PDF code on the server; the phone's own browser renders RTL.
- Cons: the server cannot store the PDF automatically at month close (requirement 13 and `month_snapshot.pdf_blob`), so the owner would have to print and upload it. Output depends on the device and browser version, so it is not deterministic (driver 5). Saving to PDF on Android is a manual print dialog (Inference). It suits a "print this screen" feature, not the archived report.

### Comparison

| Driver | 1 Chromium | 2 Typst | 3 printpdf | 4 Client print |
| --- | --- | --- | --- | --- |
| Hebrew RTL + mixed numbers | strongest (browser engine; Inference) | documented bidi; mixed numbers To verify | manual work likely (To verify) | strong, but device-dependent |
| Attack surface | largest | small (library, no network, controlled file access; Inference) | smallest | none on server |
| Image size | largest (To verify) | binary grows (To verify) | smallest | none |
| Determinism | good if fonts pinned (Inference) | good (Inference) | good | poor |
| Stored automatically at close | yes | yes | yes | no |

## Proposed decision

**Typst (option 2) is the first candidate in spike T2.8, and headless Chromium (option 1, the plan's default) is the fallback.** The spike adopts Typst only if every check below passes. Otherwise it falls back to Chromium and repeats the same checks. This reverses the order of the plan's default, so it is a proposal under rule 9 that the owner accepts or rejects at G0. If rejected, T2.8 starts with Chromium as planned.

Spike T2.8 acceptance checks (both engines are judged by the same list):

1. A sample page with a Hebrew title, a table of shifts (`08:00–16:30`, durations, `125%` and `150%` tiers), shekel amounts with thousands separators and agorot, a negative adjustment and a workplace name mixing Hebrew and Latin letters.
2. Text extraction (the `anthropic-skills:pdf` skill or `pdftotext`) yields Hebrew in logical order, with `₪` and digits intact and not reversed.
3. Page images checked visually by the owner or conductor.
4. The font is embedded and subset, open licence, with glyphs for Hebrew, digits and `₪` (U+20AA); candidates such as Noto Sans Hebrew are To verify for licence and coverage.
5. Measurements recorded: image size difference, render time, peak memory and the number of added crates (`cargo tree`), each logged in `docs/DEPS.md`.
6. User text reaches the template only as data. A test feeds a workplace name containing template syntax and shows that it is printed literally.
7. Rendering the same snapshot twice gives identical text output.

## Consequences

- If Typst passes: no browser in the server container, a smaller attack surface and image, and PDFs produced in-process (Inference). Cost: a large Rust dependency tree to vet, and a template language the team must learn.
- If Chromium is needed: a bigger image and more frequent rebuilds for browser security fixes. The container must give Chromium a writable temporary directory while keeping the rest read-only, and block the renderer's network access.
- In both cases the PDF is rendered from `month_snapshot`, never recomputed (ADR-0004), and stored with the snapshot's `params_version`.
- Client-side print (option 4) may still be offered later as a convenience view. It is never the archived report.

## Open questions for the owner

1. Accept Typst as the first candidate for the spike, with Chromium as the fallback? This reverses the plan's order (rule 9).
2. Any font preference for the report (for example, matching the app's UI font)? Otherwise the spike picks an open-licence Hebrew font that covers `₪`.

## Sources (opened 2026-12-16)

- Typst, `text` reference (dir, lang, font, fallback): https://typst.app/docs/reference/text/text/
- crates.io API: https://crates.io/api/v1/crates/typst, …/typst-pdf, …/typst-as-lib, …/printpdf, …/genpdf, …/chromiumoxide, …/headless_chrome
- `docs/plan.md` ("Architecture and stack": PDF row; "Risks"; "Security baseline"); `.claude/skills/hebrew-rtl-ui/SKILL.md` (PDF section)
