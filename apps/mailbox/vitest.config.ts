import { cloudflareTest } from '@cloudflare/vitest-plugin';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [
    cloudflareTest({
      wrangler: { configPath: './wrangler.toml' },
      miniflare: {
        bindings: {
          // Test-only keys. Never reuse them.
          BOX_KEYS: JSON.stringify({ party: '07'.repeat(32), nanacoin: '08'.repeat(32) }),
          ALLOWED_ORIGINS: 'https://site.example, http://127.0.0.1:4200',
        },
      },
    }),
  ],
  test: {
    include: ['test/**/*.spec.ts'],
    coverage: {
      provider: 'istanbul',
      include: ['src/**/*.ts'],
      reporter: ['text', 'json-summary'],
      // Same floor as good_bot. Never lower a number to make a red build green.
      thresholds: { statements: 95, branches: 90, functions: 95, lines: 95 },
    },
  },
});
