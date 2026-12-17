// Playwright end-to-end suite (T5.1). Owner: qa-devops.
// Runs against an already running stack (BASE_URL, default the e2e stack on 127.0.0.1:8181);
// see infra/runbook.md "End-to-end suite". Uses the Chromium build cached by Playwright 1.64.1.
import { defineConfig, devices } from '@playwright/test';
import { BASE_URL, SESSION_FILE } from './support/env';

const israel = { locale: 'he-IL', timezoneId: 'Asia/Jerusalem' } as const;

export default defineConfig({
  testDir: './specs',
  outputDir: './test-results',
  // One user, at most one open shift: tests share server state, so they run one at a time.
  fullyParallel: false,
  workers: 1,
  forbidOnly: process.env.CI !== undefined,
  retries: 0,
  timeout: 20_000,
  expect: { timeout: 10_000 },
  reporter: [['list'], ['html', { open: 'never', outputFolder: './playwright-report' }]],
  use: {
    baseURL: BASE_URL,
    ...israel,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
  },
  projects: [
    { name: 'setup', testMatch: /auth\.setup\.ts$/, testDir: './support', use: { ...devices['Desktop Chrome'], ...israel } },
    {
      name: 'phone',
      dependencies: ['setup'],
      use: { ...devices['Pixel 7'], ...israel, storageState: SESSION_FILE },
    },
    {
      name: 'desktop',
      dependencies: ['setup'],
      use: { ...devices['Desktop Chrome'], ...israel, storageState: SESSION_FILE },
    },
  ],
});
