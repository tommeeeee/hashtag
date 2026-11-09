import { defineConfig, devices } from '@playwright/test';

const useContainers =
  process.env.USE_CONTAINERS === 'true' || process.env.USE_CONTAINERS === '1';
const noWebServer =
  process.env.PW_NO_WEBSERVER === '1' ||
  process.env.PW_NO_WEBSERVER === 'true' ||
  process.env.PERSONA_1000 === '1';

const apiPort = process.env.API_PORT || '8080';
const frontendPort = process.env.FRONTEND_PORT || '8081';
const apiUrl = process.env.API_URL || `http://127.0.0.1:${apiPort}`;
const baseURL = process.env.FRONTEND_URL || `http://127.0.0.1:${frontendPort}`;
const dbUrl = process.env.E2E_DATABASE_URL || 'sqlite://.tmp/e2e.db?mode=rwc';

// Ensure spec files also see API_URL & FRONTEND_URL
process.env.API_URL = apiUrl;
process.env.FRONTEND_URL = baseURL;

export default defineConfig({
  testDir: './e2e',
  timeout: 120_000,
  expect: { timeout: 20_000 },
  fullyParallel: false,
  workers: 1,
  outputDir: 'test-results/artifacts',
  reporter: [
    ['list'],
    ['html', { outputFolder: 'playwright-report', open: 'never' }],
  ],
  use: {
    baseURL,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
  },
  projects: [
    {
      name: 'e2e',
      testMatch: 'specs/**/*.spec.ts',
      use: { ...devices['Desktop Chrome'] },
    },
    {
      name: 'persona-1000',
      testMatch: 'suites/persona-1000.spec.ts',
      use: { ...devices['Desktop Chrome'] },
    },
    {
      name: 'real-model',
      testMatch: 'suites/real-model.spec.ts',
      timeout: 180_000,
      expect: { timeout: 45_000 },
      use: { ...devices['Desktop Chrome'] },
    },
  ],
  webServer: noWebServer
    ? undefined
    : useContainers
      ? [
          {
            command: 'docker compose -f infra/compose.yaml up --build --wait',
            url: `${baseURL}/health`,
            timeout: 300_000,
            reuseExistingServer: true,
          },
        ]
      : [
          {
            command: `mkdir -p .tmp && DEMO_MODE=true DATABASE_URL=${dbUrl} BIND_ADDR=127.0.0.1:${apiPort} CORS_ORIGINS=${baseURL},http://localhost:${frontendPort} cargo run --manifest-path backend/Cargo.toml`,
            url: `${apiUrl}/health`,
            timeout: 240_000,
            reuseExistingServer: true,
          },
          {
            command: `CI=1 EXPO_OFFLINE=1 EXPO_PUBLIC_API_URL=${apiUrl} npm --prefix mobile run web -- --port ${frontendPort} --host localhost`,
            url: baseURL,
            timeout: 120_000,
            reuseExistingServer: true,
          },
        ],
});
