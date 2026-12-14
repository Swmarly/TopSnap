use crate::Result;
use std::{cell::Cell, mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub const PRESS: u32 = WM_APP + 2;
#[derive(Clone, Copy)]
struct Target {
    window: HWND,
    thread: u32,
    rect: RECT,
    zoomed: bool,
    dpi: u32,
}
#[derive(Clone, Copy)]
struct Drag {
    down: POINT,
    time: u32,
    target: Option<Target>,
    source_process: u32,
    detached: Option<Target>,
    started: bool,
    release: Option<(POINT, u32)>,
}
thread_local! {
    static HOST: Cell<HWND> = const { Cell::new(null_mut()) };
    static DRAG: Cell<Option<Drag>> = const { Cell::new(None) };
}
fn after(later: u32, earlier: u32) -> bool {
    later.wrapping_sub(earlier) < 0x80000000
}
fn top(point: POINT, rect: RECT) -> bool {
    point.y == rect.top && point.x > rect.left && point.x < rect.right - 1
}
fn eligible(drag: Drag, end: u32, final_rect: RECT, monitor: RECT, held: bool, dpi: u32) -> bool {
    let (Some(target), Some((point, time))) = (drag.target, drag.release) else {
        return false;
    };
    let original = target.rect;
    let translated = (original.left != final_rect.left && original.right != final_rect.right)
        || (original.top != final_rect.top && original.bottom != final_rect.bottom);
    let same_size = original.right - original.left == final_rect.right - final_rect.left
        && original.bottom - original.top == final_rect.bottom - final_rect.top;
    drag.started
        && !held
        && after(time, drag.time)
        && after(end, time)
        && top(point, monitor)
        && (point.x != drag.down.x || point.y != drag.down.y)
        && translated
        && (same_size || target.zoomed || (dpi != 0 && target.dpi != 0 && target.dpi != dpi))
}

unsafe extern "system" fn mouse(code: i32, message: usize, data: isize) -> isize {
    if code == 0 {
        let input = &*(data as *const MSLLHOOKSTRUCT);
        match message as u32 {
            WM_LBUTTONDOWN if input.flags & LLMHF_INJECTED == 0 => {
                DRAG.set(Some(Drag {
                    down: input.pt,
                    time: input.time,
                    target: None,
                    source_process: 0,
                    detached: None,
                    started: false,
                    release: None,
                }));
                PostMessageW(HOST.get(), PRESS, input.time as usize, 0);
            }
            WM_LBUTTONUP if input.flags & LLMHF_INJECTED == 0 => {
                if let Some(mut drag) = DRAG.get() {
                    drag.release = Some((input.pt, input.time));
                    DRAG.set(Some(drag));
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_MBUTTONDOWN => DRAG.set(None),
            _ => (),
        }
    }
    CallNextHookEx(null_mut(), code, message, data)
}
unsafe extern "system" fn keyboard(code: i32, message: usize, data: isize) -> isize {
    if code == 0 && matches!(message as u32, WM_KEYDOWN | WM_SYSKEYDOWN) && DRAG.get().is_some() {
        let key = (*(data as *const KBDLLHOOKSTRUCT)).vkCode as u16;
        if matches!(key, VK_ESCAPE | VK_RETURN | VK_TAB | VK_LWIN | VK_RWIN) {
            DRAG.set(None);
        }
    }
    CallNextHookEx(null_mut(), code, message, data)
}
unsafe fn hit_test(window: HWND, point: POINT) -> Option<usize> {
    if i16::try_from(point.x).is_err() || i16::try_from(point.y).is_err() {
        return None;
    }
    let packed = (point.x as u16 as u32) | ((point.y as u16 as u32) << 16);
    let mut hit = 0;
    if SendMessageTimeoutW(
        window,
        WM_NCHITTEST,
        0,
        packed as isize,
        SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
        30,
        &mut hit,
    ) == 0
    {
        return None;
    }
    Some(hit)
}
unsafe fn maximizable(window: HWND) -> bool {
    GetWindowLongW(window, GWL_STYLE) as u32 & (WS_MAXIMIZEBOX | WS_CHILD) == WS_MAXIMIZEBOX
}

unsafe fn snapshot(window: HWND) -> Option<Target> {
    let thread = GetWindowThreadProcessId(window, null_mut());
    let mut rect = RECT::default();
    if thread == 0 || !maximizable(window) || GetWindowRect(window, &mut rect) == 0 {
        return None;
    }
    Some(Target {
        window,
        thread,
        rect,
        zoomed: IsZoomed(window) != 0,
        dpi: windows_sys::Win32::UI::HiDpi::GetDpiForWindow(window),
    })
}
pub unsafe fn press(time: u32) {
    let Some(drag) = DRAG.get() else { return };
    if drag.time != time || drag.target.is_some() {
        return;
    }
    let window = GetAncestor(WindowFromPoint(drag.down), GA_ROOT);
    let hit = hit_test(window, drag.down);
    let target = if hit == Some(HTCAPTION as usize) {
        snapshot(window)
    } else {
        None
    };
    let mut source_process = 0;
    if hit == Some(HTCLIENT as usize) && maximizable(window) {
        GetWindowThreadProcessId(window, &mut source_process);
    }
    if let Some(mut current) = DRAG.get().filter(|current| current.time == time) {
        current.target = target;
        current.source_process = source_process;
        DRAG.set((target.is_some() || source_process != 0).then_some(current));
    }
}
unsafe extern "system" fn created(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    object: i32,
    child: i32,
    thread: u32,
    time: u32,
) {
    let Some(mut drag) = DRAG.get() else { return };
    if object != OBJID_WINDOW
        || child != 0
        || drag.source_process == 0
        || drag.started
        || !after(time, drag.time)
        || drag.release.is_some_and(|(_, up)| !after(up, time))
    {
        return;
    }
    let mut process = 0;
    if GetWindowThreadProcessId(window, &mut process) != thread || process != drag.source_process {
        return;
    }
    if let Some(target) = snapshot(window) {
        drag.detached = Some(target);
        DRAG.set(Some(drag));
    }
}
unsafe extern "system" fn movement(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    thread: u32,
    time: u32,
) {
    if object != 0 || child != 0 || window.is_null() {
        return;
    }
    let Some(mut drag) = DRAG.get() else { return };
    if !after(time, drag.time) {
        return;
    }
    if event == EVENT_SYSTEM_MOVESIZESTART && drag.target.is_none() && drag.source_process == 0 {
        press(drag.time);
        let Some(current) = DRAG.get() else { return };
        drag = current;
    }
    let Some(target) = drag.target.or(drag.detached) else {
        return;
    };
    if window != target.window || thread != target.thread {
        return;
    }
    if event == EVENT_SYSTEM_MOVESIZESTART {
        if drag.started || drag.release.is_some_and(|(_, up)| !after(up, time)) {
            DRAG.set(None);
            return;
        }
        drag.started = true;
        drag.target = Some(target);
        DRAG.set(Some(drag));
        return;
    }
    DRAG.set(None);
    finish(
        drag,
        time,
        GetForegroundWindow(),
        GetAsyncKeyState(VK_LBUTTON as i32) < 0,
    );
}

unsafe fn finish(drag: Drag, time: u32, foreground: HWND, held: bool) {
    let (Some((point, _)), Some(target)) = (drag.release, drag.target) else {
        return;
    };
    let window = target.window;
    let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONULL);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut rect = RECT::default();
    if monitor.is_null()
        || GetMonitorInfoW(monitor, &mut info) == 0
        || GetWindowRect(window, &mut rect) == 0
        || foreground != window
        || IsWindowVisible(window) == 0
        || IsZoomed(window) != 0
        || IsIconic(window) != 0
        || GetWindowThreadProcessId(window, null_mut()) != target.thread
        || MonitorFromWindow(window, MONITOR_DEFAULTTONULL) != monitor
    {
        return;
    }
    if eligible(
        drag,
        time,
        rect,
        info.rcMonitor,
        held,
        windows_sys::Win32::UI::HiDpi::GetDpiForWindow(window),
    ) && DRAG.get().is_none()
    {
        PostMessageW(window, WM_SYSCOMMAND, SC_MAXIMIZE as usize, 0);
    }
}
pub struct Hooks(HWINEVENTHOOK, HWINEVENTHOOK, HHOOK, HHOOK);
impl Hooks {
    pub unsafe fn install(host: HWND) -> Result<Self> {
        HOST.set(host);
        let module = GetModuleHandleW(null_mut());
        let hooks = Self(
            SetWinEventHook(
                EVENT_SYSTEM_MOVESIZESTART,
                EVENT_SYSTEM_MOVESIZEEND,
                null_mut(),
                Some(movement),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            ),
            SetWinEventHook(
                EVENT_OBJECT_CREATE,
                EVENT_OBJECT_CREATE,
                null_mut(),
                Some(created),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            ),
            SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0),
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0),
        );
        if hooks.0.is_null() || hooks.1.is_null() || hooks.2.is_null() || hooks.3.is_null() {
            return Err("Could not install input and move observers.");
        }
        Ok(hooks)
    }
}
impl Drop for Hooks {
    fn drop(&mut self) {
        unsafe {
            for hook in [self.0, self.1] {
                if !hook.is_null() {
                    UnhookWinEvent(hook);
                }
            }
            for hook in [self.2, self.3] {
                if !hook.is_null() {
                    UnhookWindowsHookEx(hook);
                }
            }
            DRAG.set(None);
            HOST.set(null_mut());
        }
    }
}

#[cfg(test)]
mod tests;
