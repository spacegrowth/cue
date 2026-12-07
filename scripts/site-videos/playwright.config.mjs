// The website's videos (docs/reviews/site-videos.md): Cue's own window on the UI tests' fake bridge, on made-up projects,
// recorded frame by frame. Not part of the UI tests: run it on its own, then encode (scripts/site-videos/make.sh).
//   npx playwright test -c scripts/site-videos/playwright.config.mjs
import base from "../../tests/ui/playwright.config.mjs";
import { fileURLToPath } from "node:url";

const ui = fileURLToPath(new URL("../../tests/ui/", import.meta.url));

export default {
  ...base,
  projects: [{ name: "videos", testDir: "." }],
  testMatch: "*.rec.mjs",
  workers: 1,
  timeout: 300_000,
  // A laptop's window (wide enough for the Desk's and Loops' names beside their marks), 48px taller: the caption line
  // sits under the window's cards, covering nothing.
  use: { ...base.use, viewport: { width: 1512, height: 944 }, deviceScaleFactor: 1.25 },
  webServer: { ...base.webServer, cwd: ui },
};
