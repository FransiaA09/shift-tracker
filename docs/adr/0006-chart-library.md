# ADR-0006: Chart library for the dashboard

- **Status:** Accepted by the owner on 2026-12-16 (gate G0), with the proposed answers to the open questions below.
- **Date:** 2026-12-16
- **Task:** T0.4 (used in T4.4 and T4.5 by frontend-engineer)
- **Deciders:** owner (approval), architect (proposal)

Evidence labels (rule 4): **Established** (source cited), **Inference** (reasoning given), **To verify** (check and owner named).

## Context

The home dashboard shows income before and after tax and hours per workplace, by week and by month (requirement 13, T4.4); the yearly view adds a twelve-month series (T4.5). The plan's charts row asks for "one light chart library chosen in an ADR, styled by the `dataviz` skill, workplace colours validated for contrast", with hand-drawn SVG as the alternative. frontend-engineer may not add a UI library without an ADR. The UI is Hebrew RTL with logical CSS properties. The `hebrew-rtl-ui` skill says charts' time axes are **not** mirrored. The build check forbids third-party scripts and network calls, and the CSP allows only the app's own origin. Accessibility target: WCAG 2.1 AA (T5.2).

The chart types needed are few (Inference from requirements 10, 11 and 13): grouped bars (gross vs estimated net per period), stacked bars (hours per workplace per period), and possibly a simple line for the yearly trend.

## Decision drivers

1. RTL correctness: Hebrew labels and tooltips in logical order, numbers isolated, the time axis kept left-to-right.
2. Accessibility: screen-reader text and a non-colour cue, because workplaces are told apart by colour.
3. Bundle size on the phone.
4. No network calls, no telemetry, permissive licence, active maintenance (rule 6).
5. Styling control for the `dataviz` skill and the workplace colours.

## Options considered

Sizes are full-package figures from bundlephobia (minified / gzip); a tree-shaken build can be smaller (Inference, To verify at T4.4).

| Option | Licence, maintenance (registry) | Size min / gzip | Rendering | RTL | Accessibility |
| --- | --- | --- | --- | --- | --- |
| uPlot 1.6.32 | MIT; 1 maintainer; last publish 2025-03-14 | 50.8 KB / 21.9 KB | Canvas | No RTL option seen (To verify) | Canvas text is invisible to screen readers; a fallback is needed (Inference) |
| Chart.js 4.6.3 | MIT; 5 maintainers; published 2026-12-06 | 217 KB / 73.6 KB | Canvas | Legend `rtl: true` renders "from right to left"; `textDirection` forces `'rtl'` on the canvas (Established, Chart.js legend docs); tooltip equivalent To verify | Canvas; a fallback is needed (Inference) |
| Apache ECharts 6.1.0 | Apache-2.0; 9 maintainers; published 2026-05-19 | 1,115 KB / 368 KB | Canvas or SVG (SVG renderer To verify) | Not mentioned on the accessibility page (To verify) | Auto-generated `aria-label` description and decal patterns "in addition to color" (Established, ECharts ARIA handbook) |
| visx (`@visx/shape` 4.0.0, `@visx/xychart` 4.0.0) + d3 modules | MIT (visx), ISC (d3); visx published 2026-06-11, d3 2026-11-03 | shape 35.6 / 10.7 KB; xychart 151.7 / 50.3 KB (16 deps); d3-scale 51.1 / 17.6 KB | SVG in React | SVG text is DOM text, so `direction` and `unicode-bidi` apply (Inference) | Real elements that can carry ARIA (Inference) |
| Hand-drawn SVG React components | none (our code) | 0 KB of library; our component code only | SVG in React | Full control; axis direction chosen explicitly | Full control: `<title>`/`<desc>`, a hidden data table, patterns |

Registry facts (licence, maintainers count, publish date): Established, npm registry. Sizes: Established, bundlephobia API, 2026-12-16. For reference, Recharts 3.11.3 is 661 KB / 178 KB (Established, bundlephobia); it was not shortlisted on size.

### Trade-offs in short

- **uPlot**: smallest library, but canvas, no RTL handling, one maintainer and no release in about 21 months (Established dates; the maintenance concern is Inference).
- **Chart.js**: mature, with explicit RTL legend options. Still canvas, so accessibility needs a parallel table. About 74 KB gzip before tree-shaking.
- **ECharts**: the best built-in accessibility (aria description, decals). It is the heaviest by far, which is excessive for two or three chart types (Inference).
- **visx + d3**: SVG React primitives with good control. Several packages to vet (xychart pulls 16 dependencies).
- **Hand-drawn SVG**: no dependency and full RTL and accessibility control. We write and test the scales, axes, ticks and tooltips ourselves (estimate: a few hundred lines, Inference).

## Proposed decision

**Hand-drawn SVG React components** (bar, grouped bar, stacked bar and, if T4.5 needs it, a line) with no chart library. The plan's default is "one light chart library", with hand-drawn SVG listed as its alternative. Choosing the alternative is therefore a proposal under rule 9 for the owner to accept at G0.

Reasons (Inference unless marked): the dashboard needs few chart types; no dependency means no supply-chain vetting and no hidden network or telemetry code; SVG text is DOM text, so Hebrew labels obey the page's bidi rules and numbers can be wrapped in `<bdi>`-equivalent isolation; accessibility is built in rather than bolted on beside a canvas.

Rules for the components (frontend-engineer, T4.4):

1. **Time axis left to right** (oldest left) even in RTL, per the `hebrew-rtl-ui` skill. Category axes of workplaces follow reading order (right to left).
2. Every chart has `role="img"`, a Hebrew `<title>` and `<desc>` from `he.json`, and a visually hidden data table with the same numbers. Bars are reachable by keyboard and show their value on focus as well as on hover.
3. Workplace colours come from the design tokens, validated by the `dataviz` skill for contrast against the background (WCAG 2.1 AA non-text contrast, 3:1; Inference: the relevant criterion for graphical objects, To verify in T5.2). A second cue (pattern or direct label) is used when two workplace colours are hard to tell apart.
4. Values come from the API in agorot and minutes and are formatted by the shared helpers. Charts never compute pay (ADR-0004).
5. Pure functions for scales and ticks, unit-tested with Vitest; chart output covered by the axe check.

**Fallback:** if T4.4 shows the component code growing past simple bars (for example interactive zoom or many series), switch to Chart.js through a new ADR (tree-shaken, `rtl`/`textDirection` set, plus the hidden data table).

## Consequences

- Zero added runtime dependencies, so no network calls from charts and nothing to vet under rule 6.
- More code owned by frontend-engineer, with its own tests; scope is limited to the listed chart types.
- Accessibility and RTL are under our control and covered by T5.2 and T5.4.
- Any later wish for richer charts goes through a new ADR rather than a quiet library addition.

## Open questions for the owner

1. Accept hand-drawn SVG (no library) instead of the plan's default "one light chart library"? The trade-off is more of our own code against zero dependencies.
2. Is a twelve-month line chart needed in the yearly view (T4.5), or are bars enough?

## Sources (opened 2026-12-16)

- Chart.js, Legend configuration (`rtl`, `textDirection`): https://www.chartjs.org/docs/latest/configuration/legend.html
- Apache ECharts, ARIA best practices: https://echarts.apache.org/handbook/en/best-practices/aria/
- npm registry: https://registry.npmjs.org/uplot, …/chart.js, …/echarts, …/@visx/xychart, …/@visx/shape, …/d3, …/d3-scale, …/d3-shape, …/recharts
- bundlephobia API: https://bundlephobia.com/api/size?package=uplot@1.6.32 (and the same endpoint for chart.js@4.6.3, echarts@6.1.0, @visx/xychart@4.0.0, @visx/shape@4.0.0, d3-scale@4.0.3, d3-shape@3.2.1, recharts@3.11.3)
- `docs/plan.md` ("Architecture and stack": Charts row; agent limits); `.claude/skills/hebrew-rtl-ui/SKILL.md`
