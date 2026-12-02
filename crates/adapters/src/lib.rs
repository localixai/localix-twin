//! localix-twin's adapters: what the core decides, performed against the world (LS-CORE-2). The
//! store of records, screen sessions over RFB, the agent and its client, the engines, PNG files,
//! and the operations both the command line and the MCP server call.

pub mod access;
pub mod agent_client;
pub mod agent_record;
pub mod agent_server;
pub mod agent_shell;
pub mod bench;
pub mod bench_screen;
pub mod clock;
pub mod engine;
pub mod guest_display;
pub mod png_file;
pub mod program;
pub mod screen;
pub mod screen_reader;
pub mod store;
pub mod tape;
pub mod twins;
pub mod twins_agent;
pub mod twins_details;
pub mod twins_do;
pub mod twins_film;
pub mod twins_install;
pub mod twins_motion;
pub mod twins_prepare;
pub mod twins_quiet;
pub mod twins_ready;
pub mod twins_record;
pub mod twins_refresh;
pub mod twins_sheet;
pub mod twins_tree;
pub mod twins_typed;
pub mod twins_vz;
pub mod vm_disk;
pub mod vm_store;
pub mod vz_control;
pub mod vz_engine;
pub mod vz_facts;
pub mod vz_guest;
pub mod vz_ready;
pub mod vz_runner;
