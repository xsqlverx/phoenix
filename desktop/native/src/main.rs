#![windows_subsystem = "windows"]
#[path = "../../bench.rs"]
mod bench;
mod link;
mod planner;
mod semester;
mod materials;
use planner::{Action, Calendar};
mod render;
mod store;
use render::Renderer;
use std::{cell::RefCell, time::Instant};
use store::Study;
use windows::Win32::System::Threading::CreateMutexW;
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
const PLAN: u32 = WM_APP + 5;

struct State {
    renderer: Option<Renderer>,
    start: Instant,
    data: Study,
    calendar: Calendar,
    modal: bool,
    relayout: bool,
    system_motion: bool,
    last_input: f32,
    last_draw: f32,
    phase: f32,
    settled: bool,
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
    unsafe fn navigate(&mut self, hwnd: HWND, tab: usize) {
        let t = self.start.elapsed().as_secs_f32();
        self.from = self.lens(t);
        self.active = tab;
        self.calendar.reset();
        self.relayout = true;
        self.changed = t;
        if self.motion {
            SetTimer(Some(hwnd), 1, 16, None);
            SetTimer(Some(hwnd), 2, 440, None);
        }
    }
    fn animation(&self) -> f32 {
        if self.motion {
            ((self.start.elapsed().as_secs_f32() - self.calendar.changed) / 0.28).clamp(0., 1.)
        } else {
            1.
        }
    }
    unsafe fn arrange(&mut self, hwnd: HWND) {
        let mut r = RECT::default();
        if self.active <= 1 && GetClientRect(hwnd, &mut r).is_ok() {
            let scale = 96. / GetDpiForWindow(hwnd) as f32;
            let (w,h)=(r.right as f32 * scale, r.bottom as f32 * scale);
            if self.active == 0 {
                self.calendar.home(w,h,&self.data);
            } else {
                self.calendar.layout(w,h,&self.data);
            }
            if let Some(renderer) = &self.renderer {
                renderer.clear_labels();
            }
            self.relayout = false;
        }
    }
    unsafe fn paint(&mut self, hwnd: HWND) -> Result<()> {
        if self.relayout || self.renderer.is_none() {
            self.arrange(hwnd);
        }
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
                &self.data,
                None,
            )?);
        }
        let t = self.start.elapsed().as_secs_f32();
        let age = t - self.last_input;
        // Ease to rest after eight seconds. Bound the first step on restore.
        let rate = ((10. - age) * 0.5).clamp(0., 1.);
        if self.motion {
            self.phase += (t - self.last_draw).min(0.08) * rate;
        }
        self.last_draw = t;
        if age >= 10. && !self.settled {
            let _ = KillTimer(Some(hwnd), 1);
            self.settled = true;
        }
        self.renderer.as_ref().unwrap().draw(
            self.phase,
            self.active,
            self.lens(t),
            self.progress(t),
            &self.calendar,
            self.animation(),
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
unsafe fn wake(hwnd: HWND) {
    state(|s| {
        s.last_input = s.start.elapsed().as_secs_f32();
        if s.settled && s.motion {
            s.settled = false;
            SetTimer(Some(hwnd), 1, 33, None);
        }
    });
}
unsafe fn schedule(hwnd: HWND) {
    let _ = KillTimer(Some(hwnd), 3);
    let _ = KillTimer(Some(hwnd), 1);
    if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
        state(|s| {
            s.settled = false;
            s.last_input = s.start.elapsed().as_secs_f32();
            let until_minute = 60000 - (chrono::Local::now().timestamp_millis() % 60000) as u32;
            SetTimer(Some(hwnd), 3, until_minute + 15, None);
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
// A modal dialog pumps window messages. Release the State borrow first.
unsafe fn confirm_change(hwnd: HWND, deleting: bool) -> bool {
    let mut prompt = false;
    let mut blocked = false;
    state(|s| {
        blocked = s.modal;
        if !blocked && (deleting || s.calendar.dirty()) {
            prompt = true;
            s.modal = true;
        }
    });
    if !prompt { return !blocked }
    let message = if deleting {
        w!("Delete this session from this PC and discard any edits? The phone copy will stay and will no longer sync to this PC.")
    } else {
        w!("Discard your unsaved changes? Choose No to keep editing.")
    };
    let answer = MessageBoxW(Some(hwnd), message, w!("Phoenix"), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2);
    state(|s| s.modal = false);
    answer == IDYES
}

unsafe fn interact(hwnd: HWND, action: Action) {
    if action == Action::None {
        return;
    }
    wake(hwnd);
    if matches!(action, Action::Cancel | Action::Add | Action::Edit(_) | Action::Settings |
        Action::CoursePage(_) | Action::Delete) && !confirm_change(hwnd, action == Action::Delete) {
        return;
    }
    let mut copy = None;
    if matches!(action, Action::Export | Action::Import | Action::Rotate) {
        state(|s| {
            if !s.modal && !s.bench {
                s.modal = true;
                copy = Some(s.data.clone());
            }
        });
        if let Some(mut data) = copy {
            let result = Calendar::external(hwnd, action, &mut data);
            state(|s| {
                s.modal = false;
                match result {
                    Ok(note) => {
                        s.data = data;
                        s.renderer = None;
                        s.calendar.feedback(&note);
                    }
                    Err(e) => s.calendar.feedback(e),
                }
                s.relayout = true;
            });
        }
    } else {
        state(|s| {
            if s.modal || s.bench {
                return;
            }
            let before = s.calendar.panel();
            let was_moving = s.motion;
            let navigating = s.active == 0 && matches!(action, Action::Edit(_) | Action::Add);
            if navigating {
                s.navigate(hwnd, 1);
                s.calendar.select(chrono::Local::now().date_naive());
                if let Action::Edit(i) = action {
                    if let Some(day) = s.data.agenda.entries.get(i).and_then(|e| e.date.parse().ok()) {
                        s.calendar.select(day);
                    }
                }
            }
            if let Err(e) = s.calendar.act(action, &mut s.data) {
                s.calendar.feedback(e);
            }
            s.motion = s.system_motion && s.data.motion;
            if matches!(action, Action::Done(_) | Action::Delete) || (action == Action::Save && !s.calendar.editing()) {
                s.renderer = None;
            }
            s.relayout = true;
            if !navigating && before != s.calendar.panel() {
                s.calendar.changed = s.start.elapsed().as_secs_f32();
                if s.motion {
                    SetTimer(Some(hwnd), 1, 16, None);
                    // Let an ongoing tab transition finish before returning to wave speed.
                    SetTimer(Some(hwnd), 2, 440, None);
                }
            }
            if was_moving != s.motion {
                if s.motion {
                    s.settled = false;
                    SetTimer(Some(hwnd), 1, 33, None);
                } else {
                    let _ = KillTimer(Some(hwnd), 1);
                    let _ = KillTimer(Some(hwnd), 2);
                }
            }
            if s.calendar.settings {
                SetTimer(Some(hwnd), 4, 1500, None);
            } else {
                let _ = KillTimer(Some(hwnd), 4);
            }
        });
    }
    let _ = InvalidateRect(Some(hwnd), None, false);
}
unsafe extern "system" fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_GETMINMAXINFO => {
            let scale = GetDpiForWindow(hwnd) as f32 / 96.;
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                x: (780. * scale) as i32,
                y: (625. * scale) as i32,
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
            if wp.0 == 4 {
                state(|s| {
                    if s.active == 1
                        && s.calendar.settings
                        && IsWindowVisible(hwnd).as_bool()
                        && !IsIconic(hwnd).as_bool()
                    {
                        s.relayout = true;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    } else {
                        let _ = KillTimer(Some(hwnd), 4);
                    }
                });
            } else if wp.0 == 3 {
                // Refresh date and time once per minute without restarting motion.
                state(|s| s.renderer = None);
                SetTimer(Some(hwnd), 3, 60000, None);
                let _ = InvalidateRect(Some(hwnd), None, false);
            } else if wp.0 == 2 {
                let _ = KillTimer(Some(hwnd), 2);
                schedule(hwnd);
            } else if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_PRINTCLIENT if wp.0 != 0 => {
            // WM_PRINTCLIENT can be requested even without DWM presentation.
            // Replay the same scene into the caller's DC, leaving the live target intact.
            let mut r = RECT::default();
            if GetClientRect(hwnd, &mut r).is_ok() && r.right > 0 && r.bottom > 0 {
                state(|s| {
                    if let Ok(scene) = Renderer::new(
                        hwnd,
                        r.right as u32,
                        r.bottom as u32,
                        GetDpiForWindow(hwnd) as f32,
                        &s.data,
                        Some(windows::Win32::Graphics::Gdi::HDC(wp.0 as _)),
                    ) {
                        let t = s.start.elapsed().as_secs_f32();
                        let _ = scene.draw(
                            s.phase,
                            s.active,
                            s.lens(t),
                            s.progress(t),
                            &s.calendar,
                            s.animation(),
                        );
                    }
                });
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
        WM_MOUSEMOVE => {
            let mut monitor = false;
            state(|s| monitor = s.bench);
            if !monitor {
                wake(hwnd);
            }
        }
        link::MESSAGE => state(|s| {
            if link::accept(&mut s.data, s.modal) {
                s.calendar.synced();
                s.renderer = None;
                s.relayout = true;
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }),
        PLAN => {
            let _ = PostMessageW(Some(hwnd), SELECT, WPARAM(1), LPARAM(0));
        }
        WM_MOUSEWHEEL => {
            let mut on = false;
            state(|s| on = s.active == 1);
            if on {
                interact(
                    hwnd,
                    Action::Scroll(if (wp.0 >> 16) as i16 > 0 { -1 } else { 1 }),
                );
            }
        }
        WM_CHAR => {
            if matches!(wp.0, 9 | 13 | 27) { return LRESULT(0) }
            let mut button = Action::None;
            state(|s| {
                if wp.0 == 32 && s.active == 1 && s.calendar.editing() {
                    button = s.calendar.activate(true);
                    if button != Action::None { return }
                }
                if s.active == 1 && s.calendar.editing() && !s.bench {
                    s.calendar.character(wp.0 as u16);
                    s.relayout = true;
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            });
            if button != Action::None { interact(hwnd, button); }
        }
        WM_LBUTTONUP => {
            wake(hwnd);
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let scale = 96. / GetDpiForWindow(hwnd) as f32;
            let (x, y) = (
                lp.0 as i16 as f32 * scale,
                (lp.0 >> 16) as i16 as f32 * scale,
            );
            let (w, h) = (r.right as f32 * scale, r.bottom as f32 * scale);
            let right = w * 0.935;
            let mut active = 0;
            let mut hit = Action::None;
            state(|s| {
                active = s.active;
                if active <= 1 && !s.relayout {
                    hit = s.calendar.scene.hit(x, y);
                }
            });
            if (right - 291.0..=right - 215.).contains(&x) && (25.0..=59.).contains(&y) {
                if active != 1 {
                    let _ = PostMessageW(Some(hwnd), SELECT, WPARAM(1), LPARAM(0));
                }
                let _ = PostMessageW(Some(hwnd), WM_APP + 7, WPARAM(0), LPARAM(0));
            } else if active > 1 && (right - 308.0..=right).contains(&x)
                && (h * 0.54..=h * 0.54 + 130.).contains(&y)
            {
                state(|s| {
                    let target = render::preview_target(&s.data, active);
                    s.navigate(hwnd, 1);
                    if let Some((day, index)) = target {
                        s.calendar.select(day);
                        let _ = s.calendar.act(Action::Expand(index), &mut s.data);
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                });
            } else if (right - 203.0..=right - 115.).contains(&x) && (25.0..=59.).contains(&y) {
                let _ = PostMessageW(Some(hwnd), PLAN, WPARAM(0), LPARAM(0));
            } else if (w / 2. - 176.0..w / 2. + 176.).contains(&x)
                && (34.0..=92.).contains(&(h - y))
            {
                let _ = PostMessageW(
                    Some(hwnd),
                    SELECT,
                    WPARAM(((x - w / 2. + 176.) / 88.) as usize),
                    LPARAM(0),
                );
            } else {
                interact(hwnd, hit);
            }
        }
        id if id == WM_APP + 7 => interact(hwnd, Action::Settings),
        WM_KEYDOWN => {
            wake(hwnd);
            let mut editing = false;
            state(|s| editing = s.active == 1 && s.calendar.editing());
            if wp.0 == 27 {
                interact(hwnd, Action::Cancel);
            } else if editing {
                if wp.0 == 9 {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};
                    let reverse = GetKeyState(VK_SHIFT.0 as i32) < 0;
                    state(|s| {
                        if s.relayout { s.arrange(hwnd); }
                        s.calendar.tab(reverse);
                        s.relayout = true;
                    });
                    let _ = InvalidateRect(Some(hwnd), None, false);
                } else if wp.0 == 13 {
                    let mut action = Action::None;
                    state(|s| action = s.calendar.activate(false));
                    interact(hwnd, action);
                }
            } else if wp.0 == 80 || wp.0 == 13 {
                let _ = PostMessageW(Some(hwnd), PLAN, WPARAM(0), LPARAM(0));
            } else {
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
        }
        SELECT if wp.0 < 4 => {
            wake(hwnd);
            if wp.0 != 1 && !confirm_change(hwnd, false) { return LRESULT(0) }
            state(|s| {
                if s.active == wp.0 {
                    return;
                }
                s.navigate(hwnd, wp.0);
                let _ = InvalidateRect(Some(hwnd), None, false);
            });
        }
        WM_CLOSE => {
            state(|s| s.calendar.hide_code());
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
                if confirm_change(hwnd, false) { let _ = DestroyWindow(hwnd); }
            }
            _ => {}
        },
        QUIT => {
            if confirm_change(hwnd, false) { let _ = DestroyWindow(hwnd); }
        }
        WM_DESTROY => {
            // Release Direct2D/DXGI before process teardown, on the owning thread.
            state(|s| s.renderer = None);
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
        let benchmarking = bench::enabled();
        let mut singleton = None;
        let data = if benchmarking {
            Study::default()
        } else {
            let mutex = CreateMutexW(None, false, w!("Local\\PhoenixStudy.v1"))?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if let Ok(other) = FindWindowW(w!("PhoenixDesktop"), w!("Phoenix 0.5.0")) {
                    let _ = ShowWindow(other, SW_RESTORE);
                    let _ = SetForegroundWindow(other);
                } else {
                    MessageBoxW(
                        None,
                        w!("Another Phoenix version is still running. Right-click its tray icon to quit, then open Phoenix 0.5.0 again. Closing its window only hides it."),
                        w!("Phoenix 0.5.0"),
                        MB_OK | MB_ICONINFORMATION,
                    );
                }
                return Ok(());
            }
            singleton = Some(mutex);
            match Study::load() {
                Ok(s) => s,
                Err(e) => {
                    MessageBoxW(
                        None,
                        &windows::core::HSTRING::from(e),
                        w!("Phoenix"),
                        MB_ICONERROR,
                    );
                    return Ok(());
                }
            }
        };
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                renderer: None,
                start: Instant::now(),
                changed: -1.,
                from: 0.,
                active: 0,
                ready: false,
                motion: animations != 0 && data.motion,
                system_motion: animations != 0,
                data,
                calendar: Calendar::default(),
                modal: false,
                relayout: true,
                last_input: 0.,
                last_draw: 0.,
                phase: 0.,
                settled: false,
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
            bottom: (615 * dpi / 96) as i32,
            ..Default::default()
        };
        AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), dpi)?;
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Phoenix 0.5.0"),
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
        if !benchmarking {
            let mut enabled = false;
            state(|s| enabled = s.data.online);
            link::start(hwnd, enabled);
        }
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
        STATE.with(|s| {
            s.borrow_mut().take();
        });
        if let Some(handle) = singleton {
            let _ = CloseHandle(handle);
        }
    }
    Ok(())
}
