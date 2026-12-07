//! The Machines commands: list, add, rename, remove, set up, check, log in.

use super::blocking;
use crate::machines;

/// + New → Machine: the machines you added, to run sessions on over SSH.
#[tauri::command]
pub(crate) async fn machines_list() -> Result<Vec<machines::Machine>, String> {
    blocking(machines::list).await
}

#[tauri::command]
pub(crate) async fn machine_add(host: String, name: String, label: Option<String>, folder: Option<String>, trust: Option<bool>) -> Result<machines::Machine, String> {
    blocking(move || {
        let m = machines::settings::add_with(&host, &name, &machines::settings::Changes { label, host: None, folder, trust })?;
        machines::hooks::watch(&m);
        Ok(m)
    })
    .await?
}

/// The Machines window: a machine's name, address, folder or trust changed (each saved as you leave it). A new
/// address is watched afresh.
#[tauri::command]
pub(crate) async fn machine_set(name: String, changes: machines::settings::Changes) -> Result<machines::Machine, String> {
    blocking(move || {
        let was = machines::get(&name).ok_or("that machine isn't added")?;
        let m = machines::settings::update(&name, &changes)?;
        if m.host != was.host {
            machines::hooks::unwatch(&name);
            machines::forget(&was.host);
            machines::hooks::watch(&m);
        }
        Ok(m)
    })
    .await?
}

#[tauri::command]
pub(crate) async fn machine_rename(name: String, label: String) -> Result<machines::Machine, String> {
    blocking(move || machines::rename(&name, &label)).await?
}

#[tauri::command]
pub(crate) async fn machine_remove(name: String) -> Result<(), String> {
    blocking(move || {
        machines::hooks::unwatch(&name);
        machines::remove(&name)
    })
    .await?
}

/// Set up Cue's hooks there, for the agents its check found (never installing any): what it did.
#[tauri::command]
pub(crate) async fn machine_setup(name: String, tools: serde_json::Value) -> Result<Vec<String>, String> {
    let m = machines::get(&name).ok_or("that machine isn't added")?;
    blocking(move || machines::hooks::setup(&m, &tools)).await?
}

/// Can Cue reach it, and what's installed there (it connects, so it takes a moment). Reached: each Desk that starts
/// items there, or lands there, asks it again what it has for that Desk (#1021), and `desks` says what each lacks.
#[tauri::command]
pub(crate) async fn machine_check(hub: tauri::State<'_, std::sync::Arc<crate::hub::Hub>>, name: String) -> Result<serde_json::Value, String> {
    let m = machines::get(&name).ok_or("that machine isn't added")?;
    super::with_hub(&hub, move |h| {
        let mut v = machines::check(&m);
        if v["ok"] == true {
            v["desks"] = serde_json::Value::Array(h.desk_fit_of_machine(&m.name));
        }
        v
    })
    .await
}

/// Log in yourself, in a terminal tab; Cue uses the connection you open.
#[tauri::command]
pub(crate) async fn machine_login(name: String) -> Result<String, String> {
    let m = machines::get(&name).ok_or("that machine isn't added")?;
    blocking(move || machines::login(&m)).await?
}
