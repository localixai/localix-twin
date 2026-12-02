//! The first-boot files and grants: requirements byte for byte as `csreq -b` compiles them.

use super::{first_boot_plist, requirement, system_grants, user_grants};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn requirements_match_what_csreq_compiles() {
    assert_eq!(
        hex(&requirement("ai.localix.twin", false)),
        "fade0c000000002400000001000000020000000f61692e6c6f63616c69782e7477696e00"
    );
    assert_eq!(
        hex(&requirement("com.apple.systemevents", true)),
        "fade0c000000003400000001000000060000000200000016636f6d2e6170706c652e73797374656d6576656e7473000000000003"
    );
    assert_eq!(
        hex(&requirement("com.apple.finder", true)),
        "fade0c000000002c00000001000000060000000200000010636f6d2e6170706c652e66696e64657200000003"
    );
}

#[test]
fn the_grants_allow_the_agent_by_its_identifier() {
    let sys = system_grants();
    assert!(sys.contains("'kTCCServiceAccessibility', '/usr/local/bin/twin', 1, 2, 3"));
    assert!(sys.contains("'kTCCServiceScreenCapture'"));
    let user = user_grants();
    assert_eq!(user.lines().count(), 2);
    assert!(user.contains("'com.apple.systemevents'") && user.contains("'com.apple.finder'"));
    assert!(
        user.contains(
            "X'fade0c000000002400000001000000020000000f61692e6c6f63616c69782e7477696e00'"
        )
    );
}

#[test]
fn the_first_boot_runs_seed_once_as_the_borrowed_daemon() {
    let p = first_boot_plist();
    assert!(p.contains("<string>/Users/Shared/localix-twin/seed.sh</string>"));
    assert!(p.contains("<key>LaunchOnlyOnce</key><true/>"));
    assert!(p.contains("<string>com.apple.postfixsetup</string>"));
}
