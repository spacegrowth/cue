// #1302, a hosted lead's crew in its Agents tab: a click on a member's row opens its chat, even once its steps have left
// the live feed (read from the transcript then; a member carried over a handoff from its old lead's); one that changed
// nothing Cue can see is just "done", with no Commit and no words about files; one carried over a handoff that changed
// nothing isn't listed (this lead never started it).
import { test, expect } from "./cue.mjs";

const TEAM_ASK = "n1793984390004";

test.beforeEach(async ({ cue, page }) => {
  await cue.open("world-team");
  await page.locator(`.nrow[data-big="${TEAM_ASK}"]`).click();
  await page.locator('.ag-board .ag-row.need [data-act="allow"]').click();
  await page.waitForFunction((id) => !state.items.some((i) => i.id === id), TEAM_ASK);
  const now = await page.evaluate(() => Date.now());
  await cue.change((st, now) => {
    const lead = st.sessions.find((s) => s.session_id === "lead");
    const done = (o) => ({ state: "done", files: [], summary: "", started_ms: now - 9 * 60000, ended_ms: now - 2 * 60000, step_ms: now - 2 * 60000, ...o });
    lead.team.push(
      done({ agent_id: "id-look", call: "call-look", name: "look", what: "Find why install can't restart Cue", step: "Not reviewed: no changes Cue can see in a git repo" }),
      done({ agent_id: "id-old", call: "call-old", name: "old-nothing", what: "Fix re-route", from: "lead-before", step: "Not reviewed: no changes Cue can see in a git repo" }),
      done({ agent_id: "id-oldwork", call: "call-oldwork", name: "old-work", what: "Rename the lead", from: "lead-before", files: ["ui/desk_lead.js"], stat: "1 file +4 −1" }),
    );
  }, now);
  // Their steps are in no live feed: only the transcript has them (the old lead's for the carried one).
  await cue.override("session_bg_helper", ({ sessionId, id }, now) => {
    const ok = (sessionId === "lead" && id === "id-look") || (sessionId === "lead-before" && id === "id-oldwork");
    const name = id === "id-look" ? "look" : "old-work";
    return ok ? { id, desc: name, kind: "general-purpose", model: "", teammate: true, name, step: "", started_ms: now - 9 * 60000,
      finished_ms: now - 2 * 60000, last_ms: now - 2 * 60000, tokens: 0, running: false, more: 0, items: [{ t: "say", text: "Found it.", at_ms: now - 2 * 60000 }] } : null;
  }, now);
  await page.locator('.stab[data-bg-tab="agents"]').click();
  await page.locator('.bg-slot .ag-list .ag-pick', { hasText: "All" }).click();
});

test("one that changed nothing is just done: no Commit, nothing about files", async ({ page }) => {
  const look = page.locator(".bg-slot .ag-list .ag-w", { hasText: "look" });
  await expect(look.locator(".bg-meta")).toHaveText(/^· crew · \d+m · done$/);
  await expect(look.locator("[data-mt-act]"), "no Commit, no Diff").toHaveCount(0);
  await expect(look).not.toContainText("Cue doesn't know");
  await expect(look).not.toContainText("Not reviewed");
});

test("every crew row lines up: the same height, one line, its detail beside its name, its action on that line", async ({ page }) => {
  const rows = page.locator('.bg-slot .ag-list .ag-row.ag-crew:not(.ag-two)');
  await expect(rows).not.toHaveCount(0);
  const boxes = await rows.evaluateAll((els) => els.map((r) => {
    const box = (s) => { const e = r.querySelector(s); if (!e) return null; const b = e.getBoundingClientRect(); return { x: b.x, y: b.y, h: b.height, w: b.width }; };
    const meta = r.querySelector(".bg-meta"), range = document.createRange();
    range.selectNodeContents(meta);
    const rects = [...range.getClientRects()].filter((x) => x.width > 0), lines = new Set(rects.map((x) => Math.round(x.top))).size;
    return { h: r.getBoundingClientRect().height, name: box(".bg-name"), meta: { x: Math.min(...rects.map((x) => x.left)), y: rects[0].top, h: rects[0].height }, lines, act: box(".ag-acts"), chev: box(".ag-chev"), text: meta.textContent };
  }));
  for (const b of boxes) {
    expect(b.h, `${b.text}: the same height as the first`).toBeCloseTo(boxes[0].h, 0);
    expect(b.meta.x, `${b.text}: its detail after its name`).toBeGreaterThan(b.name.x + b.name.w - 1);
    expect(Math.abs(b.meta.y + b.meta.h / 2 - (b.name.y + b.name.h / 2)), `${b.text}: on its name's line`).toBeLessThan(4);
    expect(b.lines, `${b.text}: one line`).toBe(1);
    if (b.act) expect(Math.abs(b.act.y + b.act.h / 2 - (b.chev.y + b.chev.h / 2)), `${b.text}: its action on the › line`).toBeLessThan(3);
  }
  await expect(page.locator(".bg-slot .ag-list .ag-w", { hasText: "old-work" }).locator('[data-mt-act="diff"]'), "a row's action is there").toHaveCount(1);
});

test("a click on its row opens its chat, read from the transcript", async ({ cue, page }) => {
  await page.locator(".bg-slot .ag-list .ag-w", { hasText: "look" }).locator(".ag-row").click();
  await expect(page.locator(".ag-view-name")).toHaveText("look");
  expect((await cue.called("session_bg_helper", { id: "id-look" })).args.sessionId).toBe("lead");
});

test("one carried over a handoff: listed only with work to commit, and opens from its old lead's transcript", async ({ cue, page }) => {
  const list = page.locator(".bg-slot .ag-list");
  await expect(list.locator(".ag-w", { hasText: "old-nothing" }), "changed nothing: not this lead's").toHaveCount(0);
  const work = list.locator(".ag-w", { hasText: "old-work" });
  await expect(work).toHaveCount(1);
  await work.locator(".ag-row").click();
  await expect(page.locator(".ag-view-name")).toHaveText("old-work");
  expect((await cue.called("session_bg_helper", { id: "id-oldwork" })).args.sessionId).toBe("lead-before");
});
