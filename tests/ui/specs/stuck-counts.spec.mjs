// A stuck session isn't counted as working anywhere (#2051): quiet too long (stuck_ms) or Claude retrying a request
// that doesn't get through (retry). The Machines window, the mini window, the Desk and the Board each leave it out of
// their "working" count and say it apart; the Board says retrying. No hover text.
import { test, expect, openDesk } from "./cue.mjs";

// Passed into the page (cue.change runs its function there, without this file's names).
const RETRY = { label: "No connection", attempt: 4, max: 10, network: true, status: 0, error: "unknown", next_ms: 0, since_ms: 0 };

test("Machines: a stuck session is said apart, not counted or listed as working", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await cue.change((st, retry) => {
    const base = st.sessions[0], at = st.now_ms || Date.now();
    st.sessions.length = 0;
    st.sessions.push({ ...base, session_id: "busy", name: "busy-session", machine: "", state: "working", stuck_ms: 0, retry: null });
    st.sessions.push({ ...base, session_id: "quiet", name: "quiet-session", machine: "", state: "working", stuck_ms: at - 660000, retry: null });
    st.sessions.push({ ...base, session_id: "retrying", name: "retrying-session", machine: "", state: "working", stuck_ms: 0, retry });
  }, RETRY);
  await page.locator("[data-new-menu]").click();
  await page.locator("[data-mw-open]").click();
  const win = page.locator(".mw-d");
  await win.locator('[data-mw-pick=""]').click();
  const using = win.locator(".mw-using");
  await expect(using).toContainText("1 working · 2 stuck · 3 in all");
  await expect(using.locator(".mw-run-now")).toContainText("busy-session");
  await expect(using.locator(".mw-run-now")).not.toContainText("quiet-session");
  await expect(using.locator(".mw-run-now")).not.toContainText("retrying-session");
  expect(await page.evaluate(() => machineStateOf("").running)).toBe(1);
  await expect(win.locator("[title]")).toHaveCount(0);
});

test("Desk: an item whose session is stuck is quiet and uncounted, and its row says no new output", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  const working = page.locator('.dkn-items .dkn-gh[data-desk2b-group="working"] > span').first();
  await expect(working).toHaveText("2");
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("2 working");
  // host-lead, at work on #d5, goes quiet for 11 minutes.
  await cue.change((st) => { Object.assign(st.sessions.find((s) => s.session_id === "host"), { state: "working", stuck_ms: Date.now() - 660000 }); });
  await expect(working).toHaveText("1 · 1 quiet");
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("1 working");
  await expect(page.locator('.dk-pg[data-desk-page="dispatcher"]')).toContainText("1 working");
  await expect(page.locator('.dkn-items [data-desk-item="d5"]').first()).toContainText("No new output");
  expect(await page.evaluate(() => hvDeskGoing(deskOf("cue")).working)).toBe(1);
  // Retrying is stuck too: its row says the try.
  await cue.change((st, retry) => { Object.assign(st.sessions.find((s) => s.session_id === "host"), { stuck_ms: 0, doing: "No connection · try 4 of 10", retry }); }, RETRY);
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("1 working");
  await expect(page.locator('.dkn-items [data-desk-item="d5"]').first()).toContainText("No connection · try 4 of 10");
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
});

test("Board: Working's count leaves a stuck session out, and a starred one retrying says retrying", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st, retry) => {
    const site = st.sessions.find((x) => x.session_id === "site"), at = Date.now();
    const free = { ...site, project: "notes", thread: [], starred_ms: 0, stuck_ms: 0, retry: null, compacting_ms: 0, running: "" };
    st.sessions.push({ ...free, session_id: "notes", name: "release-notes", state: "working", since_ms: at - 240000, doing: "Thinking…" });
    st.sessions.push({ ...free, session_id: "notes2", name: "notes-retry", state: "working", since_ms: at - 240000, doing: "No connection · try 4 of 10", retry, starred_ms: at });
  }, RETRY);
  await page.evaluate(() => { try { localStorage.setItem("cue.drawer", "starred"); } catch {} });
  await page.locator('.switch-view [data-view="board"]').click();
  await expect(page.locator(".sec-sessions .sec-body")).toContainText("WORKING · 1 · 1 stuck");
  const star = page.locator('.sec-starred [data-session="notes2"]');
  await expect(star).toHaveClass(/\bstuck\b/);
  await expect(star.locator(".tl-title")).toHaveText("No connection · try 4 of 10");
  await expect(star.locator(".tl-out")).toHaveText("retrying");
  await expect(star.locator("[title]")).toHaveCount(0);
});

test("mini: the island's working count leaves a stuck session out; its tab's dot is still, not blinking", async ({ cue, page }) => {
  await page.setViewportSize({ width: 588, height: 491 });
  await cue.openMini("desk", "notch");
  const n = page.locator(".m-island .m-quiet");
  await cue.change((st) => {
    const site = st.sessions.find((x) => x.session_id === "site"), at = Date.now();
    const free = { ...site, project: "notes", thread: [], stuck_ms: 0, retry: null, compacting_ms: 0, later_ms: 0 };
    st.sessions.push({ ...free, session_id: "notes", name: "release-notes", state: "working", since_ms: at - 240000 });
    st.sessions.push({ ...free, session_id: "notes2", name: "notes-stuck", state: "working", since_ms: at - 1200000, stuck_ms: at - 660000 });
  });
  const before = Number(await n.innerText());
  expect(await page.evaluate(() => sessStuck(sessionOf("notes2")))).toBe(true);
  await cue.change((st) => { Object.assign(st.sessions.find((s) => s.session_id === "notes2"), { stuck_ms: 0 }); });
  await expect(n).toHaveText(String(before + 1));
  await cue.change((st) => { Object.assign(st.sessions.find((s) => s.session_id === "notes2"), { stuck_ms: Date.now() - 660000 }); });
  await expect(n).toHaveText(String(before));
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseenter")));
  await expect(page.locator('.m-tab[data-mopen="notes2"] .m-dot')).toHaveClass(/\bstuck\b/);
  await expect(page.locator('.m-tab[data-mopen="notes"] .m-dot')).toHaveClass(/\bwork\b/);
});

test("a stuck session whose log was never written says so under its chat", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, said: [] });
    Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", since_ms: Date.now() - 900000, doing: "Thinking…", stuck_ms: Date.now() - 660000, stuck_no_log: true, retry: null });
  });
  await openDesk(page);
  await page.locator('[data-desk-item="d5"]').first().click();
  const line = page.locator(".dk-right .dkn-sp[data-desk-page='session'] .cv-status.stuck");
  await expect(line).toContainText(/No new output for 11m\.\s*No log written\./);
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").stuck_no_log = false; });
  await expect(line).not.toContainText("No log written");
  await expect(line.locator("[title]")).toHaveCount(0);
});
