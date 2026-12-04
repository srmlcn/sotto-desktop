//! The built-in Sotto community: the project's own announcements and a preview of
//! every feature that isn't built yet. It runs locally (no server, no account) and
//! everything in it is generated from the core's feature registry, so it can't drift
//! from what the app actually does.

use sotto_core::{Feature, FeatureInfo, FeatureStatus};

use crate::convert::MILESTONES;
use crate::ChatMessage;

pub const COMMUNITY_ID: &str = "sotto";
pub const COMMUNITY_NAME: &str = "Sotto";
pub const ID_PREFIX: &str = "sotto/";

/// What "Try it anyway" calls in a locked channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Demo {
    SendText,
    CreateGroup,
    SendFile,
    JoinVoice,
    StartStream,
}

/// One channel of the built-in community.
#[derive(Debug, Clone, Copy)]
pub struct ShowChannel {
    pub slug: &'static str,
    pub voice: bool,
    pub topic: &'static str,
    /// Locked channels preview this feature until it's working.
    pub feature: Option<Feature>,
    pub pitch: &'static str,
    pub demo: Option<Demo>,
}

impl ShowChannel {
    pub fn id(&self) -> String {
        format!("{ID_PREFIX}{}", self.slug)
    }

    /// The milestone that unlocks this channel, while its feature isn't working yet.
    pub fn locked_until(&self) -> Option<String> {
        let info = self.feature?.info();
        (info.status < FeatureStatus::Working)
            .then(|| crate::convert::milestone_text(info.milestone))
    }
}

pub const CHANNELS: &[ShowChannel] = &[
    ShowChannel {
        slug: "welcome",
        voice: false,
        topic: "Start here",
        feature: None,
        pitch: "",
        demo: None,
    },
    ShowChannel {
        slug: "whats-new",
        voice: false,
        topic: "What shipped and what's next",
        feature: None,
        pitch: "",
        demo: None,
    },
    ShowChannel {
        slug: "roadmap",
        voice: false,
        topic: "Every feature, milestone by milestone",
        feature: None,
        pitch: "",
        demo: None,
    },
    ShowChannel {
        slug: "verify-us",
        voice: false,
        topic: "Don't trust us, verify us",
        feature: None,
        pitch: "",
        demo: None,
    },
    ShowChannel {
        slug: "direct-messages",
        voice: false,
        topic: "Private one-to-one chat",
        feature: Some(Feature::DirectMessages),
        pitch: "Message your friends, privately. Every DM is its own encrypted group, with no one in between, including us. Strangers can send you a friend request, never a message.",
        demo: Some(Demo::SendText),
    },
    ShowChannel {
        slug: "groups",
        voice: false,
        topic: "Group chats with up to 10 friends",
        feature: Some(Feature::Groups),
        pitch: "Group chats with up to 10 people. Anyone in a group can add a friend or rename it, nobody can remove anyone, and everyone sees who joins or leaves, so nobody can be slipped in quietly. Bigger crowds belong in a community.",
        demo: Some(Demo::CreateGroup),
    },
    ShowChannel {
        slug: "file-sharing",
        voice: false,
        topic: "Share files of any size",
        feature: Some(Feature::EncryptedFiles),
        pitch: "Share files of any size right in chat. They're encrypted before they leave your device, and they resume if your connection drops.",
        demo: Some(Demo::SendFile),
    },
    ShowChannel {
        slug: "lounge",
        voice: true,
        topic: "Encrypted voice",
        feature: Some(Feature::VoiceChannels),
        pitch: "Hop in and talk. Voice is encrypted end to end, and our servers pass along audio they can't hear.",
        demo: Some(Demo::JoinVoice),
    },
    ShowChannel {
        slug: "stage",
        voice: true,
        topic: "Go live, up to 4K60",
        feature: Some(Feature::Streaming),
        pitch: "Go live from your screen or camera, up to 4K60. Viewers pick their own quality, and you upload each layer once.",
        demo: Some(Demo::StartStream),
    },
];

pub fn channel(id: &str) -> Option<&'static ShowChannel> {
    let slug = id.strip_prefix(ID_PREFIX)?;
    CHANNELS.iter().find(|c| c.slug == slug)
}

fn post(body: impl Into<String>, tag: &str, tag_status: &str) -> ChatMessage {
    ChatMessage {
        author: COMMUNITY_NAME.into(),
        initial: "S".into(),
        time: "Today".into(),
        body: body.into().into(),
        tag: tag.into(),
        tag_status: tag_status.into(),
        official: true,
        ..Default::default()
    }
}

fn is_done(f: &FeatureInfo) -> bool {
    f.status >= FeatureStatus::Working
}

/// The newest milestone whose features all work, counting up from 1 without gaps.
pub fn shipped_milestone(features: &[FeatureInfo]) -> u8 {
    (1..=MILESTONES.len() as u8)
        .take_while(|m| {
            let mut fs = features
                .iter()
                .filter(|f| f.milestone == Some(*m))
                .peekable();
            fs.peek().is_some() && fs.all(is_done)
        })
        .last()
        .unwrap_or(0)
}

/// What each milestone brings, in the words posts use. Same order as `MILESTONES`.
const MILESTONE_PITCH: [&str; 10] = [
    "The desktop app",
    "Your account, with no phone number or email",
    "Private messages",
    "Keys anyone can check",
    "Group chats",
    "File sharing",
    "Voice and video",
    "Communities",
    "Go live",
    "Open to audit, and on your phone",
];

/// A feature's status as posts show it: plain words, not registry terms.
fn public_status(s: FeatureStatus) -> (&'static str, &'static str) {
    match s {
        FeatureStatus::NotStarted => ("Planned", "notStarted"),
        FeatureStatus::Stub => ("In progress", "stub"),
        FeatureStatus::Working => ("Live", "verified"),
        FeatureStatus::Verified => ("Verified", "verified"),
    }
}

fn milestone_name(m: u8) -> &'static str {
    MILESTONE_PITCH
        .get(usize::from(m).wrapping_sub(1))
        .copied()
        .unwrap_or("")
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

fn names(features: &[FeatureInfo], milestone: Option<u8>) -> String {
    features
        .iter()
        .filter(|f| f.milestone == milestone)
        .map(|f| f.name)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The posts in a channel of the built-in community.
pub fn messages(ch: &ShowChannel, features: &[FeatureInfo]) -> Vec<ChatMessage> {
    match ch.slug {
        "welcome" => welcome(),
        "whats-new" => whats_new(features),
        "roadmap" => roadmap(features),
        "verify-us" => verify_us(features),
        _ => preview(ch),
    }
}

fn welcome() -> Vec<ChatMessage> {
    vec![
        post("Welcome to Sotto!\nChat, voice and communities where everything is end-to-end encrypted. We run the servers, and we provably can't read anything on them.", "", ""),
        post("No phone number. No email. Your account is a key that lives on your devices, backed by a 24-word recovery phrase that only you hold.", "", ""),
        post("Don't trust us, verify us. Every key goes into a public log that your app checks for you, and #verify-us lists each promise with how to check it.", "", ""),
        post("Channels with a 🔒 are features on the way. Open one for a preview, or press \"Try it anyway\" to see exactly where it stands.", "", ""),
    ]
}

fn whats_new(features: &[FeatureInfo]) -> Vec<ChatMessage> {
    let shipped = shipped_milestone(features);
    let mut out = Vec::new();
    if shipped > 0 {
        out.push(post(
            format!(
                "Milestone {shipped} is out: {}.\nSotto's app is here with every feature already built in. Anything that isn't live yet tells you so plainly instead of failing quietly.",
                lower_first(milestone_name(shipped))
            ),
            "Shipped",
            "verified",
        ));
    }
    // Project status is this community itself, so it isn't announced separately.
    for f in features
        .iter()
        .filter(|f| is_done(f) && f.id != Feature::ProjectStatus)
    {
        let (tag, key) = public_status(f.status);
        out.push(post(
            format!("Now live: {}. {}", f.name, f.description),
            tag,
            key,
        ));
    }
    let count = |s: FeatureStatus| features.iter().filter(|f| f.status == s).count();
    out.push(post(
        format!(
            "Progress: {} of {} features live. {} more are already built into the app and waiting on the engine behind them, and {} are still being designed.",
            count(FeatureStatus::Working) + count(FeatureStatus::Verified),
            features.len(),
            count(FeatureStatus::Stub),
            count(FeatureStatus::NotStarted),
        ),
        "",
        "",
    ));
    let next = shipped + 1;
    if usize::from(next) <= MILESTONES.len() {
        out.push(post(
            format!(
                "Up next, milestone {next}: {}.\nComing with it: {}.",
                lower_first(milestone_name(next)),
                names(features, Some(next))
            ),
            "Up next",
            "working",
        ));
    }
    out
}

fn roadmap(features: &[FeatureInfo]) -> Vec<ChatMessage> {
    let shipped = shipped_milestone(features);
    let mut out: Vec<ChatMessage> = (1..=MILESTONES.len() as u8)
        .map(|m| {
            let (tag, status) = match m {
                m if m <= shipped => ("Shipped", "verified"),
                m if m == shipped + 1 => ("Up next", "working"),
                _ => ("Planned", ""),
            };
            post(
                format!(
                    "Milestone {m}: {}\n{}.",
                    milestone_name(m),
                    names(features, Some(m))
                ),
                tag,
                status,
            )
        })
        .collect();
    out.push(post(
        format!("After that: {}.", names(features, None)),
        "Later",
        "",
    ));
    out
}

fn verify_us(features: &[FeatureInfo]) -> Vec<ChatMessage> {
    let mut out = vec![post(
        "Every promise Sotto makes, and how you'll be able to check it yourself. The ones that are live, your app already checks in the background; see the results for yourself in Settings → Safety checks.",
        "",
        "",
    )];
    for id in [
        Feature::KeyTransparency,
        Feature::SealedSender,
        Feature::ReproducibleBuilds,
        Feature::TransparencyReport,
        Feature::RemoteAttestation,
    ] {
        if let Some(f) = features.iter().find(|f| f.id == id) {
            let (tag, key) = public_status(f.status);
            out.push(post(format!("{}: {}", f.name, f.description), tag, key));
        }
    }
    out
}

fn preview(ch: &ShowChannel) -> Vec<ChatMessage> {
    let Some(f) = ch.feature.map(Feature::info) else {
        return Vec::new();
    };
    let milestone = f
        .milestone
        .map(|m| format!("Milestone {m}"))
        .unwrap_or_default();
    let mut out = vec![post(ch.pitch, &milestone, "working")];
    let (tag, key) = public_status(f.status);
    let body = match f.status {
        FeatureStatus::NotStarted => "Still being designed. Press \"Try it anyway\" to see what the app does today.",
        FeatureStatus::Stub => "Not live yet, but the app is already built for it. Press \"Try it anyway\" to make the real call and see the answer.",
        _ if f.id == Feature::DirectMessages => "It's live. Go Home (top of the rail), open Friends and send a friend request by @username. Once they accept, you can message each other. Every username comes from the public key log, so nobody can slip you someone else's key.",
        _ if f.id == Feature::Groups => "It's live. Go Home, press + next to Direct messages and add two or more friends by @username. The server can't tell who sent what in a group: messages carry no sender on the outside.",
        _ => "It's live. Try it in any community.",
    };
    out.push(post(body, tag, key));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sotto_core::all_features;

    #[test]
    fn every_channel_has_posts_and_a_unique_id() {
        let features = all_features();
        let mut ids: Vec<String> = CHANNELS.iter().map(ShowChannel::id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CHANNELS.len());
        for ch in CHANNELS {
            assert!(!messages(ch, &features).is_empty(), "{} is empty", ch.slug);
            assert_eq!(channel(&ch.id()).map(|c| c.slug), Some(ch.slug));
        }
    }

    #[test]
    fn live_features_unlock_their_channels() {
        let features = all_features();
        // Milestone 2 still waits on hardware keystores, so "shipped" counts to 1.
        assert_eq!(shipped_milestone(&features), 1);
        let dm = channel("sotto/direct-messages").unwrap();
        assert!(dm.locked_until().is_none(), "DMs are live in milestone 3");
        assert!(messages(dm, &features)
            .iter()
            .any(|m| m.body.contains("@username")));
        let groups = channel("sotto/groups").unwrap();
        assert!(
            groups.locked_until().is_none(),
            "groups are live in milestone 5"
        );
        assert!(channel("sotto/file-sharing")
            .unwrap()
            .locked_until()
            .is_some());
        assert!(channel("sotto/welcome").unwrap().locked_until().is_none());
    }

    #[test]
    fn roadmap_lists_every_feature_once() {
        let features = all_features();
        // Feature lists follow the heading line, or "After that: " for unscheduled ones.
        let mut listed: Vec<String> = roadmap(&features)
            .iter()
            .map(|m| m.body.to_string())
            .map(|b| match b.split_once('\n') {
                Some((_, list)) => list.to_owned(),
                None => b.trim_start_matches("After that: ").to_owned(),
            })
            .flat_map(|l| {
                l.trim_end_matches('.')
                    .split(" · ")
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .collect();
        listed.sort();
        let mut expected: Vec<String> = features.iter().map(|f| f.name.to_owned()).collect();
        expected.sort();
        assert_eq!(listed, expected);
        let counts = whats_new(&features)
            .iter()
            .map(|m| m.body.to_string())
            .find(|b| b.starts_with("Progress:"))
            .unwrap();
        assert!(counts.contains(&format!("of {} features", features.len())));
    }
}
