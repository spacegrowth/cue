// A closed item (#955: done, dropped or picked) offers no message box: a Closed line and Reopen in its place. Reopen
// puts it back with the session that held it at one press (send_back with no words), and the box comes back.
import { test, expect, openDesk } from "./cue.mjs";

const right = (page) => page.locator(".dk-c > .dk-right");
const setItem = (cue, id, o) => cue.change((st, { id, o }) => Object.assign(st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === id), o), { id, o });
const openItem = async (page, id) => { await openDesk(page); await page.locator(`.dkn-items [data-desk-item="${id}"]`).first().click(); };

for (const theme of ["light", "dark"]) {
  test(`a done item shows Closed and Reopen, no box; Reopen sends it back to its session and the box returns (${theme})`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: theme });
    await cue.open("desk");
    await setItem(cue, "d5", { state: "done", picked: "" });
    await cue.override("desk_item_act", (args) => (args.act === "send_back" ? { id: args.id, state: "working", holder: { kind: "session", sid: "host", name: "host-lead" } } : {}));
    await openItem(page, "d5");
    const foot = right(page).locator(".dk-closed");
    await expect(foot).toContainText("Closed · done");
    await expect(right(page).locator(".composer textarea")).toHaveCount(0);
    await expect(right(page).locator(".dkh-acts").getByText("Reopen")).toHaveCount(0);
    await expect(right(page).locator(".dk-closed [title]")).toHaveCount(0);
    // The line reads as text on the page's own colours, in either look.
    await expect.poll(() => foot.evaluate((e) => getComputedStyle(e).color !== getComputedStyle(e).backgroundColor)).toBe(true);
    await foot.getByRole("button", { name: "Reopen" }).click();
    await cue.called("desk_item_act", { id: "d5", act: "send_back", text: "" });
    await setItem(cue, "d5", { state: "working" });
    await expect(right(page).locator(".dk-closed")).toHaveCount(0);
    await expect(right(page).locator(".foot:not(.held) .composer textarea")).toHaveCount(1);
  });
}

// #1008: an item closed by your pick reopens the same way, while what it filed is still being built.
test("a picked item being built says what builds it, with Reopen; Reopen brings the box back and a message goes", async ({ page, cue }) => {
  await cue.open("desk");
  await setItem(cue, "d5", { state: "done", picked: "B", built_as: "d4" });
  await cue.override("desk_item_act", (args) => (args.act === "send_back" ? { id: args.id, state: "working", holder: { kind: "session", sid: "host", name: "host-lead" } } : {}));
  await openItem(page, "d5");
  const foot = right(page).locator(".dk-closed");
  await expect(foot).toContainText("Closed · you picked B; #d4 builds it");
  await expect(right(page).locator(".composer textarea")).toHaveCount(0);
  await foot.getByRole("button", { name: "Reopen" }).click();
  await cue.called("desk_item_act", { id: "d5", act: "send_back", text: "" });
  await setItem(cue, "d5", { state: "working", picked: "", built_as: "" });
  await expect(right(page).locator(".dk-closed")).toHaveCount(0);
  const box = right(page).locator(".foot:not(.held) .composer textarea");
  await expect(box).toHaveCount(1);
  await box.fill("Keep the cost on the Desk header too");
  await right(page).locator(".foot:not(.held) .composer .btn.send").click();
  await cue.called("desk_item_act", { id: "d5", act: "note", text: "Keep the cost on the Desk header too" });
});
