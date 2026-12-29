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

use crate::{
    planner::{BarScene, Calendar, Tile, TrajectoryScene},
    theme,
};

const LOGO_BGRA: &[u8] = include_bytes!("../assets/phoenix-logo-96.bgra");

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

// Measure once per layout, not per animation frame. Use the same DirectWrite
// face, weight and wrapping as the title tiles, including font fallback.
pub fn heading_height(text: &str, width: f32) -> f32 {
    fn lines(text: &str, width: f32) -> Result<u32> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let fmt = dw.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_LIGHT,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                theme::HEADING,
                w!("en-US"),
            )?;
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_WHOLE_WORD)?;
            let layout = dw.CreateTextLayout(
                &text.encode_utf16().collect::<Vec<_>>(),
                &fmt,
                width,
                1000.,
            )?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            Ok(metrics.lineCount)
        }
    }
    if matches!(lines(text, width), Ok(1)) { 32. } else { 60. }
}

pub struct Renderer {
    dw: IDWriteFactory,
    labels: std::cell::RefCell<Vec<Option<IDWriteTextLayout>>>,
    overlay_labels: std::cell::RefCell<Vec<Option<IDWriteTextLayout>>>,
    f: ID2D1Factory,
    rt: ID2D1RenderTarget,
    ink: ID2D1SolidColorBrush,
    glows: Vec<ID2D1RadialGradientBrush>,
    logo: Option<ID2D1Bitmap>,
    w: f32,
    h: f32,
    px_w: u32,
    px_h: u32,
}

impl Renderer {
    pub unsafe fn new(
        hwnd: HWND,
        width: u32,
        height: u32,
        dpi: f32,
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

        let ink = rt.CreateSolidColorBrush(&rgba(theme::TEXT_PRIMARY, 1.), None)?;

        let mut glows = Vec::new();
        for (x, y, r, rgb, alpha) in [
            (0.80, 0.20, 0.56, theme::SKY_DEEP, 0.22),
            (0.16, 0.78, 0.46, theme::AMBER, 0.13),
            (0.72, 0.90, 0.44, theme::SKY_BRIGHT, 0.14),
        ] {
            let stops = rt.CreateGradientStopCollection(
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.,
                        color: rgba(rgb, alpha),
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

        let logo = rt
            .CreateBitmap(
                D2D_SIZE_U {
                    width: 96,
                    height: 96,
                },
                Some(LOGO_BGRA.as_ptr().cast()),
                96 * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )
            .ok();

        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

        Ok(Self {
            dw,
            labels: Default::default(),
            overlay_labels: Default::default(),
            f,
            rt,
            ink,
            glows,
            logo,
            w,
            h,
            px_w: width.max(1),
            px_h: height.max(1),
        })
    }

    pub fn clear_labels(&self) {
        self.labels.borrow_mut().clear();
        self.overlay_labels.borrow_mut().clear();
    }

    unsafe fn waves(&self, target: &ID2D1RenderTarget, t: f32) -> Result<()> {
        let (w, h) = (self.w, self.h);
        let (a, b) = ((0.55 * t).sin(), (0.82 * t).sin());
        let (m, c) = (w / 2., h - 42.);
        let mut start = 0;
        for end in [1, 3, 6, 11, 18, 28, 42, 64, 92, 97, 102, 108] {
            let path = self.f.CreatePathGeometry()?;
            let sink = path.Open()?;
            for i in start..end {
                if i < 92 {
                    let q = i as f32 / 92.;
                    sink.BeginFigure(
                        pt(0., h * (0.58 + q * 0.16 + 0.020 * a)),
                        D2D1_FIGURE_BEGIN_HOLLOW,
                    );
                    sink.AddBezier(&curve(
                        w * (0.34 + 0.06 * b),
                        h * (0.58 - q * 0.21 + 0.065 * b),
                        w * (0.68 - 0.05 * a),
                        h * (0.32 + q * 0.44 - 0.068 * a),
                        w,
                        h * (0.41 + q * 0.09 + 0.030 * b),
                    ));
                } else {
                    let j = (i - 92) as f32;
                    let d = j - 6.;
                    sink.BeginFigure(pt(0., h - 14. - j), D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddBeziers(&[
                        curve(m - 220., c - 36. + 18. * a, m - 170., c + d, m - 135., c + d),
                        curve(
                            m - 95.,
                            c + d * 1.4,
                            m - 80.,
                            c - 12. + d + b * 6.,
                            m,
                            c + d * 0.5 + a * 7.,
                        ),
                        curve(
                            m + 80.,
                            c + 14. + d + b * 6.,
                            m + 95.,
                            c + d * 1.4,
                            m + 135.,
                            c + d,
                        ),
                        curve(m + 180., c + d, m + 215., c - 36. + b * 18., w, h - 68. + j),
                    ]);
                }
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            let j = (start + end - 1) as f32 / 2.;
            let color = if end <= 3 {
                rgba(theme::AMBER_CREAM, 0.18)
            } else if end <= 11 {
                rgba(theme::SKY, 0.04 + 0.15 * (1. - j / 92.).powi(4))
            } else if end <= 92 {
                rgba(theme::SKY_BRIGHT, 0.02 + 0.09 * (1. - j / 92.).powi(5))
            } else {
                rgba(theme::AMBER, 0.055 * (1. - (j - 92.) / 16.))
            };
            self.ink.SetColor(&color);
            target.DrawGeometry(&path, &self.ink, 0.65, None);
            start = end;
        }
        Ok(())
    }

    unsafe fn draw_curves(
        &self,
        target: &ID2D1RenderTarget,
        curves: &[TrajectoryScene],
        alpha: f32,
    ) -> Result<()> {
        for c in curves {
            if c.scores.is_empty() {
                continue;
            }
            let x0 = c.x + 6.;
            let uw = (c.w - 12.).max(10.);
            let top = c.y + 6.;
            let bottom = c.y + c.h - 18.;
            let span = (bottom - top).max(12.);

            for frac in [0.25, 0.5, 0.75] {
                let gy = top + span * frac;
                self.ink.SetColor(&rgba(theme::BORDER, 0.05 * alpha));
                target.DrawLine(pt(x0, gy), pt(x0 + uw, gy), &self.ink, 0.85, None);
            }
            self.ink.SetColor(&rgba(theme::BORDER, 0.10 * alpha));
            target.DrawLine(pt(x0, bottom), pt(x0 + uw, bottom), &self.ink, 0.85, None);

            let n = c.scores.len();
            let pts: Vec<Vector2> = c
                .scores
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let px = if n <= 1 {
                        x0 + uw * 0.5
                    } else {
                        x0 + uw * (i as f32 / (n - 1) as f32)
                    };
                    let py = bottom - s.clamp(0., 1.) * (span - 4.) - 2.;
                    pt(px, py)
                })
                .collect();

            if pts.len() >= 2 {
                let fill_path = self.f.CreatePathGeometry()?;
                let sink = fill_path.Open()?;
                sink.BeginFigure(pt(pts[0].X, bottom), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLine(pts[0]);
                for win in pts.windows(2) {
                    let mid_x = (win[0].X + win[1].X) * 0.5;
                    sink.AddBezier(&curve(mid_x, win[0].Y, mid_x, win[1].Y, win[1].X, win[1].Y));
                }
                sink.AddLine(pt(pts[pts.len() - 1].X, bottom));
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                sink.Close()?;

                let stops = target.CreateGradientStopCollection(
                    &[
                        D2D1_GRADIENT_STOP {
                            position: 0.,
                            color: rgba(theme::SKY_BRIGHT, 0.28 * alpha),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 1.,
                            color: rgba(theme::SKY_BRIGHT, 0.0),
                        },
                    ],
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                )?;
                let grad = target.CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: pt(0., top),
                        endPoint: pt(0., bottom),
                    },
                    None,
                    &stops,
                )?;
                target.FillGeometry(&fill_path, &grad, None);

                let line_path = self.f.CreatePathGeometry()?;
                let lsink = line_path.Open()?;
                lsink.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_HOLLOW);
                for win in pts.windows(2) {
                    let mid_x = (win[0].X + win[1].X) * 0.5;
                    lsink.AddBezier(&curve(mid_x, win[0].Y, mid_x, win[1].Y, win[1].X, win[1].Y));
                }
                lsink.EndFigure(D2D1_FIGURE_END_OPEN);
                lsink.Close()?;
                self.ink.SetColor(&rgba(theme::SKY, 0.92 * alpha));
                target.DrawGeometry(&line_path, &self.ink, 1.7, None);
            }

            for (i, &p) in pts.iter().enumerate() {
                let is_last = i + 1 == pts.len();
                let active_dot = c.scores[i] > 0.05;
                if is_last || active_dot {
                    self.ink.SetColor(&rgba(
                        if is_last { theme::AMBER } else { theme::SKY },
                        0.28 * alpha,
                    ));
                    target.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: p,
                            radiusX: 5.0,
                            radiusY: 5.0,
                        },
                        &self.ink,
                    );
                }
                self.ink.SetColor(&rgba(
                    if is_last {
                        theme::AMBER
                    } else if active_dot {
                        theme::CREAM
                    } else {
                        theme::TEXT_DIM
                    },
                    alpha,
                ));
                target.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: p,
                        radiusX: if is_last { 2.9 } else { 2.1 },
                        radiusY: if is_last { 2.9 } else { 2.1 },
                    },
                    &self.ink,
                );
            }
        }
        Ok(())
    }

    unsafe fn draw_bars(
        &self,
        target: &ID2D1RenderTarget,
        bars: &[BarScene],
        alpha: f32,
    ) -> Result<()> {
        for b in bars {
            let r = b.h * 0.5;
            self.ink.SetColor(&rgba(b.track_color, 0.16 * alpha));
            target.FillRoundedRectangle(&round(b.x, b.y, b.w, b.h, r), &self.ink);
            let ratio = b.ratio.clamp(0., 1.);
            if ratio > 0. {
                let fw = (b.w * ratio).max(b.h.min(b.w));
                self.ink.SetColor(&rgba(b.color, 0.94 * alpha));
                target.FillRoundedRectangle(&round(b.x, b.y, fw, b.h, r), &self.ink);
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_tiles_list(
        &self,
        target: &ID2D1RenderTarget,
        cache: &mut Vec<Option<IDWriteTextLayout>>,
        tiles: &[Tile],
        cal: &Calendar,
        remaining: f32,
        global_alpha: f32,
        fade_all: f32,
    ) -> Result<()> {
        for (i, t) in tiles.iter().enumerate() {
            let x = t.x
                + if t.lane == 1 {
                    cal.direction * remaining * 12.
                } else if t.lane == 2 {
                    remaining * 8.
                } else {
                    0.
                };
            let y = t.y + if t.lane == 3 { remaining * 2.5 } else { 0. };
            let alpha = (if t.lane == 0 { 1. } else { global_alpha }) * fade_all;

            if t.opacity > 0. {
                self.ink.SetColor(&rgba(t.color, t.opacity * alpha));
                target.FillRoundedRectangle(&round(x, y, t.w, t.h, t.radius), &self.ink);
            }
            if t.border_opacity > 0. {
                self.ink
                    .SetColor(&rgba(t.border_color, t.border_opacity * alpha));
                target.DrawRoundedRectangle(
                    &round(x, y, t.w, t.h, t.radius),
                    &self.ink,
                    t.border_width.max(0.85),
                    None,
                );
            }

            if t.text.is_empty() {
                continue;
            }
            if cache.len() <= i {
                cache.resize(i + 1, None);
            }
            if cache[i].is_none() {
                let face = if t.mdl2 {
                    w!("Segoe MDL2 Assets")
                } else if t.mono {
                    w!("Consolas")
                } else {
                    w!("Segoe UI")
                };
                let weight = if t.bold {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                } else if t.size > 18. {
                    DWRITE_FONT_WEIGHT_LIGHT
                } else {
                    DWRITE_FONT_WEIGHT_NORMAL
                };
                let fmt = self.dw.CreateTextFormat(
                    face,
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    t.size.max(7.),
                    w!("en-US"),
                )?;
                let multiline = !t.center && t.h > t.size * 2.25;
                fmt.SetWordWrapping(if multiline {
                    DWRITE_WORD_WRAPPING_WHOLE_WORD
                } else {
                    DWRITE_WORD_WRAPPING_NO_WRAP
                })?;
                fmt.SetParagraphAlignment(if multiline && !t.center {
                    DWRITE_PARAGRAPH_ALIGNMENT_NEAR
                } else {
                    DWRITE_PARAGRAPH_ALIGNMENT_CENTER
                })?;
                if t.center || t.mdl2 {
                    fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                } else if t.right {
                    fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
                }
                // Trim to the actual glyph width, including on narrow windows.
                if !t.center && !t.right {
                    let sign = self.dw.CreateEllipsisTrimmingSign(&fmt)?;
                    fmt.SetTrimming(
                        &DWRITE_TRIMMING {
                            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                            ..Default::default()
                        },
                        &sign,
                    )?;
                }
                let text_w = (t.w - t.pad_x * 2.).max(4.);
                cache[i] = Some(self.dw.CreateTextLayout(
                    &t.text.encode_utf16().collect::<Vec<_>>(),
                    &fmt,
                    text_w,
                    t.h.max(t.size * 1.4),
                )?);
            }
            self.ink.SetColor(&rgba(t.fg, alpha));
            target.DrawTextLayout(
                pt(x + t.pad_x, y),
                cache[i].as_ref().unwrap(),
                &self.ink,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
        Ok(())
    }

    unsafe fn draw_workspace(
        &self,
        target: &ID2D1RenderTarget,
        t: f32,
        cal: &Calendar,
        u: f32,
        remaining: f32,
        global_alpha: f32,
    ) -> Result<()> {
        target.Clear(Some(&rgba(theme::BG, 1.)));
        for glow in &self.glows {
            target.FillRectangle(&rect(0., 0., self.w, self.h), glow);
        }
        self.waves(target, t)?;
        if let Some(bmp) = &self.logo {
            if let Some((lx, ly, ls)) = cal.scene.logo_box {
                target.DrawBitmap(
                    bmp,
                    Some(&rect(lx, ly, ls, ls)),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        }
        let mut cache = self.labels.borrow_mut();
        self.draw_tiles_list(target, &mut cache, &cal.scene.tiles, cal, remaining, global_alpha, 1.0)?;
        self.draw_bars(target, &cal.scene.bars, global_alpha)?;
        self.draw_curves(target, &cal.scene.curves, global_alpha)?;
        let _ = u;
        Ok(())
    }

    unsafe fn draw_blurred_backdrop(&self, t: f32, cal: &Calendar, u: f32, remaining: f32, global_alpha: f32, nav_p: f32) -> Result<()> {
        let rt_1 = self.rt.CreateCompatibleRenderTarget(
            Some(&D2D_SIZE_F {
                width: self.w,
                height: self.h,
            }),
            Some(&D2D_SIZE_U {
                width: (self.px_w / 5).max(32),
                height: (self.px_h / 5).max(32),
            }),
            None,
            D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
        )?;
        rt_1.BeginDraw();
        self.draw_workspace(&rt_1, t, cal, u, remaining, global_alpha)?;
        rt_1.EndDraw(None, None)?;
        let bmp_1 = rt_1.GetBitmap()?;

        let rt_2 = self.rt.CreateCompatibleRenderTarget(
            Some(&D2D_SIZE_F {
                width: self.w,
                height: self.h,
            }),
            Some(&D2D_SIZE_U {
                width: (self.px_w / 10).max(20),
                height: (self.px_h / 10).max(20),
            }),
            None,
            D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
        )?;
        rt_2.BeginDraw();
        rt_2.Clear(Some(&rgba(theme::BG, 1.)));
        let dest_full = rect(0., 0., self.w, self.h);
        rt_2.DrawBitmap(
            &bmp_1,
            Some(&dest_full),
            1.0,
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            None,
        );
        for (dx, dy) in [(-4.0, -2.5), (4.0, 2.5), (-2.5, 4.0), (2.5, -4.0)] {
            rt_2.DrawBitmap(
                &bmp_1,
                Some(&rect(dx, dy, self.w, self.h)),
                0.32,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
        rt_2.EndDraw(None, None)?;
        let bmp_2 = rt_2.GetBitmap()?;

        self.rt.DrawBitmap(
            &bmp_2,
            Some(&dest_full),
            nav_p.clamp(0., 1.),
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            None,
        );
        self.ink.SetColor(&rgba(0x03050a, 0.44 * nav_p));
        self.rt.FillRectangle(&dest_full, &self.ink);
        Ok(())
    }

    unsafe fn draw_glass_drawer(
        &self,
        cal: &Calendar,
        lens: f32,
        nav_p: f32,
        remaining: f32,
        global_alpha: f32,
    ) -> Result<()> {
        let Some((dx, dy, cw, ew, dh)) = cal.scene.nav_drawer else {
            return Ok(());
        };
        let cur_w = cw + (ew - cw) * nav_p;
        let drawer = round(dx, dy, cur_w, dh, 13.);

        let stops = self.rt.CreateGradientStopCollection(
            &[
                D2D1_GRADIENT_STOP {
                    position: 0.,
                    color: rgba(0x14243b, 0.80 * nav_p),
                },
                D2D1_GRADIENT_STOP {
                    position: 0.45,
                    color: rgba(0x09101c, 0.88 * nav_p),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.,
                    color: rgba(0x05080f, 0.94 * nav_p),
                },
            ],
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        let glass_brush = self.rt.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: pt(dx, dy),
                endPoint: pt(dx + cur_w, dy + dh),
            },
            None,
            &stops,
        )?;
        self.rt.FillRoundedRectangle(&drawer, &glass_brush);

        self.ink.SetColor(&rgba(theme::SKY, 0.34 * nav_p));
        self.rt.DrawRoundedRectangle(&drawer, &self.ink, 1., None);

        self.rt.PushAxisAlignedClip(&rect(dx, dy, cur_w, dh), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

        if let Some((nx, ny0, step_y, nh)) = cal.scene.overlay_nav_anchor {
            let bar_y = ny0 + lens * step_y + 5.;
            let pill = round(nx, bar_y, 3.0, nh - 10., 1.5);
            self.ink.SetColor(&rgba(theme::SKY_BRIGHT, 0.96 * nav_p));
            self.rt.FillRoundedRectangle(&pill, &self.ink);
        }

        if let Some(bmp) = &self.logo {
            if let Some((lx, ly, ls)) = cal.scene.overlay_logo_box {
                self.rt.DrawBitmap(
                    bmp,
                    Some(&rect(lx, ly, ls, ls)),
                    nav_p,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        }

        let mut ocache = self.overlay_labels.borrow_mut();
        let res = self.draw_tiles_list(
            &self.rt,
            &mut ocache,
            &cal.scene.overlay_tiles,
            cal,
            remaining,
            global_alpha,
            nav_p,
        );
        self.rt.PopAxisAlignedClip();
        res
    }

    pub unsafe fn draw(
        &self,
        t: f32,
        lens: f32,
        u: f32,
        nav_p: f32,
        calendar: &Calendar,
        animation: f32,
    ) -> Result<()> {
        let rt = &self.rt;
        let combined_u = animation.min(u);
        let remaining = (1. - combined_u).powi(3);
        let global_alpha = 1. - 0.50 * remaining;

        rt.BeginDraw();
        let res_ws = self.draw_workspace(rt, t, calendar, combined_u, remaining, global_alpha);
        let mut res_blur = Ok(());
        let mut res_drawer = Ok(());
        if nav_p > 0.01 {
            res_blur = self.draw_blurred_backdrop(t, calendar, combined_u, remaining, global_alpha, nav_p);
            res_drawer = self.draw_glass_drawer(calendar, lens, nav_p, remaining, global_alpha);
        } else if let Some((nx, ny0, step_y, nh)) = calendar.scene.nav_anchor {
            let bar_y = ny0 + lens * step_y + 5.;
            let pill = round(nx, bar_y, 2.5, nh - 10., 1.25);
            self.ink.SetColor(&rgba(theme::SKY_BRIGHT, 0.95));
            rt.FillRoundedRectangle(&pill, &self.ink);
        }
        rt.EndDraw(None, None)?;
        res_ws?;
        res_blur?;
        res_drawer
    }
}
