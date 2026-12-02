//! A recording's messages read back as they were written; the options checked.

use super::*;
use crate::agent_wire::{Op, Recording, Request, error_answer};
use crate::code::Code;

#[test]
fn a_chunk_and_done_read_back() {
    let id = json!(7);
    let bytes = vec![0u8, 1, 2, 255, 128];
    assert_eq!(
        parse(&chunk(&id, &bytes).to_string()),
        Ok(VideoFrame::Chunk(bytes))
    );
    let d = VideoDone {
        frames: 120,
        ms: 2000,
        bytes: 4096,
        width: 3024,
        height: 1964,
    };
    assert_eq!(parse(&done(&id, d).to_string()), Ok(VideoFrame::Done(d)));
    assert_eq!(parse(&first(&id).to_string()), Ok(VideoFrame::First));
}

#[test]
fn an_error_reads_back_as_a_failure() {
    let line = error_answer(&json!(1), &Failure::new(Code::Exists, "one runs")).to_string();
    assert!(matches!(parse(&line), Ok(VideoFrame::Failed(_))));
}

#[test]
fn anything_else_is_usage() {
    assert_eq!(parse("{\"id\":1}").map_err(|f| f.code), Err(Code::Usage));
    assert_eq!(
        parse("{\"id\":1,\"chunk\":\"*\"}").map_err(|f| f.code),
        Err(Code::Usage)
    );
}

#[test]
fn record_takes_its_defaults_and_checks_its_options() {
    let r = Request::parse("{\"id\":1,\"op\":\"record\"}").map(|r| r.op);
    assert_eq!(
        r,
        Ok(Op::Record(Recording {
            fps: 60,
            cursor: true,
            hevc: false,
            clicks: false
        }))
    );
    let r = Request::parse(
        "{\"id\":1,\"op\":\"record\",\"fps\":30,\"cursor\":false,\"codec\":\"hevc\",\"clicks\":true}",
    );
    assert_eq!(
        r.map(|r| r.op),
        Ok(Op::Record(Recording {
            fps: 30,
            cursor: false,
            hevc: true,
            clicks: true
        }))
    );
    for bad in ["\"fps\":0", "\"fps\":121", "\"codec\":\"vp9\""] {
        let line = format!("{{\"id\":1,\"op\":\"record\",{bad}}}");
        assert_eq!(
            Request::parse(&line).map_err(|(_, f)| f.code),
            Err(Code::Usage),
            "{bad}"
        );
    }
    assert_eq!(
        Request::parse("{\"id\":1,\"op\":\"record.stop\"}").map(|r| r.op),
        Ok(Op::RecordStop)
    );
}

#[test]
fn a_recording_request_reads_back_as_itself() {
    let r = Recording {
        fps: 24,
        cursor: false,
        hevc: true,
        clicks: true,
    };
    let mut req = r.request();
    req["id"] = json!(1);
    assert_eq!(
        Request::parse(&req.to_string()).map(|x| x.op),
        Ok(Op::Record(r))
    );
}

#[test]
fn file_names_carry_the_utc_time() {
    assert_eq!(file_name("rec", 0), "rec-19700101T000000Z.mp4");
    assert_eq!(file_name("rec", 951_782_400), "rec-20000229T000000Z.mp4");
    assert_eq!(
        file_name("demo", 1_796_221_385),
        "demo-20261202T142305Z.mp4"
    );
}
