import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

import solid from 'vite-plugin-solid';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';

const KITS = fileURLToPath(new URL('../kits', import.meta.url));
const KIT_FILE = /^[a-z0-9-]+\/[a-z0-9-]+\.wav$/;

function kitFiles(): string[] {
  return readdirSync(KITS)
    .filter((kit) => statSync(join(KITS, kit)).isDirectory())
    .flatMap((kit) => readdirSync(join(KITS, kit)).map((file) => `${kit}/${file}`))
    .filter((path) => KIT_FILE.test(path));
}

function factoryKits(): Plugin {
  return {
    name: 'factory-kits',
    configureServer(server) {
      server.middlewares.use('/kits/', (request, response, next) => {
        const path = normalize(decodeURIComponent((request.url ?? '').replace(/^\//, '')));
        if (!KIT_FILE.test(path.split(sep).join('/'))) {
          next();
          return;
        }
        response.setHeader('Content-Type', 'audio/wav');
        response.end(readFileSync(join(KITS, path)));
      });
    },
    generateBundle() {
      for (const path of kitFiles()) {
        this.emitFile({ type: 'asset', fileName: `kits/${path}`, source: readFileSync(join(KITS, path)) });
      }
    },
  };
}

export default defineConfig({
  base: process.env.LP_BASE_PATH ?? '/',
  plugins: [solid(), factoryKits()],
  worker: { format: 'es' },
  server: { fs: { allow: ['..'] } },
  build: { target: 'es2022' },
  ssr: { resolve: { conditions: ['browser', 'import'] } },
  test: {
    include: ['tests/**/*.test.ts'],
    environment: 'node',
    server: { deps: { inline: ['solid-js'] } },
    alias: { ws: fileURLToPath(import.meta.resolve('ws')) },
  },
});
