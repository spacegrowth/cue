// The Reading bar's session name opens that session in the view you're in (#1938): on the Desk, its chat in the Desk's
// middle (the Desk stays); on the Board, the Board's chat. It always went to the Board's chat before.
import { test, expect, openDesk } from "./cue.mjs";

const LONG = "Here is what I found in the footer code. ".repeat(3) + "\n\n" + "The layout breaks because the grid has no minimum width, so the columns collapse on narrow windows. ".repeat(4);
/** A question and a long reply (long enough for Listen) at the end of session `a.sid`'s chat. */
const reply = (st, a) => { const s = st.sessions.find((x) => x.session_id === a.sid); s.thread = [...(s.thread || []), { role: "you", text: "What's wrong with the footer?", at_ms: Date.now() - 60000 }, { role: "agent", text: a.LONG, at_ms: Date.now() - 30000 }]; };

test("on the Desk, the Reading bar's session name opens its chat on the Desk (#1938)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1400, height: 900 });
  await cue.open("desk");
  await cue.change(reply, { sid: "host", LONG });
  await openDesk(page);
  // Read out a reply of host's, from its chat in the Desk's middle.
  await page.locator('.dkn-side [data-desk-chat-of="host"]').click();
  await page.getByRole("button", { name: "Listen" }).last().click();
  // Back to the lead: its box's Reading bar names host.
  await expect.poll(() => page.evaluate(() => listening?.sid)).toBe("host");
  await page.evaluate(() => deskShow(null));
  const name = page.locator('.ls-line [data-listen-open="host"]');
  await expect(name).toBeVisible();
  await name.click();
  // Still the Desk, host's chat in its middle; never the Board.
  expect(await page.evaluate(() => view)).toBe("desk");
  expect(await page.evaluate(() => deskOpen && { kind: deskOpen.kind, sid: deskOpen.sid })).toEqual({ kind: "chat", sid: "host" });
  await expect(page.locator(".active-pane")).toHaveCount(0);
});

test("on the Board, the Reading bar's session name opens its chat on the Board (#1938)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1400, height: 900 });
  await cue.open("board-waiting");
  await cue.change(reply, { sid: "eng", LONG });
  await page.locator('.working[data-session="eng"]').first().click();
  await page.locator(".active-pane [data-listen]").last().click();
  // Another session's chat: its Reading bar names eng.
  const other = await page.evaluate(() => state.sessions.find((s) => s.session_id !== "eng")?.session_id);
  await page.evaluate((sid) => setActive(null, sid), other);
  const name = page.locator('.active-pane .ls-line [data-listen-open="eng"]');
  await expect(name).toBeVisible();
  await name.click();
  expect(await page.evaluate(() => view)).toBe("board");
  expect(await page.evaluate(() => active?.sid)).toBe("eng");
});
