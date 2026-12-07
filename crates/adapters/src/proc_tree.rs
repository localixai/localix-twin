//! A program the agent runs, as a tree of its own (docs/CONTRACT.md T25, T38, T64): started apart
//! from the agent, killed whole at its timeout or when the host hangs up, its end read as an exit
//! code. On unix the tree is a process group; on Windows a new process group with no window (the
//! agent has no console, and a program given none would open one on the guest's desktop), killed
//! with `taskkill /T`.

use std::process::{Command, ExitStatus};
use twin_core::record::Os;

/// The OS this agent runs on, as the shell and `ping` name it.
#[must_use]
pub const fn os() -> Os {
    if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Macos
    } else {
        Os::Linux
    }
}

/// Makes `cmd` start its own tree.
pub fn own_tree(cmd: &mut Command) -> &mut Command {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// `CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW`.
        const FLAGS: u32 = 0x0000_0200 | 0x0800_0000;
        cmd.creation_flags(FLAGS)
    }
}

/// Kills the tree started as process `pid`; one already gone changes nothing.
pub fn kill(pid: u32) {
    #[cfg(unix)]
    {
        use nix::sys::signal::{Signal, killpg};
        use nix::unistd::Pid;
        if let Ok(group) = i32::try_from(pid) {
            let _ = killpg(Pid::from_raw(group), Signal::SIGKILL);
        }
    }
    #[cfg(windows)]
    {
        let pid = pid.to_string();
        let _ = own_tree(&mut Command::new("taskkill"))
            .args(["/T", "/F", "/PID", pid.as_str()])
            .output();
    }
}

/// The exit code a program ended with; one killed by a signal is 128 plus the signal.
#[must_use]
pub fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status
            .code()
            .unwrap_or_else(|| status.signal().map_or(-1, |s| 128 + s))
    }
    #[cfg(not(unix))]
    {
        status.code().unwrap_or(-1)
    }
}
