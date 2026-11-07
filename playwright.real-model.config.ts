import {defineConfig,devices} from '@playwright/test';
export default defineConfig({testDir:'./e2e',testMatch:'real-model.spec.ts',timeout:180000,expect:{timeout:45000},workers:1,reporter:[['list']],outputDir:'test-results/real-model',use:{baseURL:'http://127.0.0.1:8103',screenshot:'only-on-failure',trace:'retain-on-failure'},projects:[{name:'chromium',use:{...devices['Desktop Chrome']}}]});
