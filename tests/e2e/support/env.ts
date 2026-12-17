// Test settings from the environment, with tests/e2e/.env (git-ignored) as a fallback for the
// e2e user's credentials. Secrets never live in this repository (rule 8).
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';

function loadDotEnv(): Record<string, string> {
  const file = path.join(__dirname, '..', '.env');
  if (!existsSync(file)) {
    return {};
  }
  const out: Record<string, string> = {};
  for (const line of readFileSync(file, 'utf8').split('\n')) {
    const match = /^\s*([A-Z0-9_]+)\s*=\s*(.*?)\s*$/.exec(line);
    if (match?.[1] !== undefined && match[2] !== undefined) {
      out[match[1]] = match[2];
    }
  }
  return out;
}

const dotEnv = loadDotEnv();

function setting(name: string): string | undefined {
  return process.env[name] ?? dotEnv[name];
}

/**
 * The stack under test. Default: the dedicated e2e stack (same images as staging, own database,
 * port 8181; infra/runbook.md "End-to-end suite"). The app allows a single user per database, so
 * the e2e user cannot live next to the staging test account on 8180.
 */
export const BASE_URL = setting('BASE_URL') ?? 'http://127.0.0.1:8181';

export function credentials(): { username: string; password: string } {
  const username = setting('E2E_USERNAME') ?? 'e2e';
  const password = setting('E2E_PASSWORD');
  if (password === undefined || password === '') {
    throw new Error('E2E_PASSWORD is not set (environment or tests/e2e/.env); see infra/runbook.md');
  }
  return { username, password };
}

/** Saved session of the one sign-in done by the setup project (git-ignored). */
export const SESSION_FILE = path.join(__dirname, '..', '.auth', 'session.json');
