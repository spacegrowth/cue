// A session's crew shows at the bottom of every chat that session has (#1285): the Board's chat, the Desk lead's, a
// Desk session's and an item's (its holder's). All draw it with one part (agents.js boardAgents, on the box): the
// members at work, one line each, then the ones that finished in the last hour under one "N done ›" line that opens
// them in place (since #1937 a line of chips over them: Working, Done, All). A crew whose last member just finished
// doesn't vanish from the chat. Before, the Desk lead's chat
// didn't draw the part at all, and finished members left every chat at once, so a crew that had just done its work
// showed nothing at the bottom; no spec checked each chat kind with a finished crew.
import { test, expect, openDesk } from "./cue.mjs";

/** Session `sid`'s crew: one at work, one finished 10 minutes ago, one finished two hours ago (out of the box's hour). */
const crew = (cue, sid) => cue.change((st, sid) => {
  const s = st.sessions.find((x) => x.session_id === sid), t = Date.now();
  const m = (name, state, started, ended) => ({ agent_id: `id-${name}`, call: `call-${name}`, name, state, started_ms: t - started, ended_ms: ended ? t - ended : 0, files: [], summary: "", step: state === "working" ? "Reading the parser" : "", what: `the ${name} part`, asked: "Do your part." });
  s.team = [m("parser", "working", 20 * 60000, 0), m("docs-fix", "done", 30 * 60000, 10 * 60000), m("old-one", "done", 3 * 3600000, 2 * 3600000)];
}, sid);

/** The crew on box `box` (#1937): the filter's chips, Working picked with the one at work; Done the one that finished in
 *  the last hour; All both. */
async function crewOnBox(box) {
  await expect(box.locator(".ag-pick")).toHaveText(["Working 1", "Done 1", "All 2"]);
  await expect(box.locator(".ag-row .bg-name")).toHaveText(["parser"]);
  await box.locator(".ag-pick", { hasText: "Done" }).click();
  await expect(box.locator(".ag-row .bg-name")).toHaveText(["docs-fix"]);
  await box.locator(".ag-pick", { hasText: "All" }).click();
  await expect(box.locator(".ag-row .bg-name")).toHaveText(["parser", "docs-fix"]);
  await expect(box, "a member done hours ago isn't on the box").not.toContainText("old-one");
  await expect(box.locator("[title]")).toHaveCount(0);
}

test("the Board's chat has its crew at the bottom, the finished ones under Done", async ({ cue, page }) => {
  await cue.open("world-team");
  await crew(cue, "lead");
  await page.evaluate(() => openSession("lead"));
  await crewOnBox(page.locator(".active-pane .ag-board"));
});

test("a crew whose members have all finished still shows at the bottom of the chat", async ({ cue, page }) => {
  await cue.open("world-team");
  await crew(cue, "lead");
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").team.forEach((t) => { if (t.state === "working") { t.state = "done"; t.ended_ms = Date.now() - 60000; } }); });
  await page.evaluate(() => openSession("lead"));
  const box = page.locator(".active-pane .ag-board");
  await expect(box.locator(".ag-none")).toHaveText("Nobody at work.");
  await box.locator(".ag-pick", { hasText: "Done 2" }).click();
  await expect(box.locator(".ag-row .bg-name")).toHaveText(["parser", "docs-fix"]);
});

test("a Desk session's chat and its item's chat have its crew at the bottom, as the Board's", async ({ cue, page }) => {
  await cue.open("desk");
  await crew(cue, "host");
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const sp = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  await crewOnBox(sp.locator(".dkn-spm > .ag-board"));
  // Its item's chat: the same part, the same rows (the fold stays open, as it's the same session's).
  await page.evaluate(() => { const i = deskOf("cue").items.find((x) => deskHolderSid(x) === "host"); deskShow({ kind: "item", id: i.id }); });
  await expect(sp.locator(".dkn-spm > .ag-board .ag-row .bg-name")).toHaveText(["parser", "docs-fix"]);
});

test("the Desk lead's chat has its own agents and crew at the bottom, gone while its Agents tab lists them", async ({ cue, page }) => {
  await cue.open("desk");
  await crew(cue, "lead");
  await openDesk(page);
  const box = page.locator(".dk-right .ag-board");
  await crewOnBox(box);
  await page.locator('.dk-tab[data-desk-tab="agents"]').click();
  await expect(box).toHaveCount(0);
});
