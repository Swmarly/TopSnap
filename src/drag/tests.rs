use super::*;
use std::ptr::null;
use windows_sys::core::w;
use windows_sys::Win32::UI::HiDpi::*;

unsafe extern "system" fn custom(window: HWND, message: u32, word: usize, param: isize) -> isize {
    if message == WM_NCHITTEST {
        return match param as i16 {
            -80 => HTCAPTION,
            -70 => HTTOP,
            -60 => HTMAXBUTTON,
            _ => HTCLIENT,
        } as isize;
    }
    DefWindowProcW(window, message, word, param)
}
#[test]
fn custom_title_bar_and_tab_region() {
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(custom),
            hInstance: GetModuleHandleW(null_mut()),
            lpszClassName: w!("TopSnap.Test.Caption"),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&class), 0);
        let window = CreateWindowExW(
            0,
            class.lpszClassName,
            w!("Test"),
            WS_OVERLAPPEDWINDOW,
            -100,
            0,
            500,
            400,
            null_mut(),
            null_mut(),
            class.hInstance,
            null(),
        );
        assert!(!window.is_null());
        for position in [-80, -70, -60, -50] {
            let point = POINT { x: position, y: 10 };
            assert_eq!(
                hit_test(window, point) == Some(HTCAPTION as usize),
                position == -80
            );
            DRAG.set(Some(Drag {
                down: point,
                time: 42,
                inspected: false,
                target: None,
                source_process: 0,
                detached: None,
                started: false,
                release: None,
            }));
            inspect_press(window, point, 42);
            let tracked = DRAG.replace(None);
            if matches!(position, -80 | -50) {
                let tracked = tracked.expect("caption and client presses should remain trackable");
                assert!(tracked.inspected);
                assert_eq!(tracked.target.unwrap().window, window);
                assert_ne!(tracked.source_process, 0);
            } else {
                assert!(
                    tracked.is_none(),
                    "resize borders and caption buttons should cancel drag tracking"
                );
            }
        }
        DestroyWindow(window);
        UnregisterClassW(class.lpszClassName, class.hInstance);
    }
}

const SCREEN: RECT = RECT {
    left: -1920,
    top: -240,
    right: 0,
    bottom: 840,
};

#[test]
fn native_maximize_command_only_on_release() {
    unsafe {
        let window = CreateWindowExW(
            0,
            w!("STATIC"),
            w!("TopSnap release test"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            50,
            30,
            500,
            300,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!window.is_null());
        let mut rect = RECT::default();
        assert_ne!(GetWindowRect(window, &mut rect), 0);
        rect.top += 200;
        rect.bottom += 200;
        let mut drag = sample();
        drag.target = Some(Target {
            window,
            thread: GetWindowThreadProcessId(window, null_mut()),
            rect,
            zoomed: false,
            dpi: GetDpiForWindow(window),
            monitor_dpi: monitor_dpi(window),
        });
        drag.release = Some((POINT { x: 200, y: 0 }, 22));
        let mut message = MSG::default();
        finish(drag, 23, window, true);
        finish(drag, 23, null_mut(), false);
        finish(
            Drag {
                release: None,
                ..drag
            },
            23,
            window,
            false,
        );
        finish(
            Drag {
                release: Some((POINT { x: 200, y: 1 }, 22)),
                ..drag
            },
            23,
            window,
            false,
        );
        assert_eq!(
            PeekMessageW(
                &mut message,
                window,
                WM_SYSCOMMAND,
                WM_SYSCOMMAND,
                PM_REMOVE
            ),
            0
        );
        finish(drag, 23, window, false);
        assert_ne!(
            PeekMessageW(
                &mut message,
                window,
                WM_SYSCOMMAND,
                WM_SYSCOMMAND,
                PM_REMOVE
            ),
            0
        );
        assert_eq!(message.wParam, SC_MAXIMIZE as usize);

        // Client-area initiated native drag (e.g. winit/egui/Tauri/WPF/Qt custom titlebars)
        let mut process = 0;
        let thread = GetWindowThreadProcessId(window, &mut process);
        let client_drag = Drag {
            inspected: true,
            target: Some(Target {
                window,
                thread,
                rect,
                zoomed: false,
                dpi: GetDpiForWindow(window),
                monitor_dpi: monitor_dpi(window),
            }),
            started: false,
            source_process: process,
            ..drag
        };
        DRAG.set(Some(client_drag));
        movement(
            null_mut(),
            EVENT_SYSTEM_MOVESIZESTART,
            window,
            0,
            0,
            thread,
            21,
        );
        let tracked = DRAG.replace(None).unwrap();
        assert!(tracked.started);
        assert_eq!(tracked.target.unwrap().window, window);
        finish(tracked, 23, window, false);
        assert_ne!(
            PeekMessageW(
                &mut message,
                window,
                WM_SYSCOMMAND,
                WM_SYSCOMMAND,
                PM_REMOVE
            ),
            0
        );
        assert_eq!(message.wParam, SC_MAXIMIZE as usize);

        // Detached newly created frame during a client-area drag (e.g. browser/IDE tab tear-off)
        let other = CreateWindowExW(
            0,
            w!("STATIC"),
            w!("TopSnap source window"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            400,
            200,
            500,
            300,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!other.is_null());
        let detached_drag = Drag {
            inspected: true,
            target: snapshot(other),
            started: false,
            source_process: process,
            ..drag
        };
        DRAG.set(Some(detached_drag));
        created(null_mut(), EVENT_OBJECT_CREATE, window, 0, 0, thread, 21);
        assert_eq!(DRAG.get().unwrap().detached.unwrap().window, window);
        movement(
            null_mut(),
            EVENT_SYSTEM_MOVESIZESTART,
            window,
            0,
            0,
            thread,
            21,
        );
        let tracked = DRAG.replace(None).unwrap();
        assert!(tracked.started);
        assert_eq!(tracked.target.unwrap().window, window);
        assert_ne!(
            SetWindowPos(
                window,
                null_mut(),
                50,
                60,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE
            ),
            0
        );
        finish(tracked, 23, window, false);
        assert_ne!(
            PeekMessageW(
                &mut message,
                window,
                WM_SYSCOMMAND,
                WM_SYSCOMMAND,
                PM_REMOVE
            ),
            0
        );
        assert_eq!(message.wParam, SC_MAXIMIZE as usize);

        // Pooled/unseen window entering MOVESIZESTART without prior EVENT_OBJECT_CREATE
        let pooled_drag = Drag {
            inspected: true,
            target: snapshot(other),
            detached: None,
            started: false,
            source_process: process,
            ..drag
        };
        DRAG.set(Some(pooled_drag));
        movement(
            null_mut(),
            EVENT_SYSTEM_MOVESIZESTART,
            window,
            0,
            0,
            thread,
            21,
        );
        let tracked = DRAG.replace(None).unwrap();
        assert!(tracked.started);
        assert_eq!(tracked.target.unwrap().window, window);
        assert_ne!(
            SetWindowPos(
                window,
                null_mut(),
                50,
                30,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE
            ),
            0
        );
        finish(tracked, 23, window, false);
        assert_ne!(
            PeekMessageW(
                &mut message,
                window,
                WM_SYSCOMMAND,
                WM_SYSCOMMAND,
                PM_REMOVE
            ),
            0
        );
        assert_eq!(message.wParam, SC_MAXIMIZE as usize);

        // Custom SetWindowPos drag loop (no EVENT_SYSTEM_MOVESIZESTART/END)
        let mut before_custom = RECT::default();
        assert_ne!(GetWindowRect(window, &mut before_custom), 0);
        let custom_drag = Drag {
            down: POINT { x: 200, y: 230 },
            time: 20,
            inspected: true,
            target: Some(Target {
                window,
                thread,
                rect: RECT {
                    left: before_custom.left,
                    top: before_custom.top + 200,
                    right: before_custom.right,
                    bottom: before_custom.bottom + 200,
                },
                zoomed: false,
                dpi: GetDpiForWindow(window),
                monitor_dpi: monitor_dpi(window),
            }),
            source_process: process,
            detached: None,
            started: false,
            release: Some((POINT { x: 200, y: 0 }, 22)),
        };
        DRAG.set(Some(custom_drag));
        finish_with_mode(
            Drag {
                started: true,
                ..custom_drag
            },
            22,
            window,
            false,
            Some(false),
        );
        assert!(DRAG.get().is_none());
        assert_ne!(
            PeekMessageW(
                &mut message,
                window,
                WM_SYSCOMMAND,
                WM_SYSCOMMAND,
                PM_REMOVE
            ),
            0
        );
        assert_eq!(message.wParam, SC_MAXIMIZE as usize);

        // Custom SetWindowPos drag rejected when window did not move or moved opposite direction
        let opposite_drag = Drag {
            down: POINT { x: 200, y: 230 },
            target: Some(Target {
                window,
                thread,
                rect: RECT {
                    left: before_custom.left,
                    top: before_custom.top - 50,
                    right: before_custom.right,
                    bottom: before_custom.bottom - 50,
                },
                zoomed: false,
                dpi: GetDpiForWindow(window),
                monitor_dpi: monitor_dpi(window),
            }),
            ..custom_drag
        };
        DRAG.set(Some(opposite_drag));
        finish_with_mode(
            Drag {
                started: true,
                ..opposite_drag
            },
            22,
            window,
            false,
            Some(false),
        );
        DRAG.set(None);
        assert_eq!(
            PeekMessageW(
                &mut message,
                window,
                WM_SYSCOMMAND,
                WM_SYSCOMMAND,
                PM_REMOVE
            ),
            0
        );

        DestroyWindow(other);
        DestroyWindow(window);
    }
}
const FINAL: RECT = RECT {
    left: -1020,
    top: -253,
    right: -420,
    bottom: 147,
};
fn sample() -> Drag {
    Drag {
        down: POINT { x: 90, y: 100 },
        time: 20,
        inspected: true,
        started: true,
        source_process: 0,
        detached: None,
        release: Some((POINT { x: -1000, y: -240 }, 22)),
        target: Some(Target {
            window: null_mut(),
            thread: 1,
            rect: RECT {
                left: 70,
                top: 87,
                right: 670,
                bottom: 487,
            },
            zoomed: false,
            dpi: 96,
            monitor_dpi: 96,
        }),
    }
}
#[test]
fn fast_release_and_clock_wrap() {
    let mut drag = sample();
    assert!(eligible(drag, 22, FINAL, SCREEN, false, 96, 96));
    assert!(!eligible(drag, 21, FINAL, SCREEN, false, 96, 96));
    drag.time = u32::MAX - 1;
    assert!(eligible(drag, 23, FINAL, SCREEN, false, 96, 96));
}
#[test]
fn clicks_held_and_cancelled() {
    let mut drag = sample();
    assert!(!eligible(drag, 23, FINAL, SCREEN, true, 96, 96));
    assert!(!eligible(
        drag,
        23,
        drag.target.unwrap().rect,
        SCREEN,
        false,
        96,
        96
    ));
    drag.started = false;
    assert!(!eligible(drag, 23, FINAL, SCREEN, false, 96, 96));
    drag.started = true;
    drag.release = None;
    assert!(!eligible(drag, 23, FINAL, SCREEN, false, 96, 96));
    DRAG.set(Some(drag));
    let key = KBDLLHOOKSTRUCT {
        vkCode: VK_ESCAPE as u32,
        ..Default::default()
    };
    unsafe {
        keyboard(0, WM_KEYDOWN as usize, (&raw const key) as isize);
    }
    assert!(DRAG.get().is_none());
}
#[test]
fn resize_or_client_origin() {
    let mut drag = sample();
    let original = drag.target.unwrap().rect;
    for rect in [
        RECT {
            top: -240,
            ..original
        },
        RECT {
            left: 0,
            bottom: 650,
            ..original
        },
        RECT {
            top: -240,
            right: 790,
            ..original
        },
    ] {
        assert!(!eligible(drag, 23, rect, SCREEN, false, 96, 96));
    }
    drag.target = None;
    assert!(!eligible(drag, 23, FINAL, SCREEN, false, 96, 96));
}
#[test]
fn dpi_transition_and_native_restore() {
    let mut drag = sample();
    let scaled = RECT {
        right: -120,
        bottom: 347,
        ..FINAL
    };
    assert!(!eligible(drag, 23, scaled, SCREEN, false, 96, 96));
    assert!(eligible(drag, 23, scaled, SCREEN, false, 144, 96));
    assert!(eligible(drag, 23, scaled, SCREEN, false, 96, 120));
    drag.target.as_mut().unwrap().zoomed = true;
    assert!(eligible(drag, 23, scaled, SCREEN, false, 96, 96));
}
#[test]
fn hit_classification_and_overhang() {
    assert!(!disallowed_hit(HTCAPTION as usize));
    assert!(!disallowed_hit(HTCLIENT as usize));
    assert!(!disallowed_hit(HTBORDER as usize));
    assert!(disallowed_hit(HTTOP as usize));
    assert!(disallowed_hit(HTLEFT as usize));
    assert!(disallowed_hit(HTBOTTOMRIGHT as usize));
    assert!(disallowed_hit(HTMAXBUTTON as usize));
    assert!(disallowed_hit(HTCLOSE as usize));

    let right_monitor = RECT {
        left: 2560,
        top: 0,
        right: 5120,
        bottom: 1440,
    };
    let overhanging = RECT {
        left: 1500,
        top: 0,
        right: 3000,
        bottom: 800,
    };
    assert!(intersects(overhanging, right_monitor));
    assert!(!intersects(
        RECT {
            left: 100,
            top: 0,
            right: 1500,
            bottom: 800,
        },
        right_monitor
    ));
    assert_eq!(clamp_to_work(overhanging, right_monitor), (2560, 0));
}
#[test]
fn boundaries() {
    for (horizontal, vertical) in [
        (-1920, -240),
        (-1, -240),
        (0, -240),
        (-500, -239),
        (-500, -241),
        (-1920, 0),
        (-1, 0),
    ] {
        assert!(!top(
            POINT {
                x: horizontal,
                y: vertical
            },
            SCREEN
        ));
    }
    assert!(top(POINT { x: -1919, y: -240 }, SCREEN));
}
unsafe extern "system" fn collect(
    monitor: HMONITOR,
    _: HDC,
    rect: *mut RECT,
    context: isize,
) -> i32 {
    let monitors = &mut *(context as *mut Vec<(HMONITOR, RECT)>);
    monitors.push((monitor, *rect));
    1
}
#[test]
fn connected_monitors() {
    unsafe {
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut screens: Vec<(HMONITOR, RECT)> = Vec::new();
        assert_ne!(
            EnumDisplayMonitors(
                null_mut(),
                std::ptr::null(),
                Some(collect),
                (&raw mut screens) as isize
            ),
            0
        );
        assert!(!screens.is_empty());
        for (monitor, rect) in screens {
            let mut horizontal = 0;
            let mut vertical = 0;
            assert_eq!(
                GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut horizontal, &mut vertical),
                0
            );
            println!(
                "({}, {}) to ({}, {}), {} dpi",
                rect.left, rect.top, rect.right, rect.bottom, horizontal
            );
            let point = POINT {
                x: (rect.left + rect.right) / 2,
                y: rect.top,
            };
            assert_eq!(MonitorFromPoint(point, MONITOR_DEFAULTTONULL), monitor);
            assert!(top(point, rect));
            assert!(!top(
                POINT {
                    y: point.y + 1,
                    ..point
                },
                rect
            ));
        }
        SetThreadDpiAwarenessContext(previous);
    }
}
