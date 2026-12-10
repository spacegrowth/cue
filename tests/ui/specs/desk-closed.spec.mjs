// Cold and Closed in the Desk's sessions column (#1604): idle sessions whose cache is gone and that hold no open item
// fold under COLD near the foot, shut till you open it, each row with its size (the Desk wakes one by it); one the Desk
// wakes moves back up. Whether a session's memory was freed makes no difference. CLOSED under it is only sessions
// that really ended, a row opening its chat.
import { test, expect, openDesk } from "./cue.mjs";

/** "rested" (no process, idle 5 minutes), "old" (idle 5 hours), "big" (cold, 240k), "kept" (old but holds an item),
 *  and "ended", closed two hours ago. */
const five = async (page, cue) => {
  await cue.change((st) => {
    const site = st.sessions.find((x) => x.session_id === "site"), t = Date.now();
    for (const [sid, pid, m] of [["rested", null, 5], ["old", 9000001, 300], ["big", null, 200], ["kept", null, 400]]) st.sessions.push({ ...site, session_id: sid, project: "cue", name: sid, state: "waiting", agent_pid: pid, since_ms: t - m * 60000, thread: [] });
    st.ended = [...(st.ended || []), { session_id: "ended", name: "ended", project: "cue", cwd: site.cwd, harness: "claude", machine: "", ended_ms: t - 2 * 3600000 }];
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.members.push("rested", "old", "big", "kept", "ended");
    d.items.push({ id: "d1604", project: "cue", kind: "bug", title: "Held by kept", state: "to_check", holder: { kind: "session", sid: "kept", name: "kept" }, updated: Math.floor(t / 1000) });
  });
  await page.evaluate(() => {
    const t = now();
    insCache.set("big", { tokens: 240000, until_ms: t - 3 * 3600000, last_ms: t - 4 * 3600000, said: "Big reply." });
    renderMain();
  });
};
const rows = (side) => side.locator(".dkn-list > *").evaluateAll((els) => els.map((el) => el.dataset.deskChatOf || el.dataset.session || `# ${el.textContent.replace(/\s+/g, " ").trim()}`).filter((r) => r !== "# "));

for (const scheme of ["light", "dark"]) {
  test(`cold sessions fold under COLD with their size, ended ones under CLOSED; one the Desk wakes moves back up (${scheme})`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1600, height: 1000 });
    await cue.open("desk");
    await openDesk(page);
    await five(page, cue);
    const side = page.locator(".dkn-side"), cold = side.locator('[data-desk-older="cold:cue"]'), closed = side.locator('[data-desk-older="closed:cue"]');
    await expect(cold).toHaveAttribute("aria-expanded", "false");
    await expect(cold).toHaveText(/COLD\s*· 2/);
    await expect(closed).toHaveText(/CLOSED\s*· 1/);
    let r = await rows(side);
    expect(r.slice(-2).map((x) => x.replace(/\s*·.*/, ""))).toEqual(["# ▸COLD", "# ▸CLOSED"]);
    expect(r).toContain("rested");   // its memory freed, but warm enough to be in the list
    expect(r).toContain("kept");     // holds an item waiting for your check
    expect(r).not.toContain("old");
    await cold.click({ position: { x: 150, y: 10 } });
    await expect(cold).toHaveAttribute("aria-expanded", "true");
    const big = side.locator('[data-desk-chat-of="big"]');
    await expect(big).toHaveClass(/cold/);
    await expect(big.locator(".dkn-s")).toHaveText(/^240k · 4h ago$/);
    await closed.click({ position: { x: 150, y: 10 } });
    const ended = side.locator('[data-session="ended"]');
    await expect(ended.locator(".dkn-s")).toHaveText("closed 2h ago");
    await expect(side.locator("[title]")).toHaveCount(0);
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/desk-c-cold-${scheme}.png`, clip: await side.boundingBox() });
    // The Desk wakes "old" for work: back up among the rest on the next update.
    await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "old"); s.state = "working"; s.since_ms = Date.now(); });
    await expect(cold).toHaveText(/COLD\s*· 1/);
    await expect(side.locator('[data-desk-chat-of="old"]')).not.toHaveClass(/cold/);
    // Folds shut again.
    await cold.click();
    await expect(cold).toHaveAttribute("aria-expanded", "false");
    await expect(big).toHaveCount(0);
  });
}

test("in a laptop's narrow column the COLD heading shows its arrow and word, still folding (#1604)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 900, height: 600 });
  await cue.open("desk");
  await openDesk(page);
  await five(page, cue);
  const head = page.locator('.dkn-side [data-desk-older="cold:cue"]');
  await head.scrollIntoViewIfNeeded();
  await expect(head).toBeVisible();
  await expect(head.locator("b")).toBeVisible();
  await expect(head.locator(".dkn-fa")).toBeVisible();
  await head.click();
  await expect(head).toHaveAttribute("aria-expanded", "true");
  await expect(page.locator('.dkn-side [data-desk-chat-of="old"]')).toHaveCount(1);
});

test("the first time, the column asks at its top before Cue closes cold sessions: how many, Close N twice or Keep them open (#1604)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1600, height: 1000 });
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => { st.close_due = 312; });
  const ask = page.locator(".dkn-side .close-ask");
  await expect(ask).toContainText("312 cold sessions nobody needs");
  // At the top of the list, before every group, so no heading moves onto it as the column fills.
  expect(await page.locator(".dkn-list > *").first().getAttribute("class")).toBe("close-ask");
  // One click only arms it: a click that lands on it unseen closes nothing.
  await ask.getByRole("button", { name: "Close 312" }).click();
  expect(await cue.calls("set_setting")).toEqual([]);
  await ask.getByRole("button", { name: "Yes, close 312" }).click();
  expect(await cue.calls("set_setting")).toMatchObject([{ args: { key: "hosted.close_cold", value: true } }]);
  await cue.change((st) => { st.settings.hosted = { ...st.settings.hosted, close_cold: true }; });
  await expect(ask).toHaveCount(0);
});

test("an armed Close goes back to Close N after 4 seconds, having closed nothing (#1604)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => { st.close_due = 5; });
  const ask = page.locator(".dkn-side .close-ask");
  await ask.getByRole("button", { name: "Close 5" }).click();
  await expect(ask.getByRole("button", { name: "Yes, close 5" })).toBeVisible();
  await page.clock.runFor(4500);
  await expect(ask.getByRole("button", { name: "Close 5" })).toBeVisible();
  expect(await cue.calls("set_setting")).toEqual([]);
});

test("CLOSED counts every closed session of the Desk, though it lists only the newest (#1604)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1600, height: 1000 });
  await cue.open("desk");
  await openDesk(page);
  await five(page, cue);
  // 400 more closed over the month, beyond the newest the list carries.
  await cue.change((st) => {
    st.closed_ids = [["ended", "cue"], ...Array.from({ length: 400 }, (_, n) => [`old-${n}`, "cue"])];
    st.desk.projects.find((x) => x.project === "cue").members.push(...Array.from({ length: 400 }, (_, n) => `old-${n}`));
  });
  await page.evaluate(() => { closedList = null; renderMain(); });
  const closed = page.locator('.dkn-side [data-desk-older="closed:cue"]');
  await expect(closed).toHaveText(/CLOSED\s*· 401/);
  await closed.click({ position: { x: 150, y: 10 } });
  await expect(page.locator(".dkn-side [data-session]")).toHaveCount(1);
});
