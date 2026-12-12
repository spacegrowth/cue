// Items' groups say what each item is doing (#1444, #1586, ui/desk/c.js deskCSorted, ui/desk/list.js deskAtWork): five
// in the card, Asking you, Working, Landing, Paused, Ready to check. Working counts only what a session is at right now,
// from the same list the "N working" over the sessions and in the Dispatcher's header use; an item its session has
// while that session is quiet stays in Working, last and in amber, uncounted. Landing is what finished and waits its
// turn or lands, then what's on main waiting for the install. Stopped items to resume are Paused.
import { test, expect, openDesk } from "./cue.mjs";
import { listOrder } from "./desk.mjs";

const count = (page, key) => page.locator(`.dkn-items .dkn-gh[data-desk2b-group="${key}"] > span`).first();
const heads = async (page) => (await listOrder(page)).filter((x) => x.startsWith("# "));

test("one at work, four landing, one asking you: 1 working at the top, and the groups say 1, 4 and 1", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  // #d5's session is at work on it; #d2, #d3, #d4 and #d6 are finished and in the landing line; #d1 asks you.
  await cue.change((st, t) => {
    const its = st.desk.projects.find((x) => x.project === "cue").items;
    for (const id of ["d2", "d3", "d4", "d6"]) Object.assign(its.find((i) => i.id === id), { state: "finishing", finish: { step: "line", at: t } });
  }, await page.evaluate(() => now()));
  await expect(count(page, "working")).toHaveText("1");
  await expect(count(page, "landing")).toHaveText("4");
  await expect(count(page, "blocked")).toHaveText("1");
  const o = await listOrder(page), at = (h) => o.indexOf(`# ${h}`);
  expect(o.slice(at("ASKING YOU"), at("ASKING YOU") + 2)).toEqual(["# ASKING YOU", "d1"]);
  expect(o.slice(at("WORKING"), at("WORKING") + 2)).toEqual(["# WORKING", "d5"]);
  expect(o.slice(at("LANDING") + 1, at("LANDING") + 5).sort()).toEqual(["d2", "d3", "d4", "d6"]);
  expect(at("READY TO CHECK")).toBe(-1);
  // The "1 working" over the sessions, and the Dispatcher's header, from the same list.
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("1 working");
  await expect(page.locator('.dk-pg[data-desk-page="dispatcher"]')).toContainText("6 items · 1 working");
  // Plain headings, no hover text.
  await expect(page.locator(".dkn-items .dkn-gh[title], .dkn-items .dkn-gh [title]")).toHaveCount(0);
});

test("an item whose session isn't at it now stays in Working, last and in amber, and Working's count follows the sessions", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  await expect(count(page, "working")).toHaveText("2");
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("2 working");
  // host-lead's turn ends: #d5 is still open, nobody at it.
  await cue.change((st) => { Object.assign(st.sessions.find((s) => s.session_id === "host"), { state: "idle", running: "" }); });
  await expect(count(page, "working")).toHaveText("1 · 1 quiet");
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("1 working");
  const o = await listOrder(page);
  expect(o.slice(o.indexOf("# WORKING"), o.indexOf("# WORKING") + 3)).toEqual(["# WORKING", "d3", "d5"]);
  // No group of its own for it, and its line in the amber a stuck item's has; the one at work keeps its colour.
  expect(await heads(page)).not.toContain("# NOT AT WORK");
  const colour = (id) => page.locator(`.dkn-items [data-desk-item="${id}"] .dkn-full`).evaluate((el) => getComputedStyle(el).color);
  await expect(page.locator('.dkn-items .dkn-row.quiet[data-desk-item="d5"]')).toHaveCount(1);
  await expect(page.locator('.dkn-items .dkn-row.quiet[data-desk-item="d3"]')).toHaveCount(0);
  expect(await colour("d5")).not.toBe(await colour("d3"));
  // Its session back at work: it moves up among the counted ones, out of amber.
  await cue.change((st) => { Object.assign(st.sessions.find((s) => s.session_id === "host"), { state: "working" }); });
  await expect(count(page, "working")).toHaveText("2");
  await expect(page.locator(".dkn-items .dkn-row.quiet")).toHaveCount(0);
});

// #1638: a holder whose turn ended while its tests run on in the background (a long test run Claude Code moved there
// after 10 minutes) is still at work on its item: counted in Working, not quiet. Once nothing of its own runs, it's quiet.
test("a session whose turn is over while its tests run on keeps its item Working; truly silent, it turns quiet", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  await expect(count(page, "working")).toHaveText("2");
  const t = await page.evaluate(() => now());
  await cue.change((st, t) => { Object.assign(st.sessions.find((s) => s.session_id === "host"), { state: "waiting", since_ms: t - 10 * 60000, running: "Running tests…", scripts: 1, background: 1 }); }, t);
  await expect(count(page, "working")).toHaveText("2");
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("2 working");
  await expect(page.locator(".dkn-items .dkn-row.quiet")).toHaveCount(0);
  await expect(page.locator('.dkn-items [data-desk-item="d5"]')).not.toContainText("Quiet");
  // In the sessions column it's busy too: a working dot, and counted in its machine's "N of M busy".
  const busyN = () => page.locator(".dkn-side .dkn-msub span").allTextContents().then((l) => l.reduce((n, x) => n + (+(/(\d+)( of \d+)? busy/.exec(x)?.[1]) || 0), 0));
  const hostDot = page.locator('.dkn-side [data-desk-chat-of="host"] .dkn-d');
  await expect(hostDot).toHaveClass(/\bwork\b/);
  const busyRunning = await busyN();
  // A session holding nothing, its scripts running on after its turn (the owner's report: "2 scripts running" under "0 of 5 busy").
  await cue.change((st, t) => {
    const host = st.sessions.find((s) => s.session_id === "host");
    st.sessions.push({ ...host, session_id: "s-scripts", name: "desk-scripts", state: "waiting", since_ms: t - 60000, running: "", scripts: 2, background: 2, thread: [] });
    st.desk.projects.find((x) => x.project === "cue").members.push("s-scripts");
  }, t);
  await expect(page.locator('.dkn-side [data-desk-chat-of="s-scripts"] .dkn-d')).toHaveClass(/\bwork\b/);
  await expect(page.locator('.dkn-side [data-desk-chat-of="s-scripts"]')).toContainText("2 scripts running");
  await expect.poll(busyN).toBe(busyRunning + 1);
  // Its tests end and it says nothing more: back at its prompt with nothing running, it's quiet.
  await cue.change((st) => { Object.assign(st.sessions.find((s) => s.session_id === "host"), { running: "", scripts: 0, background: 0 }); });
  await expect(count(page, "working")).toHaveText("1 · 1 quiet");
  await expect(page.locator('.dkn-items .dkn-row.quiet[data-desk-item="d5"]')).toHaveCount(1);
});

// #1638: a session whose turn is over while a crew member of its own (a teammate) is still at work, or under review,
// is busy: in the sessions column's Working group, counted in its machine's "N of M busy" and in "N working" with its
// item. Its crew done, it's idle again and its item quiet.
test("a session whose crew member is still at work is in Working and counted busy, with its item; crew done, it's idle", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  const busyN = () => page.locator(".dkn-side .dkn-msub span").allTextContents().then((l) => l.reduce((n, x) => n + (+(/(\d+)( of \d+)? busy/.exec(x)?.[1]) || 0), 0));
  const inWorking = (sid) => page.locator(".dkn-side").evaluate((el, sid) => {
    // The rows between the WORKING heading and the IDLE one.
    let on = false, out = false;
    for (const n of el.querySelectorAll(".dkn-sg, .dkn-ss")) {
      if (n.classList.contains("dkn-sg")) on = /^WORKING/.test(n.textContent);
      else if (on && n.dataset.deskChatOf === sid) out = true;
    }
    return out;
  }, sid);
  const t = await page.evaluate(() => now());
  // host's turn ends with nothing of its own running: quiet, not in Working.
  await cue.change((st, t) => { Object.assign(st.sessions.find((s) => s.session_id === "host"), { state: "waiting", since_ms: t - 60000, running: "", scripts: 0, background: 0, team: [] }); }, t);
  await expect(count(page, "working")).toHaveText("1 · 1 quiet");
  expect(await inWorking("host")).toBe(false);
  const idleBusy = await busyN();
  for (const mate of ["working", "reviewing"]) {
    await cue.change((st, mate) => {
      st.sessions.find((s) => s.session_id === "host").team = [{ agent_id: "a1", call: "call-a1", name: "tests", state: mate, what: "Run the specs", step: "", summary: "", files: [], also: [], ended_ms: 0 }];
    }, mate);
    await expect.poll(() => inWorking("host")).toBe(true);
    await expect(page.locator('.dkn-side [data-desk-chat-of="host"] .dkn-d').first()).toHaveClass(/\bwork\b/);
    await expect.poll(busyN).toBe(idleBusy + 1);
    await expect(count(page, "working")).toHaveText("2");
    await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("2 working");
  }
  // Its crew member done: idle again, its item quiet.
  await cue.change((st) => { st.sessions.find((s) => s.session_id === "host").team[0].state = "done"; });
  await expect.poll(() => inWorking("host")).toBe(false);
  await expect(count(page, "working")).toHaveText("1 · 1 quiet");
});

// The Cue Desk as it stood on 9 Dec in the evening (work/desk-list-groups.md, "Today's Desk, old way and new way"):
// three items at work, one quiet, one landing and one on main waiting for the install, one stopped on a machine that
// doesn't answer, nine to check. Its new way: five groups, nothing hidden, the top left counting Working's three.
test("today's Desk in the five groups: Working 3 · 1 quiet, Landing then the install, Paused, nine to check; light and dark", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1400 });
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, t) => {
    const d = st.desk.projects.find((x) => x.project === "cue"), host = st.sessions.find((s) => s.session_id === "host");
    const base = d.items.find((i) => i.id === "d5");
    const item = (id, title, more) => ({ ...base, id, title, act: null, ask: null, finish: null, stopped: false, ...more });
    const busy = ["1576", "1578", "1579"], quiet = "1544";
    for (const id of [...busy, quiet]) st.sessions.push({ ...host, session_id: `s${id}`, name: `desk-${id}`, state: id === quiet ? "idle" : "working", since_ms: t - 12 * 60000, thread: [] });
    d.members = ["lead", ...busy.map((id) => `s${id}`), `s${quiet}`];
    const own = (id) => ({ kind: "session", sid: `s${id}`, name: `desk-${id}` });
    d.items = [
      ...busy.map((id) => item(id, `Item ${id}`, { state: "working", holder: own(id) })),
      item(quiet, "Item 1544", { state: "working", holder: own(quiet) }),
      item("1577", "Item 1577", { state: "finishing", holder: null, finish: { step: "line", at: t } }),
      item("1567", "Item 1567", { state: "finishing", holder: null, finish: { step: "queued", commit: "c71e0b4feed", at: t } }),
      item("1423", "Item 1423", { state: "needs_resume", holder: null }),
      ...["1565", "1568", "1569", "1570", "1571", "1572", "1573", "1574", "1575"].map((id, n) => item(id, `Item ${id}`, { state: "to_check", holder: null, updated: 1793984000 + n })),
    ];
    st.items = [];
  }, await page.evaluate(() => now()));
  // Nothing waits to start and nothing asks: no Asking you, and Up next and Done today empty under the card.
  await expect.poll(() => heads(page)).toEqual(["# WORKING", "# LANDING", "# PAUSED", "# READY TO CHECK", "# UP NEXT", "# DONE TODAY"]);
  const o = await listOrder(page), at = (h) => o.indexOf(`# ${h}`);
  expect(o.slice(at("WORKING") + 1, at("LANDING"))).toEqual(["1576", "1578", "1579", "1544"]);
  expect(o.slice(at("LANDING") + 1, at("PAUSED"))).toEqual(["1577", "1567"]);
  expect(o.slice(at("PAUSED") + 1, at("READY TO CHECK"))).toEqual(["1423"]);
  expect(o.slice(at("READY TO CHECK") + 1, at("READY TO CHECK") + 10).sort()).toEqual(["1565", "1568", "1569", "1570", "1571", "1572", "1573", "1574", "1575"]);
  await expect(count(page, "working")).toHaveText("3 · 1 quiet");
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("3 working");
  await expect(page.locator('.dkn-items .dkn-row.quiet[data-desk-item="1544"]')).toHaveCount(1);
  // Install now at Landing's head, while #1567 waits for it at its end.
  await expect(page.locator(".dkn-b-landing .dkn-gbar [data-desk-install-now]")).toHaveCount(1);
  // No hover text, no left stripes on the rows.
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
  expect(await page.locator(".dkn-items .dkn-row").evaluateAll((els) => els.filter((el) => parseFloat(getComputedStyle(el).borderLeftWidth) > 0).length)).toBe(0);
  for (const theme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme: theme });
    if (process.env.SHOT_DIR) await page.locator(".dkn-items").screenshot({ path: `${process.env.SHOT_DIR}/cue-desk-1586-${theme}.png` });
  }
});
