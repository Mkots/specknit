import { SpecknitReporter } from "@mkots/specknit-vitest";
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["contract/**/*.test.ts"],
    includeTaskLocation: true,
    // A second suite of the package, so it is another source.
    reporters: ["default", new SpecknitReporter({ sourceId: "web-contract" })],
  },
});
