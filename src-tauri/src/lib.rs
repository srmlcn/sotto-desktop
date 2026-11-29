//! Sotto desktop shell. Owns one `sotto_core::Core` and exposes it to the webview
//! through the commands in [`commands`].

pub mod commands;

use std::sync::Arc;

use sotto_core::{Core, CoreConfig};
use tauri::Manager;

/// Every command the webview may call. Kept in one list so a missing registration is
/// easy to spot in review.
macro_rules! all_commands {
    () => {
        tauri::generate_handler![
            commands::app_info,
            commands::features,
            commands::trust_checks,
            commands::identity_state,
            commands::create_identity,
            commands::confirm_recovery_phrase,
            commands::restore_identity,
            commands::unlock,
            commands::lock,
            commands::profile,
            commands::set_username,
            commands::devices,
            commands::start_device_link,
            commands::complete_device_link,
            commands::revoke_device,
            commands::contacts,
            commands::lookup_username,
            commands::safety_number,
            commands::mark_verified,
            commands::conversations,
            commands::start_dm,
            commands::messages,
            commands::send_text,
            commands::react,
            commands::edit_message,
            commands::delete_message,
            commands::set_disappearing_timer,
            commands::create_group,
            commands::group_members,
            commands::add_member,
            commands::remove_member,
            commands::leave_group,
            commands::communities,
            commands::create_community,
            commands::join_community,
            commands::channels,
            commands::create_channel,
            commands::channel_messages,
            commands::send_channel_text,
            commands::send_file,
            commands::transfers,
            commands::download_file,
            commands::pause_transfer,
            commands::resume_transfer,
            commands::start_call,
            commands::join_voice_channel,
            commands::set_muted,
            commands::leave_call,
            commands::start_stream,
            commands::live_streams,
            commands::watch_stream,
            commands::stop_stream,
            commands::settings,
            commands::update_settings,
            commands::set_server_url,
            commands::export_history_backup,
            commands::import_history_backup,
        ]
    };
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            app.manage(Arc::new(Core::new(CoreConfig { data_dir })));
            Ok(())
        })
        .invoke_handler(all_commands!())
        .run(tauri::generate_context!())
        .expect("error while running the Sotto desktop app");
}
