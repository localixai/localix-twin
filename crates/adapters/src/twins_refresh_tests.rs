//! The check made before an older agent is replaced.
use super::{HELD, HELD_BY_ANOTHER};
use std::process::Command;

/// Runs the check in a shell whose `lsof` lists `holders` and whose `ps` puts them in groups:
/// the shell's own and its child `11` in `1`, anything else in its own.
fn check(holders: &[String]) -> Option<i32> {
    let list = holders.join("; ");
    let fake = format!(
        "sudo() {{ \"$@\"; }}; lsof() {{ :; {list}; }}; \
         ps() {{ case $4 in $$|11) echo ' 1';; *) echo \" $4\";; esac; }}; "
    );
    Command::new("/bin/zsh")
        .args(["-f", "-c", &(fake + HELD)])
        .status()
        .expect("zsh runs")
        .code()
}

fn line(pid: &str) -> String {
    format!("echo \"sleep {pid} twin 3u vsock 0t0 *:7000 (LISTEN)\"")
}

const AGENT: &str = "$PPID";

#[test]
fn a_program_the_old_agent_left_holding_its_port_is_seen() {
    let held = Some(HELD_BY_ANOTHER);
    assert_eq!(check(&[line(AGENT), line("676")]), held);
    assert_eq!(check(&[line(AGENT), line("$$"), line("677")]), held);
}

#[test]
fn the_agent_and_the_checking_shell_itself_hold_nothing_up() {
    assert_eq!(check(&[line(AGENT)]), Some(0));
    assert_eq!(check(&[line(AGENT), line("$$"), line("11")]), Some(0));
    let closed = "echo 'twin 5 twin 4u vsock 0t0 3:7000 (CLOSED)'".to_owned();
    assert_eq!(check(&[line(AGENT), closed]), Some(0));
}

/// An `lsof` that does not even show the agent says nothing of the others: not taken as free.
#[test]
fn a_list_without_the_agent_is_no_answer() {
    assert_eq!(check(&["false".into()]), Some(1));
    assert_eq!(check(&[line("676")]), Some(1));
}
