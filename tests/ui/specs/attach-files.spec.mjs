// A CSV or another file goes with your message by the same paperclip as pictures (#2014): picked, dropped or pasted,
// it shows in the box by its name with × to take it off; a kind Cue doesn't take is refused by name; sent, and on an
// item's page, it shows by its name, never as a broken picture.
import { test, expect, openDesk } from "./cue.mjs";

const CSV = "a,b\n1,2\n";
const qaLine = '.dk-qa [data-qa="line"]';

/** Files dropped on the Desk's add line, as Finder drops them. */
const drop = (page, files) => page.evaluate(({ files, sel }) => {
  const dt = new DataTransfer();
  for (const f of files) dt.items.add(new File([f.body], f.name, { type: f.type }));
  const el = document.querySelector(sel);
  for (const type of ["dragover", "drop"]) el.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: dt }));
}, { files, sel: qaLine });

/** A paste into the add line: files and/or words, as the web view hands them over. True when it pasted as text. */
const paste = (page, { files = [], text = "" }) => page.evaluate(({ files, text, sel }) => {
  const dt = new DataTransfer();
  for (const f of files) dt.items.add(new File([f.body], f.name, { type: f.type }));
  if (text) dt.setData("text/plain", text);
  return document.querySelector(sel).dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));
}, { files, text, sel: qaLine });

test("the paperclip picks a CSV: in the box by its name, × takes it off, and it goes with the item", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const qa = page.locator(".dk-qa");
  const clip = qa.locator("[data-attach]");
  await expect(clip).toHaveAttribute("aria-label", "Attach a picture or file");
  await expect(clip.locator("svg path")).toHaveCount(1);   // the paperclip, one stroke
  await expect(page.locator("[data-attach][title]")).toHaveCount(0);
  const pick = async (file) => {
    const chooser = page.waitForEvent("filechooser");
    await clip.click();
    const c = await chooser;
    expect(c.isMultiple()).toBe(true);
    await c.setFiles(file);
  };
  await pick({ name: "Q3 sales.csv", mimeType: "text/csv", buffer: Buffer.from(CSV) });
  await expect(qa.locator(".chip-file .chip-name")).toHaveText("Q3 sales.csv");
  await expect(qa.locator(".chip img")).toHaveCount(0);
  await qa.locator('.chip-file [aria-label="Remove Q3 sales.csv"]').click();
  await expect(qa.locator(".chip")).toHaveCount(0);
  // The picker offers the kinds Cue takes.
  const accept = await page.evaluate(() => picker.accept);
  for (const k of ["image/*", ".csv", ".tsv", ".txt", ".md", ".json", ".yaml", ".log", ".pdf", ".xlsx"]) expect(accept.split(",")).toContain(k);
  // A .md often comes with no type: it goes as text/markdown.
  await pick({ name: "notes.md", mimeType: "", buffer: Buffer.from("# hi") });
  await expect(qa.locator(".chip-file .chip-name")).toHaveText("notes.md");
  const line = qa.locator('[data-qa="line"]');
  await line.fill("Read my notes");
  await line.press("Enter");
  const call = await cue.called("desk_add", { project: "cue", kind: "", title: "Read my notes" });
  expect(call.args.images.map((i) => [i.name, i.mime, i.data])).toEqual([["notes.md", "text/markdown", `data:text/markdown;base64,${Buffer.from("# hi").toString("base64")}`]]);
});

test("dropped: a CSV and a picture are taken, a zip is refused with its name", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const qa = page.locator(".dk-qa");
  await drop(page, [{ name: "data.csv", type: "text/csv", body: CSV }, { name: "tools.zip", type: "application/zip", body: "PK" }, { name: "shot.png", type: "image/png", body: "\x89PNG" }]);
  await expect(qa.locator(".chip")).toHaveCount(2);
  await expect(qa.locator(".chip-file .chip-name")).toHaveText("data.csv");
  await expect(qa.locator('.chip img[alt="shot.png"]')).toHaveCount(1);
  await expect(qa.locator(".chip-count")).toHaveText("2 attached");
  await expect(page.locator(".toast")).toContainText("tools.zip can't be attached: Cue takes pictures, CSV, TSV, text, Markdown, JSON, YAML, log, PDF and Excel files");
});

test("pasted: a CSV file is attached, words paste as words, and a file copied in Finder comes from the Mac", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const qa = page.locator(".dk-qa");
  expect(await paste(page, { files: [{ name: "data.tsv", type: "text/tab-separated-values", body: "a\tb" }] })).toBe(false);
  await expect(qa.locator(".chip-file .chip-name")).toHaveText("data.tsv");
  expect(await paste(page, { text: "just words" }), "plain text pastes as it did").toBe(true);
  // Neither a file nor words from the web view: the files copied in Finder, as Cue read them; one it doesn't take refused.
  await cue.override("clipboard_files", () => [
    { name: "report.pdf", mime: "application/pdf", size: 4, data: "data:application/pdf;base64,JVBERg==" },
    { name: "movie.mov", mime: "", size: 9, data: null },
  ]);
  expect(await paste(page, {})).toBe(false);
  await expect(qa.locator(".chip-file .chip-name")).toHaveText(["data.tsv", "report.pdf"]);
  await expect(page.locator(".toast")).toContainText("movie.mov can't be attached");
  expect(await cue.calls("clipboard_image")).toHaveLength(0);
});

test("on an item's page an attached CSV shows by its name and opens as a file, never a broken picture", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const id = await page.evaluate(() => deskOf("cue").items[0].id);
  await cue.change((st, id) => {
    Object.assign(st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === id),
      { images: ["/Users/me/.cue/uploads/kept/1797953348002-0-Q3-sales.csv"], holder: null });
  }, id);
  await page.locator(`[data-desk-item="${id}"]`).click();
  const file = page.locator(".dk-right .dkn-iadded .thumbs .thumb-file");
  await expect(file).toHaveText("Q3-sales.csv");
  await expect(page.locator(".dk-right .dkn-iadded .thumbs img")).toHaveCount(0);
  await expect(file).toHaveAttribute("data-path", "/Users/me/.cue/uploads/kept/1797953348002-0-Q3-sales.csv");
});
