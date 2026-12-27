import { SpecknitReporter } from "@mkots/specknit-vitest";
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["src/**/*.test.ts"],
    // The positions link the results to the tags.
    includeTaskLocation: true,
    reporters: ["default", new SpecknitReporter({ sourceId: "web" })],
  },
});
