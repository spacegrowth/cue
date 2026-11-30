// The Cue update's log reads as a terminal shows it (#991): a progress line redrawn with carriage returns is its last
// text, and a compiler's marker lines ("^^^^", "|") are left out, on its row and in its output. A click opens it in the
// chat's Scripts tab in the view any script has there, its output the whole log at its end.
import { test, expect, openDesk } from "./cue.mjs";

const LOG = [
  "self-install of 91867c1e90 (desk-1) from the repo",
  "step: building",
  "   Compiling serde v1.0.200\r   Compiling tokio v1.40.0\r   Compiling cue v0.1.90 (src-tauri)",
  "error[E0425]: cannot find function `diff_for_view`",
  "   --> src/ipc/loops.rs:416:35",
  "    |",
  "416 |         Ok(crate::changes::loops::diff_for_view(&base))",
  "    |                                   ^^^^^^^^^^^^^",
  "",
  "    Building [=====>      ] 120/400\r    Building [==========> ] 380/400",
  "                                   ^^^^^^^^^^^^^",
].join("\n");

test("the update's row and its Scripts-tab view read its log as a terminal does (#991)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const sp = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  await cue.change((st, log) => { st.desk.install_log = log; st.desk.install = { step: "building", tag: "desk-1", at: Date.now(), began: Date.now() - 60000, items: [], line: log.split("\n").slice(-2).join("\n"), log: "" }; }, LOG);
  const row = sp.locator('.ag-board [data-key="cue-install"]');
  // Its newest line that says something, its progress at its last redraw: not the markers under it.
  await expect(row.locator(".bg-tail")).toHaveText("    Building [==========> ] 380/400");

  await row.click();
  // On the Desk the view fills the page in the chat's place (desk/page.js deskReader, b7d670dd55): the Scripts tab shows
  // again, picked, on ‹ Scripts.
  // The view every script has: ‹ Scripts, its mark and name, SCRIPT, running; no Stop (it's no session's).
  const head = page.locator(".dk-right .bg-view-head");
  await expect(head.locator("[data-helper-back]")).toHaveText("‹Scripts");
  await expect(head.locator(".ag-kind")).toHaveText("SCRIPT");
  await expect(head).toContainText("Cue update");
  await expect(page.locator('.dk-right [data-ag-wake="stop"]')).toHaveCount(0);
  // Its output: the whole log, each progress line at its last text, no marker lines.
  const out = page.locator(".dk-right .bg-view-out > div");
  await expect(out).toHaveText([
    "self-install of 91867c1e90 (desk-1) from the repo",
    "step: building",
    "   Compiling cue v0.1.90 (src-tauri)",
    "error[E0425]: cannot find function `diff_for_view`",
    "   --> src/ipc/loops.rs:416:35",
    "416 |         Ok(crate::changes::loops::diff_for_view(&base))",
    "    Building [==========> ] 380/400",
  ]);
  await expect(out.filter({ hasText: /^\s*\^+\s*$/ })).toHaveCount(0);
  // At its end.
  const end = await page.locator(".dk-right .bg-view-out").evaluate((el) => {
    const box = el.closest("[data-bg-scroll], .dk-rd") || el;
    return box.scrollHeight - box.scrollTop - box.clientHeight < 4;
  });
  expect(end).toBe(true);
  await expect(page.locator(".dk-right [title]")).toHaveCount(0);
  await head.locator("[data-helper-back]").click();
  await expect(sp.locator('[data-desk-c-stab="scripts"]')).toHaveAttribute("aria-selected", "true");
});
