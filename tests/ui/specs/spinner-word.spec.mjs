// A terminal session at work: the line under its chat says the word Claude Code's own spinner shows in its terminal
// ("Pondering…", or your spinnerVerbs) in place of its latest step. One with no spinner word (hosted, Pi, Codex, or a
// terminal Cue can't read) keeps its step, as before.
import { test, expect, openDesk } from "./cue.mjs";

const openHost = async (page, cue, s) => {
  await cue.open("desk");
  await cue.change((st, s) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, said: [] });
    Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", since_ms: Date.now() - 90000, doing: "Running: npm test", doing_ms: Date.now() - 5000, ...s });
  }, s);
  await openDesk(page);
  await page.locator('[data-desk-item="d5"]').first().click();
  return page.locator(".dk-right .dkn-sp[data-desk-page='session'] .cv-status");
};

test("a session with a spinner word shows it in place of its step, timed from the turn's start", async ({ page, cue }) => {
  const status = await openHost(page, cue, { spinner: "Pondering…" });
  await expect(status.locator(".cv-what")).toHaveText("Pondering…");
  await expect(status).not.toContainText("npm test");
  await expect(status).toContainText(/· 1m/);
  // A custom phrase, as the terminal shows it; the next read follows it.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").spinner = "Shipping it before lunch…"; });
  await expect(status.locator(".cv-what")).toHaveText("Shipping it before lunch…");
});

test("one without a spinner word keeps its step", async ({ page, cue }) => {
  const status = await openHost(page, cue, {});
  await expect(status.locator(".cv-what")).toHaveText("Running: npm test");
});
