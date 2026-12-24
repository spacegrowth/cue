// A dialog in a session's terminal whose choices Cue read (Claude Code's /login): each is a button on its card
// that answers it there (#1952). They were listed as text, with only the way to the terminal.
import { test, expect } from "./cue.mjs";

const OPTIONS = ["Claude account with subscription · Individual, Team, or Enterprise", "Anthropic Console account · API usage billing", "3rd-party platform · Amazon Bedrock"];
/** eng asking its login question, its chat open on the Board. */
const asking = async (cue, page) => {
  await cue.open("board-waiting");
  await cue.change((st, options) => {
    st.items = st.items.filter((i) => i.session_id !== "eng");
    st.items.push({ id: "login", kind: "terminal", status: "pending", session_id: "eng", harness: "claude", project: "cue", suggestions: [], thread: [], created_ms: Date.now() - 60000, tool_name: "", message: "Asking in its terminal: Login", tool_input: { dialog: { title: "Login", detail: "Select login method:", options, selected: 0 } } });
    st.sessions.find((s) => s.session_id === "eng").state = "deciding";
  }, OPTIONS);
  await page.evaluate(() => setActive("login", "eng"));
  return page.locator(".active-pane .act-card .opt");
};

test("each choice is a button, and a click picks that one", async ({ cue, page }) => {
  const opts = await asking(cue, page);
  await expect(opts).toHaveText(OPTIONS.map((o, n) => `${n + 1} · ${o}`));
  await expect(page.locator(".active-pane .act-card [data-act=go]")).toBeVisible();
  await opts.nth(1).click();
  await cue.called("choose_option", { id: "login", n: 2 });
  await expect(opts).toHaveCount(0);
});

test("while one is going in it's marked, and none takes a second click", async ({ cue, page }) => {
  const opts = await asking(cue, page);
  await cue.change((st) => { st.items.find((i) => i.id === "login").tool_input.choosing = 3; });
  await expect(opts.nth(2)).toHaveClass(/\bon\b/);
  for (const n of [0, 1, 2]) await expect(opts.nth(n)).toBeDisabled();
});

test("one that couldn't be pressed says why, its choices still there", async ({ cue, page }) => {
  const opts = await asking(cue, page);
  await cue.override("choose_option", () => Promise.reject("its terminal shows something else now, so nothing was pressed"));
  await opts.nth(0).click();
  await expect(page.getByText("Couldn't answer it: its terminal shows something else now, so nothing was pressed")).toBeVisible();
  await expect(opts).toHaveCount(3);
});
