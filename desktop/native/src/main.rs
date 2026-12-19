#![windows_subsystem = "windows"]
#[path = "../../bench.rs"]
mod bench;
mod render;
use render::Renderer;
use std::{cell::RefCell, time::Instant};
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::*,
        Graphics::{
            Dwm::*,
            Gdi::{InvalidateRect, ValidateRect},
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
};
const TRAY: u32 = WM_APP + 1;
const SELECT: u32 = WM_APP + 2;
const QUIT: u32 = WM_APP + 3;
const CLOCK: u32 = WM_APP + 4;

struct State {
    renderer: Option<Renderer>,
    start: Instant,
    changed: f32,
    from: f32,
    active: usize,
    ready: bool,
    motion: bool,
    icon: HICON,
    bench: bool,
}
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}
fn state(f: impl FnOnce(&mut State)) {
    STATE.with(|s| {
        if let Some(data) = s.borrow_mut().as_mut() {
            f(data)
        }
    })
}
impl State {
    fn progress(&self, t: f32) -> f32 {
        if self.motion {
            ((t - self.changed) / 0.42).clamp(0., 1.)
        } else {
            1.
        }
    }
    fn lens(&self, t: f32) -> f32 {
        self.active as f32 + (self.from - self.active as f32) * (1. - self.progress(t)).powi(3)
    }
    unsafe fn paint(&mut self, hwnd: HWND) -> Result<()> {
        if self.renderer.is_none() {
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r)?;
            if r.right <= 0 || r.bottom <= 0 {
                return Ok(());
            }
            self.renderer = Some(Renderer::new(
                hwnd,
                r.right as u32,
                r.bottom as u32,
                GetDpiForWindow(hwnd) as f32,
            )?);
        }
        let t = self.start.elapsed().as_secs_f32();
        self.renderer.as_ref().unwrap().draw(
            if self.motion { t } else { 0. },
            self.active,
            self.lens(t),
            self.progress(t),
        )?;
        if !self.ready {
            self.ready = true;
            if self.bench {
                let raw = hwnd.0 as usize;
                bench::run(move |a| {
                    use bench::Action::*;
                    let (id, wp) = match a {
                        Tab(i) => (SELECT, i),
                        Minimize => (WM_SYSCOMMAND, SC_MINIMIZE as usize),
                        Restore => (WM_SYSCOMMAND, SC_RESTORE as usize),
                        Tray => (WM_CLOSE, 0),
                        Quit => (QUIT, 0),
                    };
                    let _ = PostMessageW(Some(HWND(raw as _)), id, WPARAM(wp), LPARAM(0));
                });
            }
        }
        Ok(())
    }
}
unsafe fn notify(hwnd: HWND, mode: NOTIFY_ICON_MESSAGE) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY,
        ..Default::default()
    };
    state(|s| data.hIcon = s.icon);
    for (dst, src) in data
        .szTip
        .iter_mut()
        .zip("Phoenix • Click to open, right-click to exit".encode_utf16())
    {
        *dst = src;
    }
    Shell_NotifyIconW(mode, &data).as_bool()
}
unsafe fn schedule(hwnd: HWND) {
    let _ = KillTimer(Some(hwnd), 1);
    if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
        state(|s| {
            if s.motion {
                SetTimer(
                    Some(hwnd),
                    1,
                    if s.start.elapsed().as_secs_f32() - s.changed < 0.42 {
                        16
                    } else {
                        33
                    },
                    None,
                );
            }
        });
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}
unsafe extern "system" fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_GETMINMAXINFO => {
            let scale = GetDpiForWindow(hwnd) as f32 / 96.;
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                x: (696. * scale) as i32,
                y: (509. * scale) as i32,
            };
        }
        WM_DPICHANGED => {
            let r = *(lp.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        WM_SIZE | WM_SHOWWINDOW => {
            state(|s| s.renderer = None);
            let _ = PostMessageW(Some(hwnd), CLOCK, WPARAM(0), LPARAM(0));
        }
        CLOCK => schedule(hwnd),
        WM_TIMER => {
            if wp.0 == 2 {
                let _ = KillTimer(Some(hwnd), 2);
                schedule(hwnd);
            } else if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_PAINT => {
            let _ = ValidateRect(Some(hwnd), None);
            if !IsIconic(hwnd).as_bool() && IsWindowVisible(hwnd).as_bool() {
                state(|s| {
                    if s.paint(hwnd).is_err() {
                        s.renderer = None;
                    }
                });
            }
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONUP => {
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let k = 96. / GetDpiForWindow(hwnd) as f32;
            let x = ((lp.0 as i16 as f32) - r.right as f32 / 2.) * k + 176.;
            let y = (r.bottom as f32 - ((lp.0 >> 16) as i16 as f32)) * k;
            if (0.0..352.).contains(&x) && (34.0..=92.).contains(&y) {
                let _ = PostMessageW(Some(hwnd), SELECT, WPARAM((x / 88.) as usize), LPARAM(0));
            }
        }
        WM_KEYDOWN => {
            state(|s| {
                let tab = match wp.0 {
                    49..=52 => wp.0 - 49,
                    37 => (s.active + 3) % 4,
                    39 | 9 => (s.active + 1) % 4,
                    _ => return,
                };
                let _ = PostMessageW(Some(hwnd), SELECT, WPARAM(tab), LPARAM(0));
            });
        }
        SELECT if wp.0 < 4 => {
            state(|s| {
                let t = s.start.elapsed().as_secs_f32();
                s.from = s.lens(t);
                s.active = wp.0;
                s.changed = t;
                if s.motion {
                    SetTimer(Some(hwnd), 1, 16, None);
                    SetTimer(Some(hwnd), 2, 440, None);
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
            });
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            state(|s| s.renderer = None);
            schedule(hwnd);
        }
        TRAY => match lp.0 as u32 {
            WM_LBUTTONUP => {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
                schedule(hwnd);
            }
            WM_RBUTTONUP => {
                let _ = DestroyWindow(hwnd);
            }
            _ => {}
        },
        QUIT => {
            let _ = DestroyWindow(hwnd);
        }
        WM_DESTROY => {
            notify(hwnd, NIM_DELETE);
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
fn main() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let icon = CreateIconFromResourceEx(
            &include_bytes!("../../src-tauri/icons/icon.ico")[22..],
            true,
            0x30000,
            32,
            32,
            LR_DEFAULTCOLOR,
        )
        .or_else(|_| LoadIconW(None, IDI_APPLICATION))?;
        let mut animations = 1i32;
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut animations as *mut i32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                renderer: None,
                start: Instant::now(),
                changed: -1.,
                from: 0.,
                active: 0,
                ready: false,
                motion: animations != 0,
                icon,
                bench: bench::enabled(),
            })
        });
        let class = w!("PhoenixDesktop");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(handle),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: icon,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let dpi = GetDpiForSystem();
        let mut r = RECT {
            right: (900 * dpi / 96) as i32,
            bottom: (560 * dpi / 96) as i32,
            ..Default::default()
        };
        AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), dpi)?;
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Phoenix"),
            WS_OVERLAPPEDWINDOW,
            (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&1i32 as *const i32).cast(),
            4,
        );
        if !notify(hwnd, NIM_ADD) {
            return Err(windows::core::Error::from_thread());
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        schedule(hwnd);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    Ok(())
}
