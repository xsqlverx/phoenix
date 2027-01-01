#![windows_subsystem = "windows"]
#[path = "../../bench.rs"]
mod bench;
mod link;
#[cfg(test)]
mod layout_tests;
mod materials;
mod planner;
mod render;
mod review;
mod semester;
mod store;
mod telemetry;
mod theme;
mod views;

use planner::{Action, Calendar};
use render::Renderer;
use std::{cell::RefCell, time::Instant};
use store::Study;
use windows::Win32::System::Threading::CreateMutexW;
use windows::{
    core::{w, Result, PCWSTR},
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
const TOGGLE_NAV_MSG: u32 = WM_APP + 6;

const TIMER_WAVE: usize = 1;
const TIMER_SETTLE: usize = 2;
const TIMER_CLOCK: usize = 3;
const TIMER_SYNC_POLL: usize = 4;
const TIMER_LOCK: usize = 5;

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
    nav_from: f32,
    nav_changed: f32,
    active: usize,
    ready: bool,
    motion: bool,
    icon: HICON,
    bench: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn state(f: impl FnOnce(&mut State)) {
    STATE.with(|s| {
        if let Some(data) = s.borrow_mut().as_mut() {
            f(data)
        }
    })
}

// Keep a full editor and both columns visible. Scale layout and hit testing
// together in logical units, after accounting for the monitor's Windows DPI.
fn workspace_zoom(width: f32, height: f32) -> f32 {
    (width / 1040.).min(height / 648.).clamp(1., 1.8)
}

unsafe fn effective_dpi(hwnd: HWND) -> f32 {
    let sys = GetDpiForWindow(hwnd) as f32;
    let mut r = RECT::default();
    if GetClientRect(hwnd, &mut r).is_ok() && r.right > 0 && r.bottom > 0 {
        let dip_w = r.right as f32 * 96. / sys;
        let dip_h = r.bottom as f32 * 96. / sys;
        return sys * workspace_zoom(dip_w, dip_h);
    }
    sys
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
        if matches!(tab, 0 | 2) {
            self.calendar.refresh_pdfs();
        }
        self.relayout = true;
        self.changed = t;
        if self.motion {
            SetTimer(Some(hwnd), TIMER_WAVE, 16, None);
            SetTimer(Some(hwnd), TIMER_SETTLE, 440, None);
        }
    }

    fn nav_progress(&self, t: f32) -> f32 {
        let target = if self.calendar.nav_open { 1. } else { 0. };
        if !self.motion || self.nav_changed < 0. {
            return target;
        }
        let u = ((t - self.nav_changed) / 0.28).clamp(0., 1.);
        let eased = 1. - (1. - u).powi(3);
        (self.nav_from + (target - self.nav_from) * eased).clamp(0., 1.)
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
        if GetClientRect(hwnd, &mut r).is_ok() && r.right > 0 && r.bottom > 0 {
            let scale = 96. / effective_dpi(hwnd);
            let (w, h) = (r.right as f32 * scale, r.bottom as f32 * scale);
            self.calendar.render_tab(self.active, w, h, &self.data);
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
                effective_dpi(hwnd),
                None,
            )?);
        }
        let t = self.start.elapsed().as_secs_f32();
        let age = t - self.last_input;
        let rate = ((10. - age) * 0.5).clamp(0., 1.);
        if self.motion {
            self.phase += (t - self.last_draw).min(0.08) * rate;
        }
        self.last_draw = t;
        if age >= 10. && !self.settled {
            let _ = KillTimer(Some(hwnd), TIMER_WAVE);
            self.settled = true;
        }
        self.renderer.as_ref().unwrap().draw(
            self.phase,
            self.lens(t),
            self.progress(t),
            self.nav_progress(t),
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
            SetTimer(Some(hwnd), TIMER_WAVE, 33, None);
        }
    });
}

unsafe fn sync_timers(hwnd: HWND) {
    let visible = IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool();
    state(|s| {
        if visible && (s.active == 3 || s.active == 4) {
            SetTimer(Some(hwnd), TIMER_SYNC_POLL, 1500, None);
        } else {
            let _ = KillTimer(Some(hwnd), TIMER_SYNC_POLL);
        }
        if visible && s.calendar.is_timer_ticking() {
            SetTimer(Some(hwnd), TIMER_LOCK, 1000, None);
        } else {
            let _ = KillTimer(Some(hwnd), TIMER_LOCK);
        }
    });
}

unsafe fn schedule(hwnd: HWND) {
    let _ = KillTimer(Some(hwnd), TIMER_CLOCK);
    let _ = KillTimer(Some(hwnd), TIMER_WAVE);
    let _ = KillTimer(Some(hwnd), TIMER_SYNC_POLL);
    let _ = KillTimer(Some(hwnd), TIMER_LOCK);
    if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
        state(|s| {
            s.settled = false;
            s.last_input = s.start.elapsed().as_secs_f32();
            let until_minute = 60000 - (chrono::Local::now().timestamp_millis() % 60000) as u32;
            SetTimer(Some(hwnd), TIMER_CLOCK, until_minute + 15, None);
            if s.motion {
                SetTimer(
                    Some(hwnd),
                    TIMER_WAVE,
                    if s.start.elapsed().as_secs_f32() - s.changed < 0.42
                        || s.start.elapsed().as_secs_f32() - s.nav_changed < 0.30
                    {
                        16
                    } else {
                        33
                    },
                    None,
                );
            }
        });
        sync_timers(hwnd);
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
    if !prompt {
        return !blocked;
    }
    let message = if deleting {
        w!("Delete this session from this PC and discard any edits? The phone copy will stay and will no longer sync to this PC.")
    } else {
        w!("Discard your unsaved changes? Choose No to keep editing.")
    };
    let answer = MessageBoxW(
        Some(hwnd),
        message,
        w!("Phoenix"),
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    );
    state(|s| s.modal = false);
    answer == IDYES
}

unsafe fn interact(hwnd: HWND, action: Action) {
    if action == Action::Idle {
        return;
    }
    wake(hwnd);
    if matches!(
        action,
        Action::Cancel
            | Action::Add
            | Action::Edit(_)
            | Action::Settings
            | Action::CoursePage(_)
            | Action::Delete
            | Action::CancelSeries
            | Action::FocusCapture
            | Action::SelectCourse(_)
            | Action::DateJump(_)
    ) && !confirm_change(hwnd, matches!(action, Action::Delete | Action::CancelSeries))
    {
        return;
    }
    if let Action::Tab(tab) = action {
        let mut same = false;
        state(|s| same = s.active == tab);
        if same {
            state(|s| {
                if s.calendar.nav_open {
                    let t = s.start.elapsed().as_secs_f32();
                    s.nav_from = s.nav_progress(t);
                    s.nav_changed = t;
                    s.calendar.nav_open = false;
                    s.relayout = true;
                    if s.motion {
                        SetTimer(Some(hwnd), TIMER_WAVE, 16, None);
                        SetTimer(Some(hwnd), TIMER_SETTLE, 340, None);
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            });
            return;
        }
        if !confirm_change(hwnd, false) {
            return;
        }
        state(|s| {
            if s.calendar.nav_open {
                let t = s.start.elapsed().as_secs_f32();
                s.nav_from = s.nav_progress(t);
                s.nav_changed = t;
                s.calendar.nav_open = false;
            }
        });
        let _ = PostMessageW(Some(hwnd), SELECT, WPARAM(tab), LPARAM(0));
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
            if s.modal || (s.bench && !matches!(action, Action::ToggleNav | Action::CloseNav)) {
                return;
            }
            let before = s.calendar.panel();
            let was_moving = s.motion;
            let was_nav_open = s.calendar.nav_open;
            let now_t = s.start.elapsed().as_secs_f32();
            if matches!(action, Action::ToggleNav | Action::CloseNav) {
                s.nav_from = s.nav_progress(now_t);
                s.nav_changed = now_t;
            } else if s.calendar.nav_open
                && matches!(
                    action,
                    Action::DateJump(_)
                        | Action::OpenPdf(_)
                        | Action::OpenPdfRoot
                        | Action::Edit(_)
                        | Action::Add
                        | Action::CoursePage(_)
                        | Action::FocusCapture
                        | Action::SelectCourse(_)
                )
            {
                s.nav_from = s.nav_progress(now_t);
                s.nav_changed = now_t;
                s.calendar.nav_open = false;
            }

            let navigating = (s.active != 1
                && matches!(
                    action,
                    Action::Edit(_) | Action::Add | Action::CoursePage(_) | Action::DateJump(_)
                ))
                || (s.active != 0 && matches!(action, Action::FocusCapture))
                || (s.active != 2 && matches!(action, Action::SelectCourse(_)));

            if s.active != 1
                && matches!(
                    action,
                    Action::Edit(_) | Action::Add | Action::CoursePage(_) | Action::DateJump(_)
                )
            {
                s.navigate(hwnd, 1);
                s.calendar.select(chrono::Local::now().date_naive());
                if let Action::Edit(i) = action {
                    if let Some(day) = s.data.agenda.entries.get(i).and_then(|e| e.date.parse().ok()) {
                        s.calendar.select(day);
                    }
                }
            } else if s.active != 0 && matches!(action, Action::FocusCapture) {
                s.navigate(hwnd, 0);
            } else if s.active != 2 && matches!(action, Action::SelectCourse(_)) {
                s.navigate(hwnd, 2);
            }

            if let Err(e) = s.calendar.act(action, &mut s.data) {
                s.calendar.feedback(e);
            }
            s.motion = s.system_motion && s.data.motion;
            if matches!(
                action,
                Action::Done(_) | Action::ToggleTodayDone(_) | Action::Delete | Action::CancelSeries
            ) || (action == Action::Save && !s.calendar.editing())
            {
                s.renderer = None;
            }
            s.relayout = true;
            let panel_changed = !navigating && before != s.calendar.panel();
            if panel_changed {
                s.calendar.changed = now_t;
            }
            let nav_animating = matches!(action, Action::ToggleNav | Action::CloseNav)
                || (was_nav_open && !s.calendar.nav_open);
            if (panel_changed || nav_animating) && s.motion {
                SetTimer(Some(hwnd), TIMER_WAVE, 16, None);
                SetTimer(Some(hwnd), TIMER_SETTLE, 440, None);
            }
            if was_moving != s.motion {
                if s.motion {
                    s.settled = false;
                    SetTimer(Some(hwnd), TIMER_WAVE, 33, None);
                } else {
                    let _ = KillTimer(Some(hwnd), TIMER_WAVE);
                    let _ = KillTimer(Some(hwnd), TIMER_SETTLE);
                }
            }
        });
        sync_timers(hwnd);
    }
    let _ = InvalidateRect(Some(hwnd), None, false);
}

unsafe extern "system" fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_GETMINMAXINFO => {
            let scale = GetDpiForWindow(hwnd) as f32 / 96.;
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                x: (860. * scale) as i32,
                y: (600. * scale) as i32,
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
            state(|s| {
                s.renderer = None;
                s.relayout = true;
            });
            let _ = PostMessageW(Some(hwnd), CLOCK, WPARAM(0), LPARAM(0));
        }
        CLOCK => schedule(hwnd),
        WM_TIMER => match wp.0 {
            TIMER_SYNC_POLL => {
                state(|s| {
                    if (s.active == 3 || s.active == 4)
                        && IsWindowVisible(hwnd).as_bool()
                        && !IsIconic(hwnd).as_bool()
                    {
                        s.relayout = true;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    } else {
                        let _ = KillTimer(Some(hwnd), TIMER_SYNC_POLL);
                    }
                });
            }
            TIMER_LOCK => {
                state(|s| {
                    if s.calendar.is_timer_ticking()
                        && IsWindowVisible(hwnd).as_bool()
                        && !IsIconic(hwnd).as_bool()
                    {
                        s.relayout = true;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    } else {
                        let _ = KillTimer(Some(hwnd), TIMER_LOCK);
                    }
                });
            }
            TIMER_CLOCK => {
                state(|s| {
                    s.relayout = true;
                    s.renderer = None;
                });
                SetTimer(Some(hwnd), TIMER_CLOCK, 60000, None);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            TIMER_SETTLE => {
                let _ = KillTimer(Some(hwnd), TIMER_SETTLE);
                schedule(hwnd);
            }
            _ => {
                if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
        },
        WM_PRINTCLIENT if wp.0 != 0 => {
            let mut r = RECT::default();
            if GetClientRect(hwnd, &mut r).is_ok() && r.right > 0 && r.bottom > 0 {
                state(|s| {
                    if s.relayout {
                        s.arrange(hwnd);
                    }
                    if let Ok(scene) = Renderer::new(
                        hwnd,
                        r.right as u32,
                        r.bottom as u32,
                        effective_dpi(hwnd),
                        Some(windows::Win32::Graphics::Gdi::HDC(wp.0 as _)),
                    ) {
                        let t = s.start.elapsed().as_secs_f32();
                        let _ = scene.draw(
                            s.phase,
                            s.lens(t),
                            s.progress(t),
                            s.nav_progress(t),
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
                s.calendar.refresh_pdfs();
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
            state(|s| on = s.active == 1 && !s.calendar.nav_open);
            if on {
                interact(
                    hwnd,
                    Action::Scroll(if (wp.0 >> 16) as i16 > 0 { -1 } else { 1 }),
                );
            }
        }
        WM_CHAR => {
            if matches!(wp.0, 9 | 13 | 27) {
                return LRESULT(0);
            }
            let mut button = Action::Idle;
            state(|s| {
                if !s.bench && !s.calendar.nav_open {
                    if wp.0 == 32 && s.active == 1 && s.calendar.editing() {
                        button = s.calendar.activate(true);
                        if button != Action::Idle {
                            return;
                        }
                    }
                    if s.active == 1 && s.calendar.editing() {
                        s.calendar.character(wp.0 as u16);
                        s.relayout = true;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    } else if s.active == 0 && s.calendar.capture_active {
                        s.calendar.capture_character(wp.0 as u16);
                        s.relayout = true;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
            });
            if button != Action::Idle {
                interact(hwnd, button);
            }
        }
        WM_LBUTTONUP => {
            wake(hwnd);
            let scale = 96. / effective_dpi(hwnd);
            let (x, y) = (
                lp.0 as i16 as f32 * scale,
                (lp.0 >> 16) as i16 as f32 * scale,
            );
            let mut hit = Action::Idle;
            let mut deactivated = false;
            state(|s| {
                if !s.relayout {
                    hit = s.calendar.scene.hit_with_nav(x, y, s.calendar.nav_open);
                }
                if s.calendar.capture_active
                    && hit != Action::FocusCapture
                    && hit != Action::SubmitCapture
                {
                    s.calendar.capture_active = false;
                    s.relayout = true;
                    deactivated = true;
                }
            });
            if hit != Action::Idle {
                interact(hwnd, hit);
            } else if deactivated {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_KEYDOWN => {
            wake(hwnd);
            let mut editing = false;
            let mut capturing = false;
            let mut nav_open = false;
            let mut active = 0usize;
            let mut lock_on = false;
            state(|s| {
                editing = s.active == 1 && s.calendar.editing();
                capturing = s.active == 0 && s.calendar.capture_active;
                nav_open = s.calendar.nav_open;
                active = s.active;
                lock_on = s.calendar.lock_running;
            });
            if wp.0 == 27 {
                if nav_open {
                    interact(hwnd, Action::CloseNav);
                } else {
                    interact(hwnd, Action::Cancel);
                }
            } else if editing {
                if wp.0 == 9 {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};
                    let reverse = GetKeyState(VK_SHIFT.0 as i32) < 0;
                    state(|s| {
                        if s.relayout {
                            s.arrange(hwnd);
                        }
                        s.calendar.tab(reverse);
                        s.relayout = true;
                    });
                    let _ = InvalidateRect(Some(hwnd), None, false);
                } else if wp.0 == 13 {
                    let mut action = Action::Idle;
                    state(|s| action = s.calendar.activate(false));
                    interact(hwnd, action);
                }
            } else if capturing {
                if wp.0 == 13 {
                    interact(hwnd, Action::SubmitCapture);
                }
            } else if wp.0 == 77 {
                interact(hwnd, Action::ToggleNav);
            } else if wp.0 == 32 && active == 0 && !nav_open {
                interact(
                    hwnd,
                    if lock_on {
                        Action::ToggleLockPause
                    } else {
                        Action::StartLock
                    },
                );
            } else if wp.0 == 191 || wp.0 == 78 {
                if nav_open {
                    interact(hwnd, Action::CloseNav);
                }
                interact(hwnd, Action::FocusCapture);
            } else if wp.0 == 80 || wp.0 == 13 {
                interact(hwnd, Action::Tab(1));
            } else {
                let tab = match wp.0 {
                    49..=53 => wp.0 - 49,
                    37 => (active + 4) % 5,
                    39 | 9 => (active + 1) % 5,
                    _ => return LRESULT(0),
                };
                interact(hwnd, Action::Tab(tab));
            }
        }
        SELECT if wp.0 < 5 => {
            wake(hwnd);
            let mut same = false;
            state(|s| same = s.active == wp.0);
            if same {
                return LRESULT(0);
            }
            if !confirm_change(hwnd, false) {
                return LRESULT(0);
            }
            state(|s| {
                if s.active != wp.0 {
                    s.navigate(hwnd, wp.0);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            });
            sync_timers(hwnd);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        TOGGLE_NAV_MSG => {
            // Benchmark / automation hook to toggle the glass nav drawer cleanly.
            interact(hwnd, Action::ToggleNav);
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
        let icon = LoadImageW(
            Some(instance),
            PCWSTR(1 as _),
            IMAGE_ICON,
            32,
            32,
            LR_DEFAULTCOLOR,
        )
        .map(|h| HICON(h.0))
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
                if let Ok(other) = FindWindowW(w!("PhoenixDesktop"), w!("Phoenix")) {
                    let _ = ShowWindow(other, SW_RESTORE);
                    let _ = SetForegroundWindow(other);
                } else {
                    MessageBoxW(
                        None,
                        w!("Another Phoenix instance is still running. Right-click its tray icon to quit, then open Phoenix again."),
                        w!("Phoenix"),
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
                nav_from: 0.,
                nav_changed: -1.,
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
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let target_w = ((1160 * dpi / 96) as i32).min((sw - 48).max(860));
        let target_h = ((720 * dpi / 96) as i32).min((sh - 64).max(600));
        let mut r = RECT {
            right: target_w,
            bottom: target_h,
            ..Default::default()
        };
        AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), dpi)?;
        let (width, height) = (r.right - r.left, r.bottom - r.top);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Phoenix"),
            WS_OVERLAPPEDWINDOW,
            ((sw - width) / 2).max(0),
            ((sh - height) / 2).max(0),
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
