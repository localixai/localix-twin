//! The shell's argv and frames (T38).

use super::*;

#[test]
fn a_command_runs_in_the_login_shell_of_the_guest() {
    let none = BTreeMap::new();
    assert_eq!(
        argv(Os::Macos, "ls -la", false, &none),
        ["/bin/zsh", "-l", "-c", "ls -la"]
    );
    assert_eq!(
        argv(Os::Linux, "ls", false, &none),
        ["/bin/bash", "-l", "-c", "ls"]
    );
}

#[test]
fn sudo_passes_the_variables_through_env_in_order() {
    let env = BTreeMap::from([
        ("B".to_owned(), "2".to_owned()),
        ("A".to_owned(), "x y".to_owned()),
    ]);
    assert_eq!(
        argv(Os::Macos, "id -u", true, &env),
        [
            "/usr/bin/sudo",
            "-n",
            "-H",
            "/usr/bin/env",
            "A=x y",
            "B=2",
            "/bin/zsh",
            "-l",
            "-c",
            "id -u"
        ]
    );
}

#[test]
fn frames_carry_any_bytes_both_ways() {
    let id = json!(7);
    let bytes = vec![0, 255, b'\n', 0xc3];
    for f in [
        Frame::Output(Stream::Out, bytes.clone()),
        Frame::Output(Stream::Err, Vec::new()),
        Frame::Exit { code: 130, ms: 12 },
        Frame::Failed(Failure::new(Code::Timeout, "too long")),
    ] {
        assert_eq!(parse_frame(&frame(&id, &f).to_string()), Ok(f));
    }
    for i in [Input::Data(bytes), Input::Eof] {
        assert_eq!(parse_input(&input_frame(&i).to_string()), Ok(i));
    }
}

#[test]
fn a_line_that_is_no_frame_is_refused() {
    assert_eq!(parse_input("{}").map_err(|f| f.code), Err(Code::Usage));
    assert_eq!(
        parse_frame(r#"{"id":1}"#).map_err(|f| f.code),
        Err(Code::Guest)
    );
    assert_eq!(parse_frame("nope").map_err(|f| f.code), Err(Code::Guest));
}

#[test]
fn windows_runs_powershell_and_sudo_changes_nothing() {
    let env = BTreeMap::from([("A".to_owned(), "1".to_owned())]);
    let want = [
        "powershell",
        "-NoLogo",
        "-NoProfile",
        "-Command",
        "Get-Date",
    ];
    assert_eq!(argv(Os::Windows, "Get-Date", false, &env), want);
    assert_eq!(argv(Os::Windows, "Get-Date", true, &env), want);
}

#[test]
fn a_directory_travels_through_tar_in_the_guests_own_shell_its_path_never_in_the_text() {
    let unix = tree(Os::Linux);
    assert_eq!(tree(Os::Macos), unix);
    assert!(unix.unpack.contains("tar -xpf - -C \"$TWIN_TREE\""));
    assert!(unix.pack.contains("--no-xattrs"));
    assert_eq!(unix.is_dir, ["/bin/sh", "-c", "test -d \"$TWIN_TREE\""]);
    let win = tree(Os::Windows);
    assert!(win.unpack.contains("tar.exe -xpf - -C $env:TWIN_TREE"));
    assert!(win.unpack.ends_with("exit $LASTEXITCODE"));
    assert!(win.pack.contains("tar.exe -cf - -C $env:TWIN_TREE ."));
    assert_eq!(
        win.is_dir[..4],
        ["powershell", "-NoLogo", "-NoProfile", "-Command"]
    );
    assert!(win.is_dir[4].contains("Test-Path -LiteralPath $env:TWIN_TREE -PathType Container"));
}
