// Hebrew UI strings straight from the app's catalogue, so the tests never hard-code copy.
import { readFileSync } from 'node:fs';
import path from 'node:path';

// E2E_HE_JSON may point at another catalogue, e.g. the one the running build was made from.
const catalogue = process.env.E2E_HE_JSON ?? path.join(__dirname, '..', '..', '..', 'apps', 'web', 'src', 'he.json');
const he: unknown = JSON.parse(readFileSync(catalogue, 'utf8'));

/** Same lookup and {placeholder} rules as apps/web/src/i18n.ts. */
export function t(key: string, params?: Readonly<Record<string, string | number>>): string {
  let node: unknown = he;
  for (const part of key.split('.')) {
    if (typeof node !== 'object' || node === null || !Object.hasOwn(node, part)) {
      throw new Error(`Missing UI string: ${key}`);
    }
    node = (node as Record<string, unknown>)[part];
  }
  if (typeof node !== 'string') {
    throw new Error(`Not a UI string: ${key}`);
  }
  return node.replace(/\{(\w+)\}/g, (match, name: string) => {
    const value = params?.[name];
    return value === undefined ? match : String(value);
  });
}

/** Escapes text for use inside a RegExp. */
export function re(text: string): RegExp {
  return new RegExp(text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
}
