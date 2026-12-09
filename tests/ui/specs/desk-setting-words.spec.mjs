// One set of words for every Desk setting (#1335): Settings' questions, choices and help are the Desk's table of
// words (desk/lands_words.rs PARTS), the same table the lead reads and proposes changes with. The fake bridge's copy of the
// table is held to the real one by desk/lands.rs's tests; here the window is held to that copy: every row Settings
// draws asks the table's question and offers the table's choices, in its order, by its labels, with its help.
import { readFileSync } from "node:fs";
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const fake = readFileSync(new URL("../fakes/settings.js", import.meta.url), "utf8");
const WORDS = JSON.parse(fake.split("/* words: desk/lands_words.rs PARTS */")[1].split("/* end words */")[0]);
const part = (key) => (key === "crew_commit" ? WORDS.crew_commit : WORDS.parts.find((p) => p.key === key));
/** The choices a row shows, as ui/lands.js ldfPart picks them from the table: Review without "commit" (Who commits
 *  shows it), Deploy it before Run my steps. */
const shownChoices = (key) => {
  let cs = part(key).choices;
  if (key === "crew_review") cs = cs.filter((c) => c.key !== "commit");
  if (key === "after") cs = [...cs.filter((c) => c.key !== "command"), WORDS.deploy, ...cs.filter((c) => c.key === "command")];
  return cs;
};

test("every row of Settings names the setting and its choices in the table's words, as the lead does", async ({ page, cue }) => {
  await cue.open("desk");
  // Steps of its own after landing (not the app's build and install), so When do they run shows.
  await cue.change((st) => { const d = st.desk.projects.find((x) => x.project === "cue"); d.lands.set = { ...d.lands.set, after: "command", after_steps: ["make docs"] }; });
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  const seen = new Set();
  for (const q of ["run", "check", "land", "after", "stop", "crew"]) {
    await dlg.locator(`[data-ld-q="${q}"]`).click();
    for (const row of await dlg.locator(".ld-q[data-ld-key]").all()) {
      const key = await row.getAttribute("data-ld-key");
      // Which branch finished work goes on is a name you type, not a choice of the table (the lead's LANDS: branch).
      if (key === "onto" || key === "install_wait") continue;
      // A way's When do you check? (#1483) is checked here once the table's copy above holds it.
      if (key === "check_first" && !part(key)) continue;
      const p = part(key);
      expect(p, `${key} is in the table`).toBeTruthy();
      seen.add(key);
      await expect(row.locator(".ld-label").first()).toHaveText(new RegExp(`^${p.ask.replace(/[?.*+()[\]]/g, "\\$&")}`));
      const want = shownChoices(key);
      await expect(row.locator(".ld-seg").first().locator("button")).toHaveText(want.map((c) => new RegExp(`^${c.label.replace(/[?.*+()[\]]/g, "\\$&")}`)));
      // The help under the row is the table's help for the choice picked (or steps shown in its place).
      const on = await row.locator(".ld-seg").first().locator('button[aria-checked="true"]').getAttribute("data-ld-pick");
      const help = shownChoices(key).find((c) => c.key === on)?.help;
      if (help && !(await row.locator("[data-ld-step], .ld-steps").count())) await expect(row.locator(":scope > .ld-hint").first()).toHaveText(help);
    }
  }
  // Every setting with choices has a row somewhere, so none of them is named only by the lead.
  expect([...seen].sort()).toEqual([...WORDS.parts.map((p) => p.key), "crew_commit"].sort());
  // The lead's batch choice is Settings' "Together, in a batch", never "When you say install".
  await dlg.locator('[data-ld-q="after"]').click();
  await expect(dlg.getByText("When you say install")).toHaveCount(0);
  await expect(dlg.locator('.ld-q[data-ld-key="after_when"] button', { hasText: "Together, in a batch" })).toHaveCount(1);
});
