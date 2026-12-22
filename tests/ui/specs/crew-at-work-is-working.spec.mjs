// A session whose turn is over while its crew works (#1867) is working, everywhere it's shown, on this Mac or another:
// the Desk's sessions column (Working, not Idle, and its "N of M busy"), the Sessions tab (a working dot, "its crew
// member is at work", in "N working") and its Desk item under Working. Cue sends `background` with every session; for a
// session it hosts on another machine it can read 0 while `helpers` (the agents it waits on) still says 1, which put
// such a session under Idle. Once its crew is done it's idle again.
import { test, expect, openDesk } from "./cue.mjs";

/** Session `s-crew` on the cue Desk, holding item d1867, its turn over ("agent") while one agent of its works. */
const addCrewLead = (cue, machine, team) => cue.change((st, { machine, team }) => {
  st.sessions.push({ session_id: "s-crew", name: "crew-lead", project: "cue", cwd: "/Users/me/cue", machine, hosted: true, state: "agent", driven_by: "1 background agent", helpers: 1, background: 0, scripts: 0, since_ms: Date.now() - 600000, thread: [], team });
  const d = st.desk.projects.find((x) => x.project === "cue");
  d.members.push("s-crew");
  const base = d.items.find((i) => i.state === "working") || d.items[0];
  d.items.push({ ...base, id: "d1867", title: "Crew at work", state: "working", waiting: "", stopped: false, ask: null, holder: { kind: "session", sid: "s-crew", name: "crew-lead", machine } });
}, { machine, team });

/** Which group of the Desk's sessions column `sid`'s row is under. */
const deskGroup = (page, sid) => page.evaluate((sid) => {
  let g = "";
  for (const el of document.querySelectorAll(".dkn-side .dkn-list > *")) {
    if (el.matches(".dkn-sg")) g = el.querySelector("b")?.textContent || "";
    if (el.matches(`[data-desk-chat-of="${sid}"]`)) return g;
  }
  return null;
}, sid);

const done = [{ call: "c1", agent_id: "a1", name: "first-try", state: "reviewed" }];
const variants = [
  ["another machine, its crew member not listed yet", "build-box", []],
  ["another machine, its crew member listed at work", "build-box", [...done, { call: "c2", agent_id: "a2", name: "guard-final", state: "working", step: "Editing" }]],
  ["this Mac", "", []],
];
for (const [label, machine, team] of variants) {
  test(`a session whose crew works is listed and counted as working: ${label} (#1867)`, async ({ page, cue }) => {
    await page.setViewportSize({ width: 1800, height: 900 });
    await cue.open("desk");
    await openDesk(page);
    const panel = page.locator(".dkn-side .dkn-cnt");
    const panelCount = async () => Number(((await panel.textContent()).match(/(\d+) working/) || [0, 0])[1]);
    const before = await panelCount();
    await addCrewLead(cue, machine, team);
    const row = page.locator('.dkn-side [data-desk-chat-of="s-crew"]');
    await expect(row).toHaveCount(1);
    await expect.poll(() => deskGroup(page, "s-crew")).toBe("WORKING");
    await expect(row.locator(".dkn-d").first()).not.toHaveClass(/idle/);
    // Its item counts at work in the column's head.
    await expect.poll(panelCount).toBe(before + 1);

    // The Sessions tab: a working dot, the reason in words, in the head's "N working".
    await page.evaluate(() => { view = "sessions"; renderMain(); });
    const tile = page.locator('.sx-item[data-sid="s-crew"]');
    await expect(tile.locator(".sx-dot")).toHaveClass(/busy/);
    await expect(tile.locator(".sx-l.run")).toHaveText("its crew member is at work");
    const svCount = async () => Number(((await page.locator(".sv-count").textContent()).match(/(\d+) working/) || [0, 0])[1]);
    const withCrew = await svCount();
    expect(withCrew).toBeGreaterThan(0);

    // Its crew done: idle again, everywhere.
    await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "s-crew"); s.helpers = 0; s.driven_by = ""; s.team = (s.team || []).map((t) => ({ ...t, state: "reviewed" })); });
    await expect(tile.locator(".sx-dot")).toHaveClass(/idle/);
    await expect.poll(svCount).toBe(withCrew - 1);
    await page.evaluate(() => { view = "desk"; renderMain(); });
    await expect.poll(() => deskGroup(page, "s-crew")).toBe("IDLE");
    await expect.poll(panelCount).toBe(before);
  });
}

test("⌘D on a session whose own turn is over while its crew works tells you when it's done, not \"nothing running\" (#1867)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 900 });
  await cue.open("desk");
  // Its turn over for you ("waiting"), a crew member of its at work: Cue's count of its agents not in yet.
  await addCrewLead(cue, "", [{ call: "c2", agent_id: "a2", name: "guard-final", state: "working", step: "Editing" }]);
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "s-crew"); s.state = "waiting"; s.helpers = 0; s.driven_by = ""; });
  await page.evaluate(() => { view = "sessions"; renderMain(); });
  await page.locator('.sx-item[data-sid="s-crew"]').click();
  await page.keyboard.press("Meta+d");
  await cue.called("set_watch", { sessionId: "s-crew", on: true });
  await expect(page.getByText("Telling you when this is done")).toBeVisible();
  // Its crew done: nothing left to tell you about.
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "s-crew"); s.watch_ms = 0; s.team[0].state = "reviewed"; });
  const asked = (await cue.calls("set_watch")).length;
  await page.keyboard.press("Meta+d");
  await expect(page.getByText("Nothing running to tell you about")).toBeVisible();
  expect((await cue.calls("set_watch")).length).toBe(asked);
});
