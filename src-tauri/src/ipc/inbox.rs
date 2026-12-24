//! The Inbox tab's commands (hub/inbox.rs): its list, a message marked read or archived, Clear all, and a message
//! brought back from the Archive.

use super::with_hub;
use crate::db::InboxMsg;
use crate::hub::Hub;
use std::sync::Arc;
use tauri::State;

/// The Inbox, the newest first: every message not archived, and the newest archived ones.
#[tauri::command]
pub(crate) async fn inbox_list(hub: State<'_, Arc<Hub>>) -> Result<Vec<InboxMsg>, String> {
    with_hub(&hub, |h| h.inbox_list()).await
}

/// Message `id` marked: `read` says you read it, `done` archives it (read too). The window hears the new list
/// ("inbox").
#[tauri::command]
pub(crate) async fn inbox_mark(hub: State<'_, Arc<Hub>>, id: String, read: bool, done: bool) -> Result<(), String> {
    with_hub(&hub, move |h| h.inbox_mark(&id, read, done)).await
}

/// Clear all: every message in the Inbox archived, but a question still waiting on you. The window hears the new list.
#[tauri::command]
pub(crate) async fn inbox_clear(hub: State<'_, Arc<Hub>>) -> Result<(), String> {
    with_hub(&hub, |h| h.inbox_clear()).await
}

/// Question `key` dismissed without an answer (#1944): kept in the Archive as "Dismissed". The window hears the new
/// list.
#[tauri::command]
pub(crate) async fn inbox_dismiss(hub: State<'_, Arc<Hub>>, key: String, sid: String, title: String, body: String) -> Result<(), String> {
    with_hub(&hub, move |h| h.inbox_dismiss(&key, &sid, &title, &body)).await
}

/// Message `id` brought back from the Archive into the Inbox. The window hears the new list.
#[tauri::command]
pub(crate) async fn inbox_restore(hub: State<'_, Arc<Hub>>, id: String) -> Result<(), String> {
    with_hub(&hub, move |h| h.inbox_restore(&id)).await
}
