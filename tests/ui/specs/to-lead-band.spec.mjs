// A session's TO LEAD line, and Cue passing it on (#1172): both chats show the band (#1143, #1171), so nobody sends it
// again. The session that wrote it: "To <the lead it reached>", the item, all its lines (none of them again under it),
// and how it went from the hub's band of it (Sending…, Delivered to <lead>, Answered by <lead> with the answer).
// The lead: "From <session> → <lead>", the item, the words, "Delivered · <lead> answers it below", its answer under it
// in the chat, not in Activity. After a lead hand-off the band names the lead it reached, never the one before.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const WORDS = "first line\nsecond line\n- third";
const ANSWER = "Use the hosted canvas flag for now.";
const LEAD_REPLY = "Thanks, I'll take it from here.";
const TITLE = "Hosted sessions can't open the canvas";
const AT = NOW - 5 * 60 * 1000;

/** The holder's reply with its TO LEAD (three lines), and the hub's band of it (`band`: its fields over the defaults, or
 *  null for none yet). */
const wrote = (cue, band) => cue.change((st, { band, words, at }) => {
  const s = st.sessions.find((x) => x.session_id === "host");
  s.thread = [...(s.thread || []), { role: "agent", text: `Looked into it.\n\nTO LEAD: #d5 | ${words.split("\n").join("\n")}`, at_ms: at }];
  const d = st.desk.projects.find((x) => x.project === "cue");
  if (band) d.bands = [...(d.bands || []), { kind: "lead", from: "cue", to: "cue", item: "d5", text: words, by: "host-lead", sid: "host", at: at + 1000,
    lead: "", lead_sid: "", delivered: 0, why: "", answered: 0, answer: "", ...band }];
}, { band, words: WORDS, at: AT });

/** The band's look: tinted, no edge stripe, across what holds it. */
async function isBand(b) {
  const look = await b.evaluate((e) => {
    const c = getComputedStyle(e);
    return { left: c.borderLeftWidth, bg: c.backgroundColor, wide: e.getBoundingClientRect().width >= e.parentElement.getBoundingClientRect().width - 1 };
  });
  expect(look.left).toBe("0px");
  expect(look.bg).not.toBe("rgba(0, 0, 0, 0)");
  expect(look.wide).toBe(true);
}

/** The holder's chat (its item's page): the one out band, all three lines in it, none of them under it. */
async function sentBand(page) {
  const chat = page.locator('.dk-right [data-desk-chat="host"]');
  if (!(await chat.count())) await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const b = chat.locator('.dk-band.out[data-to-lead="sent"]');
  await expect(b).toHaveCount(1);
  await expect(b.locator(".dk-band-t").first()).toContainText("first line");
  await expect(b.locator(".dk-band-t").first()).toContainText("second line");
  await expect(b.locator(".dk-band-t li")).toHaveText("third");
  await expect(b.locator(".dk-band-sub")).toHaveText(`#d5 ${TITLE}`);
  // Not again as the reply's own words.
  const outside = await chat.evaluate((c) => [...c.querySelectorAll(".cv-text")].map((x) => { const y = x.cloneNode(true); y.querySelectorAll(".dk-band").forEach((z) => z.remove()); return y.textContent; }).join("\n"));
  expect(outside).not.toContain("second line");
  expect(outside).not.toContain("third");
  expect(outside).not.toContain("TO LEAD");
  await expect(chat).not.toContainText("To the lead:");
  await isBand(b);
  return b;
}

for (const scheme of ["light", "dark"]) {
  test(`a session's TO LEAD is the out band in its chat: Sending…, Delivered to the lead, Answered by it with the answer (${scheme}) (#1172)`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1500, height: 950 });
    await cue.open("desk");
    await wrote(cue, null);
    await openDesk(page);
    const lead = await page.evaluate(() => deskLeadName(deskOf("cue")));
    let b = await sentBand(page);
    await expect(b.locator(".dk-band-desk")).toHaveText(`To ${lead}`);
    await expect(b.locator(".dk-band-f")).toContainText("Sending…");

    await cue.change((st, { at }) => {
      st.desk.projects.find((x) => x.project === "cue").bands = [{ kind: "lead", from: "cue", to: "cue", item: "d5", text: "first line\nsecond line\n- third", by: "host-lead", sid: "host", at: at + 1000,
        lead: "web-lead", lead_sid: "lead", delivered: at + 2000, why: "", answered: 0, answer: "" }];
    }, { at: AT });
    b = await sentBand(page);
    await expect(b.locator(".dk-band-desk")).toHaveText("To web-lead");
    await expect(b.locator(".dk-band-ok")).toContainText("Delivered to web-lead");
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/to-lead-sent-${scheme}.png` });

    await cue.change((st, { at, answer }) => {
      Object.assign(st.desk.projects.find((x) => x.project === "cue").bands[0], { answered: at + 60000, answer });
    }, { at: AT, answer: ANSWER });
    b = await sentBand(page);
    await expect(b.locator(".dk-band-ok")).toContainText("Answered by web-lead");
    await expect(b.locator(".dk-band-re")).toContainText("web-lead replied");
    await expect(b.locator(".dk-band-re")).toContainText(ANSWER);

    await cue.change((st) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").bands[0], { answered: 0, answer: "", delivered: 0, why: "the lead isn't running" }); });
    b = await sentBand(page);
    await expect(b.locator(".dk-band-fail")).toHaveText("Didn't reach the lead: the lead isn't running");
  });

  test(`Cue passing a TO LEAD on is the band in the lead's chat, its answer under it, not Activity's (${scheme}) (#1172)`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1500, height: 950 });
    await cue.open("desk");
    await wrote(cue, { lead: "web-lead", lead_sid: "lead", delivered: AT + 2000 });
    await cue.change((st, { words, at, reply, title }) => {
      const s = st.sessions.find((x) => x.session_id === "lead");
      s.thread = [...(s.thread || []), { role: "you", cue: true, text: `From host-lead on #d5 (${title}):\n${words}\nAnswer it with NOTE: #d5 | <your words>.`, at_ms: at + 2000 },
        { role: "agent", text: reply, at_ms: at + 30000 }];
    }, { words: WORDS, at: AT, reply: LEAD_REPLY, title: TITLE });
    await openDesk(page);
    const chat = page.locator(".dk-chat");
    // #1186: a message from a session nobody asked for folds into one line under the lead's reply before it; opened, it's the band.
    await chat.locator(".dk-qf-h").click();
    const b = chat.locator('.dk-band[data-to-lead="got"]');
    await expect(b).toHaveCount(1);
    await expect(b.locator(".dk-band-desk")).toHaveText("From host-lead");
    await expect(b.locator(".dk-band-to")).toHaveText("→ web-lead");
    await expect(b.locator(".dk-band-sub")).toHaveText(`#d5 ${TITLE}`);
    await expect(b.locator(".dk-band-t")).toContainText("second line");
    await expect(b.locator(".dk-band-t li")).toHaveText("third");
    await expect(b.locator(".dk-band-st")).toHaveText("Delivered · web-lead answers it below; you don't need to.");
    await expect(chat).not.toContainText("Answer it with NOTE");
    await expect(chat.locator('[data-mg="from"]')).toHaveCount(0);
    await isBand(b);
    const after = await b.evaluate((e, reply) => {
      const all = [...e.closest(".dk-chat").querySelectorAll("*")], at = all.indexOf(e);
      return all.slice(at + 1).some((x) => x.classList.contains("cv-agent") && x.textContent.includes(reply));
    }, LEAD_REPLY);
    expect(after).toBe(true);
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/to-lead-got-${scheme}.png` });
    await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
    await expect(page.locator('.dk-moves [data-mg="from"]')).toHaveCount(0);
    await expect(page.locator('.dk-moves [data-to-lead="got"]')).toHaveCount(0);
  });
}

test("after a lead hand-off the TO LEAD band names the lead it reached, never the one before (#1172)", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const old = st.sessions.find((x) => x.session_id === "lead");
    st.sessions.push({ ...old, session_id: "lead2", name: "web-lead-2", thread: [] });
    st.desk.projects.find((x) => x.project === "cue").lead = { sid: "lead2", name: "web-lead-2", state: "live" };
  });
  await wrote(cue, { lead: "web-lead-2", lead_sid: "lead2", delivered: AT + 2000 });
  await openDesk(page);
  const b = await sentBand(page);
  await expect(b.locator(".dk-band-desk")).toHaveText("To web-lead-2");
  await expect(b.locator(".dk-band-ok")).toContainText("Delivered to web-lead-2");
  await expect(b).not.toContainText(/web-lead(?!-2)/);
});
