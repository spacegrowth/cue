// Cue UI app — typing into the window's fields, and pictures pasted or dropped into a box.

/** A field typed into: History's session picker, the quick phrases (saved half a second after you stop, not on
 *  "change": a redraw while you type swaps the field for a new one, and the new one never fires "change"), and
 *  every text box's draft, with what each box does as you type. */
function onInput(e) {
  if (e.target.matches?.("[data-hsession]")) { histSession = e.target.value; histOpen = null; return renderMain(); }
  if (e.target.matches?.("[data-dk-act-f]")) return deskActFilterSet(e.target);
  if (e.target.matches?.("[data-dk-awf-f]")) return deskAwfSet(e.target);
  if (e.target.matches?.("[data-owner-names]")) { ownerNamesEdit = e.target.value; return; }
  if (e.target.matches?.("[data-quick-edit]")) { qpEdit = [...document.querySelectorAll("[data-quick-edit]")].map((i) => i.value); clearTimeout(qpSaveAt); qpSaveAt = setTimeout(saveQuickPhrases, 500); return; }
  if (e.target.matches?.("[data-send-at-time]")) { sendAtTime = e.target.value || sendAtTime; const go = e.target.parentElement?.querySelector("[data-send-at-go]"); if (go) go.textContent = `Send ${sendAtWhen(sendAtTime).words}`; return; }
  const id = e.target.dataset?.text;
  if (!id) return;
  draft(id).text = e.target.value;
  if (id === "find-live") { liveSel = 0; return runSearch(e.target.value); }
  if (id === "find-sessions") return renderMain();
  if (id === "hv-desk-find" || id === "hv-loop-find") { hvAt = 0; return renderMain(); }
  // The Desk's Activity search (#789): the list drawn again as you type, from its top.
  if (id.startsWith("dk-act-find:")) { deskMovesShown.delete(id.slice(12)); return renderMain(); }
  // The Away tab's search (#863): the times away that match, as you type.
  if (id.startsWith("dk-away-find:")) return renderMain();
  // The box at the top of Items (#1872): the list keeps only what matches, as you type.
  if (id.startsWith("desk-qa:")) { saveDrafts(); return renderMain(); }
  if (id === "new-cwd") { nfFolderOpen = true; nfFolderQ = e.target.value; nfFolderSel = -1; saveDrafts(); return renderMain(); }
  if (id === "new-pi-model") { newPiModel = e.target.value.replace(/\s+/g, ""); remember("newPiModel", newPiModel); remember("newPiModelOther", newPiModel); return; }
  if (id === "new-model-id") { newModel = e.target.value.replace(/\s+/g, ""); remember("newModel", newModel); remember("newModelOther", newModel); return; }
  saveDrafts();
  if (cmdShut === id) cmdShut = null;
  cmdSel = 0;
  refreshCmd(id);
  grow(e.target);
  const b = e.target.closest(".composer")?.querySelector(".btn.send");
  if (b && !b.dataset.held) b.disabled = !e.target.value.trim() && !draft(id).images.length;
}

/** The box a paste or drop lands in, if it takes pictures and files. */
const dropKey = (e) => e.target.closest?.("[data-drop]")?.dataset.drop;
/** Pictures and files pasted into a box (one it doesn't take is refused by name: chat/patch.js attach). Plain text
 *  pastes as text. The web view sometimes hands over neither a file nor words (a file copied in Finder, a hidden
 *  image): macOS is asked for the files copied in Finder first (#2014), then for a picture. */
async function onPaste(e) {
  const key = dropKey(e);
  if (!key) return;
  const cd = e.clipboardData;
  const files = [...(cd?.items || [])].filter((i) => i.kind === "file").map((i) => i.getAsFile()).filter(Boolean);
  if (files.length) { e.preventDefault(); return attach(key, files); }
  if (!cd?.getData("text/plain")) {
    e.preventDefault();
    const copied = await invoke("clipboard_files").catch(() => []);
    if (copied?.length) return attachCopied(key, copied);
    const data = await invoke("clipboard_image");
    if (data) { draft(key).images.push({ name: "pasted image", mime: "image/png", data }); renderMain(); document.querySelector(`[data-text="${CSS.escape(key)}"]`)?.focus(); }
  }
}
/** Files copied in Finder, as Cue read them ({ name, mime, size, data }: no data when it didn't take one), into box
 *  `key`; one it doesn't take or that's too big is refused by name, as a picked one is. */
function attachCopied(key, copied) {
  for (const c of copied.slice(0, 6)) {
    if (!attachable({ name: c.name, type: c.mime, size: c.size }) || !c.data) continue;
    draft(key).images.push({ name: c.name, mime: c.mime, data: c.data });
  }
  renderMain();
  document.querySelector(`[data-text="${CSS.escape(key)}"]`)?.focus();
}
/** Pictures and files dropped on a box. */
function onDrop(e) {
  const key = dropKey(e);
  if (!key) return;
  e.preventDefault();
  attach(key, [...(e.dataTransfer?.files || [])]);
}

/** A setting's field changed: History's keep count, the usage file, your names (Privacy), + New's model (Other…: the id you typed last
 *  time comes back, so a one-off pick of a listed model doesn't lose it), a quick phrase. */
function onChange(e) {
  if (e.target.matches("[data-keep-custom]")) setSetting("history.keep", Math.max(10, Math.round(+e.target.value || 0)));
  if (e.target.matches("[data-usage-file]")) setSetting("usage.file", e.target.value.trim());
  if (e.target.matches("[data-hf-phrase]")) setSetting("voice.send_phrase", e.target.value.trim());   // hands-free's (chat/handsfree.js)
  if (e.target.matches("[data-owner-names]")) { ownerNamesEdit = e.target.value; saveOwnerNames(); }
  if (e.target.matches("[data-model]")) {
    newModel = e.target.value === OTHER ? remembered("newModelOther") || "" : e.target.value;
    remember("newModel", newModel); renderMain();
    return e.target.value === OTHER && document.querySelector('[data-text="new-model-id"]')?.focus();
  }
  if (e.target.matches("[data-pi-model]")) {
    newPiModel = e.target.value === OTHER ? remembered("newPiModelOther") || "" : e.target.value;
    remember("newPiModel", newPiModel); renderMain();
    return e.target.value === OTHER && document.querySelector('[data-text="new-pi-model"]')?.focus();
  }
  if (e.target.matches("[data-codex-model]")) { newCodexModel = e.target.value; remember("newCodexModel", newCodexModel); return renderMain(); }
  if (e.target.matches("[data-quick-edit]")) { saveQuickPhrases(); qpEdit = null; }
}

/** Images: 📎 picks a file; paste and drag-and-drop work on any box that takes them. Leaving a quick phrase field
 *  saves it at once (Esc closing Settings, a click elsewhere). */
function bindInputs(app) {
  app.addEventListener("input", onInput);
  app.addEventListener("paste", onPaste);
  app.addEventListener("dragover", (e) => { if (dropKey(e)) e.preventDefault(); });
  app.addEventListener("drop", onDrop);
  app.addEventListener("focusout", (e) => { if (e.target.matches?.("[data-quick-edit]")) saveQuickPhrases(); if (e.target.matches?.("[data-owner-names]")) saveOwnerNames(); });
  app.addEventListener("change", onChange);
}
