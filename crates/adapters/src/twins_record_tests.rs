//! What `down` and `rm` say of the recording they ended first (docs/CONTRACT.md T49).
use super::{Stopped, with_ended};
use twin_core::code::{Code, Failure};
use twin_core::video_wire::VideoDone;

#[test]
fn a_down_that_fails_after_the_recording_ended_says_where_the_video_is() {
    let failed = || Failure::new(Code::Engine, "the machine does not stop");
    assert_eq!(with_ended(failed(), &None), failed());

    let ended = Stopped {
        path: "/videos/box.mp4".into(),
        done: VideoDone {
            frames: 1,
            ms: 1,
            bytes: 1,
            width: 1,
            height: 1,
        },
        acts: None,
        film: None,
        film_error: None,
    };
    let said = with_ended(failed(), &Some(Ok(ended)));
    assert_eq!(said.code, Code::Engine);
    assert!(said.message.starts_with("the machine does not stop; "));
    assert!(said.message.contains("/videos/box.mp4"), "{said:?}");

    let lost = Some(Err(Failure::new(Code::Guest, "the disk is full")));
    let said = with_ended(failed(), &lost);
    assert!(said.message.ends_with("the disk is full"), "{said:?}");
}
