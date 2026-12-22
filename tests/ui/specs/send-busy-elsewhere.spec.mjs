// Your message to a session mid-turn on work its chat doesn't show (#1463): the line under it says it's delivered (or
// queued) and who is busy with something else, not that it waits for it to read it. A Cue notice the lead took is such
// work (Activity's, not its chat's); so is a turn that began on nothing in the thread (a background step's finish).
// Once that turn ends the line is what it was; a turn on your own words is plain waiting (Queued · goes in when free).
import { test, expect, openDesk } from "./cue.mjs";

/** Session `sid`'s thread: your words, its reply, then (`notice`) a Cue notice it took, mid-turn on it since then,
 *  and your message on its way (`step`). `turn`: "working" or "waiting". */
const lay = (page, sid, { notice, step, turn }) => page.evaluate(([sid, notice, step, turn]) => {
  const s = sessionOf(sid), t = Date.now() - 300000;
  s.thread = [
    { at_ms: t, role: "you", text: "Plan the next items" },
    { at_ms: t + 10000, role: "agent", text: "Filed them, three in all." },
    ...(notice ? [{ at_ms: t + 20000, role: "you", cue: true, kind: "notice", text: "Cue: #d2 landed on main." }] : []),
    { at_ms: t + 30000, role: "you", text: "and the next one after that?", pending: true, step },
  ];
  Object.assign(s, { state: turn, since_ms: t + 20000, compacting_ms: 0 });
  renderMain();
}, [sid, notice, step, turn]);

test("the lead's chat: Delivered · Desk lead is busy with something else while it's on a Cue notice, plain waiting after", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await lay(page, "lead", { notice: true, step: "delivered", turn: "working" });
  const row = page.locator(".dk-chat .cv-you", { hasText: "and the next one after that?" });
  await expect(row).toContainText("Delivered · Desk lead is busy with something else");
  await expect(row).not.toContainText("waiting for it to read it");
  // On its way: only Cancel (#1790).
  await expect(row.locator('button:not([data-act="cancel-send"])')).toHaveCount(0);
  await expect(page.locator(".dk-chat")).not.toContainText("#d2 landed on main");
  // That turn over: as before, waiting for it to read it.
  await lay(page, "lead", { notice: true, step: "delivered", turn: "waiting" });
  await expect(row).toContainText("Delivered · waiting for it to read it");
  await expect(row).not.toContainText("busy with something else");
});

test("a session's chat: a turn begun on nothing in it is busy with something else; one on your words is plain Queued", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await page.locator('.nrow[data-big="n1"]').click();
  // Mid-turn since after its last reply, with nothing of yours or Cue's that began it: a background step.
  await lay(page, "relay", { notice: false, step: "queued", turn: "working" });
  const row = page.locator(".active-pane .cv-you.pending").last();
  await expect(row).toContainText(/Queued · .+ is busy with something else/);
  await expect(row).not.toContainText("goes in at its next step");
  // A turn on your own words (taken as it began): plain waiting, as it always said.
  await page.evaluate(() => {
    const s = sessionOf("relay");
    s.thread.splice(2, 0, { at_ms: s.since_ms - 1000, role: "you", text: "check the retries too" });
    renderMain();
  });
  await expect(row).toContainText("Queued · goes in at its next step");
  await expect(row).not.toContainText("busy with something else");
});
