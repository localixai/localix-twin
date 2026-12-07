//! The desktop of a Windows guest through user32 and kernel32. Every `unsafe` block is one call
//! on handles and buffers this module owns for the call's length.

use super::Seen;
use crate::VzError;
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_READOBJECTS, GetUserObjectInformationW, OpenInputDesktop, UOI_NAME,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_SYSTEM_DESKTOPSWITCH, EnumWindows, FindWindowW,
    GetClassNameW, GetMessageW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    KillTimer, MSG, PostThreadMessageW, SetTimer, WINEVENT_OUTOFCONTEXT, WM_APP, WM_TIMER,
};

/// The class of the system's dialog boxes (message boxes, prompts, property sheets).
const DIALOG_CLASS: &str = "#32770";
/// `OBJID_WINDOW`: an event about a window itself, not a part of it.
const OBJID_WINDOW: i32 = 0;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn text(buf: &[u16], n: usize) -> String {
    String::from_utf16_lossy(buf.get(..n).unwrap_or_default())
}

/// Whether the desktop taking input is the user's own, `Default`.
fn session() -> bool {
    // SAFETY: no pointers; a null result is checked before use.
    let desk = unsafe { OpenInputDesktop(0, 0, DESKTOP_READOBJECTS) };
    if desk.is_null() {
        return false;
    }
    let mut name = [0u16; 64];
    let mut needed = 0u32;
    let size = u32::try_from(size_of_val(&name)).unwrap_or(0);
    // SAFETY: `name` is writable for `size` bytes; `desk` is the handle just opened.
    let ok = unsafe {
        GetUserObjectInformationW(
            desk,
            UOI_NAME,
            name.as_mut_ptr().cast(),
            size,
            &raw mut needed,
        )
    };
    // SAFETY: `desk` was opened above and is closed once.
    unsafe { CloseDesktop(desk) };
    let len = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    ok != 0 && text(&name, len) == "Default"
}

fn taskbar() -> bool {
    let class = wide("Shell_TrayWnd");
    // SAFETY: `class` is a NUL-terminated UTF-16 string alive for the call.
    let w = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    // SAFETY: `w` is checked; IsWindowVisible takes any window handle.
    !w.is_null() && unsafe { IsWindowVisible(w) } != 0
}

unsafe extern "system" fn collect(w: HWND, into: LPARAM) -> i32 {
    // SAFETY: `into` is the `Vec` `windows` passed to EnumWindows, alive while it runs.
    let all = unsafe { &mut *(into as *mut Vec<HWND>) };
    all.push(w);
    1
}

fn class_of(w: HWND) -> String {
    let mut buf = [0u16; 64];
    // SAFETY: `buf` is writable for its length in characters.
    let n = unsafe { GetClassNameW(w, buf.as_mut_ptr(), 64) };
    text(&buf, usize::try_from(n).unwrap_or(0))
}

fn title_of(w: HWND) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: `buf` is writable for its length in characters.
    let n = unsafe { GetWindowTextW(w, buf.as_mut_ptr(), 256) };
    text(&buf, usize::try_from(n).unwrap_or(0))
}

/// The file name of the program that owns `w`.
fn owner_of(w: HWND) -> String {
    let mut pid = 0u32;
    // SAFETY: `pid` is writable.
    unsafe { GetWindowThreadProcessId(w, &raw mut pid) };
    // SAFETY: no pointers; a null result is checked.
    let p = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if p.is_null() {
        return format!("process {pid}");
    }
    let mut buf = [0u16; 512];
    let mut len = 512u32;
    // SAFETY: `buf` is writable for `len` characters; `p` is the handle just opened.
    let ok = unsafe {
        QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &raw mut len)
    };
    // SAFETY: `p` was opened above and is closed once.
    unsafe { CloseHandle(p) };
    let path = text(&buf, usize::try_from(len).unwrap_or(0));
    if ok == 0 {
        return format!("process {pid}");
    }
    path.rsplit('\\').next().unwrap_or_default().to_owned()
}

fn dialogs() -> Vec<(String, String)> {
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: `collect` only pushes into `all`, which outlives the call.
    unsafe { EnumWindows(Some(collect), (&raw mut all) as LPARAM) };
    all.into_iter()
        // SAFETY: IsWindowVisible takes any window handle, a stale one included.
        .filter(|w| unsafe { IsWindowVisible(*w) } != 0 && class_of(*w) == DIALOG_CLASS)
        .map(|w| (title_of(w), owner_of(w)))
        .collect()
}

pub(super) fn seen() -> Seen {
    // SAFETY: a documented constant context; the thread's previous one is not needed again.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    Seen {
        session: session(),
        desktop: taskbar(),
        dialogs: dialogs(),
        // SAFETY: no arguments.
        dpi: unsafe { GetDpiForSystem() },
    }
}

/// Wakes the waiting thread's message loop on an event about a window.
unsafe extern "system" fn woke(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if object == OBJID_WINDOW {
        // SAFETY: out-of-context hooks call back on the thread that set them, the waiting one.
        unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_APP, 0, 0) };
    }
}

pub(super) fn wait(until: &dyn Fn(&Seen) -> bool, within: Duration) -> Result<Seen, VzError> {
    let mut last = seen();
    if until(&last) || within.is_zero() {
        return Ok(last);
    }
    let hook = |from, to| {
        // SAFETY: `woke` lives for the program; out of context, so no module is named.
        unsafe {
            SetWinEventHook(
                from,
                to,
                std::ptr::null_mut(),
                Some(woke),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        }
    };
    let hooks = [
        hook(EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_DESKTOPSWITCH),
        hook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
    ];
    let ms = u32::try_from(within.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: a thread timer with no window and no callback: WM_TIMER comes to this queue.
    let timer = unsafe { SetTimer(std::ptr::null_mut(), 0, ms, None) };
    let heard = !hooks.iter().any(|h| h.is_null()) && timer != 0;
    // SAFETY: MSG is plain data; all zero is a valid value before GetMessageW fills it.
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: `msg` is writable; no window filter.
    while heard && unsafe { GetMessageW(&raw mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        last = seen();
        if until(&last) || msg.message == WM_TIMER {
            break;
        }
    }
    // SAFETY: the timer and hooks were made above on this thread and end once.
    unsafe { KillTimer(std::ptr::null_mut(), timer) };
    for h in hooks.into_iter().filter(|h| !h.is_null()) {
        // SAFETY: as above.
        unsafe { UnhookWinEvent(h) };
    }
    if heard {
        Ok(last)
    } else {
        Err(VzError::new("cannot hear the desktop's events"))
    }
}
