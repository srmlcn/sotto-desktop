//! Pure conversions from sotto-core types to the plain structs the Slint UI shows.
//! Kept free of UI handles so they can be unit-tested.

use slint::SharedString;
use sotto_core::types::*;
use sotto_core::{CoreError, FeatureInfo, FeatureStatus, Phase};

use crate::{FeatureRow, Gap, ListItem, StatusCount, TrustCheckRow};

const MILESTONES: [&str; 10] = [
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

/// Display order for status counts, most finished first.
const STATUS_ORDER: [FeatureStatus; 4] = [
    FeatureStatus::Verified,
    FeatureStatus::Working,
    FeatureStatus::Stub,
    FeatureStatus::NotStarted,
];

pub fn status_key(s: FeatureStatus) -> &'static str {
    match s {
        FeatureStatus::NotStarted => "notStarted",
        FeatureStatus::Stub => "stub",
        FeatureStatus::Working => "working",
        FeatureStatus::Verified => "verified",
    }
}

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

pub fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_owned).collect()
}

/// Rows for the Project status table, with a heading row before each milestone.
pub fn feature_rows(features: &[FeatureInfo]) -> Vec<FeatureRow> {
    let mut sorted: Vec<&FeatureInfo> = features.iter().collect();
    // Stable sort keeps registry order within a milestone; unscheduled goes last.
    sorted.sort_by_key(|f| f.milestone.unwrap_or(u8::MAX));
    let mut rows = Vec::new();
    let mut last: Option<Option<u8>> = None;
    for f in sorted {
        if last != Some(f.milestone) {
            let header = match f.milestone {
                Some(m) => format!(
                    "MILESTONE {m}: {}",
                    MILESTONES
                        .get(usize::from(m).wrapping_sub(1))
                        .copied()
                        .unwrap_or("")
                        .to_uppercase()
                ),
                None => "NOT YET ON THE ROADMAP".to_owned(),
            };
            rows.push(FeatureRow {
                header: header.into(),
                ..Default::default()
            });
            last = Some(f.milestone);
        }
        rows.push(FeatureRow {
            header: SharedString::new(),
            name: f.name.into(),
            id: f.id.id().into(),
            description: f.description.into(),
            phase: match f.phase {
                Phase::Mvp => "MVP",
                Phase::V1 => "v1",
                Phase::Later => "Later",
            }
            .into(),
            status: status_key(f.status).into(),
        });
    }
    rows
}

pub fn status_counts(features: &[FeatureInfo]) -> Vec<StatusCount> {
    STATUS_ORDER
        .iter()
        .map(|s| StatusCount {
            status: status_key(*s).into(),
            label: s.label().into(),
            count: features.iter().filter(|f| f.status == *s).count() as i32,
        })
        .collect()
}

pub fn identity_text(s: IdentityState) -> &'static str {
    match s {
        IdentityState::None => "No identity on this device yet.",
        IdentityState::Locked => "Identity found. Unlock with biometrics or PIN.",
        IdentityState::Unlocked => "Unlocked.",
    }
}

fn item(
    id: &str,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    badge: &str,
) -> ListItem {
    ListItem {
        id: id.into(),
        title: title.into(),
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
    item(
        c.id.as_str(),
        c.title.as_str(),
        format!("{} members", c.member_count),
        &unread,
    )
}

pub fn message_item(m: &Message) -> ListItem {
    let text = match &m.body {
        MessageBody::Text { text } | MessageBody::System { text } => text.clone(),
        MessageBody::File { name, size, .. } => format!("📎 {name} ({})", human_size(*size)),
    };
    item(m.id.as_str(), text, "", "")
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
    let prefix = if c.kind == ChannelKind::Voice {
        "🔊 "
    } else {
        "# "
    };
    item(
        c.id.as_str(),
        format!("{prefix}{}", c.name),
        "",
        if c.private { "Private" } else { "" },
    )
}

pub fn transfer_item(t: &Transfer) -> ListItem {
    let arrow = if t.direction == TransferDirection::Upload {
        "↑"
    } else {
        "↓"
    };
    let state = match t.state {
        TransferState::Queued => "Queued",
        TransferState::Active => "Active",
        TransferState::Paused => "Paused",
        TransferState::Done => "Done",
        TransferState::Failed => "Failed",
    };
    item(
        t.id.as_str(),
        format!("{arrow} {}", t.name),
        format!("{} / {}", human_size(t.transferred), human_size(t.size)),
        state,
    )
}

pub fn contact_item(c: &Contact) -> ListItem {
    let title = c.username.clone().unwrap_or_else(|| c.account.0.clone());
    let proof = if c.kt_ok {
        "Log proof OK"
    } else {
        "Log proof failed"
    };
    item(
        c.account.as_str(),
        title,
        proof,
        if c.verified { "Verified" } else { "" },
    )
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

pub fn trust_row(t: &TrustCheck) -> TrustCheckRow {
    TrustCheckRow {
        name: t.name.as_str().into(),
        claim: t.claim.as_str().into(),
        result: match t.result {
            CheckResult::Pass => "pass",
            CheckResult::Fail => "fail",
            CheckResult::NotRun => "notRun",
        }
        .into(),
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
    use sotto_core::{all_features, Feature};

    #[test]
    fn feature_rows_group_by_milestone_with_unscheduled_last() {
        let features = all_features();
        let rows = feature_rows(&features);
        let headers: Vec<&str> = rows
            .iter()
            .filter(|r| !r.header.is_empty())
            .map(|r| r.header.as_str())
            .collect();
        assert_eq!(
            headers.first(),
            Some(&"MILESTONE 1: DESKTOP SHELL + STUBBED CORE")
        );
        assert_eq!(headers.last(), Some(&"NOT YET ON THE ROADMAP"));
        // Every feature appears exactly once.
        assert_eq!(
            rows.iter().filter(|r| r.header.is_empty()).count(),
            features.len()
        );
    }

    #[test]
    fn status_counts_add_up() {
        let features = all_features();
        let counts = status_counts(&features);
        assert_eq!(
            counts.iter().map(|c| c.count).sum::<i32>() as usize,
            features.len()
        );
        let working = counts.iter().find(|c| c.status == "working").unwrap();
        assert_eq!(working.count, 1);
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
