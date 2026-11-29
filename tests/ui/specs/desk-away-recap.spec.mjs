// The "While you were away" card in the lead's chat (#961): only the latest time away, only when it ended today, and
// folded to one line (when, how long, counts, how many calls are left) until you open it. Earlier times away stay in
// the Away tab, not in the middle of today's chat.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const H = 60 * 60 * 1000;
const call = (id, text, hoursAgo) => ({ id, item_id: "d5", text, why: "it blocks the rest", at: Math.floor((NOW - hoursAgo * H) / 1000), undo: "can" });

test("the lead's chat keeps one Away recap, today's, folded to its line; an earlier day's doesn't show (#961)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 900 });
  await cue.open("desk");
  await openDesk(page);
  const today = { id: "away-3", desk: "cue", since: NOW - 50 * 60 * 1000, end: NOW - 10 * 60 * 1000, until: null, budget: null, spent: 0, ended: "",
    items: [{ id: "d3", kind: "bug", title: "Search stays centred", from: "working", to: "done" }],
    calls: [call("k1", "Header first", 0.6), call("k2", "Kept the old name", 0.4)], held: [] };
  // Six days ago, like the Nov 23 one in a Nov 29 chat: inside the old week window, its calls never closed.
  const before = { id: "away-2", desk: "cue", since: NOW - 6 * 24 * H - H, end: NOW - 6 * 24 * H, until: null, budget: null, spent: 0, ended: "",
    items: [], calls: [call("k0", "Older call", 6 * 24 + 0.5)], held: [] };
  await cue.change((st, log) => { st.desk.projects.find((p) => p.project === "cue").away_log = log; }, [today, before]);

  const chat = page.locator(".dk-chat");
  const cards = chat.locator(".dk-awc");
  await expect(cards).toHaveCount(1);
  await expect(chat).not.toContainText("Older call");
  // Folded: its one line, no calls, no Keep all.
  const head = cards.locator(".dk-awc-h");
  await expect(head).toHaveAttribute("aria-expanded", "false");
  await expect(head).toHaveText(/While you were away\d\d:\d\d – \d\d:\d\d · 40m · 1 moved · 2 calls · 2 left$/);
  await expect(cards.locator(".dk-awc-mark, .dk-awc-f")).toHaveCount(0);
  // Opened: every call, with Keep all; and folded again.
  await head.click();
  await expect(head).toHaveAttribute("aria-expanded", "true");
  await expect(cards.locator(".dk-awc-mark")).toHaveCount(2);
  await expect(cards.getByRole("button", { name: "Keep all" })).toBeVisible();
  await head.click();
  await expect(cards.locator(".dk-awc-mark")).toHaveCount(0);

  // With only the earlier day's left, no card at all; it's still in the Away tab.
  await cue.change((st, log) => { st.desk.projects.find((p) => p.project === "cue").away_log = log; }, [before]);
  await expect(chat.locator(".dk-awc")).toHaveCount(0);
  await page.locator('.dk-right .dk-tab[data-desk-tab="away"]').click();
  await expect(page.locator(".dk-away-log .dk-al")).toHaveCount(1);
});
