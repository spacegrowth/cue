// An item no session has now (#1147: paused with its session closed, never started, a dropped one's kept copy) opens
// the same page as one with a session: its header with where it stands and its ⋯, the one tab row (Chat, Activity,
// Decisions, Agents, Scripts, Files) and the box. Its Chat is every session's work on it, oldest first with a hand-off
// band between and a quiet line where it stops; one no session ever had starts with what it was added with.
import { test, expect, openDesk } from "./cue.mjs";
import { openMore } from "./desk.mjs";

const TABS = [/^Chat/, /^Activity/, /^Decisions/, /^Agents/, /^Scripts/, /^Files/];
/** What the chat shows, top to bottom: "band" for a hand-off, else each message's words. */
const shown = (chat) => chat.evaluate((c) => [...c.querySelectorAll(".dk-hoff, .cv-you-text, .cv-agent .cv-text, .cv-agent .msg")].filter((e) => !e.parentElement.closest(".cv-agent .msg")).map((e) => e.classList.contains("dk-hoff") ? "band" : e.textContent.trim()));

test("a paused item with no session: its header, Resume in its ⋯, the six tabs, and both sessions' work oldest first", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const H = 3600e3, t = Date.now(), it = st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5");
    // Its second session is closed (not among Cue's sessions); the first ended before it.
    Object.assign(it, { state: "paused", paused: [Math.floor(t / 1000), "you paused it"], holder: { kind: "session", sid: "gone-b", name: "cue-d5-2" },
      former_holders: ["gone-a"], stints: [{ sid: "gone-a", from: t - 9 * H, until: t - 5 * H }, { sid: "gone-b", from: t - 4 * H, until: t - 1 * H }] });
  });
  await cue.override("session_log", ({ sessionId }) => {
    const H = 3600e3, t = Date.now();
    if (sessionId === "gone-a") return [{ at_ms: t - 9 * H + 1000, role: "you", text: "First ask on the canvas." }, { at_ms: t - 8 * H, role: "agent", text: "First session found the opener." }];
    if (sessionId === "gone-b") return [{ at_ms: t - 4 * H + 1000, role: "you", text: "Second ask: finish it." }, { at_ms: t - 2 * H, role: "agent", text: "Second session half done." }];
    return [];
  });
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const right = page.locator(".dk-right .dkn-sp[data-desk-page=\"item\"]");
  // Where it stands on the quiet line under the title (#1788), not beside it.
  await expect(right.locator(".dkh-r .dkh-st")).toHaveCount(0);
  await expect(right.locator(".dkh-m")).toContainText("Paused");
  await expect(right.locator(".dkn-stab")).toHaveText(TABS);
  // Drop this item and Resume in its ⋯, not big buttons beside the title.
  await expect(right.locator('.dkh-acts > .dk-acts > [data-desk-act="drop"]')).toHaveCount(0);
  await openMore(right);
  await expect(right.locator(".dk-moremenu [role='menuitem']")).toHaveText(["Resume", "Park", "Drop this item"]);
  await page.keyboard.press("Escape");
  const chat = right.locator(".dk-chat");
  await expect(chat).toContainText("Second session half done.");
  const all = await shown(chat);
  const at = (w) => all.findIndex((x) => x.includes(w));
  expect(at("First ask on the canvas.")).toBeGreaterThanOrEqual(0);
  expect(at("First ask on the canvas.")).toBeLessThan(at("First session found the opener."));
  expect(at("First session found the opener.")).toBeLessThan(at("band"));
  expect(at("band")).toBeLessThan(at("Second ask: finish it."));
  expect(at("Second ask: finish it.")).toBeLessThan(at("Second session half done."));
  // One band, between the two; none after the last, which ends on a quiet line.
  await expect(chat.locator(".dk-hoff")).toHaveCount(1);
  // Named as the item knows them: its own last session by its name, one nothing names any more plainly.
  await expect(chat.locator(".dk-hoff-a")).toHaveText("Handed off from an earlier session to cue-d5-2");
  await expect(chat.locator(".dkn-inow")).toHaveText("Paused · no session on it now");
  // No fallback list.
  await expect(right).not.toContainText("Added with");
  await expect(right.locator(".dkn-ibare")).toHaveCount(0);
  // Activity: the item's own.
  await right.locator(".dkn-stab", { hasText: "Activity" }).click();
  await expect(right.locator(".dkn-sact")).toBeVisible();
  // The box at the foot.
  await expect(right.locator(".composer textarea")).toHaveCount(1);
});

test("an item no session ever had: the same header and tabs, its Chat starts with what it was added with", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const it = st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d6");
    Object.assign(it, { words: "Add a **dark mode** toggle to Settings.", see: "The toggle flips the theme." });
  });
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d6"]').first().click();
  const right = page.locator(".dk-right .dkn-sp[data-desk-page=\"item\"]");
  await expect(right.locator(".dkh")).toBeVisible();
  await expect(right.locator(".dkn-stab")).toHaveText(TABS);
  const first = right.locator(".dk-chat .dkn-iadded");
  await expect(first).toContainText("Add a dark mode toggle to Settings.");
  await expect(first.locator(".dkn-isee")).toContainText("The toggle flips the theme");
  await expect(first).toContainText("Added it");
  await expect(right.locator(".dk-chat .dk-hoff, .dk-chat .dkn-inow")).toHaveCount(0);
  await expect(right).not.toContainText("Added with");
  await expect(right.locator(".composer textarea")).toHaveCount(1);
});

test("a dropped item's kept copy with its session ended: the same page, Reopen at its foot and Remove in its bar", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    const at = Date.now() - 120000;
    st.desk.projects.find((x) => x.project === "cue").kept = [{ id: "k1", title: "Old idea, dropped", project: "cue", repo: "/r/cue", path: "/r/cue/.claude/worktrees/kept-k1", branch: "desk/k1", base: "abc1234", at,
      item: { id: "k1", project: "cue", kind: "feature", title: "Old idea, dropped", see: "The idea shows", done_when: "", state: "dropped", holder: { kind: "session", sid: "gone-k", name: "cue-k1" }, stints: [], created: Math.floor(at / 1000) - 600, updated: Math.floor(at / 1000) } }];
  });
  await cue.override("session_log", ({ sessionId }) => (sessionId === "gone-k" ? [{ at_ms: Date.now() - 300000, role: "agent", text: "Kept copy's work." }] : []));
  await page.locator('.dkn-items .dk-kept[data-kept="k1"] .dk-kept-t').click();
  const right = page.locator(".dk-c > .dk-right");
  await expect(right.locator(".dkn-stab")).toHaveText(TABS);
  await expect(right.locator(".dk-chat")).toContainText("Kept copy's work.");
  // Where its work is kept, at the top of its Activity (#1788).
  await right.locator(".dkn-stab", { hasText: "Activity" }).click();
  await expect(right.locator(".dkn-sact .dkn-ibkept")).toContainText("/r/cue/.claude/worktrees/kept-k1 on desk/k1");
  await right.locator(".dkn-stab", { hasText: "Chat" }).click();
  await expect(right.locator('.dk-closed [data-desk-act="pickup_kept"]')).toHaveText("Reopen");
  const remove = right.locator('.dkh-acts [data-desk-act="remove_kept"]');
  await expect(remove).toHaveText("Remove");
  await remove.click();
  await expect(remove).toHaveText("Remove it and its work");
  await right.locator('.dk-closed [data-desk-act="pickup_kept"]').click();
  await cue.called("desk_item_act", { id: "k1", act: "pickup_kept" });
});

test("#1260: an item nobody holds keeps what you type, marked waiting, till a session takes it", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d6"]').first().click();
  const right = page.locator(".dk-right .dkn-sp[data-desk-page=\"item\"]");
  const box = right.locator(".composer textarea");
  await expect(box).toHaveAttribute("placeholder", "No session yet. Your message goes to whoever takes this item");
  await box.fill("Use 8px, not 6");
  await box.press("Enter");
  await cue.called("desk_item_act", { id: "d6", act: "note", text: "Use 8px, not 6" });
  expect(await cue.calls("desk_send")).toHaveLength(0);
  // Kept on the item, with its waiting mark, after a redraw too.
  const waiting = right.locator(".dk-chat [data-desk-waiting]");
  await expect(waiting).toHaveCount(1);
  await expect(waiting).toContainText("Use 8px, not 6");
  await expect(waiting.locator(".ml-words")).toHaveText("Waiting · goes to the session that takes this item");
  await expect(box).toHaveValue("");
  // A session takes it, and the hub hands your words over (route.rs deliver_kept_notes): the mark goes, its chat has them.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue"), it = d.items.find((i) => i.id === "d6");
    const step = d.decisions.find((c) => c.item_id === "d6" && c.delivery?.went === "waiting");
    const message = `About #d6 (${it.title}): Use 8px, not 6`;
    Object.assign(step.delivery, { session_id: "site", text: message, went: "sent" });
    step.why = "to site";
    Object.assign(it, { holder: { kind: "session", sid: "site", name: "site" }, state: "working", notes_waiting: [] });
    const s = st.sessions.find((x) => x.session_id === "site");
    s.thread = [...(s.thread || []), { role: "you", text: message, at_ms: Date.now() }];
  });
  await expect(page.locator(".dk-right [data-desk-waiting]")).toHaveCount(0);
  await expect(page.locator(".dk-right .dk-chat")).toContainText("Use 8px, not 6");
});
