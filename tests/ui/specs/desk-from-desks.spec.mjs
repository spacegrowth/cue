// A message from another Desk is a band in the chat it belongs to (#1123): a note on an item, in that item's chat at
// the time it came (on the page of an item no session has, under what it was added with); another Desk's lead's
// TELL, in the lead's chat (desk-peer-band.spec.mjs). Each names the sender's Desk, who sent it and its project.
// Nothing about them over Items.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const note = (item, at, text) => ({ from: "website", to: "cue", item, text, by: "site-1026", sid: "site", at, ask: false, answered: 0, asked: 0, reply: false, kind: "note", from_desk: "Docs site", from_project: "website" });

async function withNotes(page, cue) {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, { list }) => {
    st.desk.projects.find((p) => p.project === "website").name = "Docs site";
    st.desk.projects.find((p) => p.project === "cue").bands = list;
  }, { list: [note("d5", NOW - 3 * 86_400_000, "Please pass this design note on: colour dots for Desks."), note("d6", NOW - 60_000, "Unrelated to this item: route it to the right Desk.")] });
}

/** The band's look: tinted, not its surround; no edge stripe; no hover text. */
async function tinted(b) {
  const css = await b.evaluate((e) => { const c = getComputedStyle(e); let p = e.parentElement; while (p && getComputedStyle(p).backgroundColor === "rgba(0, 0, 0, 0)") p = p.parentElement; return [c.borderLeftWidth, c.backgroundColor, p ? getComputedStyle(p).backgroundColor : ""]; });
  expect(css[0]).toBe("0px");
  expect(css[1]).not.toBe(css[2]);
  await expect(b.locator("[title]")).toHaveCount(0);
}

for (const scheme of ["light", "dark"]) {
  test(`a note on an item from another Desk is a band in that item's chat, naming its Desk, sender and project (${scheme}) (#1123)`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await withNotes(page, cue);
    // Not over Items.
    await expect(page.locator(".dkn-items .dk-band")).toHaveCount(0);
    await expect(page.locator(".dkn-items")).not.toContainText("colour dots");
    // In the chat of the item it's on (its holder's chat), and only that one.
    await page.evaluate(() => deskShow({ kind: "item", id: "d5" }));
    const band = page.locator(".dk-chat .dk-band", { hasText: "colour dots for Desks" });
    await expect(band).toHaveCount(1);
    await expect(band.locator(".dk-band-desk")).toHaveText("Docs site Desk");
    await expect(band.locator(".dk-band-who")).toHaveText("site-1026 · website");
    await expect(band.locator(".dk-band-to")).toHaveText(/^→ #d5 Hosted sessions/);
    await expect(band.locator(".dk-band-age")).toHaveText("3d");
    await expect(band.locator(".dk-band-f")).toContainText("A note on #d5");
    await expect(page.locator(".dk-chat")).not.toContainText("route it to the right Desk");
    await tinted(band);
  });
}

test("a note on an item no session has shows on its page, under From another Desk (#1123)", async ({ page, cue }) => {
  await withNotes(page, cue);
  await page.evaluate(() => deskShow({ kind: "item", id: "d6" }));
  const sec = page.locator(".dkn-ibare .dkn-inotes");
  await expect(sec.locator(".dk-band")).toHaveCount(1);
  await expect(sec).toContainText("Unrelated to this item: route it to the right Desk.");
  await expect(sec.locator(".dk-band-who")).toHaveText("site-1026 · website");
  await expect(sec.locator(".dk-band-to")).toHaveText(/^→ #d6 /);
  await expect(page.locator(".dkn-ibare")).not.toContainText("colour dots");
});

test("another Desk's lead's TELL in the lead's chat names its project too (#1123)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("desk");
  await openDesk(page);
  const at = NOW - 120_000, words = "Can your work wait 30 min?";
  await cue.change((st, { at, words }) => {
    st.desk.projects.find((p) => p.project === "website").name = "Docs site";
    st.desk.projects.find((p) => p.project === "cue").bands = [{ from: "website", to: "cue", item: null, text: words, by: "site-lead", sid: "site", at, ask: true, answered: 0, asked: 0, reply: false, kind: "", from_desk: "Docs site", from_project: "website" }];
    st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "you", by_cue: true, text: `[From another Desk: Docs site · lead site-lead]\n${words}\n\n(To answer: TELL DESK: Docs site | <your words>.)`, at_ms: at });
  }, { at, words });
  const band = page.locator('.dk-chat .dk-band[data-band="from"]', { hasText: words });
  await expect(band).toHaveCount(1);
  await expect(band.locator(".dk-band-who")).toHaveText("site-lead · website");
  await expect(band.locator(".dk-band-to")).toHaveText("→ web-lead");
  await expect(page.locator(".dkn-items .dk-band")).toHaveCount(0);
});
