import preact from "@preact/preset-vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [preact()],
  // The page's policy refuses a `data:` address, which is what an inlined asset gets.
  build: { assetsInlineLimit: 0 },
  test: { environment: "jsdom" },
});
