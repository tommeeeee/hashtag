import {defineConfig, devices} from '@playwright/test';
export default defineConfig({
  testDir: './e2e', testMatch: 'match-history.spec.ts', timeout: 180000,
  expect: {timeout: 25000}, fullyParallel: false, workers: 1,
  reporter: [['list'], ['html', {outputFolder: 'playwright-match-history-report', open: 'never'}]],
  outputDir: 'test-results/match-history',
  use: {baseURL: 'http://127.0.0.1:8199', trace: 'retain-on-failure', screenshot: 'only-on-failure'},
  projects: [{name: 'chromium', use: {...devices['Desktop Chrome']}}],
  webServer: [
    {command: 'DEMO_MODE=true DATABASE_URL=sqlite://match-history-e2e.db?mode=rwc BIND_ADDR=127.0.0.1:8198 CORS_ORIGINS=http://127.0.0.1:8199,http://localhost:8199 cargo run --manifest-path backend/Cargo.toml', url: 'http://127.0.0.1:8198/health', timeout: 240000, reuseExistingServer: false},
    {command: 'CI=1 EXPO_OFFLINE=1 EXPO_PUBLIC_API_URL=http://127.0.0.1:8198 npm --prefix mobile run web -- --port 8199 --host localhost', url: 'http://127.0.0.1:8199', timeout: 120000, reuseExistingServer: false},
  ],
});
