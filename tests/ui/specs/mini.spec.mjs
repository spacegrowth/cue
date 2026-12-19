// The mini window (ui/mini.html), its chat drawn by Cue's own chat code: a crew lead's chat (world-team) at the notch,
// a screenshot compared with its baseline (shots.mjs), as screens.spec.mjs does the main window's.
// mini-notch: the lead's chat under the notch's head (no Cue bubbles: its requests are Activity's, #872), its agents
// list (its crew among them), the box with no row over it (no quick phrases, #1755). The fixture checks every script
// ran (no page or console error).
import { test, expect } from "./cue.mjs";
import { NOW } from "./clock.mjs";
import { compareShot } from "./shots.mjs";
import { pillProblems } from "./pills.mjs";

// A 14-inch laptop's screen: the chat is a share of its height (mini.js CAP), the window as wide as the chat (WIDTH,
// and the notch's shoulders either side).
const SCREEN = { width: 1512, height: 982 };
const WINDOW = { notch: { width: 560 + 2 * 14, height: Math.round(SCREEN.height * 0.5) } };

/** The lead's last turn: what it did after Cue asked for docs's review (world-team's thread), before its own ask. */
function leadSteps({ sessionId }, now) {
  if (sessionId !== "lead") return { version: 0, turns: [] };
  const step = (id, kind, verb, subject, result, ms) => ({ t: "step", id, kind, verb, subject, mono: true, result, bad: false, done: true, at_ms: now + ms });
  return { version: 1, turns: [{ at_ms: now + 0.1, prompt: "", more: 0, items: [
    step("l1", "read", "Read", "docs/dev/cue-teams.md", "212 lines", 0.2),
    step("l2", "run", "Ran", "git diff --stat crew/docs", "1 file +18 −2", 0.3),
    step("l3", "agent", "Delegated", "Review docs's work", "done", 0.4),
  ] }] };
}

/** The mini window opened on the lead's chat: the pointer over the notch. */
async function openLead(cue, page) {
  await page.setViewportSize(WINDOW.notch);
  // The page's screen is its viewport here: the laptop's, as the window sizes its chat from it.
  await page.addInitScript((h) => Object.defineProperty(Screen.prototype, "height", { get: () => h }), SCREEN.height);
  await cue.openMini("world-team", "notch", { frozen: true });
  await cue.override("session_steps", leadSteps, NOW);
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseenter")));
  await page.locator('.m-tab.on[data-mopen="lead"]').waitFor();
  // Drawn: its agents list on the box. (Cue's review requests and the lead's steps on them are no longer in the chat:
  // a session's chat holds what you and the AI wrote, Cue's messages go to Activity, #872, 4a46bf0b98.)
  await page.locator(".m-chat .ag-board .ag-row").first().waitFor();
}
test("mini: notch, a crew lead's chat", async ({ cue, page }) => {
  await openLead(cue, page);
  // No bubbles of Cue's: its review requests are Activity's, as in the Board's chat (#872, 4a46bf0b98; kept, #1069).
  await expect(page.locator(".m-chat .cue-you")).toHaveCount(0);
  // Its crew is in its agents list, no drawer on the box.
  await expect(page.locator(".m-chat .crew-tray")).toHaveCount(0);
  await expect(page.locator(".m-chat .ag-board .ag-w", { hasText: "hub" })).toHaveCount(1);
  // The box has no row over it (#1755): no quick phrases, nothing at its right, the box still there.
  await expect(page.locator(".m-chat .quick")).toHaveCount(0);
  await expect(page.locator(".m-chat .tplace")).toHaveCount(0);
  await expect(page.locator('.m-chat textarea[data-text="s:lead"]')).toHaveCount(1);
  // The chat: at its end, where it goes as it opens (mini.js toLatest).
  await page.waitForTimeout(300);
  await page.mouse.move(0, 0);
  await page.evaluate(() => { document.activeElement?.blur(); return document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))); });
  const name = "mini-notch";
  const r = compareShot(name, await page.screenshot({ animations: "disabled", caret: "hide" }));
  expect(r.baseline, `baseline for ${name}`).not.toBe("missing");
  expect(await pillProblems(page, "body"), `${name}: small labels that aren't a full capsule`).toEqual([]);
  expect(r.differ, `${name}: pixels that differ from tests/ui/baseline/${name}.png (see tests/ui/shots/${name}.diff.png)`).toBe(0);
});

// The chat's buttons are Cue's own (app/clicks.js CHAT_CLICKS on the mini window's root): Allow on hub's row answers
// its ask.
test("mini: the chat's buttons work as in Cue's window", async ({ cue, page }) => {
  await openLead(cue, page);
  await page.locator('.m-chat .ag-board .ag-row.need [data-act="allow"]').click();
  await cue.called("respond", { id: "n1793984390004" });
  // The box sends once the answer is back (till then it says the lead is asking you first), as it would for you.
  await page.waitForFunction(() => sessionOf("lead")?.state !== "deciding");
  // Cue's review request (its review folded in) is Activity's, not the chat's (#872 4a46bf0b98, #993 ff41f51471).
  await expect(page.locator(".m-chat .cue-you")).toHaveCount(0);
  // Its box is Cue's: Enter sends what's typed. The lead is at work, so Cue keeps it till its turn ends: Esc brings it
  // back into the box, the cursor there, as in every chat (#1349); with nothing kept, Esc folds the chat into the notch.
  const box = page.locator('.m-chat textarea[data-text="s:lead"]');
  await box.fill("and run the tests");
  await page.keyboard.press("Enter");
  await cue.called("send_to_session", { sessionId: "lead", text: "and run the tests" });
  await expect(page.locator(".m-chat .cv-you.held")).toContainText("and run the tests");
  await page.keyboard.press("Escape");
  await expect(box).toHaveValue("and run the tests");
  await expect(box).toBeFocused();
  await page.keyboard.press("Escape");
  await page.locator("#mini .m-island").waitFor();
});

// ---------- a Send, as in Cue's window (#1781) ----------
// A Send in the notch looks and moves as one in Cue's window: the same send (box/send.js boxSend) and the same motion
// (chat/motion.js): the box stays the same box, your message flies from it into its bubble, the window holds its
// draws till it lands, and the chat stays at its end in every frame. The notch built its box afresh at the Send, so
// the flight never found it (the old box still held the words): the message popped in, and the chat moved a frame later.
/** The lead's turn over in world-team, a long chat (it scrolls), nothing waiting but its turn. */
function leadsTurn(s) {
  const x = s.sessions.find((v) => v.session_id === "lead"), at = s.now_ms;
  x.state = "idle";
  x.thread = Array.from({ length: 30 }, (_, i) => ({ role: i % 2 ? "agent" : "you", text: `line ${i} `.repeat(12), at_ms: at - (30 - i) * 60000 }));
  s.items = s.items.filter((i) => i.session_id !== "lead");
  s.items.push({ id: "lead-turn", kind: "waiting", session_id: "lead", project: x.project, created_ms: at - 1000, text: "" });
}
/** Types into the lead's box and sends it, recording every frame till it has landed: { kept: the box and the chat the
 *  same elements throughout, atEnd: the chat at its end in each frame, flewMs: how long a copy was in the air, early:
 *  frames where your bubble showed it had gone while the copy still flew, value, focused }. */
async function sendAndRecord(cue, page) {
  const box = page.locator('textarea[data-text="s:lead"]');
  await box.click();
  await box.fill("please run the tests now");
  await page.waitForTimeout(800);
  await expect(box).toHaveValue("please run the tests now");
  await page.evaluate(() => {
    const box = document.querySelector('textarea[data-text="s:lead"]'), chat = document.querySelector("[data-chat]");
    window.__frames = [];
    const t0 = performance.now();
    const tick = () => {
      const c = document.querySelector("[data-chat]"), you = [...c.querySelectorAll(".cv-you")].at(-1);
      window.__frames.push({ t: performance.now() - t0, box: document.querySelector('textarea[data-text="s:lead"]') === box, chat: c === chat,
        gap: c.scrollHeight - c.scrollTop - c.clientHeight, flying: !!document.querySelector(".cmo-ghost:not(.cmo-landed)"), gone: !!you?.matches(".msg-delivered") });
      if (performance.now() - t0 < 1200) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
  await page.keyboard.press("Enter");
  await cue.called("reply", { id: "lead-turn", text: "please run the tests now" });
  await page.waitForFunction(() => !document.querySelector(".cmo-ghost") && window.__frames.at(-1)?.t >= 1200);
  const f = await page.evaluate(() => window.__frames);
  const air = f.filter((x) => x.flying);
  return {
    kept: f.every((x) => x.box && x.chat), atEnd: f.every((x) => x.gap <= 1), flewMs: air.length ? Math.round(air.at(-1).t - air[0].t) : 0,
    early: f.filter((x) => x.flying && x.gone).length, value: await box.inputValue(), focused: await box.evaluate((el) => el === document.activeElement),
  };
}

test("mini: a message sent from the notch moves as one sent in Cue's window", async ({ cue, page }) => {
  // Cue's window, the lead's chat open.
  await cue.open("world-team");
  await cue.change(leadsTurn);
  const main = await sendAndRecord(cue, page);
  // The notch, the lead's chat open.
  await page.setViewportSize(WINDOW.notch);
  await page.addInitScript((h) => Object.defineProperty(Screen.prototype, "height", { get: () => h }), SCREEN.height);
  await cue.openMini("world-team", "notch");
  await cue.change(leadsTurn);
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseenter")));
  await page.locator('.m-tab.on[data-mopen="lead"]').waitFor();
  const notch = await sendAndRecord(cue, page);
  // Each: the same box and chat throughout, at its end, the box empty with the cursor.
  const smooth = { kept: true, atEnd: true, value: "", focused: true };
  const of = (r) => ({ kept: r.kept, atEnd: r.atEnd, value: r.value, focused: r.focused });
  expect(of(main), "Cue's window").toEqual(smooth);
  expect(of(notch), "the notch").toEqual(smooth);
  // The same flight in both: the message flies from the box, as long, within a few frames; and your bubble shows it
  // went (under the copy, its row still hidden: chat/motion.js settle) at the same point of it.
  expect(main.flewMs, "the message flew in Cue's window").toBeGreaterThan(200);
  const say = `Cue's window ${JSON.stringify(main)}, the notch ${JSON.stringify(notch)}`;
  expect(Math.abs(notch.flewMs - main.flewMs), `flight: ${say}`).toBeLessThan(80);
  expect(Math.abs(notch.early - main.early), `bubble gone under the copy: ${say}`).toBeLessThanOrEqual(4);
});

// 📎 in the box opens Finder's picker, which takes the window's focus: the chat stays open (it folds on a blur
// otherwise), and the picture lands in its box.
test("mini: a picture picked from the box lands in it", async ({ cue, page }) => {
  await openLead(cue, page);
  const chooser = page.waitForEvent("filechooser");
  await page.locator('.m-chat [data-attach="s:lead"]').click();
  await page.evaluate(() => window.dispatchEvent(new Event("blur")));
  await page.waitForTimeout(400);   // longer than the chat takes to fold (mini.js closeChat)
  await expect(page.locator(".m-chat")).toHaveCount(1);
  const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64");
  await (await chooser).setFiles({ name: "shot.png", mimeType: "image/png", buffer: png });
  await page.locator('.m-chat .chip img[alt="shot.png"]').waitFor();
  await expect(page.locator(".m-chat")).toHaveCount(1);
  // Picked: a blur folds it again, as a click outside does.
  await page.evaluate(() => window.dispatchEvent(new Event("blur")));
  await page.locator("#mini .m-island").waitFor();
});

// The picker shut with no word of it (no change, no cancel: a panel dismissed in some builds): the window's focus back
// ends the pick, and the next blur folds the chat as ever.
test("mini: a picker that closes without a word doesn't keep the chat open", async ({ cue, page }) => {
  await openLead(cue, page);
  // Playwright holds the panel: it never sends change or cancel.
  const chooser = page.waitForEvent("filechooser");
  await page.locator('.m-chat [data-attach="s:lead"]').click();
  await chooser;
  await page.evaluate(() => window.dispatchEvent(new Event("blur")));
  await page.waitForTimeout(400);   // longer than the chat takes to fold (mini.js closeChat)
  await expect(page.locator(".m-chat")).toHaveCount(1);
  await page.evaluate(() => { window.dispatchEvent(new Event("focus")); window.dispatchEvent(new Event("blur")); });
  await page.locator("#mini .m-island").waitFor();
});

// ---------- the Desk at the notch (#239, #1767) ----------
// desk.json's Desks, made fuller: the cue Desk named, a permission a session's item waits on, and on the website Desk
// a question its holder ended its turn on and a lead of its own; plus a session on no Desk, at work.
function deskWorld(s) {
  const cue = s.desk.projects.find((p) => p.project === "cue"), web = s.desk.projects.find((p) => p.project === "website");
  cue.name = "Cue Desk";
  const at = s.now_ms;
  cue.items.push({ ...cue.items.find((i) => i.id === "d5"), id: "d11", state: "needs_you", title: "Run the test suite before merging", created: at - 300000, updated: at - 60000,
    ask: { item_id: "n-perm", sid: "host", kind: "permission", text: "host-lead wants to run: npm test" } });
  s.items.push({ ...s.items.find((i) => i.id === "n-focus-ask"), id: "n-perm", kind: "permission", session_id: "host", agent_id: "", agent_name: "", tool_name: "Bash", tool_input: { command: "npm test" }, created_ms: at - 60000 });
  web.items.push({ ...web.items.find((i) => i.id === "w1"), id: "w3", state: "needs_you", title: "Logo on the launch page", created: at - 900000, updated: at - 120000 });
  const site = s.sessions.find((x) => x.session_id === "site");
  site.thread.push({ role: "agent", text: "Should the launch page keep the old logo until the new one is ready?", at_ms: at - 120000 });
  // The website Desk's lead, idle, its last reply in its chat.
  s.sessions.push({ ...site, session_id: "web-desk", name: "website-lead", project: "website", state: "idle", thread: [{ role: "agent", text: "Both website items are with site; w3 waits on your logo answer.", at_ms: at - 100000 }] });
  web.lead = { sid: "web-desk", name: "website-lead", state: "live" };
  s.sessions.push({ ...site, session_id: "notes", name: "release-notes", project: "notes", state: "working", since_ms: at - 240000, thread: [] });
}
// Not cue.mjs's openDesk: this opens the mini window at the notch on the Desk world, not the main window's Desk.
async function openDesk(cue, page, { frozen = false } = {}) {
  await page.setViewportSize(WINDOW.notch);
  await page.addInitScript((h) => Object.defineProperty(Screen.prototype, "height", { get: () => h }), SCREEN.height);
  await cue.openMini("desk", "notch", { frozen });
  await cue.change(deskWorld);
}
/** The pointer over the notch: it opens on the lead of the Desk with the most waiting. */
async function openDeskTab(page) {
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseenter")));
  await page.locator(".m-chat .m-tabs .m-tab.on").waitFor();
}

test("mini: a Desk's tab opens its lead's chat; the other tabs are the Board's chats at work", async ({ cue, page }) => {
  await openDesk(cue, page);
  // Three wait on you across the Desks (d1, d11 on Cue Desk; w3 on website). The reviews stay out. Their sessions'
  // own cards (n-focus-ask, n-perm) aren't counted again beside it.
  const left = page.locator(".m-island .m-wing").first();
  await expect(left.locator(".m-dk-n")).toHaveText("3");
  await expect(left.locator(".m-n")).toHaveCount(1);
  // Hover opens on the lead of the Desk with the most waiting: its tab first, the website's lead next, then the
  // one Board session at work. The Desk's own sessions (host holds d11 and is at work) have no tab.
  await openDeskTab(page);
  const tabs = page.locator(".m-tabs .m-tab");
  await expect(tabs).toHaveCount(3);
  await expect(tabs.nth(0)).toHaveAttribute("data-mopen", "lead");
  await expect(tabs.nth(0)).toHaveClass(/\bon\b/);
  await expect(tabs.nth(0)).toHaveText("Cue Desk2");
  await expect(tabs.nth(1)).toHaveAttribute("data-mopen", "web-desk");
  await expect(tabs.nth(1)).toHaveText("website1");
  await expect(tabs.nth(2)).toHaveAttribute("data-mopen", "notes");
  await expect(page.locator('.m-tab[data-mopen="host"], .m-tab[data-mopen="site"]')).toHaveCount(0);
  // The lead's chat, as any session's: no item list, no counts, no Looks right or Send back.
  await expect(page.locator(".m-chat .active-pane [data-chat]")).toHaveCount(1);
  await expect(page.locator(".m-chat .active-pane [data-chat]")).toContainText("Reply box loses focus went to focus-fix now");
  await expect(page.locator(".m-dk-it, .m-dk-g, .m-cnt")).toHaveCount(0);
  await expect(page.locator('[data-desk-act="looks_right"], [data-desk-act="send_back"]')).toHaveCount(0);
  // ⤢ Open Desk: the whole Desk in Cue's window.
  await expect(page.locator(".m-chat-head [data-cue]")).toHaveCount(0);
  await page.locator(".m-chat-head [data-mdesk]").click();
  await cue.called("mini_open_in_cue", { desk: "cue" });
});

test("mini: the other Desk's tab and a Board chat's tab open their chats", async ({ cue, page }) => {
  await openDesk(cue, page);
  await openDeskTab(page);
  await page.locator('.m-tab[data-mopen="web-desk"]').click();
  await expect(page.locator('.m-tab.on[data-mopen="web-desk"]')).toHaveCount(1);
  await expect(page.locator(".m-chat [data-chat]")).toContainText("w3 waits on your logo answer");
  await expect(page.locator(".m-chat-head [data-mdesk]")).toHaveText("⤢ Open Desk");
  await page.locator(".m-chat-head [data-mdesk]").click();
  await cue.called("mini_open_in_cue", { desk: "website" });
  // A Board session's chat: ⤢ In Cue, no Open Desk.
  await page.locator('.m-tab[data-mopen="notes"]').click();
  await expect(page.locator('.m-tab.on[data-mopen="notes"]')).toHaveCount(1);
  await expect(page.locator(".m-chat [data-chat]")).toHaveCount(1);
  await expect(page.locator(".m-chat-head [data-mdesk]")).toHaveCount(0);
  await expect(page.locator(".m-chat-head [data-cue]")).toHaveText("⤢ In Cue");
});

test("mini: the tabs are five at most, the Desks' leads first", async ({ cue, page }) => {
  await openDesk(cue, page);
  // Four more sessions at work, on no Desk: with the two Desks' tabs, more than five would want a tab.
  await cue.change((s) => {
    const notes = s.sessions.find((x) => x.session_id === "notes");
    for (const n of [1, 2, 3, 4]) s.sessions.push({ ...notes, session_id: `more${n}`, name: `more-${n}`, since_ms: s.now_ms - n * 1000 });
  });
  await openDeskTab(page);
  const tabs = page.locator(".m-tabs .m-tab");
  await expect(tabs).toHaveCount(5);
  await expect(tabs.nth(0)).toHaveAttribute("data-mopen", "lead");
  await expect(tabs.nth(1)).toHaveAttribute("data-mopen", "web-desk");
});

// #1767: a click on a Desk's tab moved it to the front; the chat's height is the same on every tab.
test("mini: clicking each tab keeps the tabs' order and the chat's height", async ({ cue, page }) => {
  await openDesk(cue, page);
  await openDeskTab(page);
  const order = () => page.locator(".m-tabs .m-tab").evaluateAll((els) => els.map((e) => e.dataset.mopen));
  const height = () => page.locator(".m-chat").evaluate((e) => Math.round(e.getBoundingClientRect().height));
  const was = await order(), tall = await height();
  expect(was).toEqual(["lead", "web-desk", "notes"]);
  expect(tall).toBe(WINDOW.notch.height);
  for (const sid of [...was].reverse().concat(was)) {
    await page.locator(`.m-tab[data-mopen="${sid}"]`).click();
    await expect(page.locator(`.m-tab.on[data-mopen="${sid}"]`)).toHaveCount(1);
    expect(await order()).toEqual(was);
    expect(await height()).toBe(tall);
    // The window asked for is the same height too.
    expect((await cue.calls("mini_shape")).at(-1).args.h).toBe(tall);
  }
});

test("mini: a Desk whose lead isn't running has no tab", async ({ cue, page }) => {
  await openDesk(cue, page);
  await cue.change((s) => { s.sessions = s.sessions.filter((x) => x.session_id !== "web-desk"); });
  await openDeskTab(page);
  await expect(page.locator(".m-tabs .m-dtab")).toHaveCount(1);
  await expect(page.locator('.m-tab[data-mopen="web-desk"]')).toHaveCount(0);
  // Its sessions still have none: the website Desk's items are its, not the notch's.
  await expect(page.locator('.m-tab[data-mopen="site"]')).toHaveCount(0);
});
