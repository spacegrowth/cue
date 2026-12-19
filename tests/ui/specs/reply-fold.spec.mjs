// How they write (Settings → Chat, reply.style): Short, Short + full (the default) or Full. With Short + full an agent
// writes its short lines, a line holding only <!-- full reply -->, then its full reply: the chats draw the short lines
// with "Full reply · N lines" under them, which opens the rest under a hairline. That line never shows anywhere; Copy
// and Send to… take the whole reply, Listen what's shown (the short lines, the full reply too once open: listen-fold.spec).
import { test, expect, openDesk } from "./cue.mjs";

const SHORT = "Fixed the header: it centres on its own box now.\nTests pass.";
const FULL = "What changed:\n\n- header.js returns its own box, not its parent's\n- a test for a narrow window\n\nNothing else moved.";
const FOLDED = `${SHORT}\n\n<!-- full reply -->\n\n${FULL}`;
const WHOLE = `${SHORT}\n\n${FULL}`;

/** Session `sid`'s thread: your question, then `text` as its reply. */
const reply = (cue, sid, text) => cue.change((st, [sid, text]) => {
  const s = st.sessions.find((x) => x.session_id === sid), t0 = Date.now() - 600000;
  s.thread = [{ role: "you", text: "Fix the header?", at_ms: t0, images: [] }, { role: "agent", text, at_ms: t0 + 60000, images: [] }];
}, [sid, text]);
/** The Board's chat of session `sid`. */
const boardChat = async (page, cue, sid, text) => {
  await cue.open("desk");
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await reply(cue, sid, text);
  await page.evaluate((sid) => { view = "board"; setActive(null, sid); renderMain(); }, sid);
  return page.locator(".active-pane");
};
/** The fold in `where`: its short lines, its button closed, the full part hidden, the marker nowhere. */
async function foldedShows(where) {
  const msg = where.locator(".cv-agent", { hasText: "Fixed the header" });
  await expect(msg).toHaveCount(1);
  await expect(msg.locator(".cv-text").first()).toContainText("Tests pass.");
  const btn = msg.locator(".rf-btn");
  await expect(btn).toHaveText(/^Full reply\s*· 4 lines$/);
  await expect(btn.locator(".rf-n")).toHaveText("· 4 lines");
  await expect(btn).toHaveAttribute("aria-expanded", "false");
  await expect(msg.getByText("Nothing else moved.")).toBeHidden();
  await expect(where).not.toContainText("full reply -->");
  await expect(where).not.toContainText("<!--");
  return { msg, btn };
}
/** It opens under a hairline, stays open across a redraw, and closes again. */
async function opensAndCloses(page, msg, btn) {
  await btn.click();
  await expect(btn).toHaveAttribute("aria-expanded", "true");
  const full = msg.locator(".rf-full");
  await expect(full).toBeVisible();
  await expect(full).toContainText("header.js returns its own box");
  await expect(full).toContainText("Nothing else moved.");
  expect(await full.evaluate((el) => getComputedStyle(el).borderTopWidth)).toBe("1px");
  await page.evaluate(() => renderMain());
  await expect(msg.locator(".rf-full")).toBeVisible();
  await btn.click();
  await expect(msg.locator(".rf-full")).toBeHidden();
}

test("Settings → Chat: How they write under Replies, Short + full chosen at first; Short saves reply.style", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await page.locator('.nrow[data-big="n6"]').waitFor();
  await page.keyboard.press(",");
  await page.locator('[data-act="set-tab"][data-tab="chat"]').click();
  const groups = await page.locator(".sheet-body .set-group").allTextContents();
  expect(groups.indexOf("Replies")).toBe(groups.indexOf("Steps") + 1);
  expect(groups.indexOf("Context")).toBe(groups.indexOf("Replies") + 1);
  const row = page.locator(".set-row", { hasText: "How they write" });
  await expect(row.locator(".set-sub")).toContainText("Every session in Cue and every Desk lead, on Claude Code, Codex or Pi.");
  const btns = row.locator('[data-set="reply.style"]');
  await expect(btns).toHaveText(["Short", "Short + full", "Full"]);
  await expect(row.locator('[data-set="reply.style"].on')).toHaveText("Short + full");
  await btns.filter({ hasText: /^Short$/ }).click();
  await cue.called("set_setting", { key: "reply.style", value: "short" });
  await expect(row.locator('[data-set="reply.style"].on')).toHaveText("Short");
  await expect.poll(() => page.evaluate(() => state.settings.reply?.style)).toBe("short");
});

test("a session's chat: the short lines, Full reply · N lines, the rest opening under a hairline; the marker never shows", async ({ page, cue }) => {
  const pane = await boardChat(page, cue, "site", FOLDED);
  const { msg, btn } = await foldedShows(pane);
  await opensAndCloses(page, msg, btn);
});

test("the Desk lead's chat: the same fold", async ({ page, cue }) => {
  await cue.open("desk");
  await reply(cue, "lead", FOLDED);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  const { msg, btn } = await foldedShows(chat);
  await opensAndCloses(page, msg, btn);
});

test("a reply without the marker draws as before: whole, no Full reply", async ({ page, cue }) => {
  const pane = await boardChat(page, cue, "site", WHOLE);
  const msg = pane.locator(".cv-agent", { hasText: "Fixed the header" });
  await expect(msg.locator(".cv-text")).toContainText("Nothing else moved.");
  await expect(msg.locator(".rf, .rf-btn, .rf-full")).toHaveCount(0);
});

test("a reply that has reached its marker but nothing after it yet: its short lines, no empty Full reply", async ({ page, cue }) => {
  const pane = await boardChat(page, cue, "site", `${SHORT}\n\n<!-- full reply -->\n`);
  const msg = pane.locator(".cv-agent", { hasText: "Fixed the header" });
  await expect(msg.locator(".cv-text")).toContainText("Tests pass.");
  await expect(msg.locator(".rf, .rf-btn, .rf-full")).toHaveCount(0);
  await expect(msg).not.toContainText("full reply");
});

test("Copy and Send to… take the whole reply, the marker out; Read shows it whole, and Listen there hears it whole", async ({ page, cue }) => {
  const pane = await boardChat(page, cue, "site", FOLDED);
  const msg = pane.locator(".cv-agent", { hasText: "Fixed the header" });
  const key = await msg.getAttribute("data-fwd-msg");
  expect(await page.evaluate((k) => fwdMsgs.get(k).text, key)).toBe(WHOLE);
  await msg.locator("[data-read]").click();
  const rd = page.locator(".rd");
  await expect(rd).toContainText("Tests pass.");
  await expect(rd.locator(".rf-full")).toContainText("Nothing else moved.");
  await expect(rd).not.toContainText("<!--");
  // What Listen reads in the reader (listen.js listenRoots): what it shows, the full reply too (#1791).
  expect(await page.evaluate((k) => listenRoots(k).map((r) => r.textContent).join(" "), key)).toContain("Nothing else moved.");
  await page.locator("[data-reader-copy]").click();
  await cue.called("copy_text", { text: WHOLE });
});

test("the marker never shows in a preview or plain text", async ({ page, cue }) => {
  await cue.open("desk");
  expect(await page.evaluate((t) => [plain(t), firstLine("<!-- full reply -->\nrest"), replyWhole(t), md(t)], FOLDED)).toEqual([
    expect.not.stringContaining("<!--"), "rest", WHOLE, expect.not.stringContaining("full reply"),
  ]);
  expect(await page.evaluate(() => replyFold("a\n  <!--full reply-->  \nb\n<!-- full reply -->\nc"))).toEqual({ short: "a", full: "b\n<!-- full reply -->\nc" });
  expect(await page.evaluate(() => replyFold("no fold here\n"))).toEqual({ short: "no fold here", full: null });
  // The marker with nothing after it yet (a reply still coming in): Copy has no marker, and md draws no marker.
  expect(await page.evaluate(() => replyWhole("a\n<!-- full reply -->"))).toBe("a");
  expect(await page.evaluate(() => md("a\n<!-- full reply -->").includes("full reply"))).toBe(false);
  // Shown inside a code block, it's the code's: no fold, kept in Copy.
  expect(await page.evaluate(() => replyFold("so:\n```\nshort\n<!-- full reply -->\nfull\n```"))).toEqual({ short: "so:\n```\nshort\n<!-- full reply -->\nfull\n```", full: null });
  expect(await page.evaluate(() => replyFold("```\n<!-- full reply -->\n```\nshort\n<!-- full reply -->\nfull"))).toEqual({ short: "```\n<!-- full reply -->\n```\nshort", full: "full" });
  // md() and the lead's plain words agree: the code's line stays, the fold line outside goes.
  const both = "```\n<!-- full reply -->\n```\nshort\n<!-- full reply -->\nfull";
  expect(await page.evaluate((t) => (md(t).match(/full reply/g) || []).length, both)).toBe(1);
  expect(await page.evaluate((t) => (dkPlainWords(t).match(/full reply/g) || []).length, both)).toBe(1);
});
