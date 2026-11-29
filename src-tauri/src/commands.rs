//! Tauri commands: a thin, one-to-one pass-through to the `sotto-core` facade.
//!
//! No logic lives here. Each command forwards its arguments to the method of the same
//! name and returns the core's result unchanged, so `CoreError::NotImplemented`
//! reaches the UI as `{ kind: "notImplemented", feature, featureName, operation,
//! milestone }`. When a milestone replaces a stub in the core, nothing here changes.

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use sotto_core::types::*;
use sotto_core::{Core, CoreError, FeatureInfo};
use tauri::State;

pub type CoreState<'a> = State<'a, Arc<Core>>;

/// Declares an async command that forwards to `Core::$name`.
macro_rules! forward {
    ($( $name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty; )*) => {$(
        #[tauri::command]
        pub async fn $name(core: CoreState<'_>, $($arg: $ty),*) -> Result<$ret, CoreError> {
            core.$name($($arg),*).await
        }
    )*};
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub app_version: &'static str,
    pub core_version: &'static str,
}

#[tauri::command]
pub fn app_info(core: CoreState<'_>) -> AppInfo {
    AppInfo {
        app_version: env!("CARGO_PKG_VERSION"),
        core_version: core.version(),
    }
}

#[tauri::command]
pub fn features(core: CoreState<'_>) -> Vec<FeatureInfo> {
    core.features()
}

forward! {
    trust_checks() -> Vec<TrustCheck>;

    identity_state() -> IdentityState;
    create_identity() -> NewIdentity;
    confirm_recovery_phrase(words: Vec<String>) -> ();
    restore_identity(phrase: Vec<String>) -> Profile;
    unlock() -> ();
    lock() -> ();
    profile() -> Profile;
    set_username(username: Option<String>) -> Profile;

    devices() -> Vec<Device>;
    start_device_link() -> LinkCode;
    complete_device_link(code: String) -> Device;
    revoke_device(device: DeviceId) -> ();

    contacts() -> Vec<Contact>;
    lookup_username(username: String) -> Contact;
    safety_number(contact: AccountId) -> String;
    mark_verified(contact: AccountId) -> ();

    conversations() -> Vec<ConversationSummary>;
    start_dm(contact: AccountId) -> ConversationSummary;
    messages(conversation: ConversationId, before: Option<MessageId>, limit: u32) -> Vec<Message>;
    send_text(conversation: ConversationId, text: String) -> Message;
    react(message: MessageId, emoji: String) -> ();
    edit_message(message: MessageId, text: String) -> Message;
    delete_message(message: MessageId) -> ();
    set_disappearing_timer(conversation: ConversationId, seconds: Option<u32>) -> ();

    create_group(name: String, members: Vec<AccountId>) -> ConversationSummary;
    group_members(group: ConversationId) -> Vec<Member>;
    add_member(group: ConversationId, member: AccountId) -> ();
    remove_member(group: ConversationId, member: AccountId) -> ();
    leave_group(group: ConversationId) -> ();

    communities() -> Vec<CommunitySummary>;
    create_community(name: String) -> CommunitySummary;
    join_community(invite: String) -> CommunitySummary;
    channels(community: CommunityId) -> Vec<Channel>;
    create_channel(community: CommunityId, name: String, kind: ChannelKind, private: bool) -> Channel;
    channel_messages(channel: ChannelId, before: Option<MessageId>, limit: u32) -> Vec<Message>;
    send_channel_text(channel: ChannelId, text: String) -> Message;

    send_file(conversation: ConversationId, path: PathBuf) -> Transfer;
    transfers() -> Vec<Transfer>;
    download_file(transfer: TransferId, save_to: PathBuf) -> Transfer;
    pause_transfer(transfer: TransferId) -> ();
    resume_transfer(transfer: TransferId) -> ();

    start_call(conversation: ConversationId, video: bool) -> CallInfo;
    join_voice_channel(channel: ChannelId) -> CallInfo;
    set_muted(call: CallId, muted: bool) -> ();
    leave_call(call: CallId) -> ();

    start_stream(channel: ChannelId, source: StreamSource, max_layer: String) -> StreamInfo;
    live_streams(community: CommunityId) -> Vec<StreamInfo>;
    watch_stream(stream: StreamId, layer: Option<String>) -> ();
    stop_stream(stream: StreamId) -> ();

    settings() -> Settings;
    update_settings(settings: Settings) -> Settings;
    set_server_url(url: String) -> ();
    export_history_backup(path: PathBuf) -> ();
    import_history_backup(path: PathBuf) -> ();
}
