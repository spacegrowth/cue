// The Machines window on a machine with many sessions (#1480): the sessions there under a label, those working now
// listed, all of them folded behind a count and scrolling in their own box; the window never runs off the screen.
// Reachable and Ready have the green dot, whatever the window's Color.
import { test, expect } from "./cue.mjs";

test("This Mac with 150 sessions: a labelled count, the working ones listed, the rest folded and scrolling; green dots", async ({ cue, page }, info) => {
  await cue.open("many-sessions");
  await cue.change((st) => {
    const base = st.sessions[0];
    for (let n = 0; n < 150; n++) st.sessions.push({ ...base, session_id: `many-${n}`, name: `old-session-${n}`, machine: "", state: "idle" });
    for (const n of [0, 1]) st.sessions.push({ ...base, session_id: `busy-${n}`, name: `busy-session-${n}`, machine: "", state: "working" });
  });
  await page.locator("[data-new-menu]").click();
  await page.locator("[data-mw-open]").click();
  const win = page.locator(".mw-d");
  await win.locator('[data-mw-pick=""]').click();
  await expect(win.locator(".mw-h")).toContainText("This Mac");
  await page.screenshot({ path: info.outputPath("machines-this-mac.png") });

  const using = win.locator(".mw-using");
  await expect(using.locator(".mw-k").first()).toHaveText("Sessions there");
  await expect(using).toContainText("2 working");
  await expect(using.locator(".mw-run-now")).toContainText("busy-session-0");
  await expect(using.locator(".mw-run-now")).not.toContainText("old-session-1");
  // All of them behind one line with the count, folded until clicked; open, they scroll in their own box.
  const all = using.locator("details.mw-run-all");
  await expect(all.locator("summary")).toContainText(/All \d+ sessions there/);
  await expect(all).not.toHaveAttribute("open", "");
  await all.locator("summary").click();
  const box = all.locator(".mw-run-list");
  await expect(box).toContainText("old-session-149");
  expect(await box.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
  // Nothing runs past the window's foot: the pane scrolls, and the opened list comes into view inside it.
  await box.scrollIntoViewIfNeeded();
  const wb = await win.boundingBox(), bb = await box.boundingBox();
  expect(bb.y + bb.height).toBeLessThanOrEqual(wb.y + wb.height + 1);
  await page.screenshot({ path: info.outputPath("machines-this-mac-open.png") });

  // A session changing draws the window again: the list you opened stays open (in a full test run one redraw came
  // between the click and the check, and the list was folded again).
  await cue.change((st) => { st.sessions.find((s) => s.session_id === "many-3").state = "working"; });
  await expect(using).toContainText("3 working");
  await expect(all).toHaveAttribute("open", "");
  expect(await box.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);

  // Ready (This Mac) has the green dot.
  const green = await win.locator(".mw-h .mw-dot").evaluate((el) => getComputedStyle(el).backgroundColor);
  expect(green).toBe("rgb(26, 127, 55)");
});
