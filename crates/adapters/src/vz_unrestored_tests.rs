//! What becomes of a state that would not restore.
use super::drop_state;
use twin_core::code::Code;

#[test]
fn a_locked_mac_keeps_the_saved_state_and_says_what_to_do() {
    let state = std::env::temp_dir().join(format!("twin-unrestored-{}", std::process::id()));
    std::fs::write(&state, "saved").expect("written");
    let why = twin_vz::VzError("permission denied".into());

    let refused = drop_state(&state, true, &why).expect_err("refused");
    assert_eq!(refused.code, Code::Engine);
    assert!(refused.message.contains("unlock"), "{refused:?}");
    assert!(refused.message.contains("--fresh"), "{refused:?}");
    assert!(state.exists(), "the state stays");

    drop_state(&state, false, &why).expect("boots");
    assert!(!state.exists());
}
