use tauri::{Emitter, Manager};

use crate::{discovery::start_discovery_thread, state::CommandCenterState};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(CommandCenterState::new())
        .setup(|app| {
            let handle = app.handle().clone();
            let state = app.state::<CommandCenterState>().inner().clone();
            start_discovery_thread(handle, state);
            let runtime_app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = crate::personal_runtime::ensure_local(&runtime_app).await {
                    eprintln!("Personal runtime startup: {error}");
                    let _ = runtime_app.emit("personal-startup-error", error);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            crate::commands::get_service_status,
            crate::commands::start_service_discovery,
            crate::personal::choose_personal_source,
            crate::personal::personal_agent_readiness,
            crate::personal_runtime::retry_personal_runtime,
            crate::pack_dev::inspect_dev_pack,
            crate::pack_dev::read_dev_pack_file,
            crate::pack_dev::write_dev_pack_file,
            crate::pack_dev::prepare_dev_pack,
            crate::analyze_dev_pack::analyze_dev_pack,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run command center");
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
