// How names of items, sessions, crew and the Desk lead look as links (docs/rules/README.md, "Name links"). It flipped
// three times (#850 no underline, #1265 a dotted line everywhere, then only in a chat's words), so both sides are pinned
// here: in a chat's words a light dotted line and no underline; in lists no line at all until the pointer is over it,
// then the old underline.
import { test, expect, openDesk } from "./cue.mjs";

/** What draws a line under `el`: its underline and its bottom border's style. */
const lineOf = (el) => el.evaluate((e) => {
  const cs = getComputedStyle(e);
  return { underline: cs.textDecorationLine.includes("underline"), border: cs.borderBottomStyle, width: parseFloat(cs.borderBottomWidth) || 0 };
});

test("a name linked in a chat's words has a light dotted line under it, never an underline", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => { sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: "Feature #d3 is next." }); renderMain(); });
  const ref = page.locator(".dk-chat .cv-agent").last().locator(".cv-text a.dk-ref").first();
  await expect(ref).toContainText("#d3");
  expect(await lineOf(ref)).toEqual({ underline: false, border: "dotted", width: 1 });
  await ref.hover();
  expect(await lineOf(ref)).toEqual({ underline: false, border: "dotted", width: 1 });
});

test("a name in a list has no line until the pointer is over it, then the old underline, never the dotted one", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // The list rows' own classes (Activity's item line, the Desk switcher's line), as their files draw them.
  await page.evaluate(() => {
    const box = document.createElement("div");
    box.className = "dk-moves";
    box.innerHTML = '<div class="dk-ln"><button class="dk-ln-it" id="t-ln">Header jumps</button></div>'
      + '<div class="dkw-line" id="t-dkw"><span class="dkw-nm">cue</span></div>';
    document.body.append(box);
  });
  const ln = page.locator("#t-ln"), nm = page.locator("#t-dkw .dkw-nm");
  for (const el of [ln, nm]) expect(await lineOf(el)).toEqual({ underline: false, border: "none", width: 0 });
  await ln.hover();
  expect(await lineOf(ln)).toEqual({ underline: true, border: "none", width: 0 });
  await page.locator("#t-dkw").hover();
  expect(await lineOf(nm)).toEqual({ underline: true, border: "none", width: 0 });
});
