//! localix-twin's adapters: what the core decides, performed against the world (LS-CORE-2). The
//! store of records, screen sessions over RFB, the agent and its client, the engines, PNG files,
//! and the operations both the command line and the MCP server call.
//!
//! Built for Windows, `twin` is a guest's agent and nothing else (docs/CONTRACT.md T64): only the
//! agent's modules are there; everything a host does needs unix sockets and is left out.

#[cfg(unix)]
pub mod access;
#[cfg(unix)]
pub mod agent_client;
pub mod agent_gate;
pub mod agent_record;
pub mod agent_server;
pub mod agent_shell;
#[cfg(unix)]
pub mod bench;
#[cfg(unix)]
pub mod bench_screen;
pub mod clock;
#[cfg(unix)]
pub mod disk_qcow2;
#[cfg(unix)]
pub mod engine;
#[cfg(unix)]
pub mod fat_disk;
#[cfg(unix)]
pub mod guest_bin;
pub mod guest_display;
pub mod guest_ready;
#[cfg(unix)]
pub mod png_file;
pub mod proc_tree;
pub mod program;
#[cfg(unix)]
pub mod qemu_engine;
#[cfg(unix)]
pub mod qemu_guest;
#[cfg(unix)]
pub mod qemu_qmp;
#[cfg(unix)]
pub mod qemu_runner;
#[cfg(unix)]
pub mod qemu_store;
#[cfg(unix)]
pub mod qemu_tools;
#[cfg(unix)]
pub mod qemu_wait;
#[cfg(unix)]
pub mod screen;
#[cfg(unix)]
pub mod screen_reader;
#[cfg(unix)]
pub mod store;
#[cfg(unix)]
pub mod tape;
#[cfg(unix)]
pub mod twins;
#[cfg(unix)]
pub mod twins_agent;
#[cfg(unix)]
pub mod twins_choose;
#[cfg(unix)]
pub mod twins_details;
#[cfg(unix)]
pub mod twins_do;
#[cfg(unix)]
pub mod twins_film;
#[cfg(unix)]
pub mod twins_install;
#[cfg(unix)]
pub mod twins_linux;
#[cfg(unix)]
pub mod twins_linux_prepare;
#[cfg(unix)]
pub mod twins_motion;
#[cfg(unix)]
pub mod twins_prepare;
#[cfg(unix)]
pub mod twins_quiet;
#[cfg(unix)]
pub mod twins_ready;
#[cfg(unix)]
pub mod twins_record;
#[cfg(unix)]
pub mod twins_refresh;
#[cfg(unix)]
pub mod twins_sheet;
#[cfg(unix)]
pub mod twins_tree;
#[cfg(unix)]
pub mod twins_typed;
#[cfg(unix)]
pub mod twins_vz;
#[cfg(unix)]
pub mod twins_windows;
#[cfg(unix)]
pub mod twins_windows_prepare;
#[cfg(unix)]
pub mod vm_disk;
#[cfg(unix)]
pub mod vm_store;
#[cfg(unix)]
pub mod vz_control;
#[cfg(unix)]
pub mod vz_engine;
#[cfg(unix)]
pub mod vz_facts;
#[cfg(unix)]
pub mod vz_guest;
#[cfg(unix)]
pub mod vz_ready;
#[cfg(unix)]
pub mod vz_runner;
#[cfg(unix)]
pub mod win_fetch;
#[cfg(unix)]
pub mod win_media_run;
