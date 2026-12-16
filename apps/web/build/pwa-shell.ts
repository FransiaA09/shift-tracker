/**
 * In-repo Vite plugin for the PWA shell (T1.4). Replaces vite-plugin-pwa / Workbox,
 * so the service worker adds no dependency (rule 6).
 *
 * - Fills {{he:key}} placeholders in index.html from src/he.json (no Hebrew outside he.json).
 * - Adds a strict CSP meta tag to the built HTML (dev server excluded: Vite's HMR needs inline code).
 * - Generates manifest.webmanifest from he.json (served in dev, emitted in build).
 * - Builds sw/sw.ts into /sw.js and injects the precache list and a content-hash cache version.
 */
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import type { Plugin } from 'vite';

export const CONTENT_SECURITY_POLICY = [
  "default-src 'self'",
  "script-src 'self'",
  "style-src 'self'",
  "img-src 'self'",
  "font-src 'self'",
  "connect-src 'self'",
  "manifest-src 'self'",
  "worker-src 'self'",
  "object-src 'none'",
  "base-uri 'none'",
  "form-action 'self'",
].join('; ');

export const CSP_PLACEHOLDER = '<!--%CSP%-->';
export const THEME_COLOR = '#2a2475';
export const BACKGROUND_COLOR = '#f5f1ea';
export const SW_FILE_NAME = 'sw.js';
const PRECACHE_TOKEN = '__PRECACHE_URLS__';
const VERSION_TOKEN = '__CACHE_VERSION__';

type MessageTree = Readonly<Record<string, unknown>>;

export function readMessages(path: string): MessageTree {
  return JSON.parse(readFileSync(path, 'utf8')) as MessageTree;
}

function lookupMessage(tree: MessageTree, key: string): string {
  let node: unknown = tree;
  for (const part of key.split('.')) {
    if (typeof node !== 'object' || node === null || !Object.hasOwn(node, part)) {
      throw new Error(`he.json has no key "${key}"`);
    }
    node = (node as Record<string, unknown>)[part];
  }
  if (typeof node !== 'string') {
    throw new Error(`he.json key "${key}" is not a string`);
  }
  return node;
}

function escapeHtml(value: string): string {
  return value
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}

/** Replaces {{he:dotted.key}} with the escaped Hebrew string. Unknown keys fail the build. */
export function fillHeTemplate(html: string, messages: MessageTree): string {
  return html.replace(/\{\{he:([\w.]+)\}\}/g, (_match, key: string) => escapeHtml(lookupMessage(messages, key)));
}

export function applyCsp(html: string, enabled: boolean): string {
  const tag = enabled ? `<meta http-equiv="Content-Security-Policy" content="${CONTENT_SECURITY_POLICY}" />` : '';
  return html.replace(CSP_PLACEHOLDER, tag);
}

export interface ManifestIcon {
  readonly src: string;
  readonly sizes: string;
  readonly type: string;
  readonly purpose: 'any' | 'maskable';
}

export function buildManifest(messages: MessageTree) {
  const icons: ManifestIcon[] = [
    { src: '/icons/icon-192.png', sizes: '192x192', type: 'image/png', purpose: 'any' },
    { src: '/icons/icon-512.png', sizes: '512x512', type: 'image/png', purpose: 'any' },
    { src: '/icons/icon-maskable-512.png', sizes: '512x512', type: 'image/png', purpose: 'maskable' },
    { src: '/icons/icon.svg', sizes: 'any', type: 'image/svg+xml', purpose: 'any' },
  ];
  return {
    id: '/',
    name: lookupMessage(messages, 'app.name'),
    short_name: lookupMessage(messages, 'app.short_name'),
    description: lookupMessage(messages, 'app.description'),
    lang: 'he',
    dir: 'rtl',
    start_url: '/#/clock',
    scope: '/',
    display: 'standalone',
    orientation: 'portrait',
    theme_color: THEME_COLOR,
    background_color: BACKGROUND_COLOR,
    icons,
  };
}

/** Lists public/ files as root-relative URLs ("/icons/icon.svg"). */
export function listPublicFiles(publicDir: string): string[] {
  const out: string[] = [];
  const walk = (dir: string): void => {
    for (const name of readdirSync(dir)) {
      const full = join(dir, name);
      if (statSync(full).isDirectory()) {
        walk(full);
      } else {
        out.push(`/${relative(publicDir, full).split(sep).join('/')}`);
      }
    }
  };
  walk(publicDir);
  return out;
}

/** URLs the service worker stores at install: the built shell minus the worker and source maps. */
export function precacheList(fileNames: readonly string[]): string[] {
  const urls = fileNames
    .map((name) => (name.startsWith('/') ? name : `/${name}`))
    .filter((url) => url !== `/${SW_FILE_NAME}` && !url.endsWith('.map'));
  return [...new Set(urls)].sort();
}

/** Version changes whenever any precached file's name or content changes. */
export function cacheVersion(entries: readonly (readonly [string, string | Uint8Array])[]): string {
  const hash = createHash('sha256');
  for (const [name, content] of [...entries].sort((a, b) => a[0].localeCompare(b[0]))) {
    hash.update(name);
    hash.update('\0');
    hash.update(content);
    hash.update('\0');
  }
  return hash.digest('hex').slice(0, 16);
}

export function injectSwConstants(code: string, urls: readonly string[], version: string): string {
  if (!code.includes(PRECACHE_TOKEN) || !code.includes(VERSION_TOKEN)) {
    throw new Error('Service worker placeholders not found in the built sw.js');
  }
  return code.replaceAll(PRECACHE_TOKEN, JSON.stringify(urls)).replaceAll(VERSION_TOKEN, JSON.stringify(version));
}

export interface PwaShellOptions {
  readonly messagesPath: string;
  readonly swEntry: string;
  readonly publicDir: string;
}

export function pwaShell(options: PwaShellOptions): Plugin[] {
  let isBuild = false;

  const html: Plugin = {
    name: 'shift-tracker:html-and-manifest',
    configResolved(config) {
      isBuild = config.command === 'build';
    },
    transformIndexHtml: {
      order: 'pre',
      handler(source) {
        return applyCsp(fillHeTemplate(source, readMessages(options.messagesPath)), isBuild);
      },
    },
    configureServer(server) {
      server.middlewares.use('/manifest.webmanifest', (_req, res) => {
        res.setHeader('Content-Type', 'application/manifest+json; charset=utf-8');
        res.end(JSON.stringify(buildManifest(readMessages(options.messagesPath)), null, 2));
      });
    },
  };

  const serviceWorker: Plugin = {
    name: 'shift-tracker:service-worker',
    apply: 'build',
    enforce: 'post',
    buildStart() {
      this.emitFile({ type: 'chunk', id: options.swEntry, fileName: SW_FILE_NAME });
    },
    generateBundle(_outputOptions, bundle) {
      const manifestSource = `${JSON.stringify(buildManifest(readMessages(options.messagesPath)), null, 2)}\n`;
      this.emitFile({ type: 'asset', fileName: 'manifest.webmanifest', source: manifestSource });

      const entries: (readonly [string, string | Uint8Array])[] = [['manifest.webmanifest', manifestSource]];
      for (const [fileName, item] of Object.entries(bundle)) {
        if (fileName === SW_FILE_NAME || fileName === 'manifest.webmanifest' || fileName.endsWith('.map')) {
          continue;
        }
        entries.push([fileName, item.type === 'chunk' ? item.code : item.source]);
      }
      for (const url of listPublicFiles(options.publicDir)) {
        entries.push([url.slice(1), readFileSync(join(options.publicDir, url.slice(1)))]);
      }

      const urls = precacheList(entries.map(([name]) => name));
      const version = cacheVersion(entries);
      const sw = bundle[SW_FILE_NAME];
      if (sw?.type !== 'chunk') {
        throw new Error('sw.js chunk missing from the bundle');
      }
      sw.code = injectSwConstants(sw.code, urls, version);
    },
  };

  return [html, serviceWorker];
}
