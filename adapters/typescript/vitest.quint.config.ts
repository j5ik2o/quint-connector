import { defineConfig } from "vitest/config";

// These tests start Quint. The others must pass without it.
export default defineConfig({
  test: {
    include: ["test/quint/*.test.ts"],
    testTimeout: 120_000,
  },
});
