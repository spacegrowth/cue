// The Desk specs' shared helpers (desk-*.spec.mjs that were one desk.spec.mjs).
import { deskSessionsSettled, expect } from "./cue.mjs";

/** Items as they read, top to bottom: the card's group heads as "# …" (READY TO CHECK, WORKING, KEPT COPIES…), then
 *  UP NEXT and DONE TODAY (open or folded) on the green; holder heads by name, items by id (desk/c.js deskCList). */
export const listOrder = (page) => page.locator(".dkn-items .dkn-body > :not(.dkn-band), .dkn-items .dkn-body > .dkn-band > .dkn-gh, .dkn-items .dkn-body > .dkn-band > .dkn-bb > :not(.dkn-wl, .dkn-wmore), .dkn-items .dkn-body > .dkn-band > .dkn-bb > .dkn-wl > *, .dkn-items .dkn-dr > .dkn-dh, .dkn-items .dkn-dr > [data-dkn-list] > *").evaluateAll((els) => els.map((el) =>
  el.dataset.deskItem || (el.matches(".dk-holder") ? `# ${el.querySelector(".dk-nm").textContent}` : el.matches(".dkn-gh, .dkn-dh, .dk2b-fold") ? `# ${[...el.childNodes].find((n) => n.nodeType === 3 && n.textContent.trim()).textContent.trim()}` : null)).filter(Boolean));

/** (Items' groups are bands since desk-live: a band's heading, then its rows, Working's capped list inside it.) */
/** Item `id`'s group in Items: the head ("READY TO CHECK", "WORKING", "UP NEXT", "DONE TODAY", …) it sits under, or null. */
export const groupOf = async (page, id) => { const o = await listOrder(page); let g = null; for (const x of o) { if (x.startsWith("# ")) g = x.slice(2); else if (x === String(id)) return g; } return null; };

/** A row's words of where it stands: the sentence under the title on the card's rows (no Now column since #896), the
 *  line under the title in Up next and Done today. */
export const statusOf = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"] :is(.dkn-t > .dkn-fl .dkn-full, .dkn-a2 > span:last-child)`);

/** An Up next or Parked row's own words under its title, past its number ("" when it has none). */
export const lineOf = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"] .dkn-a2`).evaluate((el) => [...el.children].filter((c) => !c.matches(".dkn-id, .mach-dot")).map((c) => c.textContent).join(" ").trim());

/** The grey heading over Up next row `id` (#1760, what its group waits for), or "" for a row in no group. */
export const upHeadOf = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"]`).evaluate((el) => {
  for (let p = el.previousElementSibling; p; p = p.previousElementSibling) if (p.matches(".dkn-qgh")) return p.textContent;
  return "";
});

/** A card row's full line of where it stands (desk/c.js deskCLine, #810, #896): the sentence under its title, on every row. */
export const fullOf = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"] .dkn-full`);

/** " · since <time>" as item `id`'s sentence ends it (desk/b2.js deskB2Status): from when it last changed, in the window's
 *  own clock words, so a sentence can be checked whole. */
export const sinceOf = (page, id) => page.evaluate((id) => { const i = state.desk.projects.flatMap((d) => d.items || []).find((x) => String(x.id) === String(id)); return ` · since ${deskQHm(deskMs(i.updated))}`; }, id);

/** The Desk run by host instead, so "lead" (with its crew) is a session in the list like any other. */
export const crewNotLead = (cue) => cue.change((st) => { st.desk.projects.find((d) => d.project === "cue").lead = { sid: "host", name: "host-lead", state: "live" }; });

/** The animation the app's own styles give `el` (the test page turns every animation off, so not what it computes). */
export const blinkOf = (loc) => loc.evaluate((el) => [...document.styleSheets].flatMap((sh) => { try { return [...sh.cssRules]; } catch { return []; } })
  .filter((r) => r.selectorText && !r.selectorText.startsWith("*") && el.matches(r.selectorText) && r.style?.animationName).map((r) => r.style.animationName).pop() || "none");

export const boxOf = (loc) => loc.evaluate((el) => { const r = el.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, right: r.right }; });

/** Opens DONE TODAY under Items, should it be folded to its heading. */
export async function openDone(page) {
  const head = page.locator('.dkn-items [data-desk-c-fold="done"]');
  if ((await head.getAttribute("aria-expanded")) === "false") await head.click();
  await page.locator('.dkn-items [data-desk-c-fold="done"][aria-expanded="true"]').waitFor();
}

/** The Desk's sessions list: All N sessions at the foot of the sessions column opens it in the chat's place. */
export async function openSessions(page) {
  if (await page.locator(".dk-sessions").count()) return;
  await page.locator(".dkn-side [data-desk2b-sessions]").click();
  await page.locator(".dk-sessions").waitFor();
  await deskSessionsSettled(page);
}
/** Back to the lead's chat from a page in its place (an item's, a session's), as you'd go: over 820px wide the page's
 *  ‹ Items is left out on purpose (#865, 8bdfd866d7: the sessions column, the lead on top, is the way back), so this
 *  clicks the lead's card there; at 820px or less ‹ back on the page is the only way back, so it clicks that. */
export async function backToLead(page) {
  const back = page.locator(".dk-right .dkn-sback .dk-back").first();
  if (await back.isVisible()) await back.click();
  else await page.locator(".dkn-side [data-desk-c-lead]").click();
  // Landed: nothing open in the middle, the item's or session's page gone, the lead's chat shown.
  await expect.poll(() => page.evaluate(() => deskOpen)).toBe(null);
  await expect(page.locator('.dk-right .dkn-sp[data-desk-page="item"], .dk-right .dkn-sp[data-desk-page="session"]')).toHaveCount(0);
  await page.locator(".dk-c > .dk2b-chat").waitFor();
}
/** Opens the ⋯ menu inside `scope` (an item's page) unless it's open already (#669): Start, Park and the rest are in it. */
export async function openMore(scope) {
  const b = scope.locator(".dk-more").first();
  if ((await b.getAttribute("aria-expanded")) !== "true") await b.click();
  await expect(b).toHaveAttribute("aria-expanded", "true");
}

