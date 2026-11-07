import {defineConfig, devices} from '@playwright/test';
export default defineConfig({
  testDir: './e2e', testMatch: 'two-prompt.spec.ts', timeout: 120000,
  expect: {timeout: 20000}, fullyParallel: false, workers: 1,
  reporter: [['list'], ['html', {outputFolder: 'playwright-persona-report', open: 'never'}]],
  outputDir: 'test-results/persona',
  use: {baseURL: 'http://127.0.0.1:8099', trace: 'retain-on-failure', screenshot: 'only-on-failure'},
  projects: [{name: 'chromium', use: {...devices['Desktop Chrome']}}],
  webServer: [
    {command: 'DEMO_MODE=true DATABASE_URL=sqlite://persona-e2e.db?mode=rwc BIND_ADDR=127.0.0.1:8098 CORS_ORIGINS=http://127.0.0.1:8099,http://localhost:8099 cargo run --manifest-path backend/Cargo.toml', url: 'http://127.0.0.1:8098/health', timeout: 240000, reuseExistingServer: false},
    {command: 'CI=1 EXPO_OFFLINE=1 EXPO_PUBLIC_API_URL=http://127.0.0.1:8098 npm --prefix mobile run web -- --port 8099 --host localhost', url: 'http://127.0.0.1:8099', timeout: 120000, reuseExistingServer: false},
  ],
});
