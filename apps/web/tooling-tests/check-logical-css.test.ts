// @vitest-environment node
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { findPhysicalDeclarations } from '../scripts/check-logical-css.mjs';

const props = (css: string) => findPhysicalDeclarations(css).map((f) => f.property);

describe('findPhysicalDeclarations', () => {
  it('accepts logical properties', () => {
    const css = `.a { margin-inline-start: 1rem; padding-inline: 0 2rem; inset-inline-end: 0;
      border-inline-start: 1px solid; text-align: start; float: inline-start; margin: 0 1rem 0 1rem;
      border-start-start-radius: 4px; border-radius: 8px; }
      @media (min-width: 48rem) { .b { inset-block-start: 0; } }`;
    expect(findPhysicalDeclarations(css)).toEqual([]);
  });

  it('flags physical properties', () => {
    const css = `.a { margin-left: 1rem; padding-right: 2px; left: 0; right: 0;
      border-right-width: 1px; border-top-left-radius: 2px; scroll-margin-left: 4px; }`;
    expect(props(css)).toEqual([
      'margin-left',
      'padding-right',
      'left',
      'right',
      'border-right-width',
      'border-top-left-radius',
      'scroll-margin-left',
    ]);
  });

  it('flags physical values', () => {
    expect(props('.a { text-align: left; float: right; clear: left !important; }')).toEqual([
      'text-align',
      'float',
      'clear',
    ]);
  });

  it('flags asymmetric four-value shorthands and per-corner radius', () => {
    expect(props('.a { margin: 0 1rem 0 2rem; inset: 0 var(--x) 0 0; border-radius: 4px 0 0 4px; }')).toEqual([
      'margin',
      'inset',
      'border-radius',
    ]);
  });

  it('ignores comments and custom properties, and reports line numbers', () => {
    const css = '/* margin-left: 1px */\n:root { --left: 1px; }\n.a {\n  right: 0;\n}';
    expect(findPhysicalDeclarations(css)).toEqual([{ line: 4, property: 'right', value: '0', reason: 'physical property' }]);
  });

  it('the CLI exits non-zero on a violation', () => {
    const dir = mkdtempSync(join(tmpdir(), 'logical-css-'));
    const bad = join(dir, 'bad.css');
    writeFileSync(bad, '.a { margin-left: 1px; }');
    const script = fileURLToPath(new URL('../scripts/check-logical-css.mjs', import.meta.url));
    expect(() => execFileSync(process.execPath, [script, bad], { stdio: 'pipe' })).toThrow();
  });
});
