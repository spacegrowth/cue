// The Crew note Cue puts after your message to a hosted Claude lead (hub/team/out.rs `with_team`) goes to the agent,
// which is what the thread keeps; your bubble shows only what you typed (#1163), sent or kept to send later.
import { test, expect } from "./cue.mjs";

const AT_MOST = "(Crew: at most 2 teammates at once.)";
const ON = "(Crew: on. Split this into its independent parts and hand each to its own named background teammate, as your team instructions say. At most 2 teammates at once.)";
const OFF = "(Crew: off. Do this yourself: start no teammates.)";

test("your bubbles show only what you typed, never the Crew note Cue adds for the agent", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await cue.change((st, [AT_MOST, ON, OFF]) => {
    const s = st.sessions.find((x) => x.session_id === "eng");
    const t0 = Date.now() - 600000;
    s.thread = [
      { role: "you", text: `Refactor the order router\n\n${AT_MOST}` },
      { role: "agent", text: "Done." },
      { role: "you", text: `Split the tests\n\n${ON}` },
      { role: "agent", text: "Split." },
      { role: "you", text: `Fix the header\n\n${OFF}` },
    ].map((e, n) => ({ ...e, at_ms: t0 + n * 60000 }));
    Object.assign(s, { state: "working", held: { role: "you", at_ms: Date.now() - 30000, images: [], text: `And the footer\n\n${AT_MOST}` } });
  }, [AT_MOST, ON, OFF]);
  await page.evaluate(() => setActive(null, "eng"));
  const chat = page.locator(".active-pane");
  await expect(chat.locator(".cv-you-text").first()).toBeVisible();
  const said = await chat.locator(".cv-you-text").allTextContents();
  expect(said.map((t) => t.trim())).toEqual(expect.arrayContaining(["Refactor the order router", "Split the tests", "Fix the header", "And the footer"]));
  await expect(chat).not.toContainText("(Crew:");
});
