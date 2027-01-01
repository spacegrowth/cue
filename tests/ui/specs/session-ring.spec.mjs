// A sound asked for in words in a session's chat (#2182): its working line says it's set, the moment you named in it,
// with Undo, which takes it back as ⌘D off does. No new button or icon: the Tell me line's own.
import { test, expect } from "./cue.mjs";

test("a moment you asked a sound for shows on its working line, with Undo (#2182)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 900 });
  await cue.open("desk");
  await cue.change((st) => {
    st.sessions.push({ session_id: "s-ring", name: "ring-me", project: "cue", cwd: "/Users/me/cue", state: "working", doing: "Running: cargo test", since_ms: Date.now() - 60000, thread: [], ring: { moment: "the tests pass", at_ms: Date.now() } });
  });
  await page.evaluate(() => { view = "sessions"; renderMain(); });
  await page.locator('.sx-item[data-sid="s-ring"]').click();
  const line = page.locator(".tip-tell.on");
  await expect(line).toContainText("Ringing when the tests pass");
  await line.getByRole("button", { name: "Undo" }).click();
  await cue.called("set_watch", { sessionId: "s-ring", on: false });
});
