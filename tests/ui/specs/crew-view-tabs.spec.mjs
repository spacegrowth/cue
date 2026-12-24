// #1149, a crew member opened from its session's Agents tab has a session page's tab row with only its own part: Chat
// (what it was asked, its steps, and "Its answer" only once it has finished), Decisions (its own DECIDED lines),
// Scripts (the commands it ran, a failed one red; the red "1 failed" opens it) and Files (what it changed, the one diff
// page); no Activity tab, no Diff button, Stop while it works, and no title= tooltips.
import { test, expect, openDesk } from "./cue.mjs";

/** Session host's crew member "grid-fix" (agent "a-grid"), at work (`running`) or finished, with a command that failed
 *  and one that passed, and words from the middle of its work; its lead's crew log has its call and one of the lead's. */
async function crew(cue, running) {
  const now = await cue.page.evaluate(() => Date.now());
  await cue.change((st, { now, running }) => {
    const host = st.sessions.find((s) => s.session_id === "host");
    host.team = [{ agent_id: "a-grid", call: "call-grid", name: "grid-fix", what: "Fix the grid gap", asked: "Fix the gap under the grid on narrow windows.",
      state: running ? "working" : "done", files: ["ui/grid.js"], summary: running ? "Halfway: the gap comes from the footer." : "Fixed: the gap is gone.", started_ms: now - 9 * 60000, ended_ms: running ? 0 : now - 60000 }];
    host.crew_log = [
      { id: "g1", at_ms: now - 3 * 60000, who: "grid-fix", kind: "decided", what: "Kept the footer's height", why: "the gap was its margin" },
      { id: "g2", at_ms: now - 2 * 60000, who: "lead", kind: "decided", what: "Left the header alone", why: "out of scope" },
    ];
  }, { now, running });
  await cue.override("session_steps", ({ sessionId }, { now, running }) => {
    if (sessionId !== "host") return { version: 0, turns: [] };
    const step = (id, kind, verb, subject, result, m, o = {}) => ({ t: "step", id, kind, verb, subject, mono: true, result, bad: false, done: true, at_ms: now - m * 60000, ...o });
    const items = [
      step("s1", "read", "Read", "ui/grid.js", "120 lines", 8),
      { t: "say", text: "The gap comes from the footer's margin.", at_ms: now - 7 * 60000 },
      step("s2", "run", "Ran", "npm test -- grid", "exit 1", 6, { bad: true }),
      step("s3", "edit", "Edited", "ui/grid.js", "+3 −1", 5),
      step("s4", "run", "Ran", "npm test -- grid", "Tests: 12 passed", 4),
      ...(running ? [] : [{ t: "say", text: "Done: the gap under the grid is gone.", at_ms: now - 60000 }]),
    ];
    return { version: running ? 3 : 4, turns: [], helpers: [{ id: "a-grid", desc: "grid-fix", kind: "general-purpose", model: "", step: "", started_ms: now - 9 * 60000,
      finished_ms: running ? 0 : now - 60000, last_ms: now - 60000, tokens: 0, running, more: 0, items }] };
  }, { now, running });
}

async function openCrew(page) {
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const sp = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  await sp.locator('[data-desk-c-stab="agents"]').click();
  // Its row's › (every row under the All chip, #1937, so opened as the › does).
  await sp.locator(".bg-page .ag-pick", { hasText: "All" }).click();
  await expect(sp.locator(".bg-page")).toContainText("Crew");
  await page.evaluate(() => { helperView = { sid: "host", id: "a-grid" }; renderMain(); });
  await expect(page.locator(".dk-right .ag-view-head")).toContainText("grid-fix");
  return page.locator(".dk-right");
}

test("a crew member's view has Chat, Decisions, Scripts and Files, its own part in each", async ({ page, cue }) => {
  await cue.open("desk");
  await crew(cue, false);
  const v = await openCrew(page);
  const tabs = v.locator(".ag-stabs .stab");
  await expect(tabs).toHaveText(["Chat", "Decisions", "Scripts1 failed", /^Files/]);
  await expect(v.locator('.ag-stabs [data-ag-tab="scripts"] .stab-n.bad')).toHaveText("1 failed");
  // Chat: what it was asked, its steps, its answer at the end now that it's over.
  await expect(v.locator(".ag-chat .ag-brief")).toContainText("Fix the gap under the grid");
  await expect(v.locator(".ag-chat .bg-view-reply:not(.ag-ask)")).toContainText("its answer");
  await expect(v.locator(".ag-chat .bg-view-reply:not(.ag-ask) .msg")).toHaveText("Done: the gap under the grid is gone.");
  // Its work opens with a quiet head line, its name said once (#1156), right under the brief; its answer has no ground.
  await expect(v.locator(".ag-chat > .mg-th")).toHaveCount(1);
  await expect(v.locator(".ag-chat > .mg-th .mg-who")).toHaveText("grid-fix");
  await expect(v.locator(".ag-chat > .ag-brief + .mg-th")).toHaveCount(1);
  await expect(v.locator(".ag-chat .ag-answer")).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
  // Its lead's brief is flat too (#1149): no ground on a crew member's page.
  await expect(v.locator(".ag-chat .ag-brief")).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
  await expect(v.locator(".ag-chat .ag-brief")).toHaveCSS("padding-left", "0px");
  // Both open with a head line as a session's chat has (#1173, option A of #1164): the mark, who, what and how long ago.
  await expect(v.locator(".ag-chat .ag-brief > .ag-hl")).toHaveText(/^C\s*\S+ asked it · .+ ago$/);
  await expect(v.locator(".ag-chat .ag-answer > .ag-hl")).toHaveText(/^C\s*grid-fix its answer · .+ ago$/);
  await expect(v.locator(".ag-chat .bg-view-k")).toHaveCount(0);
  // No Diff button (its Files tab has them); no Stop once it's done.
  await expect(v.locator('[data-mt-act="diff"]')).toHaveCount(0);
  await expect(v.locator('[data-mt-act="stop"]')).toHaveCount(0);
  await expect(v.locator(".dk-hv [title], .ag-view-head [title], .ag-stabs [title], .bg-view-foot [title]")).toHaveCount(0);

  // Decisions: its own call, not its lead's.
  await tabs.nth(1).click();
  await expect(v.locator('[data-ag-tab="decisions"]')).toHaveAttribute("aria-selected", "true");
  await expect(v.locator("[data-chat-decs]")).toContainText("Kept the footer's height");
  await expect(v.locator("[data-chat-decs]")).not.toContainText("Left the header alone");

  // Scripts: the commands it ran, how each ended, the failed one red; not its reads or edits.
  await tabs.nth(2).click();
  const runs = v.locator(".ag-runs .stx-line");
  await expect(runs).toHaveCount(2);
  await expect(runs.nth(0)).toHaveClass(/\bbad\b/);
  await expect(runs.nth(0)).toContainText("exit 1");
  await expect(runs.nth(1)).not.toHaveClass(/\bbad\b/);
  await expect(runs.nth(1)).toContainText("Tests: 12 passed");
  await expect(v.locator(".ag-runs")).not.toContainText("ui/grid.js");

  // Files: the one diff page, on its files.
  await tabs.nth(3).click();
  await expect(v.locator("[data-diff-slot] .dv-body")).toBeVisible();
  await expect(v.locator("[data-diff-slot]")).toContainText("grid");

  // The red "1 failed" by its steps' count opens Scripts.
  await tabs.nth(0).click();
  await v.locator(".bg-view-meta .ag-failed").click();
  await expect(v.locator('[data-ag-tab="scripts"]')).toHaveAttribute("aria-selected", "true");
  await expect(v.locator(".ag-runs")).toBeVisible();
});

test("while a crew member works, its view has no answer yet and Stop is there", async ({ page, cue }) => {
  await cue.open("desk");
  await crew(cue, true);
  const v = await openCrew(page);
  await expect(v.locator(".ag-stabs .stab")).toHaveText(["Chat", "Decisions", "Scripts1 failed", /^Files/]);
  await expect(v.locator(".ag-chat")).toContainText("The gap comes from the footer's margin.");
  // Neither its words from the middle of its work nor what Cue kept of it so far read as its answer.
  await expect(v.locator(".ag-chat")).not.toContainText("its answer");
  await expect(v.locator(".ag-chat")).not.toContainText("Halfway");
  await expect(v.locator('.bg-view-foot [data-mt-act="stop"]')).toBeVisible();
  await expect(v.locator('[data-mt-act="diff"]')).toHaveCount(0);
});

test("with Bullets with a clock on, the bullets' red failed count opens Scripts too", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => { st.settings.steps = { ...(st.settings.steps || {}), bullets: true }; });
  await crew(cue, false);
  const v = await openCrew(page);
  const bad = v.locator(".ag-tabbed .stx.bul .bul-bad").first();
  await expect(bad).toContainText("1 failed");
  await bad.click();
  await expect(v.locator('[data-ag-tab="scripts"]')).toHaveAttribute("aria-selected", "true");
  await expect(v.locator(".ag-runs .stx-line")).toHaveCount(2);
});

// The Desk's crew page (opened from its row under a session in the left column) has the same tabs, and a short tab
// fills the page: the box stays at the foot, where it is on Chat, not right under a short list.
test("the Desk's crew page has the same tabs; a short tab fills the page and the box stays at the foot", async ({ page, cue }) => {
  await cue.open("desk");
  await crew(cue, false);
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "crew", lead: "host", agent: "a-grid" }));
  const pg = page.locator('.dk-right .dkn-crew[data-desk-page="crew"]');
  await expect(pg.locator(".dkn-stabs .dkn-stab")).toHaveText(["Chat", "Decisions", "Scripts1 failed", /^Files/]);
  const box = pg.locator(".composer");
  await expect(box).toBeVisible();
  const bottom = async () => {
    const [b, p] = await Promise.all([box.boundingBox(), pg.boundingBox()]);
    return Math.round(p.y + p.height - (b.y + b.height));
  };
  const onChat = await bottom();
  // Decisions: one call, a short list; the box is where it was on Chat, the list's pane fills the space above it.
  await pg.locator('[data-desk-c-stab="decisions"]').click();
  await expect(pg.locator("[data-chat-decs]")).toContainText("Kept the footer's height");
  await expect(pg.locator("[data-chat-decs]")).not.toContainText("Left the header alone");
  expect(await bottom()).toBe(onChat);
  const [pane, list, foot] = await Promise.all([pg.locator(".dk-crewtab").boundingBox(), pg.locator("[data-chat-decs]").boundingBox(), box.boundingBox()]);
  expect(pane.height).toBeGreaterThan(list.height + 100);
  expect(foot.y - (pane.y + pane.height)).toBeLessThan(40);
  // Scripts: its commands, the failed one red; the box still at the foot.
  await pg.locator('[data-desk-c-stab="scripts"]').click();
  await expect(pg.locator(".ag-runs .stx-line")).toHaveCount(2);
  await expect(pg.locator(".ag-runs .stx-line").first()).toHaveClass(/\bbad\b/);
  expect(await bottom()).toBe(onChat);
  await expect(pg.locator("[title]")).toHaveCount(0);
});

test("a Desk session's short Decisions tab fills the page too: the box stays at the foot", async ({ page, cue }) => {
  await cue.open("desk");
  await crew(cue, false);
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const pg = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  const box = pg.locator(".composer");
  const bottom = async () => { const [b, p] = await Promise.all([box.boundingBox(), pg.boundingBox()]); return Math.round(p.y + p.height - (b.y + b.height)); };
  await expect(box).toBeVisible();
  const onChat = await bottom();
  await pg.locator('[data-desk-c-stab="decisions"]').click();
  await expect(pg.locator("[data-chat-decs]")).toContainText("Kept the footer's height");
  expect(await bottom()).toBe(onChat);
});

// A crew member that hands its report back by message (SubagentHandback): Cue's step feed reads the report as its own
// words, and its kept last words are Claude Code's "delivered to you as a message … Read it there". Its answer, on both
// of its pages, is the report; never that placeholder.
test("a crew member that hands back by message: its answer is its report, never the placeholder", async ({ page, cue }) => {
  await cue.open("desk");
  await crew(cue, false);
  const note = "This agent's report was delivered to you as a message from \"grid-fix\" (its SubagentHandback call). Read it there; it is not repeated here.";
  await cue.change((st, note) => { st.sessions.find((s) => s.session_id === "host").team[0].summary = note; }, note);
  const now = await page.evaluate(() => Date.now());
  await cue.override("session_steps", ({ sessionId }, now) => {
    if (sessionId !== "host") return { version: 0, turns: [] };
    const items = [{ t: "step", id: "s1", kind: "read", verb: "Read", subject: "ui/grid.js", mono: true, result: "120 lines", bad: false, done: true, at_ms: now - 8 * 60000 },
      { t: "say", text: "The gap under the grid is gone; its specs pass.", at_ms: now - 60000 }];
    return { version: 6, turns: [], helpers: [{ id: "a-grid", desc: "grid-fix", kind: "general-purpose", model: "", step: "", started_ms: now - 9 * 60000, finished_ms: now - 60000, last_ms: now - 60000, tokens: 0, running: false, more: 0, items }] };
  }, now);
  const v = await openCrew(page);
  const answer = v.locator(".ag-chat .bg-view-reply:not(.ag-ask)");
  await expect(answer.locator(".msg")).toHaveText("The gap under the grid is gone; its specs pass.");
  await expect(v.locator(".ag-chat")).not.toContainText("delivered to you as a message");
  // The Desk's crew page, the same.
  await page.evaluate(() => { helperView = null; deskShow({ kind: "crew", lead: "host", agent: "a-grid" }); });
  const pg = page.locator('.dk-right .dkn-crew[data-desk-page="crew"]');
  await expect(pg.locator(".ag-chat .bg-view-reply:not(.ag-ask) .msg")).toHaveText("The gap under the grid is gone; its specs pass.");
  await expect(pg).not.toContainText("delivered to you as a message");
  // With no feed of it, what Cue kept is the placeholder: no answer at all rather than it.
  await cue.override("session_steps", () => ({ version: 7, turns: [], helpers: [] }));
  await page.evaluate(() => { stepFeeds.delete("host"); renderMain(); });
  await expect(pg).not.toContainText("delivered to you as a message");
});

// A background crew member whose report came back by message, its own log holding no words of it: the report its lead's
// log carries (the helper's `report`) is its answer, under its turn line; the task notice's placeholder never shows.
test("a background crew member that hands back by message: the report from its lead's log is its answer", async ({ page, cue }) => {
  await cue.open("desk");
  await crew(cue, false);
  const note = "This agent's report was delivered to you as a message from \"grid-fix\" (its SubagentHandback call). Read it there; it is not repeated here.";
  await cue.change((st, note) => { st.sessions.find((s) => s.session_id === "host").team[0].summary = note; }, note);
  const now = await page.evaluate(() => Date.now());
  await cue.override("session_steps", ({ sessionId }, now) => {
    if (sessionId !== "host") return { version: 0, turns: [] };
    const items = [{ t: "step", id: "s1", kind: "read", verb: "Read", subject: "ui/grid.js", mono: true, result: "120 lines", bad: false, done: true, at_ms: now - 8 * 60000 }];
    return { version: 8, turns: [], helpers: [{ id: "a-grid", desc: "grid-fix", kind: "general-purpose", model: "", step: "", started_ms: now - 9 * 60000, finished_ms: now - 60000, last_ms: now - 60000, tokens: 0, running: false, more: 0, items,
      report: "Fixed: the grid's gap came from the footer margin.\n\nRecommendation: commit" }] };
  }, now);
  const v = await openCrew(page);
  const chat = v.locator(".ag-chat");
  await expect(chat.locator(".ag-th")).toBeVisible();
  const answer = chat.locator(".ag-answer");
  await expect(answer).toContainText("its answer");
  await expect(answer.locator(".msg")).toContainText("Fixed: the grid's gap came from the footer margin.");
  await expect(answer.locator(".msg")).toContainText("Recommendation: commit");
  // Under its turn line, after its steps.
  const order = await chat.evaluate((el) => [...el.children].map((c) => (c.classList.contains("ag-th") ? "th" : c.classList.contains("ag-answer") ? "answer" : "")).filter(Boolean));
  expect(order).toEqual(["th", "answer"]);
  await expect(v).not.toContainText("delivered to you as a message");
  // The Desk's crew page, the same.
  await page.evaluate(() => { helperView = null; deskShow({ kind: "crew", lead: "host", agent: "a-grid" }); });
  const pg = page.locator('.dk-right .dkn-crew[data-desk-page="crew"]');
  await expect(pg.locator(".ag-answer .msg")).toContainText("Fixed: the grid's gap came from the footer margin.");
  await expect(pg).not.toContainText("delivered to you as a message");
});
