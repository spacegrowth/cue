// Back and Forward across the window (#998, app/goback.js): ⌘[ and ⌘] step through the places you went to (the
// view and what's open in it), as the menu's Go ▸ Back / Forward, the trackpad's swipe and a mouse's back and forward
// buttons do; not while you type in a box. Read's ‹ is the same Back.
import { test, expect } from "./cue.mjs";

/** Where the window is: the view, and the Board's session or the Desk's open item. */
const where = (page) => page.evaluate(() => ({ view, open: view === "desk" ? (deskOpen ? `${deskOpen.kind}:${deskOpen.id || deskOpen.sid}` : deskTab) : view === "board" ? active?.sid : null }));
/** The desk scenario on the Board with session host open, the Desk's d5 open behind it, and a Loops view of the
 *  add-on's in the header (none here without it). Set up without a click: that's the history's first place. */
async function start(page, cue) {
  await cue.open("desk");
  await page.evaluate(() => {
    addOn.views.push({ id: "loops", label: () => "Loops", html: () => '<div class="fake-loops">The loops</div>' });
    deskSelect("cue");
    deskOpenItem("d5");
    setActive(null, "host");
    document.activeElement?.blur();
  });
  await expect.poll(() => where(page)).toEqual({ view: "board", open: "host" });
}

test("⌘[ and ⌘]: Board → Desk item → Loops, back twice, then forward", async ({ page, cue }) => {
  await start(page, cue);
  await page.locator('.switch-view [data-view="desk"]').click();
  await expect.poll(() => where(page)).toEqual({ view: "desk", open: "item:d5" });
  await expect(page.locator(".dk-right [data-desk-page]")).toHaveCount(1);
  await page.locator('.switch-view [data-view="loops"]').click();
  await expect(page.locator(".fake-loops")).toBeVisible();

  await page.keyboard.press("Meta+BracketLeft");
  await expect.poll(() => where(page)).toEqual({ view: "desk", open: "item:d5" });
  await expect(page.locator(".dk-right [data-desk-page]")).toHaveCount(1);
  await page.keyboard.press("Meta+BracketLeft");
  await expect.poll(() => where(page)).toEqual({ view: "board", open: "host" });
  // The first place: Back has nowhere further to go, and the window stays.
  await page.keyboard.press("Meta+BracketLeft");
  await page.waitForTimeout(100);
  expect(await where(page)).toEqual({ view: "board", open: "host" });

  await page.keyboard.press("Meta+BracketRight");
  await expect.poll(() => where(page)).toEqual({ view: "desk", open: "item:d5" });
  await page.keyboard.press("Meta+BracketRight");
  await expect(page.locator(".fake-loops")).toBeVisible();
  // At the newest place: Forward stays.
  await page.keyboard.press("Meta+BracketRight");
  await page.waitForTimeout(100);
  expect(await where(page)).toEqual({ view: "loops", open: null });

  // Somewhere new from the middle: what was ahead is gone, as in a browser.
  await page.keyboard.press("Meta+BracketLeft");
  await expect.poll(() => where(page)).toEqual({ view: "desk", open: "item:d5" });
  await page.locator('.switch-view [data-view="read"]').click();
  await expect.poll(() => where(page)).toEqual({ view: "read", open: null });
  await page.keyboard.press("Meta+BracketRight");
  await page.waitForTimeout(100);
  expect(await where(page)).toEqual({ view: "read", open: null });
});

test("not while typing: ⌘[ in a box with words in it stays the box's; an empty box goes back", async ({ page, cue }) => {
  await start(page, cue);
  await page.locator('.switch-view [data-view="desk"]').click();
  await expect.poll(() => where(page)).toEqual({ view: "desk", open: "item:d5" });
  const box = page.locator(".dk-right .dk-box textarea");
  await box.fill("half a thought");
  await page.keyboard.press("Meta+BracketLeft");
  await page.waitForTimeout(100);
  expect(await where(page)).toEqual({ view: "desk", open: "item:d5" });
  await expect(box).toHaveValue("half a thought");
  await box.fill("");
  await page.keyboard.press("Meta+BracketLeft");
  await expect.poll(() => where(page)).toEqual({ view: "board", open: "host" });
});

test("a mouse's back and forward buttons, and the menu's Go ▸ Back / Forward", async ({ page, cue }) => {
  await start(page, cue);
  await page.locator('.switch-view [data-view="loops"]').click();
  await expect(page.locator(".fake-loops")).toBeVisible();
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseup", { button: 3, bubbles: true })));
  await expect.poll(() => where(page)).toEqual({ view: "board", open: "host" });
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseup", { button: 4, bubbles: true })));
  await expect(page.locator(".fake-loops")).toBeVisible();
  // The menu's items say "go-back" / "go-forward" to the window (startup/window.rs); they step the same way.
  await page.evaluate(() => goStep(-1));
  await expect.poll(() => where(page)).toEqual({ view: "board", open: "host" });
});

test("Read's ‹ is Back: it names where you were and goes there", async ({ page, cue }) => {
  await start(page, cue);
  await page.locator('.switch-view [data-view="desk"]').click();
  await expect.poll(() => where(page)).toEqual({ view: "desk", open: "item:d5" });
  await page.locator('.switch-view [data-view="read"]').click();
  await page.evaluate(() => readOpen("/x/plan.md"));
  await expect(page.locator(".rdv-head .rd-file")).toHaveText("plan.md");
  const back = page.locator("[data-read-back]");
  await expect(back).toContainText("#d5");
  await back.click();
  await expect.poll(() => where(page)).toEqual({ view: "desk", open: "item:d5" });
  // Forward comes back to the file.
  await page.keyboard.press("Meta+BracketRight");
  await expect(page.locator(".rdv-head .rd-file")).toHaveText("plan.md");
});
