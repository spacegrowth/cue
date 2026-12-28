// A session whose request Claude can't get through, retrying it (#2043): one short line in place of Thinking ("No
// connection · try 4 of 10", or for how long when no try number is sent), Stop beside it, and nothing more.
import { test, expect, openDesk } from "./cue.mjs";

const openRetrying = async (page, cue, retry) => {
  await cue.open("desk");
  await cue.change((st, retry) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, said: [] });
    Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", hosted: true, since_ms: Date.now() - 300000, doing: "No connection · try 4 of 10", doing_ms: Date.now() - 4000, retry: { ...retry, since_ms: Date.now() - retry.ago } });
  }, retry);
  await openDesk(page);
  await page.locator('[data-desk-item="d5"]').first().click();
  return page.locator(".dk-right .dkn-sp[data-desk-page='session'] .cv-status.cv-retry");
};

test("a retrying session says no connection and the try, with Stop, never Thinking", async ({ page, cue }) => {
  const line = await openRetrying(page, cue, { label: "No connection", attempt: 4, max: 10, network: true, status: 0, error: "unknown", next_ms: 0, ago: 60000 });
  await expect(line.locator(".cv-what")).toHaveText("No connection · try 4 of 10");
  await expect(line).not.toContainText("Thinking");
  await expect(line.locator("[title]")).toHaveCount(0);
  await line.locator('[data-act="interrupt"]').click();
  expect(await cue.called("interrupt_session", { sessionId: "host" })).toBeTruthy();
});

test("with no try number it says for how long, and another failure its own short label", async ({ page, cue }) => {
  const line = await openRetrying(page, cue, { label: "Claude is overloaded", attempt: 0, max: 0, network: false, status: 529, error: "overloaded", next_ms: 0, ago: 120000 });
  await expect(line.locator(".cv-what")).toHaveText(/^Claude is overloaded · 2m/);
  await expect(line).not.toContainText("No connection");
});
