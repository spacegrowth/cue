// #1671: the Desk lead's chat draws its own IF PICKED lines as every other chat does (#833): one quiet "N options to
// pick from" line, never "If you pick E" with a target sign and each option's words in a box under it. Its own line
// rules (desk/lead_lines.js deskLineHtml) kept pick lines as lines meant for you, so #833's rule never reached them.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const REPLY = [
  "Here are the header options. I'd go with E.",
  "",
  "IF PICKED: #d2 | E | feature | Moss header | you'll see: a moss header | done when: only the header changes | by: new",
  "IF PICKED: #d2 | A | feature | A pill | you'll see: a pill | done when: the pill shows | by: new",
  "- IF PICKED: #d2 | any | feature | Header told apart | you'll see: the picked header | done when: as picked | by: new",
  "",
  "Which header should go ahead: E, A, or another?",
].join("\n");

test("the lead's own pick lines are one quiet line in its chat, not a box per option (#1671)", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st, [text, at]) => {
    st.sessions.find((x) => x.session_id === "lead").thread.push(
      { role: "you", text: "Show me some header options", at_ms: at - 60000, images: [] },
      { role: "agent", text, at_ms: at, answers: "you", took: [at - 60000], images: [] });
  }, [REPLY, NOW - 30000]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  const reply = chat.locator(".cv-agent", { hasText: "Here are the header options." });
  await expect(reply).toHaveCount(1);
  await expect(reply).toContainText("Which header should go ahead");
  await expect(reply.locator(".cue-pick")).toHaveText("3 options to pick from");
  await expect(reply.locator('[data-dk="if-picked"], .dk-opt')).toHaveCount(0);
  for (const w of ["If you pick", "IF PICKED", "Moss header", "you'll see", "done when", "by: new"]) await expect(reply).not.toContainText(w);
  // Still so on the lead's earlier pages, drawn by the same rules.
  await page.evaluate(() => renderMain());
  await expect(reply.locator(".dk-opt")).toHaveCount(0);
});
