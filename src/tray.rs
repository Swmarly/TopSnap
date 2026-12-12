use crate::{
    drag::{self, Hooks},
    report, settings, wide, Result,
};
use std::{
    cell::Cell,
    mem::size_of,
    os::windows::io::AsRawHandle,
    process::Child,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::INFINITE},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
const TRAY: u32 = WM_APP + 1;
const TOGGLE: u32 = WM_APP + 3;
thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static RESTART: Cell<u32> = const { Cell::new(0) };
}
unsafe fn glyph() -> HICON {
    let mut pixels = [0u32; 32 * 32];
    for row in 0..32usize {
        for column in 0..32usize {
            let center = column.abs_diff(15).min(column.abs_diff(16));
            let pixel = &mut pixels[(31 - row) * 32 + column];
            if center < 15 && (2..30).contains(&row) && center + row.abs_diff(16) < 26 {
                *pixel = if ENABLED.get() {
                    0xff0875cd
                } else {
                    0xff636a73
                };
                if (center < 11 && (6..9).contains(&row))
                    || ((11..20).contains(&row) && center <= row - 11)
                    || (center < 2 && (17..26).contains(&row))
                {
                    *pixel = 0xffffffff;
                }
            }
        }
    }
    CreateIcon(
        GetModuleHandleW(null()),
        32,
        32,
        1,
        32,
        [0u8; 128].as_ptr(),
        pixels.as_ptr().cast(),
    )
}
unsafe fn icon(window: HWND, action: u32) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: TRAY,
        hIcon: glyph(),
        ..Default::default()
    };
    let tip = wide(if ENABLED.get() {
        "TopSnap - enabled"
    } else {
        "TopSnap - disabled"
    });
    data.szTip[..tip.len()].copy_from_slice(&tip);
    let result = Shell_NotifyIconW(action, &data) != 0;
    DestroyIcon(data.hIcon);
    result
}
unsafe fn menu(window: HWND) {
    let menu = CreatePopupMenu();
    let mut point = POINT::default();
    GetCursorPos(&mut point);
    AppendMenuW(
        menu,
        MF_STRING,
        1,
        if ENABLED.get() {
            w!("Disable")
        } else {
            w!("Enable")
        },
    );
    AppendMenuW(
        menu,
        if settings::startup() {
            MF_CHECKED
        } else {
            MF_STRING
        },
        2,
        w!("Start with Windows"),
    );
    #[cfg(feature = "installed")]
    crate::updates::menu(menu);
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 3, w!("Exit"));
    SetForegroundWindow(window);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        0,
        window,
        null(),
    );
    DestroyMenu(menu);
    PostMessageW(window, WM_NULL, 0, 0);
    match choice {
        1 => {
            PostMessageW(window, TOGGLE, 0, 0);
        }
        2 => {
            if let Err(error) = settings::toggle_startup() {
                report(error)
            }
        }
        3 => {
            PostMessageW(window, WM_CLOSE, 0, 0);
        }
        #[cfg(feature = "installed")]
        4 => crate::updates::check(window, true),
        _ => (),
    }
}
unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    word: usize,
    param: isize,
) -> isize {
    match message {
        TRAY if matches!(param as u32, WM_RBUTTONUP | WM_LBUTTONUP) => menu(window),
        drag::PRESS => drag::press(word as u32),
        #[cfg(feature = "installed")]
        WM_TIMER if word == crate::updates::TIMER => crate::updates::check(window, false),
        WM_CLOSE => PostQuitMessage(0),
        WM_ENDSESSION if word != 0 => {
            let _ = settings::restore();
            PostQuitMessage(0);
        }
        notification if notification != 0 && notification == RESTART.get() => {
            if !icon(window, NIM_ADD) {
                PostQuitMessage(1);
            }
        }
        _ => return DefWindowProcW(window, message, word, param),
    }
    0
}
unsafe fn enable(window: HWND) -> Result<Hooks> {
    let hooks = Hooks::install(window)?;
    settings::enable()?;
    ENABLED.set(true);
    Ok(hooks)
}
unsafe fn pump(window: HWND, guard: &Child) -> Result<()> {
    let mut hooks = Some(enable(window)?);
    if !icon(window, NIM_ADD) {
        return Err("Cannot add TopSnap to the tray.");
    }
    #[cfg(feature = "installed")]
    crate::updates::start(window);
    let mut message = MSG::default();
    loop {
        if MsgWaitForMultipleObjectsEx(
            1,
            &guard.as_raw_handle(),
            INFINITE,
            QS_ALLINPUT,
            MWMO_INPUTAVAILABLE,
        ) != WAIT_OBJECT_0 + 1
        {
            return Err("TopSnap recovery process stopped. Exiting.");
        }
        while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
            match message.message {
                WM_QUIT => return Ok(()),
                TOGGLE if message.hwnd == window => {
                    if hooks.take().is_some() {
                        ENABLED.set(false);
                        settings::restore()?;
                    } else {
                        match enable(window) {
                            Ok(installed) => hooks = Some(installed),
                            Err(error) => report(error),
                        }
                    }
                    icon(window, NIM_MODIFY);
                }
                _ => {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
    }
}
pub unsafe fn run(guard: &Child) -> Result<()> {
    let class = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        hInstance: GetModuleHandleW(null()),
        lpszClassName: w!("TopSnap.Tray.v1"),
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 {
        return Err("Cannot register tray window.");
    }
    RESTART.set(RegisterWindowMessageW(w!("TaskbarCreated")));
    let window = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class.lpszClassName,
        w!("TopSnap"),
        WS_POPUP,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        class.hInstance,
        null(),
    );
    if window.is_null() {
        return Err("Cannot create tray window.");
    }
    let result = pump(window, guard);
    icon(window, NIM_DELETE);
    DestroyWindow(window);
    settings::restore().and(result)
}
