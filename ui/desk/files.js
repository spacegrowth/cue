// The Desk panel's files (#313): what an item, a session or a crew member changed, listed as diff_overlay.js
// fileListHtml lists them: the first three with +/−, then "and N more files ›", a click on one opening
// its diff over the page.

const DESK_PFILES = 3;
/** Biggest change first. */
const deskBySize = (files) => [...files].sort((a, b) => (b.add || 0) + (b.del || 0) - ((a.add || 0) + (a.del || 0)));
/** A panel section: `head` and how many, then the list; "" with no files. */
const deskPfiles = (head, files, attrs, more) => (files.length ? deskPsec(`${head} · ${files.length}`, fileListHtml(files, { attrs, more, max: DESK_PFILES }), "dk-pfiles") : "");


/** The folder item `i` works in: its own copy, else its teammate's worktree, else its holder's folder; null if none
 *  is known (the viewer then looks from the path alone). */
function deskItemFolder(i) {
  if (i.tree?.path) return i.tree.path;
  const sid = deskHolderSid(i), lead = i.holder?.kind === "crew" ? i.holder.lead_sid : sid;
  const mate = i.holder?.kind === "crew" ? deskMate(lead, i.holder.sid) : i.crew ? deskMate(lead, i.crew) : null;
  return mate?.worktree || (sid && sessionOf(sid)?.cwd) || null;
}

/** Session id → { key, files, bulk, shown }: what its turn has changed so far (deskTurnDiff). */
const deskTurnDiffs = new Map();
/** What session `sid`'s turn has changed so far, read from git against where the turn began: Cue clears a session's
 *  changes as a turn starts and counts them as it ends, so a question mid-turn would show none. Read once per turn
 *  and state; files null while it's read; null when Cue has no start for its turn. */
function deskTurnDiff(sid) {
  const s = extSessionInfo(sid), key = s?.turn_from?.commit ? JSON.stringify([s.turn_from.commit, s.state]) : "";
  const had = deskTurnDiffs.get(sid);
  if (!key) return null;
  if (had?.key === key) return had;
  const rec = { key, files: had?.files || null, bulk: had?.bulk || [] };
  deskTurnDiffs.set(sid, rec);
  diffSince(s, s.turn_from).then((g) => { rec.files = g?.files || []; rec.bulk = g?.bulk || []; }, () => { rec.files = rec.files || []; })
    .then(() => { if (deskTurnDiffs.get(sid) === rec && view === "desk") renderMain(); });
  return rec;
}
/** Session `sid`'s files: what its turn changed (deskTurnDiff). Without a start to read its turn from, the files Cue
 *  counted as its last turn ended, a click opening its Files tab. */
function deskSessFiles(sid) {
  const d = deskTurnDiff(sid), id = esc(sid);
  if (d && !d.files) return deskPsec("Changed this turn", `<div class="ib-dim">Reading git…</div>`, "dk-pfiles");
  const files = deskBySize(d ? d.files : sessionOf(sid)?.changes?.files || []);
  if (d) d.shown = files;
  const at = (n) => (d ? `data-desk-turn-file="${id}" data-n="${n}"` : `data-desk-sess-diff="${id}"`);
  return deskPfiles("Changed this turn", files, at, at(DESK_PFILES));
}

/** A crew member's own files, without its scratch files and installed packages (as its row lists them). */
const deskMateShown = (files) => files.filter((f) => !MATE_SCRATCH.test(f.path) && !MATE_DEPS.test(f.path));
/** What crew member `t`'s Files page (its lead `lead`'s) is for (diff.js dvDeskWant): that member's files only, as its
 *  Diff reads them (team_action "diff"), read again as its state or files change; its scroll kept by its page. */
const deskCrewFilesFor = (lead, t) => {
  const agent = t.agent_id || t.call;
  return { key: `cfiles:crew:${lead}:${agent}`, sid: lead, desk: true, member: { sid: lead, agent, name: t.name || "Teammate", fixed: true },
    sig: JSON.stringify([t.state, mateShownFiles(t), t.stat || ""]) };
};
/** Session `sid`'s file `n`, over the page: the turn's files on the left, file `n` open. */
function deskShowTurnFile(sid, n) {
  const d = deskTurnDiffs.get(sid), name = nameOf(sid, sessionOf(sid)?.project || "");
  const files = d?.shown || d?.files || [];
  diffOverlay(name ? `${name} · this turn` : "This turn", "Changed this turn", files, n, [{ head: `Changed this turn · ${files.length}`, n: files.length }]);
}
