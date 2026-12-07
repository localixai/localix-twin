//! The runner's words to a Windows guest: its endpoint carries the token, the announcement is
//! answered with it, the clock is set by a PowerShell line holding only the time.

use super::{announcement_answer, clock_argv, endpoint};
use twin_core::agent_token::Token;

fn dir_with_token(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("twin-qemu-guest-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    crate::qemu_store::new_token(&d).unwrap();
    d
}

#[test]
fn the_endpoint_and_the_answer_carry_the_machines_token() {
    let d = dir_with_token("ep");
    let e = endpoint(&d, 4321).unwrap();
    assert_eq!(e.url.to_text(), "tcp://127.0.0.1:4321");
    let t = e.token.unwrap();
    let line = announcement_answer(&d).unwrap();
    assert_eq!(Token::from_hello(&line), Some(t));
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(announcement_answer(&d), None, "no token, no answer");
}

#[test]
fn the_clock_is_set_from_the_time_alone() {
    let a = clock_argv(1_765_000_000_123);
    assert_eq!(&a[..4], ["powershell", "-NoLogo", "-NoProfile", "-Command"]);
    assert_eq!(
        a[4],
        "Set-Date -Date ([DateTimeOffset]::FromUnixTimeMilliseconds(1765000000123).LocalDateTime) | Out-Null"
    );
}
