use windows::{
    core::{w, Interface, Result},
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::HDC,
        },
    },
};
use windows_numerics::Vector2;

use crate::store::Study;
use chrono::{Local, Timelike};
fn preview(data: &Study, tab: usize) -> Option<&phoenix_study::Entry> {
    let entries = &data.agenda.entries;
    let mut sessions = entries.iter().filter(|e| crate::planner::visible_session(e, entries));
    match tab {
        2 => sessions.next_back(),
        3 => {
            let mut pending = sessions.filter(|e| !e.done);
            pending.clone().find(|e| e.kind == "deadline").or_else(|| pending.next())
        }
        _ => None,
    }
}

pub fn preview_target(data: &Study, tab: usize) -> Option<(chrono::NaiveDate, usize)> {
    let item = preview(data, tab)?;
    Some((item.date.parse().ok()?, data.agenda.entries.iter().position(|e| e.id == item.id)?))
}

fn pages(data: &Study) -> [[String; 9]; 4] {
    let now = Local::now();
    let date = now.date_naive().to_string();
    let day = now.format("%A.").to_string();
    let greeting = match now.hour() {
        0..=11 => "Good morning,",
        12..=16 => "Good afternoon,",
        _ => "Good evening,",
    };
    let all = &data.agenda.entries;
    let today: Vec<_> = all.iter().filter(|e| e.date == date).collect();
    let pending: Vec<_> = all.iter().filter(|e| !e.done).collect();
    let left = today.iter().filter(|e| !e.done).count();
    let items = [
        pending
            .iter()
            .copied()
            .find(|e| e.date >= date)
            .or_else(|| pending.first().copied()),
        today
            .iter()
            .copied()
            .find(|e| !e.done)
            .or_else(|| today.first().copied()),
        preview(data, 2),
        preview(data, 3),
    ];
    let tabs = [
        (
            "Today",
            "\u{E80F}",
            greeting,
            "there.",
            format!("{left} tasks left today"),
            "UP NEXT",
        ),
        (
            "Calendar",
            "\u{E787}",
            "Your day,",
            &day,
            format!("{} of {} tasks complete", today.len() - left, today.len()),
            "TODAY",
        ),
        (
            "Library",
            "\u{E8F1}",
            "Your",
            "library.",
            format!(
                "{} S2 subjects",
                all.iter()
                    .map(|e| &e.subject)
                    .filter(|s| !s.is_empty())
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
            ),
            "LAST SCHEDULED",
        ),
        (
            "Review",
            "\u{E72C}",
            "Ready for",
            "a recap?",
            format!("{} tasks remaining", pending.len()),
            "TO REVIEW",
        ),
    ];
    std::array::from_fn(|i| {
        let (name, icon, intro, title, summary, label) = &tabs[i];
        let (time, topic, detail) = if let Some(e) = items[i] {
            let label = e.label();
            let topic = if label.chars().count() > 23 {
                format!("{}…", label.chars().take(22).collect::<String>())
            } else {
                label
            };
            (
                e.time.clone(),
                topic,
                format!(
                    "{} · {}",
                    e.date,
                    if e.done { "Completed" } else { "Open planner" }
                ),
            )
        } else {
            (
                String::new(),
                if i == 1 {
                    "Today is clear"
                } else {
                    "Plan a study session"
                }
                .into(),
                "Open your planner  →".into(),
            )
        };
        [
            name.to_string(),
            icon.to_string(),
            intro.to_string(),
            title.to_string(),
            summary.clone(),
            label.to_string(),
            time,
            topic,
            detail,
        ]
    })
}

fn pt(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn rgba(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let ch = |s: u32| ((rgb >> s) & 255) as f32 / 255.;
    D2D1_COLOR_F {
        r: ch(16),
        g: ch(8),
        b: ch(0),
        a,
    }
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn round(x: f32, y: f32, w: f32, h: f32, r: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect(x, y, w, h),
        radiusX: r,
        radiusY: r,
    }
}
fn curve(x: f32, y: f32, x2: f32, y2: f32, x3: f32, y3: f32) -> D2D1_BEZIER_SEGMENT {
    D2D1_BEZIER_SEGMENT {
        point1: pt(x, y),
        point2: pt(x2, y2),
        point3: pt(x3, y3),
    }
}
pub struct Renderer {
    dw: IDWriteFactory,
    calendar_labels: std::cell::RefCell<Vec<Option<IDWriteTextLayout>>>,
    f: ID2D1Factory,
    rt: ID2D1RenderTarget,
    ink: ID2D1SolidColorBrush,
    glows: Vec<ID2D1RadialGradientBrush>,
    glass: ID2D1LinearGradientBrush,
    shine: ID2D1LinearGradientBrush,
    words: Vec<IDWriteTextLayout>,
    w: f32,
    h: f32,
    logo: ID2D1PathGeometry,
}
impl Renderer {
    pub unsafe fn new(
        hwnd: HWND,
        width: u32,
        height: u32,
        dpi: f32,
        data: &Study,
        capture: Option<HDC>,
    ) -> Result<Self> {
        let w = width as f32 * 96. / dpi;
        let h = height as f32 * 96. / dpi;
        let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let rt: ID2D1RenderTarget = if let Some(dc) = capture {
            let target = f.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: dpi,
                dpiY: dpi,
                ..Default::default()
            })?;
            target.BindDC(
                dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: width as i32,
                    bottom: height as i32,
                },
            )?;
            target.cast()?
        } else {
            f.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES {
                    dpiX: dpi,
                    dpiY: dpi,
                    ..Default::default()
                },
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd,
                    pixelSize: D2D_SIZE_U { width, height },
                    ..Default::default()
                },
            )?
            .cast()?
        };
        let ink = rt.CreateSolidColorBrush(&rgba(0xffffff, 1.), None)?;
        let mut glows = Vec::new();
        for (x, y, r, rgb) in [
            (0.76, 0.57, 0.48, 0x6f17e2),
            (0.16, 0.67, 0.35, 0x350c68),
            (0.55, 1., 0.35, 0x401482),
        ] {
            let stops = rt.CreateGradientStopCollection(
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.,
                        color: rgba(rgb, 1.),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.,
                        color: rgba(rgb, 0.),
                    },
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            glows.push(rt.CreateRadialGradientBrush(
                &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: pt(w * x, h * y),
                    radiusX: h * r,
                    radiusY: h * r,
                    ..Default::default()
                },
                None,
                &stops,
            )?);
        }
        let gradient = |size: f32, colors: [D2D1_COLOR_F; 3]| -> Result<ID2D1LinearGradientBrush> {
            let stops = rt.CreateGradientStopCollection(
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.,
                        color: colors[0],
                    },
                    D2D1_GRADIENT_STOP {
                        position: 0.55,
                        color: colors[1],
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.,
                        color: colors[2],
                    },
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            rt.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: pt(0., h - 63. - size),
                    endPoint: pt(0., h - 63. + size),
                },
                None,
                &stops,
            )
        };
        let glass = gradient(
            34.,
            [
                rgba(0xffffff, 0.16),
                rgba(0xffffff, 0.024),
                rgba(0xe7d3ff, 0.11),
            ],
        )?;
        let shine = gradient(
            29.,
            [
                rgba(0xffffff, 0.32),
                rgba(0xffffff, 0.086),
                rgba(0xbb85ff, 0.52),
            ],
        )?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let mut words = Vec::new();
        let mut add = |s: &str, size: f32, style: u8, center: bool| -> Result<()> {
            let face = match style {
                1 => w!("Segoe UI Light"),
                2 => w!("Consolas"),
                3 => w!("Segoe MDL2 Assets"),
                _ => w!("Segoe UI"),
            };
            let fmt = dw.CreateTextFormat(
                face,
                None,
                if style == 4 {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                } else {
                    if style == 1 {
                        DWRITE_FONT_WEIGHT_LIGHT
                    } else {
                        DWRITE_FONT_WEIGHT_NORMAL
                    }
                },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-US"),
            )?;
            fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            if center {
                fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            }
            words.push(dw.CreateTextLayout(
                &s.encode_utf16().collect::<Vec<_>>(),
                &fmt,
                if center { 88. } else { 440. },
                64.,
            )?);
            Ok(())
        };
        add("P H O E N I X", 13., 4, false)?;
        add(
            &Local::now().format("%a · %H:%M").to_string().to_uppercase(),
            14.,
            2,
            false,
        )?;
        for p in pages(data) {
            for (i, size, style) in [
                (2, 45., 1),
                (3, 45., 1),
                (4, 16., 0),
                (5, 13., 2),
                (6, 13., 2),
                (7, 18., 4),
                (8, 14., 0),
            ] {
                add(&p[i], size, style, false)?;
            }
            add(&p[0], 12., 0, true)?;
            add(&p[1], 20., 3, true)?;
            add(&p[1], 22., 3, true)?;
        }
        add("Calendar", 14., 4, true)?;
        add("Sync", 14., 4, true)?;
        let logo = f.CreatePathGeometry()?;
        let sink = logo.Open()?;
        let x = w * 0.065;
        sink.BeginFigure(pt(x + 1., 30.), D2D1_FIGURE_BEGIN_FILLED);
        for (dx, dy) in [
            (13., 12.),
            (16., 20.),
            (19., 12.),
            (31., 4.),
            (26., 14.),
            (16., 28.),
            (6., 14.),
        ] {
            sink.AddLine(pt(x + dx, 26. + dy));
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(Self {
            dw,
            calendar_labels: Default::default(),
            f,
            rt,
            ink,
            glows,
            glass,
            shine,
            words,
            w,
            h,
            logo,
        })
    }

    unsafe fn waves(&self, t: f32) -> Result<()> {
        let (w, h) = (self.w, self.h);
        let (a, b) = ((0.65 * t).sin(), (0.93 * t).sin());
        let (m, c) = (w / 2., h - 63.);
        let mut start = 0;
        for end in [
            1, 3, 6, 10, 15, 21, 29, 40, 56, 115, 120, 125, 130, 135, 141,
        ] {
            let path = self.f.CreatePathGeometry()?;
            let sink = path.Open()?;
            for i in start..end {
                if i < 115 {
                    let q = i as f32 / 115.;
                    sink.BeginFigure(
                        pt(0., h * (0.56 + q * 0.18 + 0.023 * a)),
                        D2D1_FIGURE_BEGIN_HOLLOW,
                    );
                    sink.AddBezier(&curve(
                        w * (0.35 + 0.07 * b),
                        h * (0.58 - q * 0.23 + 0.077 * b),
                        w * (0.68 - 0.06 * a),
                        h * (0.30 + q * 0.48 - 0.081 * a),
                        w,
                        h * (0.39 + q * 0.10 + 0.035 * b),
                    ));
                } else {
                    let j = (i - 115) as f32;
                    let d = j - 13.;
                    sink.BeginFigure(pt(0., h - 20. - j), D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddBeziers(&[
                        curve(
                            m - 270.,
                            c - 60. + 30. * a,
                            m - 214.,
                            c + d,
                            m - 180.,
                            c + d,
                        ),
                        curve(
                            m - 157.,
                            c + d * 1.7,
                            m - 160.,
                            c - 20. + d + b * 10.,
                            m,
                            c + d * 0.65 + a * 11.,
                        ),
                        curve(
                            m + 160.,
                            c + 24. + d + b * 10.,
                            m + 157.,
                            c + d * 1.7,
                            m + 180.,
                            c + d,
                        ),
                        curve(m + 230., c + d, m + 260., c - 60. + b * 30., w, h - 99. + j),
                    ]);
                }
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            let j = (start + end - 1) as f32 / 2.;
            self.ink.SetColor(&if end <= 115 {
                rgba(0xd9b9ff, 0.04 + 0.44 * (1. - j / 115.).powi(8))
            } else {
                rgba(0xc494ff, 0.12 * (1. - (j - 115.) / 26.))
            });
            self.rt.DrawGeometry(&path, &self.ink, 0.72, None);
            start = end;
        }
        Ok(())
    }
    pub fn clear_labels(&self) {
        self.calendar_labels.borrow_mut().clear();
    }
    unsafe fn draw_calendar(&self, cal: &crate::planner::Calendar, progress: f32) -> Result<()> {
        let mut cache = self.calendar_labels.borrow_mut();
        let remaining = (1. - progress).powi(3);
        for (i, t) in cal.scene.tiles.iter().enumerate() {
            let x = t.x
                + if t.lane == 1 {
                    cal.direction * remaining * 24.
                } else if t.lane == 2 {
                    remaining * 13.
                } else {
                    0.
                };
            let y = t.y + if t.lane == 3 { remaining * 3. } else { 0. };
            let alpha = if t.lane == 0 {
                1.
            } else {
                1. - remaining * 0.52
            };
            if t.opacity > 0. {
                self.ink.SetColor(&rgba(t.color, t.opacity * alpha));
                self.rt
                    .FillRoundedRectangle(&round(x, y, t.w, t.h, t.radius), &self.ink);
            }
            if t.text.is_empty() {
                continue;
            }
            if cache.len() <= i {
                cache.resize(i + 1, None);
            }
            if cache[i].is_none() {
                let fmt = self.dw.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    if t.size > 25. {
                        DWRITE_FONT_WEIGHT_LIGHT
                    } else {
                        DWRITE_FONT_WEIGHT_NORMAL
                    },
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    t.size,
                    w!("en-US"),
                )?;
                fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                if t.center {
                    fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                }
                cache[i] = Some(self.dw.CreateTextLayout(
                    &t.text.encode_utf16().collect::<Vec<_>>(),
                    &fmt,
                    t.w,
                    t.h,
                )?);
            }
            self.ink.SetColor(&rgba(t.fg, alpha));
            self.rt.DrawTextLayout(
                pt(x, y),
                cache[i].as_ref().unwrap(),
                &self.ink,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
        Ok(())
    }
    pub unsafe fn draw(
        &self,
        t: f32,
        active: usize,
        lens: f32,
        u: f32,
        calendar: &crate::planner::Calendar,
        animation: f32,
    ) -> Result<()> {
        let (w, h) = (self.w, self.h);
        let rt = &self.rt;
        let ink = &self.ink;
        rt.BeginDraw();
        rt.Clear(Some(&rgba(0, 1.)));
        for glow in &self.glows {
            rt.FillRectangle(&rect(0., 0., w, h), glow);
        }
        let result = self.waves(t);
        let label = |i: usize, x: f32, y: f32, rgb: u32, alpha: f32| {
            ink.SetColor(&rgba(rgb, alpha));
            rt.DrawTextLayout(
                pt(x, y - 32.),
                &self.words[i],
                ink,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        };
        let x = w * 0.065;
        ink.SetColor(&rgba(0xc198ff, 1.));
        rt.FillGeometry(&self.logo, ink, None);
        label(0, x + 42., 42., 0xfaf8ff, 1.);
        label(1, w - x - 96., 42., 0xc0b9cb, 1.);
        let plan = round(w - x - 203., 25., 88., 34., 17.);
        ink.SetColor(&rgba(0xbb85ff, 0.14));
        rt.FillRoundedRectangle(&plan, ink);
        ink.SetColor(&rgba(0xddc6ff, 0.35));
        rt.DrawRoundedRectangle(&plan, ink, 1., None);
        label(42, w - x - 203., 42., 0xddc6ff, 1.);
        let sync = round(w - x - 291., 25., 76., 34., 17.);
        ink.SetColor(&rgba(0xc7a5ff, 0.09));
        rt.FillRoundedRectangle(&sync, ink);
        label(43, w - x - 297., 42., 0xddc6ff, 1.);
        let mut panel = Ok(());
        if active <= 1 {
            panel = self.draw_calendar(calendar, animation.min(u));
        } else {
            let n = 2 + 10 * active;
            let y = h * 0.24;
            let shift = 12. * (1. - u).powi(3);
            let alpha = 1. - 0.65 * (1. - u).powi(3);
            label(n, x + shift, y, 0xaca7b4, alpha);
            label(n + 1, x + shift, y + 51., 0xfaf8ff, alpha);
            label(n + 2, x + shift, y + 106., 0xcdc6d9, alpha);
            let (cx, top) = (w - x - 308. + shift, h * 0.54);
            let card = round(cx, top, 308., 130., 24.);
            ink.SetColor(&rgba(0x191020, 0.86 * alpha));
            rt.FillRoundedRectangle(&card, ink);
            ink.SetColor(&rgba(0xffffff, 0.22 * alpha));
            rt.DrawRoundedRectangle(&card, ink, 1., None);
            label(n + 3, cx + 22., top + 29., 0xddc6ff, alpha);
            label(n + 4, cx + 234., top + 29., 0xddc6ff, alpha);
            label(n + 5, cx + 22., top + 65., 0xfaf8ff, alpha);
            label(n + 6, cx + 22., top + 99., 0xcdc6d9, alpha);
        }
        let (m, c) = (w / 2., h - 63.);
        let dock = round(m - 181., c - 34., 362., 68., 34.);
        rt.FillRoundedRectangle(&dock, &self.glass);
        ink.SetColor(&rgba(0xffffff, 0.38));
        rt.DrawRoundedRectangle(&dock, ink, 1., None);
        let stretch = (std::f32::consts::PI * u).sin();
        let (lw, lh) = (88. + 14. * stretch, 58. - 7. * stretch);
        let pill = round(
            m - 132. + lens * 88. - lw / 2.,
            c - lh / 2.,
            lw,
            lh,
            lh / 2.,
        );
        rt.FillRoundedRectangle(&pill, &self.shine);
        ink.SetColor(&rgba(0xffffff, 0.53));
        rt.DrawRoundedRectangle(&pill, ink, 1., None);
        for i in 0..4 {
            let color = if i == active { 0xffffff } else { 0xd3cae1 };
            let left = m - 176. + 88. * i as f32;
            label(
                10 + i * 10 + usize::from(i == active),
                left,
                c - 9.,
                color,
                1.,
            );
            label(9 + i * 10, left, c + 15., color, 1.);
        }
        rt.EndDraw(None, None)?;
        panel?;
        result
    }
}
