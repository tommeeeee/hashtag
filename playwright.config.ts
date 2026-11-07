import { defineConfig, devices } from '@playwright/test';

const useContainers = process.env.USE_CONTAINERS === 'true' || process.env.USE_CONTAINERS === '1';
const apiPort = process.env.API_PORT || '8080';
const frontendPort = process.env.FRONTEND_PORT || '8081';

export default defineConfig({
  testDir: './e2e',
  timeout: 90000,
  expect: { timeout: 15000 },
  fullyParallel: false,
  workers: 1,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    baseURL: `http://127.0.0.1:${frontendPort}`,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
  },
  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'] },
    },
  ],
  webServer: useContainers
    ? [
        {
          command: 'docker compose -f infra/compose.yaml up --build --wait',
          url: `http://127.0.0.1:${frontendPort}/health`,
          timeout: 300000,
          reuseExistingServer: true,
        },
      ]
    : [
        {
          command: `DEMO_MODE=true DATABASE_URL=sqlite://e2e.db?mode=rwc BIND_ADDR=127.0.0.1:${apiPort} cargo run --manifest-path backend/Cargo.toml`,
          url: `http://127.0.0.1:${apiPort}/health`,
          timeout: 180000,
          reuseExistingServer: true,
        },
        {
          command: `CI=1 EXPO_OFFLINE=1 EXPO_PUBLIC_API_URL=http://127.0.0.1:${apiPort} npm --prefix mobile run web -- --host localhost`,
          url: `http://127.0.0.1:${frontendPort}`,
          timeout: 120000,
          reuseExistingServer: true,
        },
      ],
});
