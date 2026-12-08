//! The Inbox tab's commands (hub/inbox.rs): its list, and a message marked read or Done.

use super::with_hub;
use crate::db::InboxMsg;
use crate::hub::Hub;
use std::sync::Arc;
use tauri::State;

/// The Inbox, the newest first: every message not Done, and those marked Done within the last week.
#[tauri::command]
pub(crate) async fn inbox_list(hub: State<'_, Arc<Hub>>) -> Result<Vec<InboxMsg>, String> {
    with_hub(&hub, |h| h.inbox_list()).await
}

/// Message `id` marked: `read` says you read it, `done` moves it to Earlier (read too). The window hears the new
/// list ("inbox").
#[tauri::command]
pub(crate) async fn inbox_mark(hub: State<'_, Arc<Hub>>, id: String, read: bool, done: bool) -> Result<(), String> {
    with_hub(&hub, move |h| h.inbox_mark(&id, read, done)).await
}
