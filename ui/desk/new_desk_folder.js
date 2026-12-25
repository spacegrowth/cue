"use strict";
// New Desk: Folder follows Name until you choose a folder yourself (#1987). The sheet opens on your last folder with the
// cursor in Name, so a Desk named for another project was started on the last one's. A name that is a project's folder
// name, one of your recent folders or one beside the folder filled in, puts that folder in Folder.

/** `first`: the folder the sheet opened with; `yours`: you typed or picked one; `looking`: the look for one, till it's in. */
let ndFollow = { first: "", yours: false, looking: null };
function ndFolderReset() { ndFollow = { first: ndCs[0] ? homeless(ndCs[0].folder) : "", yours: false, looking: null }; }
/** The name changed: the folder it names, else the one the sheet opened with. */
function ndFolderFollow() {
  const f = ndFollow, name = ndNameTyped().toLowerCase();
  if (f.yours || ndMachine) return;
  const last = (p) => ndNorm(p).split("/").pop().toLowerCase();
  const put = (folder) => {
    const box = ndEl?.querySelector("#nd-folder");
    if (ndFollow !== f || f.yours || !box || ndNorm(box.value) === ndNorm(folder) || ndNameTyped().toLowerCase() !== name) return;
    box.value = folder;
    ndFolderChanged();
    ndLookSoon();
  };
  const first = ndCs[0] ? homeless(ndCs[0].folder) : f.first;
  if (!name || last(first) === name) return put(first);
  const recent = ndCs.find((c) => last(c.folder) === name);
  if (recent) return put(homeless(recent.folder));
  const cut = first.lastIndexOf("/");
  if (cut < 1 || name.includes("/")) return put(first);
  f.looking = invoke("folders_under", { typed: first.slice(0, cut + 1) + ndNameTyped() })
    .then((l) => put((l || []).find((p) => last(p) === name) || first), () => {});
}
