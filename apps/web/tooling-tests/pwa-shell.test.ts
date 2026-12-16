// @vitest-environment node
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  CONTENT_SECURITY_POLICY,
  applyCsp,
  buildManifest,
  cacheVersion,
  fillHeTemplate,
  injectSwConstants,
  listPublicFiles,
  precacheList,
  readMessages,
} from '../build/pwa-shell';

const webRoot = new URL('..', import.meta.url);
const messages = readMessages(fileURLToPath(new URL('src/he.json', webRoot)));
const indexHtml = readFileSync(new URL('index.html', webRoot), 'utf8');
const publicDir = fileURLToPath(new URL('public', webRoot));

describe('index.html template', () => {
  it('fills Hebrew strings from he.json and keeps the RTL root', () => {
    const html = fillHeTemplate(indexHtml, messages);
    expect(html).not.toContain('{{he:');
    const appName = (messages['app'] as Record<string, string>)['name'] ?? '';
    expect(appName).not.toBe('');
    expect(html).toContain(`<title>${appName}</title>`);
    expect(html).toContain('<html lang="he" dir="rtl">');
  });

  it('fails on an unknown key', () => {
    expect(() => fillHeTemplate('{{he:app.nope}}', messages)).toThrow(/no key/);
  });

  it('escapes HTML in strings', () => {
    expect(fillHeTemplate('{{he:x}}', { x: '<b>"&' })).toBe('&lt;b&gt;&quot;&amp;');
  });

  it('adds the strict CSP to built HTML only', () => {
    const built = applyCsp(indexHtml, true);
    expect(built).toContain(`<meta http-equiv="Content-Security-Policy" content="${CONTENT_SECURITY_POLICY}" />`);
    expect(applyCsp(indexHtml, false)).not.toContain('Content-Security-Policy');
  });

  it('the CSP allows only the app origin', () => {
    expect(CONTENT_SECURITY_POLICY).toContain("default-src 'self'");
    expect(CONTENT_SECURITY_POLICY).not.toMatch(/https?:|\*|unsafe-inline|unsafe-eval|data:/);
  });

  it('index.html references no remote resource', () => {
    expect(indexHtml).not.toMatch(/(src|href)="(https?:)?\/\//);
  });
});

describe('web app manifest', () => {
  const manifest = buildManifest(messages);

  it('is Hebrew and right-to-left', () => {
    expect(manifest.lang).toBe('he');
    expect(manifest.dir).toBe('rtl');
    expect(/[֐-׿]/.test(manifest.name)).toBe(true);
    expect(/[֐-׿]/.test(manifest.short_name)).toBe(true);
  });

  it('meets Chrome install requirements: standalone, start_url, 192 and 512 px icons', () => {
    expect(manifest.display).toBe('standalone');
    expect(manifest.start_url.startsWith('/')).toBe(true);
    const sizes = manifest.icons.map((icon) => icon.sizes);
    expect(sizes).toContain('192x192');
    expect(sizes).toContain('512x512');
    expect(manifest.icons.some((icon) => icon.purpose === 'maskable')).toBe(true);
  });

  it('every icon is a self-hosted file in public/', () => {
    for (const icon of manifest.icons) {
      expect(icon.src.startsWith('/')).toBe(true);
      expect(existsSync(`${publicDir}${icon.src}`), icon.src).toBe(true);
    }
  });

  it('PNG icons have the declared pixel size', () => {
    for (const icon of manifest.icons.filter((i) => i.type === 'image/png')) {
      const png = readFileSync(`${publicDir}${icon.src}`);
      expect(png.subarray(1, 4).toString('ascii')).toBe('PNG');
      expect(`${String(png.readUInt32BE(16))}x${String(png.readUInt32BE(20))}`).toBe(icon.sizes);
    }
  });
});

describe('service worker precache', () => {
  it('lists the shell, excludes the worker and source maps, sorted and unique', () => {
    expect(precacheList(['index.html', 'assets/a.js', 'sw.js', 'assets/a.js.map', '/icons/i.png', 'assets/a.js'])).toEqual([
      '/assets/a.js',
      '/icons/i.png',
      '/index.html',
    ]);
  });

  it('lists public files as root-relative URLs', () => {
    expect(listPublicFiles(publicDir)).toContain('/icons/icon-192.png');
  });

  it('cache version changes with content and not with order', () => {
    const a = cacheVersion([
      ['a.js', 'one'],
      ['b.css', 'two'],
    ]);
    expect(
      cacheVersion([
        ['b.css', 'two'],
        ['a.js', 'one'],
      ]),
    ).toBe(a);
    expect(
      cacheVersion([
        ['a.js', 'one!'],
        ['b.css', 'two'],
      ]),
    ).not.toBe(a);
  });

  it('injects constants and refuses a worker without placeholders', () => {
    const code = 'const P=__PRECACHE_URLS__;const V=__CACHE_VERSION__;';
    expect(injectSwConstants(code, ['/index.html'], 'abc')).toBe('const P=["/index.html"];const V="abc";');
    expect(() => injectSwConstants('nothing', [], 'x')).toThrow();
  });
});
