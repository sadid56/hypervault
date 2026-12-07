mod backup;
mod cloud;
mod crypto;
mod history;
mod models;
mod process;
mod profiles;
mod progress;
mod providers;
mod redact;
mod restore;
mod settings;
mod tools;
mod vault;

use process::ProcessManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(ProcessManager::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            tools::detect_tools,
            tools::install_builtin_tools,
            settings::get_settings,
            settings::save_settings,
            profiles::list_profiles,
            profiles::save_profile,
            profiles::delete_profile,
            profiles::test_connection,
            cloud::list_cloud_targets,
            cloud::save_cloud_target,
            cloud::delete_cloud_target,
            cloud::test_cloud_target,
            backup::run_backup,
            restore::run_restore,
            process::cancel_active_operation,
            history::list_backups,
            history::delete_backup_file,
            history::reveal_in_file_manager,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
