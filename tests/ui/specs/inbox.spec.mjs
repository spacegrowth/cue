// The Inbox (#1513): one more tab in the header's switch, before Board, with how many are new. A list beside a reader.
// Four things land in it: a loop's summary when it ends (its facts read from its run), a question a session or the
// Desk lead waits on (inbox-questions.spec.mjs), a permission a session waits on (a Desk's too: inbox-desk.spec.mjs) or a loop step that can't be undone (the same card and the same answer as the Board's and the
// loop's own page), and a message you asked for. Archive moves a record to the Archive and opens the next one; Clear all,
// Restore and the three-day move (#1673) at the end.
import { test, expect } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

const tabOf = (page) => page.locator('.switch-view [data-view="inbox"]');
const toInbox = (page) => tabOf(page).click();
const rowOf = (page, key) => page.locator(`.inb-list [data-inb-row="${key}"]`);
const reader = (page) => page.locator(".inb-rd");
/** The run the fake's loop summary (n1) is about: finished on its 4th round, two calls made on its own. */
const sweepRun = (now) => ({
  id: "inb-run", loop_id: "l-sweep", session_id: "s-sweep", project: "web", cwd: "/Users/me/web", goal: "Nightly test sweep", check_cmd: "npm test",
  status: "committed", stop: "", why: "", step: "", round: 4, max_rounds: 6, spent_usd: 1.84, spend_usd: 5, clock_ms: 38 * 60000, time_min: 60, tokens: 200000,
  on_green: "commit", branch: "main", commit: "abc1234", created_ms: now - 60 * 60000, updated_ms: now - 20 * 60000, ended_ms: now - 20 * 60000,
  changes: { files: [1, 2, 3, 4, 5, 6].map((n) => ({ path: `tests/t${n}.js`, add: 2, del: 1 })), add: 12, del: 6 },
  rounds: [1, 2, 3].map((n) => ({ n, pass: false, said: "" })).concat([{ n: 4, pass: true, said: "- Fixed 3 failing tests in the routing after the rename.\n- Removed one test that checked a button that no longer exists." }]),
  decisions: [
    { id: "d1", text: "Removed the old button test", why: "The button went away, so the test could never pass.", status: "open", round: 2, of: 6, files: [] },
    { id: "d2", text: "Did not touch the slow search test", why: "Speeding it up is outside this loop's goal.", status: "kept", round: 3, of: 6, files: [] },
  ],
});
const sendRun = (cue, page) => page.evaluate(() => now()).then((n) => cue.emit("loop-runs", [sweepRun(n)]));

test("the Inbox tab is first in the header with how many are new, and the window still opens on the Board", async ({ cue, page }) => {
  await cue.open("board-waiting", { flags: "inbox=1" });
  expect(await page.evaluate(() => view)).toBe("board");
  await expect(page.locator(".switch-view button").first()).toHaveAttribute("data-view", "inbox");
  // Two records not done, the two permissions and the one question waiting on the Board (no Desk in this world).
  await expect(tabOf(page)).toHaveText("Inbox 5");
  await toInbox(page);
  await expect(tabOf(page)).toHaveClass(/on/);
  // Nothing opens by itself: all five are unread still, each bold with its dot.
  await expect(tabOf(page)).toHaveText("Inbox 5");
  await expect(page.locator(".inb-sect")).toHaveText("INBOX · 5");
  await expect(reader(page)).toHaveAttribute("data-inb-open", "");
  await expect(page.locator(".inb-row.un .inb-un")).toHaveCount(5);
  await expect(page.locator(".inb-fold")).toHaveText("Archive · 1 ›");
  // Only questions, asks, summaries and messages: no finished turn.
  await expect(page.locator('.inb-list [data-inb-row]')).toHaveCount(5);
  expect(await page.locator(".inb-list [data-inb-row]").evaluateAll((els) => els.map((e) => e.dataset.inbKind).sort())).toEqual(["loop", "msg", "perm", "perm", "q"]);
});

test("a loop's summary: its row's second line and the reader's facts come from its run", async ({ cue, page }) => {
  await cue.open("board-empty", { flags: "inbox=1" });
  await sendRun(cue, page);
  await toInbox(page);
  await rowOf(page, "rec:n1").click();
  const row = rowOf(page, "rec:n1");
  await expect(row.locator(".inb-t1")).toHaveText("Nightly test sweep finished");
  await expect(row.locator(".inb-t2")).toHaveText("Check passes · 4 rounds · $1.84 · 2 decisions");
  // Opened, it is read from then on.
  await expect(reader(page)).toHaveAttribute("data-inb-open", "rec:n1");
  await cue.called("inbox_mark", { id: "n1", read: true, done: false });
  await expect(reader(page).locator(".inb-fact")).toHaveText(["CHECKPasses", "ROUNDS4", "SPEND$1.84 of $5", "CHANGED6 files · committed"]);
  await expect(reader(page).locator(".inb-msg li")).toHaveText(["Fixed 3 failing tests in the routing after the rename.", "Removed one test that checked a button that no longer exists."]);
  await expect(reader(page).locator(".inb-h").last()).toHaveText("DECIDED ON ITS OWN · 2");
  await expect(reader(page).locator(".inb-dec b")).toHaveText(["Removed the old button test", "Did not touch the slow search test"]);
  await expect(reader(page).locator(".inb-rh .btn")).toHaveText(["Mark as unread", "Open loop", "Archive"]);
  await expect(reader(page).locator(".inb-next")).toContainText("Archive puts it away and opens the next one");
  await expect(reader(page).locator(".inb-nx")).toHaveText("Next: chart-fixes: the two charts you asked about ›");
});

test("a summary whose run is gone shows its title and its own words", async ({ cue, page }) => {
  await cue.open("board-empty", { flags: "inbox=1" });
  await toInbox(page);
  await rowOf(page, "rec:n1").click();
  await expect(rowOf(page, "rec:n1").locator(".inb-t2")).toHaveText("The check passes after 4 rounds.");
  await expect(reader(page).locator(".inb-rt")).toHaveText("Nightly test sweep finished");
  await expect(reader(page).locator(".inb-msg")).toHaveText("The check passes after 4 rounds.");
  await expect(reader(page).locator(".inb-facts")).toHaveCount(0);
  await expect(reader(page).locator(".inb-rh .btn")).toHaveText(["Mark as unread", "Archive"]);
});

test("Archive moves a record to the Archive and opens the next one; with nothing left, the Inbox says what lands here", async ({ cue, page }) => {
  await cue.open("board-empty", { flags: "inbox=1" });
  await expect(tabOf(page)).toHaveText("Inbox 2");
  await toInbox(page);
  await rowOf(page, "rec:n1").click();
  // Opened: read, so it's off the tab's count at once, though it stays in the list until archived.
  await expect(reader(page)).toHaveAttribute("data-inb-open", "rec:n1");
  await expect(tabOf(page)).toHaveText("Inbox 1");
  await expect(page.locator(".inb-sect")).toHaveText("INBOX · 2");
  await reader(page).locator("[data-inb-done]").click();
  await cue.called("inbox_mark", { id: "n1", read: true, done: true });
  await expect(reader(page)).toHaveAttribute("data-inb-open", "rec:n2");
  await expect(tabOf(page)).toHaveText("Inbox");
  await expect(page.locator(".inb-sect")).toHaveText("INBOX · 1");
  await expect(page.locator(".inb-fold")).toHaveText("Archive · 2 ›");
  // The message you asked for: its words, and why it is here.
  await expect(reader(page).locator(".inb-asked")).toHaveText("You asked it to send this");
  await expect(reader(page).locator(".inb-msg p")).toHaveText(["Both now start at zero.", "The second one also lost its doubled legend."]);
  await reader(page).locator("[data-inb-done]").click();
  await cue.called("inbox_mark", { id: "n2", read: true, done: true });
  await expect(tabOf(page)).toHaveText("Inbox");
  await expect(reader(page).locator(".inb-e1")).toHaveText("Nothing new");
  // The Archive, a click away: the three, the ask among them with what you said.
  await page.locator(".inb-fold").click();
  await expect(page.locator(".inb-sect")).toHaveText("ARCHIVE · 3");
  await expect(rowOf(page, "rec:n3").locator(".inb-t2")).toHaveText("Allowed · npm run build:search");
  await expect(rowOf(page, "rec:n1")).toBeVisible();
});

test("with nothing in it, the Inbox says the four things that land here", async ({ cue, page }) => {
  await cue.open("board-empty");
  await expect(tabOf(page)).toHaveText("Inbox");
  await expect(tabOf(page).locator(".inb-n")).toHaveCount(0);
  await toInbox(page);
  await expect(page.locator(".inb-sect")).toHaveText("INBOX · 0");
  await expect(reader(page).locator(".inb-empty > div")).toHaveText([
    "Nothing new",
    "Four things land here: a question a session or the Desk lead waits on you for, a permission a session waits on or a loop step that can't be undone, a loop that stopped or left you something to do, and a message you asked a loop, a session or the Desk lead to send you.",
    "Routine news stays where it is (the Board, the Desk, Loops), and the same thing said again comes as one message.",
  ]);
});

test("a run that passed with nothing left for you puts no row in the Inbox (#1674)", async ({ cue, page }) => {
  await cue.open("board-empty");
  const n = await page.evaluate(() => now());
  await cue.emit("loop-runs", [{ ...sweepRun(n), status: "green", commit: "", why: "" }]);
  await toInbox(page);
  await expect(page.locator(".inb-sect")).toHaveText("INBOX · 0");
  await expect(page.locator(".inb-list [data-inb-row]")).toHaveCount(0);
  await expect(tabOf(page).locator(".inb-n")).toHaveCount(0);
});

test("the same thing said again is one message: its row counts them and the reader lists what was said before (#1674)", async ({ cue, page }) => {
  await cue.open("board-empty", { flags: "inbox=folded" });
  await expect(tabOf(page)).toHaveText("Inbox 1");
  await toInbox(page);
  const row = rowOf(page, "rec:desk:cue:when:12:9:0");
  await expect(page.locator(".inb-list [data-inb-row]")).toHaveCount(1);
  await expect(row.locator(".inb-t1")).toHaveText("Task #12 is done");
  await expect(row.locator(".inb-t2")).toHaveText("From the Desk lead · 3 messages · Header stays put. It's ready for your check.");
  await row.click();
  const said = reader(page).locator(".inb-earlier");
  await expect(said.locator(".inb-h")).toHaveText("SAID BEFORE");
  await expect(said.locator(".inb-ear-t")).toHaveText(["Task #12 waits on you", "#12 header fix: one more look"]);
  await expect(said.locator(".inb-ear-b")).toHaveText(["Say yes in the Desk chat and it lands.", "It changes how every chat scrolls."]);
});

test("a permission answered in the Inbox is the Board's own card: the same respond, gone from both, and the next row opens", async ({ cue, page }) => {
  await cue.open("board-waiting");
  // The two permissions and the session's question (inbox-questions.spec.mjs).
  await expect(tabOf(page)).toHaveText("Inbox 3");
  await toInbox(page);
  await rowOf(page, "ask:n4").click();
  await expect(reader(page).locator(".inb-rt")).toContainText("asks to run a command");
  await expect(reader(page).locator(".inb-q")).toHaveText("Run this command?");
  await expect(reader(page).locator(".inb-req")).toContainText("uv run pytest tests/lines -q -x");
  await reader(page).locator('.inb-ask [data-act="allow"]').click();
  expect((await cue.called("respond", { id: "n4" })).args).toEqual({ id: "n4", decision: { behavior: "allow" } });
  await expect(rowOf(page, "ask:n4")).toHaveCount(0);
  await expect(reader(page)).toHaveAttribute("data-inb-open", "ask:n5");
  await expect(tabOf(page)).toHaveText("Inbox 1");
  // Deny, the same way; then the Board has neither card waiting, and the question that's left opens.
  await reader(page).locator('.inb-ask [data-act="deny"]').click();
  expect((await cue.called("respond", { id: "n5" })).args.decision).toEqual({ behavior: "deny" });
  await expect(tabOf(page)).toHaveText("Inbox");
  await expect(reader(page)).toHaveAttribute("data-inb-open", "ask:n6");
  await expect.poll(() => page.evaluate(() => state.items.filter((i) => i.kind === "permission" && i.status === "pending").length)).toBe(0);
});

test("a permission answered on the Board leaves the Inbox too", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await expect(tabOf(page)).toHaveText("Inbox 3");
  await page.evaluate(() => allow(findItem("n4")));
  await expect(tabOf(page)).toHaveText("Inbox 2");
});

test("a loop's step that can't be undone waits in the Inbox, and Approve there is the loop's own answer", async ({ cue, page }) => {
  await cue.open("board-empty", { flags: "runs=decide" });
  await toInbox(page);
  const rows = page.locator('.inb-list [data-inb-kind="dec"]');
  await expect(rows).toHaveCount(2);
  await expect(rows.first().locator(".inb-t2")).toHaveText("Can't be undone · the loop waits for you");
  const push = page.locator('.inb-list [data-inb-kind="dec"]', { hasText: "push the branch" });
  await push.click();
  await expect(reader(page).locator(".inb-cmd")).toHaveText("git push origin release/2.4");
  await expect(reader(page).locator(".inb-acts .btn")).toHaveText(["Approve", "Stop"]);
  await reader(page).locator('[data-inb-decide="approve"]').click();
  const call = await cue.called("loop_decide", { decision: "d2", act: "approve" });
  expect(call.args.id).toBeTruthy();
  await expect(rows).toHaveCount(1);
  await expect(tabOf(page)).toHaveText("Inbox");
});

test("the reply box under a message is a session's chat box drawn as a line, with the same parts, and sends to its session", async ({ cue, page }, info) => {
  await cue.open("board-waiting");
  // A session's chat on the Board: what its box holds (quick phrases, pictures, the mic, Send at, Send).
  const parts = (sel) => page.locator(sel).first().evaluate((el) => [...el.querySelectorAll("button, textarea")].map((b) => b.getAttribute("aria-label") || b.className.split(" ").filter((c) => c !== "on").join(".") || b.tagName).sort());
  await page.evaluate(() => { setActive(null, "det"); renderMain(); });
  await page.locator(".active-pane .composer textarea").first().waitFor();
  // All but the Board's own two buttons that move that chat to a terminal: the Desk's session chats don't have them either.
  const chatParts = (await parts(".active-pane .composer")).filter((c) => !c.startsWith("tplace-btn"));
  const chatBox = await page.locator(".active-pane .composer").first().boundingBox();
  await page.screenshot({ path: info.outputPath("chat-box.png") });
  const at = await page.evaluate(() => now());
  await cue.emit("inbox", [{ id: "m1", kind: "msg", run_id: "", session_id: "det", title: "The two charts you asked about", body: "Both now start at zero.", said: "", at_ms: at - 1000, read_ms: null, done_ms: null }]);
  await toInbox(page);
  await rowOf(page, "rec:m1").click();
  const box = reader(page).locator(".inb-rf textarea");
  await expect(box).toHaveAttribute("placeholder", "Reply…");
  // Option B of #1531: no frame and no band, a hairline over one line to type on, its buttons on that line; shorter
  // than the chat's framed box, which keeps its look.
  const look = (sel) => page.locator(sel).first().evaluate((el) => {
    const f = el.querySelector(".field"), row = el.querySelector(".field-row"), ta = el.querySelector("textarea");
    const fs = getComputedStyle(f), rs = getComputedStyle(row), foot = getComputedStyle(el.closest(".foot"));
    const r = (e) => e.getBoundingClientRect();
    const btns = [...row.querySelectorAll("button")].map((b) => Math.round(r(b).top + r(b).height / 2));
    return { frame: fs.boxShadow, band: foot.backgroundColor, hair: rs.borderTopWidth, rows: ta.rows, mid: Math.round(r(ta).top + r(ta).height / 2), btns };
  });
  const lineLook = await look(".inb-rf .composer");
  expect(lineLook.frame).toBe("none");
  expect(lineLook.band).toBe("rgba(0, 0, 0, 0)");
  expect(lineLook.hair).toBe("1px");
  expect(lineLook.rows).toBe(1);
  for (const y of lineLook.btns) expect(Math.abs(y - lineLook.mid)).toBeLessThanOrEqual(4);
  const empty = await reader(page).locator(".inb-rf .composer").boundingBox();
  expect(empty.height).toBeLessThan(chatBox.height);
  await page.screenshot({ path: info.outputPath("inbox-box-empty.png") });
  await box.fill("Thanks: do the third one too");
  expect(await parts(".inb-rf .composer")).toEqual(chatParts);
  // In a foot across the reader's whole width.
  const foot = await reader(page).locator(".inb-rf .foot").boundingBox(), rd = await reader(page).boundingBox();
  expect(Math.round(foot.width)).toBe(Math.round(rd.width));
  await page.screenshot({ path: info.outputPath("inbox-box.png") });
  // The chat's own box is still framed.
  await page.locator('.switch-view [data-view="board"]').click();
  await page.evaluate(() => { setActive(null, "det"); renderMain(); });
  await page.locator(".active-pane .composer textarea").first().waitFor();
  const chatLook = await look(".active-pane .composer");
  expect(chatLook.frame).not.toBe("none");
  expect(chatLook.hair).toBe("0px");
  await toInbox(page);
  await rowOf(page, "rec:m1").click();
  await reader(page).locator(".inb-rf [data-desk-send]").click();
  await cue.called("send_to_session", { sessionId: "det", text: "Thanks: do the third one too" });
});

test("read and unread: opening one reads it, Mark as unread puts it back (on the open one and in a row's menu), Archive takes it out, and the tab counts the unread", async ({ cue, page }) => {
  await cue.open("board-empty", { flags: "inbox=1" });
  const rowBox = (key) => page.locator(".inb-row", { has: page.locator(`[data-inb-row="${key}"]`) });
  const weight = (key) => rowOf(page, key).locator(".inb-t1").evaluate((el) => Number(getComputedStyle(el).fontWeight));
  const menu = (key) => rowBox(key).locator(".inb-menu [role=menuitem]");
  await toInbox(page);
  // One list, newest first; both unread: bold, each with its dot, and nothing opened by itself.
  await expect(page.locator(".inb-list > .inb-row [data-inb-row]")).toHaveCount(2);
  expect(await page.locator(".inb-list > .inb-row [data-inb-row]").evaluateAll((els) => els.map((e) => e.dataset.inbRow))).toEqual(["rec:n1", "rec:n2"]);
  await expect(tabOf(page)).toHaveText("Inbox 2");
  await expect(reader(page).locator(".inb-e1")).toHaveText("2 unread");
  expect(await weight("rec:n1")).toBeGreaterThanOrEqual(700);
  // Opened: read, so plain, no dot, off the count; still in the list.
  await rowOf(page, "rec:n1").click();
  await cue.called("inbox_mark", { id: "n1", read: true, done: false });
  await expect(rowBox("rec:n1")).not.toHaveClass(/\bun\b/);
  await expect(rowBox("rec:n1").locator(".inb-un")).toHaveCount(0);
  expect(await weight("rec:n1")).toBeLessThan(500);
  expect(await weight("rec:n2")).toBeGreaterThanOrEqual(700);
  await expect(tabOf(page)).toHaveText("Inbox 1");
  await expect(page.locator(".inb-sect")).toHaveText("INBOX · 2");
  // Mark as unread on the open message: bold again with its dot, counted again, and the reader shuts.
  await reader(page).locator('.inb-rh [data-inb-unread="rec:n1"]').click();
  await cue.called("inbox_mark", { id: "n1", read: false, done: false });
  await expect(rowBox("rec:n1")).toHaveClass(/\bun\b/);
  await expect(reader(page)).toHaveAttribute("data-inb-open", "");
  await expect(tabOf(page)).toHaveText("Inbox 2");
  // A row's menu: an unread one offers Mark as read (without opening it), a read one Mark as unread; Archive on both.
  await rowBox("rec:n2").locator("[data-inb-more]").click();
  await expect(menu("rec:n2")).toHaveText(["Mark as read", "Archive"]);
  await menu("rec:n2").first().click();
  await expect(rowBox("rec:n2")).not.toHaveClass(/\bun\b/);
  await expect(reader(page)).toHaveAttribute("data-inb-open", "");
  await expect(tabOf(page)).toHaveText("Inbox 1");
  await rowBox("rec:n2").locator("[data-inb-more]").click();
  await expect(menu("rec:n2")).toHaveText(["Mark as unread", "Archive"]);
  await menu("rec:n2").first().click();
  await expect(rowBox("rec:n2")).toHaveClass(/\bun\b/);
  await expect(tabOf(page)).toHaveText("Inbox 2");
  // Archive from the menu: out of the Inbox to the Archive, read; the count is the one unread left.
  await rowBox("rec:n2").locator("[data-inb-more]").click();
  await menu("rec:n2").last().click();
  await cue.called("inbox_mark", { id: "n2", read: true, done: true });
  await expect(page.locator(".inb-sect")).toHaveText("INBOX · 1");
  await expect(page.locator(".inb-fold")).toHaveText("Archive · 2 ›");
  await expect(tabOf(page)).toHaveText("Inbox 1");
  // Nothing in the Inbox says its words on hover.
  expect(await page.locator(".inb [title]").count()).toBe(0);
});

// The Inbox as the mocks draw it (option A), each a screenshot against its baseline: a loop's summary open, a
// permission open, and nothing new.
/** The pictures of ?inbox=files as Cue would hand them over: a line chart for the SVG, bars for the PNG. */
const pictures = (cue) => cue.override("image_data", ({ path }) => {
  const line = `<svg xmlns="http://www.w3.org/2000/svg" width="420" height="200"><rect width="420" height="200" fill="#fff"/><polyline fill="none" stroke="#3b6fd8" stroke-width="3" points="20,60 80,70 140,50 200,120 260,140 320,150 400,145"/><text x="20" y="190" font-family="sans-serif" font-size="12" fill="#555">p95 latency, ms</text></svg>`;
  const bars = `<svg xmlns="http://www.w3.org/2000/svg" width="300" height="200"><rect width="300" height="200" fill="#fff"/>${[120, 90, 150, 60, 110].map((h, i) => `<rect x="${20 + i * 55}" y="${180 - h}" width="40" height="${h}" fill="#e08a3c"/>`).join("")}</svg>`;
  return `data:image/svg+xml;base64,${btoa(path.endsWith(".svg") ? line : bars)}`;
});

test("a message a loop sent with files: pictures and charts inline, full size on a click, the rest to open", async ({ cue, page }) => {
  await cue.open("board-empty", { flags: "inbox=files" });
  await pictures(cue);
  await toInbox(page);
  await rowOf(page, "rec:f1").click();
  await expect(rowOf(page, "rec:f1").locator(".inb-t2")).toHaveText("You asked it to send this · 5 files · p95 dropped after Tuesday's cache change.");
  await expect(reader(page)).toHaveAttribute("data-inb-open", "rec:f1");
  const files = reader(page).locator(".inb-files");
  await expect(files.locator(".inb-h")).toHaveText("5 FILES");
  await expect(files.locator(".inb-pic figcaption")).toHaveText(["latency.svg", "dashboard.png"]);
  await expect(files.locator(".inb-pic img")).toHaveCount(2);
  await cue.called("image_data", { path: "/cue/inbox/f1/0-latency.svg" });
  // A page opens in the browser, a file in its app; one that couldn't be read says so.
  await expect(files.locator(".inb-file .inb-fn")).toHaveText(["report.html", "raw.csv", "trace.json"]);
  await expect(files.locator(".inb-file .btn")).toHaveText(["Open in browser", "Open"]);
  await expect(files.locator(".inb-file.gone")).toContainText("Couldn't be read when it was sent");
  await files.locator('[data-inb-file="/cue/inbox/f1/2-report.html"]').click();
  await cue.called("open_link", { url: "/cue/inbox/f1/2-report.html" });
  // The second picture full size, the first a ← away.
  await files.locator('[data-inb-full="f1:1"]').click();
  await expect(page.locator(".lightbox img")).toBeVisible();
  await expect(page.locator(".lightbox .lb-count")).toHaveText("2 / 2 · ← →");
  await page.keyboard.press("ArrowLeft");
  await expect(page.locator(".lightbox .lb-count")).toHaveText("1 / 2 · ← →");
  await page.locator(".lightbox").click();
  await expect(page.locator(".lightbox")).toHaveCount(0);
});

test("three days on, a message archives itself and says so; a question still waiting on you stays", async ({ cue, page }) => {
  await cue.open("board-empty", { flags: "inbox=old" });
  await toInbox(page);
  // Yesterday's message and the lead's question are in the Inbox; the four-day-old message is in the Archive.
  expect(await page.locator(".inb-list [data-inb-row]").evaluateAll((els) => els.map((e) => e.dataset.inbRow))).toEqual(["rec:o1", "rec:desk:cue:9:0"]);
  await expect(rowOf(page, "rec:desk:cue:9:0")).toHaveAttribute("data-inb-kind", "q");
  await expect(page.locator(".inb-fold")).toHaveText("Archive · 1 ›");
  await page.locator(".inb-fold").click();
  await expect(page.locator(".inb-list")).toHaveAttribute("data-inb-list", "archive");
  await expect(page.locator(".inb-sect")).toHaveText("ARCHIVE · 1");
  await rowOf(page, "rec:o2").click();
  await expect(reader(page).locator(".inb-rm")).toContainText("archived by itself after 3 days");
  await expect(reader(page).locator(".inb-rh .btn")).toHaveText(["Restore"]);
});

test("Clear all archives the Inbox but a question still waiting on you; the Archive shows them and Restore brings one back", async ({ cue, page }) => {
  await cue.open("board-empty", { flags: "inbox=old" });
  await toInbox(page);
  await expect(page.locator(".inb-sect")).toHaveText("INBOX · 2");
  await page.locator("[data-inb-clear]").click();
  await cue.called("inbox_clear");
  // Only the question is left: nothing more to clear, so no Clear all.
  expect(await page.locator(".inb-list [data-inb-row]").evaluateAll((els) => els.map((e) => e.dataset.inbRow))).toEqual(["rec:desk:cue:9:0"]);
  await expect(page.locator("[data-inb-clear]")).toHaveCount(0);
  await expect(page.locator(".inb-fold")).toHaveText("Archive · 2 ›");
  // The Archive: both, newest first; a row's menu offers Restore.
  await page.locator(".inb-fold").click();
  await expect(page.locator(".inb-sect")).toHaveText("ARCHIVE · 2");
  expect(await page.locator(".inb-list [data-inb-row]").evaluateAll((els) => els.map((e) => e.dataset.inbRow))).toEqual(["rec:o1", "rec:o2"]);
  const box = page.locator(".inb-row", { has: page.locator('[data-inb-row="rec:o2"]') });
  await box.locator("[data-inb-more]").click();
  await expect(box.locator(".inb-menu [role=menuitem]")).toHaveText(["Restore"]);
  await box.locator(".inb-menu [role=menuitem]").click();
  await cue.called("inbox_restore", { id: "o2" });
  await expect(page.locator(".inb-sect")).toHaveText("ARCHIVE · 1");
  // Restore on the open one, from the reader: back in the Inbox, still open.
  await rowOf(page, "rec:o1").click();
  await expect(reader(page).locator(".inb-rm")).toContainText("archived");
  await reader(page).locator("[data-inb-restore]").click();
  await cue.called("inbox_restore", { id: "o1" });
  await expect(page.locator(".inb-sect")).toHaveText("ARCHIVE · 0");
  await expect(page.locator(".inb-none")).toHaveText("Nothing archived.");
  await page.locator('[data-inb-archive="0"]').click();
  await expect(page.locator(".inb-sect")).toHaveText("INBOX · 3");
  await expect(reader(page)).toHaveAttribute("data-inb-open", "rec:o1");
  await expect(reader(page).locator(".inb-rh .btn")).toHaveText(["Mark as unread", "Archive"]);
  // Restored, it's kept across a reload of the list: the fake's inbox_list doesn't move it again (its three days restart).
  await page.evaluate(() => invoke("inbox_list").then((r) => { inbList = r; renderMain(); }));
  await expect(page.locator(".inb-sect")).toHaveText("INBOX · 3");
});

const INBOX_SCREENS = {
  "inbox-files": { scenario: "board-empty", flags: "inbox=files", row: "rec:f1", pictures: true },
  "inbox-loop": { scenario: "board-waiting", flags: "inbox=1", run: true, row: "rec:n1" },
  "inbox-ask": { scenario: "board-waiting", flags: "inbox=1", run: true, row: "ask:n4" },
  // Read and unread side by side: the open message read (plain), the rest unread (bold, a dot), one row's menu open.
  "inbox-read-unread": { scenario: "board-waiting", flags: "inbox=1", run: true, row: "rec:n2", menu: "rec:n1" },
  "inbox-empty": { scenario: "board-empty" },
  // The Archive open: what archived itself, read, with Restore (#1673).
  "inbox-archive": { scenario: "board-empty", flags: "inbox=old", archive: true, row: "rec:o2" },
  // One message with what was said before folded into it (#1674).
  "inbox-folded": { scenario: "board-empty", flags: "inbox=folded", row: "rec:desk:cue:when:12:9:0" },
};
for (const [name, s] of Object.entries(INBOX_SCREENS)) {
  test(`screen: ${name}`, async ({ cue, page }) => {
    await page.setViewportSize({ width: 1120, height: 720 });
    await cue.open(s.scenario, { flags: s.flags, frozen: true });
    await page.addStyleTag({ content: "*, *::before, *::after { caret-color: transparent !important; }" });
    if (s.run) await sendRun(cue, page);
    if (s.pictures) await pictures(cue);
    await toInbox(page);
    if (s.archive) await page.locator(".inb-fold").click();
    if (s.row) { await rowOf(page, s.row).click(); await expect(reader(page)).toHaveAttribute("data-inb-open", s.row); }
    if (s.pictures) await expect(reader(page).locator(".inb-pic img")).toHaveCount(2);
    if (s.menu) { await page.locator(".inb-row", { has: page.locator(`[data-inb-row="${s.menu}"]`) }).locator("[data-inb-more]").click(); await expect(page.locator(".inb-menu")).toBeVisible(); }
    await page.mouse.move(0, 0);
    await page.evaluate(() => document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))));
    const r = compareShot(name, await page.screenshot({ animations: "disabled", caret: "hide" }));
    expect(r.baseline, `baseline for ${name}`).not.toBe("missing");
    expect(r.differ, `${name}: pixels that differ from tests/ui/baseline/${name}.png (see tests/ui/shots/${name}.diff.png)`).toBe(0);
  });
}
