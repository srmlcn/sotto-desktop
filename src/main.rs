//! Sotto desktop app: a native Slint UI over `sotto-core`.
//!
//! The UI (ui/*.slint) never talks to the core itself. It fires `Backend` callbacks;
//! this file runs the matching core call on a Tokio runtime and writes the result
//! back into `AppState` on the UI thread. Errors, including `NotImplemented` from
//! stubbed features, become the in-app alert or an inline notice on the screen.

// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod convert;

use std::future::Future;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use sotto_core::types::*;
use sotto_core::{Core, CoreConfig, CoreError, FeatureStatus};

use convert::*;

slint::include_modules!();

/// Sidebar order: (id, title, group, sotto-core features the screen exercises).
const SCREENS: &[(&str, &str, &str, &[&str])] = &[
    (
        "onboarding",
        "Welcome",
        "Start",
        &["identity.recovery", "identity.device-keys"],
    ),
    (
        "dms",
        "Direct messages",
        "Talk",
        &["messaging.dm", "messaging.extras", "messaging.disappearing"],
    ),
    ("groups", "Groups", "Talk", &["messaging.groups"]),
    ("communities", "Communities", "Talk", &["community.core"]),
    ("channels", "Channels", "Talk", &["community.core"]),
    (
        "voice",
        "Voice and video",
        "Talk",
        &["media.calls", "media.voice-channels"],
    ),
    ("files", "Files", "Share", &["files.transfer"]),
    ("streaming", "Go live", "Share", &["media.streaming"]),
    (
        "contacts",
        "Contacts",
        "Account",
        &["trust.key-transparency"],
    ),
    (
        "devices",
        "Devices",
        "Account",
        &["identity.multi-device", "identity.anonymous"],
    ),
    (
        "settings",
        "Settings",
        "Account",
        &[
            "storage.local-db",
            "server.self-hosting",
            "storage.history-backup",
        ],
    ),
    (
        "status",
        "Project status",
        "Project",
        &["app.project-status"],
    ),
];

/// Bridges UI callbacks to core calls. Cheap to clone into every callback.
#[derive(Clone)]
struct Bridge {
    core: Arc<Core>,
    rt: tokio::runtime::Handle,
    ui: slint::Weak<AppWindow>,
}

impl Bridge {
    /// Runs a core call triggered by a button. Errors open the alert.
    fn act<T, Fut, Ok>(&self, call: impl FnOnce(Arc<Core>) -> Fut, on_ok: Ok)
    where
        T: Send + 'static,
        Fut: Future<Output = Result<T, CoreError>> + Send + 'static,
        Ok: FnOnce(&AppWindow, T) + Send + 'static,
    {
        let fut = call(self.core.clone());
        let ui = self.ui.clone();
        self.rt.spawn(async move {
            let res = fut.await;
            let _ = ui.upgrade_in_event_loop(move |ui| match res {
                Ok(v) => on_ok(&ui, v),
                Err(e) => show_alert(&ui, &e),
            });
        });
    }

    /// Like [`act`](Self::act), for calls with nothing to show on success.
    fn fire<Fut>(&self, call: impl FnOnce(Arc<Core>) -> Fut)
    where
        Fut: Future<Output = Result<(), CoreError>> + Send + 'static,
    {
        self.act(call, |_, ()| {});
    }

    /// Loads data for a screen section. NotImplemented becomes that section's inline
    /// notice instead of an alert, so opening a screen never pops a dialog.
    fn load<T, Fut, Ok, G>(&self, call: impl FnOnce(Arc<Core>) -> Fut, on_ok: Ok, set_gap: G)
    where
        T: Send + 'static,
        Fut: Future<Output = Result<T, CoreError>> + Send + 'static,
        Ok: FnOnce(&AppWindow, T) + Send + 'static,
        G: Fn(&AppState, Gap) + Send + 'static,
    {
        let fut = call(self.core.clone());
        let ui = self.ui.clone();
        self.rt.spawn(async move {
            let res = fut.await;
            let _ = ui.upgrade_in_event_loop(move |ui| match res {
                Ok(v) => {
                    set_gap(&ui.global::<AppState>(), Gap::default());
                    on_ok(&ui, v);
                }
                Err(e) => match gap_for(&e) {
                    Some(gap) => set_gap(&ui.global::<AppState>(), gap),
                    None => show_alert(&ui, &e),
                },
            });
        });
    }

    fn open_screen(&self, id: &str) {
        match id {
            "onboarding" => self.load(
                |c| async move { c.identity_state().await },
                |ui, s| {
                    ui.global::<AppState>()
                        .set_identity_text(identity_text(s).into())
                },
                |st, g| {
                    st.set_identity_text("Identity status unavailable.".into());
                    st.set_identity_gap(g);
                },
            ),
            "dms" | "groups" => self.load(
                |c| async move { c.conversations().await },
                |ui, list| {
                    let st = ui.global::<AppState>();
                    let (direct, groups): (Vec<_>, Vec<_>) = list
                        .into_iter()
                        .partition(|c| c.kind == ConversationKind::Direct);
                    st.set_direct_conversations(model(direct.iter().map(conversation_item)));
                    st.set_group_conversations(model(groups.iter().map(conversation_item)));
                },
                |st, g| st.set_conversations_gap(g),
            ),
            "communities" => self.load(
                |c| async move { c.communities().await },
                |ui, list| {
                    ui.global::<AppState>()
                        .set_communities(model(list.iter().map(community_item)))
                },
                |st, g| st.set_communities_gap(g),
            ),
            "channels" => {
                let community = self.state(|st| st.get_selected_community());
                self.load(
                    move |c| async move { c.channels(CommunityId::new(community)).await },
                    |ui, list| {
                        ui.global::<AppState>()
                            .set_channels(model(list.iter().map(channel_item)))
                    },
                    |st, g| st.set_channels_gap(g),
                );
            }
            "files" => self.load(
                |c| async move { c.transfers().await },
                |ui, list| {
                    ui.global::<AppState>()
                        .set_transfers(model(list.iter().map(transfer_item)))
                },
                |st, g| st.set_transfers_gap(g),
            ),
            "streaming" => self.refresh_streams(String::new(), false),
            "contacts" => self.load(
                |c| async move { c.contacts().await },
                |ui, list| {
                    ui.global::<AppState>()
                        .set_contacts(model(list.iter().map(contact_item)))
                },
                |st, g| st.set_contacts_gap(g),
            ),
            "devices" => {
                self.load(
                    |c| async move { c.profile().await },
                    |ui, p| {
                        let st = ui.global::<AppState>();
                        st.set_profile_text(
                            p.username
                                .map_or("No username".into(), |u| format!("@{u}"))
                                .into(),
                        );
                        st.set_safety_number(p.safety_number.into());
                    },
                    |st, g| {
                        st.set_profile_text("No identity yet.".into());
                        st.set_profile_gap(g);
                    },
                );
                self.load(
                    |c| async move { c.devices().await },
                    |ui, list| {
                        ui.global::<AppState>()
                            .set_devices(model(list.iter().map(device_item)))
                    },
                    |st, g| st.set_devices_gap(g),
                );
            }
            "settings" => self.load(
                |c| async move { c.settings().await },
                |ui, s| {
                    let st = ui.global::<AppState>();
                    st.set_server_url(s.server_url.into());
                    st.set_link_previews(s.link_previews);
                    st.set_always_relay(s.always_relay_calls);
                },
                |st, g| st.set_settings_gap(g),
            ),
            "status" => {
                if let Some(ui) = self.ui.upgrade() {
                    fill_features(&ui, &self.core);
                }
                self.load(
                    |c| async move { c.trust_checks().await },
                    |ui, list| {
                        ui.global::<AppState>()
                            .set_trust_checks(model(list.iter().map(trust_row)))
                    },
                    |st, g| st.set_trust_gap(g),
                );
            }
            _ => {}
        }
    }

    /// Reloads live streams. A manual refresh (`alert`) also shows errors as an alert.
    fn refresh_streams(&self, community: String, alert: bool) {
        let call =
            move |c: Arc<Core>| async move { c.live_streams(CommunityId::new(community)).await };
        let on_ok = |ui: &AppWindow, list: Vec<StreamInfo>| {
            ui.global::<AppState>()
                .set_streams(model(list.iter().map(stream_item)))
        };
        if alert {
            self.act(call, on_ok);
        } else {
            self.load(call, on_ok, |st, g| st.set_streams_gap(g));
        }
    }

    fn state<R>(&self, f: impl FnOnce(&AppState) -> R) -> R {
        let ui = self
            .ui
            .upgrade()
            .expect("UI is alive while its callbacks run");
        f(&ui.global::<AppState>())
    }
}

fn model<T: Clone + 'static>(items: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items.collect::<Vec<_>>())))
}

fn show_alert(ui: &AppWindow, err: &CoreError) {
    let alert = ui.global::<Alert>();
    match err {
        CoreError::NotImplemented {
            feature_name,
            operation,
            milestone,
            ..
        } => {
            alert.set_not_implemented(true);
            alert.set_eyebrow("NOT BUILT YET".into());
            alert.set_title((*feature_name).into());
            alert.set_body(
                format!(
                    "This arrives in {}. sotto-core answered NotImplemented.",
                    milestone_text(*milestone)
                )
                .into(),
            );
            alert.set_operation((*operation).into());
        }
        CoreError::InvalidInput { message } => {
            alert.set_not_implemented(false);
            alert.set_eyebrow("CHECK YOUR INPUT".into());
            alert.set_title("That didn't work".into());
            alert.set_body(sentence(message).into());
            alert.set_operation(SharedString::new());
        }
    }
    alert.set_open(true);
}

fn fill_features(ui: &AppWindow, core: &Core) {
    let features = core.features();
    let st = ui.global::<AppState>();
    st.set_features(model(feature_rows(&features).into_iter()));
    st.set_status_counts(model(status_counts(&features).into_iter()));
    st.set_feature_total(features.len() as i32);
    let status_of = |id: &str| features.iter().find(|f| f.id.id() == id).map(|f| f.status);
    st.set_screens(model(SCREENS.iter().map(|(id, title, group, fs)| {
        // A screen is only as far along as its least-finished feature.
        let worst: Option<FeatureStatus> = fs.iter().filter_map(|f| status_of(f)).min();
        ScreenItem {
            id: (*id).into(),
            title: (*title).into(),
            group: (*group).into(),
            status: worst.map(status_key).unwrap_or_default().into(),
        }
    })));
}

fn wire(ui: &AppWindow, b: &Bridge) {
    let alert = ui.global::<Alert>();
    let weak = ui.as_weak();
    alert.on_dismiss(move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<Alert>().set_open(false);
        }
    });

    let be = ui.global::<Backend>();
    macro_rules! on {
        ($setter:ident, |$b:ident $(, $arg:ident)*| $body:expr) => {{
            let $b = b.clone();
            be.$setter(move |$($arg),*| { $(let $arg = $arg.to_string();)* let _ = &$b; $body });
        }};
    }
    // Same as `on!`, for callbacks whose arguments are not all strings.
    macro_rules! on_raw {
        ($setter:ident, |$b:ident $(, $arg:ident)*| $body:expr) => {{
            let $b = b.clone();
            be.$setter(move |$($arg),*| $body);
        }};
    }

    on!(on_open_screen, |b, id| b.open_screen(&id));

    // Welcome
    on!(on_create_identity, |b| b.act(
        |c| async move { c.create_identity().await },
        |ui, id| ui.global::<AppState>().set_recovery_phrase(model(
            id.recovery_phrase.into_iter().map(SharedString::from)
        )),
    ));
    on!(on_restore_identity, |b, phrase| b.act(
        move |c| async move { c.restore_identity(words(&phrase)).await },
        |ui, _| ui.global::<AppState>().set_screen("dms".into()),
    ));
    on!(on_unlock, |b| b.fire(|c| async move { c.unlock().await }));

    // Conversations
    on!(on_select_conversation, |b, id, title| {
        b.state(|st| {
            st.set_selected_conversation(id.clone().into());
            st.set_selected_conversation_title(title.into());
        });
        b.load(
            move |c| async move { c.messages(ConversationId::new(id), None, 50).await },
            |ui, list| {
                ui.global::<AppState>()
                    .set_messages(model(list.iter().map(message_item)))
            },
            |st, g| st.set_messages_gap(g),
        );
    });
    on!(on_start_dm, |b, username| b.act(
        move |c| async move {
            let contact = c.lookup_username(username).await?;
            c.start_dm(contact.account).await
        },
        |ui, conv| {
            let st = ui.global::<AppState>();
            st.set_selected_conversation(conv.id.0.into());
            st.set_selected_conversation_title(conv.title.into());
        },
    ));
    on!(on_send_text, |b, conv, text| b.act(
        move |c| async move { c.send_text(ConversationId::new(conv), text).await },
        |_, _| {},
    ));
    on!(on_attach_file, |b, conv| b.act(
        move |c| async move { c.send_file(ConversationId::new(conv), PathBuf::new()).await },
        |_, _| {},
    ));
    on_raw!(on_start_call, |b, conv, video| {
        let conv = conv.to_string();
        b.act(
            move |c| async move { c.start_call(ConversationId::new(conv), video).await },
            set_call,
        );
    });
    on!(on_set_disappearing, |b, conv| b.fire(move |c| async move {
        c.set_disappearing_timer(ConversationId::new(conv), Some(86_400))
            .await
    }));
    on!(on_create_group, |b, name, members| b.act(
        move |c| async move {
            let name = if name.trim().is_empty() {
                "New group".to_owned()
            } else {
                name
            };
            c.create_group(name, words(&members).into_iter().map(AccountId).collect())
                .await
        },
        |_, _| {},
    ));

    // Communities and channels
    on!(on_create_community, |b, name| b.act(
        move |c| async move {
            let name = if name.trim().is_empty() {
                "New community".to_owned()
            } else {
                name
            };
            c.create_community(name).await
        },
        |_, _| {},
    ));
    on!(on_join_community, |b, invite| b.act(
        move |c| async move { c.join_community(invite).await },
        |_, _| {},
    ));
    on!(on_select_community, |b, id| b
        .state(|st| st.set_selected_community(id.into())));
    on!(on_select_channel, |b, id| {
        b.state(|st| st.set_selected_channel(id.clone().into()));
        b.load(
            move |c| async move { c.channel_messages(ChannelId::new(id), None, 50).await },
            |ui, list| {
                ui.global::<AppState>()
                    .set_channel_messages(model(list.iter().map(message_item)))
            },
            |st, g| st.set_channel_messages_gap(g),
        );
    });
    on_raw!(on_create_channel, |b, community, name, kind, private| {
        let (community, name) = (community.to_string(), name.to_string());
        let kind = if kind == "Voice" {
            ChannelKind::Voice
        } else {
            ChannelKind::Text
        };
        b.act(
            move |c| async move {
                c.create_channel(CommunityId::new(community), name, kind, private)
                    .await
            },
            |_, _| {},
        );
    });
    on!(on_send_channel_text, |b, channel, text| b.act(
        move |c| async move { c.send_channel_text(ChannelId::new(channel), text).await },
        |_, _| {},
    ));

    // Calls
    on!(on_join_voice_channel, |b, channel| b.act(
        move |c| async move { c.join_voice_channel(ChannelId::new(channel)).await },
        set_call,
    ));
    on_raw!(on_set_muted, |b, call, muted| {
        let call = call.to_string();
        b.act(
            move |c| async move { c.set_muted(CallId::new(call), muted).await },
            move |ui, ()| ui.global::<AppState>().set_muted(muted),
        );
    });
    on!(on_leave_call, |b, call| b.act(
        move |c| async move { c.leave_call(CallId::new(call)).await },
        |ui, ()| {
            let st = ui.global::<AppState>();
            st.set_call_id(SharedString::new());
            st.set_call_status("Not in a call.".into());
            st.set_muted(false);
        },
    ));

    // Files
    on!(on_send_file, |b, conv, path| b.act(
        move |c| async move {
            c.send_file(ConversationId::new(conv), PathBuf::from(path))
                .await
        },
        |_, _| {},
    ));
    on!(on_pause_transfer, |b, id| b.fire(move |c| async move {
        c.pause_transfer(TransferId::new(id)).await
    }));
    on!(on_resume_transfer, |b, id| b.fire(move |c| async move {
        c.resume_transfer(TransferId::new(id)).await
    }));

    // Streaming
    on!(on_start_stream, |b, channel, source, layer| b.act(
        move |c| async move {
            c.start_stream(
                ChannelId::new(channel),
                stream_source(&source),
                layer_id(&layer),
            )
            .await
        },
        |ui, s| ui.global::<AppState>().set_live_stream_id(s.id.0.into()),
    ));
    on!(on_stop_stream, |b, id| b.fire(move |c| async move {
        c.stop_stream(StreamId::new(id)).await
    }));
    on!(on_refresh_streams, |b, community| b
        .refresh_streams(community, true));
    on!(on_watch_stream, |b, id, layer| b.fire(
        move |c| async move {
            let layer = layer_id(&layer);
            c.watch_stream(StreamId::new(id), (layer != "auto").then_some(layer))
                .await
        }
    ));

    // Contacts and devices
    on!(on_lookup_username, |b, username| b.act(
        move |c| async move { c.lookup_username(username).await },
        |_, _| {},
    ));
    on!(on_mark_verified, |b, id| b.fire(move |c| async move {
        c.mark_verified(AccountId::new(id)).await
    }));
    on!(on_start_device_link, |b| b.act(
        |c| async move { c.start_device_link().await },
        |ui, code| ui.global::<AppState>().set_link_code(code.code.into()),
    ));
    on!(on_complete_device_link, |b, code| b.act(
        move |c| async move { c.complete_device_link(code).await },
        |_, _| {},
    ));
    on!(on_revoke_device, |b, id| b.fire(move |c| async move {
        c.revoke_device(DeviceId::new(id)).await
    }));

    // Settings
    on_raw!(on_save_settings, |b, previews, relay| {
        let server_url = b.state(|st| st.get_server_url().to_string());
        let settings = Settings {
            server_url,
            link_previews: previews,
            always_relay_calls: relay,
        };
        b.act(
            move |c| async move { c.update_settings(settings).await },
            |_, _| {},
        );
    });
    on!(on_set_server_url, |b, url| b
        .fire(move |c| async move { c.set_server_url(url).await }));
    on!(on_set_username, |b, username| b.act(
        move |c| async move {
            let username = (!username.trim().is_empty()).then(|| username.trim().to_owned());
            c.set_username(username).await
        },
        |_, _| {},
    ));
    on!(on_export_backup, |b, path| b.fire(move |c| async move {
        c.export_history_backup(PathBuf::from(path)).await
    }));
    on!(on_import_backup, |b, path| b.fire(move |c| async move {
        c.import_history_backup(PathBuf::from(path)).await
    }));
    on!(on_lock, |b| b.fire(|c| async move { c.lock().await }));
}

fn set_call(ui: &AppWindow, call: CallInfo) {
    let st = ui.global::<AppState>();
    st.set_call_status(call_status(&call).into());
    st.set_call_id(call.id.0.into());
}

fn data_dir() -> PathBuf {
    // The real per-platform location arrives with the encrypted store (milestone 2).
    std::env::var_os("SOTTO_DATA_DIR")
        .map_or_else(|| std::env::temp_dir().join("sotto"), PathBuf::from)
}

fn main() -> Result<(), slint::PlatformError> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("sotto-core")
        .enable_all()
        .build()
        .expect("failed to start the async runtime");

    let ui = AppWindow::new()?;
    let bridge = Bridge {
        core: Arc::new(Core::new(CoreConfig {
            data_dir: data_dir(),
        })),
        rt: runtime.handle().clone(),
        ui: ui.as_weak(),
    };

    let st = ui.global::<AppState>();
    st.set_app_version(env!("CARGO_PKG_VERSION").into());
    st.set_core_version(bridge.core.version().into());
    fill_features(&ui, &bridge.core);
    wire(&ui, &bridge);

    // A device with an identity opens on conversations; everything else starts at Welcome.
    let start = runtime
        .block_on(bridge.core.identity_state())
        .map_or("onboarding", |s| {
            if s == IdentityState::None {
                "onboarding"
            } else {
                "dms"
            }
        });
    st.set_screen(start.into());
    bridge.open_screen(start);

    ui.run()
}
