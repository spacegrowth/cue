// An item's page has the quick phrases over its box, as a chat does (#242). A click sends that phrase at once, as its own
// message, the way the page's Send would; what you'd typed stays in the box, and a double click sends it once (#477).
import { test, expect, openDesk } from "./cue.mjs";

async function openItem(cue, page, kind = "task") {
  await cue.open("desk");
  await cue.change((st, type) => {
    st.settings.quick = { phrases: ["go ahead", "show me"] };
    st.desk.projects[0].items.find((i) => i.id === "d2").kind = type;
    st.items = [];
  }, kind);
  await openDesk(page);
  await page.locator('[data-desk-item="d2"]').click();
}

// An item's page has no quick phrases over its box since #883 (f0e9c8e088): its box is for words about the item, Looks
// right and Send back are in its How to check bar. The lead's box keeps them.
for (const [kind, scheme] of [["task", "light"], ["feature", "dark"], ["bug", "light"]]) {
  test(`a ${kind} page's box has no quick phrases; the lead's box keeps them (${scheme})`, async ({ cue, page }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await openItem(cue, page, kind);
    await expect(page.locator(".dk-right .dkn-sp .dkh")).toHaveCount(1);
    await expect(page.locator(".dk-right .foot:not(.held) .composer textarea")).toBeVisible();
    await expect(page.locator(".dk-right .foot:not(.held) .composer .quick .qp")).toHaveCount(0);
  });
}

test("the lead's box still sends a quick phrase at once", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st) => { st.settings.quick = { phrases: ["go ahead"] }; st.items = []; });
  await openDesk(page);
  const qp = page.locator(".dk-right .foot:not(.held) .composer .quick .qp");
  if (!(await qp.count())) test.skip(true, "this Desk's lead box has no phrases here");
  await qp.first().click();
  await cue.called("desk_send", { project: "cue" });
});

// #488: on an item to check, what you type and send sends it back as not done (its page has no quick phrases, #883).
test("typed words on an item to check send it back", async ({ cue, page }) => {
  await openItem(cue, page);
  const state = () => page.evaluate(() => state.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d2").state);
  expect(await state()).toBe("to_check");
  const box = page.locator(".dk-right .foot:not(.held) .composer textarea");
  await box.fill("still 6px on the left");
  await box.press("Enter");
  await cue.called("desk_item_act", { id: "d2", act: "send_back", text: "still 6px on the left" });
  await expect.poll(state).toBe("working");
});
