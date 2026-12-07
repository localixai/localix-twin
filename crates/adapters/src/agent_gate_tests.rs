//! The gate admits only the token's hello once it has a token, keeps the first token it learns,
//! and lets everything through without a token file.

use super::{Admit, Gate};
use twin_core::agent_token::Token;

fn token(c: char) -> Token {
    Token::parse(&c.to_string().repeat(64)).unwrap()
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("twin-gate-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn without_a_token_file_the_first_line_is_a_request() {
    let g = Gate::open();
    assert_eq!(g.admit(r#"{"id":1,"op":"ping"}"#), Admit::Request);
}

#[test]
fn a_gate_learns_its_token_once_and_keeps_it_in_its_file() {
    let d = dir("learn");
    let file = d.join("agent.token");
    let g = Gate::from_file(&file).unwrap();
    assert_eq!(g.admit(&token('a').hello()), Admit::Refused, "no token yet");
    g.learn(&token('a'));
    g.learn(&token('b'));
    assert_eq!(g.admit(&token('a').hello()), Admit::Hello);
    assert_eq!(g.admit(&token('b').hello()), Admit::Refused);
    assert_eq!(g.admit(r#"{"id":1,"op":"ping"}"#), Admit::Refused);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap().trim(),
        "a".repeat(64)
    );
    let again = Gate::from_file(&file).unwrap();
    assert_eq!(again.admit(&token('a').hello()), Admit::Hello, "read back");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_token_file_that_is_not_a_token_is_usage() {
    let d = dir("bad");
    let file = d.join("agent.token");
    std::fs::write(&file, "nope").unwrap();
    assert_eq!(Gate::from_file(&file).unwrap_err().code.as_str(), "usage");
    let _ = std::fs::remove_dir_all(&d);
}
