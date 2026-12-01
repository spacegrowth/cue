// The Desk lead's chat shows only messages between Desks (#1199, after #1186): what passed between the lead and its own
// sessions (their TO LEADs, the lead's NOTEs and ROUTEs to them, its direct messages) never shows there, asked for or
// not, and never shows for a moment first: it's drawn in Activity (and on the item) only. The lead's reply to you stays.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const TITLE = "Hosted sessions can't open the canvas";
const T = NOW - 20 * 60 * 1000;
const relay = (words) => `From host-lead on #d5 (${TITLE}):\n${words}\nAnswer it with NOTE: #d5 | <your words>.`;

/** The lead's chat with a turn of yours (a NOTE to the holder and its answer), then the holder's two TO LEADs nobody asked
 *  for and the lead's NOTE answering the first. `asks`: the item's question waiting for you. `you`: your message that
 *  starts the lead's turn (a screenshot alone when it has no words). */
const setUp = (cue, asks = null, you = { role: "you", text: "Ask host-lead whether the canvas opens now", at_ms: T }) => cue.change((st, { T, TITLE, asks, relays, you }) => {
  const d = st.desk.projects.find((x) => x.project === "cue");
  const it = d.items.find((i) => i.id === "d5");
  it.asks = asks;
  const s = (sid) => st.sessions.find((x) => x.session_id === sid);
  const sec = (ms) => Math.floor(ms / 1000);
  d.decisions = [...(d.decisions || []),
    { id: "n1", project: "cue", item_id: "d5", by: "web-lead", sid: "lead", text: "Does the canvas open now?", why: "note to host-lead", at: sec(T + 10000), undo: "none", act: "", started: "you", delivery: { session_id: "host", text: "", at_ms: T + 10000, went: "sent" } },
    { id: "n2", project: "cue", item_id: "d5", by: "web-lead", sid: "lead", text: "Thanks, land it.", why: "note to host-lead", at: sec(T + 125000), undo: "none", act: "", started: "session", delivery: { session_id: "host", text: "", at_ms: T + 125000, went: "sent" } }];
  const band = (text, at, started) => ({ kind: "lead", from: "cue", to: "cue", item: "d5", text, by: "host-lead", sid: "host", at, lead: "web-lead", lead_sid: "lead", delivered: at + 500, why: "", answered: 0, answer: "", started });
  d.bands = [...(d.bands || []), band("It opens now.", T + 60000, "you"), band("Tests pass.", T + 120000, "session"), band("Landing now.", T + 180000, "session")];
  s("host").thread = [...(s("host").thread || []),
    { role: "agent", text: "Checked.\n\nTO LEAD: #d5 | It opens now.", at_ms: T + 59000 },
    { role: "agent", text: "TO LEAD: #d5 | Tests pass.", at_ms: T + 119000 },
    { role: "agent", text: "TO LEAD: #d5 | Landing now.", at_ms: T + 179000 }];
  s("lead").thread = [
    you,
    { role: "agent", text: "Asking it.\n\nNOTE: #d5 | Does the canvas open now?", at_ms: T + 10000 },
    { role: "you", cue: true, kind: "question", text: relays[0], at_ms: T + 60500 },
    { role: "agent", text: "It works now: the canvas opens on hosted sessions.", at_ms: T + 65000 },
    { role: "you", cue: true, kind: "question", text: relays[1], at_ms: T + 120500 },
    { role: "agent", text: "Good.\n\nNOTE: #d5 | Thanks, land it.", at_ms: T + 125000 },
    { role: "you", cue: true, kind: "question", text: relays[2], at_ms: T + 180500 },
    { role: "agent", text: "Fine, it's landing.", at_ms: T + 185000 },
  ];
}, { T, TITLE, asks, you, relays: [relay("It opens now."), relay("Tests pass."), relay("Landing now.")] });

const SESSION_WORDS = ["Does the canvas open now?", "It opens now.", "Tests pass.", "Thanks, land it.", "Landing now."];

/** Opens the Desk with the chat watched from its first drawing: every text any band or row in the lead's chat ever had. */
async function openWatched(page) {
  await openDesk(page);
  await page.evaluate(() => {
    window.__seen = [];
    const look = () => document.querySelectorAll(".dk-chat .dk-band, .dk-chat .dk-qf, .dk-chat .peer-msg").forEach((b) => window.__seen.push(b.textContent));
    look();
    new MutationObserver(look).observe(document.body, { childList: true, subtree: true, characterData: true });
  });
}

for (const scheme of ["light", "dark"]) {
  test(`the lead's chat shows none of what passed between it and its sessions, only its reply to you (${scheme}) (#1199)`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1500, height: 950 });
    await cue.open("desk");
    await openWatched(page);
    await setUp(cue);
    const chat = page.locator(".dk-chat");
    await expect(chat).toContainText("Ask host-lead whether the canvas opens now");
    await expect(chat).toContainText("Asking it.");
    for (const w of SESSION_WORDS) await expect(chat).not.toContainText(w);
    await expect(chat.locator('.dk-band[data-note-band="1"], .dk-band[data-to-lead], .dk-qf')).toHaveCount(0);
    // Never drawn first and taken away after: nothing of them ever showed.
    expect(await page.evaluate(() => window.__seen)).toEqual([]);
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/lead-chat-${scheme}.png` });
  });
}

test("a turn started by a screenshot alone: the lead's NOTE in it stays out of its chat (#1199)", async ({ page, cue }) => {
  await cue.open("desk");
  await openWatched(page);
  await setUp(cue, null, { role: "you", text: "", images: ["data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII="], at_ms: T });
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("Asking it.");
  for (const w of SESSION_WORDS) await expect(chat).not.toContainText(w);
  expect(await page.evaluate(() => window.__seen)).toEqual([]);
});

test("a session's question on an item waiting for you stays out of the lead's chat too (#1199)", async ({ page, cue }) => {
  await cue.open("desk");
  await setUp(cue, ["Should hosted sessions get the canvas at all?", NOW - 60000]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("Asking it.");
  await expect(chat.locator('.dk-band[data-to-lead="got"]')).toHaveCount(0);
  await expect(chat).not.toContainText("Tests pass.");
});

test("a direct message between the lead and its own session stays out of its chat (#1199)", async ({ page, cue }) => {
  await cue.open("desk");
  await openWatched(page);
  await cue.change((st, { T }) => {
    const lead = st.sessions.find((x) => x.session_id === "lead");
    lead.thread = [
      { role: "you", text: "Check on host-lead", at_ms: T },
      { role: "peer", to: "host-lead", to_sid: "host", text: "Are you stuck?", at_ms: T + 5000 },
      { role: "peer", from: "host-lead", from_sid: "host", text: "No, nearly done.", at_ms: T + 30000 },
      { role: "agent", text: "It's nearly done.", at_ms: T + 40000 },
    ];
  }, { T });
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("Check on host-lead");
  await expect(chat).not.toContainText("Are you stuck?");
  await expect(chat).not.toContainText("No, nearly done.");
  expect(await page.evaluate(() => window.__seen)).toEqual([]);
});

test("Activity still lists every message between the lead and its sessions (#1186)", async ({ page, cue }) => {
  await cue.open("desk");
  await setUp(cue);
  await openDesk(page);
  await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
  const moves = page.locator(".dk-moves");
  await expect(moves.locator('[data-mg="note"]')).toHaveCount(2);
  for (const w of ["It opens now.", "Tests pass.", "Landing now."]) await expect(moves).toContainText(w);
});
