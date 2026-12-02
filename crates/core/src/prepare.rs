//! What `twin image prepare` writes onto a stopped macOS disk (docs/CONTRACT.md T43), as values:
//! the paths on the Data volume, the first-boot daemon that runs `seed.sh` as root, and the
//! privacy grants for the agent. A grant names the agent by a code requirement on its signing
//! identifier, `ai.localix.twin`, not on one build's hash, so every agent signed so keeps them.

use crate::style_macos::GUEST_TWIN;
use std::fmt::Write as _;

/// The signing identifier the guest's agent carries.
pub const AGENT_ID: &str = "ai.localix.twin";
/// Where the first boot's files go, from the Data volume's root.
pub const SHARED: &str = "Users/Shared/localix-twin";
/// A system daemon of a fresh install, rewritten in place for the first boot (so it stays
/// root's, as launchd requires) and put back by `seed.sh`.
pub const BORROWED: &str = "Library/LaunchDaemons/com.apple.postfixsetup.plist";
/// Where its own text waits to be put back.
pub const BORROWED_COPY: &str = "Users/Shared/localix-twin/postfixsetup.plist";
/// Setup Assistant is done once this exists.
pub const SETUP_DONE: &str = "private/var/db/.AppleSetupDone";
/// The system's privacy database: Accessibility, Screen Recording.
pub const SYSTEM_TCC: &str = "Library/Application Support/com.apple.TCC/TCC.db";
/// The user's: Automation.
pub const USER_TCC: &str = "Users/twin/Library/Application Support/com.apple.TCC/TCC.db";

/// Where macOS 15 and later keep which programs may capture the screen without its picker, from
/// the Data volume: a program's first capture asks "bypass the system private window picker"
/// on the screen, and again every 30 days. It is keyed by the program's path, so an agent replaced
/// at the same path keeps it.
pub const CAPTURE_APPROVALS: &str =
    "Users/twin/Library/Group Containers/group.com.apple.replayd/ScreenCaptureApprovals.plist";
/// The agent's approval, last asked and next reminded in 2100 and reminded once a century: macOS
/// asks again once the last question is older than the reminder's period, so every date is ahead.
pub const CAPTURE_APPROVAL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>/usr/local/bin/twin</key>
	<dict>
		<key>kScreenCaptureAlertableUsageCount</key>
		<integer>1</integer>
		<key>kScreenCaptureApprovalLastAlerted</key>
		<date>2100-01-01T00:00:00Z</date>
		<key>kScreenCaptureApprovalLastUsed</key>
		<date>2100-01-01T00:00:00Z</date>
		<key>kScreenCapturePrivacyHintDate</key>
		<date>2100-01-01T00:00:00Z</date>
		<key>kScreenCapturePrivacyHintPolicy</key>
		<integer>3153600000</integer>
	</dict>
</dict>
</plist>
"#;

/// What the tools' install leaves for a person, cleared while the machine is stopped: the
/// catalogue scan `dev.sh` needs for Xcode's command line tools finds macOS updates, and
/// `softwareupdated` posts "Software Update Available" to the user's follow-ups, which badges
/// System Settings in the Dock. macOS 26 scans again about two minutes after every boot whatever
/// the settings say, so the item, the badge's key and the scan's findings go, and the follow-up
/// store is then locked (immutable) so no twin's scan posts it again; the rest of those files stays.
pub const FOLLOWUPS: &str = "Users/twin/Library/CoreFollowUp/items.db";
/// The follow-up items `softwareupdate` posted (their actions and notifications go with them).
pub const FOLLOWUPS_CLEAR: &str =
    "PRAGMA foreign_keys=ON; DELETE FROM items WHERE client_identifier='com.apple.softwareupdate';";
/// Keys removed from property lists, each `(path from the Data volume, key)`.
pub const CLEARED_KEYS: [(&str, &str); 3] = [
    (
        "Users/twin/Library/Preferences/com.apple.systempreferences.plist",
        "AttentionPrefBundleIDs",
    ),
    (
        "Library/Preferences/com.apple.SoftwareUpdate.plist",
        "RecommendedUpdates",
    ),
    (
        "Library/Preferences/com.apple.SoftwareUpdate.plist",
        "FirstOfferDateDictionary",
    ),
];

/// The first boot's daemon: `seed.sh` once, as root, its output kept beside it.
#[must_use]
pub fn first_boot_plist() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.apple.postfixsetup</string>
  <key>RunAtLoad</key><true/>
  <key>LaunchOnlyOnce</key><true/>
  <key>ProgramArguments</key><array><string>/bin/sh</string><string>/{SHARED}/seed.sh</string><string>--first-boot</string></array>
  <key>StandardOutPath</key><string>/{SHARED}/seed.log</string>
  <key>StandardErrorPath</key><string>/{SHARED}/seed.log</string>
</dict></plist>
"#
    )
}

/// A code requirement in its compiled form: `identifier "<id>"`, and `and anchor apple` with
/// `apple` (what `csreq -b` writes).
#[must_use]
pub fn requirement(identifier: &str, apple: bool) -> Vec<u8> {
    let word = |v: u32| v.to_be_bytes();
    let mut expr = Vec::new();
    if apple {
        expr.extend(word(6)); // opAnd
    }
    expr.extend(word(2)); // opIdent
    expr.extend(word(u32::try_from(identifier.len()).unwrap_or(u32::MAX)));
    expr.extend(identifier.as_bytes());
    expr.resize(expr.len().next_multiple_of(4), 0);
    if apple {
        expr.extend(word(3)); // opAppleAnchor
    }
    let mut out = Vec::from(word(0xfade_0c00));
    out.extend(word(u32::try_from(expr.len() + 12).unwrap_or(u32::MAX)));
    out.extend(word(1)); // expression form
    out.extend(expr);
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// One allowed row: service, the agent by path and requirement, and the target app if any.
fn grant(service: &str, target: Option<&str>) -> String {
    let me = hex(&requirement(AGENT_ID, false));
    let (kind, id, identity) = target.map_or_else(
        || ("NULL".to_owned(), "UNUSED".to_owned(), "NULL".to_owned()),
        |t| {
            (
                "0".to_owned(),
                t.to_owned(),
                format!("X'{}'", hex(&requirement(t, true))),
            )
        },
    );
    format!(
        "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, csreq, policy_id, indirect_object_identifier_type, indirect_object_identifier, indirect_object_code_identity, flags) VALUES ('{service}', '{GUEST_TWIN}', 1, 2, 3, 1, X'{me}', NULL, {kind}, '{id}', {identity}, 0);"
    )
}

/// The system database's grants: Accessibility and Screen Recording.
#[must_use]
pub fn system_grants() -> String {
    ["kTCCServiceAccessibility", "kTCCServiceScreenCapture"]
        .map(|s| grant(s, None))
        .join("\n")
}

/// The user's: Automation of System Events and Finder.
#[must_use]
pub fn user_grants() -> String {
    crate::access::AUTOMATION_TARGETS
        .map(|t| grant("kTCCServiceAppleEvents", Some(t)))
        .join("\n")
}

#[cfg(test)]
#[path = "prepare_tests.rs"]
mod tests;
