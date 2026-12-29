// The UI tests (tests/ui/specs): the real UI in headless Chromium on the fake bridge, served from the repo.
// Run with tests/run.sh ui. The browser is Playwright's own build, pinned by its package version, so a
// Chrome update can't move the screenshots; the page's clock, time zone, locale, colors and size are fixed too.
import { defineConfig, webkit } from "@playwright/test";
import { createHash } from "node:crypto";
import { existsSync } from "node:fs";

// A port of this checkout's own, so two worktrees can run their UI tests at once.
const mine = createHash("sha1").update(import.meta.url).digest("hex");
const port = +process.env.CUE_UI_PORT || 20000 + (parseInt(mine.slice(0, 6), 16) % 20000);

export default defineConfig({
  testMatch: "*.spec.mjs",
  projects: [{ name: "cue", testDir: "specs" },
    // A chat keeping to its end in WebKit too, Cue's window's engine (#855): it tells a scroll a frame later than Chromium,
    // which is what left a chat short of its end, and Chromium never showed it. Read aloud's marks too (#2075): WebKit
    // painted none on a list item's words beside its sub-list, where Chromium did. When Playwright's WebKit is installed.
    ...(existsSync(webkit.executablePath()) ? [{ name: "webkit", testDir: "specs", testMatch: /(chat-(stays-at|follows)-end|listen-lists)\.spec\.mjs$/, use: { browserName: "webkit" } }] : [])],
  fullyParallel: true,
  // Two browsers at a time, not one per core: each browser that opens makes macOS check the permissions of the app
  // that started the run, and many at once (above all next to a build) can stall the Mac's window server.
  workers: +process.env.CUE_UI_WORKERS || 2,
  forbidOnly: true,
  retries: 0,
  reporter: [["list"]],
  // This checkout's own too: a run empties its folder as it starts, so a shared one loses another run's traces.
  outputDir: `${process.env.TMPDIR || "/tmp"}/cue-ui-results-${mine.slice(0, 8)}`,
  use: {
    baseURL: `http://127.0.0.1:${port}/tests/ui/`,
    browserName: "chromium",
    headless: true,
    viewport: { width: 1280, height: 800 },
    deviceScaleFactor: 1,
    timezoneId: "UTC",
    locale: "en-US",
    colorScheme: "light",
  },
  webServer: {
    command: `node serve.mjs ${port}`,
    url: `http://127.0.0.1:${port}/tests/ui/app.html`,
    reuseExistingServer: false,
    stdout: "ignore",
  },
});
