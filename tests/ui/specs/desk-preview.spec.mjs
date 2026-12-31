// Open preview on an item (#1484, desk/preview.js): an item whose session named its app's port shows Open preview on its
// page and "preview" on its row; a click opens it in the browser once Cue finds something answering. When nothing does,
// "Preview stopped" and Ask it to start again, which tells its session. Ready to check, it sits beside Looks right;
// done, it's gone.
import { test, expect, openDesk } from "./cue.mjs";

const right = (page) => page.locator(".dk-c > .dk-right");
const setItem = (cue, id, o) => cue.change((st, { id, o }) => Object.assign(st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === id), o), { id, o });
const row = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"]`).first();

for (const theme of ["light", "dark"]) {
  test(`an item at work with a preview opens it, and says when it stopped (${theme})`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: theme });
    await cue.open("desk");
    await setItem(cue, "d5", { preview: [5173] });
    await openDesk(page);
    await expect(row(page, "d5").locator(".dkn-prev")).toHaveText("preview");
    await row(page, "d5").click();
    const open = right(page).getByRole("button", { name: "Open preview" });
    await expect(open).toBeVisible();
    await expect(right(page).locator("[title]")).toHaveCount(0);
    await open.click();
    await cue.called("open_link", { url: "http://localhost:5173/" });
    // Its app stopped: the next click finds nothing answering, and says so in place of the button.
    await setItem(cue, "d5", { preview_stopped: true });
    await open.click();
    await expect(right(page).getByText("Preview stopped")).toBeVisible();
    await expect(row(page, "d5")).toContainText("preview stopped");
    await right(page).getByRole("button", { name: "Ask it to start again" }).click();
    await cue.called("desk_item_act", { id: "d5", act: "notice" });
  });
}

test("the row's preview opens it without opening the item", async ({ page, cue }) => {
  await cue.open("desk");
  await setItem(cue, "d3", { preview: [8080, 9000] });
  await openDesk(page);
  await row(page, "d3").locator(".dkn-prev").click();
  await cue.called("open_link", { url: "http://localhost:8080/" });
  await expect(row(page, "d3")).not.toHaveClass(/\bon\b/);
});

test("ready to check, Open preview sits beside Looks right; done, there is none", async ({ page, cue }) => {
  await cue.open("desk");
  await setItem(cue, "d2", { preview: [3000] });
  await openDesk(page);
  await row(page, "d2").click();
  const bar = right(page).locator(".dkn-hcb");
  await expect(bar.getByRole("button", { name: "Open preview" })).toBeVisible();
  await expect(bar.getByRole("button", { name: "Looks right" })).toBeVisible();
  await setItem(cue, "d2", { state: "done" });
  await expect(right(page).getByRole("button", { name: "Open preview" })).toHaveCount(0);
});
