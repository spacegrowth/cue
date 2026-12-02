// A Desk's settings box (#1258, the calm view: three lines, a box to tell the lead, All settings) closes the ways a box
// does (#1247): Esc, a click outside it, and its Close (the Esc at its top right); with the Tell the lead box focused,
// empty or with words typed in it, on a Desk you had and on one just started. Each time it is gone for good, nothing
// goes to the lead, what you typed waits for you there, the Desk under it is left as it was and takes clicks again.
// On All settings, nothing changed, Esc and a click outside close it; with a change they ask first.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const LINES = ["Checked with build and lint.", "Then into the project. Nothing goes to GitHub.", "Asks you before a release or deleting anything."];
const settingsBtn = (page) => page.locator(".dk-strip .dk-ab [data-lands-change]");
const dlgOf = (page) => page.locator(".ld-dialog");

/** Every Desk with its three lines, as the hub gives them (desk_view's lands.lines). */
const giveLines = (cue) => cue.change((st, lines) => { for (const d of st.desk.projects) if (d.lands) d.lands.lines = lines; }, LINES);

/** The Desk from the desk scenario, its sessions list open (where its Settings is). */
async function onDesk(page, cue) {
  await cue.open("desk");
  await openDesk(page);
  await giveLines(cue);
  await deskAllSessions(page);
}

/** A Desk just started: + New → New Desk → Start Desk. The fake's desk_start gives a new Desk no settings; the hub gives
 *  every Desk them (desk/lands.rs desk_view), so it is given the scenario Desk's, as a new Desk has them. */
async function onNewDesk(page, cue) {
  await cue.open("desk");
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click();
  await page.locator(".top [data-hv-desk-home]").click();
  await cue.change((st) => { st.history = [...(st.history || []), { cwd: "/work/notes", created_ms: Date.now() }]; });
  await page.locator("[data-new-menu]").click();
  await page.locator(".nw-pop [data-desk-new-desk]").click();
  const sheet = page.locator(".nd");
  await sheet.locator("#nd-folder").click();
  await sheet.locator(".nd-drop [role=option]").filter({ hasText: "/work/notes" }).click();
  await sheet.locator("#nd-name").fill("Notes app");
  await sheet.locator(".nd-acts [type=submit]").click();
  const made = await cue.called("desk_start", { folder: "/work/notes" });
  await expect(sheet).toHaveCount(0);
  await cue.change((st) => {
    const from = st.desk.projects.find((d) => d.project === "cue"), d = st.desk.projects.at(-1);
    d.lands = JSON.parse(JSON.stringify({ ...from.lands, project: d.project }));
  });
  await giveLines(cue);
  await deskAllSessions(page);
  await expect(page.locator(".dk-sh b")).toHaveText("Notes app");
  return made;
}

/** Which Desk and what on it is shown: the Desk under the box must stay as it was. */
const underneath = (page) => page.evaluate(() => ({
  view, desk: deskSelection(), open: deskOpen ? JSON.stringify(deskOpen) : null, pick: deskPick ? JSON.stringify(deskPick) : null, tab: deskTab,
  sessions: !!document.querySelector(".dk-card.dk-sessions"),
}));

/** Where focus is, said plainly for the test's output. */
const focusNow = (page) => page.evaluate(() => {
  const a = document.activeElement;
  if (!a || a === document.body) return "body";
  return `${a.tagName.toLowerCase()}${a.className ? "." + String(a.className).trim().split(/\s+/).join(".") : ""}${a.closest(".ld-dialog") ? " (inside the box)" : ""}`;
});

/** Open the Desk's settings box by its Settings button: the box from #1258, its title, three lines and the box for the
 *  lead. Where focus lands is written to the test's output. */
async function openBox(page) {
  await expect(settingsBtn(page)).toHaveText("Settings");
  await settingsBtn(page).click();
  const dlg = dlgOf(page);
  await expect(dlg.locator("#ld-title")).toHaveText(/^Settings for /);
  await expect(dlg.locator(".ld-ln")).toHaveText(LINES);
  await expect(dlg.locator(".ld-tell-box")).toBeVisible();
  const f = await focusNow(page);
  test.info().annotations.push({ type: "focus right after opening", description: f });
  console.log(`[${test.info().title}] focus right after opening: ${f}`);
  return dlg;
}

/** Gone for good: no box, no scrim, nothing sent to the lead, focus outside where the box was (the page or the Desk),
 *  the same Desk shown as before with nothing else opened; and its Settings opens the box once more. */
async function goneAndUsable(page, cue, dlg, before) {
  await expect(dlg).toHaveCount(0);
  await expect(page.locator(".ld-scrim")).toHaveCount(0);
  await expect(page.locator(".ld-tell-box")).toHaveCount(0);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  const f = await page.evaluate(() => {
    const a = document.activeElement;
    return a === document.body || (!!a?.isConnected && !a.closest(".ld-scrim") && !!a.closest('[class*="dk"], .top'));
  });
  expect(f, `focus after closing is on ${await focusNow(page)}`).toBe(true);
  expect(await underneath(page)).toEqual(before);
  return openBox(page);
}

const closers = {
  "Esc": (page) => page.keyboard.press("Escape"),
  "a click outside it": async (page) => {
    const box = await dlgOf(page).boundingBox();
    expect(box.x > 10 && box.y > 10).toBe(true);
    await page.mouse.click(5, 5);
  },
  "its Close button": async (page) => {
    const close = dlgOf(page).getByRole("button", { name: "Close" });
    await expect(close).toBeVisible();
    await close.click();
  },
};

for (const [how, close] of Object.entries(closers)) {
  test(`the Desk's settings box closes on ${how}`, async ({ page, cue }) => {
    await onDesk(page, cue);
    const before = await underneath(page);
    const dlg = await openBox(page);
    await close(page);
    await goneAndUsable(page, cue, dlg, before);
  });

  for (const [where, setup] of [["a Desk", onDesk], ["a Desk just started", onNewDesk]]) {
    test(`on ${where}, the settings box closes on ${how} with the Tell the lead box focused and empty`, async ({ page, cue }) => {
      await setup(page, cue);
      const before = await underneath(page);
      const dlg = await openBox(page);
      await dlg.locator(".ld-tell-box").click();
      await expect(dlg.locator(".ld-tell-box")).toBeFocused();
      await close(page);
      const again = await goneAndUsable(page, cue, dlg, before);
      await expect(again.locator(".ld-tell-box")).toHaveValue("");
    });

    test(`on ${where}, the settings box closes on ${how} with words typed for the lead; they wait there, unsent`, async ({ page, cue }) => {
      await setup(page, cue);
      const before = await underneath(page);
      const dlg = await openBox(page);
      await dlg.locator(".ld-tell-box").click();
      await page.keyboard.type("only 2 at a time");
      await expect(dlg.locator(".ld-tell-box")).toHaveValue("only 2 at a time");
      await close(page);
      const again = await goneAndUsable(page, cue, dlg, before);
      await expect(again.locator(".ld-tell-box")).toHaveValue("only 2 at a time");
      expect(await cue.calls("desk_send")).toHaveLength(0);
    });
  }
}

test("a click inside the settings box keeps it open: its lines, the Tell the lead box, its empty padding", async ({ page, cue }) => {
  await onDesk(page, cue);
  const dlg = await openBox(page);
  await dlg.locator(".ld-ln").first().click();
  await expect(dlg).toHaveCount(1);
  await dlg.locator(".ld-tell-box").click();
  await expect(dlg).toHaveCount(1);
  await expect(dlg.locator(".ld-tell-box")).toBeFocused();
  // The box's own padding: beside the Tell the lead box, inside its left edge (its corners are rounded, so not there),
  // where the box itself, no line or button, is under the pointer.
  const b = await dlg.boundingBox(), t = await dlg.locator(".ld-tell").boundingBox();
  const x = b.x + (t.x - b.x) / 2, y = t.y + t.height / 2;
  expect(t.x - b.x).toBeGreaterThan(8);
  expect(await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.classList.contains("ld-dialog"), [x, y])).toBe(true);
  await page.mouse.click(x, y);
  await expect(dlg).toHaveCount(1);
  await expect(dlg.locator(".ld-ln")).toHaveCount(3);
});

test("All settings with nothing changed closes on Esc and on a click outside", async ({ page, cue }) => {
  await onDesk(page, cue);
  const before = await underneath(page);
  let dlg = await openBox(page);
  await dlg.locator("[data-ld=all]").click();
  await expect(dlg.locator("[data-ld-tab]")).toHaveCount(7);
  await page.keyboard.press("Escape");
  dlg = await goneAndUsable(page, cue, dlg, before);
  await dlg.locator("[data-ld=all]").click();
  await expect(dlg.locator("[data-ld-tab]")).toHaveCount(7);
  await page.mouse.click(5, 5);
  await goneAndUsable(page, cue, dlg, before);
});

test("All settings with a change asks before Esc or a click outside closes it; Discard closes it, nothing saved", async ({ page, cue }) => {
  await onDesk(page, cue);
  const before = await underneath(page);
  const dlg = await openBox(page);
  await dlg.locator("[data-ld=all]").click();
  await dlg.locator('[data-ld-tab="where"]').click();
  await dlg.locator('[data-ld="more"]').click();
  await expect(dlg.locator('[data-ld="save"]')).toBeEnabled();
  const ask = dlg.locator(".ld-leaving");
  await page.keyboard.press("Escape");
  await expect(ask.locator(".ld-foot-t")).toHaveText("Leave without saving your changes?");
  await expect(dlg).toBeVisible();
  await ask.locator('[data-ld="stay"]').click();
  await expect(ask).toHaveCount(0);
  await page.mouse.click(5, 5);
  await expect(ask.locator(".ld-foot-t")).toHaveText("Leave without saving your changes?");
  await expect(dlg).toBeVisible();
  await ask.locator('[data-ld="discard"]').click();
  await goneAndUsable(page, cue, dlg, before);
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
});
