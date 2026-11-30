// #1156 (option D of #1155): each of the agent's turns opens with one quiet head line, and its mark shows once: one mark
// at most on a head line, on the first turn of a run of its turns only (none on the turns straight after it), and none
// on a crew member's head line, whose view shows the mark right above it.
import { test, expect, openDesk } from "./cue.mjs";

/** Each visible turn head line in `scope`: how many marks (a badge or an agent icon) it holds. */
const marks = (scope) => scope.locator(".mg-th").evaluateAll((els) => els.filter((e) => e.offsetParent).map((e) => e.querySelectorAll(".badge, .mg-th-mk, .stx-ic").length));

test("an item's chat: one mark per turn head at most, and only on the first of a run of turns", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const now = Date.now(), s = st.sessions.find((x) => x.session_id === "host");
    s.thread = [
      { role: "you", text: "About #d4 (Rail dot blinks): the dot blinks for a reply I didn't send", at_ms: now - 900000 },
      { role: "agent", text: "Looking at the rail dot.", at_ms: now - 880000 },
      { role: "agent", text: "Fixed the rail dot: it blinks only for a session you wrote to.", at_ms: now - 860000 },
      { role: "you", text: "#d5 Hosted sessions can't open the canvas.", at_ms: now - 600000 },
      { role: "agent", text: "Chose an environment setting over a settings file. Testing the canvas now.", at_ms: now - 300000 },
    ];
  });
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const chat = page.locator('.dk-right .dkn-sp[data-desk-page="session"] [data-desk-chat="host"]');
  await expect(chat.getByText("Testing the canvas now.")).toBeVisible();
  // Two replies in a row are two turns: the second's head line has no mark; after your message the next turn has it again.
  expect((await marks(chat)).slice(-3)).toEqual([1, 0, 1]);
});

test("the lead's chat: no turn head carries more than one mark", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".mg-th").first()).toBeVisible();
  const n = await marks(chat);
  expect(n.length).toBeGreaterThan(0);
  expect(n.every((x) => x <= 1)).toBe(true);
  expect(n[0]).toBe(1);
});

test("a crew member's chat: its head line has no mark, its view's head shows it once", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const now = Date.now(), host = st.sessions.find((s) => s.session_id === "host");
    host.team = [{ agent_id: "a-grid", call: "call-grid", name: "grid-fix", what: "Fix the grid gap", asked: "Fix the gap under the grid on narrow windows.",
      state: "done", files: ["ui/grid.js"], summary: "Fixed: the gap is gone.", started_ms: now - 9 * 60000, ended_ms: now - 60000 }];
  });
  await cue.override("session_steps", ({ sessionId }) => {
    const now = Date.now();
    if (sessionId !== "host") return { version: 0, turns: [] };
    return { version: 1, turns: [], helpers: [{ id: "a-grid", desc: "grid-fix", kind: "general-purpose", model: "", step: "", started_ms: now - 9 * 60000,
      finished_ms: now - 60000, last_ms: now - 60000, tokens: 0, running: false, more: 0, items: [
        { t: "step", id: "s1", kind: "read", verb: "Read", subject: "ui/grid.js", mono: true, result: "120 lines", bad: false, done: true, at_ms: now - 8 * 60000 },
        { t: "say", text: "Done: the gap under the grid is gone.", at_ms: now - 60000 }] }] };
  });
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  await page.locator('.dk-right .dkn-sp[data-desk-page="session"] [data-desk-c-stab="agents"]').click();
  await page.evaluate(() => { helperView = { sid: "host", id: "a-grid" }; renderMain(); });
  const v = page.locator(".dk-right");
  await expect(v.locator(".ag-chat > .mg-th .mg-who")).toHaveText("grid-fix");
  expect(await marks(v.locator(".ag-chat"))).toEqual([0]);
  await expect(v.locator(".ag-view-head .stx-ic")).toHaveCount(1);
});
