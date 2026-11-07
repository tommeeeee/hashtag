import {defineConfig, devices} from '@playwright/test';

/**
 * Runs against an already running, already seeded stack.
 * No webServer is started here so the 1000-persona PostgreSQL data stays intact.
 */
const frontendPort = process.env.FRONTEND_PORT || '8081';

export default defineConfig({
  testDir: './e2e',
  testMatch: 'persona-1000.spec.ts',
  timeout: 120000,
  expect: {timeout: 20000},
  fullyParallel: false,
  workers: 1,
  reporter: [['list'], ['html', {outputFolder: 'playwright-persona-1000-report', open: 'never'}]],
  outputDir: 'test-results/persona-1000',
  use: {
    baseURL: `http://127.0.0.1:${frontendPort}`,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
  },
  projects: [{name: 'chromium', use: {...devices['Desktop Chrome']}}],
});
