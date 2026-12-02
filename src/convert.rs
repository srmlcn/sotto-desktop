//! Pure conversions from sotto-core types to the plain structs the Slint UI shows.
//! Kept free of UI handles so they can be unit-tested.

use slint::SharedString;
use sotto_core::types::*;
use sotto_core::{short_account, CoreError};

use crate::{ChatMessage, Gap, ListItem};

/// Roadmap milestone names, 1-based by position.
pub const MILESTONES: [&str; 10] = [
    "Desktop shell + stubbed core",
    "Identity",
    "Local DMs",
    "Key transparency + trust checks",
    "Groups, sealed sender, offline queue",
    "Files",
    "Calls + SFU",
    "Communities",
    "Streaming",
    "Reproducible builds, mobile, audit",
];

pub fn milestone_text(m: Option<u8>) -> String {
    m.map_or_else(
        || "not yet scheduled".to_owned(),
        |m| format!("milestone {m}"),
    )
}

/// The inline notice for a load that hit an unbuilt feature; `None` for other errors.
pub fn gap_for(err: &CoreError) -> Option<Gap> {
    match err {
        CoreError::NotImplemented {
            feature_name,
            operation,
            milestone,
            ..
        } => Some(Gap {
            shown: true,
            feature: (*feature_name).into(),
            operation: (*operation).into(),
            milestone: milestone_text(*milestone).into(),
        }),
        _ => None,
    }
}

/// Capitalizes the first letter and ends with a period.
pub fn sentence(s: &str) -> String {
    let mut c = s.chars();
    let mut out: String = c
        .next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default();
    if !out.ends_with('.') {
        out.push('.');
    }
    out
}

/// The people named in a "New message" entry: account IDs or usernames, split on
/// spaces or commas.
pub fn people(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_owned).collect()
}

/// The recovery phrase as shown and copied: uppercase words separated by single spaces.
pub fn display_phrase(words: &[String]) -> String {
    words
        .iter()
        .map(|w| w.to_uppercase())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Checks a typed or pasted phrase against the real one, ignoring case and any spacing
/// (spaces, tabs, line breaks). The error says where it first differs, so the user can
/// find a typo, and never repeats a word.
pub fn check_phrase(typed: &str, expected: &[String]) -> Result<(), String> {
    let typed: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
    if typed.is_empty() {
        return Err("type or paste your recovery phrase".to_owned());
    }
    if let Some(i) = typed
        .iter()
        .zip(expected)
        .position(|(t, e)| !t.eq_ignore_ascii_case(e))
    {
        return Err(format!("word {} doesn't match your recovery phrase", i + 1));
    }
    if typed.len() != expected.len() {
        return Err(format!(
            "your recovery phrase has {} words; this has {}",
            expected.len(),
            typed.len()
        ));
    }
    Ok(())
}

/// First letter or digit of a name, uppercased, for avatars.
pub fn initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

fn item(
    id: &str,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    badge: &str,
) -> ListItem {
    let title = title.into();
    ListItem {
        id: id.into(),
        initial: initial(&title).into(),
        title,
        detail: detail.into(),
        badge: badge.into(),
    }
}

pub fn conversation_item(c: &ConversationSummary) -> ListItem {
    let unread = if c.unread > 0 {
        c.unread.to_string()
    } else {
        String::new()
    };
    let detail = match c.kind {
        ConversationKind::Group => format!("{} people", c.member_count),
        ConversationKind::Direct => String::new(),
    };
    item(c.id.as_str(), c.title.as_str(), detail, &unread)
}

/// A group member for the group card. `me` is this account's ID.
pub fn member_item(m: &Member, me: &str) -> ListItem {
    let you = m.account.as_str() == me;
    let title = m
        .username
        .as_ref()
        .map_or_else(|| short_account(&m.account), |u| format!("@{u}"));
    let devices = if m.devices == 1 {
        "1 device".to_owned()
    } else {
        format!("{} devices", m.devices)
    };
    item(
        m.account.as_str(),
        title,
        devices,
        if you { "You" } else { "" },
    )
}

/// How a friendship is named to the UI (the contact card's buttons follow it).
pub fn friend_text(f: FriendState) -> &'static str {
    match f {
        FriendState::None => "none",
        FriendState::RequestSent => "sent",
        FriendState::RequestReceived => "received",
        FriendState::Friends => "friends",
    }
}

/// A message from the core as a chat row. `me` is this account's ID, so its own
/// messages say "You" and show their delivery status; other people show as their
/// username when `contacts` knows it. Times are UTC hours and minutes for now.
pub fn chat_message(m: &Message, me: &str, contacts: &[Contact]) -> ChatMessage {
    let body = match &m.body {
        MessageBody::Text { text } | MessageBody::System { text } => text.clone(),
        MessageBody::File { name, size, .. } => format!("📎 {name} ({})", human_size(*size)),
    };
    let author = match &m.sender {
        None => "Sotto".to_owned(),
        Some(a) if !me.is_empty() && a.as_str() == me => "You".to_owned(),
        Some(a) => {
            let username = contacts
                .iter()
                .find(|c| &c.account == a)
                .and_then(|c| c.username.as_deref());
            sotto_core::display_name(a, username)
        }
    };
    let (tag, tag_status) = match m.delivery {
        None => ("", ""),
        Some(DeliveryStatus::Sent) => ("Sent", ""),
        Some(DeliveryStatus::Delivered) => ("Delivered", "working"),
        Some(DeliveryStatus::Failed) => ("Not delivered", "fail"),
    };
    let mins = m.sent_at_ms / 60_000;
    ChatMessage {
        id: m.id.0.clone().into(),
        initial: initial(&author).into(),
        official: m.sender.is_none(),
        author: author.into(),
        time: format!("{:02}:{:02}", (mins / 60) % 24, mins % 60).into(),
        body: body.into(),
        tag: tag.into(),
        tag_status: tag_status.into(),
        retry: m.delivery == Some(DeliveryStatus::Failed),
    }
}

/// Whether what someone typed in "Find or start a conversation" is an account ID
/// rather than a username: 52 base32 characters.
pub fn looks_like_account_id(s: &str) -> bool {
    let s = s.trim();
    s.len() == 52
        && s.chars()
            .all(|c| c.is_ascii_alphabetic() || ('2'..='7').contains(&c))
}

/// The status line under your name.
pub fn connection_text(connected: bool, detail: Option<&str>) -> String {
    if connected {
        "Online".to_owned()
    } else {
        match detail {
            Some(d) if d.contains("key has changed") => "Offline: server key changed".to_owned(),
            Some(d) if is_trust_problem(d) => "Offline: server not trusted".to_owned(),
            Some(d) if d.contains("can't reach") => "Offline: can't reach the server".to_owned(),
            _ => "Offline".to_owned(),
        }
    }
}

/// The server answered but isn't the one this app trusts (its key changed, or it
/// can't be verified). Worth interrupting for, unlike being offline.
pub fn is_trust_problem(detail: &str) -> bool {
    detail.contains("key has changed") || detail.contains("can't verify this server")
}

pub fn community_item(c: &CommunitySummary) -> ListItem {
    item(
        c.id.as_str(),
        c.name.as_str(),
        format!("{} members", c.member_count),
        "",
    )
}

pub fn channel_item(c: &Channel) -> ListItem {
    item(
        c.id.as_str(),
        c.name.as_str(),
        "",
        if c.private { "Private" } else { "" },
    )
}

pub fn contact_item(c: &Contact) -> ListItem {
    let title = c
        .username
        .as_ref()
        .map_or_else(|| short_account(&c.account), |u| format!("@{u}"));
    let badge = if !c.kt_ok {
        "Check failed"
    } else if c.verified {
        "Verified"
    } else {
        ""
    };
    let detail = match c.friend {
        FriendState::RequestReceived => "Wants to be friends",
        FriendState::RequestSent => "Request sent",
        _ if c.kt_ok => "In the key log",
        _ => "",
    };
    item(c.account.as_str(), title, detail, badge)
}

/// One safety check for Settings → Safety checks.
pub fn trust_check_item(c: &TrustCheck) -> ListItem {
    let badge = match c.result {
        CheckResult::Pass => "pass",
        CheckResult::Fail => "fail",
        CheckResult::NotRun => "notRun",
    };
    let detail = match &c.detail {
        Some(d) => format!("{} {}", c.claim, sentence(d)),
        None => c.claim.clone(),
    };
    ListItem {
        id: c.name.clone().into(),
        title: c.name.clone().into(),
        detail: detail.into(),
        badge: badge.into(),
        initial: SharedString::new(),
    }
}

pub fn device_item(d: &Device) -> ListItem {
    let keystore = match d.keystore {
        KeystoreKind::SecureEnclave => "Secure Enclave",
        KeystoreKind::Tpm => "TPM 2.0",
        KeystoreKind::StrongBox => "StrongBox",
        KeystoreKind::Passphrase => "Passphrase only (weakest)",
    };
    let title = if d.this_device {
        format!("{} (this device)", d.name)
    } else {
        d.name.clone()
    };
    item(
        d.id.as_str(),
        title,
        keystore,
        if d.this_device { "" } else { "Revoke" },
    )
}

pub fn stream_item(s: &StreamInfo) -> ListItem {
    item(
        s.id.as_str(),
        format!("{} in {}", s.streamer, s.channel),
        format!("{} layers", s.layers.len()),
        "",
    )
}

/// A key-transparency or build check, posted in the Sotto community's #verify-us.
pub fn trust_message(t: &TrustCheck) -> ChatMessage {
    let (tag, status) = match t.result {
        CheckResult::Pass => ("Pass", "verified"),
        CheckResult::Fail => ("Fail", "fail"),
        CheckResult::NotRun => ("Not run", ""),
    };
    let detail = t
        .detail
        .as_deref()
        .map_or(String::new(), |d| format!("\n{d}"));
    ChatMessage {
        author: "Sotto".into(),
        initial: "S".into(),
        time: "Now".into(),
        body: format!("{}: {}{detail}", t.name, t.claim).into(),
        tag: tag.into(),
        tag_status: status.into(),
        official: true,
        ..Default::default()
    }
}

pub fn call_status(c: &CallInfo) -> String {
    format!(
        "In a call with {} people{}.",
        c.participants.len(),
        if c.relayed { " (relayed)" } else { "" }
    )
}

pub fn stream_source(label: &str) -> StreamSource {
    match label {
        "One window" => StreamSource::Window,
        "Camera" => StreamSource::Camera,
        _ => StreamSource::Screen,
    }
}

/// Maps a quality label from the UI to the layer id the core expects.
pub fn layer_id(label: &str) -> String {
    match label {
        "720p 30 fps" => "720p30",
        "1080p 60 fps" => "1080p60",
        l if l.starts_with("Source") => "Source",
        _ => "auto",
    }
    .to_owned()
}

fn human_size(mut n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut i = 0;
    let mut frac = 0u64;
    while n >= 1024 && i < UNITS.len() - 1 {
        frac = (n % 1024) * 10 / 1024;
        n /= 1024;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{n}.{frac} {}", UNITS[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_split_on_spaces_and_commas() {
        assert_eq!(people(" abc "), vec!["abc"]);
        assert_eq!(people("a, b\tc,,"), vec!["a", "b", "c"]);
        assert!(people(" , ").is_empty());
    }

    #[test]
    fn connection_problems_read_plainly() {
        let changed = "the server's key has changed (it now shows abc). If the server was reset on purpose, add the new pin to its address: sotto://127.0.0.1:8787#abc";
        assert_eq!(
            connection_text(false, Some(changed)),
            "Offline: server key changed"
        );
        assert!(is_trust_problem(changed));
        assert!(!is_trust_problem("can't reach the server (no answer)"));
        assert_eq!(
            connection_text(false, Some("can't reach the server (no answer)")),
            "Offline: can't reach the server"
        );
        assert_eq!(connection_text(true, None), "Online");
    }
    use sotto_core::Feature;

    fn phrase() -> Vec<String> {
        (1..=24).map(|i| format!("word{i}")).collect()
    }

    #[test]
    fn phrase_is_shown_uppercase_without_numbers() {
        let shown = display_phrase(&phrase());
        assert!(shown.starts_with("WORD1 WORD2 "));
        assert!(shown.ends_with(" WORD24"));
        assert_eq!(shown.split(' ').count(), 24);
    }

    #[test]
    fn check_accepts_the_copied_text_and_messy_typing() {
        let p = phrase();
        assert_eq!(check_phrase(&display_phrase(&p), &p), Ok(()));
        let messy = format!("  {}\n", p.join("  \t ").to_lowercase());
        assert_eq!(check_phrase(&messy, &p), Ok(()));
    }

    #[test]
    fn check_points_at_the_first_problem_without_echoing_words() {
        let p = phrase();
        let mut typed = p.clone();
        typed[6] = "nope".into();
        let err = check_phrase(&typed.join(" "), &p).unwrap_err();
        assert_eq!(err, "word 7 doesn't match your recovery phrase");
        assert!(check_phrase(&p[..23].join(" "), &p)
            .unwrap_err()
            .contains("has 24 words; this has 23"));
        assert!(check_phrase("", &p).is_err());
    }

    #[test]
    fn items_get_an_initial() {
        assert_eq!(initial("# general"), "G");
        assert_eq!(initial("élan"), "É");
        assert_eq!(initial(""), "");
        let c = channel_item(&Channel {
            id: ChannelId::new("c1"),
            community: CommunityId::new("x"),
            name: "lounge".into(),
            kind: ChannelKind::Voice,
            private: true,
        });
        assert_eq!(
            (c.title.as_str(), c.initial.as_str(), c.badge.as_str()),
            ("lounge", "L", "Private")
        );
    }

    #[test]
    fn gaps_come_only_from_not_implemented() {
        let gap = gap_for(&CoreError::not_implemented(
            Feature::DirectMessages,
            "send_text",
        ))
        .unwrap();
        assert!(gap.shown);
        assert_eq!(gap.feature, "Direct messages");
        assert_eq!(gap.milestone, "milestone 3");
        assert!(gap_for(&CoreError::invalid_input("x")).is_none());
    }

    #[test]
    fn own_messages_say_you_and_show_delivery() {
        let me = "a".repeat(52);
        let them = AccountId::new("b".repeat(52));
        let mut m = Message {
            id: MessageId::new("m1"),
            conversation: ConversationId::new("dm:x"),
            sender: Some(AccountId::new(me.clone())),
            sent_at_ms: 90 * 60_000,
            body: MessageBody::Text { text: "hi".into() },
            delivery: Some(DeliveryStatus::Delivered),
        };
        let row = chat_message(&m, &me, &[]);
        assert_eq!(
            (row.author.as_str(), row.tag.as_str(), row.retry),
            ("You", "Delivered", false)
        );
        assert_eq!(row.time, "01:30");
        m.delivery = Some(DeliveryStatus::Failed);
        assert!(chat_message(&m, &me, &[]).retry);
        m.sender = Some(them.clone());
        m.delivery = None;
        let row = chat_message(&m, &me, &[]);
        assert_eq!(row.author, "bbbbbbbbbbbb…");
        assert_eq!(row.tag, "");
        let bob = Contact {
            account: them,
            username: Some("bob".into()),
            verified: false,
            kt_ok: true,
            friend: FriendState::Friends,
        };
        assert_eq!(chat_message(&m, &me, &[bob]).author, "@bob");
    }

    #[test]
    fn account_ids_are_told_apart_from_usernames() {
        assert!(looks_like_account_id(&format!(" {} ", "ab2c".repeat(13))));
        assert!(!looks_like_account_id("spencer"));
        assert!(!looks_like_account_id(&"a1".repeat(26)));
        assert_eq!(connection_text(true, None), "Online");
        assert_eq!(
            connection_text(false, Some("network error: can't reach the server")),
            "Offline: can't reach the server"
        );
    }

    #[test]
    fn ui_labels_map_to_core_values() {
        assert_eq!(layer_id("1080p 60 fps"), "1080p60");
        assert_eq!(layer_id("Source (up to 4K 60 fps)"), "Source");
        assert_eq!(layer_id("Auto (fits your bandwidth)"), "auto");
        assert_eq!(stream_source("Camera"), StreamSource::Camera);
        assert_eq!(sentence("message is empty"), "Message is empty.");
        assert_eq!(words("  a b\tc "), vec!["a", "b", "c"]);
        assert_eq!(human_size(1536), "1.5 KB");
    }
}
