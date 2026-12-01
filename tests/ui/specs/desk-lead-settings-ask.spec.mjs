// The lead changes any Desk setting only through you (#1227, desk/settings_ask.rs): "use Opus" in plain words, its
// LANDS: line hidden from its chat (#1203), the change asked on the same Yes / No card as a landing change, and the
// settings screen showing it only after your Yes; a No leaves it.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const line = (page) => page.locator(".dk-strip .dk-ab");

/** The lead's card asking `q`, its change `set` saved on your Yes (as hub/lead/lands.rs puts it on the card). */
const ask = (cue, id, q, set, words) => cue.change((st, a) => {
  const d = st.desk.projects.find((x) => x.project === "cue");
  st.sessions.find((s) => s.session_id === "lead").state = "deciding";
  st.items.push({ ...st.items[0], id: a.id, agent_id: "", agent_name: "", desk: true, hosted: false,
    tool_input: { questions: [{ question: a.q, header: "Desk", multiSelect: false, options: [{ label: "Yes", description: "" }, { label: "No", description: "" }] }],
      desk_lands: { project: d.lands.project, name: "cue", folder: "", words: a.words, why: "the user asked", about: a.set.kind, set: a.set } } });
}, { id, q, set, words });

const modelShown = async (page) => {
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  await page.locator('.ld-dialog [data-ld-tab="where"]').click();
  const v = await page.locator(".ld-dialog [data-ld-model]").inputValue();
  await page.keyboard.press("Escape");
  return v;
};

test("the lead's model change is asked on the Yes / No card and shows in settings only after your Yes", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // Its line to Cue isn't drawn in its chat.
  await page.evaluate(() => { sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: "I'll ask you.\n\nLANDS: model -> opus | why: you asked" }); renderMain(); });
  await expect(page.locator(".dk-chat")).toContainText("I'll ask you.");
  await expect(page.locator(".dk-chat")).not.toContainText("LANDS:");
  const q = "Change cue's Desk settings: model for new sessions → Opus?";
  await ask(cue, "n-model-ask", q, { kind: "model", model: "opus" }, "model for new sessions → Opus");
  const card = page.locator(".dk-right .dk-ask");
  await expect(card).toContainText(q);
  // The answers' words, without the number key each answer shows before them.
  await expect(card.locator("[data-pick] .qc-lt")).toHaveText(["Yes", "No"]);
  await expect(card.locator("[title]")).toHaveCount(0);
  await card.locator("[data-pick]", { hasText: "Yes" }).click();
  await card.locator('[data-act="submit-answers"]').click();
  expect((await cue.called("respond")).args.id).toBe("n-model-ask");
  expect(await modelShown(page)).toBe("opus");
});

test("a No on the lead's Away change leaves Away off", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const q = "Change cue's Desk settings: Away → on, until $20 is spent?";
  await ask(cue, "n-away-ask", q, { kind: "away", on: true, budget: 20 }, "Away → on, until $20 is spent");
  const card = page.locator(".dk-right .dk-ask");
  await expect(card).toContainText(q);
  await card.locator("[data-pick]", { hasText: "No" }).click();
  await card.locator('[data-act="submit-answers"]').click();
  expect((await cue.called("respond")).args.id).toBe("n-away-ask");
  const on = await page.evaluate(() => !!CueBridge.world.state.desk.projects.find((x) => x.project === "cue").away?.on);
  expect(on).toBe(false);
});
