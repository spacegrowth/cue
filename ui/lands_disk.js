// Desk settings' Disk space (#1426, desk/hub/landing/disk.rs, desk/build_files.rs): each machine the Desk uses, with its
// free space as Cue last saw it and whether its build files are cleared there (after your yes, asked once in the
// lead's chat); and the Desk's two lists, which Cue suggests from the project and you can change: the build folders
// cleared in a finished item's copy as it lands, and the shared caches trimmed when nothing is building.

/** The Disk space pane (lands.js landsPaneHtml). */
function landsDisk() {
  const rows = deskOf(lands.desk)?.disk || [];
  const line = (m) => {
    const free = m.free_kb == null ? "Not looked at yet" : `${landsKb(m.free_kb)} free`;
    const cleared = m.cleared_kb ? ` Last cleared ${landsKb(m.cleared_kb)}${m.cleared_at ? ` at ${new Date(m.cleared_at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}` : ""}.` : "";
    const how = m.ok
      ? `Build files are cleared as items land, and the shared caches${m.caches_kb ? ` (${landsKb(m.caches_kb)})` : ""} trimmed when nothing is building.${cleared}`
      : m.free_kb == null ? "Cue looks at it every half hour." : "Build files aren't cleared here until you say yes: the lead asks you once.";
    const name = m.label ? m.label.charAt(0).toUpperCase() + m.label.slice(1) : "This Mac";
    return landsRow(name, esc(how), `<b class="ld-disk-free">${esc(free)}</b>`, "", ` data-ld-disk="${esc(m.name)}"`);
  };
  const machinesHtml = rows.length ? rows.map(line).join("") : `<div class="ld-q"><div class="ld-hint">Cue hasn't looked at any machine's disk yet.</div></div>`;
  return `<div class="ld-disk" data-ld-sec="disk">${machinesHtml}</div><h5 class="ld-sub">Build folders</h5>${landsBuildHtml()}`;
}

/** The Desk's two lists, one path a line: asked for when the pane first shows. */
function landsBuildHtml() {
  const a = lands;
  if (!a.build) {
    a.build = { loading: true };
    invoke("desk_build_files", { desk: a.desk }).then(
      (v) => { if (lands === a) { a.build = { v, draft: {} }; renderMain(); } },
      (e) => { if (lands === a) { a.build = { error: String(e) }; renderMain(); } },
    );
  }
  const b = a.build;
  if (b.loading) return `<div class="ld-hint">Looking at the project…</div>`;
  if (b.error) return `<div class="ld-hint">Couldn't read them: ${esc(b.error)}</div>`;
  const boxHtml = (k, label, help) => {
    const text = b.draft[k] ?? (b.v[k] || []).join("\n");
    return `<div class="ld-row stack"><div class="ld-text"><div class="ld-label">${esc(label)}</div><div class="ld-hint">${esc(help)}</div></div>
      <textarea class="ld-cmd ld-build" rows="3" spellcheck="false" data-ld-build="${esc(k)}" aria-label="${esc(label)}" placeholder="One folder a line">${esc(text)}</textarea></div>`;
  };
  const how = "A folder in it, or a full path; {repo} is the project's folder, {copy} the finished copy's folder name, and a last /* takes each folder in it on its own.";
  // Named, so a Desk on the wrong project's folder shows (#1987).
  const d = deskOf(a.desk), at = d?.independent && d.folder && !d.machine ? ` in ${homeless(d.folder)}` : "";
  const said = b.v.set ? "Set by you." : b.v.clear.length || b.v.trim.length ? `Suggested from the project's files${at}: only folders git ignores.` : `Cue found nothing to suggest from the project's files${at}.`;
  const resetHtml = b.v.set ? `<button class="btn" data-ld="build-reset">Use the suggested ones</button>` : "";
  return `<div class="ld-build-lists" data-ld-sec="build">
    ${boxHtml("clear", "Cleared in a finished item's copy", "As it lands. " + how)}
    ${boxHtml("trim", "Shared caches trimmed when nothing is building", "In the project's own folder. One over 30 GB, or any when under 20 GB is free, is cleared. " + how)}
    <div class="ld-hint">${esc(said)} Never a folder git keeps files in, a copy with work not committed, or one a build is using.</div>
    <div class="ld-old-b"><button class="btn primary" data-ld="build-save">Save</button>${resetHtml}</div></div>`;
}

/** Save or Use the suggested ones pressed. */
function landsBuildAct(act) {
  const a = lands, b = a?.build;
  if (!b?.v) return;
  const lines = (k) => (b.draft[k] ?? (b.v[k] || []).join("\n")).split("\n").map((x) => x.trim()).filter(Boolean);
  const args = act === "build-reset" ? { desk: a.desk, clear: [], trim: [], reset: true } : { desk: a.desk, clear: lines("clear"), trim: lines("trim") };
  invoke("desk_build_files_set", args).then(
    (v) => { if (lands === a) { a.build = { v, draft: {} }; toast(act === "build-reset" ? "Back to the suggested build folders" : "Build folders saved", 3000); renderMain(); } },
    (e) => toast(`Couldn't save the build folders: ${e}`, 5000),
  );
}

// What's typed in the lists is kept while the screen draws again.
document.addEventListener("input", (e) => {
  const t = e.target.closest?.("[data-ld-build]");
  if (t && lands?.build?.draft) lands.build.draft[t.dataset.ldBuild] = t.value;
});
