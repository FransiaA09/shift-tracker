// @ts-check
/**
 * Lint step: fails when a stylesheet (or a <style> block in index.html) uses a physical
 * left/right property or value. The app is RTL; only logical properties are allowed.
 *
 * Flags:
 *  - properties: left, right, margin-left, padding-right, border-left(-width|-style|-color),
 *    scroll-margin-left, border-top-left-radius, ...
 *  - values: float|clear|text-align: left|right
 *  - four-value shorthands whose 2nd and 4th values differ (margin: 0 1rem 0 2rem), and
 *    border-radius with differing corners; both encode a physical side.
 * Usage: node scripts/check-logical-css.mjs [files...]  (default: src/**\/*.css and index.html)
 */
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const PHYSICAL_PROPERTY =
  /^(?:left|right|(?:margin|padding|border|scroll-margin|scroll-padding)-(?:left|right)(?:-(?:width|style|color))?|border-(?:top|bottom)-(?:left|right)-radius)$/;
const PHYSICAL_VALUE_PROPS = new Set(['float', 'clear', 'text-align']);
const FOUR_VALUE_SHORTHANDS = new Set([
  'margin',
  'padding',
  'inset',
  'border-width',
  'border-style',
  'border-color',
  'scroll-margin',
  'scroll-padding',
]);

/**
 * Splits a CSS value on top-level whitespace (keeps var(...), calc(...) intact).
 * @param {string} value
 * @returns {string[]}
 */
function splitTopLevel(value) {
  /** @type {string[]} */
  const parts = [];
  let depth = 0;
  let current = '';
  for (const ch of value) {
    if (ch === '(') depth += 1;
    if (ch === ')') depth -= 1;
    if (/\s/.test(ch) && depth === 0) {
      if (current !== '') parts.push(current);
      current = '';
    } else {
      current += ch;
    }
  }
  if (current !== '') parts.push(current);
  return parts;
}

/**
 * @typedef {{ line: number, property: string, value: string, reason: string }} Finding
 */

/**
 * Returns physical-direction declarations in a CSS text.
 * @param {string} css
 * @returns {Finding[]}
 */
export function findPhysicalDeclarations(css) {
  // Blank out comments but keep newlines so line numbers stay right.
  const text = css.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, ' '));
  /** @type {Finding[]} */
  const findings = [];
  // A declaration: property name after {, ; or line start, then a colon, then a value up to ; or }.
  const declaration = /(^|[{;\s])(-?[a-z][a-z-]*)\s*:\s*([^;{}]*?)\s*(?=[;}]|$)/gm;
  // Skip media/supports conditions such as (min-width: 48rem) by blanking parentheses after @.
  const masked = text.replace(/@[a-z-]+[^{;]*/g, (rule) => rule.replace(/[^\n]/g, ' '));
  for (const match of masked.matchAll(declaration)) {
    const property = (match[2] ?? '').toLowerCase();
    const value = (match[3] ?? '').trim();
    if (property.startsWith('--') || value === '') continue;
    const index = match.index + (match[1] ?? '').length;
    const line = masked.slice(0, index).split('\n').length;
    const valueWithoutImportant = value.replace(/\s*!important$/, '');
    const firstToken = valueWithoutImportant.toLowerCase();
    if (PHYSICAL_PROPERTY.test(property)) {
      findings.push({ line, property, value, reason: 'physical property' });
    } else if (PHYSICAL_VALUE_PROPS.has(property) && (firstToken === 'left' || firstToken === 'right')) {
      findings.push({ line, property, value, reason: 'physical value' });
    } else if (FOUR_VALUE_SHORTHANDS.has(property)) {
      const parts = splitTopLevel(valueWithoutImportant);
      if (parts.length === 4 && parts[1] !== parts[3]) {
        findings.push({ line, property, value, reason: 'asymmetric four-value shorthand (left/right differ)' });
      }
    } else if (property === 'border-radius') {
      const parts = splitTopLevel(valueWithoutImportant.split('/')[0] ?? '');
      if (new Set(parts).size > 1) {
        findings.push({ line, property, value, reason: 'per-corner border-radius; use border-start-start-radius etc.' });
      }
    }
  }
  return findings;
}

/**
 * @param {string} dir
 * @returns {string[]}
 */
function cssFilesUnder(dir) {
  /** @type {string[]} */
  const out = [];
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) out.push(...cssFilesUnder(full));
    else if (name.endsWith('.css')) out.push(full);
  }
  return out;
}

/**
 * Extracts <style> blocks from HTML.
 * @param {string} html
 */
function styleBlocks(html) {
  return [...html.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1] ?? '').join('\n');
}

function main() {
  const root = fileURLToPath(new URL('..', import.meta.url));
  const args = process.argv.slice(2);
  const files = args.length > 0 ? args : [...cssFilesUnder(join(root, 'src')), join(root, 'index.html')];
  let count = 0;
  for (const file of files) {
    const source = readFileSync(file, 'utf8');
    const css = file.endsWith('.html') ? styleBlocks(source) : source;
    for (const finding of findPhysicalDeclarations(css)) {
      count += 1;
      console.error(`${relative(root, file)}:${finding.line}  ${finding.property}: ${finding.value}  (${finding.reason})`);
    }
  }
  if (count > 0) {
    console.error(`\n${count} physical-direction declaration(s). Use logical properties (inline-start / inline-end).`);
    process.exitCode = 1;
  } else {
    console.log(`check-logical-css: ${files.length} file(s), no physical left/right declarations.`);
  }
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main();
}
