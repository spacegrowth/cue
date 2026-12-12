// A message from an item's page (yours to its holder or the Desk's lead, a send-back, the lead's note) is in the same
// states as any message in the session it went to (#422): its thread, held or queued in it, still on its way.
/** Retry on step `step` of item `id`: its message sent again, as it was. */
async function deskRetry(id, step) {
  try { await invoke("desk_item_act", { id, act: "retry", text: step }); toast("Sent again"); }
  catch (e) { toast(`Not sent: ${e}`, 5000); }
  renderMain();
}
/** Cancel on step `step` of item `id` (#1657): its message that didn't go is let go, never sent again. */
async function deskStepCancel(id, step) {
  try { await invoke("desk_item_act", { id, act: "cancel_msg", text: step }); toast("Cancelled: it won't be sent"); }
  catch (e) { toast(`Couldn't cancel it: ${e}`, 5000); }
  renderMain();
}
/** Cancel on item `id`'s message (at `at`) that couldn't go from its page (#1657): out of its page, and its copy in
 *  the lead's chat too when it was to the lead. Nothing of it was kept to send, so nothing goes later. */
function deskPendCancel(id, at) {
  const p = deskFailedOf(id, at);
  if (!p) return;
  deskPending.set(id, (deskPending.get(id) || []).filter((x) => x !== p));
  if (p.lead) for (const [k, list] of deskSent) deskSent.set(k, list.filter((x) => x !== p.lead));
  toast("Cancelled: it won't be sent");
  renderMain();
}
/** Cancel on your message to the lead (at `at`, Desk `project`) that couldn't go (#1657): out of its chat, and its
 *  item page's copy with it. */
function deskLeadCancel(project, at) {
  const m = (deskSent.get(project) || []).find((x) => String(x.at) === String(at) && x.failed);
  if (!m) return;
  deskSent.set(project, deskSent.get(project).filter((x) => x !== m));
  const pend = deskPendOf(m);
  if (pend) deskPending.set(pend[0], (deskPending.get(pend[0]) || []).filter((x) => x !== pend[1]));
  toast("Cancelled: it won't be sent");
  renderMain();
}
