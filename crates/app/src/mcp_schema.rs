//! The MCP tools' descriptions and input schemas (docs/CONTRACT.md T30): one tool per command,
//! its arguments the command's, named in camelCase.

use serde_json::{Value, json};

fn tool(name: &str, description: &str, props: Value, required: &[&str]) -> Value {
    json!({ "name": name, "description": description, "inputSchema": { "type": "object", "properties": props, "required": required } })
}

fn s(d: &str) -> Value {
    json!({ "type": "string", "description": d })
}
fn n(d: &str) -> Value {
    json!({ "type": "number", "description": d })
}
fn name() -> Value {
    s("The twin's name.")
}
fn space_prop() -> Value {
    json!({ "type": "string", "enum": ["shot", "screen"], "description": "Coordinates in the last full screenshot's pixels (shot, the default; screen pixels before any) or in screen pixels." })
}

/// The tools that make, start, stop, describe and remove twins.
fn lifecycle() -> Vec<Value> {
    vec![
        tool(
            "twin_list",
            "List every twin with its state and, for a machine of this Mac, its image, size, disk, address, process, uptime and whether its guest is up.",
            json!({}),
            &[],
        ),
        tool(
            "twin_show",
            "Everything known about one twin: state, whether its guest is up, image, processors, memory, display, disk, MAC and IP address, process, uptime, a saved state, screen and agent.",
            json!({ "name": name() }),
            &["name"],
        ),
        tool(
            "twin_rm",
            "Remove a twin: a vz twin is stopped and its clone deleted.",
            json!({ "name": name() }),
            &["name"],
        ),
        tool(
            "twin_images",
            "List the images twins are made from, with their size and display.",
            json!({}),
            &[],
        ),
        tool(
            "twin_attach",
            "Record a twin somebody else runs, reached by its screen (vnc://[:password@]host:port) and optionally its agent. Windows, or any system with a VNC server, is attached this way with no agent: the screen tools work on it, exec, put, get and style do not; how to set Windows up is at https://twin.localix.ai/docs/windows.",
            json!({ "name": name(), "screen": s("vnc://[:password@]host:port"), "agent": s("tcp://host:port, unix:<path> or vsock:<port>"), "os": json!({ "type": "string", "enum": ["macos", "linux"] }) }),
            &["name", "screen"],
        ),
        tool(
            "twin_create",
            "Make a vz twin (a VM of this Mac) of the OS you need: `os` alone picks the newest image of that OS (a Linux one, Ubuntu with an Xfce desktop, is made the first time, in about 45 seconds), or `from` names an image, another twin or a Tart VM folder. An instant copy-on-write clone; then twin_up with wait.",
            create_props(),
            &["name"],
        ),
        tool(
            "twin_up",
            "Start a twin through its engine; a suspended macOS or Android twin resumes where it was, and one that cannot be restored boots.",
            up_props(),
            &["name"],
        ),
        tool(
            "twin_down",
            "Stop a twin through its engine: shut it down, or suspend it to resume later, or pull the plug.",
            json!({ "name": name(), "how": json!({ "type": "string", "enum": ["stop", "suspend", "kill"] }) }),
            &["name"],
        ),
    ]
}

/// Every tool with its input schema.
#[must_use]
pub(crate) fn tools() -> Vec<Value> {
    let mut all = lifecycle();
    all.extend(vec![
        tool(
            "twin_screenshot",
            "See the twin's screen: a PNG, at most 1568 pixels on its longer side by default. Later clicks take coordinates in this image's pixels.",
            json!({ "name": name(), "scale": n("Fixed scale in (0, 1]; wins over max."), "max": n("The longer side at most this many pixels (1568)."), "region": s("x,y,w,h in the last full screenshot's pixels (screen pixels with space screen), cut before scaling; a region shot never becomes the click space."), "space": space_prop() }),
            &["name"],
        ),
        tool(
            "twin_click",
            "Click at a point of the last screenshot.",
            json!({ "name": name(), "x": n("x"), "y": n("y"), "button": json!({ "type": "string", "enum": ["left", "right", "middle"] }), "double": json!({ "type": "boolean" }), "glide": n("Glide the pointer there over this many ms first, eased, as a person moves it."), "space": space_prop() }),
            &["name", "x", "y"],
        ),
        tool(
            "twin_type",
            "Type text as a US keyboard does; \\n is Return, \\t is Tab.",
            json!({ "name": name(), "text": s("The text."), "cps": n("About this many characters a second (1 to 100), a person's rhythm; at once without.") }),
            &["name", "text"],
        ),
        tool(
            "twin_key",
            "Press a key or chord: return, escape, tab, space, delete, up, f5, cmd+t, cmd+shift+4, ctrl+c, alt+left.",
            json!({ "name": name(), "combo": s("The key or chord.") }),
            &["name", "combo"],
        ),
        tool(
            "twin_scroll",
            "Scroll dy notches down (negative: up) and dx right at a point.",
            json!({ "name": name(), "x": n("x"), "y": n("y"), "dy": n("Notches down."), "dx": n("Notches right."), "space": space_prop() }),
            &["name", "x", "y", "dy"],
        ),
        tool(
            "twin_drag",
            "Drag with the left button from one point to another.",
            json!({ "name": name(), "x1": n("x1"), "y1": n("y1"), "x2": n("x2"), "y2": n("y2"), "glide": n("Glide to the start, then carry the button to the end, each over this many ms."), "space": space_prop() }),
            &["name", "x1", "y1", "x2", "y2"],
        ),
        tool(
            "twin_move",
            "Move the pointer to a point without clicking; with glide, it travels there over that many ms, eased, from where it was.",
            json!({ "name": name(), "x": n("x"), "y": n("y"), "glide": n("Milliseconds the glide takes."), "space": space_prop() }),
            &["name", "x", "y"],
        ),
        tool(
            "twin_do",
            "Run several steps in one call, in order, stopping at the first failure. Each step is one of {move:[x,y]}, {click:[x,y],button?,double?}, {drag:[x1,y1,x2,y2]}, {scroll:[x,y,dy],dx?}, {type:\"text\",cps?}, {key:\"combo\"}, {wait:{idle?,timeout?}}, {pause:ms}, {screenshot:{max?,o?}}; move, click and drag take glide (ms); any may take space. The last screenshot step's image comes back.",
            json!({ "name": name(), "steps": json!({ "type": "array", "items": { "type": "object" } }) }),
            &["name", "steps"],
        ),
        tool(
            "twin_wait",
            "Wait until the screen has not changed for idle ms (500), at most timeout ms (10000).",
            json!({ "name": name(), "idle": n("Quiet milliseconds."), "timeout": n("Milliseconds at most.") }),
            &["name"],
        ),
        tool(
            "twin_exec",
            "Run a program inside the twin through its agent.",
            json!({ "name": name(), "argv": json!({ "type": "array", "items": { "type": "string" } }), "timeout": n("Milliseconds before it is killed."), "cwd": s("Working directory.") }),
            &["name", "argv"],
        ),
        tool(
            "twin_put",
            "Copy a host file, or a directory whole (modes, links and an app's signature kept), into the twin.",
            json!({ "name": name(), "local": s("Host path."), "remote": s("Twin path.") }),
            &["name", "local", "remote"],
        ),
        tool(
            "twin_get",
            "Copy a file, or a directory whole (modes, links and an app's signature kept), out of the twin.",
            json!({ "name": name(), "remote": s("Twin path."), "local": s("Host path.") }),
            &["name", "remote", "local"],
        ),
        tool(
            "twin_permissions",
            "What the twin's agent may do on its screen (Accessibility, Screen Recording, Automation of System Events and Finder, and for a twin of this Mac whether captures go without macOS's picker question), read without a prompt: check before driving apps by script or capturing the screen from inside.",
            json!({ "name": name() }),
            &["name"],
        ),
        tool(
            "twin_style",
            "Style a twin for clean screenshots: appearance, accent, wallpaper, dock, desktop icons, clock, packages, files, programs. With apply false, only show the plan.",
            json!({ "name": name(), "profile": json!({ "type": "object", "description": "A style profile (appearance, accent, wallpaper {color|path}, dock {autohide, size}, desktopIcons, menuBarClock, resolution {width, height} in points (the HiDPI mode wins), services the image turned off to turn back on ([\"spotlight\", …]), packages, files, run)." }), "os": json!({ "type": "string", "enum": ["macos", "linux"] }), "apply": json!({ "type": "boolean", "description": "Run the steps (default true when name is given)." }) }),
            &["name", "profile"],
        ),
    ]);
    all.extend(record_tools());
    all
}

/// The recording tools (T49, T51, T52).
fn record_tools() -> Vec<Value> {
    let flag = |d: &str| json!({ "type": "boolean", "description": d });
    let zoom = json!({ "type": "number", "description": "How close the live camera comes in, 1 to 4 (1.8)." });
    let aspect = json!({ "type": "string", "enum": ["source", "16:9", "9:16", "1:1"], "description": "The film's shape (source)." });
    let codec = json!({ "type": "string", "enum": ["h264", "hevc"] });
    vec![
        tool(
            "twin_record_start",
            "Record the twin's screen as video into a new file in a folder on this Mac; the file grows as it records and plays even if cut off. What twin does on the screen meanwhile is kept beside it. With camera (or zoom, aspect), stopping also films it through a live camera that comes in where something is done. Returns once the first bytes are written.",
            json!({ "name": name(), "to": s("the folder on this Mac"), "fps": n("Frames a second at most, 1 to 120 (60)."), "cursor": flag("Draw the cursor (true; a macOS twin, as other screens carry no pointer)."), "clicks": flag("Draw a ring where a button goes down (false; a macOS twin)."), "codec": codec, "camera": flag("Also film it through the live camera when it stops (false)."), "zoom": zoom, "aspect": aspect }),
            &["name", "to"],
        ),
        tool(
            "twin_record_stop",
            "End the twin's recording; answers once the file is whole, with its path, bytes, ms, frames, the acts file and, when asked for, the live camera's film.",
            json!({ "name": name() }),
            &["name"],
        ),
        tool(
            "twin_record_status",
            "Whether the twin is recording, into which file, how many bytes so far.",
            json!({ "name": name() }),
            &["name"],
        ),
        tool(
            "twin_record_camera",
            "Film a recording twin made again through the live camera, into <name>-camera.mp4 beside it (or out): in close where something was done, on the line while text is typed, after the pointer, out once quiet. Dead time (nothing done, the screen still) is cut to a breath. A preset or any zoom and shape, the whole recording or a part, as often as wanted; the recording stays as it is.",
            json!({ "path": s("the recording's file on this Mac"), "preset": json!({ "type": "string", "enum": ["short", "demo", "square", "screen"], "description": "short: 9:16 at 2.2 for Shorts and Reels; demo: 16:9 at 1.8; square: 1:1 at 2.0; screen: the screen's shape at 1.8. zoom and aspect override it." }), "zoom": zoom, "aspect": aspect, "from": n("Film from this ms of the recording (0)."), "to": n("Film up to this ms of the recording (its end)."), "out": s("the film's file (<name>-camera.mp4 beside the recording)"), "keepPauses": flag("Keep the dead time, where nothing is done and the screen stands still, instead of cutting it to a breath (false)."), "codec": codec }),
            &["path"],
        ),
        tool(
            "twin_record_sheet",
            "A contact sheet of a video: frames spread evenly over it in one PNG, shown here and written beside it (or out), with the time of each. Use it to check a recording or a film without playing it.",
            json!({ "path": s("the video's file on this Mac"), "count": n("Frames, 1 to 48 (12)."), "width": n("Each frame's width in pixels, 120 to 960 (320)."), "out": s("the PNG's file (<name>-sheet.png beside the video)") }),
            &["path"],
        ),
    ]
}

/// `twin_create`'s properties: the source and, optionally, the clone's size.
fn create_props() -> Value {
    json!({
        "name": name(),
        "os": json!({ "type": "string", "enum": ["macos", "linux", "android", "ios"], "description": "the guest OS; the newest image of it (for android, the newest Android Virtual Device; for ios, a new iPhone simulator) when `from` is left out (give one of the two)" }),
        "from": s("an image name, a twin name, or a Tart VM folder; for android an Android Virtual Device, for ios a device type such as iPhone 17; the OS's newest when left out"),
        "cpus": json!({ "type": "integer", "minimum": 2, "description": "processors; the source's when left out" }),
        "memoryMib": json!({ "type": "integer", "minimum": 2048, "description": "memory in MiB; the source's when left out" }),
        "display": s("the display in pixels, <width>x<height>[@ppi] (254 ppi by default), e.g. 3024x1964 for 1512x982 points at 2x; the source's when left out")
    })
}

/// `twin_up`'s properties.
fn up_props() -> Value {
    json!({
        "name": name(),
        "fresh": json!({ "type": "boolean", "description": "boot afresh, discarding a saved state" }),
        "wait": json!({ "type": "boolean", "description": "answer once the guest's agent runs commands (about 20 s from a cold boot), not as soon as the machine starts" })
    })
}
