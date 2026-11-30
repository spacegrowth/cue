// A lead's FINDING for another project (#1129): a band in its chat saying where it went, delivered to the one Desk
// that owns it, or held till you give it to a Desk with the buttons on it; the receiving lead's chat shows it as a
// finding that lead decides whether to file.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";


async function withFinding(page, cue, to) {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("desk");
  await openDesk(page);
  const at = NOW - 120_000, words = "Docs link is dead\nsteps: open Help\nevidence: 404";
  await cue.change((st, { at, words, to }) => {
    const site = st.desk.projects.find((p) => p.project === "website");
    site.name = "Docs site";
    site.lead = { sid: "site", name: "site-lead", state: "live" };
    const b = { from: "cue", to, item: null, text: words, by: "web-lead", sid: "lead", at, ask: false, answered: 0, asked: 0, reply: false, kind: "finding", from_desk: "Cue", from_project: "cue", aim: "website" };
    st.desk.projects.find((p) => p.project === "cue").bands = [b];
    if (to) st.desk.projects.find((p) => p.project === to).bands = [b];
    st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "agent", text: "Found one for the site.\n\nFINDING: website | Docs link is dead | steps: open Help | evidence: 404", at_ms: at });
  }, { at, words, to });
  return page.locator(".dk-chat .dk-band", { hasText: "Docs link is dead" });
}

test("a held finding waits in the lead's chat and goes to the Desk you give it to (#1129)", async ({ page, cue }) => {
  const band = await withFinding(page, cue, "");
  await expect(band).toHaveCount(1);
  await expect(band.locator(".dk-band-desk")).toHaveText("Finding for website");
  await expect(band.locator(".dk-band-t")).toContainText("evidence: 404");
  await expect(band.locator(".dk-band-f")).toContainText("Held: no Desk clearly owns website");
  await expect(page.locator(".dk-chat")).not.toContainText("FINDING:");
  await expect(band.locator("[title]")).toHaveCount(0);
  const give = band.locator('[data-desk-finding][data-to="website"]');
  await expect(give).toHaveText("Docs site Desk");
  await expect(band.locator('[data-desk-finding][data-to="cue"]')).toHaveCount(0);
  await give.click();
  await expect(band.locator(".dk-band-desk")).toHaveText("To Docs site Desk");
  await expect(band.locator(".dk-band-f")).toContainText("you gave it");
  await expect(band.locator("[data-desk-finding]")).toHaveCount(0);
});

test("a delivered finding says so (#1129)", async ({ page, cue }) => {
  const band = await withFinding(page, cue, "website");
  await expect(band).toHaveCount(1);
  await expect(band.locator(".dk-band-desk")).toHaveText("To Docs site Desk");
  await expect(band.locator(".dk-band-who")).toHaveText("Finding for website");
  await expect(band.locator(".dk-band-f")).toContainText("Delivered to");
  await expect(band.locator(".dk-band-f")).toContainText("decides whether to file it");
});

test("the receiving lead sees a finding it decides whether to file (#1129)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("desk");
  await openDesk(page);
  const at = NOW - 60_000, words = "Its API drops the last page\nsteps: ask for page 3";
  await cue.change((st, { at, words }) => {
    st.desk.projects.find((p) => p.project === "website").name = "Docs site";
    st.desk.projects.find((p) => p.project === "cue").bands = [{ from: "website", to: "cue", item: null, text: words, by: "site-lead", sid: "site", at, ask: false, answered: 0, asked: 0, reply: false, kind: "finding", from_desk: "Docs site", from_project: "website", aim: "cue" }];
    st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "you", by_cue: true, text: `[From another Desk: Docs site · lead site-lead · finding for cue]\n${words}\n\n(To answer: TELL DESK: Docs site | <your words>. A finding: yours to decide whether to file it, with ITEM:, or to let it go.)`, at_ms: at });
  }, { at, words });
  const band = page.locator('.dk-chat .dk-band[data-band="from"]', { hasText: "drops the last page" });
  await expect(band).toHaveCount(1);
  await expect(band.locator(".dk-band-who")).toHaveText("site-lead · website");
  await expect(band.locator(".dk-band-f")).toContainText("A finding for cue");
  await expect(page.locator(".dk-chat")).not.toContainText("To answer:");
});
