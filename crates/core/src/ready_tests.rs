//! Whether a twin is ready (T57), from what its agent and its screen say.

use super::{AgentReady, Awaited, Dialog, Facts, Verdict, Want, at_deadline, decide};
use crate::code::Code;
use serde_json::json;

fn seen() -> AgentReady {
    AgentReady {
        session: true,
        desktop: true,
        dialogs: vec![],
        scale_percent: 200,
    }
}

fn facts(agent: Option<AgentReady>) -> Facts {
    Facts {
        announced: true,
        agent,
        screen_drawn: true,
    }
}

#[test]
fn a_twin_is_ready_once_every_fact_holds() {
    assert_eq!(decide(&Want::WINDOWS, &facts(Some(seen()))), Verdict::Ready);
    assert_eq!(decide(&Want::MACOS, &facts(Some(seen()))), Verdict::Ready);
}

#[test]
fn each_fact_not_yet_true_is_awaited_in_order() {
    let mut f = facts(Some(seen()));
    f.announced = false;
    assert_eq!(
        decide(&Want::WINDOWS, &f),
        Verdict::Waiting(Awaited::Announcement)
    );
    assert_eq!(
        decide(&Want::WINDOWS, &facts(None)),
        Verdict::Waiting(Awaited::Agent)
    );
    let no_session = AgentReady {
        session: false,
        desktop: false,
        ..seen()
    };
    assert_eq!(
        decide(&Want::WINDOWS, &facts(Some(no_session))),
        Verdict::Waiting(Awaited::Session)
    );
    let no_desktop = AgentReady {
        desktop: false,
        ..seen()
    };
    assert_eq!(
        decide(&Want::WINDOWS, &facts(Some(no_desktop))),
        Verdict::Waiting(Awaited::Desktop)
    );
}

#[test]
fn only_macos_also_awaits_the_dock_on_the_screen() {
    let f = Facts {
        screen_drawn: false,
        ..facts(Some(seen()))
    };
    assert_eq!(decide(&Want::MACOS, &f), Verdict::Waiting(Awaited::Screen));
    assert_eq!(decide(&Want::WINDOWS, &f), Verdict::Ready);
    assert_eq!(
        decide(
            &Want::linux(96),
            &Facts {
                ..facts(Some(AgentReady {
                    scale_percent: 100,
                    ..seen()
                }))
            }
        ),
        Verdict::Ready
    );
}

#[test]
fn an_open_dialog_blocks_before_anything_else_the_agent_saw() {
    let d = Dialog {
        title: "Activate Windows".into(),
        owner: "SystemSettings".into(),
    };
    let a = AgentReady {
        desktop: false,
        dialogs: vec![d.clone()],
        ..seen()
    };
    assert_eq!(
        decide(&Want::WINDOWS, &facts(Some(a))),
        Verdict::Dialogs(vec![d])
    );
}

#[test]
fn the_scale_is_the_images() {
    let at_100 = AgentReady {
        scale_percent: 100,
        ..seen()
    };
    assert_eq!(
        decide(&Want::WINDOWS, &facts(Some(at_100))),
        Verdict::Scale {
            got: 100,
            want: 200
        }
    );
    assert_eq!(Want::linux(96).scale_percent, 100);
    assert_eq!(Want::linux(192).scale_percent, 200);
}

#[test]
fn past_the_deadline_a_dialog_or_a_scale_is_guest_and_the_rest_timeout() {
    assert_eq!(at_deadline(&Verdict::Ready), Ok(()));
    let d = Dialog {
        title: "Windows Update".into(),
        owner: "MoUsoCoreWorker".into(),
    };
    let e = at_deadline(&Verdict::Dialogs(vec![d])).unwrap_err();
    assert_eq!(e.code, Code::Guest);
    assert!(
        e.message.contains("Windows Update") && e.message.contains("MoUsoCoreWorker"),
        "{e}"
    );
    let e = at_deadline(&Verdict::Scale {
        got: 100,
        want: 200,
    })
    .unwrap_err();
    assert_eq!(e.code, Code::Guest);
    assert!(
        e.message.contains("100 %") && e.message.contains("200 %"),
        "{e}"
    );
    let e = at_deadline(&Verdict::Waiting(Awaited::Desktop)).unwrap_err();
    assert_eq!(e.code, Code::Timeout);
    assert!(e.message.contains("desktop"), "{e}");
}

#[test]
fn the_agents_answer_is_read_strictly() {
    let answer = json!({"id": 3, "session": true, "desktop": true, "dialogs": [{"title": "t", "owner": "o"}], "scalePercent": 200});
    let read = AgentReady::from_answer(&answer).unwrap();
    assert_eq!(
        read.dialogs,
        vec![Dialog {
            title: "t".into(),
            owner: "o".into()
        }]
    );
    assert_eq!(
        read.to_json(),
        json!({"session": true, "desktop": true, "dialogs": [{"title": "t", "owner": "o"}], "scalePercent": 200})
    );
    for bad in [
        json!({"id": 3}),
        json!({"session": "yes", "desktop": true, "dialogs": [], "scalePercent": 200}),
        json!([]),
    ] {
        assert_eq!(
            AgentReady::from_answer(&bad).map_err(|e| e.code),
            Err(Code::Guest),
            "{bad}"
        );
    }
}

#[test]
fn an_agent_that_does_not_know_ready_is_older_than_this_twin() {
    let e = AgentReady::from_answer(
        &json!({"id": 1, "error": {"code": "usage", "message": "unknown op ready"}}),
    )
    .unwrap_err();
    assert_eq!(e.code, Code::Guest);
    assert!(e.message.contains("older"), "{e}");
}
