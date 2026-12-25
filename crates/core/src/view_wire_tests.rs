//! Tests of the live screen's messages (T68), as the other side of the contract reads them.

use super::{
    Ask, Button, Config, HEAD, Heard, Input, Phase, Pointer, Press, Scroll, ended, picture_head,
    read, refused,
};
use crate::code::Code;

fn message(kind: u8, body: &str) -> Vec<u8> {
    let mut out = u32::try_from(body.len() + 1)
        .unwrap()
        .to_be_bytes()
        .to_vec();
    out.push(kind);
    out.extend_from_slice(body.as_bytes());
    out
}

fn one(kind: u8, body: &str) -> Heard {
    let m = message(kind, body);
    let (heard, used) = read(&m).unwrap().unwrap();
    assert_eq!(used, m.len());
    heard
}

#[test]
fn config_says_what_a_decoder_needs() {
    let m = Config {
        picture: (804, 1748),
        screen: (1206, 2622),
        scale: 3.0,
        corner: 186,
        os: "ios".into(),
        name: "phone".into(),
        description: vec![1, 0x64, 0, 0x2a, 0xff],
    }
    .message();
    let n = u32::from_be_bytes(m[..4].try_into().unwrap());
    assert_eq!((usize::try_from(n).unwrap(), m[4]), (m.len() - 4, 1));
    let v: serde_json::Value = serde_json::from_slice(&m[5..]).unwrap();
    assert_eq!(
        v,
        serde_json::json!({
            "codec": "avc1.64002a", "width": 804, "height": 1748,
            "screen": { "width": 1206, "height": 2622, "scale": 3.0, "corner": 186 },
            "os": "ios", "name": "phone", "description": "AWQAKv8=",
        })
    );
}

#[test]
fn a_picture_is_its_number_its_time_and_its_bytes() {
    let head = picture_head(true, 7, 1_798_155_891_101.5, 1000);
    assert_eq!(head.len(), HEAD);
    assert_eq!(
        head[..4],
        u32::to_be_bytes(1013),
        "type, number, time, picture"
    );
    assert_eq!(head[4], 2);
    assert_eq!(head[5..9], [0, 0, 0, 7]);
    assert!((f64::from_be_bytes(head[9..].try_into().unwrap()) - 1_798_155_891_101.5).abs() < 0.01);
    assert_eq!(picture_head(false, 8, 0.0, 1)[4], 3);
}

#[test]
fn what_twin_says_names_its_kind() {
    for (m, kind) in [(ended("it stopped"), "ended"), (refused("no"), "refused")] {
        assert_eq!(m[4], 4);
        let v: serde_json::Value = serde_json::from_slice(&m[5..]).unwrap();
        assert_eq!(v["kind"], kind);
    }
}

#[test]
fn every_message_of_a_viewer_is_read() {
    let asks = [
        (16, r#"{"width":804.6,"height":1740}"#, Ask::Size(804, 1740)),
        (17, r#"{"number":12}"#, Ask::Drawn(12)),
        (18, "", Ask::Pause),
        (19, "", Ask::Resume),
        (20, "", Ask::KeyFrame),
    ];
    for (kind, body, ask) in asks {
        assert_eq!(one(kind, body), Heard::Ask(ask));
    }
    let inputs = [
        (
            21,
            r#"{"id":1,"phase":"hover","x":0.5,"y":0.25,"button":2}"#,
            Input::Pointer(Pointer {
                id: 1,
                phase: Phase::Hover,
                x: 0.5,
                y: 0.25,
                button: 2,
            }),
        ),
        (
            22,
            r#"{"x":0.5,"y":0.5,"dx":0,"dy":-0.1}"#,
            Input::Scroll(Scroll {
                x: 0.5,
                y: 0.5,
                dx: 0.0,
                dy: -0.1,
            }),
        ),
        (
            23,
            r#"{"down":true,"code":"KeyA","key":"A","mods":["shift"]}"#,
            Input::Press(Press {
                down: true,
                code: "KeyA".into(),
                key: "A".into(),
            }),
        ),
        (
            24,
            r#"{"text":"\u043f\u0440"}"#,
            Input::Text("\u{43f}\u{440}".into()),
        ),
        (
            25,
            r#"{"name":"volumeUp"}"#,
            Input::Button(Button::VolumeUp),
        ),
    ];
    for (kind, body, input) in inputs {
        assert_eq!(one(kind, body), Heard::Input(input));
    }
}

#[test]
fn a_type_nobody_knows_is_skipped_and_a_body_that_says_nothing_is_told() {
    assert_eq!(one(99, "whatever"), Heard::Unknown);
    assert!(matches!(one(21, r#"{"phase":"sideways"}"#), Heard::Bad(_)));
    assert!(matches!(one(25, r#"{"name":"eject"}"#), Heard::Bad(_)));
    assert!(matches!(one(16, "not json"), Heard::Bad(_)));
}

#[test]
fn a_stream_split_anywhere_reads_the_same() {
    let mut all = message(18, "");
    all.extend(message(17, r#"{"number":3}"#));
    let first = 5;
    for cut in 0..first {
        assert_eq!(read(&all[..cut]).unwrap(), None);
    }
    assert_eq!(read(&all).unwrap(), Some((Heard::Ask(Ask::Pause), first)));
    for cut in first..all.len() {
        assert_eq!(read(&all[first..cut]).unwrap(), None);
    }
    assert_eq!(
        read(&all[first..]).unwrap().unwrap().0,
        Heard::Ask(Ask::Drawn(3))
    );
}

#[test]
fn a_length_no_message_has_ends_the_stream() {
    for n in [0u32, 1 << 21, u32::MAX] {
        assert_eq!(read(&n.to_be_bytes()).unwrap_err().code, Code::Usage);
    }
}
