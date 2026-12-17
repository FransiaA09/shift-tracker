import { readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import he from './he.json';
import { interpolate, lookup, t } from './i18n';

const webRoot = join(dirname(fileURLToPath(import.meta.url)), '..');

function filesUnder(dir: string, extensions: readonly string[]): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) {
      out.push(...filesUnder(full, extensions));
    } else if (extensions.some((ext) => name.endsWith(ext)) && !name.includes('.test.')) {
      out.push(full);
    }
  }
  return out;
}

function leafKeys(tree: unknown, prefix = ''): string[] {
  if (typeof tree === 'string') {
    return [prefix];
  }
  if (typeof tree !== 'object' || tree === null) {
    return [];
  }
  return Object.entries(tree).flatMap(([key, value]) => leafKeys(value, prefix === '' ? key : `${prefix}.${key}`));
}

const topLevel = Object.keys(he);
const sources = [
  ...filesUnder(join(webRoot, 'src'), ['.ts', '.tsx']),
  ...filesUnder(join(webRoot, 'build'), ['.ts']),
].map((file) => ({ file, text: readFileSync(file, 'utf8') }));
const indexHtml = readFileSync(join(webRoot, 'index.html'), 'utf8');

/** Every quoted dotted literal whose first segment is a he.json section, e.g. 'nav.clock'. */
function referencedKeys(): { key: string; file: string }[] {
  const found: { key: string; file: string }[] = [];
  const literal = /['"`]([a-z_]+(?:\.[a-z_]+)+)['"`]/g;
  for (const { file, text } of sources) {
    for (const match of text.matchAll(literal)) {
      const key = match[1] ?? '';
      if (topLevel.includes(key.split('.')[0] ?? '')) {
        found.push({ key, file });
      }
    }
  }
  for (const match of indexHtml.matchAll(/\{\{he:([\w.]+)\}\}/g)) {
    found.push({ key: match[1] ?? '', file: 'index.html' });
  }
  return found;
}

describe('he.json', () => {
  it('every key referenced in code or index.html exists as a string', () => {
    const refs = referencedKeys();
    expect(refs.length).toBeGreaterThan(10);
    const missing = refs.filter(({ key }) => lookup(he, key) === undefined);
    expect(missing).toEqual([]);
  });

  it('every t() call uses a literal key or a typed route key', () => {
    const dynamic: string[] = [];
    for (const { file, text } of sources) {
      for (const match of text.matchAll(/(?<!function )\bt\(\s*([^'"`\s)][^,)]*)/g)) {
        const arg = (match[1] ?? '').trim();
        // Route keys are typed as MessageKey in routes.ts and listed there as literals.
        if (!/^route\.(navLabel|title|placeholder)$/.test(arg)) {
          dynamic.push(`${file}: t(${arg})`);
        }
      }
    }
    expect(dynamic).toEqual([]);
  });

  it('every string in he.json is used somewhere (no dead strings)', () => {
    const used = new Set(referencedKeys().map(({ key }) => key));
    const unused = leafKeys(he).filter((key) => !used.has(key));
    expect(unused).toEqual([]);
  });

  it('every value is non-empty Hebrew text', () => {
    for (const key of leafKeys(he)) {
      const value = lookup(he, key) ?? '';
      expect(value.trim(), key).not.toBe('');
      expect(/[֐-׿]/.test(value), key).toBe(true);
    }
  });

  it('net figures are labelled as an estimate, never tax advice', () => {
    const notice = t('app.estimate_notice');
    expect(notice).toContain(String.fromCodePoint(0x5d4, 0x5e2, 0x5e8, 0x5db, 0x5d4));
  });
});

describe('he.json bidi', () => {
  it('time ranges inside sentences are isolated left-to-right, so 08:00–16:30 never reorders', () => {
    const LRI = String.fromCodePoint(0x2066);
    const PDI = String.fromCodePoint(0x2069);
    for (const key of leafKeys(he)) {
      const value = lookup(he, key) ?? '';
      if (value.includes('{start}–{end}')) {
        expect(value, key).toContain(`${LRI}{start}–{end}${PDI}`);
      }
    }
    expect(t('shift_form.saved', { date: '1.11.2026', start: '08:00', end: '16:30' })).toContain(`${LRI}08:00–16:30${PDI}`);
  });
});

describe('i18n helpers', () => {
  it('interpolates named placeholders and leaves unknown ones', () => {
    expect(interpolate('{hours} / {minutes}', { hours: 8 })).toBe('8 / {minutes}');
  });

  it('lookup returns undefined for missing or non-leaf keys', () => {
    expect(lookup(he, 'nav')).toBeUndefined();
    expect(lookup(he, 'nav.nope')).toBeUndefined();
    expect(lookup(he, 'toString')).toBeUndefined();
  });
});
