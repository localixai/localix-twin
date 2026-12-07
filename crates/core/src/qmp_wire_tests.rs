//! QMP's messages: commands written, answers and events read from a stream in pieces.

use super::{Command, EventName, Message, Reader, SavedState, VncPassword, hmp_outcome};
use crate::code::Code;
use serde_json::json;

#[test]
fn commands_are_one_json_line_with_their_id() {
    assert_eq!(
        Command::Capabilities.encode(1),
        "{\"execute\":\"qmp_capabilities\",\"id\":1}\n"
    );
    assert_eq!(
        Command::SystemPowerdown.encode(7),
        "{\"execute\":\"system_powerdown\",\"id\":7}\n"
    );
    let pw = VncPassword::from_random([0; 8]);
    assert_eq!(
        Command::ChangeVncPassword(pw).encode(2),
        "{\"arguments\":{\"password\":\"AAAAAAAA\"},\"execute\":\"change-vnc-password\",\"id\":2}\n"
    );
    assert_eq!(
        Command::SaveVm(SavedState::Suspend).encode(3),
        "{\"arguments\":{\"command-line\":\"savevm suspend\"},\"execute\":\"human-monitor-command\",\"id\":3}\n"
    );
    assert!(
        Command::LoadVm(SavedState::Ready)
            .encode(4)
            .contains("\"loadvm ready\"")
    );
    for (c, name) in [
        (Command::Stop, "stop"),
        (Command::Cont, "cont"),
        (Command::Quit, "quit"),
        (Command::QueryStatus, "query-status"),
    ] {
        assert!(
            c.encode(0).contains(&format!("\"execute\":\"{name}\"")),
            "{name}"
        );
    }
}

#[test]
fn a_vnc_password_is_eight_letters_or_digits_from_random_bytes() {
    let pw = VncPassword::from_random([0, 25, 26, 51, 52, 61, 62, 255]);
    assert_eq!(pw.as_str(), "AZaz09AH");
    assert!(pw.as_str().bytes().all(|b| b.is_ascii_alphanumeric()));
}

fn read_all(reader: &mut Reader) -> Vec<Result<Message, Code>> {
    std::iter::from_fn(|| reader.next())
        .map(|m| m.map_err(|e| e.code))
        .collect()
}

#[test]
fn the_greeting_answers_errors_and_events_are_read() {
    let mut r = Reader::default();
    r.push(b"{\"QMP\":{\"version\":{\"qemu\":{\"micro\":4,\"minor\":1,\"major\":11},\"package\":\"\"},\"capabilities\":[\"oob\"]}}\r\n");
    r.push(b"{\"return\":{},\"id\":1}\r\n{\"error\":{\"class\":\"GenericError\",\"desc\":\"no\"},\"id\":2}\r\n");
    r.push(b"{\"timestamp\":{\"seconds\":1,\"microseconds\":2},\"event\":\"SHUTDOWN\",\"data\":{\"guest\":true}}\r\n");
    r.push(b"{\"event\":\"VNC_CONNECTED\",\"data\":{}}\r\n");
    assert_eq!(
        read_all(&mut r),
        vec![
            Ok(Message::Greeting {
                version: "11.1.4".into()
            }),
            Ok(Message::Return {
                id: Some(1),
                value: json!({})
            }),
            Ok(Message::Error {
                id: Some(2),
                class: "GenericError".into(),
                desc: "no".into()
            }),
            Ok(Message::Event {
                name: EventName::Shutdown,
                data: json!({"guest": true})
            }),
            Ok(Message::Event {
                name: EventName::Other("VNC_CONNECTED".into()),
                data: json!({})
            }),
        ]
    );
}

#[test]
fn a_line_is_read_only_once_whole() {
    let mut r = Reader::default();
    r.push(b"{\"return\":");
    assert_eq!(read_all(&mut r), vec![]);
    r.push(b"{},\"id\":9}");
    assert_eq!(read_all(&mut r), vec![]);
    r.push(b"\n\r\n");
    assert_eq!(
        read_all(&mut r),
        vec![Ok(Message::Return {
            id: Some(9),
            value: json!({})
        })]
    );
}

#[test]
fn a_line_that_is_no_message_is_engine_and_the_next_still_reads() {
    let mut r = Reader::default();
    r.push(b"garbage\n[1,2]\n{\"neither\":1}\n{\"return\":5}\n");
    assert_eq!(
        read_all(&mut r),
        vec![
            Err(Code::Engine),
            Err(Code::Engine),
            Err(Code::Engine),
            Ok(Message::Return {
                id: None,
                value: json!(5)
            })
        ]
    );
}

#[test]
fn a_line_longer_than_the_bound_is_engine_and_dropped() {
    let mut r = Reader::default();
    r.push(&vec![b'x'; super::MAX_LINE + 1]);
    assert_eq!(read_all(&mut r), vec![Err(Code::Engine)]);
    r.push(b"x\n{\"return\":1}\n");
    assert_eq!(
        read_all(&mut r),
        vec![Ok(Message::Return {
            id: None,
            value: json!(1)
        })]
    );
}

#[test]
fn the_monitor_says_an_error_in_its_text() {
    assert_eq!(hmp_outcome(""), Ok(()));
    assert_eq!(hmp_outcome("\r\n"), Ok(()));
    let failed = hmp_outcome("Error: Device 'disk' is writable but does not support snapshots\r\n");
    assert_eq!(failed.as_ref().map_err(|e| e.code), Err(Code::Engine));
    assert!(failed.is_err_and(|e| e.message.contains("does not support snapshots")));
}
