// #1640: a session pinned from the Desk's sessions column (its pin shows on the row's hover) moves to PINNED on top,
// above WORKING, keeping its state and its machine; the pin stays shown on it, and a second click puts it back where
// its state puts it. All N sessions lists it under Pinned too. No hover text.
import { test, expect, openDesk } from "./cue.mjs";
import { openSessions } from "./desk.mjs";

const heads = (page) => page.locator(".dkn-side .dkn-sg b").allTextContents();

test("pin an idle session: it moves to PINNED above WORKING with its state and machine; unpin puts it back", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  // An idle session of this Desk's, on another machine.
  await cue.change((st, t) => {
    const host = st.sessions.find((s) => s.session_id === "host");
    st.sessions.push({ ...host, session_id: "s-pin", name: "desk-notes", state: "waiting", since_ms: t - 5 * 60000, running: "", scripts: 0, background: 0, machine: "build-box", thread: [] });
    st.desk.projects.find((x) => x.project === "cue").members.push("s-pin");
  }, await page.evaluate(() => now()));
  const row = page.locator('.dkn-side [data-desk-chat-of="s-pin"]'), pin = row.locator("[data-desk-pin]");
  await expect(row).toBeVisible();
  expect(await heads(page)).not.toContain("PINNED");
  // The pin shows only on hover.
  await expect(pin).toHaveCSS("opacity", "0");
  await row.hover();
  await expect(pin).toHaveCSS("opacity", "1");
  await page.locator(".dkn-side").screenshot({ path: test.info().outputPath("pin-on-hover.png") });
  await pin.click();
  await cue.called("set_pinned", { sessionId: "s-pin", on: true });
  // It didn't open its chat: the click was the pin's.
  await expect(row).not.toHaveClass(/\bon\b/);
  await expect.poll(() => heads(page)).toEqual(["PINNED", "WORKING", "IDLE"]);
  // First under PINNED, under its machine's line (#1724), its idle state with it, the pin still shown with the mouse away.
  const pinHead = page.locator(".dkn-side .dkn-sg").first();
  await expect(pinHead.locator("xpath=following-sibling::*[1]")).toHaveClass(/\bdkn-ml\b/);
  await expect(pinHead.locator("xpath=following-sibling::*[1]")).toHaveText("build-box");
  await expect(pinHead.locator("xpath=following-sibling::*[2]")).toHaveAttribute("data-desk-chat-of", "s-pin");
  await expect(row).toContainText("idle");
  // Idle names only machines with idle sessions there: build-box is named once, under Pinned.
  await expect(page.locator(".dkn-side .dkn-ml", { hasText: "build-box" })).toHaveCount(1);
  await expect(page.locator(".dkn-side")).not.toContainText("No idle session here");
  await page.mouse.move(5, 5);
  await expect(pin).toHaveClass(/\bon\b/);
  await expect(pin).toHaveCSS("opacity", "1");
  await expect(pin).toHaveAttribute("aria-label", "Unpin desk-notes");
  await page.locator(".dkn-side").screenshot({ path: test.info().outputPath("pinned.png") });
  // All N sessions: under Pinned, above Working.
  await openSessions(page);
  await expect(page.locator(".dk-sessions .dk-gh").first()).toContainText("Pinned");
  await expect(page.locator('.dk-sessions .dk-g-pinned + [data-desk-chat-of="s-pin"]')).toHaveCount(1);
  await page.locator(".dk-sessions").screenshot({ path: test.info().outputPath("all-sessions-pinned.png") });
  // Unpin from there: back under Idle, no Pinned group anywhere.
  await page.locator('.dk-sessions [data-desk-chat-of="s-pin"] [data-desk-pin]').click();
  await cue.called("set_pinned", { sessionId: "s-pin", on: false });
  await expect(page.locator(".dk-sessions .dk-g-pinned")).toHaveCount(0);
  await expect.poll(() => heads(page)).toEqual(["WORKING", "IDLE"]);
  await expect(page.locator(".dkn-side [data-desk-pin].on")).toHaveCount(0);
  // No hover text on the pins.
  await expect(page.locator("[data-desk-pin][title]")).toHaveCount(0);
});
