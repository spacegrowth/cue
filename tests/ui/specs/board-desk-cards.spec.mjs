// A Desk's work is never on the Board, its lead's included (it needs the Desk around it): no card in Waiting, no line
// under Sessions, none of its sessions. The header's Desk tab counts what waits on you there.
import { test, expect } from "./cue.mjs";

const T = 1_800_000_000_000;
const board = (page) => page.locator('.switch-view [data-view="board"]').click();
const waiting = (page) => page.locator(".sec-waiting .sec-body");
const sessions = (page) => page.locator(".sec-sessions .sec-body");

/** The cue Desk's host session asks to run a command, for item d5. */
const hostAsks = (cue) => cue.change((st, T) => {
  st.items.push({ id: "perm", session_id: "host", project: "cue", kind: "permission", status: "pending", tool_name: "Bash", tool_input: { command: "cargo test --lib desk" }, suggestions: [], created_ms: T });
  const d5 = st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d5");
  Object.assign(d5, { state: "needs_you", ask: { item_id: "perm", sid: "host", kind: "permission", text: "cargo test --lib desk" } });
}, T);

test("a Desk's work is never on the Board, its lead's included: no card, no line, none of its sessions; the Desk tab counts what waits there", async ({ page, cue }) => {
  await cue.open("desk");
  await hostAsks(cue);
  await board(page);
  await expect(page.locator(".dkw, .dkw-line"), "no Desk card in Waiting, no Desk line under Sessions").toHaveCount(0);
  await expect(page.locator(".sec-sessions")).not.toContainText("DESKS");
  const deskSids = await page.evaluate(() => state.sessions.map((s) => s.session_id).filter((sid) => onDeskCard(sid)));
  expect(deskSids.length, "the scenario has Desk sessions").toBeGreaterThan(0);
  for (const sid of deskSids) {
    await expect(waiting(page).locator(`[data-session="${sid}"]`), `${sid} not in Waiting`).toHaveCount(0);
    await expect(sessions(page).locator(`[data-session="${sid}"]`), `${sid} not under Sessions`).toHaveCount(0);
  }
  await expect(waiting(page).locator('[data-big="perm"]'), "its ask isn't on the Board either").toHaveCount(0);
  // What waits on you there is listed on the Desk; the Desk tab shows just its word, no count (#950).
  expect(await page.evaluate(() => deskWaitingN())).toBeGreaterThan(0);
  await expect(page.locator('.switch-view [data-view="desk"]')).toHaveText("Desk");
});

test("the Desks drawer, beside Starred and Recently answered, lists each Desk; a click opens it", async ({ page, cue }) => {
  await cue.open("desk");
  await hostAsks(cue);
  await board(page);
  await page.locator('[data-fold="desks"]').click();
  const lines = page.locator(".sec-desks .dkw-line");
  await expect(lines).toHaveCount(await page.evaluate(() => state.desk.projects.length));
  const cue1 = page.locator('.sec-desks .dkw-line[data-desk-hand="cue"]');
  await expect(cue1).toContainText("waiting on you");
  await cue1.click();
  await expect(page.locator('.switch-view [data-view="desk"]')).toHaveClass(/on/);
});

test("a session running a loop isn't on the Board; it's back once the run ends", async ({ page, cue }) => {
  await cue.open("board-waiting");
  // A session with a card in Waiting (its finished turn), and that card.
  const [sid, id] = await page.evaluate(() => { const i = state.items.find((x) => !onDeskCard(x.session_id)); return [i.session_id, i.id]; });
  const card = page.locator(`.board .col:not(.main) :is([data-session="${sid}"], [data-big="${id}"])`);
  await expect.poll(() => card.count(), "on the Board to begin with").toBeGreaterThan(0);
  const run = (status) => page.evaluate(([sid, status]) => { loopRuns = [{ id: "r1", loop_id: "l1", session_id: sid, status, goal: "tune" }]; renderMain(); }, [sid, status]);
  await run("working");
  await expect(card, "not under Waiting or Sessions while it runs a loop").toHaveCount(0);
  await run("committed");
  await expect.poll(() => card.count(), "back once the run ended").toBeGreaterThan(0);
});

test("a crew member that's a session of its own is never a card under Sessions: its lead's crew lists it (#1954)", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await board(page);
  // A session with a card of its own under Sessions, and another session to lead it.
  const sid = await sessions(page).locator("[data-session]").first().getAttribute("data-session");
  const lead = await page.evaluate((sid) => state.sessions.find((s) => s.session_id !== sid && !onDeskCard(s.session_id)).session_id, sid);
  await expect(sessions(page).locator(`[data-session="${sid}"]`), "a card of its own to begin with").not.toHaveCount(0);
  await cue.change((st, [sid, lead]) => {
    const l = st.sessions.find((s) => s.session_id === lead);
    l.team = [...(l.team || []), { call: `session:${sid}`, agent_id: sid, session: sid, name: "hi-5", state: "done", files: [], summary: "Checked.", started_ms: 1 }];
  }, [sid, lead]);
  await expect(sessions(page).locator(`[data-session="${sid}"]`), "no card of its own while it's in a lead's crew").toHaveCount(0);
  expect(await page.evaluate(([sid, lead]) => [crewSession(sid), crewSession(lead)], [sid, lead])).toEqual([true, false]);
});

test("a starred Desk session keeps the Desk's mark before its name, once (#156)", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st, T) => { for (const sid of ["host", "site"]) st.sessions.find((s) => s.session_id === sid).starred_ms = T; }, T);
  await page.evaluate(() => { try { localStorage.setItem("cue.drawer", "starred"); } catch {} });
  await board(page);
  const star = (name) => page.locator(".sec-starred [data-session]").filter({ has: page.locator(".tl-name", { hasText: new RegExp(`^${name}$`) }) });
  await expect(star("host-lead").locator(".dk-name-ic svg.dk-kic")).toHaveCount(1);
  await expect(star("site-lead").locator(".dk-name-ic")).toHaveCount(1);
  for (const el of await page.locator(".tl-top, .card-head, .nrow-top").all()) expect(await el.locator(":scope > .dk-name-ic, :scope > * > .dk-name-ic").count()).toBeLessThanOrEqual(1);
  await cue.change((st) => { for (const d of st.desk.projects) { for (const i of d.items) if (i.holder?.sid === "site") i.state = "done"; if (d.lead?.sid === "site") d.lead = null; } });
  await expect(star("site-lead").locator(".dk-name-ic")).toHaveCount(1);
  await cue.change((st) => { for (const d of st.desk.projects) d.members = (d.members || []).filter((sid) => sid !== "site"); });
  await expect(star("site-lead").locator(".dk-name-ic")).toHaveCount(0);
  // Opened, its chat's title has it before the name.
  await star("host-lead").click();
  const title = page.locator(".proj", { hasText: /^host-lead$/ }).last();
  await expect(title.locator("xpath=preceding-sibling::*[1]")).toHaveClass(/dk-name-ic/);
  expect(await page.evaluate(() => deskSessMark("nobody"))).toBe("");
});

test("a session that worked for a Desk long ago, off its list since and its items gone, stays off the Board; one you took off comes back (#921)", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st, T) => {
    const old = { ...st.sessions.find((s) => s.session_id === "host"), session_id: "old89", name: "cue-89", state: "waiting", since_ms: T - 86_400_000 };
    st.sessions.push(old, { ...old, session_id: "mine", name: "my-own" });
    for (const sid of ["old89", "mine"]) st.items.push({ id: `w-${sid}`, session_id: sid, project: "cue", kind: "waiting", status: "pending", tool_input: {}, created_ms: T - 60_000 });
    const d = st.desk.projects.find((p) => p.project === "cue");
    d.worked = ["host", "lead", "old89"];
  }, T);
  await board(page);
  await expect(waiting(page).locator('.nrow[data-big="w-mine"]')).toHaveCount(1);
  await expect(waiting(page).locator('.nrow[data-big="w-old89"]')).toHaveCount(0);
  await expect(sessions(page).locator('[data-session="old89"]')).toHaveCount(0);
  // Taken off the Desk by you: the Desk no longer counts it, and its card is back.
  await cue.change((st) => { st.desk.projects.find((p) => p.project === "cue").worked = ["host", "lead"]; }, T);
  await expect(waiting(page).locator('.nrow[data-big="w-old89"]')).toHaveCount(1);
});

// #1670: folded and opened again before the fold's slide ends, the drawer is open: the second click isn't a second fold.
test("a drawer folded and opened again mid-slide ends open", async ({ page, cue }) => {
  await cue.open("desk");
  await board(page);
  const head = '.sec-desks [data-fold="desks"]';
  await page.locator(head).click();
  await expect(page.locator(".sec-desks .sec-body")).toHaveCount(1);
  // Fold, and 50 ms into its 220 ms slide, open.
  await page.evaluate((head) => { document.querySelector(head).click(); setTimeout(() => document.querySelector(head).click(), 50); }, head);
  await page.waitForTimeout(500);
  await expect(page.locator(".sec-desks .sec-body")).toHaveCount(1);
  await expect(page.locator(head)).toHaveAttribute("aria-expanded", "true");
});

// #1113: only the latest five Desks, so a long list never runs past the column; their order is taken when the drawer
// opens and held while you stay on the Board (a line never jumps), afresh on the next look.
test("the Desks drawer lists the five latest Desks and N more; their order holds while it stays open, afresh once folded (#1113)", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st, T) => {
    const base = st.desk.projects[0];
    st.desk.projects = Array.from({ length: 7 }, (_, i) => ({ ...base, project: `p${i}`, name: `p${i}`, lead: null, members: [], items: [{ ...base.items[0], id: `x${i}`, project: `p${i}`, updated: T + i * 1000 }] }));
  }, T);
  await board(page);
  await page.locator('[data-fold="desks"]').click();
  const hands = () => page.locator(".sec-desks [data-desk-hand]").evaluateAll((ls) => ls.map((l) => l.dataset.deskHand));
  await expect(page.locator('.sec-desks [data-fold="desks"]')).toContainText("7");
  expect(await hands()).toEqual(["p6", "p5", "p4", "p3", "p2"]);
  await expect(page.locator(".sec-desks .dkw-all")).toHaveText(/2 more in Desk/);
  // p0 moves: the open drawer keeps its lines where they were.
  await cue.change((st, T) => { st.desk.projects.find((d) => d.project === "p0").items[0].updated = T + 60000; }, T);
  await page.evaluate(() => renderMain());
  expect(await hands()).toEqual(["p6", "p5", "p4", "p3", "p2"]);
  // Folded and opened again: the latest first.
  await page.locator('[data-fold="desks"]').click();
  await page.locator('[data-fold="desks"]').click();
  await expect.poll(hands).toEqual(["p0", "p6", "p5", "p4", "p3"]);
  await page.locator(".sec-desks .dkw-all").click();
  await expect(page.locator('.switch-view [data-view="desk"]')).toHaveClass(/on/);
});
