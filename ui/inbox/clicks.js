// Cue UI inbox — its clicks, and the Inbox put into the window (core/addon.js addOn): its tab first in the header's
// switch with how many are new, its records read at boot beside the loops' runs, and its open row as a place for Back
// and Forward. Loaded after loops/clicks.js, whose boot and places it keeps.

addOn.clicks.push((t) => {
  if (view !== "inbox" || !t.closest(".inb")) return false;
  const on = (sel) => t.closest(sel);
  // A row's ⋯: its menu opens (a second click shuts it); any other click in the Inbox shuts it and does its own thing.
  const more = on("[data-inb-more]");
  if (more) { inbMore = inbMore === more.dataset.inbMore ? null : more.dataset.inbMore; renderMain(); return true; }
  const shut = inbMore !== null;
  inbMore = null;
  const unread = on("[data-inb-unread]");
  if (unread) { inbUnread(unread.dataset.inbUnread); return true; }
  const read = on("[data-inb-read]");
  if (read) { inbRead(read.dataset.inbRead); return true; }
  if (shut && !on("[data-inb-row], [data-inb-done], [data-inb-restore], button, a, textarea")) { renderMain(); return true; }
  const row = on("[data-inb-row]");
  if (row) { inbPick(row.dataset.inbRow); renderMain(); return true; }
  // The Archive opened from under the list, ‹ Inbox back (#1673); what's open in the reader stays.
  const arch = on("[data-inb-archive]");
  if (arch) { inbArchiveOn = arch.dataset.inbArchive === "1"; renderMain(); return true; }
  if (on("[data-inb-clear]")) { inbClearAll(); return true; }
  // Dismiss on a question (#1944): to the Archive, and whoever asked is told you passed (inbox/questions.js).
  const dismiss = on("[data-inb-dismiss]");
  if (dismiss) { inbDismiss(dismiss.dataset.inbDismiss); return true; }
  const done = on("[data-inb-done]");
  if (done) { inbDone(done.dataset.inbDone); return true; }
  const restore = on("[data-inb-restore]");
  if (restore) { inbRestore(restore.dataset.inbRestore); return true; }
  const full = on("[data-inb-full]");
  if (full) { const [id, n] = full.dataset.inbFull.split(/:(?=\d+$)/); inbFull(id, +n); return true; }
  const file = on("[data-inb-file]");
  if (file) { invoke("open_link", { url: file.dataset.inbFile }).catch((e) => toast(`Couldn't open it: ${e}`)); return true; }
  const loop = on("[data-inb-loop]");
  if (loop) { lpGoto(loop.dataset.inbLoop); return true; }
  const chat = on("[data-inb-chat]");
  // Where the session lives: a Desk's on its Desk (the lead's in the Desk chat), any other on the Board.
  if (chat) { openWhereItLives(chat.dataset.id || null, chat.dataset.inbChat); return true; }
  const dec = on("[data-inb-decide]");
  if (dec) { lpDecide(dec.dataset.inbRun, dec.dataset.inbDid, dec.dataset.inbDecide); return true; }
  // An item's IF PICKED options as a card (inbox/questions.js): a choice is kept on the card; Pick sends it, as Pick on
  // the item's page does.
  const choice = on('[data-pick][data-id^="pick:"]');
  if (choice) { const card = inbPickItem(choice.dataset.id), [qi, oi] = choice.dataset.pick.split(":").map(Number); if (card) pick(inbPickCard(card), qi, oi); return true; }
  const picked = on("[data-inb-pick]");
  if (picked) { deskAct(picked.dataset.inbPick, "pick", picked); return true; }
  const item = on("[data-inb-item]");
  if (item) { openInDesk(item.dataset.p, item.dataset.inbItem); return true; }
  // The reply box is the Loops view's (inbox/view.js inbBox): sent as it sends there. Your answer to the Desk lead's
  // asking message archives it.
  const send = on("[data-desk-send]");
  if (send) {
    const key = send.dataset.deskSend, rec = inbSel?.startsWith("rec:") && (inbList || []).find((x) => `rec:${x.id}` === inbSel);
    const answers = rec && !rec.done_ms && inbLeadAsks(rec) && send.closest(".inb-qa") && draft(key).text.trim();
    deskSendBox(key);
    if (answers) inbDone(rec.id);
    return true;
  }
  const wake = on("[data-lpv-wake]");
  if (wake) { lpvWakeSend(wake.dataset.lpvWake); return true; }
  return false;
});

// The Inbox tab, before Board, with its count (none at 0); the window still opens on the Board.
addOn.views.push({ id: "inbox", first: true, label: () => { const n = inbCount(); return `Inbox${n ? ` <span class="inb-n">${esc(String(n))}</span>` : ""}`; }, html: () => inboxView() });

// Its records read once the window has its state, after what was read there already (the loops' runs).
const inbBootBefore = addOn.boot;
addOn.boot = () => { inbBootBefore(); inbListen(); };

// Back and Forward: the open row is the place; any other view's place is whose it was.
const inbPlaceBefore = addOn.place, inbGoPlaceBefore = addOn.goPlace;
addOn.place = (v) => (v === "inbox" ? (inbSel ? { sel: inbSel } : null) : inbPlaceBefore(v));
addOn.goPlace = (v, place) => { if (v !== "inbox") return inbGoPlaceBefore(v, place); if (place?.sel) inbPick(place.sel); };
