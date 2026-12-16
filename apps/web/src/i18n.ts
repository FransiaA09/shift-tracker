import he from './he.json';

type Messages = typeof he;

/** Dotted paths to every string leaf of he.json, e.g. "nav.clock". */
type LeafKeys<T, Prefix extends string = ''> = {
  [K in keyof T & string]: T[K] extends string
    ? `${Prefix}${K}`
    : LeafKeys<T[K], `${Prefix}${K}.`>;
}[keyof T & string];

export type MessageKey = LeafKeys<Messages>;

export type MessageParams = Readonly<Record<string, string | number>>;

/** Resolves a dotted key against a message tree; undefined when missing or not a string. */
export function lookup(tree: unknown, key: string): string | undefined {
  let node: unknown = tree;
  for (const part of key.split('.')) {
    if (typeof node !== 'object' || node === null || !Object.hasOwn(node, part)) {
      return undefined;
    }
    node = (node as Record<string, unknown>)[part];
  }
  return typeof node === 'string' ? node : undefined;
}

/** Replaces named placeholders such as {hours}; unknown placeholders are left untouched. */
export function interpolate(template: string, params?: MessageParams): string {
  if (params === undefined) {
    return template;
  }
  return template.replace(/\{(\w+)\}/g, (match, name: string) => {
    const value = params[name];
    return value === undefined ? match : String(value);
  });
}

/** Returns the Hebrew UI string for a key. Keys are checked at compile time. */
export function t(key: MessageKey, params?: MessageParams): string {
  const message = lookup(he, key);
  if (message === undefined) {
    // Unreachable for typed keys; kept so a bad JSON edit fails loudly in tests.
    throw new Error(`Missing UI string: ${key}`);
  }
  return interpolate(message, params);
}
