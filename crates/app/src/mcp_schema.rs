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
            "Record a twin somebody else runs, reached by its screen (vnc://[:password@]host:port) and optionally its agent.",
            json!({ "name": name(), "screen": s("vnc://[:password@]host:port"), "agent": s("tcp://host:port, unix:<path> or vsock:<port>"), "os": json!({ "type": "string", "enum": ["macos", "linux"] }) }),
            &["name", "screen"],
        ),
        tool(
            "twin_create",
            "Make a vz twin (a macOS VM of this Mac) from an image, another twin or a Tart VM folder: an instant copy-on-write clone.",
            create_props(),
            &["name", "from"],
        ),
        tool(
            "twin_up",
            "Start a twin through its engine; a suspended vz twin resumes where it was.",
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
            json!({ "name": name(), "x": n("x"), "y": n("y"), "button": json!({ "type": "string", "enum": ["left", "right", "middle"] }), "double": json!({ "type": "boolean" }), "space": space_prop() }),
            &["name", "x", "y"],
        ),
        tool(
            "twin_type",
            "Type text as a US keyboard does; \\n is Return, \\t is Tab.",
            json!({ "name": name(), "text": s("The text.") }),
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
            json!({ "name": name(), "x1": n("x1"), "y1": n("y1"), "x2": n("x2"), "y2": n("y2"), "space": space_prop() }),
            &["name", "x1", "y1", "x2", "y2"],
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
            "What the twin's agent may do on its screen (Accessibility, Screen Recording, Automation of System Events and Finder), read without a prompt: check before driving apps by script or capturing the screen from inside.",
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
    all
}

/// `twin_create`'s properties: the source and, optionally, the clone's size.
fn create_props() -> Value {
    json!({
        "name": name(),
        "from": s("an image name, a twin name, or a Tart VM folder"),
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
