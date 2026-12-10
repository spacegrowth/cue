// Fewer sessions on show (#363, #485, #1604): the Desk's session list folds cold idle sessions holding no item under Cold,
// shut by default, that opens in place; Give to… lists the sessions with work (the hub's `with_work`), the rest on one
// "N older" line.
import { test, expect, openDesk } from "./cue.mjs";
import { openSessions } from "./desk.mjs";


/** Two idle sessions on the Desk, "busy" with work (an item) and "spare" with none. */
const twoIdle = async (cue) => {
  await cue.change((st) => {
    const site = st.sessions.find((x) => x.session_id === "site");
    for (const sid of ["busy", "spare"]) st.sessions.push({ ...site, session_id: sid, project: "cue", name: sid, state: "idle", thread: [] });
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.members.push("busy", "spare");
    d.with_work = [d.lead.sid, "host", "busy"];
  });
};

/** Idle sessions on the Desk (#485): "warm" (its cache alive), "cold" (cache gone, no item), "held" (cache gone, but
 *  it holds an open item), "stale" (cold and idle for over a day). */
const fourIdle = async (page, cue) => {
  await cue.change((st) => {
    const site = st.sessions.find((x) => x.session_id === "site"), t = Date.now();
    for (const [sid, h] of [["warm", 1], ["cold", 3], ["held", 4], ["stale", 30]]) st.sessions.push({ ...site, session_id: sid, project: "cue", name: sid, state: "idle", since_ms: t - h * 3600000, thread: [] });
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.members.push("warm", "cold", "held", "stale");
    d.items.push({ id: "d485", project: "cue", kind: "bug", title: "Held by held", state: "queued", holder: { kind: "session", sid: "held", name: "held" }, updated: Math.floor(t / 1000) });
  });
  await page.evaluate(() => {
    const t = now();
    insCache.set("warm", { tokens: 90000, until_ms: t + 20 * 60000, last_ms: t - 3600000, said: "Warm reply." });
    for (const sid of ["cold", "held", "stale"]) insCache.set(sid, { tokens: 50000, until_ms: t - 60000, last_ms: t - 3 * 3600000, said: `${sid} reply.` });
    renderMain();
  });
};
/** The session list top to bottom: "# <header>" (its button in [ ]) or a row's session id. */
const order = (side) => side.locator(".dk-scroll > *").evaluateAll((els) => els.map((el) => {
  if (!el.matches(".dk-gh")) return el.dataset.deskChatOf || el.dataset.deskCrew;
  const btn = el.querySelector("button"), own = [...el.childNodes].filter((n) => n !== btn).map((n) => n.textContent).join("");
  return `# ${own.trim().replace(/\s+/g, " ")}${btn ? ` [${btn.textContent}]` : ""}`;
}));

test("cold idle sessions holding no item fold under Cold, shut till you open it; warm ones and ones holding an item stay in Idle (#485)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await openSessions(page);  // the sessions open on the right, from All N sessions (#666)
  await fourIdle(page, cue);
  const side = page.locator(".dk-sessions"), olderH = side.locator('[data-desk-older="side:cue"]');
  await expect(olderH).toHaveAttribute("aria-expanded", "false");
  await expect.poll(() => order(side)).toEqual(["# Working 1", "host", "# Idle 2", "warm", "held", "# Cold 2 [Close 1 idle over a day]"]);
  // The strip still counts every session on the Desk.
  await expect(side.locator(".dk-strip .dk-sub")).toHaveText(/^5 sessions/);
  await expect(side.locator(".dk-scroll [title]")).toHaveCount(0);
  // A click on its name opens it in place (its Close button is beside it); the keyboard does too.
  await olderH.click({ position: { x: 24, y: 6 } });
  await expect(olderH).toHaveAttribute("aria-expanded", "true");
  await expect.poll(() => order(side)).toEqual(["# Working 1", "host", "# Idle 2", "warm", "held", "# Cold 2 [Close 1 idle over a day]", "cold", "stale"]);
  await olderH.focus();
  await page.keyboard.press("Enter");
  await expect(olderH).toHaveAttribute("aria-expanded", "false");
  await expect(side.locator('[data-desk-chat-of="cold"]')).toHaveCount(0);
  if (process.env.SHOT_DIR) {
    await olderH.click({ position: { x: 24, y: 6 } });
    for (const theme of ["light", "dark"]) {
      await page.evaluate((t) => { document.documentElement.dataset.theme = t; }, theme);
      await page.screenshot({ path: `${process.env.SHOT_DIR}/desk-older-${theme}.png`, clip: await side.boundingBox() });
    }
  }
});

test("an item given to a session in Cold brings it back to Idle; with the item gone and its cache cold it folds again (#485)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await openSessions(page);  // the sessions open on the right, from All N sessions (#666)
  await fourIdle(page, cue);
  const side = page.locator(".dk-sessions");
  await expect(side.locator('[data-desk-chat-of="cold"]')).toHaveCount(0);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.items.push({ id: "d486", project: "cue", kind: "task", title: "For cold", state: "queued", holder: { kind: "session", sid: "cold", name: "cold" }, updated: Math.floor(Date.now() / 1000) });
  });
  await expect.poll(() => order(side)).toEqual(["# Working 1", "host", "# Idle 3", "warm", "cold", "held", "# Cold 1 [Close 1 idle over a day]"]);
  await expect(side.locator('[data-desk-chat-of="cold"] .dk-s2')).toContainText("For cold");
  await cue.change((st) => { const d = st.desk.projects.find((x) => x.project === "cue"); d.items = d.items.filter((i) => i.id !== "d486"); });
  await expect.poll(() => order(side)).toEqual(["# Working 1", "host", "# Idle 2", "warm", "held", "# Cold 2 [Close 1 idle over a day]"]);
});

test("a session in Cold for over a day: Close closes it, its chat kept; none offered before a day (#485)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await openSessions(page);  // the sessions open on the right, from All N sessions (#666)
  await fourIdle(page, cue);
  const close = page.locator(".dk-sessions [data-desk-close-idle]");
  await expect(close).toHaveText("Close 1 idle over a day");
  await expect(close).toHaveAttribute("data-desk-close-idle", "stale");
  await close.click();
  expect(await cue.calls("close_session")).toMatchObject([{ args: { sessionId: "stale" } }]);
  expect(await cue.calls("delete_session")).toEqual([]);
  await expect(page.locator(".toast").last()).toContainText("Closed 1 session · their chats are kept");
  await expect(page.locator('.dk-sessions [data-desk-chat-of="stale"]')).toHaveCount(0);
  await expect(close).toHaveCount(0);
  await expect(page.locator('.dk-sessions [data-desk-older="side:cue"] .n')).toHaveText("1");
});

test("a session row keeps its shape and place whether or not its size and cache are known (#485)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await openSessions(page);  // the sessions open on the right, from All N sessions (#666)
  await cue.change((st) => {
    st.sessions.push({ ...st.sessions.find((x) => x.session_id === "site"), session_id: "spare", project: "cue", name: "spare", state: "idle", since_ms: Date.now() - 600000, thread: [] });
    st.desk.projects.find((x) => x.project === "cue").members.push("spare");
  });
  const side = page.locator(".dk-sessions"), row = side.locator('[data-desk-chat-of="spare"]');
  const shape = () => row.evaluate((el) => ({ h: el.getBoundingClientRect().height, lines: [...el.children].map((c) => c.className) }));
  // Its log read and nothing in it: said in words, never a blank line (#592).
  await expect(row.locator(".dk-size")).toHaveText("no reply yet · no cache");
  const before = await shape(), at = await order(side);
  expect(before.lines).toEqual(["dk-s1", "dk-s2", "dk-s3 dk-size"]);
  // The numbers come in: the same lines, the same height, the same place.
  await page.evaluate(() => { insCache.set("spare", { tokens: 51000, until_ms: now() + 30 * 60000, last_ms: now() - 600000, said: "Spare's reply." }); renderMain(); });
  await expect(row.locator(".dk-size")).toContainText("51k");
  expect(await shape()).toEqual(before);
  expect(await order(side)).toEqual(at);
  // And gone again (a card that brought them closed): still the same.
  await page.evaluate(() => { insCache.delete("spare"); renderMain(); });
  await expect(row.locator(".dk-size")).toHaveText("no reply yet · no cache");
  expect(await shape()).toEqual(before);
});

test("Give to… lists the sessions with work, the rest under one older line", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await twoIdle(cue);
  // B2 (#666): no Give to… on the row; it's on the item's page.
  await expect(page.locator('.dk-items [data-desk-item="d6"] [data-desk-give]')).toHaveCount(0);
  await page.locator('.dk-items [data-desk-item="d6"]').click();
  await page.locator('[data-desk-give="d6"]').click();
  const menu = page.locator(".dk-givemenu");
  await expect(menu.locator('[data-desk-give-to="busy"]')).toHaveCount(1);
  await expect(menu.locator('[data-desk-give-to="spare"]')).toHaveCount(0);
  const older = menu.locator('[data-desk-older="give:d6"]');
  await expect(older).toHaveText(/older · show/);
  await older.click();
  await expect(menu.locator('[data-desk-give-to="spare"]')).toHaveCount(1);
});

test("a rested session (no process, still open) stays in the list; only sessions that really ended fold under Closed, opening their chat (#1604)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await openSessions(page);
  await cue.change((st) => {
    const site = st.sessions.find((x) => x.session_id === "site"), t = Date.now();
    // "rested": its memory freed minutes ago (no process), still open and the Desk's to wake. "ended": really closed.
    st.sessions.push({ ...site, session_id: "rested", project: "cue", name: "rested", state: "idle", agent_pid: null, since_ms: t - 5 * 60000, thread: [] });
    st.ended = [...(st.ended || []), { session_id: "ended", name: "ended", project: "cue", cwd: site.cwd, harness: "claude", machine: "", ended_ms: t - 2 * 3600000 }];
    st.desk.projects.find((x) => x.project === "cue").members.push("rested", "ended");
  });
  const side = page.locator(".dk-sessions"), closedH = side.locator('[data-desk-older="closed:cue"]');
  await expect(closedH).toHaveAttribute("aria-expanded", "false");
  await expect.poll(async () => (await order(side)).slice(-1)).toEqual(["# Closed 1"]);
  expect(await order(side)).toContain("rested");
  await expect(side.locator('[data-desk-chat-of="rested"] .dk-st')).toHaveText("idle");
  await closedH.click();
  await expect(closedH).toHaveAttribute("aria-expanded", "true");
  const ended = side.locator('[data-session="ended"]');
  await expect(ended).toHaveClass(/past/);
  await expect(ended.locator(".dk-st")).toHaveText("closed");
  await expect(ended.locator(".dk-s2")).toContainText("closed 2h ago");
  await expect(side.locator(".dk-scroll [title]")).toHaveCount(0);
  if (process.env.SHOT_DIR) {
    for (const theme of ["light", "dark"]) {
      await page.evaluate((th) => { document.documentElement.dataset.theme = th; }, theme);
      await page.screenshot({ path: `${process.env.SHOT_DIR}/desk-closed-${theme}.png`, clip: await side.boundingBox() });
    }
  }
  // Anywhere on the heading folds it shut again.
  await closedH.click({ position: { x: 200, y: 6 } });
  await expect(closedH).toHaveAttribute("aria-expanded", "false");
  await expect(ended).toHaveCount(0);
});
