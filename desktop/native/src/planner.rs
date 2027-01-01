use crate::{
    link,
    materials::{root_directory, scan_pdfs, LocalPdf},
    semester::*,
    store::Study,
    telemetry::{next_priority, parse_quick_capture},
    theme,
    views,
};
use chrono::{Datelike, Days, Local, Months, NaiveDate};
use phoenix_study::{token, Agenda, DataResult, Entry, LIMIT};
use std::{fs, io::Read, path::PathBuf, time::Instant};
use windows::{
    core::{w, PWSTR},
    Win32::{
        Foundation::*,
        UI::{Controls::Dialogs::*, WindowsAndMessaging::*},
    },
};

unsafe fn choose(hwnd: HWND, save: bool) -> Option<PathBuf> {
    let mut buf = [0u16; 4096];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrFilter: w!("Phoenix encrypted agenda\0*.phx\0All files\0*.*\0"),
        lpstrDefExt: w!("phx"),
        Flags: OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_EXPLORER
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let picked = if save {
        GetSaveFileNameW(&mut ofn)
    } else {
        GetOpenFileNameW(&mut ofn)
    };
    if !picked.as_bool() {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &buf[..buf.iter().position(|b| *b == 0)?],
    )))
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(dead_code)]
pub enum Action {
    Idle,
    Tab(usize),
    ToggleNav,
    CloseNav,
    Date(NaiveDate),
    DateJump(NaiveDate),
    Week(i32),
    Month(i32),
    Scroll(i32),
    Expand(usize),
    Done(usize),
    ToggleTodayDone(usize),
    Edit(usize),
    Budget(u16),
    ToggleTrend,
    RevealReview,
    RateReview(bool),
    Another,
    Pause,
    StartLock,
    ToggleLockPause,
    FinishLock,
    CancelLock,
    FocusCapture,
    SubmitCapture,
    SelectCourse(usize),
    AttendDelta(usize, i32, i32),
    OpenPdf(usize),
    OpenPdfRoot,
    Add,
    Cancel,
    Field(usize),
    Kind(usize),
    TypeLabel,
    Delete,
    CancelSeries,
    Save,
    Settings,
    Enable,
    Reveal,
    Rotate,
    Motion,
    Export,
    Import,
    Subject(usize),
    CoursePage(usize),
    CourseFiles(usize),
}

pub struct Tile {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub color: u32,
    pub opacity: f32,
    pub border_color: u32,
    pub border_opacity: f32,
    pub border_width: f32,
    pub text: String,
    pub size: f32,
    pub fg: u32,
    pub center: bool,
    pub right: bool,
    pub mono: bool,
    pub mdl2: bool,
    pub bold: bool,
    pub pad_x: f32,
    pub action: Action,
    pub lane: u8,
}

#[derive(Clone, Debug)]
pub struct TrajectoryScene {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub scores: Vec<f32>,
    pub labels: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct BarScene {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub ratio: f32,
    pub color: u32,
    pub track_color: u32,
}

pub struct Scene {
    pub tiles: Vec<Tile>,
    pub overlay_tiles: Vec<Tile>,
    pub curves: Vec<TrajectoryScene>,
    pub bars: Vec<BarScene>,
    pub logo_box: Option<(f32, f32, f32)>,
    pub overlay_logo_box: Option<(f32, f32, f32)>,
    pub nav_anchor: Option<(f32, f32, f32, f32)>,
    pub overlay_nav_anchor: Option<(f32, f32, f32, f32)>,
    pub nav_drawer: Option<(f32, f32, f32, f32, f32)>,
    pub lane: u8,
    in_overlay: bool,
}

impl Scene {
    pub(crate) fn new() -> Self {
        Self {
            tiles: vec![],
            overlay_tiles: vec![],
            curves: vec![],
            bars: vec![],
            logo_box: None,
            overlay_logo_box: None,
            nav_anchor: None,
            overlay_nav_anchor: None,
            nav_drawer: None,
            lane: 0,
            in_overlay: false,
        }
    }

    pub(crate) fn set_overlay(&mut self, on: bool) {
        self.in_overlay = on;
    }

    fn push_tile(&mut self, tile: Tile) {
        if self.in_overlay {
            self.overlay_tiles.push(tile);
        } else {
            self.tiles.push(tile);
        }
    }

    fn last_tile_mut(&mut self) -> &mut Tile {
        if self.in_overlay {
            self.overlay_tiles.last_mut().unwrap()
        } else {
            self.tiles.last_mut().unwrap()
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        c: u32,
        a: f32,
        action: Action,
    ) {
        let lane = if self.in_overlay { 0 } else { self.lane };
        self.push_tile(Tile {
            x,
            y,
            w,
            h,
            radius: r,
            color: c,
            opacity: a,
            border_color: 0,
            border_opacity: 0.,
            border_width: 0.,
            text: String::new(),
            size: 0.,
            fg: 0,
            center: false,
            right: false,
            mono: false,
            mdl2: false,
            bold: false,
            pad_x: 0.,
            action,
            lane,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn card(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        c: u32,
        a: f32,
        bc: u32,
        ba: f32,
        action: Action,
    ) {
        let lane = if self.in_overlay { 0 } else { self.lane };
        self.push_tile(Tile {
            x,
            y,
            w,
            h,
            radius: r,
            color: c,
            opacity: a,
            border_color: bc,
            border_opacity: ba,
            border_width: 0.9,
            text: String::new(),
            size: 0.,
            fg: 0,
            center: false,
            right: false,
            mono: false,
            mdl2: false,
            bold: false,
            pad_x: 0.,
            action,
            lane,
        });
    }

    pub(crate) fn label(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        size: f32,
        fg: u32,
        text: impl Into<String>,
    ) {
        let lane = if self.in_overlay { 0 } else { self.lane };
        self.push_tile(Tile {
            x,
            y,
            w,
            h: size * 1.45,
            radius: 0.,
            color: 0,
            opacity: 0.,
            border_color: 0,
            border_opacity: 0.,
            border_width: 0.,
            text: text.into(),
            size,
            fg,
            center: false,
            right: false,
            mono: false,
            mdl2: false,
            bold: false,
            pad_x: 0.,
            action: Action::Idle,
            lane,
        });
    }

    pub(crate) fn label_bold(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        size: f32,
        fg: u32,
        text: impl Into<String>,
    ) {
        self.label(x, y, w, size, fg, text);
        self.last_tile_mut().bold = true;
    }

    pub(crate) fn mono_label(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        size: f32,
        fg: u32,
        text: impl Into<String>,
    ) {
        self.label(x, y, w, size, fg, text);
        self.last_tile_mut().mono = true;
    }

    pub(crate) fn mono_right(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        size: f32,
        fg: u32,
        text: impl Into<String>,
    ) {
        self.label(x, y, w, size, fg, text);
        let t = self.last_tile_mut();
        t.mono = true;
        t.right = true;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mono_center(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        fg: u32,
        text: impl Into<String>,
    ) {
        self.label(x, y, w, size, fg, text);
        let t = self.last_tile_mut();
        t.h = h;
        t.mono = true;
        t.center = true;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bold_center(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        fg: u32,
        text: impl Into<String>,
    ) {
        self.label(x, y, w, size, fg, text);
        let t = self.last_tile_mut();
        t.h = h;
        t.bold = true;
        t.center = true;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mdl2_center(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        fg: u32,
        text: impl Into<String>,
    ) {
        self.label(x, y, w, size, fg, text);
        let t = self.last_tile_mut();
        t.h = h;
        t.mdl2 = true;
        t.center = true;
    }

    pub(crate) fn wrapped(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        fg: u32,
        text: impl Into<String>,
    ) {
        self.label(x, y, w, size, fg, text);
        self.last_tile_mut().h = h.max(size * 1.45);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn button(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        text: &str,
        action: Action,
        on: bool,
    ) {
        self.card(
            x,
            y,
            w,
            h,
            (h * 0.45).min(12.),
            if on {
                theme::SKY_BRIGHT
            } else {
                theme::SURFACE_ALT
            },
            if on { 0.96 } else { 0.88 },
            if on { theme::SKY } else { theme::BORDER },
            if on { 0.65 } else { 0.13 },
            action,
        );
        self.bold_center(
            x,
            y,
            w,
            h,
            if text == "+" { 20. } else { 14. },
            if on { theme::BG } else { theme::TEXT_PRIMARY },
            text,
        );
    }

    // Panels are painted before their children. Once rows are laid out, trim
    // the unused background and return the bottom edge for optional feedback.
    pub(crate) fn fit_panel(&mut self, panel: usize, padding: f32) -> f32 {
        let top = self.tiles[panel].y;
        let end = self.tiles[panel + 1..]
            .iter()
            .map(|t| t.y + t.h)
            .fold(top, f32::max);
        let tile = &mut self.tiles[panel];
        tile.h = tile.h.min(end + padding - top);
        top + tile.h
    }

    pub fn hit_with_nav(&self, x: f32, y: f32, nav_open: bool) -> Action {
        if nav_open {
            if let Some(hit) = self
                .overlay_tiles
                .iter()
                .rev()
                .find(|t| {
                    t.action != Action::Idle
                        && x >= t.x
                        && x < t.x + t.w
                        && y >= t.y
                        && y < t.y + t.h
                })
                .map(|t| t.action)
            {
                return hit;
            }
            if let Some((dx, dy, _, ew, dh)) = self.nav_drawer {
                if x >= dx && x < dx + ew && y >= dy && y < dy + dh {
                    return Action::Idle;
                }
            }
            return Action::CloseNav;
        }
        self.tiles
            .iter()
            .rev()
            .find(|t| {
                t.action != Action::Idle && x >= t.x && x < t.x + t.w && y >= t.y && y < t.y + t.h
            })
            .map(|t| t.action)
            .unwrap_or(Action::Idle)
    }
}

const TYPE: [&str; 10] = [
    "",
    "class",
    "deadline",
    "assignment",
    "lab",
    "submission",
    "exam",
    "holiday",
    "predicted",
    "confirmed",
];
pub fn visible_session(e: &Entry, entries: &[Entry]) -> bool {
    !e.deleted
        && e.kind != "academic"
        && !(matches!(e.kind.as_str(), "class" | "predicted")
            && entries
                .iter()
                .any(|h| !h.deleted && h.kind == "holiday" && !h.done && h.date == e.date))
}

fn upcoming(entry: &Entry, selected: &str, today: &str, now: &str) -> bool {
    // The selected day has its own timeline. Badges always count from today.
    !entry.done
        && entry.date.as_str() > selected
        && (entry.date.as_str(), entry.time.as_str()) > (today, now)
}

struct Editor {
    original: Option<Entry>,
    values: [String; 6],
    course: Option<usize>,
    kind: usize,
    focus: Action,
    initial: ([String; 6], usize),
    title_error: bool,
    replace: bool,
    high: Option<u16>,
}

impl Editor {
    fn new(row: Option<Entry>) -> Self {
        let mut e = Self {
            original: row.clone(),
            values: [
                String::new(),
                String::new(),
                Local::now().format("%H:%M").to_string(),
                "1".into(),
                "45".into(),
                String::new(),
            ],
            course: None,
            kind: 0,
            focus: Action::Field(0),
            initial: Default::default(),
            title_error: false,
            replace: true,
            high: None,
        };
        if let Some(item) = row {
            e.kind = TYPE.iter().position(|k| *k == item.kind).unwrap_or(0);
            e.values[0] = item.title;
            e.values[1] = item.subject;
            e.values[2] = item.time;
            e.values[4] = item.minutes.to_string();
        }
        e.initial = (e.values.clone(), e.kind);
        e
    }
    fn focus_on(&mut self, control: Action) {
        self.focus = control;
        self.replace = true;
        self.high = None;
    }
    fn apply(&self, day: NaiveDate, next: &mut Study) -> DataResult<()> {
        if let Some(i) = self.course {
            estimate(i, &self.values)?;
            if record(&next.agenda.entries, i) != self.original.as_ref() {
                return Err("Changed elsewhere. Reopen S2.");
            }
            let mut row = Entry::new(
                &self.values.join("|"),
                &Local::now().date_naive().to_string(),
                "00:00",
            )?;
            row.id = format!("2050000000000000000000000000000{i}");
            row.kind = "academic".into();
            row.subject = COURSES[i].0.into();
            row.done = true;
            row.rev = self.original.as_ref().map_or(1, |e| e.rev + 1);
            next.agenda.merge(Agenda { entries: vec![row], ..Default::default() })?;
            return Ok(());
        }
        let [name, subject, time, weeks, length, _] = &self.values;
        let kind = TYPE[self.kind];
        let minutes = if kind == "holiday" {
            self.original.as_ref().map_or(45, |o| o.minutes)
        } else {
            length
                .parse::<u16>()
                .ok()
                .filter(|n| (1..=720).contains(n))
                .ok_or("Choose a duration of 1–720 minutes.")?
        };
        let subject = if kind == "holiday" {
            "Campus"
        } else if self.kind == 0 {
            ""
        } else {
            subject.trim()
        };
        if self.kind != 0 && (subject.is_empty() || subject.encode_utf16().count() > 32) {
            return Err("Enter a subject (1–32 characters).");
        }
        let title = if self.kind == 1 && name.trim().is_empty() {
            "Lecture"
        } else {
            name.trim()
        };
        let date = day.to_string();
        if let Some(old) = &self.original {
            let mut row = Entry::new(title, &date, time)?;
            if !next
                .agenda
                .entries
                .iter()
                .any(|e| e.id == old.id && e.stamp == old.stamp)
            {
                return Err("Changed on phone. Reopen this entry.");
            }
            row.id = old.id.clone();
            row.rev = old.rev + 1;
            row.done = old.done;
            row.kind = kind.into();
            row.minutes = minutes;
            row.subject = subject.into();
            row.series_id = old.series_id.clone();
            next.agenda.merge(Agenda { entries: vec![row], ..Default::default() })?;
        } else {
            let n = if self.kind == 1 {
                weeks.parse().unwrap_or(0)
            } else {
                1
            };
            if next
                .agenda
                .schedule_with_minutes(title, &date, time, kind, subject, n, minutes)?
                == 0
            {
                return Err("Already on your calendar.");
            }
        }
        Ok(())
    }
}

pub struct Calendar {
    pub day: NaiveDate,
    choice: usize,
    offset: usize,
    expanded: Option<usize>,
    editor: Option<Editor>,
    pub settings: bool,
    pub reveal: bool,
    pub note: String,
    pub direction: f32,
    pub changed: f32,
    pub scene: Scene,
    pub nav_open: bool,
    pub show_trend: bool,
    pub revealed: Option<crate::review::Prompt>,
    pub capture_active: bool,
    pub capture_text: String,
    capture_high: Option<u16>,
    pub s2_selected: usize,
    pub pdfs: Vec<LocalPdf>,
    pub lock_running: bool,
    pub lock_paused: bool,
    lock_total_secs: u32,
    lock_accumulated_secs: u32,
    lock_resumed_at: Option<Instant>,
    pub lock_target_id: Option<String>,
}

impl Default for Calendar {
    fn default() -> Self {
        Self {
            choice: 0,
            day: Local::now().date_naive(),
            offset: 0,
            expanded: None,
            editor: None,
            settings: false,
            reveal: false,
            note: String::new(),
            direction: 1.,
            changed: -1.,
            scene: Scene::new(),
            nav_open: false,
            show_trend: false,
            revealed: None,
            capture_active: false,
            capture_text: String::new(),
            capture_high: None,
            s2_selected: 0,
            pdfs: scan_pdfs(12),
            lock_running: false,
            lock_paused: false,
            lock_total_secs: 25 * 60,
            lock_accumulated_secs: 0,
            lock_resumed_at: None,
            lock_target_id: None,
        }
    }
}

impl Calendar {
    // Only navigation changes this identity. Scroll, selection and edits stay in place.
    pub fn panel(&self) -> (bool, Option<Option<usize>>) {
        (self.settings, self.editor.as_ref().map(|editor| editor.course))
    }
    pub fn editing(&self) -> bool {
        self.editor.is_some()
    }

    pub fn is_typing(&self) -> bool {
        self.editor.is_some() || self.capture_active
    }

    pub fn is_timer_ticking(&self) -> bool {
        self.lock_running && !self.lock_paused
    }

    pub fn lock_remaining_secs(&self) -> u32 {
        let elapsed = self.lock_accumulated_secs
            + self
                .lock_resumed_at
                .map_or(0, |t| t.elapsed().as_secs() as u32);
        self.lock_total_secs.saturating_sub(elapsed)
    }

    pub fn lock_progress(&self) -> f32 {
        if self.lock_total_secs == 0 {
            0.
        } else {
            1. - (self.lock_remaining_secs() as f32 / self.lock_total_secs as f32).clamp(0., 1.)
        }
    }

    pub fn refresh_pdfs(&mut self) {
        self.pdfs = scan_pdfs(12);
    }

    pub fn reset(&mut self) {
        self.editor = None;
        self.settings = false;
        self.reveal = false;
        self.note.clear();
        self.expanded = None;
        self.offset = 0;
        self.capture_active = false;
    }

    pub fn synced(&mut self) {
        self.expanded = None;
    }

    pub fn hide_code(&mut self) {
        self.reveal = false;
    }

    pub fn select(&mut self, day: NaiveDate) {
        if (2000..=2099).contains(&day.year()) {
            self.direction = if day < self.day { -1. } else { 1. };
            self.day = day;
            self.offset = 0;
            self.expanded = None;
        }
    }
    pub fn capture_character(&mut self, key: u16) {
        if key == 8 {
            self.capture_text.pop();
            return;
        }
        if key < 32 {
            return;
        }
        if (0xd800..=0xdbff).contains(&key) {
            self.capture_high = Some(key);
            return;
        }
        let Some(c) = char::decode_utf16(self.capture_high.take().into_iter().chain([key]))
            .next()
            .and_then(Result::ok)
        else {
            return;
        };
        if !c.is_control() && self.capture_text.chars().count() < 80 {
            self.capture_text.push(c);
        }
    }

    pub fn dirty(&self) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|e| e.values != e.initial.0 || e.kind != e.initial.1)
    }

    pub fn tab(&mut self, reverse: bool) {
        let Some(ed) = self.editor.as_mut() else {
            return;
        };
        let controls: Vec<_> = self
            .scene
            .tiles
            .iter()
            .map(|t| t.action)
            .filter(|a| {
                matches!(
                    a,
                    Action::Cancel
                        | Action::Kind(_)
                        | Action::TypeLabel
                        | Action::Field(_)
                        | Action::Subject(_)
                        | Action::Save
                        | Action::Delete
                        | Action::CancelSeries
                        | Action::CourseFiles(_)
                        | Action::CoursePage(_)
                )
            })
            .collect();
        let n = controls.len();
        if n == 0 {
            return;
        }
        let i = controls.iter().position(|a| *a == ed.focus).unwrap_or(0);
        ed.focus_on(controls[if reverse { (i + n - 1) % n } else { (i + 1) % n }]);
    }

    pub fn activate(&self, space: bool) -> Action {
        match self.editor.as_ref().map(|e| e.focus) {
            Some(Action::Field(_)) if !space => Action::Save,
            Some(Action::Field(_)) | None => Action::Idle,
            Some(a) => a,
        }
    }
    pub fn character(&mut self, key: u16) {
        if let Some(ed) = self.editor.as_mut() {
            let Action::Field(f) = ed.focus else { return };
            let value = &mut ed.values[f];
            if f == 0 && (key == 8 || key >= 32) {
                ed.title_error = false;
            }
            if key == 1 {
                ed.replace = true;
                return;
            }
            if key == 8 {
                if ed.replace {
                    value.clear();
                } else {
                    value.pop();
                }
                ed.replace = false;
                return;
            }
            if key < 32 {
                return;
            }
            if (0xd800..=0xdbff).contains(&key) {
                ed.high = Some(key);
                return;
            }
            let Some(c) = char::decode_utf16(ed.high.take().into_iter().chain([key]))
                .next()
                .and_then(Result::ok)
            else {
                return;
            };
            if ed.course.is_some() {
                if c.is_control() || c == '|' || (f > 0 && !c.is_ascii_digit()) {
                    return;
                }
            } else if (f >= 2 && !c.is_ascii_digit() && !(f == 2 && c == ':')) || c.is_control() {
                return;
            }
            if ed.replace {
                value.clear();
                ed.replace = false;
            }
            if ed.course.is_none() && f == 2 && value.len() == 2 && c != ':' {
                value.push(':');
            }
            if value.encode_utf16().count() + c.len_utf16()
                <= (if ed.course.is_some() {
                    [48, 4, 4, 4, 4, 4][f]
                } else {
                    [80, 32, 5, 2, 3][f]
                })
            {
                value.push(c);
            }
        }
    }

    pub fn act(&mut self, action: Action, study: &mut Study) -> DataResult<()> {
        use Action::*;
        self.note.clear();
        self.direction = 0.;
        match action {
            ToggleNav => {
                self.nav_open = !self.nav_open;
                self.capture_active = false;
                if self.nav_open {
                    self.refresh_pdfs();
                }
            }
            CloseNav => {
                self.nav_open = false;
            }
            Budget(n) => {
                let mut next = study.clone();
                next.focus_minutes = n;
                next.save()?;
                *study = next;
                self.choice = 0;
            }
            ToggleTrend => self.show_trend = !self.show_trend,
            RevealReview => {
                self.revealed = crate::review::reveal(&study.agenda, Local::now().date_naive());
            }
            RateReview(recalled) => {
                if let Some(shown) = &self.revealed {
                    let mut next = study.clone();
                    let today = Local::now().date_naive();
                    if crate::review::rate(&mut next.agenda, today, shown, recalled)? {
                        next.save()?;
                        *study = next;
                    }
                }
                self.revealed = None;
            }
            Another => self.choice = self.choice.wrapping_add(1),
            StartLock => {
                let now = Local::now();
                let budget = study.effective_focus_minutes();
                let (hero, _, _) = next_priority(&study.agenda, now, budget);
                self.lock_target_id = hero.map(|idx| study.agenda.entries[idx].id.clone());
                self.lock_total_secs = u32::from(budget) * 60;
                self.lock_accumulated_secs = 0;
                self.lock_resumed_at = Some(Instant::now());
                self.lock_paused = false;
                self.lock_running = true;
                self.capture_active = false;
            }
            ToggleLockPause => {
                if self.lock_running {
                    if self.lock_paused {
                        self.lock_resumed_at = Some(Instant::now());
                        self.lock_paused = false;
                    } else {
                        if let Some(t) = self.lock_resumed_at.take() {
                            self.lock_accumulated_secs = self
                                .lock_accumulated_secs
                                .saturating_add(t.elapsed().as_secs() as u32);
                        }
                        self.lock_paused = true;
                    }
                }
            }
            FinishLock => {
                if self.lock_running {
                    let elapsed = self.lock_accumulated_secs
                        + self
                            .lock_resumed_at
                            .map_or(0, |t| t.elapsed().as_secs() as u32);
                    let mins = ((elapsed + 30) / 60).max(1).min(180);
                    let today = Local::now().date_naive().to_string();
                    let mut next = study.clone();
                    let (subj, entry_id) = self
                        .lock_target_id
                        .as_deref()
                        .and_then(|tid| next.agenda.entries.iter().find(|e| e.id == tid && !e.deleted))
                        .map(|e| (e.subject.clone(), e.id.clone()))
                        .unwrap_or_default();
                    let area = if subj.is_empty() { "" } else { "academic" };
                    next.record_focus_with_context(&today, mins, &subj, &entry_id, area);
                    if let Some(target_id) = &self.lock_target_id {
                        if let Some(row) =
                            next.agenda.entries.iter_mut().find(|e| &e.id == target_id && !e.deleted)
                        {
                            if !row.done {
                                row.toggle();
                            }
                        }
                    }
                    next.save()?;
                    *study = next;
                    self.lock_running = false;
                    self.lock_paused = false;
                    self.lock_resumed_at = None;
                    self.lock_target_id = None;
                    self.note = format!("Logged {mins}m deep focus.");
                }
            }
            CancelLock => {
                self.lock_running = false;
                self.lock_paused = false;
                self.lock_resumed_at = None;
                self.lock_target_id = None;
                self.note = "Lock-In ended.".into();
            }
            FocusCapture => {
                self.capture_active = true;
            }
            SubmitCapture => {
                let today = Local::now().date_naive();
                if let Some(entry) = parse_quick_capture(&self.capture_text, today) {
                    let title = entry.title.clone();
                    let mut next = study.clone();
                    next.agenda.merge(Agenda {
                        entries: vec![entry],
                        ..Default::default()
                    })?;
                    next.save()?;
                    *study = next;
                    self.capture_text.clear();
                    self.capture_active = false;
                    self.note = format!("Added \"{title}\"");
                }
            }
            SelectCourse(i) => {
                if i < COURSES.len() {
                    self.s2_selected = i;
                }
            }
            AttendDelta(i, att, tot) => {
                let mut next = study.clone();
                adjust_attendance(&mut next.agenda, i, att, tot)?;
                next.save()?;
                *study = next;
                self.note = if att > 0 {
                    format!("+1 attended logged for {}", COURSES[i].0)
                } else {
                    format!("+1 missed logged for {}", COURSES[i].0)
                };
            }
            OpenPdf(pi) => {
                if let Some(pdf) = self.pdfs.get(pi) {
                    let windows = std::env::var_os("SystemRoot").ok_or("Cannot locate Explorer.")?;
                    std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
                        .arg(&pdf.path)
                        .spawn()
                        .map_err(|_| "Cannot open PDF.")?;
                }
                self.nav_open = false;
            }
            OpenPdfRoot => {
                let dir = root_directory().ok_or("Cannot open Documents\\Phoenix.")?;
                let windows = std::env::var_os("SystemRoot").ok_or("Cannot locate Explorer.")?;
                std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
                    .arg(dir)
                    .spawn()
                    .map_err(|_| "Cannot open Explorer.")?;
                self.refresh_pdfs();
                self.nav_open = false;
            }
            Date(day) => {
                self.select(day);
                self.nav_open = false;
            }
            DateJump(day) => {
                self.select(day);
                self.editor = None;
                self.nav_open = false;
            }
            Week(i) => self.select(self.day + chrono::Duration::days(i as i64 * 7)),
            Month(i) => {
                let day = self.day.with_day(1).unwrap();
                self.select(if i > 0 {
                    day + Months::new(1)
                } else {
                    day - Months::new(1)
                });
            }
            Scroll(i) => {
                self.offset = self.offset.saturating_add_signed(i as isize);
                self.expanded = None;
            }
            Expand(i) => {
                self.expanded = if self.expanded == Some(i) {
                    None
                } else {
                    Some(i)
                }
            }
            Done(i) | ToggleTodayDone(i) => {
                let mut next = study.clone();
                let row = next
                    .agenda
                    .entries
                    .get_mut(i)
                    .ok_or("Please select again")?;
                row.toggle();
                next.save()?;
                *study = next;
            }
            Edit(i) => {
                if let Some(row) = study.agenda.entries.get(i) {
                    self.editor = Some(Editor::new(Some(row.clone())));
                    self.settings = false;
                }
            }
            Add => {
                self.editor = Some(Editor::new(None));
                self.settings = false;
            }
            Cancel => {
                self.editor = None;
                self.settings = false;
                self.reveal = false;
                self.capture_active = false;
                self.nav_open = false;
            }
            Field(i) => {
                if let Some(ed) = &mut self.editor {
                    ed.focus_on(Field(i));
                }
            }
            Kind(_) | TypeLabel => {
                if let Some(ed) = &mut self.editor {
                    let backward = matches!(action, Kind(0));
                    ed.kind = (ed.kind + if backward { TYPE.len()-1 } else { 1 }) % TYPE.len();
                    ed.title_error = false;
                    ed.focus_on(action);
                }
            }
            Delete => {
                let row = self.editor.as_ref().filter(|e| e.course.is_none())
                    .and_then(|e| e.original.as_ref()).ok_or("Reopen this session.")?;
                let mut next = study.clone();
                next.remove_local(row)?;
                next.save()?;
                *study = next;
                self.reset();
            }
            CancelSeries => {
                let row = self.editor.as_ref().filter(|e| e.course.is_none())
                    .and_then(|e| e.original.as_ref()).ok_or("Reopen this session.")?;
                if row.series_id.is_empty() {
                    return Err("Not part of a recurring series.");
                }
                let mut next = study.clone();
                let count = next.cancel_series_from(&row.series_id, &row.date)?;
                next.save()?;
                *study = next;
                self.reset();
                self.note = format!("Cancelled {count} upcoming session{}.", if count == 1 { "" } else { "s" });
            }
            CourseFiles(i) => {
                let dir = crate::materials::directory(COURSES[i].0)
                    .ok_or("Cannot open the subject folder.")?;
                let windows = std::env::var_os("SystemRoot").ok_or("Cannot locate Explorer.")?;
                std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
                    .arg(dir)
                    .spawn()
                    .map_err(|_| "Cannot open Explorer.")?;
                self.refresh_pdfs();
            }
            CoursePage(i) => {
                let mut ed = Editor::new(None);
                ed.course = Some(i);
                ed.original = record(&study.agenda.entries, i).cloned();
                ed.values = fields(ed.original.as_ref());
                ed.initial = (ed.values.clone(), ed.kind);
                self.editor = Some(ed);
                self.settings = false;
                self.s2_selected = i;
            }
            Subject(i) => {
                if let Some(ed) = &mut self.editor {
                    if let Some(c) = COURSES.get(i) {
                        ed.values[1] = c.0.into();
                        ed.focus_on(Subject(i));
                    }
                }
            }
            Save => {
                if let Some(ed) = &mut self.editor {
                    if ed.course.is_none() && ed.kind != 1 && ed.values[0].trim().is_empty() {
                        ed.title_error = true;
                        ed.focus_on(Field(0));
                        return Ok(());
                    }
                    let mut next = study.clone();
                    ed.apply(self.day, &mut next)?;
                    next.save()?;
                    *study = next;
                    self.editor = None;
                    self.offset = 0;
                    self.expanded = None;
                }
            }
            Settings => {
                self.settings = !self.settings;
                self.editor = None;
                self.reveal = false;
            }
            Enable => {
                let mut next = study.clone();
                next.online = !next.online;
                next.save()?;
                *study = next;
                link::enable(study.online);
            }
            Reveal => self.reveal = !self.reveal,
            Motion => {
                let mut next = study.clone();
                next.motion = !next.motion;
                next.save()?;
                *study = next;
            }
            _ => {}
        }
        Ok(())
    }

    pub fn feedback(&mut self, msg: &str) {
        self.note = msg.into();
    }

    pub unsafe fn external(hwnd: HWND, action: Action, study: &mut Study) -> DataResult<String> {
        match action {
            Action::Export => {
                if let Some(path) = choose(hwnd, true) {
                    if !path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("phx"))
                    {
                        return Err("Choose a .phx file.");
                    }
                    fs::write(path, study.agenda.seal(&study.code)?)
                        .map_err(|_| "Export failed.")?;
                    return Ok("Encrypted backup saved.".into());
                }
            }
            Action::Import => {
                if let Some(path) = choose(hwnd, false) {
                    let mut bytes = Vec::new();
                    fs::File::open(path)
                        .and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut bytes))
                        .map_err(|_| "Cannot open file.")?;
                    let incoming = Agenda::open(&bytes, &study.code)?;
                    study.snapshot_before_restore()?;
                    let n = study.restore_backup(incoming)?;
                    study.save()?;
                    return Ok(format!("Changes merged: {n}"));
                }
            }
            Action::Rotate => {
                if MessageBoxW(
                    Some(hwnd),
                    w!("Revoke the paired phone and change the private code? Earlier backups require the old code."),
                    w!("Phoenix"),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
                ) == IDYES
                {
                    study.code = token();
                    study.phone.clear();
                    study.online = false;
                    study.save()?;
                    link::enable(false);
                    return Ok("Pairing reset. Sync is off.".into());
                }
            }
            _ => {}
        }
        Ok(String::new())
    }

    pub fn render_tab(&mut self, active: usize, w: f32, h: f32, study: &Study) {
        let mut s = Scene::new();
        let now = Local::now();
        let bounds = views::build_shell(self, &mut s, active, w, h, study, now);
        match active {
            0 => views::build_command(self, &mut s, bounds, study, now),
            1 => self.layout_timeline(&mut s, bounds, study),
            2 => views::build_academics(self, &mut s, bounds, study),
            3 => views::build_briefing(self, &mut s, bounds, study, now),
            _ => views::build_settings(self, &mut s, bounds, study),
        }
        self.scene = s;
    }

    fn layout_timeline(&mut self, s: &mut Scene, bounds: (f32, f32, f32, f32), study: &Study) {
        use Action::*;
        let (mx, my, mw, mh) = bounds;
        let gap = theme::PANEL_GAP;
        let split_w = (mw * 0.56).min(mw - gap - 320.);
        let end = mx + split_w;
        let side = end + gap;
        let sw = mw - split_w - gap;

        let clock = Local::now();
        let today = clock.date_naive();
        let now = clock.format("%H:%M").to_string();
        let items = &study.agenda.entries;
        let date = self.day.to_string();
        let mut rows: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(_, e)| e.date == date && visible_session(e, items))
            .collect();
        rows.sort_by(|a, b| a.1.time.cmp(&b.1.time));
        self.offset = self.offset.min(rows.len().saturating_sub(1));
        if let Some(index) = self.expanded {
            if let Some(position) = rows.iter().position(|row| row.0 == index) {
                let preceding = ((mh - 220.).max(0.) / 62.) as usize;
                self.offset = self
                    .offset
                    .max(position.saturating_sub(preceding))
                    .min(position);
            }
        }

        // Left pane: Day Timeline card
        let timeline = s.tiles.len();
        s.card(
            mx,
            my,
            split_w,
            mh,
            16.,
            theme::GLASS,
            0.90,
            theme::BORDER,
            0.10,
            Idle,
        );
        s.label_bold(
            mx + 18.,
            my + 14.,
            split_w - 110.,
            theme::HEADING,
            theme::TEXT_PRIMARY,
            self.day.format("%B %-d").to_string(),
        );
        s.button(end - 86., my + 13., 32., 28., "‹", Week(-1), false);
        s.button(end - 48., my + 13., 32., 28., "›", Week(1), false);

        s.lane = 1;
        let monday = self.day - Days::new(self.day.weekday().num_days_from_monday() as u64);
        let strip_x = mx + 14.;
        let strip_w = split_w - 28.;
        let cell = strip_w / 7.;
        for i in 0..7 {
            let day = monday + Days::new(i);
            let x = strip_x + i as f32 * cell;
            let selected = day == self.day;
            s.card(
                x + 3.,
                my + 50.,
                cell - 6.,
                50.,
                11.,
                if selected {
                    theme::SKY_BRIGHT
                } else {
                    theme::SURFACE
                },
                if selected { 0.94 } else { 0.72 },
                if day == today && !selected {
                    theme::AMBER
                } else if selected {
                    theme::SKY
                } else {
                    theme::BORDER
                },
                if day == today || selected { 0.65 } else { 0.08 },
                Date(day),
            );
            s.mono_center(
                x,
                my + 55.,
                cell,
                14.,
                theme::CAPTION,
                if selected {
                    theme::BG
                } else {
                    theme::TEXT_DIM
                },
                day.format("%a").to_string().to_uppercase(),
            );
            s.bold_center(
                x,
                my + 72.,
                cell,
                20.,
                16.,
                if selected {
                    theme::BG
                } else if day == today {
                    theme::AMBER_CREAM
                } else {
                    theme::TEXT_PRIMARY
                },
                day.day().to_string(),
            );
        }

        s.lane = 0;
        let bar_y = my + 112.;
        s.mono_label(
            mx + 18.,
            bar_y + 5.,
            split_w - 178.,
            theme::CAPTION,
            theme::TEXT_DIM,
            format!("{} REMAINING", rows.iter().filter(|(_, e)| !e.done).count()),
        );
        s.button(end - 156., bar_y, 68., 26., "Today", Date(today), false);
        s.button(end - 82., bar_y, 30., 26., "↑", Scroll(-1), false);
        s.button(end - 46., bar_y, 30., 26., "↓", Scroll(1), false);

        let mut y = bar_y + 36.;
        let bottom_limit = my + mh - 14.;
        let mut marked = self.day != today;

        for (i, e) in rows.iter().skip(self.offset).copied() {
            if !marked && e.time >= now {
                s.mono_label(mx + 18., y, 92., theme::CAPTION, theme::AMBER_CREAM, format!("{now} · NOW"));
                s.rect(
                    mx + 114.,
                    y + 7.,
                    split_w - 132.,
                    1.,
                    0.,
                    theme::AMBER,
                    0.55,
                    Idle,
                );
                y += 22.;
                marked = true;
            }
            let expanded = self.expanded == Some(i);
            let row_h = if expanded { 88. } else { 52. };
            if y + row_h > bottom_limit {
                break;
            }
            let tint = match e.kind.as_str() {
                "deadline" | "assignment" | "exam" | "lab" | "submission" => theme::AMBER,
                "class" => theme::SKY_BRIGHT,
                _ => theme::SKY,
            };
            let card_x = mx + 72.;
            let card_w = (end - 14. - card_x).max(160.);
            s.mono_label(mx + 18., y + 17., 48., 13., theme::TEXT_DIM, &e.time);
            s.lane = 1;
            s.card(
                card_x,
                y,
                card_w,
                row_h,
                11.,
                theme::SURFACE,
                if e.done { 0.48 } else { 0.86 },
                if !e.done { tint } else { theme::BORDER },
                if e.done { 0.06 } else { 0.22 },
                Expand(i),
            );
            s.rect(
                card_x,
                y + 12.,
                3.,
                28.,
                1.5,
                tint,
                if e.done { 0.35 } else { 0.95 },
                Idle,
            );
            let prefix = if e.kind.is_empty() {
                "TASK".to_string()
            } else if e.kind == "class" {
                format!("CLASS · {} · {}m", e.subject, e.minutes)
            } else if e.subject.is_empty() {
                e.kind.to_uppercase()
            } else {
                format!("{} · {}", e.kind.to_uppercase(), e.subject)
            };
            s.mono_label(card_x + 13., y + 8., card_w - 58., theme::CAPTION, tint, prefix);
            s.label_bold(
                card_x + 13.,
                y + 24.,
                card_w - 58.,
                15.,
                if e.done {
                    theme::TEXT_DIM
                } else {
                    theme::TEXT_PRIMARY
                },
                &e.title,
            );
            s.lane = 3;
            s.button(
                end - 48.,
                y + 11.,
                30.,
                30.,
                if e.done { "✓" } else { "○" },
                Done(i),
                e.done,
            );
            if expanded {
                s.lane = 2;
                s.button(card_x + 13., y + 50., 100., 28., "Edit block", Edit(i), false);
                s.mono_label(
                    card_x + 124.,
                    y + 56.,
                    (card_w - 138.).max(1.),
                    theme::CAPTION,
                    theme::TEXT_DIM,
                    &e.date,
                );
            }
            s.lane = 0;
            y += row_h + 8.;
        }

        if !marked && y + 22. < bottom_limit {
            s.mono_label(mx + 18., y, 92., theme::CAPTION, theme::AMBER_CREAM, format!("{now} · NOW"));
            s.rect(
                mx + 114.,
                y + 7.,
                split_w - 132.,
                1.,
                0.,
                theme::AMBER,
                0.55,
                Idle,
            );
            y += 24.;
        }
        if rows.is_empty() {
            s.label(
                mx + 18.,
                y + 14.,
                split_w - 36.,
                14.,
                theme::TEXT_DIM,
                "Nothing scheduled for this day",
            );
            s.button(mx + 18., y + 44., 146., 34., "+ Add session", Add, true);
        }

        s.fit_panel(timeline, 16.);

        // Right pane: Month Calendar + Upcoming OR Active Editor
        let sidebar = s.tiles.len();
        s.card(
            side,
            my,
            sw,
            mh,
            16.,
            theme::GLASS,
            0.90,
            theme::BORDER,
            0.10,
            Idle,
        );
        let pad_side = side + 16.;
        let inner_sw = sw - 32.;
        let inner_right = pad_side + inner_sw;

        if let Some(ed) = &self.editor {
            s.lane = 2;
            s.label_bold(
                pad_side,
                my + 15.,
                inner_sw - 40.,
                19.,
                theme::TEXT_PRIMARY,
                if ed.course.is_some() {
                    "AISAT · CSE 2026 / S2"
                } else if ed.original.is_some() {
                    "Edit session"
                } else {
                    "New session"
                },
            );
            s.button(inner_right - 30., my + 12., 30., 28., "×", Cancel, false);

            let field = |s: &mut Scene, i: usize, x: f32, fy: f32, ww: f32, name: &str| {
                let focused = ed.focus == Field(i);
                s.mono_label(
                    x,
                    fy,
                    ww,
                    theme::CAPTION,
                    if focused {
                        theme::SKY
                    } else {
                        theme::TEXT_DIM
                    },
                    name,
                );
                s.card(
                    x,
                    fy + 17.,
                    ww,
                    34.,
                    9.,
                    theme::SURFACE,
                    0.94,
                    if focused {
                        theme::SKY_BRIGHT
                    } else {
                        theme::BORDER
                    },
                    if focused { 0.65 } else { 0.14 },
                    Field(i),
                );
                let v = &ed.values[i];
                let shown = if focused && !ed.replace {
                    let count = ((ww - 24.) / 8.6) as usize;
                    format!(
                        "{}│",
                        v.chars()
                            .skip(v.chars().count().saturating_sub(count))
                            .collect::<String>()
                    )
                } else {
                    v.clone()
                };
                s.label(x + 11., fy + 23., ww - 20., theme::BODY, theme::TEXT_PRIMARY, shown);
            };

            if let Some(i) = ed.course {
                let Course(code, name, weight, cia) = COURSES[i];
                s.button(pad_side, my + 49., 32., 28., "<", CoursePage((i + 7) % 8), false);
                s.mono_center(
                    pad_side + 36.,
                    my + 49.,
                    inner_sw - 72.,
                    28.,
                    theme::CAPTION,
                    theme::SKY,
                    format!("{code} · {} cr", weight.max(1)),
                );
                s.button(
                    inner_right - 32.,
                    my + 49.,
                    32.,
                    28.,
                    ">",
                    CoursePage((i + 1) % 8),
                    false,
                );
                s.wrapped(
                    pad_side,
                    my + 84.,
                    inner_sw,
                    36.,
                    theme::BODY,
                    theme::TEXT_PRIMARY,
                    name,
                );
                field(s, 0, pad_side, my + 126., inner_sw, "FACULTY");
                for (j, label) in ["ATTENDED", "HELD", "DUTY"].iter().enumerate() {
                    field(
                        s,
                        j + 1,
                        pad_side + j as f32 * inner_sw / 3.,
                        my + 184.,
                        inner_sw / 3. - 4.,
                        label,
                    );
                }
                field(s, 4, pad_side, my + 242., inner_sw * 0.48, &format!("CIA / {cia}"));
                if weight > 0 {
                    field(
                        s,
                        5,
                        pad_side + inner_sw * 0.50,
                        my + 242.,
                        inner_sw * 0.50,
                        &format!("ESE / {}", 100 - cia),
                    );
                }
                let (status, gp) = estimate(i, &ed.values).unwrap_or_else(|e| (e.into(), None));
                s.mono_label(pad_side, my + 302., inner_sw, theme::CAPTION, theme::AMBER_CREAM, status);
                s.mono_label(
                    pad_side,
                    my + 324.,
                    inner_sw,
                    theme::CAPTION,
                    theme::SKY,
                    format!(
                        "{} · GP {}",
                        projection(items, i, &ed.values),
                        gp.map_or("—".into(), |v| v.to_string())
                    ),
                );
                s.button(
                    pad_side,
                    my + 354.,
                    inner_sw * 0.42,
                    35.,
                    "PDF folder",
                    CourseFiles(i),
                    false,
                );
                s.button(
                    pad_side + inner_sw * 0.45,
                    my + 354.,
                    inner_sw * 0.55,
                    35.,
                    "Save course",
                    Save,
                    true,
                );
            } else {
                s.button(
                    pad_side,
                    my + 49.,
                    inner_sw * 0.14,
                    32.,
                    "<",
                    Kind(0),
                    false,
                );
                s.button(
                    pad_side + inner_sw * 0.16,
                    my + 49.,
                    inner_sw * 0.68,
                    32.,
                    if ed.kind == 0 {
                        "Task"
                    } else {
                        TYPE[ed.kind]
                    },
                    TypeLabel,
                    true,
                );
                s.button(
                    pad_side + inner_sw * 0.86,
                    my + 49.,
                    inner_sw * 0.14,
                    32.,
                    ">",
                    Kind(1),
                    false,
                );

                let title_label = match ed.kind {
                    0 => "TASK TITLE",
                    1 => "CLASS TITLE (blank uses Lecture)",
                    _ => "SESSION TITLE",
                };
                field(s, 0, pad_side, my + 90., inner_sw, title_label);
                if ed.title_error {
                    s.label(
                        pad_side,
                        my + 143.,
                        inner_sw,
                        theme::CAPTION,
                        theme::CORAL,
                        if ed.kind == 0 {
                            "Enter a task title (1-80 characters)."
                        } else {
                            "Enter a session title."
                        },
                    );
                }
                let mut fy = my + if ed.title_error { 164. } else { 150. };
                if ed.kind != 0 && TYPE[ed.kind] != "holiday" {
                    field(s, 1, pad_side, fy, inner_sw, "S2 SUBJECT");
                    let chip_y = fy + 55.;
                    for (i, c) in COURSES.iter().enumerate() {
                        s.button(
                            pad_side + (i % 4) as f32 * inner_sw / 4.,
                            chip_y + (i / 4) as f32 * 26.,
                            inner_sw / 4. - 3.,
                            22.,
                            c.0.get(4..).unwrap_or(c.0),
                            Subject(i),
                            ed.values[1] == c.0,
                        );
                    }
                    fy += 112.;
                }
                if ed.kind == 1 {
                    field(s, 2, pad_side, fy, inner_sw * 0.36, "TIME");
                    field(s, 4, pad_side + inner_sw * 0.38, fy, inner_sw * 0.30, "MINUTES");
                    if ed.original.is_none() {
                        field(s, 3, pad_side + inner_sw * 0.70, fy, inner_sw * 0.30, "WEEKS");
                    }
                } else if TYPE[ed.kind] != "holiday" {
                    field(s, 2, pad_side, fy, inner_sw * 0.49, "TIME / 24H");
                    field(s, 4, pad_side + inner_sw * 0.51, fy, inner_sw * 0.49, "MINUTES");
                } else {
                    field(s, 2, pad_side, fy, inner_sw * 0.50, "TIME / 24H");
                }
                s.button(
                    pad_side,
                    fy + 60.,
                    if ed.original.is_some() {
                        inner_sw * 0.49
                    } else {
                        inner_sw
                    },
                    35.,
                    &format!("Save · {}", self.day.format("%e %b")),
                    Save,
                    true,
                );
                if let Some(orig) = ed.original.as_ref() {
                    s.button(
                        pad_side + inner_sw * 0.51,
                        fy + 60.,
                        inner_sw * 0.49,
                        35.,
                        "Delete",
                        Delete,
                        false,
                    );
                    if !orig.series_id.is_empty() {
                        s.button(
                            pad_side,
                            fy + 102.,
                            inner_sw,
                            30.,
                            "Cancel this & future",
                            CancelSeries,
                            false,
                        );
                    }
                }
            }
            if let Some(t) = s.tiles.iter().find(|t| t.action == ed.focus) {
                let (x, y, w, h) = (t.x, t.y, t.w, t.h);
                s.rect(x + 4., y + h - 3., w - 8., 2.5, 1.25, 0xffffff, 1., Idle);
            }
        } else {
            let first = self.day.with_day(1).unwrap();
            let offset = first.weekday().num_days_from_monday();
            s.button(pad_side, my + 13., 30., 28., "‹", Month(-1), false);
            s.bold_center(
                pad_side + 36.,
                my + 13.,
                inner_sw - 72.,
                28.,
                16.,
                theme::TEXT_PRIMARY,
                first.format("%B %Y").to_string(),
            );
            s.button(inner_right - 30., my + 13., 30., 28., "›", Month(1), false);

            let unit = inner_sw / 7.;
            for (i, name) in "MTWTFSS".chars().enumerate() {
                s.mono_center(
                    pad_side + i as f32 * unit,
                    my + 48.,
                    unit,
                    18.,
                    theme::CAPTION,
                    theme::TEXT_DIM,
                    name.to_string(),
                );
            }
            for i in 0..31u32 {
                let d = first + Days::new(i as u64);
                if d.month() != first.month() {
                    break;
                }
                let xx = pad_side + ((i + offset) % 7) as f32 * unit;
                let yy = my + 68. + ((i + offset) / 7) as f32 * 30.;
                let selected = d == self.day;
                s.card(
                    xx + 3.,
                    yy,
                    unit - 6.,
                    27.,
                    13.5,
                    if selected {
                        theme::SKY_BRIGHT
                    } else {
                        theme::BORDER
                    },
                    if selected { 0.94 } else { 0. },
                    if d == today && !selected {
                        theme::AMBER
                    } else {
                        theme::SKY
                    },
                    if d == today && !selected { 0.7 } else { 0. },
                    Date(d),
                );
                s.mono_center(
                    xx,
                    yy,
                    unit,
                    27.,
                    13.,
                    if selected {
                        theme::BG
                    } else if d == today {
                        theme::AMBER_CREAM
                    } else {
                        theme::TEXT_PRIMARY
                    },
                    d.day().to_string(),
                );
            }
            // Follow the last occupied week, including four- and five-week months.
            let last = (first + Months::new(1)) - Days::new(1);
            let weeks = (offset + last.day()).div_ceil(7);
            let cup_y = my + 78. + weeks as f32 * 30.;
            s.mono_label(
                pad_side,
                cup_y + 5.,
                inner_sw - 96.,
                theme::CAPTION,
                theme::TEXT_DIM,
                "COMING UP",
            );
            s.button(inner_right - 84., cup_y, 84., 26., "+ Add", Add, true);

            let mut pos = cup_y + 36.;
            let today_iso = today.to_string();
            for e in items
                .iter()
                .filter(|e| visible_session(e, items) && upcoming(e, &date, &today_iso, &now))
                .take(5)
            {
                if pos + 44. > my + mh - 28. {
                    break;
                }
                if let Ok(d) = NaiveDate::parse_from_str(&e.date, "%Y-%m-%d") {
                    s.card(
                        pad_side,
                        pos,
                        inner_sw,
                        44.,
                        10.,
                        theme::SURFACE,
                        0.76,
                        theme::BORDER,
                        0.08,
                        Date(d),
                    );
                    s.mono_label(
                        pad_side + 11.,
                        pos + 5.,
                        inner_sw - 22.,
                        theme::CAPTION,
                        theme::SKY,
                        format!(
                            "{} · {} · {} {}",
                            d.format("%a %e %b"),
                            e.time,
                            if d == today {
                                "Today".into()
                            } else {
                                format!("+{}d", (d - today).num_days())
                            },
                            e.kind
                        ),
                    );
                    s.label(
                        pad_side + 11.,
                        pos + 21.,
                        inner_sw - 22.,
                        theme::BODY,
                        theme::TEXT_PRIMARY,
                        &e.title,
                    );
                    pos += 50.;
                }
            }
        }

        let end_y = s.fit_panel(sidebar, if self.note.is_empty() { 16. } else { 40. });
        if !self.note.is_empty() {
            s.mono_label(
                pad_side,
                end_y - 28.,
                inner_sw,
                theme::CAPTION,
                theme::AMBER_CREAM,
                &self.note,
            );
        }
    }
}


#[cfg(test)]
mod planner_regressions {
    use super::*;

    #[test]
    fn upcoming_skips_history_and_the_selected_timeline() {
        let mut e = Entry::new("Task", "2026-12-20", "12:00").unwrap();
        let show = |e: &Entry| upcoming(e, "2026-12-01", "2026-12-21", "12:00");
        assert!(!show(&e));
        e.date = "2026-12-21".into();
        assert!(!show(&e));
        e.time = "12:01".into();
        assert!(show(&e));
        e.date = "2026-12-22".into();
        assert!(show(&e));
        assert!(!upcoming(&e, "2026-12-22", "2026-12-21", "12:00"));
        e.done = true;
        assert!(!show(&e));
    }

    #[test]
    fn task_tab_order_and_reverse_activation() {
        use Action::*;
        let mut c = Calendar::default();
        let mut data = Study::default();
        c.act(Add, &mut data).unwrap();
        c.render_tab(1, 1100., 700., &data);
        for expected in [Field(2), Field(4), Save, Cancel, Kind(0), TypeLabel, Kind(1), Field(0)] {
            c.tab(false);
            assert!(c.editor.as_ref().unwrap().focus == expected);
        }
        assert!(!c.dirty());
        c.tab(true);
        assert!(c.activate(true) == Kind(1));
        c.act(c.activate(false), &mut data).unwrap();
        assert!(c.dirty());
        c.render_tab(1, 1100., 700., &data);
        assert!(c.scene.tiles.iter().any(|t| t.text.contains("Lecture")));
        c.tab(false);
        c.tab(false);
        c.tab(false);
        assert!(c.activate(true) == Subject(0));
    }

    #[test]
    fn editing_non_class_preserves_and_updates_minutes() {
        let mut data = Study::default();
        let mut task = Entry::new("Discrete review", "2026-12-28", "10:00").unwrap();
        task.minutes = 25;
        let mut exam = Entry::new("Physics quiz", "2026-12-29", "14:00").unwrap();
        exam.kind = "exam".into();
        exam.subject = "A205PHT02".into();
        exam.minutes = 90;
        data.agenda.entries = vec![task, exam];

        let mut c = Calendar::default();
        c.day = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        c.act(Action::Edit(0), &mut data).unwrap();
        let ed = c.editor.as_ref().unwrap();
        assert_eq!(ed.values[4], "25");
        let mut next = data.clone();
        ed.apply(c.day, &mut next).unwrap();
        assert_eq!(next.agenda.entries[0].minutes, 25);

        c.day = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
        c.act(Action::Edit(1), &mut data).unwrap();
        assert_eq!(c.editor.as_ref().unwrap().values[4], "90");
        c.act(Action::Field(4), &mut data).unwrap();
        c.character(b'7' as u16);
        c.character(b'5' as u16);
        let mut edited = data.clone();
        c.editor.as_ref().unwrap().apply(c.day, &mut edited).unwrap();
        assert_eq!(edited.agenda.entries[1].minutes, 75);
    }

    #[test]
    fn invalid_task_keeps_the_form_and_refocuses_title() {
        let mut c = Calendar::default();
        let mut data = Study::default();
        c.act(Action::Add, &mut data).unwrap();
        c.character(32);
        assert!(c.dirty());
        c.act(Action::Save, &mut data).unwrap();
        assert!(data.agenda.entries.is_empty());
        assert!(c.editor.as_ref().unwrap().focus == Action::Field(0));
        c.render_tab(1, 1100., 700., &data);
        assert!(c.scene.tiles.iter().any(|t| t.text.contains("task title")));
        c.character(65);
        assert!(!c.editor.as_ref().unwrap().title_error);
    }

    #[test]
    fn visible_session_skips_academic_and_holiday_classes() {
        let mut class_row = Entry::new("Lecture", "2026-12-03", "10:00").unwrap();
        class_row.kind = "class".into();
        class_row.subject = "A205MAT01".into();
        let mut holiday = Entry::new("Off", "2026-12-03", "00:00").unwrap();
        holiday.kind = "holiday".into();
        holiday.subject = "Campus".into();
        let mut record = class_row.clone();
        record.kind = "academic".into();
        let entries = vec![class_row.clone(), holiday.clone(), record.clone()];
        assert!(!visible_session(&record, &entries));
        assert!(!visible_session(&class_row, &entries));
        assert!(visible_session(&holiday, &entries));
        let done_holiday = vec![class_row.clone(), {
            let mut h = holiday;
            h.toggle();
            h
        }];
        assert!(visible_session(&class_row, &done_holiday));
    }

    #[test]
    fn removal_survives_reload_and_phone_sync_via_tombstone() {
        let mut data = Study::default();
        data.online = true;
        data.phone = "paired".into();
        let code = data.code.clone();
        let entry = Entry::new("Sample", "2026-12-03", "10:00").unwrap();
        data.agenda.entries.push(entry.clone());
        let backup = data.agenda.clone();
        let mut old = serde_json::to_value(&data).unwrap();
        old.as_object_mut().unwrap().remove("removed_on_pc");
        let mut data: Study = serde_json::from_value(old).unwrap();
        let mut stale = entry.clone();
        stale.toggle();
        assert!(data.remove_local(&stale).is_err());
        data.remove_local(&entry).unwrap();
        let mut data: Study = serde_json::from_slice(&serde_json::to_vec(&data).unwrap()).unwrap();
        assert_eq!(data.agenda.active_entries().count(), 0);
        assert!(data.agenda.entries[0].deleted);
        assert_eq!(data.agenda.entries[0].rev, entry.rev + 1);
        assert_eq!(data.merge_phone(backup).unwrap(), 0);
        assert_eq!(data.agenda.active_entries().count(), 0);
        assert!(data.online && data.phone == "paired" && data.code == code);

        // Higher revision explicitly restores the entry.
        let mut restored = entry.clone();
        restored.rev = entry.rev + 2;
        restored.stamp = phoenix_study::token();
        assert_eq!(
            data.restore_backup(Agenda {
                entries: vec![restored.clone()],
                ..Default::default()
            })
            .unwrap(),
            1
        );
        assert_eq!(data.agenda.active_entries().count(), 1);
        assert_eq!(data.agenda.entries[0], restored);
    }
}
