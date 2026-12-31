// Cue UI desk — Open preview on an item (#1484, src-tauri/src/desk/preview.rs): when an item's session says its app
// runs on a port (its PREVIEW: line), the item's page offers Open preview and its row says "preview". Cue checks
// something answers there (carrying the port from another machine first); when nothing does, "Preview stopped" with
// Ask it to start again. Loaded after desk/c_item.js (index.html, mini.html).

/** What Cue last said of each item's preview: id → { at (ms), answering, url, moved, err }. */
const deskPreviewSeen = new Map();
/** Items whose preview Cue is being asked about right now. */
const deskPreviewAsking = new Set();
/** How long what Cue said of a preview stands before it's asked again, as a page or row with it is drawn. */
const DESK_PREVIEW_STALE_MS = 20000;
/** Whether item `i` has a preview to offer: its session named a port, and it isn't done or dropped. */
const deskHasPreview = (i) => !!i?.preview?.length && !["done", "dropped"].includes(i.state);
/** Ask Cue about item `id`'s preview (desk_preview); the page and rows are drawn again with the answer. */
async function deskPreviewLook(id) {
  if (deskPreviewAsking.has(id)) return deskPreviewSeen.get(id);
  deskPreviewAsking.add(id);
  let seen;
  try {
    const r = await invoke("desk_preview", { id });
    seen = { at: Date.now(), answering: !!r?.answering, url: r?.url || "", moved: r?.moved || "", err: "" };
  } catch (e) {
    seen = { at: Date.now(), answering: false, url: "", moved: "", err: String(e?.message || e || "") };
  }
  deskPreviewAsking.delete(id);
  deskPreviewSeen.set(id, seen);
  renderMain();
  return seen;
}
/** What Cue said of item `i`'s preview, asked again (after this draw) when it's older than DESK_PREVIEW_STALE_MS. */
function deskPreviewState(i) {
  const seen = deskPreviewSeen.get(i.id);
  if (!seen || Date.now() - seen.at > DESK_PREVIEW_STALE_MS) setTimeout(() => deskPreviewLook(i.id), 0);
  return seen;
}
/** Item `i`'s preview on its page, beside its buttons: Open preview, or Preview stopped with Ask it to start again
 *  (its machine can't be reached: why). Under it, when a port opens here on another number, that. "" with none. */
function deskPreviewHtml(i) {
  if (!deskHasPreview(i)) return "";
  const seen = deskPreviewState(i);
  if (seen && !seen.answering) {
    const whyHtml = seen.err ? `<span class="dk-prev-why">${esc(seen.err)}</span>` : "";
    return `<span class="dk-prev-off">Preview stopped</span>${whyHtml}<button class="btn small" data-desk-preview-ask data-id="${esc(i.id)}">Ask it to start again</button>`;
  }
  const movedHtml = seen?.moved ? `<span class="dk-prev-why">${esc(seen.moved)}</span>` : "";
  return `<button class="btn small" data-desk-preview data-id="${esc(i.id)}">Open preview</button>${movedHtml}`;
}
/** Item `i`'s row says "preview" (opens it), or "preview stopped"; "" with none. */
function deskPreviewTag(i) {
  if (!deskHasPreview(i)) return "";
  const seen = deskPreviewState(i);
  return seen && !seen.answering ? `<span class="dkn-prev off">preview stopped</span>` : `<button class="dkn-prev" data-desk-preview data-id="${esc(i.id)}">preview</button>`;
}
/** Open preview: Cue checks again that something answers, then your browser opens it; else it says Preview stopped. */
async function deskPreviewOpen(id) {
  const seen = await deskPreviewLook(id);
  if (seen?.answering && seen.url) await invoke("open_link", { url: seen.url }).catch((e) => toast(String(e)));
}
/** Ask it to start again: its session is told, in the item's chat, that its preview stopped. */
async function deskPreviewAsk(id) {
  const text = `The preview stopped: nothing answers on its port. Start it again on a free port and say the PREVIEW: #${id} line.`;
  try {
    await invoke("desk_item_act", { id, act: "notice", text });
    deskPreviewSeen.delete(id);
    toast("Asked it to start the preview again");
  } catch (e) {
    toast(String(e?.message || e));
  }
}
deskClicks({
  deskPreview: (el) => deskPreviewOpen(el.dataset.id),
  deskPreviewAsk: (el) => deskPreviewAsk(el.dataset.id),
});
