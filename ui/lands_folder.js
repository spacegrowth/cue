"use strict";
// Desk settings → Where does work run? → Project folder (#1987, desk/hub/core/project_folder.rs): the folder on this Mac
// the Desk is for. Suggested build folders, copies and what runs after landing are read from it. Changed here when a
// Desk was started on another project's: saved on Enter or as you leave the box, with Undo; its items stay. When most of
// its items work in another project, that folder is offered. A Desk saved by its project's name has none to change, and
// one whose folder is on another machine only shows it.

/** The Project folder row (lands.js landsPaneHtml). */
function landsFolderHtml() {
  const d = deskOf(lands.desk);
  if (!d?.independent || !d.folder) return "";
  const now = homeless(d.folder);
  if (d.machine) return landsRow("Project folder", `On ${esc(machName(d.machine))}.`, `<span class="ld-mono">${esc(d.folder)}</span>`, "", ` data-ld-sec="folder"`);
  const boxHtml = `<input class="ld-cmd ld-folder" type="text" spellcheck="false" autocomplete="off" aria-label="Project folder" data-ld-project-folder value="${esc(lands.folderDraft ?? now)}">`;
  const seems = d.folder_seems ? homeless(d.folder_seems) : "";
  const seemsHtml = seems ? `<div class="ld-old-b" data-ld-folder-seems><span class="ld-hint">Most of its items work in ${esc(seems)}.</span><button type="button" class="btn" data-ld="folder-seems">Use that folder</button></div>` : "";
  const help = "The project this Desk is for. Build folders to clear, copies and what runs after landing come from it. Changing it keeps the Desk's items; its folders on other machines stay as they are.";
  return landsRow("Project folder", help, "", boxHtml + seemsHtml, ` data-ld-sec="folder"`);
}
/** Save `folder` as the Desk's; `undo`: it's Undo putting the one before back, so no Undo of its own. */
function landsFolderSave(folder, undo = false) {
  const a = lands, d = a && deskOf(a.desk), to = String(folder || "").trim().replace(/(.)\/+$/, "$1");
  if (!d || a.busy) return;
  if (!to || to === d.folder || to === homeless(d.folder)) { a.folderDraft = undefined; return renderMain(); }
  a.busy = true;
  a.quiet = Date.now() + 8000;   // what follows from the folder changes with it: not another change to show
  renderMain();
  invoke("desk_set_folder", { id: d.id || a.desk, folder: to }).then(
    (r) => {
      a.busy = false;
      a.folderDraft = undefined;
      // What was read from the folder before is read again.
      a.build = null;
      a.undo = undo ? null : { words: `Project folder: ${homeless(r.folder)}`, folder: r.before };
      if (lands === a) landsPlanRead(a);
      renderMain();
    },
    (e) => { a.busy = false; toast(`Couldn't change the project folder: ${e}`, 6000); renderMain(); },
  );
}
// What's typed is kept while the screen draws again; saved on Enter, or as you leave the box.
document.addEventListener("input", (e) => {
  if (lands && e.target.matches?.(".ld-dialog [data-ld-project-folder]")) lands.folderDraft = e.target.value;
});
document.addEventListener("change", (e) => {
  if (lands && e.target.matches?.(".ld-dialog [data-ld-project-folder]")) { const v = e.target.value; queueMicrotask(() => landsFolderSave(v)); }
}, true);
