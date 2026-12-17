mod archive;
mod commands;
mod desktop;
mod detector;
mod models;
mod paths;
mod registry;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_id = app.config().identifier.clone();
            desktop::ensure_self_desktop_integration(
                &app_id,
                include_bytes!("../icons/icon.svg"),
                include_bytes!("../icons/128x128@2x.png"),
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_environment_info,
            commands::inspect_source,
            commands::discard_staging,
            commands::inspect_icon_preview,
            commands::install_app,
            commands::install_archive,
            commands::list_installed_apps,
            commands::get_app_logs,
            commands::list_app_icons,
            commands::launch_app,
            commands::update_app_archive,
            commands::update_app_metadata,
            commands::uninstall_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DeskShelf");
}
