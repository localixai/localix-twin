//! localix-twin's core: the rules with no I/O (LS-CORE-1). Records and names, the RFB protocol as
//! a streaming state machine, keys and pointer input, frames and their scaling, style plans per
//! guest OS, the agent's protocol. Everything here is a value in, a value out.

pub mod access;
pub mod agent_wire;
pub mod bundle;
pub mod bundle_tart;
pub mod cadence;
pub mod camera;
pub mod camera_edit;
pub mod camera_path;
pub mod camera_shots;
pub mod camera_tape;
pub mod code;
pub mod desktop;
pub mod details;
pub mod display;
pub mod emulator_wire;
pub mod flicker;
pub mod frame;
pub mod geometry;
pub mod keys;
pub mod linux_image;
pub mod motion;
pub mod name;
pub mod pixels;
pub mod plan;
pub mod pointer;
pub mod prepare;
pub mod profile;
pub mod proto;
pub mod qcow2;
pub mod record;
pub mod render;
pub mod rfb_reader;
pub mod rfb_server;
pub mod rfb_wire;
pub mod screen_diff;
pub mod shell;
pub mod steps;
pub mod style_linux;
pub mod style_macos;
pub mod styling;
pub mod typed_area;
pub mod url;
pub mod video_wire;
