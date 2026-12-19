// The Desk's layout (#738, desk/c.js; the only one since #748): the Desk's sessions at the left on the green (the lead
// on top, a heading per machine), the lead's chat with a panel of only Now and Activity, Items as one card (Waiting on
// you and Working, six steps a row) with Up next and Done today side by side under it, each folding to its heading; no
// count of its own in the header. An item opens its session's chat with its bar of steps, or (no session yet) its bar
// over what it was added with: there's no other item page.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";
import { stampSteps } from "./desk-steps.mjs";
import { NARROWEST } from "./layout.mjs";
import { backToLead, upHeadOf } from "./desk.mjs";

const open = async (page, cue, size = { width: 1800, height: 1095 }) => {
  await page.setViewportSize(size);
  await cue.open("desk");
  await openDesk(page);
  await expect(page.locator(".dk-board.dk-c")).toHaveCount(1);
};

test("the three columns, always: no switch in Desk settings, no tabs, no List | Cards", async ({ page, cue }) => {
  await open(page, cue);
  const [s, c, i] = await Promise.all([".dk-c > .dkn-side", ".dk-c > .dk-right", ".dk-c > .dkn-items"].map((q) => page.locator(q).boundingBox()));
  expect(s.x + s.width).toBeLessThan(c.x);
  expect(c.x + c.width).toBeLessThan(i.x);
  await expect(page.locator(".dk-c .dk2b-tabs, .dk-c .dkc-sw")).toHaveCount(0);
  // Desk settings has no switch of layouts.
  await page.locator('.top [data-hv-menu="desks"]').click();
  await page.locator(".top .hv-menu [data-hv-desk-set]").click();
  await page.locator(".ld-dialog").waitFor();
  await expect(page.locator(".ld-dialog .dk2-sw, .ld-dialog [data-desk-c-try], .ld-dialog [data-desk2-try]")).toHaveCount(0);
  await page.keyboard.press("Escape");
  // Turned on before, the old switches' keys change nothing.
  await page.evaluate(() => { localStorage.setItem("cue.deskC", "0"); localStorage.setItem("cue.deskV2", "1"); });
  await page.reload();
  await page.locator('#app [data-view="board"]').waitFor();
  await openDesk(page);
  await expect(page.locator(".dk-board.dk-c")).toHaveCount(1);
  await expect(page.locator(".dk-board.dk-v2")).toHaveCount(0);
});

test("the sessions column: the lead on top under a line, Working then Idle by machine, a click opens a chat", async ({ page, cue }) => {
  await open(page, cue);
  const side = page.locator(".dkn-side");
  await expect(side.locator(".dkn-lead")).toContainText("web-lead");
  await expect(side.locator(".dkn-lead")).toHaveClass(/\bon\b/);
  await expect(side.locator(".dkn-rule")).toHaveCount(1);
  // Working on top when any session works, then Idle; on one machine (#1724) no machine lines, Idle's heading carrying
  // the busy count.
  await expect(side.locator(".dkn-mg.dkn-sg").last()).toHaveText(/^▾IDLE· \d+· \d+ (of \d+ )?busy$/);
  await expect(side.locator(".dkn-ml")).toHaveCount(0);
  const host = side.locator('[data-desk-chat-of="host"]');
  await expect(host).toContainText("#d5 · Building");
  await host.click();
  await expect(host).toHaveClass(/\bon\b/);
  await expect(side.locator(".dkn-lead")).not.toHaveClass(/\bon\b/);
  // Its item is lit in the list, and its chat is in the middle, no panel (#744); since a1c241a979 (#865) under the one
  // header, the session's name in it.
  await expect(page.locator('.dkn-card .dkn-row.on[data-desk-item="d5"]')).toHaveCount(1);
  await expect(page.locator(".dk-c > .dk-right .dkn-sp .dkh-n")).toHaveText("host-lead");
  await expect(page.locator(".dk-c > .dk-right .dk-panel")).toHaveCount(0);
  // The lead's block brings its chat back.
  await side.locator(".dkn-lead").click();
  await expect(side.locator(".dkn-lead")).toHaveClass(/\bon\b/);
  await expect(page.locator(".dk-c > .dk2b-chat")).toHaveCount(1);
});

// #1025: an idle session holding no item says only how long it has sat; one holding an item leads with its number.
test("IDLE folds its sessions away on a click and shows them on the next, as COLD does, and stays as you left it (#1780)", async ({ page, cue }) => {
  await open(page, cue);
  await cue.change((st) => {
    const site = st.sessions.find((x) => x.session_id === "site");
    st.sessions.push({ ...site, session_id: "spare", project: "cue", name: "spare", state: "waiting", agent_pid: null, since_ms: Date.now() - 5 * 60000, thread: [] });
    st.desk.projects.find((d) => d.project === "cue").members.push("spare");
  });
  const side = page.locator(".dkn-side"), head = side.locator('[data-desk-older="idle:cue"]'), spare = side.locator('[data-desk-chat-of="spare"]');
  // Open to start with, its caret down, as an opened COLD's.
  await expect(head).toHaveAttribute("aria-expanded", "true");
  await expect(head.locator(".dkn-fa")).toHaveText("▾");
  await expect(spare).toHaveCount(1);
  await head.click({ position: { x: 20, y: 8 } });
  await expect(head).toHaveAttribute("aria-expanded", "false");
  await expect(head.locator(".dkn-fa")).toHaveText("▸");
  await expect(head).toContainText(/IDLE\s*· \d+/);
  await expect(spare).toHaveCount(0);
  await expect(side.locator('[data-desk-chat-of="host"]')).toHaveCount(1);   // Working stays
  // A redraw keeps it folded.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "spare").since_ms -= 1000; });
  await expect(head).toHaveAttribute("aria-expanded", "false");
  await expect(spare).toHaveCount(0);
  await head.click({ position: { x: 20, y: 8 } });
  await expect(head).toHaveAttribute("aria-expanded", "true");
  await expect(spare).toHaveCount(1);
});

test("an idle session with no item says just idle and how long; one holding an item still shows its number", async ({ page, cue }) => {
  await open(page, cue);
  await cue.change((st) => {
    const site = st.sessions.find((x) => x.session_id === "site"), t = Date.now();
    for (const sid of ["loose", "holds"]) st.sessions.push({ ...site, session_id: sid, project: "cue", name: sid, state: "waiting", agent_pid: 9000004, since_ms: t - 23 * 60000, thread: [] });
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.members.push("loose", "holds");
    d.items.push({ id: "d1025", project: "cue", kind: "task", title: "Held by holds", state: "queued", holder: { kind: "session", sid: "holds", name: "holds" }, updated: Math.floor(t / 1000) });
  });
  const side = page.locator(".dkn-side");
  await expect(side.locator('[data-desk-chat-of="loose"] .dkn-s')).toHaveText(/^idle \d+m$/);
  await expect(side.locator('[data-desk-chat-of="holds"] .dkn-s')).toHaveText(/^#d1025 · /);
  await expect(side.locator(".dkn-ss .dkn-s", { hasText: "free" })).toHaveCount(0);
});

// #1028: an idle row says only its item's number and how long it has sat, never where the item stands (on main,
// installs at…); the machine's busy count is its sessions at work, not ones holding an item that's landing.
test("idle rows say just #item · idle Nm, and the busy count counts only sessions at work", async ({ page, cue }) => {
  await open(page, cue);
  await cue.change((st) => {
    const site = st.sessions.find((x) => x.session_id === "site"), t = Date.now();
    for (const sid of ["landed", "landing"]) st.sessions.push({ ...site, session_id: sid, project: "cue", name: sid, machine: "", state: "waiting", running: null, agent_pid: 9000005, since_ms: t - 12 * 60000, thread: [] });
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.members.push("landed", "landing");
    d.items.push({ id: "d1028a", project: "cue", kind: "bug", title: "On main", state: "to_check", holder: { kind: "session", sid: "landed", name: "landed" }, finish: { step: "done", landed: "abc1234" }, updated: Math.floor(t / 1000) });
    d.items.push({ id: "d1028b", project: "cue", kind: "bug", title: "Landing", state: "working", holder: { kind: "session", sid: "landing", name: "landing" }, finish: { step: "commit" }, updated: Math.floor(t / 1000) });
  });
  const side = page.locator(".dkn-side");
  for (const [sid, id] of [["landed", "d1028a"], ["landing", "d1028b"]]) {
    const row = side.locator(`[data-desk-chat-of="${sid}"]`);
    // Two lines as a working row (#1724): the name, then the number, said once.
    await expect(row).not.toHaveClass(/\bone\b/);
    await expect(row.locator(".item-no")).toHaveCount(0);
    await expect(row.locator(".dkn-s")).toHaveText(new RegExp(`^#${id} · idle \\d+m$`));
  }
  await expect(side.locator(".dkn-ss .dkn-s", { hasText: /On main|installs|being tested/ })).toHaveCount(0);
  // The busy count (on Idle's heading, one machine) is the rows at work.
  const working = await side.locator(".dkn-ss:not(.one) > .dkn-n > .dkn-d:not(.idle)").count();
  await expect(side.locator(".dkn-sg .dkn-busy")).toHaveText(new RegExp(`^· ${working} (of \\d+ )?busy$`));
});

// #1028: a session whose turn is over while its script runs says so in plain words after its item, no pill, and the
// words fit the row whole at the usual width (the name gives way first). Since #1638 its script keeps it busy: a
// working dot, still saying what runs rather than its item's step.
test("an idle row with a script running says #item · 1 script running, no pill, nothing cut", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1600, height: 1000 });
  await open(page, cue);
  await cue.change((st) => {
    const site = st.sessions.find((x) => x.session_id === "site"), t = Date.now();
    st.sessions.push({ ...site, session_id: "cue-1015-2", project: "cue", name: "cue-1015-2", machine: "", state: "waiting", running: null, scripts: 1, background: 1, agent_pid: 9000006, since_ms: t - 3 * 60000, thread: [] });
    st.sessions.push({ ...site, session_id: "failer", project: "cue", name: "failer", machine: "", state: "waiting", running: null, scripts: 0, background: 0, task_failed_ms: t - 60000, agent_pid: 9000007, since_ms: t - 2 * 60000, thread: [] });
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.members.push("cue-1015-2", "failer");
    d.items.push({ id: "1020", project: "cue", kind: "bug", title: "Script runs on", state: "to_check", holder: { kind: "session", sid: "cue-1015-2", name: "cue-1015-2" }, updated: Math.floor(t / 1000) });
  });
  const side = page.locator(".dkn-side");
  const row = side.locator('[data-desk-chat-of="cue-1015-2"]');
  await expect(row.locator(".dkn-s")).toHaveText("#1020 · 1 script running");
  await expect(row.locator(".dkn-d")).toHaveClass(/\bwork\b/);
  await expect(side.locator('[data-desk-chat-of="failer"] .dkn-s')).toHaveText("a script failed");
  await expect(side.locator('[data-desk-chat-of="failer"] .dkn-d')).toHaveClass(/\bidle\b/);
  await expect(side.locator(".dkn-ss .bg-pill")).toHaveCount(0);
  await expect(side.locator(".dkn-ss .dkn-s", { hasText: "your turn" })).toHaveCount(0);
  const cut = await row.locator(".dkn-s").evaluate((el) => el.scrollWidth > el.clientWidth);
  expect(cut).toBe(false);
});

// 692dc421: the lead's chat has no panel (no Now in a panel, no Hide panel); the strip, always shown, carries the count.
test("one count: the lead's strip says Blocked on you and Waiting on you together, with no count in the header; the lead's chat has no panel", async ({ page, cue }) => {
  await open(page, cue);
  await expect(page.locator(".top")).not.toContainText("wait on you");
  // Blocked on you (absent while nothing is) and Waiting on you: the strip counts both.
  const counts = await page.locator('.dkn-card .dkn-gh:is([data-desk2b-group="you"], [data-desk2b-group="blocked"]) > span').allTextContents();
  expect(counts.length).toBeGreaterThan(0);
  const n = String(counts.reduce((a, c) => a + Number(c.trim()), 0));
  // The lead's aside is the strip only: no Now of its own, none of the panel's sections showing, no Hide panel.
  await expect(page.locator(".dk-c .dk2b-chat .dk-pnow")).toHaveCount(0);
  await expect(page.locator(".dk-c .dk2b-chat .dk-panel .dk-psec:visible")).toHaveCount(0);
  await expect(page.locator(".dk-c .dk2b-chat [data-desk-panel]")).toHaveCount(0);
  await expect(page.locator(".dk2b-chat .dk2b-wn")).toHaveText(`${n} wait on you`);
  // The first that waits on you, #d1, opens its session's chat (#744).
  await page.locator('.dkn-card .dkn-row[data-desk-item="d1"] .dkn-tt').click();
  await expect(page.locator('.dkn-card .dkn-row.on[data-desk-item="d1"]')).toHaveCount(1);
  await expect(page.locator('.dk-c > .dk-right .dkn-sp[data-desk-page="session"] .dkh-k')).toHaveText("Bug #d1");
  // Back to the lead's chat (an item has its back again, #813): the strip says the same number.
  await backToLead(page);
  await expect(page.locator(".dk2b-chat .dk2b-wn")).toHaveText(`${n} wait on you`);
});

test("Items: a row per item with its strip, the step it's at striped; ready to check is a ✓, asking is red words, no buttons", async ({ page, cue }) => {
  await open(page, cue);
  const card = page.locator(".dkn-card");
  const d2 = card.locator('.dkn-row[data-desk-item="d2"]');
  await expect(d2.locator(".dkn-ks .dkn-kp")).toHaveCount(6);
  await expect(d2.locator(".dkn-kp.done")).toHaveCount(5);
  await expect(d2.locator(".dkn-kp.cur")).toHaveCount(1);
  // The step it's at in the Board's waiting stripes.
  const bg = await d2.locator(".dkn-kp.cur i").evaluate((el) => getComputedStyle(el).backgroundImage);
  expect(bg).toContain("repeating-linear-gradient");
  // No number column: the title on top, the kind's icon and number at the head of the line under it (#744).
  await expect(card.locator(".dkn-th > span")).toHaveText(["Item and now", "Progress", "", ""]);
  expect(await d2.evaluate((el) => el.firstElementChild.className)).toBe("dkn-t");
  await expect(d2.locator(".dkn-tt")).toHaveText("Quick phrases at the right of Send");
  await expect(d2.locator(".dkn-sub")).toHaveText("#d2 · web-lead");
  await expect(d2.locator(".dkn-sub > .dkn-id:first-child .dkn-k")).toHaveAttribute("aria-label", "feature");
  await expect(card.locator('.dkn-row[data-desk-item="d1"] .dkn-sub .dkn-k')).toHaveAttribute("aria-label", "bug");
  await expect(card.locator(".dkn-row")).not.toContainText([/\b(Bug|Feature|Task)\b/]);
  // No Now column (#896): the sentence under the title; ready to check is its words and a round ✓; asking, red words.
  await expect(card.locator(".dkn-now")).toHaveCount(0);
  const now = d2.locator(".dkn-t > .dkn-fl");
  await expect(now.locator(".dkn-full")).toHaveText(/^Ready to check/);
  await expect(d2.locator('> .dkn-okc > .dk-ok[data-desk-act="looks_right"]')).toHaveAttribute("aria-label", "Looks right");
  const ask = card.locator('.dkn-row[data-desk-item="d1"] .dkn-full');
  await expect(ask).toHaveText(/^Asks: /);
  await expect(ask).toHaveCSS("color", await page.evaluate(() => { const p = document.createElement("i"); p.style.color = "var(--deny)"; document.body.append(p); const c = getComputedStyle(p).color; p.remove(); return c; }));
  await expect(card.locator("[data-desk-chk-item], .dkn-fl .btn")).toHaveCount(0);
  await expect(card).not.toContainText(/Choose…|\bCheck\b/);
  // The row opens it: its session's chat.
  await card.locator('.dkn-row[data-desk-item="d1"] .dkn-tt').click();
  await expect(page.locator('.dkn-card .dkn-row.on[data-desk-item="d1"]')).toHaveCount(1);
  await expect(page.locator(".dk-c > .dk-right .dkn-sp")).toHaveCount(1);
});

test("a machine pill only when it isn't This Mac, at the end of the line; Up next and Done today put the icon and number first", async ({ page, cue }) => {
  await open(page, cue);
  await cue.change((st) => {
    const its = st.desk.projects.find((d) => d.project === "cue").items;
    its.find((i) => i.id === "d2").machine = "This Mac";
    its.find((i) => i.id === "d3").machine = "studio";
    its.find((i) => i.id === "d4").machine = "studio";
  });
  const card = page.locator(".dkn-card");
  // A Working row's machine goes on a line of its own under the number line (#1639).
  await expect(card.locator('.dkn-row[data-desk-item="d3"] .dkn-sub')).toHaveText("#d3 · web-lead → search-centre");
  await expect(card.locator('.dkn-row[data-desk-item="d3"] .dkn-where')).toHaveText("studio");
  await expect(card.locator('.dkn-row[data-desk-item="d3"] .dkn-where > :last-child')).toHaveClass("mach mi-mach");
  await expect(card.locator('.dkn-row[data-desk-item="d2"] .dkn-sub .mach')).toHaveCount(0);
  await expect(card.locator('.dkn-row[data-desk-item="d2"] .dkn-sub')).not.toContainText("This Mac");
  const d4 = page.locator('[data-dkn-drawer="next"] .dkn-nx[data-desk-item="d4"]');
  await expect(d4.locator(".dkn-a1")).toHaveText("Rail dot blinks for a reply you didn't send");
  await expect(d4.locator(".dkn-a2 > :first-child")).toHaveClass("dkn-id");
  await expect(d4.locator(".dkn-a2 > .dkn-id")).toHaveText("#d4");
  await expect(d4.locator(".dkn-a2 > .dkn-id .dkn-k")).toHaveAttribute("aria-label", "bug");
  await expect(d4.locator(".dkn-a2 .mach")).toHaveText("studio");
  const d7 = page.locator('[data-dkn-drawer="done"] .dkn-nx[data-desk-item="d7"]');
  await expect(d7.locator(".dkn-a2 > :first-child .dkn-k")).toHaveAttribute("aria-label", "task");
  await expect(d7.locator(".dkn-a2 .mach")).toHaveCount(0);
});

test("the ✓: Done · Undo where it was for 1.2 s, the row otherwise as the others; then it folds shut and goes, Undo working till then (#791)", async ({ page, cue }) => {
  await open(page, cue);
  await cue.override("desk_looks_right", ({ id }) => {
    const it = CueBridge.world.state.desk.projects[0].items.find((i) => i.id === id);
    Object.assign(it, { state: "done", done_at: Math.floor(Date.now() / 1000) });
    CueBridge.emit("state", CueBridge.world.snapshot());
    return { commit: "", files: 0, waiting: [] };
  });
  // The clock stopped, so the 1.2 s run only as runFor moves them (a slow run's own seconds don't).
  await page.clock.pauseAt(await page.evaluate(() => Date.now() + 500));
  const card = page.locator(".dkn-card");
  const ids = () => card.locator(".dkn-row[data-desk-item]").evaluateAll((els) => els.map((e) => e.dataset.deskItem));
  const order = await ids();
  const d2 = card.locator('.dkn-row[data-desk-item="d2"]'), at = await d2.boundingBox();
  const look = (loc) => loc.evaluate((el) => [getComputedStyle(el).backgroundColor, getComputedStyle(el.querySelector(".dkn-t")).opacity]);
  const quiet = await look(d2);
  await d2.locator(".dk-ok").click();
  await expect(d2).toHaveClass(/\bsoon\b/);
  await expect(d2.locator(".dk-soon")).toHaveText("Done · Undo");
  // No fill, no greying: it looks as it did, its place and size the same, and the click didn't open it.
  expect(await look(d2)).toEqual(quiet);
  await expect(d2.locator(".dk-ok")).toHaveCount(0);
  expect(await ids()).toEqual(order);
  expect(await d2.boundingBox()).toEqual(at);
  await expect(d2).not.toHaveClass(/\bon\b/);
  // Undo: back to its ✓, nothing sent.
  await d2.locator('.dk-soon [data-desk-act="looks_undo"]').click();
  await expect(d2.locator(".dk-ok")).toHaveCount(1);
  await expect(d2).not.toHaveClass(/\bsoon\b/);
  await page.clock.runFor(5000);
  expect(await cue.calls("desk_looks_right")).toEqual([]);
  // Left alone: still Done · Undo just before 1.2 s; then it folds shut, and Undo while it folds still takes it back.
  await d2.locator(".dk-ok").click();
  await page.clock.runFor(1100);
  await expect(d2).not.toHaveClass(/\bdk-leave\b/);
  await page.clock.runFor(200);
  await expect(d2).toHaveClass(/\bdk-leave\b/);
  await d2.locator('.dk-soon [data-desk-act="looks_undo"]').click();
  await expect(d2).not.toHaveClass(/\b(dk-leave|soon)\b/);
  await page.clock.runFor(1000);
  expect(await cue.calls("desk_looks_right")).toEqual([]);
  // Once more, left alone: sent only once the fold has ended; then it's gone, and in Done today.
  await d2.locator(".dk-ok").click();
  await page.clock.runFor(1300);
  expect(await cue.calls("desk_looks_right")).toEqual([]);
  await page.clock.runFor(400);
  await cue.called("desk_looks_right", { id: "d2" });
  await expect(d2).toHaveCount(0);
  await expect(page.locator('[data-dkn-drawer="done"] .dkn-nx[data-desk-item="d2"]')).toHaveCount(1);
});

test("Ready to check and Working fold to their headings with a click, remembered with the drawers", async ({ page, cue }) => {
  await open(page, cue);
  const card = page.locator(".dkn-card");
  const you = card.locator('.dkn-gh[data-desk-c-fold="you"]'), work = card.locator('.dkn-gh[data-desk-c-fold="working"]');
  await expect(you).toHaveAttribute("aria-expanded", "true");
  // The heading keeps its dot, count and plain line, and no fold arrow (a click on it still folds).
  await expect(you.locator(".dkn-gdot")).toHaveCount(1);
  await expect(you.locator(".dkn-fa")).toHaveCount(0);
  await you.click();
  await expect(you).toHaveAttribute("aria-expanded", "false");
  await expect(you.locator("> span")).toHaveText("1");
  await expect(you.locator(".dkn-gsay")).toHaveText("done · yours to look at");
  await expect(card.locator('.dkn-row[data-desk-item="d2"]')).toHaveCount(0);
  await expect(card.locator('.dkn-row[data-desk-item="d3"]')).toHaveCount(1);
  expect(JSON.parse(await page.evaluate(() => localStorage.getItem("cue.deskCFolds")))).toContain("you");
  await work.click();
  // Only Asking you's row (#d1's question, #1586) is left open.
  await expect(card.locator(".dkn-row[data-desk-item]")).toHaveCount(1);
  await expect(card.locator('.dkn-b-blocked .dkn-row[data-desk-item="d1"]')).toHaveCount(1);
  await page.reload();
  await page.locator('#app [data-view="board"]').waitFor();
  await openDesk(page).catch(() => {});
  await expect(page.locator('.dkn-card .dkn-gh[data-desk-c-fold="you"]')).toHaveAttribute("aria-expanded", "false");
  await expect(page.locator('.dkn-card .dkn-gh[data-desk-c-fold="working"]')).toHaveAttribute("aria-expanded", "false");
  await expect(page.locator(".dkn-card .dkn-row[data-desk-item]")).toHaveCount(1);
  await page.locator('.dkn-card .dkn-gh[data-desk-c-fold="you"]').click();
  await expect(page.locator('.dkn-card .dkn-row[data-desk-item="d2"]')).toHaveCount(1);
  await expect(page.locator('.dkn-card .dkn-row[data-desk-item="d3"]')).toHaveCount(0);
});

test("a selected row fills the card edge to edge; the card fills its column, Up next and Done today a 35% share under it", async ({ page, cue }) => {
  await open(page, cue);
  const card = page.locator(".dkn-card");
  await card.locator('.dkn-row[data-desk-item="d3"]').click();
  const row = card.locator('.dkn-row.on[data-desk-item="d3"]');
  const [r, b] = await Promise.all([row.boundingBox(), card.locator(".dkn-body").evaluate((el) => { const x = el.getBoundingClientRect(); return { x: x.x, w: el.clientWidth }; })]);
  expect(Math.round(r.x)).toBe(Math.round(b.x));
  expect(Math.round(r.width)).toBe(Math.round(b.w));
  // Few rows: the card still reaches down to Up next and Done today, which take 35% of the column.
  const [col, c, low] = await Promise.all([".dk-c > .dkn-items", ".dkn-card", ".dkn-low"].map((q) => page.locator(q).boundingBox()));
  expect(Math.abs(low.height - col.height * 0.35)).toBeLessThan(2);
  expect(Math.abs(c.y + c.height + 18 - low.y)).toBeLessThan(2);
  // Both folded: the card takes the room.
  await page.locator('[data-dkn-drawer="next"] [data-desk-c-fold]').click();
  await page.locator('[data-dkn-drawer="done"] [data-desk-c-fold]').click();
  await expect.poll(async () => (await page.locator(".dkn-card").boundingBox()).height).toBeGreaterThan(c.height + low.height * 0.6);
});

test("\"↓ N more\" scrolls its list on even when the Desk redraws just as it starts (#749)", async ({ page, cue }) => {
  await open(page, cue, { width: 1440, height: 900 });
  await cue.change((st) => {
    const its = st.desk.projects.find((d) => d.project === "cue").items;
    const d3 = its.find((i) => i.id === "d3"), d4 = its.find((i) => i.id === "d4");
    for (let k = 0; k < 14; k++) its.push({ ...d3, id: `w${k}`, title: `Working item ${k}` });
    for (let k = 0; k < 10; k++) its.push({ ...d4, id: `q${k}`, title: `Queued item ${k}`, depends_on: [] });
  });
  for (const name of ["items", "next"]) {
    const list = page.locator(`[data-dkn-list="${name}"]`);
    await expect(list.locator("xpath=following-sibling::*[1]")).toHaveText(/^↓ \d+ more$/);
    // The click, and an update drawing the window afresh in the same moment, before the list has moved at all.
    await page.evaluate((n) => { document.querySelector(`[data-desk-c-all="${n}"]`).click(); renderMain(); }, name);
    await expect.poll(() => list.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
  }
});

/** A list's rows, into its bands (a band's heading counts as a row): as desk/c.js deskCFitLists cuts them. */
const ROWS = ":scope > :not(.dkn-band), :scope > .dkn-band > .dkn-gh, :scope > .dkn-band > .dkn-bb > *";
/** Each list ends on a whole row: none cut by its edge. */
const wholeRows = (list) => list.evaluate((el, q) => {
  const edge = el.getBoundingClientRect().bottom;
  return [...el.querySelectorAll(q)].filter((r) => { const b = r.getBoundingClientRect(); return b.top < edge - 1 && b.bottom > edge + 1; }).map((r) => r.dataset.deskItem || r.className);
}, ROWS);
/** The room between a list's foot and the top of its "↓ N more" line, in whole pixels. */
const gapOverMore = (list) => list.evaluate((el) => Math.round(el.nextElementSibling.getBoundingClientRect().top - el.getBoundingClientRect().bottom));
// #901: Items cut to whole rows left a white band of up to a row's height over "↓ 6 more" once rows took three lines
// (#896). Its list now fills the card down to that line at any window size, light or dark, even scrolled part way.
for (const [size, vp] of [["laptop", { width: 1440, height: 900 }], ["smallest", NARROWEST]]) {
  for (const scheme of ["light", "dark"]) {
    test(`Items' list reaches its "↓ N more" with no gap: ${size} window, ${scheme}`, async ({ page, cue }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await open(page, cue, vp);
      await cue.change((st) => {
        const its = st.desk.projects.find((d) => d.project === "cue").items;
        const d2 = its.find((i) => i.id === "d2");
        for (let k = 0; k < 9; k++) its.push({ ...d2, id: `c${k}`, title: `Ready to check item ${k} with a title long enough to wrap` });
      });
      await expect(page.locator('.dkn-card .dkn-row[data-desk-item="c8"]')).toHaveCount(1);
      const list = page.locator('[data-dkn-list="items"]'), more = list.locator("xpath=following-sibling::*[1]");
      await expect(more).toHaveText(/^↓ \d+ more$/);
      await expect(more).toBeVisible();
      expect(await gapOverMore(list)).toBe(0);
      // Scrolled part way and drawn again: still no gap.
      await list.evaluate((el) => { el.scrollTop = 37; });
      await page.evaluate(() => renderMain());
      expect(await gapOverMore(list)).toBe(0);
    });
  }
}
test("a list that overflows ends on a whole row with \"↓ N more\" under it; a click scrolls on, at its end the line keeps its room", async ({ page, cue }) => {
  await open(page, cue, { width: 1440, height: 900 });
  await cue.change((st) => {
    const its = st.desk.projects.find((d) => d.project === "cue").items;
    const d3 = its.find((i) => i.id === "d3"), d4 = its.find((i) => i.id === "d4");
    for (let k = 0; k < 14; k++) its.push({ ...d3, id: `w${k}`, title: `Working item ${k}` });
    for (let k = 0; k < 10; k++) its.push({ ...d4, id: `q${k}`, title: `Queued item ${k}`, depends_on: [] });
  });
  await expect(page.locator('.dkn-card .dkn-row[data-desk-item="w13"]')).toHaveCount(1);
  // Working (#d3, #d5 and 14 more) shows its first 4 rows and scrolls within, "↓ 12 more" under it.
  const wl = page.locator('.dkn-card .dkn-b-working [data-dkn-list="working"]');
  await expect.poll(() => wl.evaluate((el) => { const e = el.getBoundingClientRect().bottom; return [...el.children].filter((r) => r.getBoundingClientRect().bottom <= e + 1).length; })).toBe(4);
  await expect(page.locator(".dkn-card .dkn-b-working .dkn-wmore")).toHaveText("↓ 12 more");
  for (const name of ["items", "next"]) {
    const list = page.locator(`[data-dkn-list="${name}"]`), more = list.locator("xpath=following-sibling::*[1]");
    await expect(more).toHaveClass(/\bdkn-more\b/);
    await expect(more).toBeVisible();
    await expect(more).toHaveText(/^↓ \d+ more$/);
    // The lists are cut while this line is still empty: it's as tall without its words as with them, or they'd cut the last row.
    expect(await more.evaluate((el) => { const full = el.offsetHeight, t = el.textContent; el.textContent = ""; const empty = el.offsetHeight; el.textContent = t; return empty - full; })).toBe(0);
    // Up next ends on a whole row; Items' list fills its card down to the line, no band between them (#901).
    if (name === "items") expect(await gapOverMore(list)).toBe(0);
    else expect(await wholeRows(list), name).toEqual([]);
    // Its count is the rows below the edge.
    const below = await list.evaluate((el) => { const e = el.getBoundingClientRect().bottom; return [...el.querySelectorAll(":scope > .dk-it, :scope > .dkn-band > .dkn-bb > .dk-it")].filter((r) => r.getBoundingClientRect().bottom > e + 1).length; });
    expect(below).toBeGreaterThan(0);
    await expect(more).toHaveText(`↓ ${below} more`);
    // A click scrolls a page on; at the end it says nothing but keeps its place.
    await more.click();
    await expect.poll(() => list.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
    const h = (await more.boundingBox()).height;
    await list.evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await expect(more).toHaveClass(/\bend\b/);
    expect(await more.evaluate((el) => [getComputedStyle(el).visibility, Math.round(el.getBoundingClientRect().height)])).toEqual(["hidden", Math.round(h)]);
  }
  // Done today fits: no line under it.
  await expect(page.locator('[data-dkn-drawer="done"] .dkn-more')).toBeHidden();
});
// #1778: with Working cut to its first rows and "↓ N more" under it, a swipe over those rows scrolled only Working and
// never Items (overscroll-behavior: contain), so the list seemed stuck till "↓ N more" was clicked. A wheel over
// Working scrolls Working while it has rows to go, then Items; over the rest of the list it scrolls Items.
test("swiping scrolls Items while Working shows \"↓ N more\": over Working's rows once they've run out, and over the rest", async ({ page, cue }) => {
  await open(page, cue, { width: 1440, height: 900 });
  await cue.change((st) => {
    const its = st.desk.projects.find((d) => d.project === "cue").items;
    const d2 = its.find((i) => i.id === "d2"), d3 = its.find((i) => i.id === "d3");
    for (let k = 0; k < 14; k++) its.push({ ...d3, id: `w${k}`, title: `Working item ${k}` });
    for (let k = 0; k < 9; k++) its.push({ ...d2, id: `c${k}`, title: `Ready to check item ${k} with a title long enough to wrap` });
  });
  const items = page.locator('[data-dkn-list="items"]'), wl = page.locator('.dkn-card [data-dkn-list="working"]');
  await expect(page.locator(".dkn-card .dkn-b-working .dkn-wmore")).toHaveText(/^↓ \d+ more$/);
  const top = (l) => l.evaluate((el) => el.scrollTop);
  const wheelOver = async (loc, dy) => { const b = await loc.boundingBox(); await page.mouse.move(b.x + b.width / 2, b.y + Math.min(b.height / 2, 20)); await page.mouse.wheel(0, dy); };
  // At a laptop's size Working's four rows fill most of the card (as in #1778's picture). Over the rest of the list
  // in sight (Working's heading): Items scrolls.
  await items.evaluate((el) => { el.scrollTop = 0; });
  await wheelOver(page.locator(".dkn-card .dkn-b-working > .dkn-gh"), 120);
  await expect.poll(() => top(items)).toBeGreaterThan(0);
  // Over Working's rows: Working scrolls first, Items stays.
  await items.evaluate((el) => { el.scrollTop = 0; });
  await wl.evaluate((el) => { el.scrollTop = 0; });
  await wheelOver(wl, 60);
  await expect.poll(() => top(wl)).toBeGreaterThan(0);
  expect(await top(items)).toBe(0);
  // Working at its end: the next swipe over it scrolls Items.
  await wl.evaluate((el) => { el.scrollTop = el.scrollHeight; });
  await wheelOver(wl, 120);
  await expect.poll(() => top(items)).toBeGreaterThan(0);
  // And back up: Working at its top, a swipe up over it scrolls Items back.
  await wl.evaluate((el) => { el.scrollTop = 0; });
  const was = await top(items);
  await wheelOver(wl, -60);
  await expect.poll(() => top(items)).toBeLessThan(was);
});

test("an item a session holds opens that session's chat: back, its top bar, the item, its steps, its tabs; no panel", async ({ page, cue }) => {
  await open(page, cue);
  await page.locator('.dkn-card .dkn-row[data-desk-item="d5"]').click();
  const sp = page.locator('.dk-c > .dk-right .dkn-sp[data-desk-page="session"]');
  await expect(sp.locator(".dkn-sback .dk-back")).toHaveCount(1);
  // Since a1c241a979 and 8bdfd866d7 (#865) the item's own head: its kind and number, its title, who has it on the quiet
  // line; its steps are on its row in the list only. Working: nothing to press but ⋯ and Stop, and no bar under it.
  await expect(sp.locator(".dkh-k")).toHaveText("Bug #d5");
  await expect(sp.locator(".dkh-n")).toHaveText("Hosted sessions can't open the canvas");
  await expect(sp.locator(".dkh-m")).toHaveText("with host-lead · working");
  await expect(sp.locator(".dkh [data-desk-act]")).toHaveCount(0);
  await expect(sp.locator('.dkh-acts [data-act="interrupt"]')).toHaveText("Stop");
  await expect(sp.locator(".dkn-ib")).toHaveCount(0);
  // Its parts in order, then the chat and the box.
  expect(await sp.evaluate((el) => [...el.children].map((c) => c.className.split(" ")[0]))).toEqual(["dkn-sback", "dkh", "dkn-stabs", "dkn-spm"]);
  // #789 (22a2d7c9) gave an item's page an Activity tab, for the Desk's moves its chat no longer shows.
  // Step 4 of one chat surface: the Board's order and tabs, Agents and Scripts too.
  await expect(sp.locator(".dkn-stab")).toHaveText(["Chat", "Activity", /^Decisions/, /^Agents/, /^Scripts/, "Files"]);   // no count: since 85989bdd76 it counts its latest turn's files, none here
  await expect(sp.locator('.dkn-stab[data-desk-c-stab="chat"]')).toHaveAttribute("aria-selected", "true");
  await expect(sp.locator('.dkn-spm [data-desk-chat="host"]')).toHaveCount(1);
  await expect(sp.locator(".dkn-spm textarea")).toHaveCount(1);
  await expect(page.locator(".dk-c > .dk-right .dk-panel")).toHaveCount(0);
  await expect(page.locator(".dk-c > .dk-right")).not.toContainText("Open its session");
  // Files: its tab shows what it changed instead of the chat.
  await sp.locator('.dkn-stab[data-desk-c-stab="files"]').click();
  await expect(sp.locator('.dkn-stab[data-desk-c-stab="files"]')).toHaveAttribute("aria-selected", "true");
  await expect(sp.locator(".dkn-sfiles")).toBeVisible();
  await expect(sp.locator('[data-desk-chat="host"]')).toHaveCount(0);
  await sp.locator('.dkn-stab[data-desk-c-stab="chat"]').click();
  await expect(sp.locator('[data-desk-chat="host"]')).toHaveCount(1);
  // Ready to check: Looks right, Send back and what to try in its bar.
  await page.locator('.dkn-card .dkn-row[data-desk-item="d2"] .dkn-tt').click();
  // Since #883 they are in the How to check bar at the chat's foot, with what to try.
  const bar = page.locator(".dk-c > .dk-right .dkn-sp .dkn-hc");
  await expect(bar.locator('[data-desk-act="looks_right"]')).toHaveText("Looks right");
  await expect(bar.locator('[data-desk-act="send_back"]')).toHaveText("Send back");
  await expect(bar.locator(".dkn-hcl > span")).toHaveText(["Try", "Quick phrases sit at the right of Send; More opens the rest."]);
  // Send back: why, in its own box in the bar, in place of the buttons.
  await bar.locator('[data-desk-act="send_back"]').click();
  await expect(page.locator(".dk-c > .dk-right .dkn-ib .dkn-ibback textarea")).toBeFocused();
  await expect(page.locator('.dk-c > .dk-right .dkn-ib [data-desk-act="looks_right"]')).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.locator(".dk-c > .dk-right .dkn-ib .dkn-ibback")).toHaveCount(0);
  // An item no session has: the same page as one with a session (#1147): its bar, the tab row, its chat starting with
  // what it was added with, Drop this item in its ⋯; no panel.
  await page.locator('[data-dkn-drawer="next"] .dkn-nx[data-desk-item="d6"]').click();
  const bare = page.locator('.dk-c > .dk-right .dkn-sp[data-desk-page="item"]');
  await expect(bare.locator(".dkh-k")).toHaveText("Task #d6");
  await expect(bare.locator(".dk-chat .dkn-iadded")).toHaveCount(1);
  await expect(bare.locator('.dkh-acts .dk-moremenu [data-desk-act="drop"], .dkh-acts .dk-more')).toHaveCount(1);
  await expect(bare.locator(".dkn-spm textarea")).toHaveCount(1);
  await expect(bare.locator(".dkn-stabs")).toHaveCount(1);
  await expect(page.locator(".dk-c > .dk-right .dk-panel")).toHaveCount(0);
  // Nowhere an item page of the old kind: no Thread, Record or Decisions tabs.
  await expect(page.locator(".dk-ipane, .dk-itabs, [data-desk-itab], .dk2b-ipage")).toHaveCount(0);
});

test("in a session's chat on the new layout its lines for Cue never show as written: IF PICKED one quiet line, CHECK left out, no cards (#833)", async ({ page, cue }) => {
  await open(page, cue);
  await cue.change((st) => {
    st.sessions.find((x) => x.session_id === "host").thread.push({ role: "agent", at_ms: Date.now(), text: [
      "Built it and the tests pass.",
      "",
      "IF PICKED: #d5 | B | task | a task follows | You'll see: the switch | done when: it's there",
      "CHECK: #d5 | Where: the Desk | Do: open a chat | Expect: a switch in its head",
    ].join("\n") });
  });
  await page.locator('.dkn-side [data-desk-chat-of="host"]').click();
  const chat = page.locator('.dk-c > .dk-right .dkn-sp [data-desk-chat="host"]');
  await expect(chat).toContainText("Built it and the tests pass.");
  await expect(chat.locator(".cue-pick")).toHaveText("1 option to pick from");
  await expect(chat).not.toContainText(/IF PICKED|CHECK:|Where: the Desk/);
  await expect(chat.locator(".dk-sg, .dk-ln")).toHaveCount(0);
  await expect(chat).not.toContainText(/If you pick B|How to check/);
});

test("Up next and Done today sit side by side on the green and fold to their headings, remembered", async ({ page, cue }) => {
  await open(page, cue);
  const next = page.locator('[data-dkn-drawer="next"]'), done = page.locator('[data-dkn-drawer="done"]');
  const [a, b] = await Promise.all([next.boundingBox(), done.boundingBox()]);
  expect(Math.round(a.y)).toBe(Math.round(b.y));
  expect(a.x + a.width).toBeLessThan(b.x);
  // On the green: no card under them.
  expect(await next.evaluate((el) => getComputedStyle(el.closest(".dkn-low")).backgroundColor)).toBe("rgba(0, 0, 0, 0)");
  await expect(next.locator(".dkn-nx")).toHaveCount(2);
  await expect(next.locator(".dkn-dh")).toContainText("drag to reorder");
  const head = next.locator("[data-desk-c-fold]");
  await head.click();
  await expect(head).toHaveAttribute("aria-expanded", "false");
  // Folded, its rows stay in the page (so it can slide open again) but out of sight.
  await expect(next.locator(".dkn-nx").first()).toBeHidden();
  await expect(next.locator(".dkn-nx").nth(1)).toBeHidden();
  await page.reload();
  await page.locator('#app [data-view="board"]').waitFor();
  await openDesk(page).catch(() => {});
  await expect(page.locator('[data-dkn-drawer="next"] [data-desk-c-fold]')).toHaveAttribute("aria-expanded", "false");
  await page.locator('[data-dkn-drawer="next"] [data-desk-c-fold]').click();
  await expect(page.locator('[data-dkn-drawer="next"] .dkn-nx')).toHaveCount(2);
  await expect(page.locator('[data-dkn-drawer="next"] .dkn-nx').first()).toBeVisible();
});

test("a laptop's window: the sessions a strip, Items never under 520; the smallest window fits", async ({ page, cue }) => {
  await open(page, cue, { width: 1440, height: 900 });
  const w = (q) => page.locator(q).evaluate((el) => Math.round(el.getBoundingClientRect().width));
  expect(await w(".dk-c > .dkn-side")).toBe(64);
  expect(await w(".dk-c > .dkn-items")).toBeGreaterThanOrEqual(520);
  await expect(page.locator(".dkn-side .dkn-head")).toBeHidden();
  await page.setViewportSize({ width: 900, height: 600 });
  await expect.poll(() => w(".dk-c > .dkn-side")).toBe(64);
  // The cards redraw once they've measured themselves after a resize.
  await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(900);
  // Narrow, the strip goes on its own line under the title, its sentence and #id line.
  const box = (q) => page.locator(`.dkn-row[data-desk-item="d1"] ${q}`).boundingBox();
  const [t, k] = await Promise.all([box(".dkn-t"), box(".dkn-ks")]);
  expect(k.y).toBeGreaterThanOrEqual(t.y + t.height);
});

test("progress: a strip on every row, no switch; each piece as long as its step took, its time under it", async ({ page, cue }) => {
  await open(page, cue);
  await stampSteps(page);
  // Strip is the one view: no Strip · Line switch, no line along a row's foot; Item and now, and Progress over the rows.
  await expect(page.locator(".dkn-ih .dkn-lsw, .dkn-ih [data-desk-c-line]")).toHaveCount(0);
  await expect(page.locator(".dkn-card .dkn-th > span")).toHaveText(["Item and now", "Progress", "", ""]);
  await expect(page.locator(".dkn-card .dkn-tline")).toHaveCount(0);
  const d3 = page.locator('.dkn-card .dkn-row[data-desk-item="d3"]');
  // At its tests: 2m picked up, 21m building, 12m so far at tests (bold), three stubs to come.
  await expect(d3.locator(".dkn-ks")).toHaveAttribute("aria-label", "Step 3 of 6, Tests");
  await expect(d3.locator(".dkn-kt")).toHaveText(["2m", "21m", "12m", "", "", ""]);
  const w = await d3.locator(".dkn-kp").evaluateAll((els) => els.map((el) => Math.round(el.getBoundingClientRect().width)));
  expect(w[1]).toBeGreaterThan(w[2]);
  expect(w[2]).toBeGreaterThan(w[0]);
  expect(w.slice(3)).toEqual([8, 8, 8]);
  expect(w[0]).toBeGreaterThanOrEqual(18);
  await expect(d3.locator(".dkn-kp.cur .dkn-kt")).toHaveCSS("font-weight", "700");
  // The strip's column is 180 wide on every row, so they line up.
  const xs = await page.locator(".dkn-card .dkn-row .dkn-ks").evaluateAll((els) => els.map((el) => [Math.round(el.getBoundingClientRect().x), Math.round(el.getBoundingClientRect().width)]));
  expect(new Set(xs.map(String)).size).toBe(1);
  expect(xs[0][1]).toBe(180);
  // Still the strip after a reload.
  await page.reload();
  await page.locator('#app [data-view="board"]').waitFor();
  await openDesk(page);
  await expect(page.locator(".dkn-card .dkn-ks").first()).toBeVisible();
  await expect(page.locator(".dkn-card .dkn-tline")).toHaveCount(0);
});

test("no tooltips and no stripes down a row's left edge", async ({ page, cue }) => {
  await open(page, cue);
  await stampSteps(page);
  // A stripe down the left: a left border wider than the right, or an inset shadow pushed in from the left only.
  const leftEdge = () => page.locator(".dkn-card .dkn-row").evaluateAll((els) => els.flatMap((el) => [el, ...el.querySelectorAll("*")]).filter((el) => { const c = getComputedStyle(el); return parseFloat(c.borderLeftWidth) > parseFloat(c.borderRightWidth) || /\b[1-9][\d.]*px 0px 0px (0px )?inset/.test(c.boxShadow); }).map((el) => el.className));
  expect(await leftEdge()).toEqual([]);
  await expect(page.locator(".dk-c [title]")).toHaveCount(0);
});

test("Items in bands: Asking you, Working, then Ready to check, each heading with its dot, count and a plain line, stacked as they stick", async ({ page, cue }) => {
  await open(page, cue);
  const heads = page.locator(".dkn-card .dkn-body > .dkn-band > .dkn-gh");
  // #d1 asks you, #d3 and #d5 at work, #d2 ready to check (#1586).
  await expect(heads).toHaveText([/^ASKING YOU 1\s*it can't move till you answer$/, /^WORKING 2\s*a session has it · nothing for you$/, /^READY TO CHECK 1\s*done · yours to look at$/]);
  await expect(page.locator(".dkn-card .dkn-band > .dkn-gh .dkn-gdot")).toHaveCount(3);
  await expect(page.locator('.dkn-card .dkn-b-working .dkn-row[data-desk-item]')).toHaveCount(2);
  await expect(page.locator('.dkn-card .dkn-b-you .dkn-row[data-desk-item]')).toHaveCount(1);
  // Each heading sticks, the next one under the ones above it (set once the list has measured itself).
  await expect.poll(() => heads.evaluateAll((els) => { let top = 0; return els.map((el) => { const ok = el.style.top === `${top}px`; top += el.offsetHeight; return [getComputedStyle(el).position, ok]; }); })).toEqual([["sticky", true], ["sticky", true], ["sticky", true]]);
});

test("the lead's own ask is Asking you, over Working, and its count takes it in", async ({ page, cue }) => {
  await open(page, cue);
  const you = page.locator('.dkn-card .dkn-gh[data-desk2b-group="you"] > span');
  await expect(you).toHaveText("1");
  await expect(page.locator('.dkn-card .dkn-gh[data-desk2b-group="blocked"] > span')).toHaveText("1");
  // The lead asks something of its own (not a crew member's ask).
  await cue.change((st) => {
    const a = st.items.find((i) => i.id === "n-focus-ask");
    st.items.push({ ...a, id: "n-lead-ask", agent_id: "", agent_name: "", tool_input: { questions: [{ question: "Ship the phrases today?", header: "Ship", multiSelect: false, options: [{ label: "Yes" }, { label: "No" }] }] } });
  });
  const row = page.locator(".dkn-card .dkn-b-blocked .dkn-row[data-desk-c-lead]");
  await expect(row).toContainText("web-lead");
  await expect(page.locator(".dkn-card .dkn-body > .dkn-band > .dkn-gh")).toHaveText([/^ASKING YOU 2\s*it can't move till you answer$/, /^WORKING 2/, /^READY TO CHECK 1/]);
  await expect(you).toHaveText("1");
});

test("Up next says why each item waits, once over each group (#1760)", async ({ page, cue }) => {
  await open(page, cue);
  await cue.change((st) => {
    const its = st.desk.projects.find((d) => d.project === "cue").items;
    const d4 = its.find((i) => i.id === "d4");
    // Nobody has them yet (#776: the session is picked as an item starts).
    const { holder, after, ...rest } = d4;
    const add = (id, title, more) => its.push({ ...rest, id, title, ...more });
    add("u1", "After the search fix", { after: "d3" });
    add("u2", "Parked for later", { state: "held" });
    add("u3", "Anyone can take this", {});
  });
  const line = (id, drawer = "next") => page.locator(`[data-dkn-drawer="${drawer}"] .dkn-nx[data-desk-item="${id}"] .dkn-a2`);
  await expect.poll(() => upHeadOf(page, "u1")).toBe("After #d3 lands");
  await expect.poll(() => upHeadOf(page, "u3")).toBe("Waits for a free session");
  // A parked one is in Parked, under Up next (147f6e329e); opened, its heading says how they start, the row nothing more.
  await page.locator('[data-dkn-drawer="parked"] [data-desk-c-fold]').click();
  await expect(line("u2", "parked")).toBeVisible();
  await expect(page.locator('[data-dkn-drawer="parked"] .dkn-dh')).toContainText("press Start to begin one");
  await expect(line("u2", "parked")).not.toContainText("Parked");
});

test("the lead's block brings its chat back from All sessions", async ({ page, cue }) => {
  await open(page, cue);
  await page.locator(".dkn-side [data-desk2b-sessions]").click();
  await expect(page.locator(".dk-c .dk-sessions")).toHaveCount(1);
  await page.locator(".dkn-side .dkn-lead").click();
  await expect(page.locator(".dk-c .dk-sessions")).toHaveCount(0);
  await expect(page.locator(".dk-c > .dk2b-chat")).toHaveCount(1);
  await expect(page.locator(".dkn-side .dkn-lead")).toHaveClass(/\bon\b/);
});

test("switch off: dragging the grip with All sessions open moves from its own width", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1095 });
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  const card = page.locator(".board.dk-b2 > .dk-card.dk-sessions");
  const w0 = await card.evaluate((el) => Math.round(el.getBoundingClientRect().width));
  const g = await page.locator('.board.dk-b2 [data-col-grip="items"]').boundingBox();
  const x = g.x + g.width / 2, y = g.y + g.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 20, y, { steps: 4 });
  await page.mouse.move(x + 40, y, { steps: 4 });
  await page.mouse.up();
  await expect.poll(() => card.evaluate((el) => Math.round(el.getBoundingClientRect().width))).toBe(w0 + 40);
});
