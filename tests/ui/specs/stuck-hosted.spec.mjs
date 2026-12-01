// A session at work that has gone quiet: one Cue runs in the background has no terminal to look in, so the line
// under its chat offers Stop instead; a terminal session still points at its terminal.
import { test, expect, openDesk } from "./cue.mjs";

const openQuiet = async (page, cue, s) => {
  await cue.open("desk");
  await cue.change((st, s) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, said: [] });
    Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", since_ms: Date.now() - 600000, doing: "Writing…", doing_ms: Date.now() - 480000, stuck_ms: Date.now() - 420000, ...s });
  }, s);
  await openDesk(page);
  await page.locator('[data-desk-item="d5"]').first().click();
  return page.locator(".dk-right .dkn-sp[data-desk-page='session'] .cv-status.stuck");
};

test("a quiet background session offers Stop, not its terminal", async ({ page, cue }) => {
  const status = await openQuiet(page, cue, { hosted: true });
  await expect(status).toContainText("No new output for 7m");
  await expect(status).toContainText("Stop ends its turn");
  await expect(status).not.toContainText("terminal");
  await expect(status.locator('[data-act="interrupt"]')).toHaveText("Stop");
});

test("a quiet terminal session still points at its terminal", async ({ page, cue }) => {
  const status = await openQuiet(page, cue, { hosted: false });
  await expect(status).toContainText("it's in its terminal");
});
