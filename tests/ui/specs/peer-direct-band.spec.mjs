// A message one session sends another straight (#1171: Claude Code's SendMessage, its <cross-session-message
// from-name=…>, as the hub notes it, role "peer"): #1143's band across the chat, tinted, "From <sender> → <this
// session>", the words, "<this session> answers it below", and the answer under it as the chat's own reply, never a
// separate card, never moved to Activity. The same in a session's chat, an item's chat and the Desk lead's chat.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const WORDS = "All of this is filed already: #d5 stays yours, nothing new to add.";
const ANSWER = "Understood, carrying on with #d5.";

/** The band's look: tinted (not what's under it), no edge stripe, across the chat's width. */
async function isBand(b) {
  const look = await b.evaluate((e) => {
    const c = getComputedStyle(e); let p = e.parentElement;
    while (p && getComputedStyle(p).backgroundColor === "rgba(0, 0, 0, 0)") p = p.parentElement;
    return { left: c.borderLeftWidth, bg: c.backgroundColor, under: p ? getComputedStyle(p).backgroundColor : "", wide: e.getBoundingClientRect().width >= e.parentElement.getBoundingClientRect().width };
  });
  expect(look.left).toBe("0px");
  expect(look.bg).not.toBe("rgba(0, 0, 0, 0)");
  expect(look.bg).not.toBe(look.under);
  expect(look.wide).toBe(true);
}

/** Session `to` got WORDS straight from session `from` (as the hub notes it: who by name, and its id), then answered. */
const told = (cue, to, from, fromName) => cue.change((st, { to, from, fromName, words, answer, at }) => {
  const s = st.sessions.find((x) => x.session_id === to);
  s.thread = [...(s.thread || []), { role: "peer", from: fromName, from_sid: from, text: words, at_ms: at }, { role: "agent", text: answer, at_ms: at + 30000 }];
}, { to, from, fromName, words: WORDS, answer: ANSWER, at: NOW - 3 * 60 * 1000 });

async function checkBand(page, chat, fromName, toName) {
  const b = chat.locator('.peer-band[data-peer="got"]', { hasText: WORDS });
  await expect(b).toHaveCount(1);
  await expect(b.locator(".dk-band-tile svg")).toHaveCount(1);
  await expect(b.locator(".dk-band-desk")).toHaveText(`From ${fromName}`);
  await expect(b.locator(".dk-band-to")).toHaveText(`→ ${toName}`);
  await expect(b.locator(".dk-band-t")).toHaveText(WORDS);
  await expect(b.locator(".dk-band-st")).toHaveText(`${toName} answers it below; you don't need to.`);
  await expect(b.locator(".dk-band-open")).toHaveText("Open its chat");
  await isBand(b);
  // No old card for it, and no hover text.
  await expect(chat.locator(".peer-msg")).toHaveCount(0);
  await expect(b.locator("[title]")).toHaveCount(0);
  // Its answer under it, in the chat.
  const after = await b.evaluate((e, answer) => {
    const all = [...e.closest(".dk-chat, [data-desk-chat], .active-pane").querySelectorAll("*")];
    const at = all.indexOf(e);
    return all.slice(at + 1).some((x) => x.classList.contains("cv-agent") && x.textContent.includes(answer));
  }, ANSWER);
  expect(after).toBe(true);
  return b;
}

for (const scheme of ["light", "dark"]) {
  test(`a message the Desk lead sent a session straight is the band, its answer under it, in the session's and the item's chat (${scheme}) (#1171)`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1500, height: 950 });
    await cue.open("desk");
    await told(cue, "host", "lead", "web-lead");
    await openDesk(page);
    const [lead, host] = await page.evaluate(() => [nameOf("lead", sessionOf("lead").project), nameOf("host", sessionOf("host").project)]);

    // The item the session holds: its chat.
    await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
    const item = page.locator('.dk-right [data-desk-chat="host"]');
    await checkBand(page, item, lead, host);
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/peer-direct-band-item-${scheme}.png` });

    // The session's own chat.
    await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
    const own = page.locator('.dk-right [data-desk-chat="host"]');
    await checkBand(page, own, lead, host);
  });

  test(`a message a session of the Desk sent its lead straight is the band in the lead's chat, the lead's answer under it, not Activity's (${scheme}) (#1171)`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1500, height: 950 });
    await cue.open("desk");
    await told(cue, "lead", "host", "host-lead");
    await openDesk(page);
    const [lead, host] = await page.evaluate(() => [nameOf("lead", sessionOf("lead").project), nameOf("host", sessionOf("host").project)]);
    const chat = page.locator(".dk-chat");
    // #1186: a message from a session nobody asked for folds into one line under the lead's reply before it; opened, it's the band.
    await chat.locator(".dk-qf-h").click();
    await checkBand(page, chat, host, lead);
    await expect(chat).toContainText(ANSWER);
    if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/peer-direct-band-lead-${scheme}.png` });
    // Not in Activity too.
    await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
    await expect(page.locator(".dk-moves .peer-band")).toHaveCount(0);
  });
}
