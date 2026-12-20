// Questions between two items' sessions (#1824, option A of the plan: bands in each chat; colours from #1823 option A).
// A band to or from a Desk's lead (a TO LEAD, a message with the lead) is the deeper moss with the filled tile; a band
// between two sessions (a message straight, an ASK ITEM) is the grey one with an outlined tile.
// The asker's chat: its ASK ITEM line is the band "To #<item> <holder>", the question, the answer under it, "Round N of
// 3" and how it went (Sending…, Waiting for the machine, Delivered, Answered, Sent to you, Sent to the lead); the
// answer Cue passes back is not drawn again. The answerer's chat: Cue's message is the band "From #<item> <name> →
// <this session>" (Cue's line on how to answer left out), its own REPLY ITEM under it, never as text. A thread that
// ended has a thin closing line after its last band: "Done · N rounds · the lead was told".
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const M = 60 * 1000;
const Q1 = "Which word will the send state carry while it retries?";
const A1 = "`retrying`, with a try count.";
const Q2 = "Does the count start at 1?";
const A2 = "Yes, 1 of 3.";
const Q3 = "Is the focus fix in main yet?";
const HINT = "(Answer with REPLY ITEM: #d5 | <your words>, or CHOICE: #d5 | <the question> if it isn't yours to settle.)";

/** host (#d5) asks search-centre (#d3, its own session "srch") two rounds, and focus-fix (#d1) one; a TO LEAD too, and a
 *  message straight from search-centre. The hub's bands for each. */
const setUp = (cue) => cue.change((st, { at, Q1, A1, Q2, A2, Q3, HINT }) => {
  const M = 60 * 1000;
  const host = st.sessions.find((x) => x.session_id === "host");
  st.sessions.push({ ...host, session_id: "srch", name: "search-centre", thread: [] });
  const d = st.desk.projects.find((x) => x.project === "cue");
  d.items.find((i) => i.id === "d3").holder = { kind: "session", sid: "srch", name: "search-centre" };
  host.thread = [...(host.thread || []).slice(0, -3),
    { role: "agent", text: "The Cancel button is in.\n\nTO LEAD: #d5 | #d3's retry lands before I wire the words, right?", at_ms: at - 30 * M },
    { role: "agent", text: `Checking the send state first.\n\nASK ITEM: #d3 | ${Q1}`, at_ms: at - 20 * M },
    { role: "you", cue: true, text: `[Reply from #d3 search-centre · to your question on #d5 · round 1 of 3]\n${A1}`, at_ms: at - 18 * M },
    { role: "agent", text: `ASK ITEM: #d3 | ${Q2}`, at_ms: at - 16 * M },
    { role: "peer", from: "search-centre", from_sid: "srch", project: "cue", text: "Heads-up: the retry lands in 20 minutes.", at_ms: at - 12 * M },
    { role: "agent", text: `Thanks.\n\nASK ITEM: #d1 | ${Q3}`, at_ms: at - 5 * M },
    // Cue's word that a question went to the lead (peer_hub.rs): known by its header, not drawn as text.
    { role: "you", cue: true, text: "[Question to #d7 · went to the lead]\n#d7's machine stayed away 30 minutes: your question went to the lead.", at_ms: at - 2 * M },
  ];
  const srch = st.sessions.find((x) => x.session_id === "srch");
  srch.thread = [
    { role: "you", cue: true, text: `[From #d5 host-lead · question for #d3 · round 1 of 3]\n${Q1}\n\n${HINT}`, at_ms: at - 19 * M },
    { role: "agent", text: `Looked it up.\n\nREPLY ITEM: #d5 | ${A1}`, at_ms: at - 18 * M },
    { role: "you", cue: true, text: `[From #d5 host-lead · question for #d3 · round 2 of 3]\n${Q2}\n\n${HINT}`, at_ms: at - 15 * M },
    { role: "agent", text: `REPLY ITEM: #d5 | ${A2} | done`, at_ms: at - 14 * M },
    // The asker's closing words (REPLY ITEM … | done from #d5): known by its header, not drawn as text.
    { role: "you", cue: true, text: "[Reply from #d5 host-lead · thread closed]\nThanks, that settles it.", at_ms: at - 13 * M },
  ];
  const peer = { kind: "peer", from: "cue", to: "cue", item: "d5", to_item: "d3", by: "host-lead", sid: "host", to_name: "search-centre", to_sid: "srch", thread: "t1", why: "" };
  d.bands = [
    { kind: "lead", from: "cue", to: "cue", item: "d5", text: "#d3's retry lands before I wire the words, right?", by: "host-lead", sid: "host",
      at: at - 30 * M + 1000, lead: "web-lead", lead_sid: "lead", delivered: at - 30 * M + 2000, why: "", answered: at - 28 * M, answer: "Yes, in about 20 minutes." },
    { ...peer, text: Q1, round: 1, state: "answered", at: at - 20 * M + 500, delivered: at - 19 * M, answered: at - 18 * M, answer: A1 },
    { ...peer, text: Q2, round: 2, state: "done", at: at - 16 * M + 500, delivered: at - 15 * M, answered: at - 14 * M, answer: A2 },
    { ...peer, to_item: "d1", to_name: "focus-fix", to_sid: "id-focus", thread: "t2", text: Q3, round: 1, state: "machine_away", at: at - 5 * M + 500, delivered: 0, answered: 0, answer: "" },
  ];
}, { at: NOW, Q1, A1, Q2, A2, Q3, HINT });

const bg = (loc) => loc.evaluate((e) => getComputedStyle(e).backgroundColor);

for (const scheme of ["light", "dark"]) {
  test(`questions between two items' sessions are grey bands, rounds and states, a closing line; bands with the lead are the deeper moss (${scheme}) (#1824)`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1500, height: 1100 });
    await cue.open("desk", { frozen: true });
    await setUp(cue);
    await openDesk(page);

    // The asker's item chat.
    await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
    const chat = page.locator('.dk-right [data-desk-chat="host"]');
    const asks = chat.locator('.ask-band[data-ask="sent"]');
    await expect(asks).toHaveCount(3);

    // Colours: the TO LEAD band is the lead's kind, the asks and the message straight the grey kind; different fills.
    const lead = chat.locator('.dk-band[data-to-lead="sent"]');
    await expect(lead).toHaveCount(1);
    await expect(lead).toHaveClass(/\bdk-band-lead\b/);
    const straight = chat.locator('.peer-band[data-peer="got"]');
    await expect(straight).toHaveCount(1);
    await expect(straight).toHaveClass(/\bdk-band-peer\b/);
    for (const b of [asks.first(), straight]) {
      await expect(b).toHaveClass(/\bdk-band-peer\b/);
      expect(await bg(b)).not.toBe(await bg(lead));
      expect(await bg(b)).not.toBe("rgba(0, 0, 0, 0)");
      const tile = await b.locator(".dk-band-tile").evaluate((e) => { const c = getComputedStyle(e); return { bg: c.backgroundColor, ring: c.boxShadow }; });
      expect(tile.bg).toBe("rgba(0, 0, 0, 0)");
      expect(tile.ring).toContain("inset");
      expect(tile.ring).toContain("1.5px");
    }
    const leadTile = await lead.locator(".dk-band-tile").evaluate((e) => getComputedStyle(e).backgroundColor);
    expect(leadTile).not.toBe("rgba(0, 0, 0, 0)");
    const peerBg = await bg(asks.first());
    expect(await bg(straight)).toBe(peerBg);
    // No edge stripe on either kind.
    for (const b of [lead, asks.first()]) expect(await b.evaluate((e) => getComputedStyle(e).borderLeftWidth)).toBe("0px");

    // Round 1: answered, the answer under it.
    const r1 = asks.nth(0);
    await expect(r1.locator(".dk-band-desk")).toHaveText("To #d3 search-centre");
    await expect(r1.locator(".dk-band-sub")).toHaveText("Search stays centred in the header");
    await expect(r1.locator(".dk-band-t").first()).toHaveText(Q1);
    await expect(r1.locator(".dk-band-re-h")).toHaveText("search-centre replied");
    await expect(r1.locator(".dk-band-re .dk-band-t")).toHaveText("retrying, with a try count.");
    await expect(r1.locator(".dk-band-round")).toHaveText("Round 1 of 3");
    await expect(r1.locator(".dk-band-ok")).toHaveText("Answered · 18m ago");
    await expect(r1.locator(".dk-band-open")).toHaveText("Open its chat");
    // Round 2: the thread's end, and the closing line right after it (only after the last band).
    const r2 = asks.nth(1);
    await expect(r2.locator(".dk-band-round")).toHaveText("Round 2 of 3");
    await expect(r2.locator(".dk-band-re .dk-band-t")).toHaveText(A2);
    const end = chat.locator(".dk-ask-end");
    await expect(end).toHaveCount(1);
    await expect(end).toHaveText("Done · 2 rounds · the lead was told");
    expect(await r2.evaluate((e) => e.nextElementSibling?.classList.contains("dk-ask-end"))).toBe(true);
    // The other thread: its machine away.
    const r3 = asks.nth(2);
    await expect(r3.locator(".dk-band-desk")).toHaveText("To #d1 focus-fix");
    await expect(r3.locator(".dk-band-f")).toContainText("Round 1 of 3");
    await expect(r3.locator(".dk-band-st")).toHaveText("Waiting for the machine · 5m ago");
    await expect(r3.locator(".dk-band-open")).toHaveCount(0);

    // None of the lines as written, nor the answer Cue passed back as a message.
    for (const w of ["ASK ITEM", "REPLY ITEM", "[Reply from", "[Question to", "went to the lead]"]) await expect(chat).not.toContainText(w);
    const outside = await chat.evaluate((c) => { const y = c.cloneNode(true); y.querySelectorAll(".dk-band").forEach((z) => z.remove()); return y.textContent; });
    expect(outside).not.toContain(Q1);
    expect(outside).not.toContain("with a try count");
    await expect(chat.locator("[title]")).toHaveCount(0);
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/peer-ask-asker-${scheme}.png` });

    // Each state in words, on the open thread.
    const states = [["sending", "Sending…"], ["delivered", "Delivered · 4m ago"], ["choice", "Sent to you"], ["to_lead", "Sent to the lead"]];
    for (const [stName, words] of states) {
      await cue.change((st, { stName, at }) => {
        const b = st.desk.projects.find((x) => x.project === "cue").bands.find((x) => x.thread === "t2");
        Object.assign(b, { state: stName, delivered: stName === "sending" ? 0 : at - 4 * 60 * 1000 });
      }, { stName, at: NOW });
      const b = chat.locator('.ask-band[data-ask="sent"]').nth(2);
      await expect(b).toHaveAttribute("data-state", stName);
      await expect(b.locator(".dk-band-f")).toContainText(words);
      // A thread that went to you or the lead ended: its own closing line.
      await expect(chat.locator(".dk-ask-end")).toHaveCount(stName === "choice" || stName === "to_lead" ? 2 : 1);
      // Where it went, not "the lead was told" (that's for a settled one, the lead's Activity line).
      if (stName === "choice") await expect(chat.locator(".dk-ask-end").nth(1)).toHaveText("Done · 1 round · sent to you");
    }
    await expect(chat.locator(".dk-ask-end").nth(1)).toHaveText("Done · 1 round · went to the lead");
    // A CHOICE: its question for you under the band (the hub's `answer`), then your answer once you gave it.
    await cue.change((st) => {
      const b = st.desk.projects.find((x) => x.project === "cue").bands.find((x) => x.thread === "t2");
      Object.assign(b, { state: "choice", answer: "Keep focus in the box, or move on?", user_answer: "Keep focus in the box." });
    });
    const choice = chat.locator('.ask-band[data-ask="sent"]').nth(2);
    await expect(choice.locator(".dk-band-re-h")).toHaveText(["focus-fix asked you", "You answered"]);
    await expect(choice.locator(".dk-band-re .dk-band-t")).toHaveText(["Keep focus in the box, or move on?", "Keep focus in the box."]);

    // The answerer's item chat.
    await page.locator('.dkn-items [data-desk-item="d3"]').first().click();
    const theirs = page.locator('.dk-right [data-desk-chat="srch"]');
    const got = theirs.locator('.ask-band[data-ask="got"]');
    await expect(got).toHaveCount(2);
    await expect(got.nth(0)).toHaveClass(/\bdk-band-peer\b/);
    expect(await bg(got.nth(0))).toBe(peerBg);
    await expect(got.nth(0).locator(".dk-band-desk")).toHaveText("From #d5 host-lead");
    await expect(got.nth(0).locator(".dk-band-to")).toHaveText("→ search-centre");
    await expect(got.nth(0).locator(".dk-band-t").first()).toHaveText(Q1);
    await expect(got.nth(0).locator(".dk-band-re-h")).toHaveText("search-centre replied");
    await expect(got.nth(0).locator(".dk-band-re .dk-band-t")).toHaveText("retrying, with a try count.");
    await expect(got.nth(0).locator(".dk-band-round")).toHaveText("Round 1 of 3");
    await expect(got.nth(0).locator(".dk-band-open")).toHaveText("Open its chat");
    await expect(got.nth(1).locator(".dk-band-round")).toHaveText("Round 2 of 3");
    await expect(theirs.locator(".dk-ask-end")).toHaveText("Done · 2 rounds · the lead was told");
    // Cue's hint, the REPLY ITEM lines and the answers aren't drawn as text.
    for (const w of ["REPLY ITEM", "Answer with", "[From #d5", "thread closed", "that settles it"]) await expect(theirs).not.toContainText(w);
    const theirText = await theirs.evaluate((c) => { const y = c.cloneNode(true); y.querySelectorAll(".dk-band").forEach((z) => z.remove()); return y.textContent; });
    expect(theirText).not.toContain(A2);
    expect(theirText).not.toContain("with a try count");
    await expect(theirs.locator("[title]")).toHaveCount(0);
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/peer-ask-answerer-${scheme}.png` });
  });
}
