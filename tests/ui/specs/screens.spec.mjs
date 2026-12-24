// The main screens, each a screenshot compared with its baseline (shots.mjs). The clock is frozen at the
// scenarios' NOW and nothing animates (?still=1), so a screen draws the same pixels every run.
import { test, expect, openDesk } from "./cue.mjs";
import { compareShot } from "./shots.mjs";
import { pillProblems } from "./pills.mjs";
import { stampSteps } from "./desk-steps.mjs";

// The smallest the window goes (tauri.conf.json minWidth; Cue has no phone layout of its own).
const NARROWEST = { width: 900, height: 600 };
const SETTINGS_TABS = ["general", "agents", "chat", "voice", "insights", "usage"];

/** Opens a session's chat from its card in Waiting. */
const openCard = (page, id) => page.locator(`.nrow[data-big="${id}"]`).click();
const openSettings = async (page, tab) => {
  await page.keyboard.press(",");
  await page.locator(`[data-act="set-tab"][data-tab="${tab}"]`).click();
  await expect(page.locator(`[data-act="set-tab"][data-tab="${tab}"]`)).toHaveAttribute("aria-selected", "true");
};
/** world-team's ask (hub, a teammate of the lead), and its lead's chat with the team open. */
const TEAM_ASK = "n1793984390004";
/** The lead's chat, hub's ask on its row in the agents list on the box (Deny and Allow on the row). */
const ASK_ROW = '.ag-board .ag-row.need [data-act="allow"]';
const openTeam = async (page) => { await openCard(page, TEAM_ASK); await page.locator(ASK_ROW).waitFor(); };
/** hub's ask answered, its answer's state back (drawn before the shot is measured). */
const answerTeam = async (page) => {
  await page.locator(ASK_ROW).click();
  await page.waitForFunction((id) => !state.items.some((i) => i.id === id), TEAM_ASK);
  await expect(page.locator(".ag-board .ag-row.need")).toHaveCount(0);
};
/** The Agents tab, the crew's done ones unfolded under its Crew line. */
const crewDone = async (page) => { await page.locator('.stab[data-bg-tab="agents"]').click(); await page.locator('.bg-slot .ag-pick', { hasText: "All" }).click(); };
/** Text dropped on `sel`, as a selection dragged there drops it. */
const dropOn = (page, sel, text) => page.evaluate(([sel, text]) => {
  const dt = new DataTransfer();
  dt.setData("text/plain", text);
  const el = document.querySelector(sel);
  for (const type of ["dragover", "drop"]) el.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: dt }));
}, [sel, text]);

/** A finished question's answer as Cue cuts it (desk/hub/lead/item_lines.rs answer_lines): four lines, " …" for more. */
const CHECK_ANSWER = "Quick phrases go at the right of Send, as the mock shows.\nMore opens the rest in a menu over the box.\nNothing moves on a narrow window: the row wraps under the box.\nThe phrase list is the one Settings already keeps. …";
// A laptop's window (#734's review: every mock was drawn at 2560 wide).
const LAPTOP = { width: 1440, height: 900 };
/** The Desk open on cue, its items' steps timed (desk-steps.mjs), each with its strip. */
const deskLayout = async (page) => {
  await openDesk(page);
  await stampSteps(page);
  await page.locator('.dkn-card .dkn-row[data-desk-item="d3"] .dkn-ks .cur').waitFor();
};
/** The new layout drawn: its sessions, Items' card, Up next and Done today. */
/** Hands-free on the Desk lead's line (#1890), reading the lead's reply: the outlined "Reading 2/3" pill with its bars,
 *  "Reading" over the box. Turned on in Settings, the headset tapped, a reply come in, its first sentence said. */
const handsFreeReading = async (page) => {
  await openDesk(page);
  await page.evaluate(() => invoke("set_setting", { key: "voice.hands_free", value: true }));
  await page.locator(".field-lead [data-hf]").waitFor();
  await page.locator(".field-lead [data-hf]").click();
  await page.evaluate(() => {
    const s = CueBridge.world.state.sessions.find((x) => x.session_id === "lead");
    s.thread.push({ role: "agent", text: "Two items are still going. One asks you about the gap. Everything else is ready.", at_ms: Date.now() });
    Object.assign(s, { state: "idle", doing: "" });
    CueBridge.emit("state", CueBridge.world.snapshot());
  });
  await page.locator(".field-lead .hf-read").waitFor();
  await page.evaluate(() => listenUtter.onend());
};
const deskLayoutDrawn = async (p) => { await p.locator(".dk-c .dkn-side").waitFor(); await p.locator(".dk-c .dkn-card .dkn-row").first().waitFor(); await p.locator('.dk-c [data-dkn-drawer="done"]').waitFor(); };

/** name → { scenario, flags, viewport, setup(page): what to open, done(page): what's on screen once it's drawn } */
const SCREENS = {
  "board-empty": { scenario: "board-empty", done: (p) => p.locator(".switch-view").waitFor() },
  "board-waiting": { scenario: "board-waiting", done: (p) => p.locator('.nrow[data-big="n6"]').waitFor() },
  "many-sessions": { scenario: "many-sessions", done: (p) => p.locator('.nrow[data-big="mi0"]').waitFor() },
  "chat-long-thread": { scenario: "board-waiting", setup: (p) => openCard(p, "n1"), done: (p) => p.locator(".active-pane pre").first().waitFor() },
  ...Object.fromEntries(SETTINGS_TABS.map((tab) => [`settings-${tab}`, { scenario: "board-waiting", setup: (p) => openSettings(p, tab), done: (p) => p.locator(".sheet .set-row, .sheet .set-group").first().waitFor() }])),
  "insights": { scenario: "board-waiting", setup: (p) => p.locator('[data-view="insights"]').click(), done: (p) => p.waitForFunction(() => CueBridge.called("insights_summary").some((c) => "result" in c)) },
  "shelf-parked": { scenario: "parked-ended", setup: (p) => p.locator('[data-shelf="parked"]').click(), done: (p) => p.locator('.prow.parked[data-session="guide"]').waitFor() },
  "shelf-closed": { scenario: "parked-ended", setup: (p) => p.locator('[data-shelf="closed"]').click(), done: (p) => p.locator('.prow.closed[data-session="lost2"]').waitFor() },
  "sessions-view": { scenario: "parked-ended", setup: async (p) => { await p.locator('[data-shelf="parked"]').click(); await p.locator('.sec-parked [data-lv="all"]').click(); }, done: (p) => p.locator('[data-sid="q2"]').first().waitFor() },
  // A hosted lead's crew (docs/dev/cue-teams.md §4; world-team), its rows in the agents list on the message box (since
  // afc989f8e3, which replaced the crew's tray; its one-line closed tray had no successor, so that shot went too).
  // team-ask: hub's ask on its row (Deny and Allow), handoff and docs settled by Cue, the done ones not listed.
  // team-dark: the same, dark. team-open: that ask answered, the Agents tab with the crew's done ones unfolded.
  // team-review: handoff's review unfolded in Cue's bubble in Activity. team-diff: skill's Diff (from its row in the
  // Agents tab) opens its files over the page. team-commit-main: Commit on docs refused (its folder is on main), the
  // reason under its row.
  "team-ask": { scenario: "world-team", setup: (p) => openTeam(p), done: async (p) => { await p.locator(ASK_ROW).waitFor(); await expect(p.locator(".act-card")).toHaveCount(0); } },
  "team-dark": { scenario: "world-team", setup: async (p) => { await p.emulateMedia({ colorScheme: "dark" }); await openTeam(p); }, done: (p) => p.locator(ASK_ROW).waitFor() },
  "team-open": {
    scenario: "world-team",
    setup: async (p) => { await openTeam(p); await answerTeam(p); await crewDone(p); },
    done: (p) => p.locator(".bg-slot .ag-list .ag-row", { hasText: "skill" }).waitFor(),
  },
  "team-review": {
    scenario: "world-team",
    setup: async (p) => { await openTeam(p); await p.locator('.stab[data-bg-tab="activity"]').click(); await p.locator(".bg-slot .cue-you", { hasText: "Asked for handoff's review" }).locator('[data-ask-open$=":review"]').click(); },
    done: (p) => p.locator(".cue-you .mg-full", { hasText: "Recommendation" }).waitFor(),
  },
  // team-diff: skill's Diff (one of its files in another repo, site) opens its files over the page.
  // session-diff: a session's Files tab (the Desk's list), its count on the tab.
  "team-diff": {
    scenario: "world-team",
    setup: async (p) => {
      await openTeam(p);
      await p.evaluate(() => { CueBridge.world.session("lead").team.find((t) => t.name === "skill").files.push("/work/site/docs/team.md"); CueBridge.world.changed(0); });
      await crewDone(p);
      await p.locator(".bg-slot .ag-row", { hasText: "skill" }).locator('.ag-acts [data-mt-act="diff"]').click();
    },
    done: (p) => p.locator(".dov .dov-title", { hasText: "skill" }).waitFor(),
  },
  "session-diff": {
    scenario: "board-waiting",
    flags: "diff=1",
    setup: async (p) => { await openCard(p, "n1"); await p.locator('[data-stab=":diff"]', { hasText: "Files2" }).click(); },
    done: (p) => p.locator(".dv-body .ib-file code", { hasText: "src/board.ts" }).waitFor(),
  },
  "team-commit-main": {
    scenario: "world-team",
    // docs's review says commit with only a note (no change needed): on Ask me (on Handle it Cue commits it itself) its
    // row opens its findings, Commit among their buttons.
    setup: async (p) => {
      await p.evaluate(() => { CueBridge.world.session("lead").crew_commit = "wait"; CueBridge.world.changed(0); });
      await openTeam(p);
      await p.locator(".ag-board .ag-pick", { hasText: "Reviews" }).click();
      await p.locator('.ag-board .ag-w[data-key="ag:lead|id-docs"] .bg-name').click();
      await p.locator('.ag-fx-acts [data-mt-act="commit"][data-mt-agent="id-docs"]').click();
    },
    done: async (p) => { await p.locator(".mt-note", { hasText: "is on main" }).waitFor(); await p.locator('.mt-note [data-mt-act="branch"]').waitFor(); },
  },
  // How work goes out to the crew (ui/team_send.js). team-switch: Crew settings ▾ open from the lead's head, split on Always.
  // team-handout: a task dropped on the lead's card under Sessions, one of the files it names already rows's.
  "team-switch": {
    scenario: "world-team",
    setup: async (p) => { await openTeam(p); await answerTeam(p); await p.locator('[data-crew-menu="head:lead"]').click(); await p.locator('[data-team-sw="lead"][data-team-mode="on"]').click(); },
    done: async (p) => { await expect(p.locator(".team-sw button.on").first()).toHaveText("Always"); await p.waitForFunction(() => CueBridge.called("team_mode").some((c) => c.args?.mode === "on")); },
  },
  // The lead's ⋯ (#1869): "Cue Crew: Handle it" one plain row; clicked, the crew's settings in their pop-up, Ask me picked.
  "crew-more-row": {
    scenario: "world-team",
    setup: async (p) => { await openTeam(p); await answerTeam(p); await p.locator('.ap-head [data-more="lead"]').click(); },
    done: (p) => p.locator('.more-menu [data-crew-pop="lead"]', { hasText: "Cue Crew: Handle it" }).waitFor(),
  },
  "crew-pop": {
    scenario: "world-team",
    setup: async (p) => {
      await openTeam(p); await answerTeam(p);
      await p.locator('.ap-head [data-more="lead"]').click();
      await p.locator('.more-menu [data-crew-pop="lead"]').click();
      await p.locator('.crew-dialog [data-crew-commit="lead"][data-crew-mode="wait"]').click();
    },
    done: async (p) => { await expect(p.locator('.crew-dialog [data-crew-mode="wait"]')).toHaveClass(/on/); await expect(p.locator(".more-menu")).toHaveCount(0); },
  },
  // ⋯ → Add to a Desk… (#1869): the session's project's two Desks in their pop-up, on one of them.
  "desk-join": {
    scenario: "board-waiting",
    setup: async (p) => {
      await openCard(p, "n1");
      await p.locator('.active-pane [data-more="relay"]').waitFor();
      await p.evaluate(() => {
        const st = CueBridge.world.state, project = st.sessions.find((x) => x.session_id === "relay").project;
        const desk = (id, name, members) => ({ project: id, workspace_project: project, name, members, items: [], decisions: [], lead: null });
        st.desk = { ...(st.desk || {}), projects: [desk("desk-a", "relay-main", []), desk("desk-b", "relay-docs", [])] };
        CueBridge.emit("state", CueBridge.world.snapshot());
      });
      await p.locator('.active-pane [data-more="relay"]').click();
      await p.locator('.more-menu [data-desk-join="relay"]').click();
      await p.locator('.dj-dialog [data-project="desk-a"]').click();
    },
    done: (p) => p.locator(".dj-dialog", { hasText: "it stays on relay-main too" }).waitFor(),
  },
  "team-handout": {
    scenario: "world-team",
    setup: async (p) => { await openTeam(p); await answerTeam(p); await p.locator(".working[data-session='lead']").waitFor(); await dropOn(p, ".working[data-session='lead']", "Show the team's spend on the lead's card: ui/team.js and ui/board.js"); },
    done: (p) => p.locator(".ho .ho-by", { hasText: "rows is changing it" }).waitFor(),
  },
  // Gone quiet (src-tauri/src/sessions/quiet.rs). team-quiet: hub stuck 20 minutes (Resume / Stop), rows 20 minutes into
  // its test run (left to it). agents-quiet: names' background agents, h4 stuck, h7 in a long run.
  "team-quiet": {
    scenario: "world-team",
    setup: async (p) => {
      await openTeam(p);
      await answerTeam(p);
      await p.evaluate((ago) => {
        const st = CueBridge.world.state, lead = st.sessions.find((s) => s.session_id === "lead"), at = (n) => lead.team.find((t) => t.name === n);
        Object.assign(at("hub"), { quiet: "stuck", step_ms: st.now_ms - ago });
        Object.assign(at("rows"), { quiet: "tool", step_ms: st.now_ms - ago });
        CueBridge.emit("state", CueBridge.world.snapshot());
      }, 20 * 60_000);
    },
    done: (p) => p.locator(".ag-board .bg-meta", { hasText: "looks stuck" }).waitFor(),
  },
  // team-waits: what Cue sends the lead once it's free, on the members' rows (never in the chat): skill's review waits
  // (Skip), docs's commit ask waits (Cue commits it through its lead: files Cue never saw).
  "team-waits": {
    scenario: "world-team",
    setup: async (p) => {
      await openTeam(p);
      await answerTeam(p);
      await p.evaluate(() => {
        const st = CueBridge.world.state, lead = st.sessions.find((s) => s.session_id === "lead"), at = (n) => lead.team.find((t) => t.name === n);
        at("skill").state = "queued";
        Object.assign(at("docs"), { commit_wait_ms: st.now_ms - 60_000, files: [], stat: "" });
        st.review_queue = { lead: [{ exec: "team:lead:id-skill", name: "skill", at_ms: st.now_ms }] };
        CueBridge.emit("state", CueBridge.world.snapshot());
      });
    },
    done: async (p) => { await p.locator(".ag-board .bg-meta", { hasText: "review waits for the lead" }).waitFor(); await p.locator(".ag-board .bg-meta", { hasText: "Cue asks its lead to commit it" }).waitFor(); },
  },
  "agents-quiet": {
    scenario: "board-waiting",
    flags: "many=1",
    setup: (p) => p.evaluate(() => openSession("names")),
    // Its row, and the board's columns done scrolling to its card (opening a session scrolls them there).
    done: async (p) => {
      await p.locator('.ag-row[data-key="h:h4"] [data-ag-wake]').first().waitFor();
      await p.waitForFunction(() => {
        const at = [...document.querySelectorAll("*")].filter((e) => e.scrollHeight > e.clientHeight + 1).map((e) => e.scrollTop).join();
        const same = window.__scrollWas === at;
        window.__scrollWas = at;
        return same;
      }, null, { polling: 150 });
    },
  },
  "narrowest-window": { scenario: "board-waiting", viewport: NARROWEST, done: (p) => p.locator('[data-big="n6"]').first().waitFor() },
  // The Desk (#738, desk/c.js): at a laptop's size the sessions a strip of dots, the lead's chat,
  // Items' card with Up next and Done today side by side under it; dark with host-lead's chat open and Done today
  // folded; and the smallest window.
  "desk-layout-laptop": { scenario: "desk", viewport: LAPTOP, setup: (p) => deskLayout(p), done: deskLayoutDrawn },
  "desk-layout-laptop-dark": {
    scenario: "desk",
    viewport: LAPTOP,
    setup: async (p) => {
      await p.emulateMedia({ colorScheme: "dark" });
      await deskLayout(p);
      await p.locator('.dkn-side [data-desk-chat-of="host"]').click();
      await p.locator('[data-desk-c-fold="done"]').click();
    },
    done: async (p) => { await deskLayoutDrawn(p); await p.locator(".dk-c .dk-right .dkn-sp .dkh[data-desk-head=\"session\"]", { hasText: "host-lead" }).waitFor(); await p.locator('[data-desk-c-fold="done"][aria-expanded="false"]').waitFor(); },
  },
  "desk-layout-wide": { scenario: "desk", viewport: { width: 1800, height: 1095 }, setup: (p) => deskLayout(p), done: deskLayoutDrawn },
  "desk-layout-narrowest": { scenario: "desk", viewport: NARROWEST, setup: (p) => deskLayout(p), done: deskLayoutDrawn },
  // Its progress (#751): the strip (K, above) and the line along each row's foot (T), at a laptop's size and the
  // smallest window, light and dark.
  // A crew member's page (#1149): web-lead's search-centre at work, its lead's brief flat (no ground), its tabs Chat,
  // Decisions, Scripts and Files, the box to its lead at the foot.
  "desk-crew-member": {
    scenario: "desk",
    setup: async (p) => { await openDesk(p); await p.evaluate(() => deskShow({ kind: "crew", lead: "lead", agent: "id-search" })); },
    done: (p) => p.locator('.dk-right .dkn-crew[data-desk-page="crew"] .ag-brief').waitFor(),
  },
  // A finished question's Ready to check card in Activity (#1584): its answer's first lines under its title.
  "desk-check-answer": {
    scenario: "desk",
    viewport: LAPTOP,
    setup: async (p) => {
      await openDesk(p);
      await p.evaluate((answer) => {
        CueBridge.world.state.desk.projects.find((x) => x.project === "cue").checks.find((c) => c.id === "d2").answer = answer;
        CueBridge.emit("state", CueBridge.world.snapshot());
      }, CHECK_ANSWER);
      await p.locator('.dk-right .dk-tab[data-desk-tab="moves"]').click();
    },
    done: (p) => p.locator('.dk-moves .mg[data-mg="check"] .mg-ans').waitFor(),
  },
  "desk-handsfree-reading": { scenario: "desk", setup: handsFreeReading, done: (p) => expect(p.locator(".field-lead .hf-read")).toContainText("Reading 2/3") },
  "desk-handsfree-reading-dark": { scenario: "desk", setup: async (p) => { await p.emulateMedia({ colorScheme: "dark" }); await handsFreeReading(p); }, done: (p) => expect(p.locator(".field-lead .hf-read")).toContainText("Reading 2/3") },
  "desk-layout-narrowest-dark": { scenario: "desk", viewport: NARROWEST, setup: async (p) => { await p.emulateMedia({ colorScheme: "dark" }); await deskLayout(p); }, done: deskLayoutDrawn },
};

for (const [name, s] of Object.entries(SCREENS)) {
  test(`screen: ${name}`, async ({ cue, page }) => {
    if (s.viewport) await page.setViewportSize(s.viewport);
    await cue.open(s.scenario, { flags: s.flags, frozen: true });
    // No caret from the start: a box focused just before the shot can keep the caret it painted, even under the
    // screenshot's own caret: "hide" (seen on the Desk's lead box, a 1px line at its start in some runs).
    await page.addStyleTag({ content: "*, *::before, *::after { caret-color: transparent !important; }" });
    await s.setup?.(page);
    await s.done(page);
    // Nothing under the pointer (where the last click left it, a row can show its hover look or not, depending on
    // when the layout moved under it); fonts in; two frames drawn since the last change (xterm draws on a frame).
    await page.mouse.move(0, 0);
    await page.evaluate(() => document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))));
    const png = await page.screenshot({ animations: "disabled", caret: "hide" });
    const r = compareShot(name, png);
    expect(r.baseline, `baseline for ${name}`).not.toBe("missing");
    // Every small label on it is a full capsule (pills.mjs), so a new one can't come in with corners of its own.
    expect(await pillProblems(page, "body"), `${name}: small labels that aren't a full capsule`).toEqual([]);
    expect(r.differ, `${name}: pixels that differ from tests/ui/baseline/${name}.png (see tests/ui/shots/${name}.diff.png)`).toBe(0);
  });
}
