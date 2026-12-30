// What a working session's line says (#2038): "Writing" only while it writes, how long nothing has come from it, a
// connection or a log's copy that Cue lost, and its context as tokens until its own window is known.
import { test, expect, openDesk } from "./cue.mjs";

const line = async (page, cue, s) => {
  await cue.open("desk");
  await cue.change((st, s) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, said: [] });
    const at = (k) => (s[k] ? { [k]: Date.now() - s[k] * 1000 } : {});
    Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", hosted: true, spinner: "", ...s, ...at("since_ms"), ...at("doing_ms"), ...at("quiet_ms"), ...at("unheard_ms") });
  }, s);
  await openDesk(page);
  await page.locator('[data-desk-item="d5"]').first().click();
  return page.locator(".dk-right .dkn-sp[data-desk-page='session'] .cv-status").first();
};

test("a file it writes is named, with how long it has been at it", async ({ page, cue }) => {
  const l = await line(page, cue, { since_ms: 200, doing: "Writing notes.md", doing_ms: 70 });
  await expect(l).toHaveText(/^Writing notes\.md · 1m/);
  await expect(l).not.toContainText("nothing new");
});

test("quiet for a while, it says how long nothing has come", async ({ page, cue }) => {
  const l = await line(page, cue, { since_ms: 200, doing: "Thinking…", doing_ms: 100, quiet_ms: 40 });
  await expect(l).toHaveText(/^Thinking… · nothing new for 4\ds/);
});

test("quiet from the start of its turn, the same", async ({ page, cue }) => {
  const l = await line(page, cue, { since_ms: 40, doing: "", quiet_ms: 40 });
  await expect(l).toHaveText(/^Thinking · nothing new for 4\ds/);
});

test("a lost connection is said, with what it was last seen doing", async ({ page, cue }) => {
  const l = await line(page, cue, { since_ms: 200, doing: "Editing a.rs", doing_ms: 100, machine: "box", unheard: "connection", unheard_ms: 40 });
  await expect(l).toHaveText(/^Lost the connection to box 4\ds ago\. It may still be working\. Last seen: Editing a\.rs\.$/);
});

test("a go-ahead that doesn't reach its machine is said, not Thinking", async ({ page, cue }) => {
  const l = await line(page, cue, { since_ms: 200, doing: "Thinking…", doing_ms: 100, machine: "box", unheard: "answer", unheard_ms: 40 });
  await expect(l).toHaveText(/^Cue's go-ahead hasn't reached box for 4\ds\. Cue keeps trying\.$/);
});

test("so is a log whose copy stopped", async ({ page, cue }) => {
  const l = await line(page, cue, { since_ms: 200, doing: "Thinking…", doing_ms: 100, machine: "box", unheard: "log", unheard_ms: 40 });
  await expect(l).toHaveText(/^The copy of its log from box stopped 4\ds ago\. It may still be working\. Last seen: Thinking\.$/);
});
