import { defineConfig } from "vitest/config";

export default defineConfig({
  // A replay starts two programs, so the default of 5 seconds can be too short.
  test: { testTimeout: 60_000 },
});
