import { defineConfig, devices } from '@playwright/test';

const PORT = Number(process.env.LP_E2E_PORT ?? 4173);
const AUTOPLAY_SPEC = /autoplay\.spec\.ts/;
const SERVES_DEVELOPMENT_BUILD = process.env.LP_E2E_SERVER === 'dev';

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  forbidOnly: true,
  reporter: 'list',
  use: { baseURL: `http://localhost:${PORT}` },
  webServer: {
    command: SERVES_DEVELOPMENT_BUILD
      ? `pnpm wasm && vite --port ${PORT} --strictPort`
      : `pnpm build && vite preview --port ${PORT} --strictPort`,
    port: PORT,
    reuseExistingServer: false,
    timeout: 120_000,
  },
  projects: [
    {
      name: 'chromium',
      testIgnore: AUTOPLAY_SPEC,
      use: {
        ...devices['Desktop Chrome'],
        launchOptions: { args: ['--autoplay-policy=no-user-gesture-required'] },
      },
    },
    {
      name: 'firefox',
      testIgnore: AUTOPLAY_SPEC,
      use: {
        ...devices['Desktop Firefox'],
        launchOptions: { firefoxUserPrefs: { 'media.autoplay.default': 0 } },
      },
    },
    {
      name: 'chromium-autoplay-blocked',
      testMatch: AUTOPLAY_SPEC,
      use: {
        ...devices['Desktop Chrome'],
        launchOptions: { args: ['--autoplay-policy=document-user-activation-required'] },
      },
    },
    {
      name: 'firefox-autoplay-blocked',
      testMatch: AUTOPLAY_SPEC,
      use: {
        ...devices['Desktop Firefox'],
        launchOptions: {
          firefoxUserPrefs: { 'media.autoplay.default': 1, 'media.autoplay.blocking_policy': 0 },
        },
      },
    },
  ],
});
