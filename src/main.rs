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

mod clipboard;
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

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A conversation's text channel, voice channel, and whether it's a group.
type ConversationChannels = (ChannelId, ChannelId, bool);

/// Bridges UI callbacks to core calls. Cheap to clone into every callback.
#[derive(Clone)]
struct Bridge {
    core: Arc<Core>,
    rt: tokio::runtime::Handle,
    ui: slint::Weak<AppWindow>,
    /// Each DM's or group's text and voice channel, and whether it's a group, by
    /// conversation id.
    conversations: Arc<Mutex<HashMap<String, ConversationChannels>>>,
    /// The new identity between creation and the check: its words (for Copy and for
    /// checking what the user types) and the positions the core asks to confirm.
    pending: Arc<Mutex<Option<NewIdentity>>>,
    /// Unsent text per conversation or channel, so a draft stays with where it was
    /// typed and can't be sent somewhere else by mistake.
    drafts: Arc<Mutex<Drafts>>,
}

#[derive(Debug, Default)]
struct Drafts {
    /// Where the composer currently points (see [`draft_target`]).
    current: String,
    /// Drafts left behind elsewhere.
    saved: HashMap<String, String>,
}

impl Drafts {
    /// The composer now points at `next` and holds `text`. Files `text` under the old
    /// target and returns what the composer should show for `next`, or `None` when
    /// nothing changed.
    fn switch(&mut self, next: String, text: String) -> Option<String> {
        if next == self.current {
            return None;
        }
        let prev = std::mem::replace(&mut self.current, next.clone());
        if text.is_empty() {
            self.saved.remove(&prev);
        } else {
            self.saved.insert(prev, text);
        }
        Some(self.saved.remove(&next).unwrap_or_default())
    }
}

/// What the composer is writing to right now: a DM, a channel, or nothing.
fn draft_target(st: &AppState) -> String {
    if st.get_mode() == "home" {
        if st.get_home_tab() == "dm" {
            format!("dm:{}", st.get_selected_conversation())
        } else {
            String::new()
        }
    } else {
        format!("ch:{}", st.get_selected_channel())
    }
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
                // "No identity yet" / "locked" while looking around: the view stays empty.
                Err(CoreError::InvalidState { .. }) => {}
                Err(e) => match gap_for(&e) {
                    Some(gap) => set_gap(&ui.global::<AppState>(), gap),
                    None => show_alert(&ui, &e),
                },
            });
        });
    }

    /// Runs a slow onboarding call (key derivation takes a moment) with the buttons
    /// showing progress. Errors open the alert.
    fn onboard<T, Fut, Ok>(&self, call: impl FnOnce(Arc<Core>) -> Fut, on_ok: Ok)
    where
        T: Send + 'static,
        Fut: Future<Output = Result<T, CoreError>> + Send + 'static,
        Ok: FnOnce(&AppWindow, T) + Send + 'static,
    {
        self.state(|st| st.set_onboarding_busy(true));
        let fut = call(self.core.clone());
        let ui = self.ui.clone();
        self.rt.spawn(async move {
            let res = fut.await;
            let _ = ui.upgrade_in_event_loop(move |ui| {
                ui.global::<AppState>().set_onboarding_busy(false);
                match res {
                    Ok(v) => on_ok(&ui, v),
                    Err(e) => show_alert(&ui, &e),
                }
            });
        });
    }

    /// Shows an error the UI found itself, before calling the core.
    fn alert(&self, err: CoreError) {
        if let Some(ui) = self.ui.upgrade() {
            show_alert(&ui, &err);
        }
    }

    /// Loads the account shown in the user panel and settings.
    fn load_profile(&self) {
        self.load(
            |c| async move { c.profile().await },
            |ui, p| {
                let st = ui.global::<AppState>();
                st.set_username(p.username.clone().unwrap_or_default().into());
                let name = p
                    .username
                    .map_or_else(|| "No username yet".to_owned(), |u| format!("@{u}"));
                st.set_profile_initial(initial(name.trim_start_matches('@')).into());
                st.set_profile_name(name.into());
                st.set_account_id(p.account.0.into());
                st.set_safety_number(p.safety_number.into());
            },
            |st, g| st.set_profile_gap(g),
        );
    }

    fn open_home(&self) {
        self.state(|st| st.set_mode("home".into()));
        self.load_conversations();
        if self.state(|st| st.get_home_tab() == "friends") {
            self.open_friends();
        } else if self.state(|st| !st.get_selected_conversation().is_empty()) {
            // The message list was showing a community channel: put the DM back, and
            // catch up on anything that arrived while away.
            self.state(|st| {
                st.set_messages(model(std::iter::empty()));
                st.set_messages_gap(Gap::default());
                st.set_channel_readonly(false);
                st.set_channel_locked(false);
            });
            self.load_dm_messages();
        }
        self.switch_draft();
    }

    /// Keeps the composer's text with the conversation or channel it was typed in.
    /// Call after anything that changes where the composer points.
    fn switch_draft(&self) {
        let drafts = self.drafts.clone();
        self.state(move |st| {
            let next = draft_target(st);
            let text = st.get_composer_text().to_string();
            if let Some(restored) = drafts.lock().expect("lock").switch(next, text) {
                st.set_composer_text(restored.into());
            }
        });
    }

    fn load_conversations(&self) {
        let b = self.clone();
        self.load(
            |c| async move { c.conversations().await },
            move |ui, list| {
                for conv in &list {
                    b.remember(conv);
                }
                let st = ui.global::<AppState>();
                // A group renamed by someone else keeps its open header current.
                if let Some(open) = list
                    .iter()
                    .find(|c| c.id.as_str() == st.get_selected_conversation().as_str())
                {
                    st.set_selected_conversation_title(open.title.clone().into());
                }
                // Someone else may have joined or left while the group card is open.
                if st.get_overlay() == "group" {
                    b.load_group_members();
                }
                st.set_conversations(model(list.iter().map(conversation_item)))
            },
            |st, g| st.set_conversations_gap(g),
        );
    }

    fn load_conversations_if_home(&self) {
        if self.state(|st| st.get_view() == "app" && st.get_mode() == "home") {
            self.load_conversations();
        }
    }

    /// Reloads the open DM's messages (which also marks it read).
    fn load_dm_messages(&self) {
        let (id, me) = self.state(|st| {
            (
                st.get_selected_conversation().to_string(),
                st.get_account_id().to_string(),
            )
        });
        if id.is_empty() {
            return;
        }
        // A load can finish after the user has moved to another DM or locked the app:
        // only apply it if this DM is still the one on screen.
        let still_open = {
            let id = id.clone();
            move |st: &AppState| {
                st.get_view() == "app"
                    && st.get_mode() == "home"
                    && st.get_home_tab() == "dm"
                    && st.get_selected_conversation() == id.as_str()
            }
        };
        let still_open_gap = still_open.clone();
        self.load(
            move |c| async move {
                let list = c.messages(ConversationId::new(id), None, 200).await?;
                Ok((list, c.contacts().await.unwrap_or_default()))
            },
            move |ui, (list, contacts)| {
                let st = ui.global::<AppState>();
                if still_open(&st) {
                    st.set_messages(model(list.iter().map(|m| chat_message(m, &me, &contacts))))
                }
            },
            move |st, g| {
                if still_open_gap(st) {
                    st.set_messages_gap(g)
                }
            },
        );
    }

    /// Something changed in messaging: refresh the DM list, and the open DM if it's
    /// the one that changed.
    fn on_messaging_event(&self, conversation: Option<&ConversationId>) {
        let (home, open) = self.state(|st| {
            (
                st.get_view() == "app" && st.get_mode() == "home",
                (st.get_home_tab() == "dm").then(|| st.get_selected_conversation().to_string()),
            )
        });
        if !home {
            return;
        }
        if let Some(open) = open {
            if conversation.is_none_or(|c| c.as_str() == open) {
                self.load_dm_messages();
            }
        }
        self.load_conversations();
    }

    fn open_friends(&self) {
        self.state(|st| st.set_home_tab("friends".into()));
        self.switch_draft();
        self.load(
            |c| async move { c.contacts().await },
            |ui, list| {
                let st = ui.global::<AppState>();
                let with = |f: FriendState| {
                    model(list.iter().filter(move |c| c.friend == f).map(contact_item))
                };
                st.set_contacts(with(FriendState::Friends));
                st.set_friend_requests(with(FriendState::RequestReceived));
                st.set_sent_requests(with(FriendState::RequestSent));
            },
            |st, g| st.set_contacts_gap(g),
        );
    }

    /// The open group's card: who's in it.
    fn load_group_members(&self) {
        let id = self.state(|st| st.get_selected_conversation().to_string());
        let me = self.state(|st| st.get_account_id().to_string());
        let open = id.clone();
        self.act(
            move |c| async move { c.group_members(ConversationId::new(id)).await },
            move |ui, members| {
                let st = ui.global::<AppState>();
                if st.get_selected_conversation() != open.as_str() {
                    return;
                }
                st.set_group_size(i32::try_from(members.len()).unwrap_or(i32::MAX));
                st.set_group_members(model(members.iter().map(|m| member_item(m, &me))));
            },
        );
    }

    /// Something about friends changed: refresh the Friends view if it's open.
    fn on_contacts_event(&self) {
        let friends = self.state(|st| {
            st.get_view() == "app" && st.get_mode() == "home" && st.get_home_tab() == "friends"
        });
        if friends {
            self.open_friends();
        }
        let card = self
            .state(|st| (st.get_overlay() == "contact").then(|| st.get_contact_id().to_string()));
        if let Some(id) = card {
            self.load(
                |c| async move { c.contacts().await },
                move |ui, list| {
                    let st = ui.global::<AppState>();
                    if st.get_overlay() != "contact" || st.get_contact_id() != id.as_str() {
                        return;
                    }
                    let friend = list
                        .iter()
                        .find(|c| c.account.as_str() == id)
                        .map_or(FriendState::None, |c| c.friend);
                    st.set_contact_friend(friend_text(friend).into());
                },
                |_, _| {},
            );
        }
        self.load_conversations_if_home();
    }

    /// A conversation went away (left, or a request declined): close it if it's open.
    fn on_conversation_removed(&self, id: &ConversationId) {
        let open = self.state(|st| st.get_selected_conversation() == id.as_str());
        if open {
            self.state(|st| {
                st.set_selected_conversation(SharedString::new());
                st.set_selected_conversation_title(SharedString::new());
                st.set_messages(model(std::iter::empty()));
                if st.get_overlay() == "group" {
                    st.set_overlay(SharedString::new());
                }
            });
            if self.state(|st| st.get_mode() == "home") {
                self.open_friends();
            }
        }
        self.load_conversations_if_home();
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
        self.switch_draft();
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
        self.switch_draft();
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
            let me = self.state(|st| st.get_account_id().to_string());
            self.load(
                move |c| async move {
                    let list = c.channel_messages(ChannelId::new(id), None, 50).await?;
                    Ok((list, c.contacts().await.unwrap_or_default()))
                },
                move |ui, (list, contacts)| {
                    ui.global::<AppState>()
                        .set_messages(model(list.iter().map(|m| chat_message(m, &me, &contacts))))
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
            (
                conv.text_channel.clone(),
                conv.voice_channel.clone(),
                conv.kind == ConversationKind::Group,
            ),
        );
    }

    fn select_conversation(&self, id: String, title: String) {
        let (text, voice, group) = self
            .conversations
            .lock()
            .expect("lock")
            .get(&id)
            .cloned()
            .unwrap_or_else(|| (ChannelId::new(""), ChannelId::new(""), false));
        self.state(|st| {
            st.set_selected_conversation_kind(if group { "group" } else { "direct" }.into());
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
        self.switch_draft();
        self.load_dm_messages();
        // Opening it marks it read.
        self.load_conversations();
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
            "safety" => self.run_trust_checks(),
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

    /// Settings → Safety checks: runs them all now against the server.
    fn run_trust_checks(&self) {
        let me = self.state(|st| {
            st.set_trust_checks_running(true);
            st.get_account_id().to_string()
        });
        let core = self.core.clone();
        let ui = self.ui.clone();
        self.rt.spawn(async move {
            let res = core.trust_checks().await;
            let _ = ui.upgrade_in_event_loop(move |ui| {
                let st = ui.global::<AppState>();
                st.set_trust_checks_running(false);
                // Results from an account that has since been locked or removed.
                if st.get_account_id() != me.as_str() {
                    return;
                }
                match res {
                    Ok(list) => st.set_trust_checks(model(list.iter().map(trust_check_item))),
                    // Looking around without an account: nothing to check.
                    Err(CoreError::InvalidState { .. }) => {}
                    Err(e) => show_alert(&ui, &e),
                }
            });
        });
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

    /// After unlocking, restoring or creating an account: usernames are required, so
    /// ask for one first if the account has none yet.
    fn after_unlock(&self) {
        let b = self.clone();
        self.load(
            |c| async move { c.profile().await },
            move |ui, p| {
                if p.username.is_some() {
                    b.enter_app();
                } else {
                    let st = ui.global::<AppState>();
                    st.set_onboarding_step("username".into());
                    st.set_view("onboarding".into());
                }
            },
            |_, _| {},
        );
    }

    /// Opens a contact's card: their name, safety number and verification.
    fn open_contact(&self, id: String) {
        let account = AccountId::new(id.clone());
        let me = self.state(|st| {
            // Start blank, so nothing from a card opened before shows (or gets
            // verified) while this one loads.
            st.set_contact_id(id.clone().into());
            st.set_contact_name("…".into());
            st.set_contact_safety("…".into());
            st.set_contact_verified(false);
            st.set_contact_kt_ok(true);
            st.set_contact_friend("".into());
            st.set_contact_loaded(false);
            st.set_overlay("contact".into());
            st.get_account_id().to_string()
        });
        let a = account.clone();
        self.act(
            move |c| async move {
                let contact = c.contacts().await?.into_iter().find(|x| x.account == a);
                Ok((contact, c.safety_number(a).await?))
            },
            move |ui, (contact, number): (Option<Contact>, String)| {
                let st = ui.global::<AppState>();
                // Only if the card is still this contact's, in the same account.
                if st.get_overlay() != "contact"
                    || st.get_contact_id() != id.as_str()
                    || st.get_account_id() != me.as_str()
                {
                    return;
                }
                let name = contact
                    .as_ref()
                    .and_then(|c| c.username.clone())
                    .map_or_else(|| account.0.clone(), |u| format!("@{u}"));
                st.set_contact_name(name.into());
                st.set_contact_verified(contact.as_ref().is_some_and(|c| c.verified));
                st.set_contact_kt_ok(contact.as_ref().is_none_or(|c| c.kt_ok));
                st.set_contact_friend(
                    friend_text(contact.as_ref().map_or(FriendState::None, |c| c.friend)).into(),
                );
                st.set_contact_safety(number.into());
                st.set_contact_loaded(true);
            },
        );
    }

    /// Opens (or starts) the DM with an account and shows it.
    fn message(&self, account: AccountId) {
        let b = self.clone();
        self.act(
            move |c| async move { c.start_dm(account).await },
            move |ui, conv| {
                let state = ui.global::<AppState>();
                if matches!(state.get_overlay().as_str(), "new-dm" | "contact") {
                    close_overlay(ui);
                }
                b.remember(&conv);
                b.select_conversation(conv.id.0, conv.title);
            },
        );
    }

    /// Opens the app shell on the Sotto community's #welcome.
    fn enter_app(&self) {
        self.state(|st| {
            st.set_view("app".into());
            // The core may already have reported the connection while unlocking; only
            // fill in the placeholder if it hasn't.
            if st.get_has_identity() && st.get_connection_status() == "Offline preview" {
                st.set_connection_status("Connecting…".into());
            }
        });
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
        CoreError::WrongPassphrase => {
            alert.set_not_implemented(false);
            alert.set_eyebrow("LOCKED".into());
            alert.set_title("Wrong passphrase".into());
            alert.set_body("Try again. If you've forgotten it, choose \"Forgot your passphrase?\" and restore your account with your recovery phrase.".into());
            alert.set_operation(SharedString::new());
        }
        CoreError::InvalidState { message } => {
            alert.set_not_implemented(false);
            alert.set_eyebrow("CAN'T DO THAT".into());
            alert.set_title("That didn't go through".into());
            alert.set_body(sentence(message).into());
            alert.set_operation(SharedString::new());
        }
        CoreError::Network { message } if is_trust_problem(message) => {
            alert.set_not_implemented(false);
            alert.set_eyebrow("SERVER NOT TRUSTED".into());
            alert.set_title("This might not be your server".into());
            alert.set_body(
                format!(
                    "{} Until then Sotto won't send anything to it.",
                    sentence(message)
                )
                .into(),
            );
            alert.set_operation(SharedString::new());
        }
        CoreError::Network { message } => {
            alert.set_not_implemented(false);
            alert.set_eyebrow("CAN'T REACH THE SERVER".into());
            alert.set_title("Sotto is offline".into());
            alert.set_body(format!("{} Check the server address in Settings → Server, and that the server is running.", sentence(message)).into());
            alert.set_operation(SharedString::new());
        }
        CoreError::Trust { message } => {
            alert.set_not_implemented(false);
            alert.set_eyebrow("SAFETY WARNING".into());
            alert.set_title("Sotto caught something".into());
            alert.set_body(sentence(message).into());
            alert.set_operation(SharedString::new());
        }
        CoreError::Storage { message } => {
            alert.set_not_implemented(false);
            alert.set_eyebrow("STORAGE PROBLEM".into());
            alert.set_title("Sotto couldn't read or save your data".into());
            alert.set_body(sentence(message).into());
            alert.set_operation(SharedString::new());
        }
    }
    alert.set_open(true);
}

/// The account someone typed: a pasted account ID, or a username checked against the
/// key log.
async fn resolve(c: &Core, who: String) -> Result<AccountId, CoreError> {
    if looks_like_account_id(&who) {
        Ok(AccountId::new(who.trim().to_ascii_lowercase()))
    } else {
        Ok(c.lookup_username(who).await?.account)
    }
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
    on!(on_create_identity, |b, pass, again| {
        if pass != again {
            return b.alert(CoreError::invalid_input("the two passphrases don't match"));
        }
        let pending = b.pending.clone();
        b.onboard(
            move |c| async move {
                c.create_identity(DeviceProtection::Passphrase(pass.into()))
                    .await
            },
            move |ui, id| {
                let st = ui.global::<AppState>();
                st.set_recovery_phrase(display_phrase(&id.recovery_phrase).into());
                st.set_phrase_copied(false);
                st.set_onboarding_step("phrase".into());
                *pending.lock().expect("pending lock") = Some(id);
            },
        );
    });
    on!(on_copy_phrase, |b| {
        let text = b
            .pending
            .lock()
            .expect("pending lock")
            .as_ref()
            .map(|id| display_phrase(&id.recovery_phrase));
        let Some(text) = text else { return };
        match clipboard::copy_then_clear(text, clipboard::CLEAR_AFTER) {
            Ok(()) => b.state(|st| st.set_phrase_copied(true)),
            Err(e) => b.alert(CoreError::invalid_input(format!(
                "couldn't copy to the clipboard ({e}); write the words down instead"
            ))),
        }
    });
    on!(on_confirm_phrase, |b, typed| {
        // Check the whole phrase here, then hand the core the words it asked to confirm.
        let answers = {
            let pending = b.pending.lock().expect("pending lock");
            let Some(id) = pending.as_ref() else {
                return b.alert(CoreError::invalid_state(
                    "there is no new account waiting to be confirmed",
                ));
            };
            if let Err(msg) = check_phrase(&typed, &id.recovery_phrase) {
                return b.alert(CoreError::invalid_input(msg));
            }
            id.confirm_positions
                .iter()
                .map(|p| id.recovery_phrase[usize::from(*p) - 1].clone())
                .collect::<Vec<_>>()
        };
        let b2 = b.clone();
        b.onboard(
            move |c| async move { c.confirm_recovery_phrase(answers).await },
            move |ui, ()| {
                *b2.pending.lock().expect("pending lock") = None;
                let st = ui.global::<AppState>();
                st.set_recovery_phrase(SharedString::new());
                st.set_phrase_copied(false);
                st.set_has_identity(true);
                b2.after_unlock();
            },
        );
    });
    on!(on_restore_identity, |b, phrase, pass, again| {
        if pass != again {
            return b.alert(CoreError::invalid_input("the two passphrases don't match"));
        }
        let b2 = b.clone();
        b.onboard(
            move |c| async move {
                c.restore_identity(words(&phrase), DeviceProtection::Passphrase(pass.into()))
                    .await
            },
            move |ui, _| {
                ui.global::<AppState>().set_has_identity(true);
                b2.after_unlock();
            },
        );
    });
    on!(on_unlock, |b, pass| {
        let b2 = b.clone();
        b.onboard(
            move |c| async move { c.unlock(pass.into()).await },
            move |_, _| b2.after_unlock(),
        );
    });
    on!(on_remove_identity, |b| {
        // Never race an unlock or restore that's still running.
        if b.state(|st| st.get_onboarding_busy()) {
            return;
        }
        // From the unlock screen this is "forgot passphrase": go straight to restore.
        // Decided now, when the user asked, not when removal finishes.
        let next = if b.state(|st| st.get_view() == "onboarding") {
            "restore"
        } else {
            "welcome"
        };
        let drafts = b.drafts.clone();
        b.onboard(
            |c| async move { c.remove_identity().await },
            move |ui, ()| {
                let st = ui.global::<AppState>();
                clear_account(&st);
                *drafts.lock().expect("lock") = Drafts::default();
                st.set_has_identity(false);
                st.set_overlay(SharedString::new());
                st.set_onboarding_step(next.into());
                st.set_view("onboarding".into());
            },
        );
    });
    on!(on_skip_onboarding, |b| b.enter_app());
    on!(on_skip_username, |b| b.enter_app());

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
        let (dm, conv, target) = b.state(|st| {
            (
                st.get_mode() == "home",
                st.get_selected_conversation().to_string(),
                draft_target(st),
            )
        });
        // The draft stays until the send is accepted, so a refused send (too long,
        // locked) doesn't lose it. Then it's cleared where it was typed, even if the
        // user has moved on to another conversation meanwhile.
        let sent = text.clone();
        let drafts = b.drafts.clone();
        let clear_draft = move |ui: &AppWindow| {
            let st = ui.global::<AppState>();
            let mut d = drafts.lock().expect("lock");
            if d.current == target {
                if st.get_composer_text() == sent.as_str() {
                    st.set_composer_text("".into());
                }
            } else if d.saved.get(&target) == Some(&sent) {
                d.saved.remove(&target);
            }
        };
        if dm {
            let b2 = b.clone();
            b.act(
                move |c| async move { c.send_text(ConversationId::new(conv), text).await },
                move |ui, _| {
                    clear_draft(ui);
                    b2.load_dm_messages()
                },
            );
        } else {
            let ch = b.text_channel();
            b.act(
                move |c| async move { c.send_channel_text(ch, text).await },
                move |ui, _| clear_draft(ui),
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
    on!(on_retry_message, |b, id| {
        let b2 = b.clone();
        b.act(
            move |c| async move { c.retry_message(MessageId::new(id)).await },
            move |_, _| b2.load_dm_messages(),
        );
    });
    be.on_count_people(|s| i32::try_from(people(&s).len()).unwrap_or(i32::MAX));
    on!(on_start_dm, |b, who| {
        let mut named = people(&who);
        if named.len() != 1 {
            return b.alert(CoreError::invalid_input(
                "to message more than one friend, give the group a name and create it",
            ));
        }
        let who = named.remove(0);
        let b2 = b.clone();
        b.act(
            move |c| async move {
                let account = resolve(&c, who).await?;
                c.start_dm(account).await
            },
            move |ui, conv| {
                // Only the dialog this came from: the user may have opened another since.
                let state = ui.global::<AppState>();
                if state.get_overlay() == "new-dm" {
                    close_overlay(ui);
                }
                b2.remember(&conv);
                b2.select_conversation(conv.id.0, conv.title);
            },
        );
    });
    on!(on_create_group, |b, name, members| {
        let b2 = b.clone();
        b.act(
            move |c| async move {
                let mut accounts = Vec::new();
                for who in people(&members) {
                    accounts.push(resolve(&c, who).await?);
                }
                c.create_group(name, accounts).await
            },
            move |ui, conv| {
                if ui.global::<AppState>().get_overlay() == "new-dm" {
                    close_overlay(ui);
                }
                b2.remember(&conv);
                b2.select_conversation(conv.id.0, conv.title);
            },
        );
    });
    on!(on_open_group_info, |b| {
        b.state(|st| {
            st.set_group_members(model(std::iter::empty()));
            st.set_overlay("group".into());
        });
        b.load_group_members();
    });
    on!(on_rename_group, |b, name| {
        let id = b.state(|st| ConversationId::new(st.get_selected_conversation()));
        let b2 = b.clone();
        b.act(
            move |c| async move { c.rename_group(id, name).await },
            move |ui, conv| {
                let st = ui.global::<AppState>();
                if st.get_selected_conversation() == conv.id.as_str() {
                    st.set_selected_conversation_title(conv.title.into());
                }
                b2.load_conversations();
                b2.load_dm_messages();
            },
        );
    });
    on!(on_add_to_group, |b, who| {
        let id = b.state(|st| ConversationId::new(st.get_selected_conversation()));
        let b2 = b.clone();
        b.act(
            move |c| async move {
                let account = resolve(&c, who.trim().to_owned()).await?;
                c.add_member(id, account).await
            },
            move |ui, ()| {
                let st = ui.global::<AppState>();
                st.set_group_added(st.get_group_added() + 1);
                b2.load_group_members();
                b2.load_conversations();
                b2.load_dm_messages();
            },
        );
    });
    on!(on_leave_group, |b| {
        let id = b.state(|st| ConversationId::new(st.get_selected_conversation()));
        let b2 = b.clone();
        let gone = id.clone();
        b.act(
            move |c| async move { c.leave_group(id).await },
            move |ui, ()| {
                close_overlay(ui);
                b2.on_conversation_removed(&gone);
            },
        );
    });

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
    on!(on_send_friend_request, |b, who| {
        let b2 = b.clone();
        b.act(
            move |c| async move {
                let account = resolve(&c, who.trim().to_owned()).await?;
                c.send_friend_request(account).await
            },
            move |_, _| b2.open_friends(),
        );
    });
    on!(on_accept_friend, |b, id| {
        let b2 = b.clone();
        b.act(
            move |c| async move { c.accept_friend_request(AccountId::new(id)).await },
            move |_, conv| {
                b2.remember(&conv);
                b2.open_friends();
                b2.load_conversations();
            },
        );
    });
    on!(on_decline_friend, |b, id| {
        let b2 = b.clone();
        b.act(
            move |c| async move { c.decline_friend_request(AccountId::new(id)).await },
            move |_, ()| b2.open_friends(),
        );
    });
    on!(on_mark_verified, |b, id| {
        let b2 = b.clone();
        let account = AccountId::new(id.clone());
        b.act(
            move |c| async move { c.mark_verified(account).await },
            move |ui, ()| {
                let st = ui.global::<AppState>();
                if st.get_contact_id() == id.as_str() {
                    st.set_contact_verified(true);
                }
                if b2.state(|st| st.get_home_tab() == "friends") {
                    b2.open_friends();
                }
            },
        );
    });
    on!(on_open_contact, |b, id| b.open_contact(id));
    on!(on_message_contact, |b, id| {
        let friends = b.state(|st| st.get_contact_friend() == "friends");
        if friends {
            b.message(AccountId::new(id));
        } else {
            let b2 = b.clone();
            b.act(
                move |c| async move { c.send_friend_request(AccountId::new(id)).await },
                move |ui, contact| {
                    let st = ui.global::<AppState>();
                    if st.get_contact_id() == contact.account.as_str() {
                        st.set_contact_friend(friend_text(contact.friend).into());
                    }
                    if b2.state(|st| st.get_home_tab() == "friends") {
                        b2.open_friends();
                    }
                },
            );
        }
    });
    on!(on_run_trust_checks, |b| b.run_trust_checks());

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
    on!(on_copy_account_id, |b| {
        let id = b.state(|st| st.get_account_id().to_string());
        if id.is_empty() {
            return;
        }
        match clipboard::copy_plain(id) {
            Ok(()) => b.state(|st| st.set_account_id_copied(true)),
            Err(e) => b.alert(CoreError::invalid_input(format!(
                "couldn't copy to the clipboard ({e})"
            ))),
        }
    });
    on!(on_set_username, |b, username| {
        let b2 = b.clone();
        let call = move |c: Arc<Core>| async move {
            let username = (!username.trim().is_empty()).then(|| username.trim().to_owned());
            c.set_username(username).await
        };
        if b.state(|st| st.get_view() == "onboarding") {
            // The username step: shows progress, then goes in.
            b.onboard(call, move |_, _| b2.enter_app());
        } else {
            b.act(call, move |_, _| {
                b2.load_profile();
                b2.load_conversations_if_home();
            });
        }
    });
    on!(on_export_backup, |b, path| b.fire(move |c| async move {
        c.export_history_backup(PathBuf::from(path)).await
    }));
    on!(on_import_backup, |b, path| b.fire(move |c| async move {
        c.import_history_backup(PathBuf::from(path)).await
    }));
    on!(on_lock, |b| {
        let drafts = b.drafts.clone();
        b.act(
            |c| async move { c.lock().await },
            move |ui, ()| {
                let st = ui.global::<AppState>();
                clear_account(&st);
                *drafts.lock().expect("lock") = Drafts::default();
                st.set_overlay(SharedString::new());
                st.set_onboarding_step(
                    if st.get_has_identity() {
                        "unlock"
                    } else {
                        "welcome"
                    }
                    .into(),
                );
                st.set_view("onboarding".into());
            },
        );
    });
}

/// Forwards core events (new messages, receipts, connection changes) to the UI.
fn pump_events(b: &Bridge) {
    let mut rx = b.core.subscribe();
    let b = b.clone();
    b.rt.clone().spawn(async move {
        loop {
            let event = match rx.recv().await {
                Ok(e) => e,
                // Missed some: a full refresh catches up.
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    CoreEvent::ConversationChanged {
                        id: ConversationId::new(""),
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            };
            let b2 = b.clone();
            let _ = b.ui.upgrade_in_event_loop(move |ui| match event {
                CoreEvent::MessageReceived { message } | CoreEvent::MessageUpdated { message } => {
                    b2.on_messaging_event(Some(&message.conversation))
                }
                CoreEvent::ConversationChanged { id } if id.as_str().is_empty() => {
                    b2.on_messaging_event(None)
                }
                CoreEvent::ConversationChanged { .. } => b2.load_conversations_if_home(),
                CoreEvent::ConversationRemoved { id } => b2.on_conversation_removed(&id),
                CoreEvent::ContactsChanged => b2.on_contacts_event(),
                CoreEvent::ConnectionChanged { connected, detail } => {
                    let st = ui.global::<AppState>();
                    st.set_connection_status(connection_text(connected, detail.as_deref()).into());
                    // A server that isn't the trusted one gets an alert, once per problem.
                    match detail {
                        Some(d) if !connected && is_trust_problem(&d) => {
                            if st.get_trust_alert_shown() != d.as_str() {
                                st.set_trust_alert_shown(d.as_str().into());
                                show_alert(&ui, &CoreError::network(d));
                            }
                        }
                        _ if connected => st.set_trust_alert_shown(SharedString::new()),
                        _ => {}
                    }
                }
                // Key log problems: always shown. The core shows each one once.
                CoreEvent::TrustWarning { text } => {
                    show_alert(&ui, &CoreError::trust(text));
                    b2.load_conversations_if_home();
                }
                CoreEvent::TransferProgress { .. } => {}
            });
        }
    });
}

/// Forgets what the shell showed about the account (on lock or removal).
fn clear_account(st: &AppState) {
    st.set_conversations(model(std::iter::empty()));
    st.set_messages(model(std::iter::empty()));
    st.set_composer_text(SharedString::new());
    st.set_selected_conversation(SharedString::new());
    st.set_selected_conversation_title(SharedString::new());
    st.set_account_id_copied(false);
    st.set_connection_status("Offline preview".into());
    st.set_profile_name("Guest".into());
    st.set_profile_initial("?".into());
    st.set_account_id(SharedString::new());
    st.set_safety_number(SharedString::new());
    st.set_devices(model(std::iter::empty()));
    st.set_username(SharedString::new());
    st.set_contacts(model(std::iter::empty()));
    st.set_contact_id(SharedString::new());
    st.set_contact_name(SharedString::new());
    st.set_contact_safety(SharedString::new());
    st.set_contact_verified(false);
    st.set_contact_kt_ok(true);
    st.set_contact_loaded(false);
    st.set_trust_checks(model(std::iter::empty()));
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

/// Where the identity vault and (later) the encrypted database live. `SOTTO_DATA_DIR`
/// overrides it, e.g. to run two instances side by side.
fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("SOTTO_DATA_DIR") {
        return PathBuf::from(dir);
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home().map(|h| h.join(".local/share")))
    };
    let name = if cfg!(any(target_os = "windows", target_os = "macos")) {
        "Sotto"
    } else {
        "sotto"
    };
    base.unwrap_or_else(std::env::temp_dir).join(name)
}

/// The name this device shows in the device list: the computer's name if we can read it.
fn device_name() -> String {
    let from_env = |k| std::env::var(k).ok();
    let name = if cfg!(target_os = "windows") {
        from_env("COMPUTERNAME")
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("scutil")
            .args(["--get", "ComputerName"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
    } else {
        std::fs::read_to_string("/etc/hostname")
            .ok()
            .or_else(|| from_env("HOSTNAME"))
    };
    name.map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "This computer".to_owned())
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
        core: Arc::new(Core::new(CoreConfig::new(data_dir(), device_name()))),
        rt: runtime.handle().clone(),
        ui: ui.as_weak(),
        conversations: Arc::default(),
        pending: Arc::default(),
        drafts: Arc::default(),
    };

    let st = ui.global::<AppState>();
    st.set_app_version(APP_VERSION.into());
    st.set_core_version(bridge.core.version().into());
    wire(&ui, &bridge);
    pump_events(&bridge);

    // A device with a saved identity starts at Unlock; otherwise at Welcome.
    match runtime.block_on(bridge.core.identity_state()) {
        Ok(IdentityState::None) => {}
        Ok(IdentityState::Locked) => {
            st.set_has_identity(true);
            st.set_onboarding_step("unlock".into());
        }
        Ok(IdentityState::Unlocked) => bridge.enter_app(),
        Err(e) => match gap_for(&e) {
            Some(gap) => st.set_identity_gap(gap),
            None => show_alert(&ui, &e),
        },
    }

    let result = ui.run();
    clipboard::clear_now();
    result
}

#[cfg(test)]
mod draft_tests {
    use super::Drafts;

    #[test]
    fn drafts_stay_where_they_were_typed() {
        let mut d = Drafts::default();
        assert_eq!(
            d.switch("dm:alice".into(), String::new()),
            Some(String::new())
        );
        // Typed to Alice, then went to Friends and on to Bob: Bob's composer is empty.
        assert_eq!(
            d.switch(String::new(), "for alice".into()),
            Some(String::new())
        );
        assert_eq!(
            d.switch("dm:bob".into(), String::new()),
            Some(String::new())
        );
        // Back to Alice: her draft is there.
        assert_eq!(
            d.switch("dm:alice".into(), "for bob".into()),
            Some("for alice".into())
        );
        assert_eq!(
            d.switch("dm:bob".into(), "for alice".into()),
            Some("for bob".into())
        );
        assert_eq!(d.switch("dm:bob".into(), "x".into()), None);
    }
}
