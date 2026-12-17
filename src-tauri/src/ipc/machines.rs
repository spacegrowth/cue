//! The Machines commands: list, add, rename, remove, set up, check, log in.

use super::blocking;
use crate::machines;

/// + New → Machine: the machines you added, to run sessions on over SSH.
#[tauri::command]
pub(crate) async fn machines_list() -> Result<Vec<machines::Machine>, String> {
    blocking(machines::list).await
}

/// Adding, renaming or removing a machine changes what each Desk shows of its machines (its settings, the machines
/// at the top of its sessions column, #1606): the window is drawn again with them.
#[tauri::command]
pub(crate) async fn machine_add(hub: tauri::State<'_, std::sync::Arc<crate::hub::Hub>>, host: String, name: String, label: Option<String>, folder: Option<String>, trust: Option<bool>) -> Result<machines::Machine, String> {
    let m = blocking(move || {
        let m = machines::settings::add_with(&host, &name, &machines::settings::Changes { label, host: None, folder, trust })?;
        machines::hooks::watch(&m);
        Ok::<_, String>(m)
    })
    .await??;
    hub.changed();
    Ok(m)
}

/// The Machines window: a machine's name, address, folder or trust changed (each saved as you leave it). A new
/// address is watched afresh.
#[tauri::command]
pub(crate) async fn machine_set(hub: tauri::State<'_, std::sync::Arc<crate::hub::Hub>>, name: String, changes: machines::settings::Changes) -> Result<machines::Machine, String> {
    let m = blocking(move || {
        let was = machines::get(&name).ok_or("that machine isn't added")?;
        let m = machines::settings::update(&name, &changes)?;
        if m.host != was.host {
            machines::hooks::unwatch(&name);
            machines::forget(&was.host);
            machines::hooks::watch(&m);
        }
        Ok::<_, String>(m)
    })
    .await??;
    hub.changed();
    Ok(m)
}

#[tauri::command]
pub(crate) async fn machine_rename(hub: tauri::State<'_, std::sync::Arc<crate::hub::Hub>>, name: String, label: String) -> Result<machines::Machine, String> {
    let m = blocking(move || machines::rename(&name, &label)).await??;
    hub.changed();
    Ok(m)
}

#[tauri::command]
pub(crate) async fn machine_remove(hub: tauri::State<'_, std::sync::Arc<crate::hub::Hub>>, name: String) -> Result<(), String> {
    blocking(move || {
        machines::hooks::unwatch(&name);
        machines::remove(&name)
    })
    .await??;
    hub.changed();
    Ok(())
}

/// Set up Cue's hooks there, for the agents its check found (never installing any): what it did.
#[tauri::command]
pub(crate) async fn machine_setup(name: String, tools: serde_json::Value) -> Result<Vec<String>, String> {
    let m = machines::get(&name).ok_or("that machine isn't added")?;
    blocking(move || machines::hooks::setup(&m, &tools)).await?
}

/// The machine's page → Install Claude Code, Pi or Codex: Claude Code with its own installer, Pi and Codex with npm,
/// never with sudo. What it did, or why not and what to run there instead. The page checks the machine again after.
#[tauri::command]
pub(crate) async fn machine_install(name: String, tool: String) -> Result<String, String> {
    let m = machines::get(&name).ok_or("that machine isn't added")?;
    blocking(move || machines::install::install(&m, &tool)).await?
}

/// Can Cue reach it, and what's installed there (it connects, so it takes a moment). Reached: each Desk that starts
/// items there, or lands there, asks it again what it has for that Desk (#1021), and `desks` says what each lacks.
#[tauri::command]
pub(crate) async fn machine_check(hub: tauri::State<'_, std::sync::Arc<crate::hub::Hub>>, name: String) -> Result<serde_json::Value, String> {
    let m = machines::get(&name).ok_or("that machine isn't added")?;
    super::with_hub(&hub, move |h| {
        let mut v = machines::check(&m);
        if v["ok"] == true {
            // Pi or Codex found there, or not (#1700, #1713): their items go there again once it is.
            let now = crate::clock::now_ms();
            for agent in [crate::hosted::Agent::Pi, crate::hosted::Agent::Codex] {
                let has = v["tools"][agent.program()] == true;
                h.write(|st| crate::desk::hub::landing::no_pi::seen(st, &m.name, agent, has, now));
            }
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
