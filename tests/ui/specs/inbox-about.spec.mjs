// What an Inbox question is about (#2149): every row that asks something and is tied to a Desk item says which item,
// what it's about in one sentence, links to its designs when it has them and to it on its Desk; options never show as
// bare keys, and links written in a message open. An item whose bare options Cue sent back to its holder shows no row.
import { test, expect } from "./cue.mjs";

const tabOf = (page) => page.locator('.switch-view [data-view="inbox"]');
const rowOf = (page, key) => page.locator(`.inb-list [data-inb-row="${key}"]`);
const reader = (page) => page.locator(".inb-rd");
const about = (page) => page.locator(".inb-rd .inb-about");

const CANVAS = "https://canvas.example/header-ten";
const DRAFTS = "https://drafts.example/settings-copy";

/** The Desk, with one of each kind of question tied to an item. */
async function aboutWorld(cue, page) {
  await cue.open("desk");
  await cue.change((st, { CANVAS }) => {
    const itemsOf = (p) => st.desk.projects.find((d) => d.project === p).items;
    const get = (id) => itemsOf("cue").find((i) => i.id === id), at = Date.now();
    // (a) Ten designs to pick from: a canvas, one IF PICKED line for any option, a pick line that runs 1 to 10.
    const ask = get("d1").ask;
    Object.assign(get("d1"), { ask: null, asks: null, latest: "", state: "needs_you", designs: CANVAS, about: "The header gets ten new layouts to choose from. Each keeps the search box.", next: [{ option: "any", title: "" }], said: [{ text: "Ten headers are on the canvas.\n\nWhich one of the ten do you like, 1 to 10?", at: at / 1000 - 60 }] });
    // The lead's ASK card, now about d4.
    Object.assign(get("d4"), { ask, about: "The rail dot blinks only for a reply you didn't send." });
    // (b) An item to check whose holder ended with a question; no `about`, so what you'll see says it.
    Object.assign(get("d2"), { next: [], about: "", see: "Quick phrases sit at the right of Send. They keep their order.", asks: ["I moved the quick phrases to the right of Send. Does it look right?", at - 120000] });
    // (c) The session holding d5 asks to delete something.
    Object.assign(get("d5"), { about: "Hosted sessions get a working Open the canvas button. It opens in the browser." });
    const base = st.items.find((i) => i.id === "n-focus-ask");
    const perm = { ...base, id: "p-rm", kind: "permission", session_id: "host", agent_id: null, agent_name: "", hosted: false, tool_name: "Bash", tool_input: { command: "rm -rf build/", description: "Remove the old build" }, created_ms: at - 30000 };
    st.items.push(perm);
    // (d) and (e): the items the lead's messages name, one on another Desk.
    Object.assign(get("d6"), { about: "The Settings screen's words, rewritten plain. Two drafts." });
    Object.assign(itemsOf("website").find((i) => i.id === "w1"), { about: "A first draft of the launch page. It has the hero and the pricing." });
    // An item whose bare options Cue sent back to its holder (`pick_held`): no row while it's held.
    Object.assign(get("d3"), { pick_held: true, next: [{ option: "A", title: "Centre it" }, { option: "B", title: "Pin it left" }] });
  }, { CANVAS });
  const at = await page.evaluate(() => now());
  await cue.emit("inbox", [
    { id: "desk:cue:msg:7", kind: "msg", run_id: "", session_id: "lead", title: "Settings copy: B or C?", body: `Pick B or C for #d6? Both drafts are at ${DRAFTS} and read the same length.`, said: "", at_ms: at - 60000, read_ms: null, done_ms: null },
    { id: "desk:cue:needs:2", kind: "msg", run_id: "", session_id: "lead", title: "Sign in so #w1 can go live", body: "Needs you: sign in to the hosting account, then #w1 goes live.", needs: "sign in to the hosting account", said: "", at_ms: at - 90000, read_ms: null, done_ms: null },
  ]);
  await tabOf(page).click();
}

/** Row `key` opened, its about block for item `id` checked: the sentence, the way to it on Desk `project`, no hover text. */
async function openAbout(page, key, id, title, sentence, project) {
  await rowOf(page, key).click();
  await expect(reader(page)).toHaveAttribute("data-inb-open", key);
  await expect(about(page)).toHaveAttribute("data-inb-about", id);
  await expect(about(page).locator(".inb-ab-t")).toHaveText(`#${id} ${title}`);
  await expect(about(page).locator(".inb-ab-s")).toHaveText(sentence);
  const open = about(page).locator(`[data-inb-item="${id}"]`);
  await expect(open).toHaveText(`Open #${id} on its Desk`);
  await expect(open).toHaveAttribute("data-p", project);
  expect(await reader(page).locator(".inb-about [title]").count()).toBe(0);
}

/** The window in light or dark, drawn again. */
async function scheme(page, s) {
  await page.emulateMedia({ colorScheme: s });
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
}

test("an item's pick says what it's about, links its designs, and no option is a bare key", async ({ cue, page }) => {
  await aboutWorld(cue, page);
  await openAbout(page, "pick:d1", "d1", "Reply box loses focus after Send", "The header gets ten new layouts to choose from.", "cue");
  const designs = about(page).locator(`a[data-href="${CANVAS}"]`);
  await expect(designs).toHaveText("Open the designs ↗");
  const card = reader(page).locator(".inb-qa");
  await expect(card.locator(".qtext")).toContainText("Which one of the ten do you like, 1 to 10?");
  await expect(card.locator(".qc-opt .qc-lt")).toHaveText(Array.from({ length: 10 }, (_, k) => String(k + 1)));
  await expect(card.locator(".qc-opt .qc-d")).toHaveText(Array.from({ length: 10 }, (_, k) => `Option ${k + 1}, in the designs`));
  if (process.env.OUT) {
    await page.screenshot({ path: `${process.env.OUT}/inbox-about-pick-light.png` });
    await scheme(page, "dark");
    await page.screenshot({ path: `${process.env.OUT}/inbox-about-pick-dark.png` });
    await scheme(page, "light");
  }
  // The designs open as any link does (the window's a[data-href] rule): the Inbox's clicks leave it be.
  await designs.click();
  expect((await cue.called("open_link", { url: CANVAS })).args.url).toBe(CANVAS);
});

test("an item with no words for its options says where each one is described", async ({ cue, page }) => {
  await aboutWorld(cue, page);
  await cue.change((st) => { st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d1").designs = ""; });
  await rowOf(page, "pick:d1").click();
  await expect(about(page).locator("a[data-href]")).toHaveCount(0);
  await expect(reader(page).locator(".qc-opt .qc-d").first()).toHaveText("Option 1, described on the item");
});

test("a holder's question in its own chat says what its item is about, from what you'll see", async ({ cue, page }) => {
  await aboutWorld(cue, page);
  await openAbout(page, "said:d2", "d2", "Quick phrases at the right of Send", "Quick phrases sit at the right of Send.", "cue");
  await expect(about(page).locator("a[data-href]")).toHaveCount(0);
  await expect(reader(page).locator(".inb-qa .qtext")).toContainText("Does it look right?");
});

test("a permission from a Desk session says what the item it holds is about", async ({ cue, page }) => {
  await aboutWorld(cue, page);
  await openAbout(page, "ask:p-rm", "d5", "Hosted sessions can't open the canvas", "Hosted sessions get a working Open the canvas button.", "cue");
  await expect(reader(page).locator(".inb-req")).toContainText("rm -rf build/");
});

test("the Desk lead's ASK card says what its item is about", async ({ cue, page }) => {
  await aboutWorld(cue, page);
  await openAbout(page, "ask:n-focus-ask", "d4", "Rail dot blinks for a reply you didn't send", "The rail dot blinks only for a reply you didn't send.", "cue");
});

test("the Desk lead's question names an item: what it's about, and its link opens", async ({ cue, page }) => {
  await aboutWorld(cue, page);
  await openAbout(page, "rec:desk:cue:msg:7", "d6", "Tidy the Settings copy", "The Settings screen's words, rewritten plain.", "cue");
  const link = reader(page).locator(`.inb-qa .qtext a[data-href="${DRAFTS}"]`);
  await expect(link).toHaveText(DRAFTS);
  // The item number is still a link to it.
  await expect(reader(page).locator('.inb-qa .qtext a[data-desk-chk-item="d6"]')).toHaveText("#d6");
  if (process.env.OUT) {
    await page.screenshot({ path: `${process.env.OUT}/inbox-about-lead-light.png` });
    await scheme(page, "dark");
    await page.screenshot({ path: `${process.env.OUT}/inbox-about-lead-dark.png` });
    await scheme(page, "light");
  }
  await link.click();
  expect((await cue.called("open_link", { url: DRAFTS })).args.url).toBe(DRAFTS);
});

test("a lead's needs message naming an item of another Desk says what it's about, and opens it on its Desk", async ({ cue, page }) => {
  await aboutWorld(cue, page);
  await openAbout(page, "rec:desk:cue:needs:2", "w1", "Launch page draft", "A first draft of the launch page.", "website");
  await about(page).locator('[data-inb-item="w1"]').click();
  await expect.poll(() => page.evaluate(() => view)).toBe("desk");
});

test("an item whose bare options Cue sent back to its holder shows no row until they're explained", async ({ cue, page }) => {
  await aboutWorld(cue, page);
  await expect(rowOf(page, "pick:d1")).toHaveCount(1);
  await expect(rowOf(page, "pick:d3")).toHaveCount(0);
  await cue.change((st) => { st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d3").pick_held = false; });
  await expect(rowOf(page, "pick:d3")).toHaveCount(1);
});
