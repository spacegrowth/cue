// The lead's chat shows only what passed between it and its sessions because you asked (#1186): the lead's NOTE in a
// turn of yours is a band "To <holder>", and the holder's answer to it (Cue marks its TO LEAD band started "you") is a
// band too. What the sessions said on their own, and the lead's replies and notes to them, fold into one quiet line
// under the lead's reply before them, "3 messages with sessions", which opens to show them in place. A session's
// question on an item waiting for you shows in full. Activity still lists every message.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const TITLE = "Hosted sessions can't open the canvas";
const T = NOW - 20 * 60 * 1000;
const relay = (words) => `From host-lead on #d5 (${TITLE}):\n${words}\nAnswer it with NOTE: #d5 | <your words>.`;

/** The lead's chat with a turn of yours (a NOTE to the holder and its answer), then three routine messages: the holder's
 *  two TO LEADs nobody asked for and the lead's NOTE answering the first. `asks`: the item's question waiting for you. */
const setUp = (cue, asks = null) => cue.change((st, { T, TITLE, asks, relays }) => {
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
    { role: "you", text: "Ask host-lead whether the canvas opens now", at_ms: T },
    { role: "agent", text: "Asking it.\n\nNOTE: #d5 | Does the canvas open now?", at_ms: T + 10000 },
    { role: "you", cue: true, kind: "question", text: relays[0], at_ms: T + 60500 },
    { role: "agent", text: "It works now: the canvas opens on hosted sessions.", at_ms: T + 65000 },
    { role: "you", cue: true, kind: "question", text: relays[1], at_ms: T + 120500 },
    { role: "agent", text: "Good.\n\nNOTE: #d5 | Thanks, land it.", at_ms: T + 125000 },
    { role: "you", cue: true, kind: "question", text: relays[2], at_ms: T + 180500 },
    { role: "agent", text: "Fine, it's landing.", at_ms: T + 185000 },
  ];
}, { T, TITLE, asks, relays: [relay("It opens now."), relay("Tests pass."), relay("Landing now.")] });

for (const scheme of ["light", "dark"]) {
  test(`what you asked for is bands; the rest is one line under the lead's reply that opens in place (${scheme}) (#1186)`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1500, height: 950 });
    await cue.open("desk");
    await setUp(cue);
    await openDesk(page);
    const chat = page.locator(".dk-chat");
    // Asked: the lead's NOTE in your turn is a band to the holder, and the holder's answer a band in the chat.
    const note = chat.locator('.dk-band[data-note-band="1"]');
    await expect(note).toHaveCount(1);
    await expect(note.locator(".dk-band-desk")).toHaveText("To host-lead");
    await expect(note.locator(".dk-band-t")).toHaveText("Does the canvas open now?");
    await expect(note.locator(".dk-band-ok")).toContainText("Delivered to host-lead");
    const got = chat.locator('.dk-band[data-to-lead="got"]');
    await expect(got).toHaveCount(1);
    await expect(got.locator(".dk-band-t")).toHaveText("It opens now.");
    await expect(chat).toContainText("It works now: the canvas opens on hosted sessions.");
    // Routine: one quiet line, right under the lead's answer to you; nothing of them shows.
    const fold = chat.locator(".dk-qf");
    await expect(fold).toHaveCount(1);
    await expect(fold.locator(".dk-qf-h")).toHaveText("3 messages with sessions");
    await expect(fold.locator(".dk-qf-h")).not.toHaveAttribute("title", /./);
    await expect(chat).not.toContainText("Tests pass.");
    await expect(chat).not.toContainText("Thanks, land it.");
    await expect(chat).not.toContainText("Fine, it's landing.");
    const order = await chat.evaluate((c) => {
      const all = [...c.querySelectorAll(".cv-agent, .dk-qf")];
      return all.map((x) => (x.classList.contains("dk-qf") ? "fold" : x.textContent.includes("It works now") ? "answer" : "other"));
    });
    expect(order.indexOf("fold")).toBe(order.indexOf("answer") + 1);
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/lead-fold-closed-${scheme}.png` });
    // Opened: the sessions' messages and the lead's replies and NOTE to them, in place under the line.
    await fold.locator(".dk-qf-h").click();
    const open = chat.locator(".dk-qf.open .dk-qf-b");
    await expect(open.locator('.dk-band[data-to-lead="got"]')).toHaveCount(2);
    await expect(open).toContainText("Tests pass.");
    await expect(open).toContainText("Landing now.");
    await expect(open.locator('.dk-band[data-note-band="1"] .dk-band-t')).toHaveText("Thanks, land it.");
    await expect(open).toContainText("Fine, it's landing.");
    await expect(chat.locator(".dk-qf-h")).toHaveAttribute("aria-expanded", "true");
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/lead-fold-open-${scheme}.png` });
    // Folded again by the same line.
    await chat.locator(".dk-qf-h").click();
    await expect(chat.locator(".dk-qf.open")).toHaveCount(0);
    await expect(chat).not.toContainText("Tests pass.");
  });
}

test("a session's question on an item waiting for you shows in full, never in the line (#1186)", async ({ page, cue }) => {
  await cue.open("desk");
  await setUp(cue, ["Should hosted sessions get the canvas at all?", NOW - 60000]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".dk-qf")).toHaveCount(0);
  await expect(chat.locator('.dk-band[data-to-lead="got"]')).toHaveCount(3);
  await expect(chat).toContainText("Tests pass.");
  await expect(chat).toContainText("Fine, it's landing.");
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
