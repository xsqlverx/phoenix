use crate::store::Study;
use chrono::{Days, Local, NaiveDate};
use phoenix_study::{token, Agenda, DataResult, LIMIT};
use std::{cell::RefCell, fs, io::Read, path::PathBuf};
use windows::{
    core::{w, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{
                CheckDlgButton, Dialogs::*, IsDlgButtonChecked, BST_CHECKED, BST_UNCHECKED,
                DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED,
            },
            WindowsAndMessaging::*,
        },
    },
};

struct Planner {
    data: Study,
    date: Option<NaiveDate>,
    rows: Vec<usize>,
}
thread_local! {static DIALOG:RefCell<Option<Planner>>=const{RefCell::new(None)};}

unsafe fn text(hwnd: HWND, id: i32) -> String {
    let mut buf = [0; 256];
    let n = GetDlgItemTextW(hwnd, id, &mut buf);
    String::from_utf16_lossy(&buf[..n as usize])
}
unsafe fn set(hwnd: HWND, id: i32, s: &str) {
    let _ = SetDlgItemTextW(hwnd, id, &HSTRING::from(s));
}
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
impl Planner {
    unsafe fn refresh(&mut self, h: HWND) {
        let date = self.date.map(|d| d.to_string());
        if let Some(s) = &date {
            set(h, 202, s);
        }
        SendDlgItemMessageW(h, 205, LB_RESETCONTENT, WPARAM(0), LPARAM(0));
        self.rows.clear();
        for (i, e) in self.data.agenda.entries.iter().enumerate() {
            if date.as_ref().is_some_and(|d| *d != e.date) {
                continue;
            }
            let line = HSTRING::from(format!(
                "{}    {}    {}    {}",
                if e.done { "[x]" } else { "[  ]" },
                e.date,
                e.time,
                e.label()
            ));
            SendDlgItemMessageW(
                h,
                205,
                LB_ADDSTRING,
                WPARAM(0),
                LPARAM(line.as_ptr() as isize),
            );
            self.rows.push(i);
        }
        let current = text(h, 231);
        SendDlgItemMessageW(h, 231, CB_RESETCONTENT, WPARAM(0), LPARAM(0));
        let subjects: std::collections::BTreeSet<_> = self
            .data
            .agenda
            .entries
            .iter()
            .map(|e| &e.subject)
            .filter(|s| !s.is_empty())
            .collect();
        for name in subjects {
            let value = HSTRING::from(name.as_str());
            SendDlgItemMessageW(
                h,
                231,
                CB_ADDSTRING,
                WPARAM(0),
                LPARAM(value.as_ptr() as isize),
            );
        }
        set(h, 231, &current);
        set(
            h,
            220,
            &format!(
                "{}    /    Tasks: {}",
                self.date
                    .map(|d| d.format("%A, %d %B %Y").to_string())
                    .unwrap_or_else(|| "All dates".to_string()),
                self.rows.len()
            ),
        );
        let _ = CheckDlgButton(
            h,
            215,
            if self.data.motion {
                BST_CHECKED
            } else {
                BST_UNCHECKED
            },
        );
    }
    unsafe fn action(&mut self, h: HWND, id: usize) -> DataResult<()> {
        let today = Local::now().date_naive();
        let mut next = self.data.clone();
        let mut status = "Saved on this PC.".to_string();
        match id {
            204 => {
                let kind = match SendDlgItemMessageW(h, 230, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 {
                    1 => "class",
                    2 => "deadline",
                    _ => "",
                };
                let subject = if kind.is_empty() {
                    String::new()
                } else {
                    text(h, 231)
                };
                if !kind.is_empty()
                    && (subject.trim().is_empty() || subject.encode_utf16().count() > 32)
                {
                    return Err("Enter an S2 subject up to 32 characters.");
                }
                let weeks = if kind == "class" {
                    text(h, 232).parse::<u32>().unwrap_or(0)
                } else {
                    1
                };
                let title = text(h, 201);
                let title = if kind == "class" && title.trim().is_empty() {
                    "Lecture"
                } else {
                    title.trim()
                };
                let count = next.agenda.schedule(
                    title,
                    &text(h, 202),
                    &text(h, 203),
                    kind,
                    &subject,
                    weeks,
                )?;
                status = format!("Added {count} entries. Repeated classes and deadlines skipped.");
            }
            206..=209 => {
                let day = NaiveDate::parse_from_str(&text(h, 202), "%Y-%m-%d").unwrap_or(today);
                self.date = match id {
                    206 => day.checked_sub_days(Days::new(1)),
                    207 => Some(today),
                    208 => day.checked_add_days(Days::new(1)),
                    _ => None,
                };
                self.refresh(h);
                return Ok(());
            }
            210 => {
                let row =
                    SendDlgItemMessageW(h, 205, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
                let &idx = self.rows.get(row).ok_or("Select a task first.")?;
                next.agenda.entries[idx].toggle();
            }
            211 => {
                let code = self
                    .data
                    .code
                    .as_bytes()
                    .chunks(4)
                    .map(|v| String::from_utf8_lossy(v))
                    .collect::<Vec<_>>()
                    .join(" ");
                MessageBoxW(Some(h),&HSTRING::from(format!("{}\n\nEnter this private code on your phone. Import your PC export on Android to confirm the pairing. Never send the code with the file.",code)),w!("Phoenix  /  Pair privately"),MB_OK);
                return Ok(());
            }
            212 => {
                if let Some(path) = choose(h, true) {
                    if !path
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("phx"))
                    {
                        return Err("Choose a .phx file.");
                    }
                    let bytes = self.data.agenda.seal(&self.data.code)?;
                    fs::write(path, bytes).map_err(|_| "Could not write the file.")?;
                    set(
                        h,
                        221,
                        "Encrypted file exported. Transfer it to the phone and import.",
                    );
                }
                return Ok(());
            }
            213 => {
                let Some(path) = choose(h, false) else {
                    return Ok(());
                };
                let mut bytes = Vec::new();
                fs::File::open(path)
                    .and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut bytes))
                    .map_err(|_| "Cannot read this file.")?;
                let changes = next.agenda.merge(Agenda::open(&bytes, &next.code)?)?;
                status = format!("Authenticated. {} changes merged.", changes);
            }
            214 => {
                if MessageBoxW(Some(h),w!("Change the pairing code? Earlier exports will need the old code. Your local tasks stay here."),w!("Phoenix"),MB_YESNO|MB_ICONWARNING|MB_DEFBUTTON2)!=IDYES{return Ok(());}
                next.code = token();
                status = "Pair again using the new code and a fresh export.".into();
            }
            215 => next.motion = IsDlgButtonChecked(h, 215) != 0,
            _ => return Ok(()),
        }
        next.save()?;
        self.data = next;
        if id == 204 {
            self.date = NaiveDate::parse_from_str(&text(h, 202), "%Y-%m-%d").ok();
            set(h, 201, "");
        } else if id == 213 {
            self.date = None;
        }
        self.refresh(h);
        set(h, 221, &status);
        Ok(())
    }
}
unsafe extern "system" fn callback(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    match msg {
        WM_CTLCOLORDLG | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORSTATIC
        | WM_CTLCOLORBTN => {
            let dc = HDC(wp.0 as _);
            let bg = if matches!(msg, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX) {
                0x271c22
            } else {
                0x140f11
            };
            SetBkColor(dc, COLORREF(bg));
            SetTextColor(dc, COLORREF(0xffeff9));
            SetDCBrushColor(dc, COLORREF(bg));
            GetStockObject(DC_BRUSH).0 as isize
        }
        WM_DRAWITEM if lp.0 != 0 => {
            let item = &*(lp.0 as *const DRAWITEMSTRUCT);
            let mut r = item.rcItem;
            let dc = item.hDC;
            let active = item.itemState.0 & (ODS_SELECTED.0 | ODS_FOCUS.0) != 0;
            let bg = if active {
                0xb7377b
            } else if matches!(item.CtlID, 204 | 2) {
                0xe2176f
            } else {
                0x493045
            };
            let old = SelectObject(dc, GetStockObject(DC_BRUSH));
            let pen = SelectObject(dc, GetStockObject(NULL_PEN));
            SetDCBrushColor(dc, COLORREF(bg));
            let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, 18, 18);
            SelectObject(dc, old);
            SelectObject(dc, pen);
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0xffffff));
            let mut label = [0u16; 128];
            let count = GetWindowTextW(item.hwndItem, &mut label) as usize;
            DrawTextW(
                dc,
                &mut label[..count],
                &mut r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            1
        }
        WM_INITDIALOG => {
            let _ = DwmSetWindowAttribute(
                h,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&1i32 as *const i32).cast(),
                4,
            );
            let now = Local::now();
            for option in ["Study task", "S2 class", "Deadline"] {
                let s = HSTRING::from(option);
                SendDlgItemMessageW(h, 230, CB_ADDSTRING, WPARAM(0), LPARAM(s.as_ptr() as isize));
            }
            SendDlgItemMessageW(h, 230, CB_SETCURSEL, WPARAM(0), LPARAM(0));
            set(h, 232, "1");
            set(h, 202, &now.format("%Y-%m-%d").to_string());
            set(h, 203, &now.format("%H:%M").to_string());
            SendDlgItemMessageW(h, 201, 0x00c5, WPARAM(80), LPARAM(0));
            DIALOG.with(|d| {
                if let Some(p) = d.borrow_mut().as_mut() {
                    p.refresh(h);
                }
            });
            1
        }
        WM_CLOSE => {
            let _ = EndDialog(h, 0);
            1
        }
        WM_COMMAND => {
            let id = wp.0 & 0xffff;
            if id == 2 {
                let _ = EndDialog(h, 0);
                return 1;
            }
            let cmd = if id == 205 && wp.0 >> 16 == 2 {
                210
            } else if wp.0 >> 16 == 0 {
                id
            } else {
                return 0;
            };
            DIALOG.with(|d| {
                // Dialog commands may pump nested window messages.
                if let Ok(mut slot) = d.try_borrow_mut() {
                    if let Some(p) = slot.as_mut() {
                        if let Err(e) = p.action(h, cmd) {
                            set(h, 221, e);
                        }
                    }
                }
            });
            1
        }
        _ => 0,
    }
}
pub unsafe fn open(parent: HWND, study: Study) -> Study {
    DIALOG.with(|d| {
        *d.borrow_mut() = Some(Planner {
            data: study,
            date: None,
            rows: Vec::new(),
        })
    });
    let instance = GetModuleHandleW(None).ok().map(|v| HINSTANCE(v.0));
    if DialogBoxParamW(
        instance,
        PCWSTR(101usize as *const u16),
        Some(parent),
        Some(callback),
        LPARAM(0),
    ) == -1
    {
        MessageBoxW(
            Some(parent),
            w!("The study planner could not open."),
            w!("Phoenix"),
            MB_OK,
        );
    }
    DIALOG.with(|d| d.borrow_mut().take().unwrap().data)
}
