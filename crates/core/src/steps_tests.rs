//! Reading `twin do`'s steps.

use super::{Action, parse};
use crate::pointer::Button;

#[test]
fn every_action_reads() {
    let steps = parse(
        r#"[{"move":[10,20],"glide":300},{"click":[1,2],"button":"right","double":true,"space":"screen"},
            {"drag":[1,2,3,4],"glide":500},{"scroll":[5,6,-3],"dx":2},{"type":"hi","cps":12},
            {"key":"cmd+t"},{"wait":{}},{"pause":250},{"screenshot":{"max":800,"o":"/tmp/a.png"}}]"#,
    )
    .unwrap();
    assert_eq!(steps.len(), 9);
    assert_eq!(steps[0].glide_ms, Some(300));
    assert_eq!(
        steps[1].action,
        Action::Click {
            at: (1.0, 2.0),
            button: Button::Right,
            double: true
        }
    );
    assert!(steps[1].screen_space);
    assert_eq!(
        steps[3].action,
        Action::Scroll {
            at: (5.0, 6.0),
            dy: -3,
            dx: 2
        }
    );
    assert_eq!(
        steps[4].action,
        Action::Type {
            text: "hi".into(),
            cps: Some(12)
        }
    );
    assert_eq!(
        steps[6].action,
        Action::Wait {
            idle_ms: 500,
            timeout_ms: 10_000
        }
    );
    assert_eq!(steps[7].action, Action::Pause { ms: 250 });
}

#[test]
fn a_wrong_step_is_usage_naming_it() {
    for (bad, says) in [
        (r#"[{"move":[1,2]},{"nope":1}]"#, "step 1"),
        (r#"[{"move":[1,2],"click":[1,2]}]"#, "one action"),
        (r#"[{"type":"x","glide":5}]"#, "`type` takes no `glide`"),
        (r#"[{"wait":{"timeuot":1}}]"#, "`wait` takes no `timeuot`"),
        (
            r#"[{"screenshot":{"out":"a.png"}}]"#,
            "`screenshot` takes no `out`",
        ),
        (r#"[{"move":[1]}]"#, "2 numbers"),
        (r#"[{"scroll":[1,2,0.5]}]"#, "whole number"),
        (r#"[{"click":[1,2],"button":"up"}]"#, "button"),
        (r#"[{"move":[1,2],"space":"page"}]"#, "space"),
        (r#"{"move":[1,2]}"#, "a JSON list"),
    ] {
        let e = parse(bad).unwrap_err();
        assert!(e.message.contains(says), "{bad}: {}", e.message);
    }
}

#[test]
fn the_plugins_step_templates_read() {
    for (name, text) in [
        (
            "click-and-type",
            include_str!("../../../plugin/skills/record-a-demo/steps/click-and-type.json"),
        ),
        (
            "tour",
            include_str!("../../../plugin/skills/record-a-demo/steps/tour.json"),
        ),
        (
            "drag",
            include_str!("../../../plugin/skills/record-a-demo/steps/drag.json"),
        ),
    ] {
        let steps = parse(text).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(steps.len() > 3, "{name}");
    }
}
