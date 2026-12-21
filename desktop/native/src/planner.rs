use crate::semester::*;
use crate::{link, store::Study};
use chrono::{Datelike, Days, Local, Months, NaiveDate};
use phoenix_study::{token, Agenda, DataResult, Entry, LIMIT};
use std::{fs, io::Read, path::PathBuf};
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

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    None,
    Date(NaiveDate),
    Week(i32),
    Month(i32),
    Scroll(i32),
    Expand(usize),
    Done(usize),
    Edit(usize),
    Budget(u16),
    Another,
    Pause,
    Add,
    Cancel,
    Field(usize),
    Kind(usize),
    TypeLabel,
    Delete,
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
    pub text: String,
    pub size: f32,
    pub fg: u32,
    pub center: bool,
    pub action: Action,
    pub lane: u8,
}
pub struct Scene {
    pub tiles: Vec<Tile>,
    lane: u8,
}
impl Scene {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32, a: f32, action: Action) {
        self.tiles.push(Tile {
            x,
            y,
            w,
            h,
            radius: r,
            color: c,
            opacity: a,
            text: String::new(),
            size: 0.,
            fg: 0,
            center: false,
            action,
            lane: self.lane,
        });
    }
    fn label(&mut self, x: f32, y: f32, w: f32, size: f32, fg: u32, text: impl Into<String>) {
        self.tiles.push(Tile {
            x,
            y: y - size * 0.8,
            w,
            h: size * 1.6,
            radius: 0.,
            color: 0,
            opacity: 0.,
            text: text.into(),
            size,
            fg,
            center: false,
            action: Action::None,
            lane: self.lane,
        });
    }
    fn button(&mut self, x: f32, y: f32, w: f32, h: f32, text: &str, action: Action, on: bool) {
        self.rect(
            x,
            y,
            w,
            h,
            h / 2.,
            if on { 0x6f17e2 } else { 0xc9b6ff },
            if on { 1. } else { 0.09 },
            action,
        );
        self.label(
            x,
            y + h / 2.,
            w,
            if text == "+" { 26. } else { 14. },
            0xf6f1ff,
            text,
        );
        self.tiles.last_mut().unwrap().center = true;
    }
    pub fn hit(&self, x: f32, y: f32) -> Action {
        self.tiles
            .iter()
            .rev()
            .find(|t| {
                t.action != Action::None && x >= t.x && x < t.x + t.w && y >= t.y && y < t.y + t.h
            })
            .map(|t| t.action)
            .unwrap_or(Action::None)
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
const VIOLET: u32 = 0xc6a4ff;
const DIM: u32 = 0xc5bad4;
const WHITE: u32 = 0xfaf8ff;
pub fn visible_session(e: &Entry, entries: &[Entry]) -> bool {
    e.kind != "academic" && !(matches!(e.kind.as_str(), "class" | "predicted")
        && entries.iter().any(|h| h.kind == "holiday" && !h.done && h.date == e.date))
}

fn upcoming(entry: &Entry, selected: &str, today: &str, now: &str) -> bool {
    // The selected day has its own timeline. Badges always count from today.
    !entry.done && entry.date.as_str() > selected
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
            next.agenda.merge(Agenda { entries: vec![row] })?;
            return Ok(());
        }
        let [name, subject, time, weeks, length, _] = &self.values;
        let kind = TYPE[self.kind];
        let minutes = if kind == "class" {
            length
                .parse::<u16>()
                .ok()
                .filter(|n| (1..=720).contains(n))
                .ok_or("Choose a duration of 1–720 minutes.")?
        } else {
            45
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
            next.agenda.merge(Agenda { entries: vec![row] })?;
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
    paused: bool,
    offset: usize,
    expanded: Option<usize>,
    editor: Option<Editor>,
    pub settings: bool,
    reveal: bool,
    note: String,
    pub direction: f32,
    pub changed: f32,
    pub scene: Scene,
}
impl Default for Calendar {
    fn default() -> Self {
        Self {
            choice: 0,
            paused: true,
            day: Local::now().date_naive(),
            offset: 0,
            expanded: None,
            editor: None,
            settings: false,
            reveal: false,
            note: String::new(),
            direction: 1.,
            changed: -1.,
            scene: Scene {
                tiles: vec![],
                lane: 0,
            },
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
    pub fn reset(&mut self) {
        self.editor = None;
        self.settings = false;
        self.reveal = false;
        self.note.clear();
        self.expanded = None;
        self.offset = 0;
    }
    pub fn select(&mut self, day: NaiveDate) {
        if (2000..=2099).contains(&day.year()) {
            self.direction = if day < self.day { -1. } else { 1. };
            self.day = day;
            self.offset = 0;
            self.expanded = None;
        }
    }
    pub fn dirty(&self) -> bool {
        self.editor.as_ref().is_some_and(|e| e.values != e.initial.0 || e.kind != e.initial.1)
    }
    pub fn tab(&mut self, reverse: bool) {
        let Some(ed) = self.editor.as_mut() else { return };
        let controls: Vec<_> = self.scene.tiles.iter().map(|t| t.action)
            .filter(|a| matches!(a, Action::Cancel | Action::Kind(_) | Action::TypeLabel |
                Action::Field(_) | Action::Subject(_) | Action::Save | Action::Delete |
                Action::CourseFiles(_) | Action::CoursePage(_))).collect();
        let n = controls.len();
        if n == 0 { return }
        let i = controls.iter().position(|a| *a == ed.focus).unwrap_or(0);
        ed.focus_on(controls[if reverse { (i+n-1)%n } else { (i+1)%n }]);
    }
    pub fn activate(&self, space: bool) -> Action {
        match self.editor.as_ref().map(|e| e.focus) {
            Some(Action::Field(_)) if !space => Action::Save,
            Some(Action::Field(_)) | None => Action::None,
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
            Budget(n) => {
                let mut next=study.clone();
                next.focus_minutes=n;
                next.save()?;
                *study=next;
                self.choice=0;
                self.paused=false;
            }
            Another => self.choice=self.choice.wrapping_add(1),
            Pause => self.paused=!self.paused,
            Date(day) => self.select(day),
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
                self.expanded = Option::None;
            }
            Expand(i) => {
                self.expanded = if self.expanded == Some(i) {
                    Option::None
                } else {
                    Some(i)
                }
            }
            Done(i) => {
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
                self.editor = Some(Editor::new(Option::None));
                self.settings = false;
            }
            Cancel => {
                self.editor = Option::None;
                self.settings = false;
                self.reveal = false;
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
            CourseFiles(i) => {
                let dir = crate::materials::directory(COURSES[i].0)
                    .ok_or("Cannot open the subject folder.")?;
                let windows = std::env::var_os("SystemRoot").ok_or("Cannot locate Explorer.")?;
                std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
                    .arg(dir)
                    .spawn()
                    .map_err(|_| "Cannot open Explorer.")?;
            }
            CoursePage(i) => {
                let mut ed = Editor::new(Option::None);
                ed.course = Some(i);
                ed.original = record(&study.agenda.entries, i).cloned();
                ed.values = fields(ed.original.as_ref());
                ed.initial = (ed.values.clone(), ed.kind);
                self.editor = Some(ed);
                self.settings = false;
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
                    self.editor = Option::None;
                    self.offset = 0;
                    self.expanded = Option::None;
                }
            }
            Settings => {
                self.settings = !self.settings;
                self.editor = Option::None;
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
        match action{
 Action::Export=>{
 if let Some(path)=choose(hwnd,true){
 if !path.extension().is_some_and(|s|s.eq_ignore_ascii_case("phx")){return Err("Choose a .phx file.");}
 fs::write(path,study.agenda.seal(&study.code)?).map_err(|_|"Export failed.")?;
 return Ok("Encrypted backup saved.".into());
 }}
 Action::Import=>{
 if let Some(path)=choose(hwnd,false){
 let mut bytes=Vec::new();
 fs::File::open(path).and_then(|f|f.take(LIMIT as u64+1).read_to_end(&mut bytes)).map_err(|_|"Cannot open file.")?;
 let n=study.restore_backup(Agenda::open(&bytes,&study.code)?)?;
 study.save()?;
 return Ok(format!("Changes merged: {n}"));
 }}
 Action::Rotate=>{
 if MessageBoxW(Some(hwnd),w!("Revoke the paired phone and change the private code? Earlier backups require the old code."),w!("Phoenix"),MB_YESNO|MB_DEFBUTTON2|MB_ICONWARNING)==IDYES{
 study.code=token();study.phone.clear();study.online=false;study.save()?;link::enable(false);
 return Ok("Pairing reset. Sync is off.".into());
 }}
 _=>{}
 }
        Ok(String::new())
    }
}
impl Calendar {
    pub fn layout(&mut self, w: f32, h: f32, study: &Study) {
        use Action::*;
        let mut s = Scene {
            tiles: vec![],
            lane: 0,
        };
        let left = w * 0.065;
        let split = w * 0.57;
        let right = w - left;
        let side = split + 32.;
        let sw = right - side;
        let end = split - 27.;
        let width = end - left;
        let clock = Local::now();
        let today = clock.date_naive();
        let now = clock.format("%H:%M").to_string();
        let items = &study.agenda.entries;
        let holidays: std::collections::HashSet<_> = items
            .iter()
            .filter(|e| e.kind == "holiday" && !e.done)
            .map(|e| &e.date)
            .collect();
        let visible = |e: &Entry| {
            e.kind != "academic"
                && !(matches!(e.kind.as_str(), "class" | "predicted") && holidays.contains(&e.date))
        };
        let date = self.day.to_string();
        let mut rows: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(_, e)| e.date == date && visible(e))
            .collect();
        rows.sort_by(|a, b| a.1.time.cmp(&b.1.time));
        self.offset = self.offset.min(rows.len().saturating_sub(1));
        if let Some(index) = self.expanded {
            if let Some(position) = rows.iter().position(|row| row.0 == index) {
                let preceding = ((h - 467.).max(0.) / 70.) as usize;
                self.offset = self
                    .offset
                    .max(position.saturating_sub(preceding))
                    .min(position);
            }
        }
        s.rect(0., 69., w, h - 171., 0., 0x040306, 0.80, None);
        s.rect(split, 84., 1., h - 207., 0., 0xffffff, 0.13, None);
        s.label(
            left,
            104.,
            width - 97.,
            32.,
            WHITE,
            self.day.format("%B %-d").to_string(),
        );
        s.button(end - 88., 85., 38., 36., "‹", Week(-1), false);
        s.button(end - 42., 85., 38., 36., "›", Week(1), false);
        s.lane = 1;
        let monday = self.day - Days::new(self.day.weekday().num_days_from_monday() as u64);
        let cell = width / 7.;
        for i in 0..7 {
            let day = monday + Days::new(i);
            let x = left + i as f32 * cell;
            let selected = day == self.day;
            s.rect(
                x + 2.,
                134.,
                cell - 4.,
                59.,
                19.,
                if selected { 0x6f17e2 } else { 0xffffff },
                if selected { 1. } else { 0.025 },
                Date(day),
            );
            s.label(
                x,
                149.,
                cell,
                10.,
                if selected { WHITE } else { DIM },
                day.format("%a").to_string().to_uppercase(),
            );
            s.tiles.last_mut().unwrap().center = true;
            s.label(
                x,
                174.,
                cell,
                18.,
                if day == today && !selected {
                    VIOLET
                } else {
                    WHITE
                },
                day.day().to_string(),
            );
            s.tiles.last_mut().unwrap().center = true;
        }
        s.lane = 0;
        s.label(
            left,
            216.,
            width - 180.,
            12.,
            DIM,
            format!("{} REMAINING", rows.iter().filter(|(_, e)| !e.done).count()),
        );
        s.button(end - 161., 201., 72., 30., "Today", Date(today), false);
        s.button(end - 81., 201., 35., 30., "↑", Scroll(-1), false);
        s.button(end - 40., 201., 35., 30., "↓", Scroll(1), false);
        let mut y = 241.;
        let mut marked = self.day != today;
        for (i, e) in rows.iter().skip(self.offset).copied() {
            if !marked && e.time >= now {
                s.label(left, y + 7., 92., 11., VIOLET, format!("{now} · NOW"));
                s.rect(
                    left + 86.,
                    y + 7.,
                    width - 86.,
                    1.,
                    0.,
                    0x9955ec,
                    0.85,
                    None,
                );
                y += 22.;
                marked = true;
            }
            if y + 58. > h - 105. {
                break;
            }
            let expanded = self.expanded == Some(i);
            let tint = match e.kind.as_str() {
                "deadline" | "assignment" | "exam" | "lab" | "submission" => 0xffab97,
                "class" => 0xb998ff,
                _ => 0x74dfc5,
            };
            let x = left + 59.;
            let row_h = if expanded { 99. } else { 58. };
            s.label(left, y + 29., 57., 13., DIM, &e.time);
            s.lane = 1;
            s.rect(
                x,
                y,
                end - x,
                row_h,
                17.,
                tint,
                if e.done { 0.06 } else { 0.15 },
                Expand(i),
            );
            s.rect(x, y + 15., 3., 28., 1.5, tint, 0.95, None);
            let prefix = if e.kind.is_empty() {
                "TASK".into()
            } else {
                if e.kind == "class" {
                    format!("CLASS   /   {}   ·   {} min", e.subject, e.minutes)
                } else {
                    format!("{}   /   {}", e.kind.to_uppercase(), e.subject)
                }
            };
            s.label(x + 15., y + 16., end - x - 72., 11., tint, prefix);
            s.label(
                x + 15.,
                y + 37.,
                end - x - 72.,
                16.,
                if e.done { DIM } else { WHITE },
                &e.title,
            );
            s.lane = 3;
            s.button(
                end - 42.,
                y + 13.,
                32.,
                32.,
                if e.done { "✓" } else { "○" },
                Done(i),
                e.done,
            );
            if expanded {
                s.lane = 2;
                s.button(x + 13., y + 56., 115., 31., "Edit session", Edit(i), false);
                s.label(
                    x + 145.,
                    y + 71.,
                    (end - x - 154.).max(1.),
                    12.,
                    DIM,
                    e.date.clone(),
                );
            }
            s.lane = 0;
            y += row_h + 9.;
        }
        if !marked && y + 19. < h - 105. {
            s.label(left, y + 7., 92., 11., VIOLET, format!("{now} · NOW"));
            s.rect(
                left + 86.,
                y + 7.,
                width - 86.,
                1.,
                0.,
                0x9955ec,
                0.85,
                None,
            );
            y += 29.;
        }
        if rows.is_empty() {
            s.label(left, y + 26., width, 20., DIM, "Nothing scheduled");
            s.button(left, y + 50., 158., 38., "Add a session  +", Add, false);
        }
        if let Some(ed) = &self.editor {
            s.lane = 2;
            s.label(
                side,
                96.,
                sw - 42.,
                21.,
                WHITE,
                if ed.course.is_some() {
                    "AISAT · CSE 2026 / S2"
                } else if ed.original.is_some() {
                    "Edit session"
                } else {
                    "New session"
                },
            );
            s.button(right - 32., 80., 32., 32., "×", Cancel, false);
            if ed.course.is_none() {
                s.button(
                    side,
                    125.,
                    sw * 0.14,
                    34.,
                    "<",
                    Kind(0),
                    false,
                );
                s.button(
                    side + sw * 0.15,
                    125.,
                    sw * 0.70,
                    34.,
                    if ed.kind == 0 { "Task" } else { TYPE[ed.kind] },
                    TypeLabel,
                    true,
                );
                s.button(
                    side + sw * 0.86,
                    125.,
                    sw * 0.14,
                    34.,
                    ">",
                    Kind(1),
                    false,
                );
            }
            let field = |s: &mut Scene, i: usize, x: f32, y: f32, ww: f32, name: &str| {
                let focused = ed.focus == Field(i);
                s.label(x, y, ww, 11., if focused { VIOLET } else { DIM }, name);
                s.rect(
                    x,
                    y + 13.,
                    ww,
                    37.,
                    12.,
                    if focused { 0x9b57fa } else { 0xffffff },
                    if focused { 0.27 } else { 0.07 },
                    Field(i),
                );
                let v = &ed.values[i];
                let shown = if focused && !ed.replace {
                    let count = ((ww - 32.) / 9.) as usize;
                    format!(
                        "{}│",
                        v.chars()
                            .skip(v.chars().count().saturating_sub(count))
                            .collect::<String>()
                    )
                } else {
                    v.clone()
                };
                s.label(x + 10., y + 31., ww - 17., 15., WHITE, shown);
            };
            if let Some(i) = ed.course {
                let Course(code, name, weight, cia) = COURSES[i];
                s.button(side, 118., 34., 30., "<", CoursePage((i + 7) % 8), false);
                s.button(
                    right - 34.,
                    118.,
                    34.,
                    30.,
                    ">",
                    CoursePage((i + 1) % 8),
                    false,
                );
                s.label(
                    side + 43.,
                    133.,
                    sw - 84.,
                    13.,
                    VIOLET,
                    format!("{code}  ·  {} cr", weight.max(1)),
                );
                let (a, b) = name.split_at(name.len().min(34));
                s.label(side, 161., sw, 13., WHITE, a);
                s.label(side, 177., sw, 13., WHITE, b);
                field(&mut s, 0, side, 192., sw, "FACULTY");
                for (j, label) in ["ATTENDED", "HELD", "DUTY INCL."].iter().enumerate() {
                    field(
                        &mut s,
                        j + 1,
                        side + j as f32 * sw / 3.,
                        250.,
                        sw / 3. - 4.,
                        label,
                    );
                }
                field(&mut s, 4, side, 309., sw * 0.48, &format!("CIA / {cia}"));
                if weight > 0 {
                    field(
                        &mut s,
                        5,
                        side + sw * 0.5,
                        309.,
                        sw * 0.5,
                        &format!("EST. ESE / {}", 100 - cia),
                    );
                }
                let (status, gp) =
                    estimate(i, &ed.values).unwrap_or_else(|e| (e.into(), Option::None));
                s.label(side, 376., sw, 13., VIOLET, status);
                s.label(
                    side,
                    397.,
                    sw,
                    13.,
                    WHITE,
                    format!(
                        "{}   ·   GP {}",
                        projection(items, i, &ed.values),
                        gp.map_or("—".into(), |v| v.to_string())
                    ),
                );
                s.button(
                    side,
                    409.,
                    sw * 0.42,
                    39.,
                    "PDF folder",
                    CourseFiles(i),
                    false,
                );
                s.button(
                    side + sw * 0.44,
                    409.,
                    sw * 0.56,
                    39.,
                    "Save course",
                    Save,
                    true,
                );
            } else {
                let title_label = match ed.kind {
                    0 => "TASK TITLE",
                    1 => "CLASS TITLE (blank uses Lecture)",
                    _ => "SESSION TITLE",
                };
                field(&mut s, 0, side, 179., sw, title_label);
                if ed.title_error {
                    s.label(side, 241., sw, 15., 0xffbcae, if ed.kind == 0 {
                        "Enter a task title (1-80 characters)."
                    } else { "Enter a session title." });
                }
                if ed.kind != 0 && TYPE[ed.kind] != "holiday" {
                    field(&mut s, 1, side, if ed.title_error { 258. } else { 248. }, sw, "S2 SUBJECT");
                    for (i, c) in COURSES.iter().enumerate() {
                        s.button(
                            side + (i % 4) as f32 * sw / 4.,
                            (if ed.title_error { 310. } else { 303. }) + (i / 4) as f32 * 24.,
                            sw / 4. - 3.,
                            22.,
                            &c.0[4..],
                            Subject(i),
                            ed.values[1] == c.0,
                        );
                    }
                }
                if ed.kind == 1 {
                    field(&mut s, 2, side, 353., sw * 0.36, "TIME");
                    field(&mut s, 4, side + sw * 0.38, 353., sw * 0.30, "MINUTES");
                    if ed.original.is_none() {
                        field(&mut s, 3, side + sw * 0.70, 353., sw * 0.30, "WEEKS");
                    }
                } else {
                    field(&mut s, 2, side, 353., sw * 0.47, "TIME  /  24H");
                }
                s.button(
                    side,
                    409.,
                    if ed.original.is_some() { sw * 0.49 } else { sw },
                    39.,
                    &format!("Save  ·  {}", self.day.format("%e %b")),
                    Save,
                    true,
                );
                if ed.original.is_some() {
                    s.button(side + sw * 0.51, 409., sw * 0.49, 39., "Delete from PC", Delete, false);
                }
            }
            if let Some(t) = s.tiles.iter().find(|t| t.action == ed.focus) {
                let (x,y,w,h) = (t.x,t.y,t.w,t.h);
                s.rect(x+3., y+h-4., w-6., 3., 1.5, 0xffffff, 1., None);
            }
        } else if self.settings {
            s.lane = 2;
            s.label(side, 94., sw - 38., 21., WHITE, "Devices");
            s.button(right - 32., 78., 32., 32., "×", Cancel, false);
            s.button(
                side,
                126.,
                sw,
                37.,
                if study.online {
                    "Turn off Tailscale sync"
                } else {
                    "Enable Tailscale sync"
                },
                Enable,
                study.online,
            );
            s.label(side, 184., sw, 13., VIOLET, link::status());
            s.label(
                side,
                210.,
                sw,
                13.,
                DIM,
                if study.phone.is_empty() {
                    "Pair once on Android → Devices".into()
                } else {
                    format!("Phone   {}", study.phone)
                },
            );
            s.button(
                side,
                228.,
                sw,
                32.,
                if self.reveal {
                    "Hide private code"
                } else {
                    "Show private code"
                },
                Reveal,
                false,
            );
            if self.reveal {
                s.label(side, 278., sw, 14., WHITE, &study.code[..16]);
                s.label(side, 297., sw, 14., WHITE, &study.code[16..]);
            }
            s.button(side, 315., sw, 32., "Revoke & change code", Rotate, false);
            s.button(
                side,
                358.,
                sw,
                32.,
                if study.motion {
                    "Waves  ·  On"
                } else {
                    "Waves  ·  Off"
                },
                Motion,
                false,
            );
            s.button(side, 403., sw / 2. - 4., 34., "Backup", Export, false);
            s.button(
                side + sw / 2. + 4.,
                403.,
                sw / 2. - 4.,
                34.,
                "Restore",
                Import,
                false,
            );
        } else {
            let first = self.day.with_day(1).unwrap();
            let offset = first.weekday().num_days_from_monday();
            s.button(side, 85., 35., 34., "‹", Month(-1), false);
            s.label(
                side + 37.,
                102.,
                sw - 74.,
                17.,
                WHITE,
                first.format("%B %Y").to_string(),
            );
            s.tiles.last_mut().unwrap().center = true;
            s.button(right - 35., 85., 35., 34., "›", Month(1), false);
            let unit = sw / 7.;
            for (i, name) in "MTWTFSS".chars().enumerate() {
                s.label(
                    side + i as f32 * unit,
                    143.,
                    unit,
                    11.,
                    DIM,
                    name.to_string(),
                );
                s.tiles.last_mut().unwrap().center = true;
            }
            for i in 0..31u32 {
                let d = first + Days::new(i as u64);
                if d.month() != first.month() {
                    break;
                }
                let xx = side + ((i + offset) % 7) as f32 * unit;
                let yy = 155. + ((i + offset) / 7) as f32 * 31.;
                s.rect(
                    xx + 1.,
                    yy,
                    unit - 2.,
                    30.,
                    14.,
                    0x6f17e2,
                    if d == self.day { 1. } else { 0. },
                    Date(d),
                );
                s.label(
                    xx,
                    yy + 15.,
                    unit,
                    14.,
                    if d == today { VIOLET } else { WHITE },
                    d.day().to_string(),
                );
                s.tiles.last_mut().unwrap().center = true;
            }
            s.label(side, 359., sw - 90., 17., WHITE, "Coming up");
            s.button(right - 88., 345., 88., 28., "S2", CoursePage(0), true);
            let mut pos = 386.;
            let today_iso = today.to_string();
            for e in items
                .iter()
                .filter(|e| visible(e) && upcoming(e, &date, &today_iso, &now))
                .take(3)
            {
                if pos + 34. > h - 104. {
                    break;
                }
                if let Ok(d) = NaiveDate::parse_from_str(&e.date, "%Y-%m-%d") {
                    s.rect(side, pos - 9., sw, 41., 0., 0, 0., Date(d));
                    s.label(
                        side,
                        pos,
                        sw,
                        11.,
                        VIOLET,
                        format!(
                            "{}  ·  {}  ·  {}  {}",
                            d.format("%a %e %b"),
                            e.time,
                            if d == today { "Today".into() } else { format!("+{}d", (d-today).num_days()) },
                            e.kind
                        ),
                    );
                    s.label(side, pos + 19., sw, 14., WHITE, &e.title);
                    pos += 46.;
                }
            }
        }
        s.lane = 0;
        if !self.note.is_empty() {
            s.label(side, 463., sw, 12., 0xffbcaa, &self.note);
        }
        if self.editor.is_none() {
            s.button(right - 54., h - 89., 54., 54., "+", Add, true);
        }
        self.scene = s;
    }
}
impl Calendar {
    pub fn synced(&mut self) {
        self.expanded = None;
    }
    pub fn hide_code(&mut self) {
        self.reveal = false;
    }
}

impl Calendar {
    pub fn home(&mut self,w:f32,h:f32,study:&Study) {
        use Action::*;
        let mut s=Scene{tiles:vec![],lane:2};
        let x=w*0.09;
        let y=((h-325.)*0.39).max(94.);
        let now=Local::now().naive_local();
        let today=now.date().to_string();
        let rows=&study.agenda.entries;
        let budget=match study.focus_minutes {0=>15,n=>n};
        let holidays:std::collections::HashSet<_>=rows.iter()
            .filter(|e|e.kind=="holiday" && !e.done).map(|e|&e.date).collect();
        let mut gap=i64::from(budget);
        let mut choices=Vec::new();
        for (i,e) in rows.iter().enumerate() {
            if matches!(e.kind.as_str(),"class"|"exam") {
                if e.kind=="class" && holidays.contains(&e.date){continue}
                let Ok(start)=chrono::NaiveDateTime::parse_from_str(
                    &format!("{} {}",e.date,e.time),"%Y-%m-%d %H:%M") else {continue};
                if now<start+chrono::Duration::minutes(e.minutes.into()) {
                    gap=gap.min((start-now).num_minutes().max(0));
                }
                if start<=now {continue}
            }
            let due=matches!(e.kind.as_str(),"deadline"|"assignment"|"lab"|"submission"|"exam");
            if e.done || !(due || e.kind.is_empty() && e.date<=today){continue}
            let priority=if due && e.date<=today {0} else if e.date==today {1} else if due {2} else {3};
            choices.push((priority,i,due));
        }
        choices.sort_by_key(|&(p,i,_)|{
            let e=&rows[i];
            (p,i64::from(e.minutes)>gap,&e.date,&e.time,&e.id)
        });
        s.label(x,y,w*0.8,34.,0xffffff,"What should I do now?");
        s.label(x,y+49.,500.,16.,0xdac8ff,now.format("%A, %d %B   /   %H:%M").to_string());
        for (i,n) in [5,15,30,60].into_iter().enumerate(){
            s.button(x+i as f32*95.,y+79.,85.,34.,&format!("{n} min"),Budget(n),budget==n);
        }
        if self.paused {
            s.label(x,y+160.,580.,21.,0xffffff,"Your time is yours. Pick a window when you’re ready.");
            s.button(x,y+205.,165.,40.,"Show suggestion",Pause,true);
        } else if gap<5 {
            s.label(x,y+160.,530.,23.,0xffffff,"Class or exam time. Leave this for later.");
        } else if let Some(&(_,i,due))=choices.get(self.choice%choices.len().max(1)){
            let e=&rows[i];
            s.label(x,y+157.,w*0.8,24.,0xffffff,&e.title);
            s.label(x,y+201.,w*0.8,16.,0xddc6ff,format!("{}  {} {} {}   ·   {} {} min",
                e.subject,if due {"Due"} else {""},e.date,e.time,
                if i64::from(e.minutes)>gap {"Start with"}else{""},gap.min(e.minutes.into())));
            s.button(x,y+238.,120.,39.,"Open task",Edit(i),true);
            if choices.len()>1 {s.button(x+130.,y+238.,147.,39.,"Something else",Another,false);}
            s.button(x+287.,y+238.,128.,39.,"Take a break",Pause,false);
        } else {
            s.label(x,y+160.,560.,22.,0xffffff,if rows.is_empty(){"Sync your agenda or add your first session."}else{"Nothing needs your time right now."});
            s.button(x,y+210.,130.,39.,"Add session",Add,true);
        }
        if !self.note.is_empty(){s.label(x,y+302.,520.,14.,0xffcca0,&self.note);}
        self.scene=s;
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
        c.layout(1100., 700., &data);
        for expected in [Field(2), Save, Cancel, Kind(0), TypeLabel, Kind(1), Field(0)] {
            c.tab(false);
            assert!(c.editor.as_ref().unwrap().focus == expected);
        }
        assert!(!c.dirty());
        c.tab(true);
        assert!(c.activate(true) == Kind(1));
        c.act(c.activate(false), &mut data).unwrap();
        assert!(c.dirty());
        c.layout(1100., 700., &data);
        assert!(c.scene.tiles.iter().any(|t| t.text.contains("Lecture")));
        c.tab(false);
        c.tab(false);
        c.tab(false);
        assert!(c.activate(true) == Subject(0));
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
        c.layout(1100., 700., &data);
        assert!(c.scene.tiles.iter().any(|t| t.text.contains("task title") && t.size >= 15.));
        c.character(65);
        assert!(!c.editor.as_ref().unwrap().title_error);
    }

    #[test]
    fn preview_and_click_share_dates_and_skip_academic_records() {
        let mut data = Study::default();
        let mut deadline = Entry::new("Due", "2026-12-03", "10:00").unwrap();
        deadline.kind = "deadline".into();
        let last = Entry::new("Last", "2026-12-20", "11:00").unwrap();
        let mut record = last.clone();
        record.kind = "academic".into();
        data.agenda.entries = vec![deadline, last, record];
        for (tab, i) in [(2, 1), (3, 0)] {
            let (day, index) = crate::render::preview_target(&data, tab).unwrap();
            assert_eq!(index, i);
            assert_eq!(day.to_string(), data.agenda.entries[i].date);
        }
    }

    #[test]
    fn removal_survives_reload_and_phone_sync_but_allows_backup_restore() {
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
        assert_eq!(data.merge_phone(backup.clone()).unwrap(), 0);
        assert!(data.agenda.entries.is_empty());
        assert!(data.online && data.phone == "paired" && data.code == code);
        assert_eq!(data.restore_backup(backup).unwrap(), 1);
        assert_eq!(data.agenda.entries, vec![entry]);
    }
}
