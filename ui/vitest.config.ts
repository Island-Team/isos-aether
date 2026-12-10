import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  server: { fs: { allow: [fileURLToPath(new URL('..', import.meta.url))] } },
  resolve: {
    alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) },
    dedupe: ['vitest', 'react', 'react-dom', 'reactflow', 'ink', 'ws'],
  },
  test: {
    include: ['../tests/ui/**/*.test.{ts,tsx}'],
    setupFiles: ['../tests/ui/test-setup.ts'],
  },
});
