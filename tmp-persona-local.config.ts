import {defineConfig, devices} from '@playwright/test';

export default defineConfig({
  testDir: './e2e',
  testMatch: 'two-prompt.spec.ts',
  timeout: 120000,
  expect: {timeout: 20000},
  fullyParallel: false,
  workers: 1,
  reporter: [['list']],
  outputDir: 'test-results/local-refactor',
  use: {baseURL: 'http://127.0.0.1:8106', trace: 'retain-on-failure', screenshot: 'only-on-failure'},
  projects: [{name: 'chromium', use: {...devices['Desktop Chrome']}}],
});
