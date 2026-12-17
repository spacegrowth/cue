// #1711, a hosted Pi or Codex session leads a crew too: it writes `CREW: <name> | <what to do>` and Cue starts each
// member as a hosted session of its own (same agent, same folder). The lead's team rows are the same as a Claude Code
// lead's, with one more field, `session` (the member's own session id; its agent_id too, its call "session:<id>").
// Its crew shows on its chat's box as a Claude lead's does: one at work with its live dot and Stop (the same
// team_action a Claude teammate's Stop sends), one finished with its summary; a member's name opens its own session's
// chat, not an agent's steps. Its Loops page's Agents tab lists the same crew.
import { test, expect } from "./cue.mjs";

const TEAM_ASK = "n1793984390004";

/** world-team with its lead "lead" run by `harness`, its crew two members that are sessions of their own: "parser" at
 *  work, "docs-page" finished 5 minutes ago with its summary. */
async function leadOf(cue, page, harness, flags = "") {
  await cue.open("world-team", { flags });
  await cue.change((st, [harness, ask]) => {
    // The lead's pending ask from one of its Claude teammates isn't part of this crew.
    st.items = st.items.filter((i) => i.id !== ask);
    const t = Date.now(), lead = st.sessions.find((s) => s.session_id === "lead");
    lead.harness = harness;
    lead.hosted = true;
    const mate = (sid, name, o) => ({ agent_id: sid, call: `session:${sid}`, session: sid, name, what: `the ${name} part`, asked: `Do the ${name} part.`,
      files: [], summary: "", started_ms: t - 12 * 60000, ended_ms: 0, step_ms: t - 60000, ...o });
    lead.team = [
      mate("m-parser", "parser", { state: "working", step: "Reading the parser" }),
      mate("m-docs", "docs-page", { state: "done", ended_ms: t - 5 * 60000, summary: "Wrote the docs page for the new flag." }),
    ];
    // Each member is an ordinary session in the list, run by its lead.
    for (const [sid, name, state] of [["m-parser", "parser", "working"], ["m-docs", "docs-page", "idle"]])
      st.sessions.push({ ...lead, session_id: sid, name, harness, team: [], state, driven_by: "its lead (lead)", started_ms: t - 12 * 60000 });
  }, [harness, TEAM_ASK]);
}

for (const harness of ["pi", "codex"]) {
  test.describe(`a hosted ${harness} lead's crew`, () => {
    test.beforeEach(async ({ cue, page }) => {
      await leadOf(cue, page, harness);
      await page.evaluate(() => openSession("lead"));
    });

    test("a member at work shows on its box, with its live dot", async ({ page }) => {
      const row = page.locator(".active-pane .ag-board .ag-w", { hasText: "parser" });
      await expect(row.locator(".bg-name")).toHaveText("parser");
      await expect(row.locator(".bg-meta")).toHaveText(/^· crew · \d+m$/);
      await expect(row.locator(".dot-live")).toHaveCount(1);
      // Its step is not on the one-line row (as with a Claude teammate): it is the agent's latest, and its own chat has it.
      expect(await page.evaluate(() => crewAgentsOf("lead").find((a) => a.name === "parser").latest)).toBe("Reading the parser");
      await expect(page.locator(".active-pane .ag-board [title]")).toHaveCount(0);
    });

    test("a finished member shows its summary", async ({ page }) => {
      const box = page.locator(".active-pane .ag-board");
      await box.locator(".ag-fold", { hasText: "done" }).click();
      const row = box.locator(".ag-w", { hasText: "docs-page" });
      await expect(row.locator(".bg-meta")).toContainText("Wrote the docs page for the new flag.");
    });

    test("Stop on a member at work sends the same team_action as a Claude teammate's Stop", async ({ cue, page }) => {
      await page.locator(".active-pane .ag-board .ag-w", { hasText: "parser" }).locator('[data-mt-act="stop"]').click();
      expect((await cue.called("team_action", { action: "stop" })).args).toMatchObject({ sessionId: "lead", agent: "m-parser", action: "stop" });
    });

    test("a click on a member's name opens its own session's chat, not an agent's steps", async ({ page }) => {
      await page.locator(".active-pane .ag-board .ag-w", { hasText: "parser" }).locator(".bg-name").click();
      await expect.poll(() => page.evaluate(() => active?.sid)).toBe("m-parser");
      await expect(page.locator(".ag-view-name"), "no agent's steps view").toHaveCount(0);
    });

    test("a finished member's › opens its menu: its chat, and Review as for a Claude teammate", async ({ cue, page }) => {
      const box = page.locator(".active-pane .ag-board");
      await box.locator(".ag-fold", { hasText: "done" }).click();
      await box.locator(".ag-w", { hasText: "docs-page" }).locator(".ag-chev").click();
      await box.locator('[data-mt-act="review"]').click();
      expect((await cue.called("team_action", { action: "review" })).args).toMatchObject({ sessionId: "lead", agent: "m-docs", action: "review" });
      await box.locator(".ag-w", { hasText: "docs-page" }).locator(".ag-chev").click();
      await box.locator('[data-mt-session="m-docs"]', { hasText: "Its chat" }).click();
      await expect.poll(() => page.evaluate(() => active?.sid)).toBe("m-docs");
    });

    test("crew settings, ⋯ → Cue Crew and /crew are there for it", async ({ page }) => {
      expect(await page.evaluate(() => isTeamLead("lead"))).toBe(true);
      expect(await page.evaluate(() => crewHead("lead"))).toContain("Crew settings");
      expect(await page.evaluate(() => crewMoreItem("lead"))).toContain("Cue Crew");
      expect(await page.evaluate(() => teamCmds("lead", []).map((c) => c.name))).toEqual(["crew"]);
    });
  });
}

test("a Pi lead's loop shows its crew on the Loops page, and a member opens its own chat there", async ({ page, cue }) => {
  await leadOf(cue, page, "pi", "runs=crew");
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-row[data-lp-sel="lcrew"]').click();
  await page.locator('.lpv-mid[data-loop-page="lcrew"]').waitFor();
  await page.locator('.lpv-mid [data-lpv-stab="agents"][data-sid="lead"]').click();
  const row = page.locator(".lpv-mid .ag-list .ag-w", { hasText: "parser" });
  await expect(row.locator(".bg-name")).toHaveText("parser");
  await row.locator(".bg-name").click();
  await expect(page.locator('.lpv-mid[data-loop-sess="m-parser"]')).toBeVisible();
});
