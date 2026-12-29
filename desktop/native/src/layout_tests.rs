use super::{workspace_zoom, Action, Calendar, Renderer, Study};
use phoenix_study::Entry;
use std::{fs, path::Path};
use windows::Win32::{Foundation::HWND, Graphics::Gdi::*};

#[test]
fn workspace_zoom_respects_compact_windows_and_monitor_scaling() {
    assert_eq!(workspace_zoom(844., 560.), 1.);
    assert!(workspace_zoom(1160., 720.) > 1.1);
    assert!(workspace_zoom(1920., 1000.) > 1.5);
    // The same full HD display at 150% Windows scaling.
    assert!((workspace_zoom(1280., 1000. / 1.5) * 1.5 - workspace_zoom(1920., 1000.)).abs() < 0.01);
}

#[test]
fn short_titles_dont_reserve_a_second_line() {
    let short = super::render::heading_height("Lab preparation", 400.);
    let long = super::render::heading_height(
        "Review discrete mathematics and finish the practice questions", 400.,
    );
    assert!(short < long);
}

fn sample_day(cal: &Calendar) -> Study {
    let mut study = Study::default();
    for title in [
        "Review discrete mathematics and finish the practice questions",
        "Lab preparation",
        "Read chapter 3",
        "Revise lecture notes",
        "Finish the worksheet",
        "Submit report",
    ] {
        let time = if title == "Lab preparation" { "09:00" } else { "14:00" };
        let entry = Entry::new(title, &cal.day.to_string(), time).unwrap();
        study.agenda.entries.push(entry);
    }
    study
}

#[test]
fn queue_grows_in_whole_rows_and_keeps_attendance_reachable() {
    let mut cal = Calendar::default();
    let mut study = sample_day(&cal);
    let mut previous = f32::MAX;
    for count in [6, 2, 1, 0] {
        study.agenda.entries.truncate(count);
        cal.render_tab(0, 1040., 648., &study);
        assert!(cal.scene.bars.is_empty(), "no attendance has been logged");
        let tiles = &cal.scene.tiles;
        let attendance = tiles.iter().find(|t| t.text == "S2 ATTENDANCE WATCH").unwrap();
        assert!(attendance.y < previous);
        previous = attendance.y;
        let visible = tiles
            .iter()
            .filter(|t| matches!(t.action, Action::ToggleTodayDone(_)) && t.x > attendance.x)
            .count();
        assert_eq!(visible, count.min(4));
        assert!(tiles.iter().any(|t| matches!(t.action, Action::SelectCourse(_))));
    }
}

#[test]
fn panels_fit_across_window_sizes() {
    let mut cal = Calendar::default();
    cal.pdfs.clear();
    let mut busy = sample_day(&cal);
    super::semester::adjust_attendance(&mut busy.agenda, 0, 4, 5).unwrap();
    super::semester::adjust_attendance(&mut busy.agenda, 2, 0, 1).unwrap();
    let empty = Study::default();
    let output = std::env::var_os("PHOENIX_PREVIEWS");
    for (width, height) in [(844, 560), (1160, 720), (1366, 680), (1920, 1000), (2560, 900)] {
        let zoom = workspace_zoom(width as f32, height as f32);
        let (w, h) = (width as f32 / zoom, height as f32 / zoom);
        for (state, data) in [("empty", &empty), ("busy", &busy)] {
            for tab in 0..5 {
                cal.render_tab(tab, w, h, data);
                if tab == 0 && state == "busy" {
                    // Both measured courses keep their bars, including a real 0%.
                    assert_eq!(cal.scene.bars.len(), 2);
                    assert_eq!(cal.scene.bars[0].ratio, 0.);
                }
                for t in &cal.scene.tiles {
                    assert!(t.x >= 0. && t.y >= 0. && t.w > 0. && t.h > 0.);
                    assert!(t.x + t.w <= w + 0.1 && t.y + t.h <= h + 0.1,
                        "{width} {state} tab {tab}: {} outside workspace", t.text);
                }
                if let Some(dir) = &output {
                    if (width == 1160 || width == 844 || (tab == 0 && width == 1920))
                        && (state == "busy" || tab < 2)
                    {
                        fs::create_dir_all(dir).unwrap();
                        let path = Path::new(dir).join(format!("{width}-{state}-{tab}.bmp"));
                        capture(&cal, tab, width, height, zoom, &path);
                        if tab == 0 && width == 844 {
                            cal.revealed = crate::review::reveal(&data.agenda, cal.day);
                            cal.render_tab(tab, w, h, data);
                            capture(&cal, tab, width, height, zoom,
                                &Path::new(dir).join(format!("{width}-{state}-answer.bmp")));
                            cal.revealed = None;
                            cal.show_trend = true;
                            cal.render_tab(tab, w, h, data);
                            assert_eq!(cal.scene.curves.len(), 1);
                            cal.show_trend = false;
                        }
                    }
                }
            }
        }
    }
}

// Exercise the same Direct2D print path as Windows without opening a window
// or loading the user's vault. The output is a top-down 32-bit BMP.
fn capture(cal: &Calendar, tab: usize, w: i32, h: i32, zoom: f32, path: &Path) {
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = std::ptr::null_mut();
    let bytes = (w * h * 4) as usize;
    let mut bmp = vec![0u8; 54 + bytes];
    bmp[..2].copy_from_slice(b"BM");
    for (offset, value) in [(2, 54 + bytes as i32), (10, 54), (14, 40), (18, w), (22, -h)] {
        bmp[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    bmp[26] = 1;
    bmp[28] = 32;
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
        let old = SelectObject(dc, bitmap.into());
        let renderer = Renderer::new(HWND::default(), w as u32, h as u32, 96. * zoom, Some(dc)).unwrap();
        renderer.draw(0., tab as f32, 1., 0., cal, 1.).unwrap();
        drop(renderer);
        assert!(GdiFlush().as_bool());
        bmp[54..].copy_from_slice(std::slice::from_raw_parts(bits.cast::<u8>(), bytes));
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
    }
    fs::write(path, bmp).unwrap();
}
