import { fileURLToPath } from 'node:url';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';
import { pwaShell } from './build/pwa-shell.ts';

const here = (path: string): string => fileURLToPath(new URL(path, import.meta.url));

export default defineConfig({
  plugins: [
    react(),
    pwaShell({
      messagesPath: here('./src/he.json'),
      swEntry: here('./sw/sw.ts'),
      publicDir: here('./public'),
    }),
  ],
  build: {
    target: 'es2022',
    // Never inline assets as data: URIs; the CSP allows images from 'self' only.
    assetsInlineLimit: 0,
    sourcemap: false,
  },
  server: {
    host: 'localhost',
    port: 5173,
    strictPort: true,
  },
  preview: {
    host: 'localhost',
    port: 4173,
    strictPort: true,
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.{ts,tsx}', 'sw/**/*.test.ts', 'tooling-tests/**/*.test.ts'],
    restoreMocks: true,
  },
});
