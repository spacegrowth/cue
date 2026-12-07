/** Loops: typing and clicking, the hooks into the window (addOn), a loop in its chat, and a loop from any session's box. */
// Split from the old loops.js; loaded after loops/crew.js (index.html, mini.html).
document.addEventListener("input", (e) => {
  if (e.target.dataset?.lpRuleText && lpRuleEdit) {
    lpRuleEdit.text = e.target.value;
    // Its count, as typed (the box itself isn't drawn again).
    const n = document.querySelector("[data-lp-rule-count]");
    if (n) n.textContent = `${e.target.value.length} of ${LP_RULE_MAX}`;
  } else if (e.target.dataset?.lpNoteText && lpNoteEdit) lpNoteEdit.text = e.target.value;
});
// In a note's box Enter keeps it; Esc in a note's or a rule's box leaves the edit, its words dropped (as Cancel).
document.addEventListener("keydown", (e) => {
  const note = e.target.dataset?.lpNoteText, rule = e.target.dataset?.lpRuleText;
  if ((!note && !rule) || e.isComposing) return;
  if (note && e.key === "Enter") { e.preventDefault(); lpNoteSave(); }
  else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); if (note) lpNoteEdit = null; else lpRuleEdit = null; renderMain(); }
});
document.addEventListener("click", (e) => {
  const on = (sel) => e.target.closest?.(sel);
  // The block's parts, a round, N more ›, Rules ›: The loop page (or the round's) on the left; ‹ back to the chat.
  const round = on("[data-lp-round]");
  if (round && crewPageSid) return lpPageGo("", Number(round.dataset.lpRound));
  const page = on("[data-lp-page]");
  if (page && crewPageSid) return lpPageGo(page.dataset.lpPage);
  if (on("[data-lp-page-close]")) return lpPageClose();
  const fold = on("[data-lp-fold]");
  if (fold) {
    lpFolds[fold.dataset.lpFold] = fold.getAttribute("aria-expanded") === "true";
    try { localStorage.setItem(LP_FOLD_KEY, JSON.stringify(lpFolds)); } catch {}
    return renderMain();
  }
  const rule = on("[data-lp-rule]");
  if (rule) {
    const [id, key] = rule.dataset.lpRule.split("|"), l = (loopsList || []).find((x) => x.id === id);
    const r = lpCrewRun(crewPageSid) || {};
    // Its own words as they are; the words its settings say, without their code marks.
    const said = l?.[key] || String((lpRulesOf(l, r).find(([k]) => k === key) || [])[2] || "").replace(/`/g, "");
    lpRuleEdit = { id, key, text: said };
    renderMain();
    const ta = document.querySelector("[data-lp-rule-text]");
    if (ta) { ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); }
    return;
  }
  if (on("[data-lp-rule-save]") && lpRuleEdit) return lpRuleSave(lpRuleEdit.id, lpRuleEdit.key, lpRuleToSave(lpRuleEdit));
  if (on("[data-lp-rule-cancel]")) { lpRuleEdit = null; return renderMain(); }
  const green = on("[data-lp-green]");
  if (green) { const [id, v] = green.dataset.lpGreen.split("|"); return (loopsList || []).find((x) => x.id === id)?.on_green === v ? undefined : lpRuleSave(id, "on_green", v); }
  const mark = on("[data-lp-band-run]");
  if (mark) {
    const x = (loopRuns || []).find((y) => y.id === mark.dataset.lpBandRun);
    if (!x) return;
    return lpGoto(x.id);
  }
  const note = on("[data-lp-note]");
  if (note) {
    const [loop, id] = note.dataset.lpNote.split("|");
    lpNoteEdit = { loop, id, text: (loopsList || []).find((x) => x.id === loop)?.notes?.find((n) => n.id === id)?.text || "" };
    renderMain();
    return document.querySelector("[data-lp-note-text]")?.focus();
  }
  const add = on("[data-lp-note-add]");
  if (add) { lpNoteEdit = { loop: add.dataset.lpNoteAdd, id: "", text: "" }; renderMain(); return document.querySelector("[data-lp-note-text]")?.focus(); }
  if (on("[data-lp-note-save]")) return lpNoteSave();
  if (on("[data-lp-note-cancel]")) { lpNoteEdit = null; return renderMain(); }
  const del = on("[data-lp-note-del]");
  if (del) {
    const [loopId, id] = del.dataset.lpNoteDel.split("|");
    return invoke("loop_note_del", { loopId, id }).catch((x) => toast(`Couldn't remove it: ${x}`)).finally(loopsRead);
  }
});

// ---------- typing and clicking ----------
document.addEventListener("change", (e) => { if (e.target.dataset?.lpAskDir) lpAskDir = e.target.value; });
document.addEventListener("input", (e) => {
  if (e.target.dataset?.lpFix && lpFix) { lpFix.text = e.target.value; return; }
  if (e.target.dataset?.lpChangeText && lpChange) { lpChange.text = e.target.value; return; }
  if (e.target.dataset?.lpRaiseTo) { lpRaise = e.target.value; return; }
  if (e.target.dataset?.lpBranch && lpBranch) { lpBranch.name = e.target.value; return; }
  if (e.target.dataset?.lpAnswer) { lpAnswer = { id: e.target.dataset.lpAnswer, text: e.target.value }; return; }
  if (e.target.dataset?.lpCheckUse) { lpCheckEdit = { id: e.target.dataset.lpCheckUse, text: e.target.value }; return; }
  // A text box that grows with what's typed (the goal, done when).
  // Its borders counted (scrollHeight leaves them out), so it's as tall as when the form is drawn again.
  if (e.target.classList?.contains("lp-grow")) { const t = e.target; t.style.height = "auto"; t.style.height = `${t.scrollHeight + t.offsetHeight - t.clientHeight}px`; }
  const mate = e.target.dataset?.lpMate;
  if (mate && lp) { const [i, k] = mate.split(":"); lp.mates[Number(i)][k] = e.target.value; return; }
  const k = e.target.dataset?.lp;
  if (!k || !lp || k === "project" || k === "session" || k === "day") return;
  const before = lp.tried ? Object.keys(lpProblems(lp)).join() : "";
  lp[k] = e.target.value;
  if (k === "check") lp.pickedCheck = true;
  if (k === "cwd") lp.cwdTyped = true;
  // No name given: the name box's grey words follow the goal as it's typed, as the form draws them (lpForm).
  if (k === "goal") { const nm = document.getElementById("lp-name"); if (nm) nm.placeholder = lp.goal.trim() ? lpName({ goal: lp.goal }) : "A few words: Chart-line corrections"; }
  // Once Save was pressed the problems follow what's typed: drawn again only when they change.
  if (lp.tried && Object.keys(lpProblems(lp)).join() !== before) renderMain();
});
document.addEventListener("change", (e) => {
  const k = e.target.dataset?.lp;
  if (!lp || (k !== "project" && k !== "session" && k !== "day")) return;
  lp[k] = e.target.value;
  if (k === "project") { lp.session = ""; if (!lp.cwdTyped) lp.cwd = ""; lpFind(); }
  renderMain();
});
/** Clicks on the Loops page, its ask and its rows' links: the Loops tab, New loop, the ask, a template, a draft, a loop's
 *  page. True when it was one of them. */
function lpClickNav(on, e) {
  // The Loops tab is the way back to Loops' own page: a crew page opened within it closes.
  if (on("[data-view]")?.dataset.view === "loops") { if (addOn.closeCrewPage?.("loops")) renderMain(); lpLookedNow(); loopsRead(); return true; }
  if (on("[data-lp-new]")) { lpOpen(); return true; }
  if (on("[data-lp-ask-open]")) { e.stopPropagation(); lpAskOpen(); return true; }
  if (on("[data-lp-ask-go]")) { lpAskGo(); return true; }
  const starter = on("[data-lp-ask-start]");
  if (starter) {
    const t = LP_STARTERS[Number(starter.dataset.lpAskStart)]?.[1] || "";
    draft("lp-ask").text = t; renderMain();
    const box = document.querySelector('textarea[data-text="lp-ask"]');
    if (box) { box.focus(); box.setSelectionRange(t.length, t.length); }
    return true;
  }
  const askDrop = on("[data-lp-ask-drop]");
  if (askDrop) { const i = lpDraftChats.findIndex((a) => a.sid === askDrop.dataset.lpAskDrop); if (i >= 0) { lpDraftChats.splice(i, 1); lpDraftChatsKeep(); } lpPick(null); renderMain(); return true; }
  const tpl = on("[data-lp-tpl]");
  if (tpl) { lpOpen(lpTemplates?.[Number(tpl.dataset.lpTpl)] || null); return true; }
  const dr = on("[data-lp-draft]");
  if (dr) { lpDraft(dr.dataset.lpDraft); return true; }
  const go = on("[data-lp-goto]");
  if (go) { lpGoto(go.dataset.lpGoto); return true; }
  const when = on("[data-lp-crew-when]");
  if (when) { const [sid, v] = when.dataset.lpCrewWhen.split("|"); lpCrewWhenPick(sid, v); return true; }
  const loopPage = on("[data-lp-loop]");
  // A loop's own page in Loops (from its card, or About this loop on a run's record).
  if (loopPage) { addOn.closeCrewPage?.(); lp = null; view = "loops"; lpPick(loopPage.dataset.lpLoop); renderMain(); return true; }
  return false;
}
/** Clicks in the New loop form and on a run's branch, folder and schedule. True when it was one of them. */
function lpClickForm(on) {
  if (on("[data-lp-mate-add]") && lp) { lp.mates.push({ name: "", what: "", files: "" }); renderMain(); return true; }
  const mateX = on("[data-lp-mate-x]");
  if (mateX && lp) { lp.mates.splice(Number(mateX.dataset.lpMateX), 1); renderMain(); return true; }
  const brOpen = on("[data-lp-branch-open]");
  if (brOpen) { const r = (loopRuns || []).find((x) => x.id === brOpen.dataset.lpBranchOpen); lpBranch = { id: r.id, name: lpBranchName(r) }; renderMain(); document.getElementById("lp-branch")?.focus(); return true; }
  if (on("[data-lp-branch-close]")) { lpBranch = null; renderMain(); return true; }
  const edit = on("[data-lp-edit]");
  if (edit) { lpEdit(edit.dataset.lpEdit); return true; }
  const choose = on("[data-lp-choose]");
  if (choose) { lpChooseFolder(choose.dataset.lpChoose); return true; }
  if (on("[data-lp-cwd-pick]") && lp) {
    const f = lp;
    lpPickFolder(`Choose the folder for ${f.project || "this loop"}`).then((d) => { if (d && lp === f) { f.cwd = d; f.cwdTyped = true; renderMain(); } });
    return true;
  }
  if (on("[data-lp-checks-pick]") && lp) { lpPickChecks(lp); return true; }
  if (on("[data-lp-watch-pick]") && lp) { lpPickWatchLog(lp); return true; }
  if (on("[data-lp-checks-copy]")) { invoke("copy_text", { text: LP_CHECKS_TEMPLATE }).then(() => toast("Copied the checks page template"), (e) => toast(`Couldn't copy it: ${e}`)); return true; }
  const sched = on("[data-lp-sched]");
  if (sched) { lpPauseSchedule(sched.dataset.lpSched); return true; }
  if (on("[data-lp-close]")) { if (lp?.pop) lpPopClose(); else { lp = null; renderMain(); } return true; }
  if (on("[data-lp-save]")) { lpSave(); return true; }
  const set = on("[data-lp-set]");
  if (set && lp) { const [k, v] = set.dataset.lpSet.split(":"); lp[k] = v; renderMain(); return true; }
  const pick = on("[data-lp-pick]");
  if (pick && lp) { lp.check = pick.dataset.lpPick; lp.pickedCheck = true; renderMain(); return true; }
  const start = on("[data-lp-start]");
  if (start) { lpStart(start.dataset.lpStart); return true; }
  return false;
}
/** Clicks in a loop's page: its tabs, the brief and sent folds, a run, Read, Open chat, Diff and its files. True when it
 *  was one of them. */
function lpClickView(on) {
  // Send under the lead's chat (lpvBox): the Desk's send, which the Desk's own clicks take only on the Desk (#1060).
  const send = on(".lpv [data-desk-send]");
  if (send) { deskSendBox(send.dataset.deskSend); return true; }
  // Resume & send under a loop over whose session was closed (lpvWakeBox).
  const wake = on(".lpv [data-lpv-wake]");
  if (wake) { lpvWakeSend(wake.dataset.lpvWake); return true; }
  // ‹ on a session opened from a link in a loop's chat (#1470): back to the loop.
  if (on("[data-lpv-sess-back]")) { lpvSessSid = null; renderMain(); return true; }
  const tab = on("[data-lpv-tab]");
  if (tab) { lpTab = tab.dataset.lpvTab; renderMain(); return true; }
  const stab = on("[data-lpv-stab]");
  if (stab) { lpvSTab.set(stab.dataset.sid, stab.dataset.lpvStab); renderMain(); return true; }
  const goto = on("[data-lpv-goto]");
  if (goto) { lpTab = goto.dataset.lpvGoto; renderMain(); return true; }
  const sent = on("[data-lpv-sent]");
  if (sent) { const k = sent.dataset.lpvSent; lpvSentOpen.has(k) ? lpvSentOpen.delete(k) : lpvSentOpen.add(k); renderMain(); return true; }
  const runPick = on("[data-lpv-run]");
  if (runPick) { lpRunPick = runPick.dataset.lpvRun; lpFix = null; lpChange = null; lpBranch = null; renderMain(); return true; }
  // Read on the lead's words: its chat on the board, the reply open in the reader.
  const read = on("[data-lpv-read]");
  if (read) { const k = read.dataset.lpvRead, sid = k.slice(0, k.lastIndexOf(":")); view = "board"; setActive(null, sid); openReader(sid, k); return true; }
  // Open chat › on a run's record: its lead's session's chat, on the board.
  const chat = on("[data-lp-chat]");
  if (chat) { addOn.closeCrewPage?.(); view = "board"; setActive(null, chat.dataset.lpChat); return true; }
  const diff = on("[data-lp-diff]");
  if (diff) { lpShowFile(diff.dataset.lpDiff); return true; }
  const file = on("[data-lp-file]");
  if (file) { lpShowFile(file.dataset.lpFile, file.dataset.lpPath ?? (loopRuns || []).find((x) => x.id === file.dataset.lpFile)?.changes?.files?.[+file.dataset.lpN]?.path ?? ""); return true; }
  const filesAll = on("[data-lp-files-all]");
  if (filesAll) { lpvFilesAll.add(filesAll.dataset.lpFilesAll); renderMain(); return true; }
  return false;
}
/** Clicks on a run's buttons: Send fixes, Discard, Edit the check, its acts. True when it was one of them. */
function lpClickRun(on) {
  const fixOpen = on("[data-lp-fix-open]");
  if (fixOpen) { lpFix = { id: fixOpen.dataset.lpFixOpen, text: "" }; renderMain(); document.getElementById("lp-fix")?.focus(); return true; }
  if (on("[data-lp-fix-close]")) { lpFix = null; renderMain(); return true; }
  const disc = on("[data-lp-disc]");
  if (disc) { lpDiscArm = disc.dataset.lpDisc; renderMain(); return true; }
  const checkEdit = on("[data-lp-check-edit]");
  if (checkEdit) { const r = (loopRuns || []).find((x) => x.id === checkEdit.dataset.lpCheckEdit); lpCheckEdit = { id: r.id, text: r.proposed || "" }; renderMain(); document.getElementById("lp-check-use")?.focus(); return true; }
  const act = on("[data-lp-act]");
  if (act) { lpAct(act.dataset.lpId, act.dataset.lpAct, act.dataset.lpChatAfter); return true; }
  return false;
}
/** A row in the list, or a line in the night's summary: that loop's page in the middle (the row lights in place); a
 *  loop's Delete: the first press arms it, the second deletes. */
function lpClickRowOrDelete(on) {
  const del = on("[data-lp-del]");
  const sel = !del && on("[data-lp-sel]");
  if (sel) { lpvSessSid = null; if (lpPicked !== sel.dataset.lpSel) lpPick(sel.dataset.lpSel); renderMain(); return; }
  if (!del) return;
  const id = del.dataset.lpDel;
  if (lpDelArm !== id) { lpDelArm = id; renderMain(); return; }
  lpDelArm = null;
  invoke("loop_delete", { id }).then(() => { toast("Deleted the loop"); loopsRead(); }).catch((x) => toast(`Couldn't delete it: ${x}`));
}
document.addEventListener("click", (e) => {
  const on = (sel) => e.target.closest?.(sel);
  if (lpClickNav(on, e) || lpClickForm(on) || lpClickView(on) || lpClickRun(on)) return;
  lpClickRowOrDelete(on);
});
// Decisions it made: fold, Change (its box), Keep.
document.addEventListener("click", (e) => {
  const on = (sel) => e.target.closest?.(sel);
  const decs = on("[data-lp-decs]");
  if (decs) { lpDecOpen = lpDecOpen === decs.dataset.lpDecs ? null : decs.dataset.lpDecs; return renderMain(); }
  const change = on("[data-lp-change]");
  if (change) { lpChange = { id: change.dataset.lpId, did: change.dataset.lpChange, text: "" }; renderMain(); return document.getElementById("lp-change")?.focus(); }
  if (on("[data-lp-change-close]")) { lpChange = null; return renderMain(); }
  const decide = on("[data-lp-decide]");
  if (decide) return lpDecide(decide.dataset.lpId, decide.dataset.lpDid, decide.dataset.lpDecide);
});

// A loop over whose session was closed: Enter in its box resumes it with your words (view.js lpvWakeSend, #1060).
BOX_OWNERS.push({ owns: (key) => key.startsWith("lpw:"), send: (key) => lpvWakeSend(key.slice(4)) });

// ---------- into the window (core/addon.js addOn) ----------
// The Loops tab after Board (just its name, no count: #950); a run's chip on its lead's card; runs that wait on you
// in Waiting and in the waiting chip (G17); the loop card atop its lead's chat (C8); ⋯ → Make this a loop…; a chip's
// click opens the loop, not the session; a loop drafted in a reply as a card after it; and the runs read at boot.
addOn.views.push({ id: "loops", label: () => "Loops", html: () => loopsView() });
// The lead's chat in Loops is the shared chat (lpvChat): its earlier messages load there, and its steps and what it
// writes mid-turn come in live, as in any chat.
addOn.shownChatSid = () => (view === "loops" && lpvChatSid && sessionOf(lpvChatSid) ? lpvChatSid : null);
/** Whether session `sid` leads (or led) a loop's run. */
const lpLeads = (sid) => !!sid && (loopRuns || []).some((r) => r.session_id === sid);
/** A loop's lead: the loop icon before its name, and the old "loop: " its name was saved with left off. */
addOn.name = (sid, name) => (lpLeads(sid) ? name.replace(/^loop:\s*/i, "") : name);
addOn.nameMark = (sid) => (lpLeads(sid) ? lpMarkIc() : "");
// A loop's lead found with ⌘K on Loops: its loop picked there, on that run (any other session: the pop-up over Loops).
addOn.openFound = (sid) => { const r = (loopRuns || []).find((x) => x.session_id === sid); if (!r) return false; lpGoto(r.id); return true; };
/** ⌘K on Loops (#316): its loops (by name, what it's for, its instructions, its project), the ones needing you first,
 *  and only the loops' own sessions. */
addOn.findHere = (q) => {
  if (view !== "loops") return null;
  const order = ["needs", "live", "sched", "ran", "new"];
  const hay = (e) => [e.name, e.loop?.summary, e.loop?.goal || e.r?.goal, e.project ? projLabel(e.project) : ""].join(" ").toLowerCase();
  const es = lpEntries().map((e) => ({ e, s: !q ? 0 : nameScore(e.name, q) ?? (q.split(/\s+/).every((w) => hay(e).includes(w)) ? 5 : null) }))
    .filter((x) => x.s !== null).sort((a, b) => a.s - b.s || order.indexOf(lpGroupOf(a.e)) - order.indexOf(lpGroupOf(b.e))).slice(0, q ? 20 : 8);
  return {
    title: "Loops", sessions: "Their sessions", place: "in Loops", ask: "Find a loop, its session, or anything said in one…",
    sids: new Set((loopRuns || []).map((r) => r.session_id).filter(Boolean)),
    rows: es.map(({ e }) => ({
      html: `${lpIcon(14, !!e.r && LP_ACTIVE.includes(e.r.status))}<span class="lv-name">${esc(e.name)}</span><span class="sx-branch">${esc(lpRowWords(e))}</span>`,
      open: () => { if (e.r) return lpGoto(e.r.id); addOn.closeCrewPage?.(); lp = null; view = "loops"; lpPick(e.key); },
    })),
  };
};
addOn.cardLine = lpChip;
addOn.boardDrawer = lpBoardDrawer;
/** A notification clicked (core/addon.js addOn.openNotice), in Loops (#317): one a loop posted ("loop:<run>",
 *  "loop-spend:<run>": that run; "loop-sched:<loop>": that loop), or a card of a session leading a run that's under way
 *  or waits on you (that run). Anything else stays the window's. */
addOn.openNotice = (id, sid) => {
  const m = /^loop(-spend|-sched)?:(.+)$/.exec(String(id || ""));
  if (m?.[1] === "-sched") {
    addOn.closeCrewPage?.();
    lp = null; view = "loops";
    if ((loopsList || []).some((l) => l.id === m[2])) lpPick(m[2]);
    renderMain();
    return true;
  }
  const r = m ? (loopRuns || []).find((x) => x.id === m[2]) : sid ? (loopRuns || []).find((x) => x.session_id === sid && (lpLive(x) || lpNeeds(x))) : null;
  if (!r) return false;
  lpGoto(r.id);
  return true;
};
addOn.chatTop = lpChatCard;
addOn.chatMenu = lpMenuItem;
// A rule as app/delegate.js walks them (that file, with its `rule`, loads after this one).
addOn.clicks.push((t) => { const g = t.closest("[data-lp-goto]"); if (!g) return false; lpGoto(g.dataset.lpGoto); return true; });
// A line of the Board's Loops drawer.
addOn.clicks.push((t) => { const l = t.closest("[data-lp-line]"); if (!l) return false; lpOpenLine(l.dataset.lpLine); return true; });
// A loop drafted in a reply: its block out of the text, its card after it, and the card's buttons.
addOn.reply = lpReply;
/** A reply's text without its cue-loop block, for what reads it out or sends it on (Listen, Read, Send to…): no card,
 *  nothing kept, nothing asked. */
addOn.plain = (text) => lpDraftStrip(text).text;
/** Not now on draft `d` (#977), from its button `b`: the card fades (0.18s), then folds shut, its margins and borders
 *  too (0.18s, the design's short motion), and only then is put away, so the chat below slides up rather than jumps
 *  and a chat at its end eases down by the card's height. At once under reduced motion; a second click meanwhile does
 *  nothing. */
function lpDraftFold(b, d) {
  const done = () => { if (!d.hidden) lpDraftPutAway(d); renderMain(); };
  const el = b.closest(".lp-rec");
  if (!el || matchMedia("(prefers-reduced-motion: reduce)").matches) return done();
  if (el.dataset.folding) return;
  el.dataset.folding = "1";
  const cs = getComputedStyle(el), h = `${el.offsetHeight}px`;
  const open = { height: h, marginTop: cs.marginTop, marginBottom: cs.marginBottom, borderTopWidth: cs.borderTopWidth, borderBottomWidth: cs.borderBottomWidth };
  const shut = { height: "0px", marginTop: "0px", marginBottom: "0px", borderTopWidth: "0px", borderBottomWidth: "0px" };
  el.style.overflow = "hidden";
  el.style.pointerEvents = "none";
  el.animate([{ ...open, opacity: 1, offset: 0 }, { ...open, opacity: 0, offset: 0.5 }, { ...shut, opacity: 0, offset: 1 }],
    { duration: 360, easing: "cubic-bezier(.3,0,.2,1)", fill: "forwards" }).finished.then(done, done);
}
addOn.clicks.push((t) => {
  const show = t.closest("[data-lp-show]");
  if (show) { const k = show.dataset.lpShow; if (lpShown.has(k)) lpShown.delete(k); else lpShown.add(k); renderMain(); return true; }
  const pop = t.closest("[data-lp-pop]");
  if (pop) { const [kind, id, sid] = pop.dataset.lpPop.split("|"); if (kind === "run") lpPopRun(id, sid); return true; }
  const b = t.closest("[data-lp-dstart], [data-lp-dcheck], [data-lp-dedit], [data-lp-dhide], [data-lp-dmore]");
  const d = b && lpDraftById.get(b.dataset.lpDstart || b.dataset.lpDcheck || b.dataset.lpDedit || b.dataset.lpDhide || b.dataset.lpDmore);
  if (!d) return false;
  if (b.dataset.lpDstart) lpDraftStart(d);
  else if (b.dataset.lpDcheck) lpDraftCheck(d);
  else if (b.dataset.lpDmore) { d.open = !d.open; renderMain(); }
  else if (b.dataset.lpDedit) lpDraftEdit(d);
  else lpDraftFold(b, d);
  return true;
});
// A lead's crew page: a crew's When under its goal; a loop's lead, its run on top, its band under it (rules, runs, this
// run's rounds, its notes, its limits), its gates in Needs you and its decisions in the lead's stream.
addOn.crewPageHead = lpCrewHead;
addOn.crewPageBand = lpCrewBand;
addOn.crewPageRows = lpCrewRows;
addOn.crewPageGoal = lpCrewGoal;
addOn.crewPageNeeds = lpCrewNeeds;
addOn.crewPageDecided = lpCrewDecided;
// Its pages on the left (The loop page, a round's page, a gone run's record), its step in Esc, and a run whose lead is
// gone opened as its record.
addOn.crewPageLeft = lpLeft;
addOn.crewPageEsc = lpCrewEsc;
addOn.crewPageLeftClose = (sid) => (lpPage?.sid === sid ? lpPageClose() : false);
addOn.crewPageRecord = lpRecordOf;
// A new state from Cue (core/addon.js addOn.stateChanged, where the window has it): a run's record whose session it now
// knows becomes its lead's page, and a schedule picked just after you answered its lead goes to it.
addOn.stateChanged = () => { lpRecordLive(); lpCrewSendHeld(); };
// The crew page opened, closed or went to another lead (core/addon.js addOn.crewPageChanged): a pick held on it is dropped,
// even if you come back to the same lead before Cue's next state.
addOn.crewPageChanged = () => { for (const sid of [...lpCrewHeld.keys()]) lpCrewDrop(sid, true); };
addOn.boot = loopsListen;

// ---------- a loop in its chat: Cue's round messages, its lead, its box (row F) ----------
/** Cue's messages to a loop's lead, by their words (src-tauri/src/hub/loops: runner.rs, loop_decisions.rs): (match) => { head, rest
 *  (html), out (the check's output, when it has one) }. Each shows as one thin line in the chat, never your bubble. */
const lpCode = (c) => `<code>${esc(c)}</code>`;
const lpRoundOf = (m) => `Round ${m[1]} of ${m[2]}`;
const LP_CUE = [
  [/\n\nThis is a loop Cue runs\. Before any work, Cue needs a shell command it can run in [^\n]+ that tells when this is done \(exit 0: done\)\. Cue runs it in that folder,/, () => ({ head: "⟳ Loop started", rest: "its lead proposes a check first" })],
  [/\n\nThis is a loop Cue runs, up to \d+ rounds?\. When you end your turn, Cue runs `([^`\n]+)` in [^\n]+ itself[^\n]*?\. If it fails, you get its output as the next round\. Work until you think it passes, then end your turn\. Don't commit,/, (m) => ({ head: "⟳ Loop started", rest: `done when ${lpCode(m[1])} passes` })],
  [/\n\nThis is a loop Cue runs, up to \d+ rounds?\. When you end your turn, Cue's reviewer reads what you changed and judges whether it's done: ([^\n]*?)\. If it isn't, you get what's missing as the next round\. Work until you think it's done, then end your turn\. Don't commit,/, (m) => ({ head: "⟳ Loop started", rest: `done when the reviewer says ${esc(m[1])}` })],
  [/^Round (\d+) of (\d+): `[^`\n]+` failed \(([^)]*)\)\. The end of its output:\n\n```\n([^]*?)\n```/, (m) => {
    const c = /(\d+) failing, (\d+) passing/.exec(m[3]);
    return { head: `${lpRoundOf(m)} started`, rest: c ? `check failed, ${c[2]} of ${Number(c[1]) + Number(c[2])} pass` : "check failed", out: m[4] };
  }],
  [/^Round (\d+) of (\d+): `[^`\n]+` failed/, (m) => ({ head: `${lpRoundOf(m)} started`, rest: "check failed" })],
  [/^Round (\d+) of (\d+), with these notes from me:/, (m) => ({ head: `${lpRoundOf(m)} started`, rest: "with your notes" })],
  [/^Round (\d+) of (\d+): `[^`\n]+` passes, but the reviewer found (\d+) blocking/, (m) => ({ head: `${lpRoundOf(m)} started`, rest: `check passes, the reviewer found ${m[3]} blocking` })],
  [/^Round (\d+) of (\d+): the reviewer found (\d+) blocking/, (m) => ({ head: `${lpRoundOf(m)} started`, rest: `the reviewer found ${m[3]} blocking` })],
  [/^Round (\d+) of (\d+): `[^`\n]+` passes\./, (m) => ({ head: lpRoundOf(m), rest: "check passes" })],
  [/^Round (\d+) of (\d+): it's done/, (m) => ({ head: lpRoundOf(m), rest: "the reviewer says it's done" })],
  [/^The user answered your decisions?:[^]*?Carry on with round (\d+) of (\d+)/, (m) => ({ head: "Decision answered", rest: `carry on with round ${m[1]} of ${m[2]}` })],
  [/^The usage limit has reset\. Carry on with round (\d+) of (\d+)/, (m) => ({ head: "Usage limit reset", rest: `carry on with round ${m[1]} of ${m[2]}` })],
  [/^Cue restarted during round (\d+) of (\d+)\./, (m) => ({ head: "Cue restarted", rest: `during round ${m[1]} of ${m[2]}` })],
  [/^(?:`[^`\n]+` passes|It's done \([^\n]*\))\. Commit the changes this loop made on (\S+?) now: one commit, its message from the goal/, (m) => ({ head: "Passed", rest: `commit on ${lpCode(m[1])}` })],
];
/** Cue's loop message in `text`, as its line's parts; null for any other text. */
function lpCueOf(text) {
  // As Cue's own cueMsgOf reads it: its <desk> block dropped, a teammate's "For your teammate X: " taken off.
  const t = cueMate(deskSaid(String(text ?? "")).trim())[1];
  for (const [re, f] of LP_CUE) { const m = re.exec(t); if (m) return f(m); }
  return null;
}
/** The thin line: rules either side, its head bold, Output and What Cue sent unfolding the full text under it. */
function lpRline(c, key, e, m = null) {
  const sent = `${key}:sent`, out = `${key}:out`;
  const lk = (k, label) => `<button class="lp-rl-lk" data-ask-open="${esc(k)}" aria-expanded="${openAsks.has(k)}">${label}</button>`;
  const words = [`<b>${esc(c.head)}</b>`, c.rest, c.out ? lk(out, "Output") : "", lk(sent, "What Cue sent")].filter(Boolean).join(" · ");
  // Not gone yet (sending, held, queued) or failed: its state under it, as under any message (msgLine).
  const st = m && m.st !== "delivered" ? msgLine(m) : "";
  return `<div class="lp-rline${st ? ` ${m.st}` : ""}" data-at="${e.at_ms || ""}"><div class="lp-rl"><span class="lp-rl-t">${words}</span></div>${c.out && openAsks.has(out) ? `<pre class="lp-rl-full lp-out">${esc(c.out)}</pre>` : ""}${openAsks.has(sent) ? `<div class="lp-rl-full">${esc(deskSaid(String(e.text ?? "")).trim())}</div>` : ""}${st}</div>`;
}
// Cue's own messages (desk/cue_said.js): a loop's take the thin line in the chat, and a plain line wherever one line
// shows (the Inbox, a card's "Working on"). The line stays in the chat where a session's chat sends Cue's messages to
// Activity (#872, chat/render.js chatCueRow): marked the loop's (desk/runs.js DK_FOR_YOU), as its rounds stay in the
// Loops view's chat (#952).
if (typeof cueMsgHtml === "function") {
  const cueMsgOwn = cueMsgHtml;
  cueMsgHtml = (e, s, key, m = null) => {
    const c = lpCueOf(e?.text);
    return c ? lpRline(c, key, e, m).replace(/^<div /, '<div data-dk="loop" ') : cueMsgOwn(e, s, key, m);
  };
}
if (typeof CUE_MSGS !== "undefined") {
  const plain = (h) => h.replace(/<[^>]+>/g, "").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, "&");
  for (const [re, f] of LP_CUE) CUE_MSGS.push([re, (m) => { const c = f(m); return c && { verb: "Told", what: `${c.head.replace(/^⟳ /, "")} · ${plain(c.rest)}` }; }, "Loop"]);
}
// A loop's lead: its replies since the run started say "Its lead" over them.
if (typeof chatAgentHtml === "function") {
  const agentOwn = chatAgentHtml;
  chatAgentHtml = (c, e, n) => {
    const html = agentOwn(c, e, n), sid = c?.sid || c?.s?.session_id;
    const led = sid && (loopRuns || []).some((r) => r.session_id === sid && e.at_ms >= r.created_ms && (!r.ended_ms || e.at_ms <= r.ended_ms));
    return led ? html.replace(/<span class="mg-who">[^<]*<\/span>/, '<span class="mg-who">Its lead</span>') : html;
  };
}
// ---------- a loop from any session's box (#952, option B on #951) ----------
// A Loop chip by the quick phrases of a session's box (the Board's, a session's on the Desk) turns the box into a loop
// prompt: you say what it should do in words; Done when, Up to, Spend and Runs sit under it as chips Cue fills and you
// can change; Send becomes Start loop, and Cancel puts the box back. Start loop saves the loop and starts it in that
// session (a scheduled one is saved and runs at its time, each run in a new session). No draft card round trip.

/** Boxes in loop mode, by box key: { check (the command, "" for none), judge (no command: the reviewer judges), picked
 *  (you chose Done when), rounds, spend, runs ("" now, or a schedule's every), found (the checks its folder suggests),
 *  starting }. */
const lpBox = new Map();
const LP_BOX_ROUNDS = [1, 2, 3, 5, 8, 10], LP_BOX_SPEND = [2, 5, 10, 20, 50];
const LP_BOX_RUNS = [["", "once, now"], ["daily", "daily 02:00"], ["weekly", "weekly, Mon 02:00"], ["head", "on each commit"]];
/** The session box `key` writes to ("" when it isn't a session's). */
function lpBoxSid(key) {
  try { return (typeof deskBoxSid === "function" && deskBoxSid(key)) || (typeof sidOfKey === "function" && sidOfKey(key)) || ""; } catch { return ""; }
}
/** Whether session `sid` can run a loop from its box: a Claude session Cue hosts on this Mac, with no loop running in
 *  it, that doesn't run a Desk (Make this a loop…'s rule, lpMenuItem). */
function lpBoxCan(sid) {
  const s = sid && sessionOf(sid);
  return !!s && s.harness === "claude" && !!s.hosted && !s.machine && !lpRunOf(sid) && !(state.desk?.projects || []).some((d) => d.lead?.sid === sid);
}
/** The Loop chip on a session's box: hidden for now (#1187); loops start from Loops and "Make this a loop…". Its code
 *  stays, so setting this back to true brings the chip and its loop row back. */
const LP_BOX_CHIP = false;
const lpBoxChip = (key, on) => `<button class="qp lpb-chip${on ? " on" : ""}" data-lpb="${esc(key)}" aria-pressed="${on}">${lpIcon(12)}<span>Loop</span></button>`;
/** One chip: its name, then its value; a click opens Cue's own list of its choices (core/select.js). */
const lpBoxPick = (key, k, name, opts, val) => cueSelect(`data-lpb-set="${k}" data-key="${esc(key)}" aria-label="${esc(name)}"`, opts, val,
  { cls: "lpb-c", face: `<span class="lpb-k">${name}</span><span class="lpb-v">${esc((opts.find(([v]) => String(v) === String(val)) || opts[0])[1])} ▾</span>` });
/** The loop prompt's row under the text (option B): Done when, Up to, Spend and Runs as chips, then Cancel and Start
 *  loop (Send's place: the box's own Send is hidden while it's a loop prompt). */
function lpBoxRow(key, b, ready) {
  const extra = b.check && !b.found.some((c) => c.cmd === b.check) ? [[b.check, `${b.check} passes`]] : [];
  const checks = [...b.found.map((c) => [c.cmd, `${c.cmd} passes`]), ...extra, ["@judge", "the reviewer says so"], ["@lead", "its lead picks a check"]];
  const done = b.check || (b.judge ? "@judge" : "@lead");
  return `<div class="lpb-row">${lpBoxPick(key, "check", "Done when", checks, done)}`
    + `${lpBoxPick(key, "rounds", "Up to", LP_BOX_ROUNDS.map((n) => [n, lpPlural(n, "round")]), b.rounds)}${lpBoxPick(key, "spend", "Spend", LP_BOX_SPEND.map((n) => [n, `$${n}`]), b.spend)}`
    + `${lpBoxPick(key, "runs", "Runs", LP_BOX_RUNS, b.runs)}<span class="grow"></span><button class="btn small lpb-x" data-lpb-x="${esc(key)}">Cancel</button><button class="btn primary small" data-lpb-start="${esc(key)}"${ready ? "" : " disabled"}>${b.starting ? "Starting…" : "Start loop"}</button></div>`;
}
/** Loop mode on for box `key`: its folder's checks asked for, the first one taken for Done when. */
function lpBoxOn(key) {
  const s = sessionOf(lpBoxSid(key));
  const b = { check: "", judge: false, picked: false, rounds: Math.min(3, LP_ROUNDS), spend: LP_SPEND, runs: "", found: [], starting: false };
  lpBox.set(key, b);
  if (s?.cwd) invoke("loop_checks", { cwd: s.cwd }).then((found) => {
    if (lpBox.get(key) !== b) return;
    b.found = found || [];
    if (!b.picked && !b.check && b.found[0]) b.check = b.found[0].cmd;
    renderMain();
  }).catch(() => {});
  renderMain();
  document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`)?.focus();
}
/** Loop mode off for box `key`: the box as it was, what's typed kept. */
function lpBoxOff(key) {
  lpBox.delete(key);
  renderMain();
}
/** Start loop: the loop saved from the box (its words the goal) and started in its session; a scheduled one saved to
 *  run at its time. The box empties once it has gone. */
async function lpBoxStart(key) {
  const b = lpBox.get(key), sid = lpBoxSid(key), s = sessionOf(sid), text = String(draft(key).text || "").trim();
  if (!b || b.starting) return;
  if (!s || !lpBoxCan(sid)) { lpBoxOff(key); return toast("This session can't run a loop now"); }
  if (!text) return toast("Say what the loop should do first");
  const f = lpFields({}, s.project);
  Object.assign(f, {
    goal: text, check: b.check, judge: !b.check && b.judge, done: b.check ? `\`${b.check}\` passes` : text,
    rounds: String(b.rounds), spend: String(b.spend), every: b.runs, at: "02:00", day: "1", session: b.runs ? "" : sid, cwd: s.cwd || "",
  });
  const bad = Object.values(lpProblems(f));
  if (bad.length) return toast(bad[0]);
  b.starting = true;
  renderMain();
  let saved;
  try { saved = await invoke("loop_save", { l: lpFormLoop(f) }); } catch (e) { b.starting = false; renderMain(); return toast(`Couldn't start it: ${e}`); }
  lpBox.delete(key);
  draft(key).text = "";
  saveDrafts();
  const ta = document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`);
  if (ta) ta.value = "";
  loopsList = [saved, ...(loopsList || []).filter((x) => x.id !== saved.id)];
  if (b.runs) { toast(`Saved the loop: it runs ${lpWhen(saved) || "on its schedule"}`); loopsRead(); return renderMain(); }
  return lpStart(saved.id);
}
// Every session's box (box/markup.js boxHtml, the Board's and the Desk's alike): the Loop chip at the end of its quick
// phrases; in loop mode, the loop's row over it and Start loop for Send. Not a box held for an answer, nor one that
// can't take pictures (a parked chat's Resume & send), nor one drawn without quick phrases (chat/compose.js noQuick).
if (typeof boxHtml === "function") {
  const boxHtmlOwn = boxHtml;
  boxHtml = (o) => {
    const top = o?.top || "", quick = top.includes('class="quick"');
    if (!LP_BOX_CHIP || o?.look !== "composer" || o.lpOwn || o.noQuick || !o.key || o.held || !o.drop || !(quick || String(o.key).startsWith("s:"))) return boxHtmlOwn(o);
    const sid = lpBoxSid(o.key);
    if (!lpBoxCan(sid)) { lpBox.delete(o.key); return boxHtmlOwn(o); }
    const b = lpBox.get(o.key);
    if (!b) {
      const chip = lpBoxChip(o.key, false);
      const at = top.lastIndexOf("</div>");
      return boxHtmlOwn({ ...o, top: quick && at >= 0 ? `${top.slice(0, at)}${chip}${top.slice(at)}` : `<div class="quick">${chip}</div>${top}` });
    }
    // The quick phrases stay, Loop picked among them; the loop's chips go under the text with Cancel and Start loop.
    const ready = !!String(draft(o.key).text || "").trim() && !b.starting;
    const at = top.lastIndexOf("</div>"), chip = lpBoxChip(o.key, true);
    return boxHtmlOwn({ ...o, top: quick && at >= 0 ? `${top.slice(0, at)}${chip}${top.slice(at)}` : `<div class="quick">${chip}</div>${top}`, cmd: "", clock: "", bang: false, sug: "", alt: "",
      placeholder: "What should it keep doing? Say it in words.", below: lpBoxRow(o.key, b, ready),
      send: { attrs: `data-lpb-start="${esc(o.key)}" data-lpb-send=""`, label: "Start loop", disabled: !ready } });
  };
}
document.addEventListener("click", (e) => {
  const el = e.target.closest?.("[data-lpb], [data-lpb-x], [data-lpb-start]");
  if (!el) return;
  e.preventDefault(); e.stopImmediatePropagation();
  if (el.dataset.lpbStart != null) return lpBoxStart(el.dataset.lpbStart);
  const key = el.dataset.lpb ?? el.dataset.lpbX;
  if (el.dataset.lpbX != null || lpBox.has(key)) return lpBoxOff(key);
  lpBoxOn(key);
}, true);
document.addEventListener("change", (e) => {
  const k = e.target.dataset?.lpbSet, b = k && lpBox.get(e.target.dataset.key);
  if (!b) return;
  const v = e.target.value;
  if (k === "check") { b.picked = true; b.judge = v === "@judge"; b.check = v.startsWith("@") ? "" : v; }
  else if (k === "runs") b.runs = v;
  else b[k] = Number(v);
  renderMain();
});
// In loop mode, Enter (or ⌘↵) in the box starts the loop instead of sending; Esc puts the box back.
document.addEventListener("keydown", (e) => {
  const key = e.target?.dataset?.text;
  if (!key || !lpBox.has(key) || e.isComposing || e.keyCode === 229) return;
  if (e.key === "Escape") { e.preventDefault(); e.stopImmediatePropagation(); return lpBoxOff(key); }
  if (e.key !== "Enter" || e.shiftKey) return;
  e.preventDefault(); e.stopImmediatePropagation();
  lpBoxStart(key);
}, true);
// Typing in a loop prompt: Start loop wakes once there are words (the box isn't redrawn on each key).
document.addEventListener("input", (e) => {
  const key = e.target?.dataset?.text;
  if (!key || !lpBox.has(key)) return;
  for (const go of e.target.closest(".composer")?.querySelectorAll("[data-lpb-start]") || []) go.disabled = !e.target.value.trim() || lpBox.get(key).starting;
});

// Esc closes the Edit popup (before anything else takes the key).
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || !lp?.pop || e.isComposing) return;
  e.preventDefault(); e.stopImmediatePropagation();
  lpPopClose();
}, true);
// Tab stays in the popup while it's open: past its last control to its first, and back.
document.addEventListener("keydown", (e) => {
  if (e.key !== "Tab" || !lp?.pop) return;
  const pop = document.querySelector(".lp-pop");
  const all = pop ? [...pop.querySelectorAll("button, input, select, textarea, [tabindex]")].filter((x) => !x.disabled && x.tabIndex >= 0 && x.offsetParent) : [];
  if (!all.length) return;
  const first = all[0], last = all.at(-1), at = document.activeElement;
  if (!pop.contains(at) || (e.shiftKey ? at === first : at === last)) { e.preventDefault(); (e.shiftKey ? last : first).focus(); }
}, true);
