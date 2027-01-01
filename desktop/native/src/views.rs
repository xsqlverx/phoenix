use crate::{
    link,
    planner::{Action, BarScene, Calendar, Scene, TrajectoryScene},
    semester::{attendance_stats, estimate, fields, projection, record, COURSES},
    store::Study,
    telemetry::{
        briefing_sections, cockpit_insight, consistency_grid, execution_streak, momentum_curve,
        next_priority, parse_quick_capture,
    },
    theme,
};
use chrono::{DateTime, Local};

fn short_name(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        format!(
            "{}…",
            s.chars()
                .take(max_chars.saturating_sub(1))
                .collect::<String>()
        )
    }
}

pub fn build_shell(
    cal: &Calendar,
    s: &mut Scene,
    active: usize,
    w: f32,
    h: f32,
    study: &Study,
    now: DateTime<Local>,
) -> (f32, f32, f32, f32) {
    use Action::*;
    // Keep the rail, header and panels together on wide and ultrawide monitors.
    let margin = (w * 0.018).clamp(16., 24.).max((w - 1200.) * 0.5);
    let top_y = 13.;
    let logo_sz = 28.;

    s.lane = 0;
    s.logo_box = Some((margin + 2., top_y, logo_sz));

    // Top bar brand & clock
    s.label_bold(
        margin + 37.,
        top_y - 2.,
        150.,
        15.,
        theme::TEXT_PRIMARY,
        "P H O E N I X",
    );
    s.mono_label(
        margin + 37.,
        top_y + 16.,
        240.,
        theme::CAPTION,
        theme::TEXT_DIM,
        now.format("%a %d %b  ·  %H:%M").to_string().to_uppercase(),
    );

    // Top-right status pill + Quick capture trigger
    let right_x = w - margin;
    let cta_w = 144.;
    let sync_w = 194.;
    let sync_x = right_x - cta_w - 10. - sync_w;
    let sync_label = if study.online {
        let st = link::status();
        if st.contains("Synced") {
            "● SYNCED · TAILSCALE".to_string()
        } else {
            format!("● {}", short_name(&st.to_uppercase(), 20))
        }
    } else {
        "○ LOCAL · DEVICES".to_string()
    };
    let sync_color = if study.online {
        theme::SKY
    } else {
        theme::TEXT_SECONDARY
    };
    s.card(
        sync_x,
        top_y + 1.,
        sync_w,
        28.,
        14.,
        theme::GLASS,
        0.85,
        if study.online {
            theme::SKY
        } else {
            theme::BORDER
        },
        if study.online { 0.34 } else { 0.12 },
        Tab(4),
    );
    s.mono_center(
        sync_x + 6.,
        top_y + 1.,
        sync_w - 12.,
        28.,
        theme::CAPTION,
        sync_color,
        sync_label,
    );

    s.card(
        right_x - cta_w,
        top_y + 1.,
        cta_w,
        28.,
        14.,
        theme::AMBER,
        0.16,
        theme::AMBER,
        0.48,
        if active == 0 { FocusCapture } else { Add },
    );
    s.bold_center(
        right_x - cta_w,
        top_y + 1.,
        cta_w,
        28.,
        13.,
        theme::AMBER_CREAM,
        if active == 0 {
            "+ Quick Capture"
        } else {
            "+ New Block"
        },
    );

    s.rect(margin, 50., w - margin * 2., 1., 0., theme::BORDER, 0.08, Idle);

    // Collapsible Left Navigation Rail:
    // 48px icon strip stays in normal scene; 252px frosted drawer sits in overlay layer.
    let rail_x = margin;
    let rail_y = 60.;
    let rail_w_collapsed = 48.;
    let rail_w_expanded = 252.;
    let rail_h = (h - rail_y - 16.).max(400.);

    s.card(
        rail_x,
        rail_y,
        rail_w_collapsed,
        rail_h,
        14.,
        theme::RAIL,
        0.86,
        theme::BORDER,
        0.10,
        Idle,
    );

    // Expand toggle icon button at top of collapsed rail
    s.card(
        rail_x + 7.,
        rail_y + 8.,
        34.,
        34.,
        10.,
        theme::SURFACE_ALT,
        0.90,
        theme::SKY,
        0.24,
        ToggleNav,
    );
    s.mdl2_center(
        rail_x + 7.,
        rail_y + 8.,
        34.,
        34.,
        14.,
        theme::TEXT_PRIMARY,
        "\u{E700}",
    );
    s.rect(
        rail_x + 9.,
        rail_y + 49.,
        30.,
        1.,
        0.,
        theme::BORDER,
        0.08,
        Idle,
    );

    let nav_items = [
        ("1", "Command", "\u{E80F}"),
        ("2", "Day Timeline", "\u{E787}"),
        ("3", "S2 Academics", "\u{E8F1}"),
        ("4", "Briefing", "\u{E72C}"),
        ("5", "Settings", "\u{E713}"),
    ];

    let nav_y0 = rail_y + 58.;
    let nav_step = 42.;
    let nav_h = 34.;
    s.nav_anchor = Some((rail_x + 2., nav_y0, nav_step, nav_h));

    for (idx, (_, _, icon)) in nav_items.iter().enumerate() {
        let ny = nav_y0 + idx as f32 * nav_step;
        let is_on = idx == active;
        s.card(
            rail_x + 7.,
            ny,
            34.,
            nav_h,
            10.,
            if is_on {
                theme::SKY_DEEP
            } else {
                theme::BORDER
            },
            if is_on { 0.22 } else { 0.0 },
            if is_on { theme::SKY } else { theme::BORDER },
            if is_on { 0.36 } else { 0.0 },
            Tab(idx),
        );
        s.mdl2_center(
            rail_x + 7.,
            ny,
            34.,
            nav_h,
            14.,
            if is_on {
                theme::SKY
            } else {
                theme::TEXT_SECONDARY
            },
            *icon,
        );
    }

    let today = now.date_naive();
    let streak = execution_streak(study, today);
    let bottom_y = rail_y + rail_h - 42.;
    if bottom_y > nav_y0 + 5. * nav_step + 38. {
        s.card(
            rail_x + 7.,
            bottom_y - 36.,
            34.,
            28.,
            9.,
            theme::SURFACE,
            0.78,
            if streak > 0 {
                theme::AMBER
            } else {
                theme::BORDER
            },
            if streak > 0 { 0.35 } else { 0.08 },
            ToggleNav,
        );
        s.mono_center(
            rail_x + 7.,
            bottom_y - 36.,
            34.,
            28.,
            theme::CAPTION,
            if streak > 0 {
                theme::AMBER_CREAM
            } else {
                theme::TEXT_DIM
            },
            format!("{streak}d"),
        );
    }
    s.card(
        rail_x + 7.,
        bottom_y,
        34.,
        34.,
        10.,
        theme::SURFACE_ALT,
        0.78,
        theme::BORDER,
        0.10,
        OpenPdfRoot,
    );
    s.mdl2_center(
        rail_x + 7.,
        bottom_y,
        34.,
        34.,
        13.5,
        theme::SKY,
        "\u{E838}",
    );

    // Build Expanded Frosted Glass Nav Drawer into overlay layer
    s.nav_drawer = Some((rail_x, rail_y, rail_w_collapsed, rail_w_expanded, rail_h));
    s.overlay_logo_box = Some((rail_x + 12., rail_y + 11., 22.));
    s.set_overlay(true);

    s.label_bold(
        rail_x + 41.,
        rail_y + 13.,
        140.,
        theme::BODY,
        theme::TEXT_PRIMARY,
        "P H O E N I X",
    );
    s.card(
        rail_x + rail_w_expanded - 38.,
        rail_y + 9.,
        28.,
        28.,
        8.,
        theme::SURFACE_ALT,
        0.88,
        theme::BORDER,
        0.16,
        ToggleNav,
    );
    s.mdl2_center(
        rail_x + rail_w_expanded - 38.,
        rail_y + 9.,
        28.,
        28.,
        12.,
        theme::TEXT_SECONDARY,
        "\u{E76B}",
    );

    s.rect(
        rail_x + 12.,
        rail_y + 47.,
        rail_w_expanded - 24.,
        1.,
        0.,
        theme::BORDER,
        0.09,
        Idle,
    );

    let ov_nav_y0 = rail_y + 58.;
    s.overlay_nav_anchor = Some((rail_x + 6., ov_nav_y0, nav_step, nav_h));
    for (idx, (key, title, icon)) in nav_items.iter().enumerate() {
        let ny = ov_nav_y0 + idx as f32 * nav_step;
        let is_on = idx == active;
        s.card(
            rail_x + 11.,
            ny,
            rail_w_expanded - 22.,
            nav_h,
            10.,
            if is_on {
                theme::SKY_DEEP
            } else {
                theme::BORDER
            },
            if is_on { 0.22 } else { 0.0 },
            if is_on { theme::SKY } else { theme::BORDER },
            if is_on { 0.38 } else { 0.0 },
            Tab(idx),
        );
        s.mdl2_center(
            rail_x + 17.,
            ny,
            22.,
            nav_h,
            13.5,
            if is_on {
                theme::SKY
            } else {
                theme::TEXT_SECONDARY
            },
            *icon,
        );
        if is_on {
            s.label_bold(
                rail_x + 45.,
                ny + 8.,
                rail_w_expanded - 82.,
                theme::BODY,
                theme::TEXT_PRIMARY,
                *title,
            );
        } else {
            s.label(
                rail_x + 45.,
                ny + 8.,
                rail_w_expanded - 82.,
                theme::BODY,
                theme::TEXT_SECONDARY,
                *title,
            );
        }
        s.mono_right(
            rail_x + 45.,
            ny + 10.,
            rail_w_expanded - 66.,
            theme::CAPTION,
            if is_on { theme::SKY } else { theme::TEXT_DIM },
            *key,
        );
    }

    // Compact 28D Consistency Matrix inside expanded drawer
    let grid_top = ov_nav_y0 + 5. * nav_step + 10.;
    s.rect(
        rail_x + 14.,
        grid_top - 4.,
        rail_w_expanded - 28.,
        1.,
        0.,
        theme::BORDER,
        0.08,
        Idle,
    );
    s.mono_label(
        rail_x + 14.,
        grid_top + 6.,
        rail_w_expanded - 94.,
        theme::CAPTION,
        theme::TEXT_DIM,
        "28D GRID",
    );
    s.mono_right(
        rail_x + 14.,
        grid_top + 6.,
        rail_w_expanded - 28.,
        theme::CAPTION,
        if streak > 0 {
            theme::AMBER_CREAM
        } else {
            theme::TEXT_DIM
        },
        format!("{streak}d streak"),
    );

    let cells = consistency_grid(study, today);
    let g_pad = 14.;
    let usable_g = rail_w_expanded - g_pad * 2.;
    let col_step = usable_g / 7.;
    let cell_sz = (col_step - 5.).clamp(14., 22.);
    let row_step = cell_sz + 5.;
    let gx0 = rail_x + g_pad + (col_step - cell_sz) * 0.5;
    let gy0 = grid_top + 26.;
    let mut active_days = 0usize;

    for (idx, cell) in cells.iter().enumerate() {
        let col = (idx % 7) as f32;
        let row = (idx / 7) as f32;
        let cx = gx0 + col * col_step;
        let cy = gy0 + row * row_step;
        if cell.score > 0.01 {
            active_days += 1;
        }
        let (fill, alpha, bc, ba) = if cell.score >= 0.72 {
            (theme::AMBER, 0.88, theme::AMBER_CREAM, 0.65)
        } else if cell.score >= 0.35 {
            (theme::SKY, 0.72, theme::SKY, 0.55)
        } else if cell.score > 0.01 {
            (theme::SKY_BRIGHT, 0.32, theme::SKY, 0.30)
        } else {
            (theme::BORDER, 0.04, theme::BORDER, 0.10)
        };
        s.card(
            cx,
            cy,
            cell_sz,
            cell_sz,
            5.,
            fill,
            alpha,
            if cell.is_today { theme::CREAM } else { bc },
            if cell.is_today { 0.92 } else { ba },
            DateJump(cell.date),
        );
    }

    let after_grid = gy0 + 4. * row_step + 4.;
    s.mono_label(
        rail_x + 14.,
        after_grid,
        rail_w_expanded - 28.,
        theme::CAPTION,
        theme::TEXT_DIM,
        format!("{active_days}/28 active days"),
    );

    // Synced PDFs inside expanded drawer
    let pdf_top = after_grid + 24.;
    let rail_bottom = rail_y + rail_h - 12.;
    if rail_bottom - pdf_top >= 74. {
        s.rect(
            rail_x + 14.,
            pdf_top - 4.,
            rail_w_expanded - 28.,
            1.,
            0.,
            theme::BORDER,
            0.08,
            Idle,
        );
        s.mono_label(
            rail_x + 14.,
            pdf_top + 6.,
            rail_w_expanded - 84.,
            theme::CAPTION,
            theme::TEXT_DIM,
            "SYNCED PDFS",
        );
        s.card(
            rail_x + rail_w_expanded - 68.,
            pdf_top + 2.,
            54.,
            21.,
            10.5,
            theme::SURFACE_ALT,
            0.85,
            theme::BORDER,
            0.14,
            OpenPdfRoot,
        );
        s.mono_center(
            rail_x + rail_w_expanded - 68.,
            pdf_top + 2.,
            54.,
            21.,
            theme::CAPTION,
            theme::SKY,
            "Folder",
        );

        let mut py = pdf_top + 30.;
        if cal.pdfs.is_empty() {
            s.wrapped(
                rail_x + 14.,
                py,
                rail_w_expanded - 28.,
                40.,
                theme::CAPTION,
                theme::TEXT_DIM,
                "Drop PDFs into Documents\\Phoenix",
            );
        } else {
            for (pi, pdf) in cal.pdfs.iter().enumerate() {
                if py + 28. > rail_bottom {
                    break;
                }
                s.card(
                    rail_x + 12.,
                    py,
                    rail_w_expanded - 24.,
                    26.,
                    8.,
                    theme::SURFACE,
                    0.78,
                    theme::BORDER,
                    0.10,
                    OpenPdf(pi),
                );
                s.mono_label(
                    rail_x + 20.,
                    py + 6.,
                    rail_w_expanded - 40.,
                    theme::CAPTION,
                    theme::SKY,
                    short_name(&pdf.name, 22),
                );
                py += 31.;
            }
        }
    }

    s.set_overlay(false);

    let gap = theme::PANEL_GAP;
    let mx = rail_x + rail_w_collapsed + gap;
    let mw = (w - mx - margin).max(520.);
    (mx, rail_y, mw, rail_h)
}

pub fn build_command(
    cal: &Calendar,
    s: &mut Scene,
    bounds: (f32, f32, f32, f32),
    study: &Study,
    now: DateTime<Local>,
) {
    use Action::*;
    let (mx, my, mw, mh) = bounds;
    let gap = theme::PANEL_GAP;
    let arena_w = mw * 0.57;
    let runway_x = mx + arena_w + gap;
    let runway_w = (mw - arena_w - gap).max(260.);

    let today = now.date_naive();
    let budget = study.effective_focus_minutes();
    let (hero_idx, tight_gap, ordered) = next_priority(&study.agenda, now, budget);

    s.lane = 1;

    // 1. Quick Capture Bar
    let cap_h = 46.;
    let cap_active = cal.capture_active;
    s.card(
        mx,
        my,
        arena_w,
        cap_h,
        13.,
        theme::SURFACE,
        0.92,
        if cap_active {
            theme::SKY_BRIGHT
        } else {
            theme::BORDER
        },
        if cap_active { 0.65 } else { 0.12 },
        FocusCapture,
    );

    if cap_active {
        let preview = parse_quick_capture(&cal.capture_text, today);
        let badge_w = if preview.is_some() { 132. } else { 96. };
        let typed = if cal.capture_text.is_empty() {
            "│".to_string()
        } else {
            let max_c = ((arena_w - badge_w - 34.) / 8.6).max(16.) as usize;
            let tail: String = cal
                .capture_text
                .chars()
                .rev()
                .take(max_c)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            format!("{tail}│")
        };
        s.label(
            mx + 15.,
            my + 13.,
            arena_w - badge_w - 26.,
            15.,
            theme::TEXT_PRIMARY,
            typed,
        );
        if let Some(p) = preview {
            let tag = if p.time.is_empty() {
                p.date.clone()
            } else {
                format!("{} {}", p.date.get(5..).unwrap_or(&p.date), p.time)
            };
            s.card(
                mx + arena_w - badge_w - 8.,
                my + 8.,
                badge_w,
                30.,
                9.,
                theme::SKY_DEEP,
                0.24,
                theme::SKY,
                0.45,
                SubmitCapture,
            );
            s.mono_center(
                mx + arena_w - badge_w - 8.,
                my + 8.,
                badge_w,
                30.,
                theme::CAPTION,
                theme::AMBER_CREAM,
                format!("Save {tag}"),
            );
        } else {
            s.mono_right(
                mx + arena_w - badge_w - 12.,
                my + 15.,
                badge_w,
                theme::CAPTION,
                theme::TEXT_DIM,
                "ENTER / ESC",
            );
        }
    } else {
        s.label(
            mx + 15.,
            my + 13.,
            arena_w - 106.,
            theme::BODY,
            theme::TEXT_DIM,
            "Quick capture: \"it lab 4pm tomorrow\" — Enter",
        );
        s.mono_right(
            mx + arena_w - 94.,
            my + 15.,
            78.,
            theme::CAPTION,
            theme::SKY,
            "[/] TYPE",
        );
    }

    // 2. Hero Priority Block + Live Lock-In Tunnel
    let first_y = my + cap_h + gap;
    let lock_on = cal.lock_running;
    let active_entry = cal
        .lock_target_id
        .as_ref()
        .and_then(|id| {
            study
                .agenda
                .entries
                .iter()
                .enumerate()
                .find(|(_, e)| &e.id == id)
        })
        .or_else(|| hero_idx.map(|i| (i, &study.agenda.entries[i])));

    let title_h = if lock_on {
        0.
    } else if let Some((_, entry)) = active_entry {
        crate::render::heading_height(&entry.title, arena_w - 36.)
    } else {
        0.
    };
    let hero_h = if lock_on {
        196.
    } else if active_entry.is_some() {
        156. + title_h
    } else {
        150.
    };
    let review_first = !cal.show_trend && !lock_on && active_entry.is_none();
    let available = my + mh - first_y - hero_h - gap;
    let review_h = available.min(224.);
    let hero_y = if review_first { first_y + review_h + gap } else { first_y };
    s.card(
        mx,
        hero_y,
        arena_w,
        hero_h,
        16.,
        theme::HERO_CARD,
        0.95,
        if lock_on {
            theme::AMBER
        } else {
            theme::SKY
        },
        if lock_on { 0.48 } else { 0.28 },
        Idle,
    );

    let eyebrow = if lock_on {
        if cal.lock_paused {
            "LOCK-IN PAUSED"
        } else {
            "LOCK-IN ACTIVE"
        }
    } else if active_entry.is_some() {
        "NEXT PRIORITY BLOCK"
    } else {
        "CLEAR DECK"
    };
    s.mono_label(
        mx + 18.,
        hero_y + 15.,
        arena_w * 0.55,
        theme::CAPTION,
        if lock_on {
            theme::AMBER
        } else {
            theme::SKY
        },
        eyebrow,
    );

    if let Some(gap_mins) = tight_gap {
        s.mono_right(
            mx + 18.,
            hero_y + 15.,
            arena_w - 36.,
            theme::CAPTION,
            theme::AMBER_CREAM,
            format!("{gap_mins}m WINDOW"),
        );
    } else if let Some((_, e)) = active_entry {
        let meta = if !e.subject.is_empty() {
            e.subject.clone()
        } else if !e.kind.is_empty() {
            e.kind.to_uppercase()
        } else {
            "FOCUS".to_string()
        };
        s.mono_right(
            mx + 18.,
            hero_y + 15.,
            arena_w - 36.,
            theme::CAPTION,
            theme::TEXT_SECONDARY,
            short_name(&meta, 22),
        );
    }

    if lock_on {
        let rem = cal.lock_remaining_secs();
        let mins = rem / 60;
        let secs = rem % 60;
        let title_str = active_entry
            .map(|(_, e)| short_name(&e.title, 48))
            .unwrap_or_else(|| format!("{budget}m Deep Focus Block"));
        s.label_bold(
            mx + 18.,
            hero_y + 38.,
            arena_w - 36.,
            17.,
            theme::TEXT_PRIMARY,
            title_str,
        );
        s.mono_label(
            mx + 18.,
            hero_y + 66.,
            arena_w - 36.,
            38.,
            if rem == 0 {
                theme::MINT
            } else {
                theme::AMBER_CREAM
            },
            if rem == 0 {
                "00:00  DONE".to_string()
            } else {
                format!("{mins:02}:{secs:02}")
            },
        );
        s.bars.push(BarScene {
            x: mx + 18.,
            y: hero_y + 124.,
            w: arena_w - 36.,
            h: 8.,
            ratio: cal.lock_progress(),
            color: if rem == 0 {
                theme::MINT
            } else {
                theme::AMBER
            },
            track_color: theme::BORDER,
        });

        let btn_y = hero_y + hero_h - 48.;
        let finish_w = (arena_w - 52.) * 0.48;
        let pause_w = (arena_w - 52.) * 0.28;
        let cancel_w = arena_w - 52. - finish_w - pause_w;
        s.card(
            mx + 18.,
            btn_y,
            finish_w,
            34.,
            16.,
            theme::MINT,
            0.92,
            theme::MINT,
            0.65,
            FinishLock,
        );
        s.bold_center(
            mx + 18.,
            btn_y,
            finish_w,
            34.,
            theme::BODY,
            theme::BG,
            "✓ Complete & Log",
        );
        s.button(
            mx + 18. + finish_w + 8.,
            btn_y,
            pause_w,
            34.,
            if cal.lock_paused { "Resume" } else { "Pause" },
            ToggleLockPause,
            false,
        );
        s.button(
            mx + 18. + finish_w + pause_w + 16.,
            btn_y,
            cancel_w,
            34.,
            "Cancel",
            CancelLock,
            false,
        );
    } else if let Some((h_idx, e)) = active_entry {
        s.wrapped(
            mx + 18.,
            hero_y + 32.,
            arena_w - 36.,
            title_h,
            theme::HEADING,
            theme::TEXT_PRIMARY,
            &e.title,
        );
        let meta_y = hero_y + 32. + title_h;
        let due_str = if e.time.is_empty() {
            e.date.clone()
        } else {
            format!("{} · {}", e.date, e.time)
        };
        let matching_pdf = if !e.subject.is_empty() {
            cal.pdfs
                .iter()
                .enumerate()
                .find(|(_, p)| p.code.eq_ignore_ascii_case(&e.subject))
        } else {
            None
        };
        if let Some((pdf_idx, pdf)) = matching_pdf {
            s.mono_label(
                mx + 18.,
                meta_y + 4.,
                arena_w * 0.44,
                13.,
                theme::TEXT_SECONDARY,
                due_str,
            );
            let pw = (arena_w * 0.48).min(200.);
            s.card(
                mx + arena_w - 18. - pw,
                meta_y,
                pw,
                24.,
                12.,
                theme::SURFACE_ALT,
                0.88,
                theme::SKY,
                0.30,
                OpenPdf(pdf_idx),
            );
            s.mono_center(
                mx + arena_w - 18. - pw + 6.,
                meta_y,
                pw - 12.,
                24.,
                theme::CAPTION,
                theme::SKY,
                format!("PDF: {} ↗", short_name(&pdf.name, 16)),
            );
        } else {
            s.mono_label(
                mx + 18.,
                meta_y + 4.,
                arena_w - 36.,
                13.,
                theme::TEXT_SECONDARY,
                due_str,
            );
        }

        let chip_y = meta_y + 32.;
        let cw = 48.;
        for (ci, mins) in [15u16, 25, 45, 60].into_iter().enumerate() {
            let cx = mx + 18. + ci as f32 * (cw + 7.);
            let selected = budget == mins;
            s.card(
                cx,
                chip_y,
                cw,
                24.,
                12.,
                if selected {
                    theme::AMBER
                } else {
                    theme::SURFACE_ALT
                },
                if selected { 0.22 } else { 0.72 },
                if selected {
                    theme::AMBER
                } else {
                    theme::BORDER
                },
                if selected { 0.58 } else { 0.10 },
                Budget(mins),
            );
            s.mono_center(
                cx,
                chip_y,
                cw,
                24.,
                theme::CAPTION,
                if selected {
                    theme::AMBER_CREAM
                } else {
                    theme::TEXT_SECONDARY
                },
                format!("{mins}m"),
            );
        }

        let btn_y = hero_y + hero_h - 48.;
        let start_w = ((arena_w - 52.) * 0.48).max(150.);
        let done_w = ((arena_w - 52.) * 0.29).max(84.);
        let edit_w = (arena_w - 52. - start_w - done_w).max(66.);
        s.button(
            mx + 18.,
            btn_y,
            start_w,
            34.,
            &format!("▶ Enter Lock-In ({budget}m)"),
            StartLock,
            true,
        );
        s.button(
            mx + 18. + start_w + 8.,
            btn_y,
            done_w,
            34.,
            "✓ Done",
            ToggleTodayDone(h_idx),
            false,
        );
        s.button(
            mx + 18. + start_w + done_w + 16.,
            btn_y,
            edit_w,
            34.,
            "Edit",
            Edit(h_idx),
            false,
        );
    } else {
        s.label_bold(
            mx + 18.,
            hero_y + 34.,
            arena_w - 36.,
            theme::HEADING,
            theme::TEXT_PRIMARY,
            "Everything urgent is clear",
        );
        s.label(
            mx + 18.,
            hero_y + 66.,
            arena_w - 36.,
            theme::BODY,
            theme::TEXT_SECONDARY,
            "Capture a task above or start a focus session.",
        );
        let btn_y = hero_y + hero_h - 50.;
        s.button(
            mx + 18.,
            btn_y,
            182.,
            36.,
            &format!("▶ Start {budget}m Focus"),
            StartLock,
            true,
        );
        s.button(mx + 210., btn_y, 130., 36., "+ Schedule", Add, false);
    }

    // Keep review above the open timer on days without a priority.
    let traj_y = if review_first { first_y } else { hero_y + hero_h + gap };
    let curve_pts = momentum_curve(study, today);
    let chart_limit = if curve_pts.iter().any(|d| d.score > 0.) {
        300.
    } else {
        232.
    };
    let traj_h = if cal.show_trend { available.min(chart_limit) } else { review_h };
    s.card(
        mx,
        traj_y,
        arena_w,
        traj_h,
        16.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        Idle,
    );

    if !cal.show_trend {
        crate::review::draw(cal, s, &study.agenda, today, (mx, traj_y, arena_w, traj_h));
    } else {
        s.button(mx + arena_w - 106., traj_y + 9., 90., 28., "Review", ToggleTrend, false);
        let today_pct = curve_pts
            .last()
            .map(|d| (d.score * 100.).round() as i32)
            .unwrap_or(0);
        s.mono_label(
            mx + 18.,
            traj_y + 15.,
            arena_w * 0.68,
            theme::CAPTION,
            theme::TEXT_DIM,
            "7-DAY TREND",
        );
        s.mono_right(
            mx + 18.,
            traj_y + 15.,
            arena_w - 130.,
            theme::CAPTION,
            theme::SKY,
            format!("TODAY {today_pct}%"),
        );

        let graph_y = traj_y + 38.;
        let graph_h = (traj_h - 94.).max(76.);
        let scores: Vec<f32> = curve_pts.iter().map(|d| d.score).collect();
        let labels: Vec<String> = curve_pts.iter().map(|d| d.label.clone()).collect();
        s.curves.push(TrajectoryScene {
            x: mx + 14.,
            y: graph_y,
            w: arena_w - 28.,
            h: graph_h,
            scores,
            labels: labels.clone(),
        });

        let n_lbl = labels.len().max(1);
        let lbl_w = (arena_w - 44.) / (n_lbl - 1).max(1) as f32;
        for (li, lbl) in labels.iter().enumerate() {
            let lx = mx + 22. + li as f32 * lbl_w - 10.;
            let is_today = li + 1 == n_lbl;
            s.mono_center(
                lx,
                graph_y + graph_h - 16.,
                20.,
                16.,
                theme::CAPTION,
                if is_today {
                    theme::AMBER_CREAM
                } else {
                    theme::TEXT_DIM
                },
                lbl,
            );
        }

        let insight = cockpit_insight(study, now);
        s.wrapped(
            mx + 18.,
            traj_y + traj_h - 50.,
            arena_w - 36.,
            42.,
            theme::BODY,
            theme::AMBER_CREAM,
            insight,
        );
    }

    // 4. Right Runway: Upcoming Today + S2 Attendance Watch
    let today_iso = today.to_string();
    let mut list_indices = ordered;
    for (idx, e) in study.agenda.entries.iter().enumerate() {
        if !e.deleted
            && e.date == today_iso
            && e.done
            && !matches!(e.kind.as_str(), "academic" | "confirmed" | "holiday")
            && !list_indices.contains(&idx)
        {
            list_indices.push(idx);
        }
    }

    // Size the queue in complete rows and leave room for attendance below it.
    let queue_step = 52.;
    let queue_capacity = ((mh * 0.50 - 52.) / queue_step).floor().max(1.) as usize;
    let visible = list_indices.len().min(queue_capacity);
    let up_h = if visible == 0 {
        80.
    } else {
        52. + visible as f32 * queue_step
    };
    s.card(
        runway_x,
        my,
        runway_w,
        up_h,
        16.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        Idle,
    );
    s.mono_label(
        runway_x + 16.,
        my + 15.,
        runway_w - 94.,
        theme::CAPTION,
        theme::TEXT_DIM,
        "UPCOMING TODAY",
    );
    s.card(
        runway_x + runway_w - 80.,
        my + 11.,
        64.,
        24.,
        12.,
        theme::SURFACE_ALT,
        0.85,
        theme::BORDER,
        0.12,
        Tab(1),
    );
    s.mono_center(
        runway_x + runway_w - 80.,
        my + 11.,
        64.,
        24.,
        theme::CAPTION,
        theme::SKY,
        "Timeline",
    );

    let mut uy = my + 44.;
    if list_indices.is_empty() {
        s.label(
            runway_x + 16.,
            uy,
            runway_w - 32.,
            theme::BODY,
            theme::TEXT_DIM,
            "No pending blocks today.",
        );
    } else {
        for idx in list_indices.into_iter().take(visible) {
            let e = &study.agenda.entries[idx];
            s.card(
                runway_x + 14.,
                uy,
                runway_w - 28.,
                46.,
                10.,
                theme::SURFACE,
                if e.done { 0.45 } else { 0.84 },
                if !e.done
                    && matches!(
                        e.kind.as_str(),
                        "deadline" | "exam" | "submission" | "assignment"
                    )
                {
                    theme::AMBER
                } else {
                    theme::BORDER
                },
                if e.done { 0.06 } else { 0.14 },
                Edit(idx),
            );
            s.label(
                runway_x + 24.,
                uy + 5.,
                runway_w - 76.,
                theme::BODY,
                if e.done {
                    theme::TEXT_DIM
                } else {
                    theme::TEXT_PRIMARY
                },
                &e.title,
            );
            let sub = format!(
                "{}{}",
                if e.date == today_iso {
                    "Today".to_string()
                } else {
                    e.date.get(5..).unwrap_or(&e.date).to_string()
                },
                if e.time.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", e.time)
                }
            );
            s.mono_label(
                runway_x + 24.,
                uy + 24.,
                runway_w - 76.,
                theme::CAPTION,
                theme::TEXT_DIM,
                sub,
            );
            s.card(
                runway_x + runway_w - 46.,
                uy + 11.,
                24.,
                24.,
                12.,
                if e.done {
                    theme::SKY_BRIGHT
                } else {
                    theme::BORDER
                },
                if e.done { 0.90 } else { 0.07 },
                if e.done { theme::SKY } else { theme::BORDER },
                if e.done { 0.55 } else { 0.18 },
                ToggleTodayDone(idx),
            );
            s.bold_center(
                runway_x + runway_w - 46.,
                uy + 11.,
                24.,
                24.,
                13.,
                if e.done {
                    theme::BG
                } else {
                    theme::TEXT_SECONDARY
                },
                if e.done { "✓" } else { "" },
            );
            uy += queue_step;
        }
    }

    // 5. Right Runway Bottom: S2 Attendance Watch
    let s2_y = my + up_h + gap;
    let attendance = s.tiles.len();
    let s2_h = my + mh - s2_y;
    s.card(
        runway_x,
        s2_y,
        runway_w,
        s2_h,
        16.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        Idle,
    );
    s.mono_label(
        runway_x + 16.,
        s2_y + 15.,
        runway_w - 88.,
        theme::CAPTION,
        theme::TEXT_DIM,
        "S2 ATTENDANCE WATCH",
    );
    s.card(
        runway_x + runway_w - 74.,
        s2_y + 11.,
        58.,
        24.,
        12.,
        theme::SURFACE_ALT,
        0.85,
        theme::BORDER,
        0.12,
        Tab(2),
    );
    s.mono_center(
        runway_x + runway_w - 74.,
        s2_y + 11.,
        58.,
        24.,
        theme::CAPTION,
        theme::SKY,
        "All S2",
    );

    let mut ranked_s2: Vec<(i32, usize, Option<crate::semester::AttendanceStats>)> = COURSES
        .iter()
        .enumerate()
        .map(|(idx, _)| {
            let st = attendance_stats(&study.agenda.entries, idx);
            let sort_key = match &st {
                Some(v) if v.gap > 0 => -1000 - v.gap,
                Some(v) => v.safe_hours,
                None => 5000 + idx as i32,
            };
            (sort_key, idx, st)
        })
        .collect();
    ranked_s2.sort_by_key(|r| (r.0, r.1));

    let mut sy = s2_y + 44.;
    for (_, idx, st) in ranked_s2 {
        // An unlogged course has no percentage to plot. Keep its name and
        // status in a single row, distinct from a recorded 0% attendance.
        let row_h = if st.is_some() { 40. } else { 32. };
        if sy + row_h > s2_y + s2_h - 12. {
            break;
        }
        let c = &COURSES[idx];
        s.card(
            runway_x + 14.,
            sy,
            runway_w - 28.,
            row_h,
            10.,
            theme::SURFACE,
            0.78,
            theme::BORDER,
            0.09,
            SelectCourse(idx),
        );
        s.label(
            runway_x + 24.,
            sy + 6.,
            runway_w - if st.is_some() { 144. } else { 100. },
            14.,
            theme::TEXT_PRIMARY,
            c.1,
        );

        let (pct_str, bar_color) = if let Some(v) = st {
            let col = if v.gap > 0 {
                theme::CORAL
            } else if v.safe_hours <= 1 {
                theme::AMBER
            } else {
                theme::MINT
            };
            let tag = if v.gap > 0 {
                format!("{:.0}% (-{}h)", v.percent, v.gap)
            } else {
                format!("{:.0}% (+{}h)", v.percent, v.safe_hours)
            };
            s.bars.push(BarScene {
                x: runway_x + 24.,
                y: sy + 27.,
                w: runway_w - 48.,
                h: 4.5,
                ratio: (v.percent as f32 / 100.).clamp(0., 1.),
                color: col,
                track_color: theme::BORDER,
            });
            (tag, col)
        } else {
            ("No log".to_string(), theme::TEXT_DIM)
        };
        s.mono_right(
            runway_x + 24.,
            sy + 7.,
            runway_w - 48.,
            theme::CAPTION,
            bar_color,
            pct_str,
        );
        sy += row_h + 6.;
    }
    s.fit_panel(attendance, 12.);
}

pub fn build_academics(
    cal: &Calendar,
    s: &mut Scene,
    bounds: (f32, f32, f32, f32),
    study: &Study,
) {
    use Action::*;
    let (mx, my, mw, mh) = bounds;
    let gap = theme::PANEL_GAP;
    let mh = mh.min(514.);
    let list_w = mw * 0.35;
    let detail_x = mx + list_w + gap;
    let detail_w = (mw - list_w - gap).max(320.);

    s.lane = 1;

    // Left panel: All 8 S2 subjects
    s.card(
        mx,
        my,
        list_w,
        mh,
        16.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        Idle,
    );
    s.mono_label(
        mx + 16.,
        my + 15.,
        list_w - 32.,
        theme::CAPTION,
        theme::TEXT_DIM,
        "AISAT · CSE 2026 / S2",
    );

    let mut cy = my + 39.;
    let row_h = ((mh - 50.) / 8. - 6.).clamp(40., 70.);
    for (idx, course) in COURSES.iter().enumerate() {
        let selected = cal.s2_selected == idx;
        let st = attendance_stats(&study.agenda.entries, idx);
        s.card(
            mx + 12.,
            cy,
            list_w - 24.,
            row_h,
            11.,
            if selected {
                theme::SKY_DEEP
            } else {
                theme::SURFACE
            },
            if selected { 0.22 } else { 0.80 },
            if selected {
                theme::SKY
            } else {
                theme::BORDER
            },
            if selected { 0.45 } else { 0.09 },
            SelectCourse(idx),
        );
        s.label_bold(
            mx + 22.,
            cy + (row_h * 0.14).max(6.),
            list_w - 92.,
            theme::BODY,
            theme::TEXT_PRIMARY,
            course.1,
        );
        s.mono_label(
            mx + 22.,
            cy + (row_h * 0.52).max(22.),
            list_w - 92.,
            theme::CAPTION,
            theme::TEXT_DIM,
            format!("{} · {}cr", course.0, course.2.max(1)),
        );
        let (badge, col) = match st {
            Some(v) => (
                format!("{:.0}%", v.percent),
                if v.gap > 0 {
                    theme::CORAL
                } else if v.safe_hours <= 1 {
                    theme::AMBER
                } else {
                    theme::MINT
                },
            ),
            None => ("—".to_string(), theme::TEXT_DIM),
        };
        s.mono_right(mx + 22., cy + (row_h * 0.28).max(11.), list_w - 44., 13., col, badge);
        cy += row_h + 6.;
    }

    // Right panel: Selected Course Detail
    let detail = s.tiles.len();
    let idx = cal.s2_selected.min(COURSES.len() - 1);
    let course = &COURSES[idx];
    let saved_entry = record(&study.agenda.entries, idx);
    let v = fields(saved_entry);
    let st = attendance_stats(&study.agenda.entries, idx);
    let (status, gp) = estimate(idx, &v).unwrap_or_else(|e| (e.into(), None));
    let sgpa_str = projection(&study.agenda.entries, idx, &v);

    s.card(
        detail_x,
        my,
        detail_w,
        mh,
        16.,
        theme::HERO_CARD,
        0.92,
        theme::SKY,
        0.22,
        Idle,
    );

    s.mono_label(
        detail_x + 20.,
        my + 16.,
        detail_w - 40.,
        theme::CAPTION,
        theme::SKY,
        format!("{}  ·  {} CREDITS  ·  CIA / {}", course.0, course.2.max(1), course.3),
    );
    let title_h = crate::render::heading_height(course.1, detail_w - 40.);
    s.wrapped(
        detail_x + 20.,
        my + 34.,
        detail_w - 40.,
        title_h,
        theme::HEADING,
        theme::TEXT_PRIMARY,
        course.1,
    );
    if !v[0].is_empty() {
        s.mono_label(
            detail_x + 20.,
            my + 36. + title_h,
            detail_w - 40.,
            theme::CAPTION,
            theme::AMBER_CREAM,
            format!("FACULTY: {}", v[0]),
        );
    }

    let att_y = my + title_h + if v[0].is_empty() { 40. } else { 60. };
    s.card(
        detail_x + 20.,
        att_y,
        detail_w - 40.,
        138.,
        13.,
        theme::SURFACE,
        0.88,
        theme::BORDER,
        0.10,
        Idle,
    );
    s.mono_label(
        detail_x + 34.,
        att_y + 13.,
        detail_w - 68.,
        theme::CAPTION,
        theme::TEXT_DIM,
        "ATTENDANCE STATUS (75% THRESHOLD)",
    );

    let (pct_big, counts_line, ratio, bar_col) = match st {
        Some(stats) => {
            let c = if stats.gap > 0 {
                theme::CORAL
            } else if stats.safe_hours <= 1 {
                theme::AMBER
            } else {
                theme::MINT
            };
            (
                format!("{:.1}%", stats.percent),
                format!(
                    "{}/{}h attended  ({}h duty)  ·  {}",
                    stats.attended,
                    stats.total,
                    stats.duty,
                    if stats.gap > 0 {
                        format!("Need +{}h", stats.gap)
                    } else {
                        format!("Safe +{}h", stats.safe_hours)
                    }
                ),
                (stats.percent as f32 / 100.).clamp(0., 1.),
                c,
            )
        }
        None => ("—".to_string(), status, 0., theme::TEXT_SECONDARY),
    };
    s.mono_label(detail_x + 34., att_y + 33., 150., 25., bar_col, pct_big);
    s.mono_label(
        detail_x + 34.,
        att_y + 66.,
        detail_w - 68.,
        13.,
        theme::TEXT_SECONDARY,
        counts_line,
    );
    s.bars.push(BarScene {
        x: detail_x + 34.,
        y: att_y + 88.,
        w: detail_w - 68.,
        h: 7.,
        ratio,
        color: bar_col,
        track_color: theme::BORDER,
    });

    let btn_w = ((detail_w - 80.) / 2.).max(105.);
    s.button(
        detail_x + 34.,
        att_y + 101.,
        btn_w,
        29.,
        "+1 Attended",
        AttendDelta(idx, 1, 1),
        true,
    );
    s.button(
        detail_x + 46. + btn_w,
        att_y + 101.,
        btn_w,
        29.,
        "+1 Missed",
        AttendDelta(idx, 0, 1),
        false,
    );

    let marks_y = att_y + 152.;
    s.card(
        detail_x + 20.,
        marks_y,
        detail_w - 40.,
        108.,
        13.,
        theme::SURFACE,
        0.88,
        theme::BORDER,
        0.10,
        Idle,
    );
    s.mono_label(
        detail_x + 34.,
        marks_y + 13.,
        detail_w - 68.,
        theme::CAPTION,
        theme::TEXT_DIM,
        "MARKS & PROJECTED GRADE",
    );
    let cia_txt = if v[4].is_empty() { "—" } else { &v[4] };
    let ese_txt = if v[5].is_empty() { "—" } else { &v[5] };
    let gp_txt = gp.map_or("—".to_string(), |g| format!("{g:.1}"));
    s.mono_label(
        detail_x + 34.,
        marks_y + 38.,
        detail_w - 68.,
        15.,
        theme::AMBER_CREAM,
        format!(
            "CIA {cia_txt}/{}   ·   ESE {ese_txt}/{}   ·   GP {gp_txt}",
            course.3,
            100 - course.3
        ),
    );
    s.mono_label(
        detail_x + 34.,
        marks_y + 68.,
        detail_w - 68.,
        13.,
        theme::SKY,
        sgpa_str,
    );

    let act_y = marks_y + 124.;
    let half_w = (detail_w - 50.) * 0.5;
    s.button(
        detail_x + 20.,
        act_y,
        half_w,
        36.,
        "Edit Hours & Marks",
        CoursePage(idx),
        false,
    );
    s.button(
        detail_x + 30. + half_w,
        act_y,
        half_w,
        36.,
        "Open Course PDFs",
        CourseFiles(idx),
        false,
    );

    let end_y = s.fit_panel(detail, if cal.note.is_empty() { 18. } else { 42. });
    if !cal.note.is_empty() {
        s.mono_label(
            detail_x + 20.,
            end_y - 30.,
            detail_w - 40.,
            theme::CAPTION,
            theme::AMBER_CREAM,
            &cal.note,
        );
    }
}

pub fn build_briefing(
    cal: &Calendar,
    s: &mut Scene,
    bounds: (f32, f32, f32, f32),
    study: &Study,
    now: DateTime<Local>,
) {
    use Action::*;
    let (mx, my, mw, mh) = bounds;
    let gap = theme::PANEL_GAP;
    let left_w = mw * 0.58;
    let right_x = mx + left_w + gap;
    let right_w = (mw - left_w - gap).max(260.);

    s.lane = 1;

    // Left: Daily Briefing
    let sections = briefing_sections(study, now, study.effective_focus_minutes());
    let section_height = |lines: usize| (40. + lines as f32 * 22.).min(172.);
    let briefing = s.tiles.len();
    let sync_h = if cal.note.is_empty() { 322. } else { 346. };
    s.card(
        mx,
        my,
        left_w,
        mh,
        16.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        Idle,
    );
    s.mono_label(
        mx + 18.,
        my + 16.,
        left_w - 36.,
        theme::CAPTION,
        theme::AMBER,
        "DAILY BRIEFING",
    );
    s.label_bold(
        mx + 18.,
        my + 36.,
        left_w - 36.,
        theme::HEADING,
        theme::TEXT_PRIMARY,
        now.format("%A, %B %d").to_string(),
    );

    let mut by = my + 76.;
    for sec in sections {
        let card_h = section_height(sec.lines.len()).min(my + mh - 14. - by);
        if card_h < section_height(1) {
            break;
        }
        s.card(
            mx + 16.,
            by,
            left_w - 32.,
            card_h,
            13.,
            if sec.accent {
                theme::HERO_CARD
            } else {
                theme::SURFACE
            },
            0.88,
            if sec.accent {
                theme::SKY
            } else {
                theme::BORDER
            },
            if sec.accent { 0.30 } else { 0.09 },
            Idle,
        );
        s.mono_label(
            mx + 28.,
            by + 11.,
            left_w - 56.,
            theme::CAPTION,
            if sec.accent {
                theme::SKY
            } else {
                theme::AMBER_CREAM
            },
            sec.heading,
        );
        let mut ly = by + 31.;
        for line in sec.lines {
            if ly + 20. > by + card_h - 4. {
                break;
            }
            s.label(
                mx + 28.,
                ly,
                left_w - 56.,
                theme::BODY,
                theme::TEXT_PRIMARY,
                line,
            );
            ly += 22.;
        }
        by += card_h + 10.;
    }

    s.fit_panel(briefing, 16.);

    // Right: Snapshot & Quick Sync Control
    s.card(
        right_x,
        my,
        right_w,
        sync_h,
        16.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        Idle,
    );
    s.mono_label(
        right_x + 18.,
        my + 16.,
        right_w - 36.,
        theme::CAPTION,
        theme::TEXT_DIM,
        "SYNC OVERVIEW",
    );
    s.mono_label(
        right_x + 18.,
        my + 41.,
        right_w - 36.,
        13.,
        if study.online {
            theme::SKY
        } else {
            theme::TEXT_SECONDARY
        },
        link::status(),
    );
    s.label(
        right_x + 18.,
        my + 64.,
        right_w - 36.,
        theme::BODY,
        theme::TEXT_SECONDARY,
        if study.phone.is_empty() {
            "Pair once from Android -> Devices".to_string()
        } else {
            format!("Phone: {}", study.phone)
        },
    );

    s.button(
        right_x + 18.,
        my + 100.,
        right_w - 36.,
        36.,
        if study.online {
            "Turn off Tailscale sync"
        } else {
            "Enable Tailscale sync"
        },
        Enable,
        study.online,
    );

    s.button(
        right_x + 18.,
        my + 148.,
        right_w - 36.,
        36.,
        "Open Full Settings",
        Tab(4),
        false,
    );

    let budget = study.effective_focus_minutes();
    s.card(
        right_x + 18.,
        my + 202.,
        right_w - 36.,
        102.,
        13.,
        theme::SURFACE,
        0.82,
        theme::BORDER,
        0.09,
        Idle,
    );
    s.mono_label(
        right_x + 32.,
        my + 214.,
        right_w - 64.,
        theme::CAPTION,
        theme::TEXT_DIM,
        "FOCUS ENGINE",
    );
    s.label_bold(
        right_x + 32.,
        my + 236.,
        right_w - 64.,
        16.,
        theme::AMBER_CREAM,
        format!("{budget}m Default Sprint"),
    );
    s.mono_label(
        right_x + 32.,
        my + 266.,
        right_w - 64.,
        theme::CAPTION,
        theme::TEXT_SECONDARY,
        format!(
            "Silk waves: {}",
            if study.motion { "On" } else { "Off" }
        ),
    );

    if !cal.note.is_empty() {
        s.mono_label(
            right_x + 18.,
            my + sync_h - 30.,
            right_w - 36.,
            theme::CAPTION,
            theme::AMBER_CREAM,
            &cal.note,
        );
    }
}

pub fn build_settings(
    cal: &Calendar,
    s: &mut Scene,
    bounds: (f32, f32, f32, f32),
    study: &Study,
) {
    use Action::*;
    let (mx, my, mw, mh) = bounds;
    let gap = theme::PANEL_GAP;
    let mh = mh.min(476.);
    let left_w = mw * 0.48;
    let right_x = mx + left_w + gap;
    let right_w = (mw - left_w - gap).max(340.);

    s.lane = 1;

    // Left panel: Preferences, Focus & Keyboard Controls
    s.card(
        mx,
        my,
        left_w,
        mh,
        16.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        Idle,
    );
    s.mono_label(
        mx + 18.,
        my + 16.,
        left_w - 36.,
        theme::CAPTION,
        theme::AMBER,
        "PREFERENCES & WORKSPACE",
    );
    s.label_bold(
        mx + 18.,
        my + 36.,
        left_w - 36.,
        theme::HEADING,
        theme::TEXT_PRIMARY,
        "Desktop Settings",
    );

    s.mono_label(
        mx + 18.,
        my + 78.,
        left_w - 36.,
        theme::CAPTION,
        theme::TEXT_DIM,
        "DEFAULT LOCK-IN DURATION",
    );
    let budget = study.effective_focus_minutes();
    let chip_w = ((left_w - 60.) / 4.).clamp(56., 116.);
    for (ci, mins) in [15u16, 25, 45, 60].into_iter().enumerate() {
        let cx = mx + 18. + ci as f32 * (chip_w + 8.);
        let on = budget == mins;
        s.button(cx, my + 98., chip_w, 34., &format!("{mins}m"), Budget(mins), on);
    }

    s.mono_label(
        mx + 18.,
        my + 148.,
        left_w - 36.,
        theme::CAPTION,
        theme::TEXT_DIM,
        "GLASS MOTION & MATERIALS",
    );
    s.button(
        mx + 18.,
        my + 168.,
        left_w - 36.,
        36.,
        if study.motion {
            "Silk Waves & Glass Animation · On"
        } else {
            "Silk Waves & Glass Animation · Off"
        },
        Motion,
        study.motion,
    );
    s.button(
        mx + 18.,
        my + 214.,
        left_w - 36.,
        36.,
        "Open Documents\\Phoenix PDF Folder",
        OpenPdfRoot,
        false,
    );

    // Keyboard shortcuts card
    let kb_y = my + 266.;
    let kb_h = 160.;
    s.card(
        mx + 18.,
        kb_y,
        left_w - 36.,
        kb_h,
        13.,
        theme::SURFACE,
        0.84,
        theme::BORDER,
        0.09,
        Idle,
    );
    s.mono_label(
        mx + 32.,
        kb_y + 13.,
        left_w - 64.,
        theme::CAPTION,
        theme::SKY,
        "KEYBOARD SHORTCUTS",
    );
    for (li, (key, action)) in [
        ("1–5 / ← →", "Switch workspace views"),
        ("M", "Expand / collapse navigation"),
        ("/ or N", "Quick Capture"),
        ("Space", "Start / pause Lock-In timer"),
        ("Esc", "Close drawer or cancel edit"),
    ]
    .into_iter()
    .enumerate()
    {
        let ry = kb_y + 36. + li as f32 * 23.;
        if ry + 18. > kb_y + kb_h - 6. {
            break;
        }
        s.mono_label(mx + 32., ry, 72., theme::CAPTION, theme::SKY, key);
        s.label(mx + 108., ry - 1., left_w - 140., 14., theme::TEXT_SECONDARY, action);
    }

    s.mono_label(
        mx + 18.,
        my + mh - 30.,
        left_w - 36.,
        theme::CAPTION,
        theme::TEXT_DIM,
        concat!("Phoenix ", env!("CARGO_PKG_VERSION"), " · Direct2D · DPAPI Local Vault"),
    );

    // Right panel: Tailscale Sync, Pair Code, Vault Backup/Restore
    let devices = s.tiles.len();
    s.card(
        right_x,
        my,
        right_w,
        mh,
        16.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        Idle,
    );
    s.mono_label(
        right_x + 18.,
        my + 16.,
        right_w - 36.,
        theme::CAPTION,
        theme::SKY,
        "DEVICES & ENCRYPTED SYNC",
    );

    s.button(
        right_x + 18.,
        my + 42.,
        right_w - 36.,
        36.,
        if study.online {
            "Turn off Tailscale sync"
        } else {
            "Enable Tailscale sync"
        },
        Enable,
        study.online,
    );

    s.mono_label(
        right_x + 18.,
        my + 92.,
        right_w - 36.,
        13.,
        theme::SKY,
        link::status(),
    );
    s.label(
        right_x + 18.,
        my + 114.,
        right_w - 36.,
        theme::BODY,
        theme::TEXT_SECONDARY,
        if study.phone.is_empty() {
            "Open Android → Devices once to pair".to_string()
        } else {
            format!("Paired Phone: {}", study.phone)
        },
    );

    s.button(
        right_x + 18.,
        my + 146.,
        right_w - 36.,
        36.,
        if cal.reveal {
            "Hide pairing code"
        } else {
            "Show pairing code"
        },
        Reveal,
        false,
    );

    let mut dy = my + 194.;
    if cal.reveal {
        let first: String = study.code.chars().take(16).collect();
        let second: String = study.code.chars().skip(16).collect();
        s.card(
            right_x + 18.,
            dy,
            right_w - 36.,
            56.,
            10.,
            theme::SURFACE,
            0.92,
            theme::AMBER,
            0.35,
            Idle,
        );
        s.mono_label(
            right_x + 30.,
            dy + 9.,
            right_w - 60.,
            theme::BODY,
            theme::AMBER_CREAM,
            first,
        );
        s.mono_label(
            right_x + 30.,
            dy + 30.,
            right_w - 60.,
            theme::BODY,
            theme::AMBER_CREAM,
            second,
        );
        dy += 68.;
    }

    s.button(
        right_x + 18.,
        dy,
        right_w - 36.,
        36.,
        "Revoke & rotate code",
        Rotate,
        false,
    );
    dy += 48.;

    let half_w = (right_w - 46.) * 0.5;
    s.button(right_x + 18., dy, half_w, 36., "Backup .phx", Export, false);
    s.button(
        right_x + 28. + half_w,
        dy,
        half_w,
        36.,
        "Restore .phx",
        Import,
        false,
    );

    let end_y = s.fit_panel(devices, if cal.note.is_empty() { 16. } else { 42. });
    if !cal.note.is_empty() {
        s.mono_label(
            right_x + 18.,
            end_y - 30.,
            right_w - 36.,
            theme::CAPTION,
            theme::AMBER_CREAM,
            &cal.note,
        );
    }
}
