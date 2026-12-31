// Cue UI desk — parts first made for B2 of #652 (#666) that the Desk's layout (desk/c.js) still uses: where an item
// stands in a few words (deskB2Status), Done today's list, the folded groups, and Desk settings. The strip that sat
// over the lead's chat (how many wait on you, a chip each, Check) is gone (#1895): Items and Needs you list them.
// styles/desk-b2.css. Loaded before desk/c.js (index.html, mini.html).

/** Desk `d`'s open items, as the lead's line and the All tab count them. */
const deskB2Open = (d) => (d?.items || []).filter((i) => i.state !== "done" && i.state !== "dropped").length;
/** Desk `d`'s finished items done today: the Done today tab's rows and its count. */
const deskB2DoneToday = (d) => deskDoneList(d).filter(deskDoneToday);
/** The way back to the list: "Items 40". */
const deskB2ItemsWord = (d) => `Items ${deskB2Open(d)}`;

// ---------- the list: tabs, groups, a row per item in four columns ----------

/** The six steps an item shows on today's page, its bar and its page alike. */
const DESK_B2_STEPS = ["Picked up", "Working", "Tests", "Landing", "Ready to check", "Done"];
/** The step item `i` is at on those six (-1: not started; 6: done, all filled). Cue stamps Picked up, Building,
 *  Tests, Commit, Landing, To check (desk/progress.js): Commit and Landing are both Landing here. */
function deskB2At(i) {
  if (i.state === "done") return 6;
  if (deskToCheck(i)) return 4;
  const at = [-1, 0, 1, 2, 3, 3, 4][deskProgAt(i) + 1];
  // Finishing is its DONE on the landing line, on main or waiting to install: at Landing, whatever it stamped.
  if (deskFinishing(i)) return Math.max(at, 3);
  return i.state === "working" ? Math.max(at, 1) : at;
}
/** The class for step `k` of an item at step `at`: done, cur (dotted; its dots move while a session works on it right
 *  now, #729: not while it waits its turn, on you, or to be checked), or none. */
const deskB2StepCls = (i, at, k) => (k < at ? "done" : k === at ? (deskProgLook(i) === "work" ? "cur live" : "cur") : "");
/** After a draw (app/render.js replayMotion): every moving step's dots keep time with the page's clock, so a step drawn
 *  afresh carries on where it was, never starting over, and a kept one stays as it runs. */
function deskB2Drift() {
  for (const el of document.querySelectorAll(".dk2b-trk i.cur.live, .dk2b-step.cur.live i, .dkn-kp.cur.live i")) for (const a of el.getAnimations?.() || []) if (a.startTime !== 0) a.startTime = 0;
}
/** An item's six steps as six short bars: done filled, the one it's at dotted, the rest faint. */
function deskB2Track(i) {
  const at = deskB2At(i);
  return `<span class="dk2b-trk" aria-hidden="true">${DESK_B2_STEPS.map((_, k) => `<i class="${deskB2StepCls(i, at, k)}"></i>`).join("")}</span>`;
}
/** deskB2Status's line, as html, for an item that's yours to check or to try before it lands. */
function deskB2CheckStatus(i) {
  // Before it lands (#1483): ready to try on its own copy, its way first.
  if (deskTrying(i)) return esc(deskTryLine(i));
  // When the next install takes it (#999), counting down, once one is due.
  if (deskInstallWait(i)) { const w = deskInstallWhen(state.desk?.install_at || 0); return `Waiting for install${w ? ` · ${w}` : ""}`; }
  if (deskUncommitted(i)) return "Not on main yet";
  if (i.late?.off) return esc(i.late.off);
  // Changes left on its branch, its mocks' canvas, or in the app since Cue checked it there with what to try: the
  // old row's check line (#436, #448, #526).
  if (i.finish?.unlanded || deskCanvas(i) || i.finish?.mocks || i.finish?.step === "checked") return deskWhereLine(i).html;
  const ms = deskMs(i.updated);
  return `Ready to check${ms ? ` · since ${deskQHm(ms)}` : ""}`;
}
/** The line under a row's title: where it stands in a few words, the old row's words cut short (#666: the row has no
 *  other line, so every state says itself here; answering and Looks right are on its page). [html, whether it's a
 *  session's step (mono)]. */
function deskB2Status(i) {
  const since = (ms) => (ms ? ` · since ${deskQHm(ms)}` : "");
  const cap = (t) => t.charAt(0).toUpperCase() + t.slice(1);
  // In a circle of waits (#250): none of it moves till a link is cut, on its page.
  if (i.state !== "done" && deskCircleOf(i)) return ["Stuck in a circle of waits", false];
  // A big feature nobody holds (#282): how many of its pieces are done, and a thin bar of it; its pieces are on its page.
  if (deskFeat(i) && ["work", "q"].includes(deskFeatState(i)) && i.state !== "needs_you" && !deskToCheck(i)) return [deskFeatBar(i), false];
  if (deskToCheck(i)) return [deskB2CheckStatus(i), false];
  if (i.state === "needs_you") {
    const r = deskItemRequest(i), [q] = r?.kind === "question" ? questions(r) : [];
    // A tool to allow, by its request or else by its ask's own kind (its request can be another, older one).
    if (r?.kind === "permission" || i.ask?.kind === "permission") {
      const w = deskAllowLine(i), lc = /^[A-Z][a-z]/.test(w) ? w.charAt(0).toLowerCase() + w.slice(1) : w;
      return [esc(w ? `Asks: Allow ${lc}?` : "Asks to use a tool") + since(deskMs(i.updated)), false];
    }
    const ask = q?.question || deskQuestion(i) || deskVerb(i)?.[1];
    // Mocks waiting on your pick: their canvas a click away on the row, as one to check has (#1539).
    const canvas = deskCanvasLinkHtml(i);
    return [esc(ask ? `Asks: ${deskOneLine(ask)}` : "Asks you something") + since(deskMs(i.updated)) + (canvas ? ` · ${canvas}` : ""), false];
  }
  // Done, with what carries it on or what it came from (#606): "You picked B2 on #652; #666 builds it".
  if (i.state === "done") { const b = deskBuiltWords(i); return [`Done · ${clockAt(deskMs(i.done_at || i.updated))}${i.late?.off ? ` · ${esc(i.late.off)}` : ""}${b ? ` · <span class="dk-built">${b}</span>` : ""}`, false]; }
  if (i.state === "held") return ["Parked: starts when you press Start", false];
  if (i.state === "paused") return [deskPausedWithDesk(i) ? "Paused with the Desk: carries on when you press Resume" : deskPausedByYou(i) ? "Paused by you: Resume in its ⋯ carries on" : "Paused by the Desk lead", false];
  if (i.state === "needs_resume") return ["Stopped before it was done", false];
  if (deskClearable(i)) return ["Stopped · leftover edits in the main folder", false];
  // Its holder's turn ended on it (#1147): the words its head, its holder's row and chat say too (desk/item_state.js).
  const itNow = deskItemNow(i);
  if (itNow) return [itNow.line, false];
  if (i.stopped) return ["Stopped · the Desk lead is on it", false];
  // Its landing step, already html (escaped, with its install's countdown).
  if (deskFinishing(i)) return [deskFinStep(i), false];
  if (i.state === "working") {
    if (i.waiting) return [`Waits: ${esc(firstLine(i.waiting))}`, false];
    // On another machine that isn't answering, is busy (#1358: its own name first, as written) or waits there: that, over its last step.
    if (deskBusyUnseen(i)) return [esc(deskRemoteLine(i)), false];
    if (i.remote?.quiet_since > 0 || i.remote?.wait) return [esc(cap(deskRemoteLine(i))), false];
    const s = sessionOf(deskHolderSid(i));
    // A command it runs is said by what it does ("Testing", "Building", "Running a command": desk/c.js), never the
    // command itself (#1756); its other steps ("Editing c.js") as they are.
    const step = s?.doing || i.act?.now || "";
    const doing = s?.compacting_ms ? "Compacting…" : s?.running ? deskCBgWord(s.running) : /^Running: /.test(step) ? deskCCmdWord(step.slice(9)) : step || "Thinking…";
    const at = s?.compacting_ms || s?.doing_ms || s?.since_ms || i.act?.at_ms || 0;
    return [`${esc(doing)}${at ? ` · <span data-ago="${at}">${ago(at)}</span>` : ""}`, true];
  }
  // Its new session wouldn't start (#172): its page has why and Retry.
  if (!i.holder && i.start_failed && (i.state === "new" || i.state === "queued")) return ["Couldn't start", false];
  if (deskCopyWaits(i)) return [esc(deskCopyWaitLine(i)), false];
  // Its hand-off failed: why, so it doesn't read as just not given out yet.
  // (Given out since, as next for a session, it isn't failed any more.)
  if (i.route_failed && !i.holder && !i.next_for) return [esc(`Couldn't give it out · ${firstLine(i.route_failed)}`), false];
  const q = deskQueueLine(i);
  if (q) return [esc(cap(q)), false];
  if (i.state === "queued" && i.after) { const on = deskAfterName(i); return [esc(on.startsWith("#") ? `After ${on}` : `Waits for ${on}`), false]; }
  if (!i.holder) return ["Nobody has it yet", false];
  return ["Queued", false];
}
/** The folded groups that are open, by key ("done", "away"), the same on every Desk; kept across restarts (#430). */
const deskB2Folds = (() => { try { return new Set(JSON.parse(localStorage.getItem("cue.desk2bFolds") || "[]")); } catch { return new Set(); } })();
/** A folded group, one line with its count and ›: Done today, Calls while away. Opened, its rows under it. */
function deskB2Fold(key, label, n, body) {
  const open = deskB2Folds.has(key);
  return `<button class="dk2b-fold${open ? " open" : ""}" data-desk2b-fold="${key}" aria-expanded="${open}">${label} <i>${n}</i><span aria-hidden="true">›</span></button>${open ? body : ""}`;
}


// ---------- clicks ----------

deskClicks({
  desk2bFold: (el) => {
    const k = el.dataset.desk2bFold;
    if (!deskB2Folds.delete(k)) deskB2Folds.add(k);
    try { localStorage.setItem("cue.desk2bFolds", JSON.stringify([...deskB2Folds])); } catch { /* kept for this window only */ }
    renderMain();
  },
  desk2bSessions: () => deskShow({ kind: "sessions" }),
});

/** Desk settings for `project` (the header's Desks menu, head_view.js): the settings screen (lands.js). */
function deskSettingsOpen(project) {
  const d = deskOf(project);
  // Every Desk the hub sends has how its work lands (desk/lands.rs desk_view), what it asks before on the same screen.
  landsChange(d?.id || d?.project || project);
}
