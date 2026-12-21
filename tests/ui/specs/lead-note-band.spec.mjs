// A session's messages with its lead, in its own chat (#1847): both directions show, on the item's page and on the Board.
// Its TO LEAD is the lead's band (the deeper moss, #1824) with the lead's answer under it, even when it wrote it
// answering one of Cue's nudges ("Done?"), whose other replies go to Activity (#1644). The lead's NOTE that answered it
// isn't drawn again; a NOTE that answers nothing of its is a band of its own: "From <lead> → <this session>", the
// item, the lead's words (Cue's own lines after them left out), "<this session> answers it below", its reply under it.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const M = 60 * 1000;
const TITLE = "Hosted sessions can't open the canvas";
const ASKED = "Is the hosted flag fine for now?";
const ANSWER = "Yes, use the hosted flag.";
const NOTE = "Also keep the old flag working for a week.";

/** host (#d5's holder) answers Cue's "Done?" with a TO LEAD; the lead's NOTE answers it; later another NOTE of the
 *  lead's, which answers nothing of its, and host's reply. The hub's band of the TO LEAD, answered. */
const setUp = (cue) => cue.change((st, { at, TITLE, ASKED, ANSWER, NOTE }) => {
  const M = 60 * 1000;
  const s = st.sessions.find((x) => x.session_id === "host");
  const note = (words, t) => ({ role: "you", cue: true, kind: "note", text: `Note from the Desk lead on Desk item #d5 (${TITLE}): ${words}`, at_ms: t });
  s.thread = [...(s.thread || []),
    { role: "you", cue: true, kind: "nudge", text: "Done? Write DONE: #d5, or say what's left.", at_ms: at - 21 * M },
    { role: "agent", text: `Not yet.\n\nTO LEAD: #d5 | ${ASKED}`, at_ms: at - 20 * M, answers: "cue", took: [at - 21 * M] },
    note(ANSWER, at - 10 * M),
    { role: "agent", text: "Thanks, carrying on with the flag.", at_ms: at - 9 * M, answers: "cue", took: [at - 10 * M] },
    { ...note(NOTE, at - 6 * M), text: `Note from the Desk lead on Desk item #d5 (${TITLE}, with the user to check): ${NOTE}\nIf there's more to do on it after all (the user wants more), say NOT DONE: #d5 | <what's left>.` },
    { role: "agent", text: "Kept the old flag for a week.", at_ms: at - 5 * M, answers: "cue", took: [at - 6 * M] },
  ];
  st.desk.projects.find((x) => x.project === "cue").bands = [{ kind: "lead", from: "cue", to: "cue", item: "d5", text: ASKED, by: "host-lead", sid: "host",
    at: at - 20 * M + 1000, lead: "web-lead", lead_sid: "lead", delivered: at - 20 * M + 2000, why: "", answered: at - 10 * M, answer: ANSWER }];
}, { at: NOW, TITLE, ASKED, ANSWER, NOTE });

/** The two bands in a chat (`root`), in order: the TO LEAD band and the second NOTE's band, both the lead's kind. */
async function bothWays(root) {
  const sent = root.locator('.dk-band[data-to-lead="sent"]');
  await expect(sent).toHaveCount(1);
  await expect(sent).toHaveClass(/\bdk-band-lead\b/);
  await expect(sent.locator(".dk-band-t").first()).toHaveText(ASKED);
  await expect(sent.locator(".dk-band-re")).toContainText("web-lead replied");
  await expect(sent.locator(".dk-band-re")).toContainText(ANSWER);
  const got = root.locator('.dk-band[data-lead-note="got"]');
  await expect(got).toHaveCount(1);
  await expect(got).toHaveClass(/\bdk-band-lead\b/);
  await expect(got.locator(".dk-band-desk")).toHaveText("From web-lead");
  await expect(got.locator(".dk-band-to")).toContainText("host-lead");
  await expect(got.locator(".dk-band-sub")).toHaveText(`#d5 ${TITLE}`);
  await expect(got.locator(".dk-band-t").first()).toHaveText(NOTE);
  await expect(got.locator(".dk-band-st")).toHaveText("host-lead answers it below");
  // The NOTE that answered the TO LEAD shows once, under its band; Cue's line on NOT DONE is never the lead's words.
  expect((await root.innerText()).split(ANSWER).length - 1).toBe(1);
  await expect(root).not.toContainText("NOT DONE");
  await expect(root).not.toContainText("Note from the Desk lead");
  await expect(root).not.toContainText("TO LEAD");
  // Its replies stay, the last one under the NOTE's band.
  for (const w of ["Not yet.", "Thanks, carrying on with the flag.", "Kept the old flag for a week."]) await expect(root).toContainText(w);
  const order = await root.evaluate((c, w) => { const t = c.innerText; return [t.indexOf(w[0]), t.indexOf(w[1]), t.indexOf(w[2])]; }, [ASKED, NOTE, "Kept the old flag"]);
  expect(order[0]).toBeLessThan(order[1]);
  expect(order[1]).toBeLessThan(order[2]);
}

for (const scheme of ["light", "dark"]) {
  test(`a session's TO LEAD and the lead's NOTE both show in its chat on the item's page as the lead's bands (${scheme}) (#1847)`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1500, height: 1100 });
    await cue.open("desk", { frozen: true });
    await setUp(cue);
    await openDesk(page);
    await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
    const chat = page.locator('.dk-right [data-desk-chat="host"]');
    await bothWays(chat);
    // The lead's kind: filled, no edge stripe, the same fill both ways.
    const look = (b) => b.evaluate((e) => { const c = getComputedStyle(e); return { bg: c.backgroundColor, left: c.borderLeftWidth }; });
    const a = await look(chat.locator('.dk-band[data-to-lead="sent"]')), b = await look(chat.locator('.dk-band[data-lead-note="got"]'));
    expect(a.bg).not.toBe("rgba(0, 0, 0, 0)");
    expect(b.bg).toBe(a.bg);
    expect(b.left).toBe("0px");
    await expect(chat.locator('.dk-band[data-lead-note="got"] .dk-band-open')).toHaveText("Open its chat");
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/lead-note-band-${scheme}.png` });
  });
}

test("the session's own chat off the Desk shows both directions the same way (#1847)", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await setUp(cue);
  await page.evaluate(() => { const d = document.createElement("div"); d.id = "zz-board-chat"; d.innerHTML = chatHtml(null, sessionOf("host"), "claude", false, null); document.body.append(d); });
  await bothWays(page.locator("#zz-board-chat"));
  // Not also Cue's quiet "Lead's note" line.
  await expect(page.locator("#zz-board-chat")).not.toContainText("Lead's note");
});
