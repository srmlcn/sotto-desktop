//! Sotto desktop app: a native Slint UI over `sotto-core`.
//!
//! The UI (ui/*.slint) never talks to the core itself. It fires `Backend` callbacks;
//! this file runs the matching core call on a Tokio runtime and writes the result
//! back into `AppState` on the UI thread. Errors, including `NotImplemented` from
//! stubbed features, become the in-app alert or an inline notice in the view.
//!
//! The layout is a chat app: communities rail, channel or DM list, conversation pane.
//! The built-in Sotto community (see `showcase`) presents the project's progress.

// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod convert;
mod showcase;

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use sotto_core::types::*;
use sotto_core::{Core, CoreConfig, CoreError};

use convert::*;

slint::include_modules!();

/// The release version from the git tag, injected by the release workflow.
const APP_VERSION: &str = match option_env!("SOTTO_VERSION") {
    Some(v) => v,
    None => "dev build",
};

/// Bridges UI callbacks to core calls. Cheap to clone into every callback.
#[derive(Clone)]
struct Bridge {
    core: Arc<Core>,
    rt: tokio::runtime::Handle,
    ui: slint::Weak<AppWindow>,
    /// Each DM's or group's text and voice channel, by conversation id.
    conversations: Arc<Mutex<HashMap<String, (ChannelId, ChannelId)>>>,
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

    /// Loads data for a view. NotImplemented becomes that view's inline notice
    /// instead of an alert, so navigating never pops a dialog.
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

    /// Loads the account shown in the user panel and settings.
    fn load_profile(&self) {
        self.load(
            |c| async move { c.profile().await },
            |ui, p| {
                let st = ui.global::<AppState>();
                let name = p.username.unwrap_or_else(|| "Anonymous".to_owned());
                st.set_profile_initial(initial(&name).into());
                st.set_profile_name(name.into());
                st.set_safety_number(p.safety_number.into());
            },
            |st, g| st.set_profile_gap(g),
        );
    }

    fn open_home(&self) {
        self.state(|st| st.set_mode("home".into()));
        let b = self.clone();
        self.load(
            |c| async move { c.conversations().await },
            move |ui, list| {
                for conv in &list {
                    b.remember(conv);
                }
                ui.global::<AppState>()
                    .set_conversations(model(list.iter().map(conversation_item)))
            },
            |st, g| st.set_conversations_gap(g),
        );
        if self.state(|st| st.get_home_tab() == "friends") {
            self.open_friends();
        }
    }

    fn open_friends(&self) {
        self.state(|st| st.set_home_tab("friends".into()));
        self.load(
            |c| async move { c.contacts().await },
            |ui, list| {
                ui.global::<AppState>()
                    .set_contacts(model(list.iter().map(contact_item)))
            },
            |st, g| st.set_contacts_gap(g),
        );
    }

    /// The communities rail: the built-in Sotto community, then the user's own.
    fn load_communities(&self) {
        let sotto = ListItem {
            id: showcase::COMMUNITY_ID.into(),
            title: showcase::COMMUNITY_NAME.into(),
            initial: "S".into(),
            ..Default::default()
        };
        self.state(|st| st.set_communities(model(std::iter::once(sotto.clone()))));
        self.load(
            |c| async move { c.communities().await },
            move |ui, list| {
                ui.global::<AppState>().set_communities(model(
                    std::iter::once(sotto).chain(list.iter().map(community_item)),
                ))
            },
            |st, g| st.set_communities_gap(g),
        );
    }

    fn open_community(&self, id: String, name: String) {
        self.state(|st| {
            st.set_mode("community".into());
            st.set_selected_community(id.clone().into());
            st.set_selected_community_name(name.into());
            st.set_channels_gap(Gap::default());
        });
        if id == showcase::COMMUNITY_ID {
            let (text, voice): (Vec<_>, Vec<_>) = showcase::CHANNELS.iter().partition(|c| !c.voice);
            let row = |c: &&showcase::ShowChannel| ListItem {
                id: c.id().into(),
                title: c.slug.into(),
                initial: initial(c.slug).into(),
                badge: if c.locked_until().is_some() {
                    "locked"
                } else {
                    ""
                }
                .into(),
                ..Default::default()
            };
            self.state(|st| {
                st.set_text_channels(model(text.iter().map(row)));
                st.set_voice_channels(model(voice.iter().map(row)));
            });
            let first = &showcase::CHANNELS[0];
            self.select_channel(first.id(), first.slug.to_owned(), "text".to_owned());
            return;
        }
        self.state(|st| {
            st.set_text_channels(model(std::iter::empty()));
            st.set_voice_channels(model(std::iter::empty()));
            st.set_selected_channel(SharedString::new());
            st.set_selected_channel_name(SharedString::new());
            st.set_selected_channel_kind("text".into());
            st.set_messages(model(std::iter::empty()));
        });
        self.load(
            move |c| async move { c.channels(CommunityId::new(id)).await },
            |ui, list| {
                let st = ui.global::<AppState>();
                let (voice, text): (Vec<_>, Vec<_>) =
                    list.iter().partition(|c| c.kind == ChannelKind::Voice);
                st.set_text_channels(model(text.into_iter().map(channel_item)));
                st.set_voice_channels(model(voice.into_iter().map(channel_item)));
            },
            |st, g| st.set_channels_gap(g),
        );
    }

    fn select_channel(&self, id: String, name: String, kind: String) {
        let show = showcase::channel(&id);
        self.state(|st| {
            st.set_selected_channel(id.clone().into());
            st.set_selected_channel_name(name.into());
            st.set_selected_channel_kind(kind.clone().into());
            st.set_channel_topic(show.map_or("", |c| c.topic).into());
            let locked = show.and_then(showcase::ShowChannel::locked_until);
            st.set_channel_locked(locked.is_some());
            st.set_channel_unlocks(locked.unwrap_or_default().into());
            st.set_channel_readonly(show.is_some_and(|c| c.feature.is_none()));
            st.set_messages_gap(Gap::default());
            st.set_streams(model(std::iter::empty()));
        });
        if kind == "voice" {
            self.load_streams(ChannelId::new(id.clone()));
        }
        if let Some(ch) = show {
            let posts = showcase::messages(ch, &self.core.features());
            self.state(|st| st.set_messages(model(posts.clone().into_iter())));
            if ch.slug == "verify-us" {
                // Live results from this device go under the claims once checks ship.
                self.load(
                    |c| async move { c.trust_checks().await },
                    move |ui, checks| {
                        ui.global::<AppState>().set_messages(model(
                            posts.into_iter().chain(checks.iter().map(trust_message)),
                        ))
                    },
                    |st, g| st.set_messages_gap(g),
                );
            }
            return;
        }
        self.state(|st| {
            st.set_channel_topic(SharedString::new());
            st.set_messages(model(std::iter::empty()));
        });
        if kind == "text" {
            self.load(
                move |c| async move { c.channel_messages(ChannelId::new(id), None, 50).await },
                |ui, list| {
                    ui.global::<AppState>()
                        .set_messages(model(list.iter().map(chat_message)))
                },
                |st, g| st.set_messages_gap(g),
            );
        }
    }

    /// Streams that are live in a voice channel, or in a DM's or group's call.
    fn load_streams(&self, channel: ChannelId) {
        self.load(
            move |c| async move { c.live_streams(channel).await },
            |ui, list| {
                ui.global::<AppState>()
                    .set_streams(model(list.iter().map(stream_item)))
            },
            |st, g| st.set_streams_gap(g),
        );
    }

    fn remember(&self, conv: &ConversationSummary) {
        self.conversations.lock().expect("lock").insert(
            conv.id.0.clone(),
            (conv.text_channel.clone(), conv.voice_channel.clone()),
        );
    }

    fn select_conversation(&self, id: String, title: String) {
        let (text, voice) = self
            .conversations
            .lock()
            .expect("lock")
            .get(&id)
            .cloned()
            .unwrap_or_else(|| (ChannelId::new(""), ChannelId::new("")));
        self.state(|st| {
            st.set_conversation_text_channel(text.0.into());
            st.set_conversation_voice_channel(voice.0.into());
            st.set_streams(model(std::iter::empty()));
            st.set_home_tab("dm".into());
            st.set_selected_conversation(id.clone().into());
            st.set_selected_conversation_title(title.into());
            st.set_channel_readonly(false);
            st.set_channel_locked(false);
            st.set_messages(model(std::iter::empty()));
        });
        self.load(
            move |c| async move { c.messages(ConversationId::new(id), None, 50).await },
            |ui, list| {
                ui.global::<AppState>()
                    .set_messages(model(list.iter().map(chat_message)))
            },
            |st, g| st.set_messages_gap(g),
        );
    }

    fn open_settings(&self, section: String) {
        self.state(|st| {
            st.set_overlay("settings".into());
            st.set_settings_section(section.clone().into());
        });
        match section.as_str() {
            "account" => self.load_profile(),
            "devices" => self.load(
                |c| async move { c.devices().await },
                |ui, list| {
                    ui.global::<AppState>()
                        .set_devices(model(list.iter().map(device_item)))
                },
                |st, g| st.set_devices_gap(g),
            ),
            "privacy" | "server" => self.load(
                |c| async move { c.settings().await },
                |ui, s| {
                    let st = ui.global::<AppState>();
                    st.set_server_url(s.server_url.into());
                    st.set_link_previews(s.link_previews);
                    st.set_always_relay(s.always_relay_calls);
                },
                |st, g| st.set_settings_gap(g),
            ),
            _ => {}
        }
    }

    /// Where files go: the open text channel, or the open DM's text channel.
    fn text_channel(&self) -> ChannelId {
        self.state(|st| {
            ChannelId::new(if st.get_mode() == "home" {
                st.get_conversation_text_channel()
            } else {
                st.get_selected_channel()
            })
        })
    }

    /// Where streams go: the open voice channel, or the open DM's voice channel.
    fn voice_channel(&self) -> ChannelId {
        self.state(|st| {
            ChannelId::new(if st.get_mode() == "home" {
                st.get_conversation_voice_channel()
            } else {
                st.get_selected_channel()
            })
        })
    }

    /// Opens the app shell on the Sotto community's #welcome.
    fn enter_app(&self) {
        self.state(|st| st.set_view("app".into()));
        self.load_profile();
        self.load_communities();
        self.open_community(
            showcase::COMMUNITY_ID.to_owned(),
            showcase::COMMUNITY_NAME.to_owned(),
        );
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

fn close_overlay(ui: &AppWindow) {
    ui.global::<AppState>().set_overlay(SharedString::new());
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

    // Onboarding
    on!(on_create_identity, |b| b.act(
        |c| async move { c.create_identity().await },
        |ui, id| ui
            .global::<AppState>()
            .set_recovery_phrase(phrase_text(&id.recovery_phrase).into()),
    ));
    on!(on_restore_identity, |b, phrase| {
        let b2 = b.clone();
        b.act(
            move |c| async move { c.restore_identity(words(&phrase)).await },
            move |_, _| b2.enter_app(),
        );
    });
    on!(on_unlock, |b| {
        let b2 = b.clone();
        b.act(
            |c| async move { c.unlock().await },
            move |_, ()| b2.enter_app(),
        );
    });
    on!(on_skip_onboarding, |b| b.enter_app());

    // Navigation
    on!(on_open_home, |b| b.open_home());
    on!(on_open_friends, |b| b.open_friends());
    on!(on_open_community, |b, id, name| b.open_community(id, name));
    on!(on_open_settings, |b, section| b.open_settings(section));
    on!(on_select_conversation, |b, id, title| b
        .select_conversation(id, title));
    on!(on_select_channel, |b, id, name, kind| b
        .select_channel(id, name, kind));

    // Chat
    on!(on_send_message, |b, text| {
        let (dm, conv) = b.state(|st| {
            (
                st.get_mode() == "home",
                st.get_selected_conversation().to_string(),
            )
        });
        if dm {
            b.act(
                move |c| async move { c.send_text(ConversationId::new(conv), text).await },
                |_, _| {},
            );
        } else {
            let ch = b.text_channel();
            b.act(
                move |c| async move { c.send_channel_text(ch, text).await },
                |_, _| {},
            );
        }
    });
    on!(on_try_locked, |b| {
        let id = b.state(|st| st.get_selected_channel().to_string());
        let Some(demo) = showcase::channel(&id).and_then(|c| c.demo) else {
            return;
        };
        let channel = ChannelId::new(id);
        match demo {
            showcase::Demo::SendText => b.act(
                |c| async move {
                    c.send_text(ConversationId::new("preview"), "Hello from Sotto".into())
                        .await
                },
                |_, _| {},
            ),
            showcase::Demo::CreateGroup => b.act(
                |c| async move { c.create_group("Preview group".into(), Vec::new()).await },
                |_, _| {},
            ),
            showcase::Demo::SendFile => b.act(
                |c| async move {
                    c.send_file(ChannelId::new("preview"), PathBuf::from("preview.txt"))
                        .await
                },
                |_, _| {},
            ),
            showcase::Demo::JoinVoice => b.act(
                move |c| async move { c.join_voice_channel(channel).await },
                set_call,
            ),
            showcase::Demo::StartStream => b.act(
                move |c| async move {
                    c.start_stream(channel, StreamSource::Screen, "1080p60".into())
                        .await
                },
                |ui, s| ui.global::<AppState>().set_live_stream_id(s.id.0.into()),
            ),
        }
    });
    on!(on_attach_file, |b, path| {
        // Any text channel takes files, including a DM's or group's.
        let channel = b.text_channel();
        b.act(
            move |c| async move { c.send_file(channel, PathBuf::from(path)).await },
            |ui, _| close_overlay(ui),
        );
    });
    on!(on_set_disappearing, |b| {
        let conv = b.state(|st| ConversationId::new(st.get_selected_conversation()));
        b.fire(move |c| async move { c.set_disappearing_timer(conv, Some(86_400)).await });
    });
    on!(on_start_dm, |b, username| {
        let b2 = b.clone();
        b.act(
            move |c| async move {
                let contact = c.lookup_username(username).await?;
                c.start_dm(contact.account).await
            },
            move |_, conv| {
                b2.remember(&conv);
                b2.select_conversation(conv.id.0, conv.title);
            },
        );
    });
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
        |ui, _| close_overlay(ui),
    ));

    // Voice: a DM call from the chat header, or the open voice channel.
    on_raw!(on_start_call, |b, video| {
        let conv = b.state(|st| ConversationId::new(st.get_selected_conversation()));
        let b2 = b.clone();
        b.act(
            move |c| async move { c.start_call(conv, video).await },
            move |ui, call| {
                set_call(ui, call);
                // The call happens in the DM's voice channel, so its streams show here.
                b2.load_streams(b2.voice_channel());
            },
        );
    });
    on!(on_join_voice, |b| {
        let channel = b.state(|st| ChannelId::new(st.get_selected_channel()));
        b.act(
            move |c| async move { c.join_voice_channel(channel).await },
            set_call,
        );
    });
    on_raw!(on_set_muted, |b, muted| {
        let call = b.state(|st| st.get_call_id().to_string());
        if call.is_empty() {
            // Not in a call: just remember the choice for the next one.
            b.state(|st| st.set_muted(muted));
            return;
        }
        b.act(
            move |c| async move { c.set_muted(CallId::new(call), muted).await },
            move |ui, ()| ui.global::<AppState>().set_muted(muted),
        );
    });
    on!(on_leave_call, |b| {
        let call = b.state(|st| st.get_call_id().to_string());
        b.act(
            move |c| async move { c.leave_call(CallId::new(call)).await },
            |ui, ()| {
                let st = ui.global::<AppState>();
                st.set_in_call(false);
                st.set_call_id(SharedString::new());
                st.set_call_status(SharedString::new());
            },
        );
    });
    on!(on_start_stream, |b, source, layer| {
        // Any voice channel takes streams, including a DM's or group's call.
        let channel = b.voice_channel();
        b.act(
            move |c| async move {
                c.start_stream(channel, stream_source(&source), layer_id(&layer))
                    .await
            },
            |ui, s| {
                ui.global::<AppState>().set_live_stream_id(s.id.0.into());
                close_overlay(ui);
            },
        );
    });
    on!(on_stop_stream, |b| {
        let id = b.state(|st| st.get_live_stream_id().to_string());
        b.act(
            move |c| async move { c.stop_stream(StreamId::new(id)).await },
            |ui, ()| {
                ui.global::<AppState>()
                    .set_live_stream_id(SharedString::new())
            },
        );
    });
    on!(on_watch_stream, |b, id, layer| b.fire(
        move |c| async move {
            let layer = layer_id(&layer);
            c.watch_stream(StreamId::new(id), (layer != "auto").then_some(layer))
                .await
        }
    ));

    // Communities
    on!(on_create_community, |b, name| {
        let b2 = b.clone();
        b.act(
            move |c| async move {
                let name = if name.trim().is_empty() {
                    "New community".to_owned()
                } else {
                    name
                };
                c.create_community(name).await
            },
            move |ui, _| {
                close_overlay(ui);
                b2.load_communities();
            },
        );
    });
    on!(on_join_community, |b, invite| {
        let b2 = b.clone();
        b.act(
            move |c| async move { c.join_community(invite).await },
            move |ui, _| {
                close_overlay(ui);
                b2.load_communities();
            },
        );
    });
    on_raw!(on_create_channel, |b, name, kind, private| {
        let name = name.to_string();
        let kind = if kind == "Voice" {
            ChannelKind::Voice
        } else {
            ChannelKind::Text
        };
        let (community, community_name) = b.state(|st| {
            (
                st.get_selected_community().to_string(),
                st.get_selected_community_name().to_string(),
            )
        });
        let b2 = b.clone();
        b.act(
            move |c| async move {
                c.create_channel(CommunityId::new(community), name, kind, private)
                    .await
            },
            move |ui, ch| {
                close_overlay(ui);
                b2.open_community(ch.community.0, community_name);
            },
        );
    });

    // Friends
    on!(on_lookup_username, |b, username| {
        let b2 = b.clone();
        b.act(
            move |c| async move { c.lookup_username(username).await },
            move |_, _| b2.open_friends(),
        );
    });
    on!(on_mark_verified, |b, id| b.fire(move |c| async move {
        c.mark_verified(AccountId::new(id)).await
    }));

    // Settings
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
    on!(on_set_username, |b, username| {
        let b2 = b.clone();
        b.act(
            move |c| async move {
                let username = (!username.trim().is_empty()).then(|| username.trim().to_owned());
                c.set_username(username).await
            },
            move |_, _| b2.load_profile(),
        );
    });
    on!(on_export_backup, |b, path| b.fire(move |c| async move {
        c.export_history_backup(PathBuf::from(path)).await
    }));
    on!(on_import_backup, |b, path| b.fire(move |c| async move {
        c.import_history_backup(PathBuf::from(path)).await
    }));
    on!(on_lock, |b| b.act(
        |c| async move { c.lock().await },
        |ui, ()| {
            let st = ui.global::<AppState>();
            st.set_overlay(SharedString::new());
            st.set_view("onboarding".into());
        },
    ));
}

/// Numbers the recovery words so they're easy to copy down in order.
fn phrase_text(words: &[String]) -> String {
    words
        .iter()
        .enumerate()
        .map(|(i, w)| format!("{:>2}. {w}", i + 1))
        .collect::<Vec<_>>()
        .join("   ")
}

fn set_call(ui: &AppWindow, call: CallInfo) {
    let st = ui.global::<AppState>();
    st.set_in_call(true);
    st.set_call_title(if st.get_mode() == "home" {
        st.get_selected_conversation_title()
    } else {
        st.get_selected_channel_name()
    });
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
        conversations: Arc::default(),
    };

    let st = ui.global::<AppState>();
    st.set_app_version(APP_VERSION.into());
    st.set_core_version(bridge.core.version().into());
    wire(&ui, &bridge);

    // A device with an identity goes straight to the app; otherwise start at Welcome.
    let state = runtime.block_on(bridge.core.identity_state());
    st.set_identity_text(
        state
            .as_ref()
            .map_or("Identity status unavailable.", |s| identity_text(*s))
            .into(),
    );
    match state {
        Ok(IdentityState::None) => {}
        Ok(_) => bridge.enter_app(),
        Err(e) => {
            if let Some(gap) = gap_for(&e) {
                st.set_identity_text(SharedString::new());
                st.set_identity_gap(gap);
            }
        }
    }

    ui.run()
}
