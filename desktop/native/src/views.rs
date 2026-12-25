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
    let margin = (w * 0.024).clamp(18., 32.);
    let top_y = 14.;
    let logo_sz = 28.;

    s.lane = 0;
    s.logo_box = Some((margin, top_y, logo_sz));

    // Top bar brand & time
    s.label_bold(margin + 36., top_y + 1., 140., 13., theme::TEXT_PRIMARY, "P H O E N I X");
    s.mono_label(
        margin + 36.,
        top_y + 16.,
        220.,
        11.,
        theme::TEXT_DIM,
        now.format("%a %d %b  ·  %H:%M").to_string().to_uppercase(),
    );

    // Top-right status + quick capture CTA
    let right_x = w - margin;
    let cta_w = 112.;
    let sync_w = 166.;
    let sync_x = right_x - cta_w - 10. - sync_w;
    let sync_label = if study.online {
        let st = link::status();
        if st.contains("Synced") {
            "● SYNCED · TAILSCALE".to_string()
        } else {
            format!("● {}", short_name(&st.to_uppercase(), 18))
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
        Tab(3),
    );
    s.mono_center(
        sync_x + 4.,
        top_y + 1.,
        sync_w - 8.,
        28.,
        10.5,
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
        11.5,
        theme::AMBER_CREAM,
        if active == 0 {
            "+ Quick Capture"
        } else {
            "+ New Block"
        },
    );

    // Subtle divider under chrome bar
    s.rect(margin, 54., w - margin * 2., 1., 0., theme::BORDER, 0.08, None);

    // Left Rail
    let rail_x = margin;
    let rail_y = 66.;
    let rail_w = (w * 0.21).clamp(178., 224.);
    let rail_h = (h - rail_y - 16.).max(400.);

    s.card(
        rail_x,
        rail_y,
        rail_w,
        rail_h,
        18.,
        theme::RAIL,
        0.86,
        theme::BORDER,
        0.09,
        None,
    );

    let nav_y0 = rail_y + 12.;
    let nav_h = 34.;
    let nav_step = 39.;
    s.nav_anchor = Some((rail_x + 8., nav_y0, nav_step, nav_h));

    for (idx, (key, title)) in [
        ("1", "Command"),
        ("2", "Day Timeline"),
        ("3", "S2 Academics"),
        ("4", "Briefing & Sync"),
    ]
    .into_iter()
    .enumerate()
    {
        let ny = nav_y0 + idx as f32 * nav_step;
        let is_on = idx == active;
        s.card(
            rail_x + 12.,
            ny,
            rail_w - 24.,
            nav_h,
            10.,
            if is_on {
                theme::SKY_DEEP
            } else {
                theme::BORDER
            },
            if is_on { 0.18 } else { 0.0 },
            if is_on { theme::SKY } else { theme::BORDER },
            if is_on { 0.34 } else { 0.0 },
            Tab(idx),
        );
        s.mono_label(
            rail_x + 22.,
            ny + 9.,
            18.,
            11.,
            if is_on { theme::SKY } else { theme::TEXT_DIM },
            key,
        );
        if is_on {
            s.label_bold(
                rail_x + 40.,
                ny + 8.,
                rail_w - 58.,
                13.,
                theme::TEXT_PRIMARY,
                title,
            );
        } else {
            s.label(
                rail_x + 40.,
                ny + 8.,
                rail_w - 58.,
                13.,
                theme::TEXT_SECONDARY,
                title,
            );
        }
    }

    // 28D Consistency Matrix inside Left Rail
    let today = now.date_naive();
    let grid_top = nav_y0 + 4. * nav_step + 12.;
    s.rect(
        rail_x + 14.,
        grid_top - 6.,
        rail_w - 28.,
        1.,
        0.,
        theme::BORDER,
        0.07,
        None,
    );
    let streak = execution_streak(study, today);
    s.mono_label(
        rail_x + 14.,
        grid_top + 4.,
        rail_w - 86.,
        10.5,
        theme::TEXT_DIM,
        "28D GRID",
    );
    s.mono_right(
        rail_x + 14.,
        grid_top + 4.,
        rail_w - 28.,
        10.5,
        if streak > 0 {
            theme::AMBER_CREAM
        } else {
            theme::TEXT_DIM
        },
        format!("{streak}d streak"),
    );

    let cells = consistency_grid(study, today);
    let g_pad = 14.;
    let usable_g = rail_w - g_pad * 2.;
    let col_step = usable_g / 7.;
    let cell_sz = (col_step - 4.5).clamp(13., 20.);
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
        rail_w - 28.,
        10.,
        theme::TEXT_DIM,
        format!("{active_days}/28 active days"),
    );

    // Synced PDFs section in remaining Left Rail height
    let pdf_top = after_grid + 24.;
    let rail_bottom = rail_y + rail_h - 12.;
    if rail_bottom - pdf_top >= 74. {
        s.rect(
            rail_x + 14.,
            pdf_top - 6.,
            rail_w - 28.,
            1.,
            0.,
            theme::BORDER,
            0.07,
            None,
        );
        s.mono_label(
            rail_x + 14.,
            pdf_top + 4.,
            rail_w - 80.,
            10.5,
            theme::TEXT_DIM,
            "SYNCED PDFS",
        );
        s.card(
            rail_x + rail_w - 64.,
            pdf_top,
            50.,
            20.,
            10.,
            theme::SURFACE_ALT,
            0.85,
            theme::BORDER,
            0.14,
            OpenPdfRoot,
        );
        s.mono_center(
            rail_x + rail_w - 64.,
            pdf_top,
            50.,
            20.,
            10.,
            theme::SKY,
            "Folder",
        );

        let mut py = pdf_top + 28.;
        if cal.pdfs.is_empty() {
            s.wrapped(
                rail_x + 14.,
                py,
                rail_w - 28.,
                42.,
                11.,
                theme::TEXT_DIM,
                "Drop S2 PDFs into Documents\\Phoenix or sync phone",
            );
        } else {
            for (pi, pdf) in cal.pdfs.iter().enumerate() {
                if py + 28. > rail_bottom {
                    break;
                }
                s.card(
                    rail_x + 12.,
                    py,
                    rail_w - 24.,
                    26.,
                    8.,
                    theme::SURFACE,
                    0.75,
                    theme::BORDER,
                    0.09,
                    OpenPdf(pi),
                );
                s.mono_label(
                    rail_x + 20.,
                    py + 5.,
                    rail_w - 40.,
                    10.5,
                    theme::SKY,
                    short_name(&pdf.name, 20),
                );
                py += 30.;
            }
        }
    }

    let gap = if w >= 980. { 18. } else { 14. };
    let mx = rail_x + rail_w + gap;
    let mw = (w - mx - margin).max(300.);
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
    let gap = 14.;
    let arena_w = (mw * 0.59).clamp(320., 520.);
    let runway_x = mx + arena_w + gap;
    let runway_w = (mw - arena_w - gap).max(190.);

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
        14.,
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
        let badge_w = if preview.is_some() { 116. } else { 72. };
        let typed = if cal.capture_text.is_empty() {
            "│".to_string()
        } else {
            let max_c = ((arena_w - badge_w - 32.) / 8.).max(12.) as usize;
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
            mx + 14.,
            my + 13.,
            arena_w - badge_w - 22.,
            13.5,
            theme::TEXT_PRIMARY,
            typed,
        );
        if let Some(p) = preview {
            let tag = if p.time.is_empty() {
                p.date.clone()
            } else {
                format!("{} {}", &p.date[5..], p.time)
            };
            s.card(
                mx + arena_w - badge_w - 6.,
                my + 9.,
                badge_w,
                28.,
                9.,
                theme::SKY_DEEP,
                0.24,
                theme::SKY,
                0.45,
                SubmitCapture,
            );
            s.mono_center(
                mx + arena_w - badge_w - 6.,
                my + 9.,
                badge_w,
                28.,
                10.5,
                theme::AMBER_CREAM,
                format!("Save {tag}"),
            );
        } else {
            s.mono_right(
                mx + arena_w - badge_w - 10.,
                my + 14.,
                badge_w,
                11.,
                theme::TEXT_DIM,
                "ENTER / ESC",
            );
        }
    } else {
        s.label(
            mx + 14.,
            my + 14.,
            arena_w - 104.,
            13.,
            theme::TEXT_DIM,
            "Quick capture: \"it lab 4pm tomorrow\" — Enter",
        );
        s.mono_right(
            mx + arena_w - 94.,
            my + 15.,
            80.,
            10.5,
            theme::SKY,
            "[/] TYPE",
        );
    }

    // 2. Hero Priority Block + Live Lock-In Tunnel
    let hero_y = my + cap_h + gap;
    let hero_h = 224.;
    let lock_on = cal.lock_running;
    s.card(
        mx,
        hero_y,
        arena_w,
        hero_h,
        18.,
        theme::HERO_CARD,
        0.95,
        if lock_on {
            theme::AMBER
        } else {
            theme::SKY
        },
        if lock_on { 0.48 } else { 0.28 },
        None,
    );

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
        10.5,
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
            10.5,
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
            10.5,
            theme::TEXT_SECONDARY,
            meta,
        );
    }

    if lock_on {
        let rem = cal.lock_remaining_secs();
        let mins = rem / 60;
        let secs = rem % 60;
        let title_str = active_entry
            .map(|(_, e)| short_name(&e.title, 44))
            .unwrap_or_else(|| format!("{budget}m Deep Focus Block"));
        s.label_bold(
            mx + 18.,
            hero_y + 40.,
            arena_w - 36.,
            16.,
            theme::TEXT_PRIMARY,
            title_str,
        );
        s.mono_label(
            mx + 18.,
            hero_y + 68.,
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

        let btn_y = hero_y + hero_h - 52.;
        let finish_w = (arena_w - 52.) * 0.48;
        let pause_w = (arena_w - 52.) * 0.28;
        let cancel_w = arena_w - 52. - finish_w - pause_w;
        s.card(
            mx + 18.,
            btn_y,
            finish_w,
            34.,
            17.,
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
            12.5,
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
            hero_y + 38.,
            arena_w - 36.,
            54.,
            20.,
            theme::TEXT_PRIMARY,
            &e.title,
        );
        let due_str = if e.time.is_empty() {
            e.date.clone()
        } else {
            format!("{} · {}", e.date, e.time)
        };
        // Check if any local PDF matches this subject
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
                hero_y + 98.,
                arena_w * 0.45,
                11.5,
                theme::TEXT_SECONDARY,
                due_str,
            );
            let pw = (arena_w * 0.48).min(196.);
            s.card(
                mx + arena_w - 18. - pw,
                hero_y + 94.,
                pw,
                22.,
                11.,
                theme::SURFACE_ALT,
                0.88,
                theme::SKY,
                0.30,
                OpenPdf(pdf_idx),
            );
            s.mono_center(
                mx + arena_w - 18. - pw + 4.,
                hero_y + 94.,
                pw - 8.,
                22.,
                10.,
                theme::SKY,
                format!("PDF: {} ↗", short_name(&pdf.name, 16)),
            );
        } else {
            s.mono_label(
                mx + 18.,
                hero_y + 98.,
                arena_w - 36.,
                11.5,
                theme::TEXT_SECONDARY,
                due_str,
            );
        }

        // Focus budget chips
        let chip_y = hero_y + 128.;
        let cw = 48.;
        for (ci, mins) in [15u16, 25, 45, 60].into_iter().enumerate() {
            let cx = mx + 18. + ci as f32 * (cw + 6.);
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
                11.,
                if selected {
                    theme::AMBER_CREAM
                } else {
                    theme::TEXT_SECONDARY
                },
                format!("{mins}m"),
            );
        }

        // Hero action buttons
        let btn_y = hero_y + hero_h - 50.;
        let start_w = ((arena_w - 52.) * 0.48).max(146.);
        let done_w = ((arena_w - 52.) * 0.29).max(80.);
        let edit_w = (arena_w - 52. - start_w - done_w).max(58.);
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
            hero_y + 42.,
            arena_w - 36.,
            20.,
            theme::TEXT_PRIMARY,
            "Everything urgent is clear",
        );
        s.wrapped(
            mx + 18.,
            hero_y + 74.,
            arena_w - 36.,
            44.,
            13.,
            theme::TEXT_SECONDARY,
            "Capture a session above or launch an untethered deep focus sprint.",
        );
        let btn_y = hero_y + hero_h - 50.;
        s.button(
            mx + 18.,
            btn_y,
            178.,
            34.,
            &format!("▶ Start {budget}m Focus"),
            StartLock,
            true,
        );
        s.button(mx + 206., btn_y, 126., 34., "+ Schedule", Add, false);
    }

    // 3. 7-Day Execution Trajectory Curve Card
    let traj_y = hero_y + hero_h + gap;
    let traj_h = (my + mh - traj_y).max(168.);
    s.card(
        mx,
        traj_y,
        arena_w,
        traj_h,
        18.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        None,
    );

    let curve_pts = momentum_curve(study, today);
    let today_pct = curve_pts
        .last()
        .map(|d| (d.score * 100.).round() as i32)
        .unwrap_or(0);
    s.mono_label(
        mx + 18.,
        traj_y + 14.,
        arena_w * 0.68,
        10.5,
        theme::TEXT_DIM,
        "7-DAY EXECUTION TRAJECTORY",
    );
    s.mono_right(
        mx + 18.,
        traj_y + 14.,
        arena_w - 36.,
        10.5,
        theme::SKY,
        format!("TODAY {today_pct}%"),
    );

    let graph_y = traj_y + 34.;
    let graph_h = (traj_h - 92.).max(76.);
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

    // Day axis labels right below curve baseline
    let n_lbl = labels.len().max(1);
    let lbl_w = (arena_w - 44.) / (n_lbl - 1).max(1) as f32;
    for (li, lbl) in labels.iter().enumerate() {
        let lx = mx + 22. + li as f32 * lbl_w - 10.;
        let is_today = li + 1 == n_lbl;
        s.mono_center(
            lx,
            graph_y + graph_h - 18.,
            20.,
            16.,
            10.,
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
        traj_y + traj_h - 46.,
        arena_w - 36.,
        38.,
        12.,
        theme::AMBER_CREAM,
        insight,
    );

    // 4. Right Runway: Upcoming Today + S2 Attendance Watch
    let up_h = (mh * 0.50).clamp(220., 296.);
    s.card(
        runway_x,
        my,
        runway_w,
        up_h,
        18.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        None,
    );
    s.mono_label(
        runway_x + 16.,
        my + 14.,
        runway_w - 86.,
        10.5,
        theme::TEXT_DIM,
        "UPCOMING TODAY",
    );
    s.card(
        runway_x + runway_w - 76.,
        my + 10.,
        60.,
        22.,
        11.,
        theme::SURFACE_ALT,
        0.85,
        theme::BORDER,
        0.12,
        Tab(1),
    );
    s.mono_center(
        runway_x + runway_w - 76.,
        my + 10.,
        60.,
        22.,
        10.,
        theme::SKY,
        "Timeline",
    );

    let today_iso = today.to_string();
    let mut list_indices: Vec<usize> = ordered.clone();
    // Append completed today entries at the end if space permits
    for (idx, e) in study.agenda.entries.iter().enumerate() {
        if e.date == today_iso
            && e.done
            && !matches!(e.kind.as_str(), "academic" | "confirmed" | "holiday")
            && !list_indices.contains(&idx)
        {
            list_indices.push(idx);
        }
    }

    let mut uy = my + 40.;
    if list_indices.is_empty() {
        s.wrapped(
            runway_x + 16.,
            uy + 12.,
            runway_w - 32.,
            48.,
            12.5,
            theme::TEXT_DIM,
            "No pending blocks yet. Capture a task or open Day Timeline.",
        );
    } else {
        for idx in list_indices {
            if uy + 44. > my + up_h - 12. {
                break;
            }
            let e = &study.agenda.entries[idx];
            s.card(
                runway_x + 12.,
                uy,
                runway_w - 24.,
                42.,
                11.,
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
                runway_x + 22.,
                uy + 6.,
                runway_w - 72.,
                12.5,
                if e.done {
                    theme::TEXT_DIM
                } else {
                    theme::TEXT_PRIMARY
                },
                short_name(&e.title, 26),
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
                runway_x + 22.,
                uy + 23.,
                runway_w - 72.,
                10.,
                theme::TEXT_DIM,
                sub,
            );
            s.card(
                runway_x + runway_w - 44.,
                uy + 9.,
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
                runway_x + runway_w - 44.,
                uy + 9.,
                24.,
                24.,
                12.,
                if e.done {
                    theme::BG
                } else {
                    theme::TEXT_SECONDARY
                },
                if e.done { "✓" } else { "" },
            );
            uy += 48.;
        }
    }

    // 5. Right Runway Bottom: S2 Attendance Watch
    let s2_y = my + up_h + gap;
    let s2_h = (my + mh - s2_y).max(170.);
    s.card(
        runway_x,
        s2_y,
        runway_w,
        s2_h,
        18.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        None,
    );
    s.mono_label(
        runway_x + 16.,
        s2_y + 14.,
        runway_w - 82.,
        10.5,
        theme::TEXT_DIM,
        "S2 ATTENDANCE WATCH",
    );
    s.card(
        runway_x + runway_w - 72.,
        s2_y + 10.,
        56.,
        22.,
        11.,
        theme::SURFACE_ALT,
        0.85,
        theme::BORDER,
        0.12,
        Tab(2),
    );
    s.mono_center(
        runway_x + runway_w - 72.,
        s2_y + 10.,
        56.,
        22.,
        10.,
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

    let mut sy = s2_y + 42.;
    for (_, idx, st) in ranked_s2 {
        if sy + 44. > s2_y + s2_h - 12. {
            break;
        }
        let c = &COURSES[idx];
        s.card(
            runway_x + 12.,
            sy,
            runway_w - 24.,
            40.,
            10.,
            theme::SURFACE,
            0.78,
            theme::BORDER,
            0.09,
            SelectCourse(idx),
        );
        s.label(
            runway_x + 22.,
            sy + 6.,
            runway_w - 110.,
            12.,
            theme::TEXT_PRIMARY,
            short_name(c.1, 18),
        );

        let (pct_str, bar_color, ratio) = match st {
            Some(v) => {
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
                (tag, col, (v.percent as f32 / 100.).clamp(0., 1.))
            }
            None => ("No log".to_string(), theme::TEXT_DIM, 0.),
        };
        s.mono_right(
            runway_x + 22.,
            sy + 7.,
            runway_w - 44.,
            10.5,
            bar_color,
            pct_str,
        );
        s.bars.push(BarScene {
            x: runway_x + 22.,
            y: sy + 28.,
            w: runway_w - 44.,
            h: 4.5,
            ratio,
            color: bar_color,
            track_color: theme::BORDER,
        });
        sy += 46.;
    }
}

pub fn build_academics(
    cal: &Calendar,
    s: &mut Scene,
    bounds: (f32, f32, f32, f32),
    study: &Study,
) {
    use Action::*;
    let (mx, my, mw, mh) = bounds;
    let gap = 14.;
    let list_w = (mw * 0.38).clamp(210., 310.);
    let detail_x = mx + list_w + gap;
    let detail_w = (mw - list_w - gap).max(260.);

    s.lane = 1;

    // Left panel: All 8 S2 subjects
    s.card(
        mx,
        my,
        list_w,
        mh,
        18.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        None,
    );
    s.mono_label(
        mx + 16.,
        my + 14.,
        list_w - 32.,
        10.5,
        theme::TEXT_DIM,
        "AISAT · CSE 2026 / S2",
    );

    let mut cy = my + 38.;
    let row_h = ((mh - 52.) / 8. - 6.).clamp(42., 58.);
    for (idx, course) in COURSES.iter().enumerate() {
        let selected = cal.s2_selected == idx;
        let st = attendance_stats(&study.agenda.entries, idx);
        s.card(
            mx + 12.,
            cy,
            list_w - 24.,
            row_h,
            12.,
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
            cy + 6.,
            list_w - 92.,
            12.5,
            theme::TEXT_PRIMARY,
            short_name(course.1, 22),
        );
        s.mono_label(
            mx + 22.,
            cy + 24.,
            list_w - 92.,
            10.,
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
        s.mono_right(mx + 22., cy + 12., list_w - 44., 12., col, badge);
        cy += row_h + 6.;
    }

    // Right panel: Selected Course Detail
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
        18.,
        theme::HERO_CARD,
        0.92,
        theme::SKY,
        0.22,
        None,
    );

    s.mono_label(
        detail_x + 20.,
        my + 16.,
        detail_w - 40.,
        11.,
        theme::SKY,
        format!("{}  ·  {} CREDITS  ·  CIA / {}", course.0, course.2.max(1), course.3),
    );
    s.wrapped(
        detail_x + 20.,
        my + 38.,
        detail_w - 40.,
        50.,
        19.,
        theme::TEXT_PRIMARY,
        course.1,
    );
    if !v[0].is_empty() {
        s.mono_label(
            detail_x + 20.,
            my + 92.,
            detail_w - 40.,
            11.,
            theme::AMBER_CREAM,
            format!("FACULTY: {}", v[0]),
        );
    }

    // Attendance panel
    let att_y = my + 120.;
    s.card(
        detail_x + 20.,
        att_y,
        detail_w - 40.,
        136.,
        14.,
        theme::SURFACE,
        0.88,
        theme::BORDER,
        0.10,
        None,
    );
    s.mono_label(
        detail_x + 34.,
        att_y + 12.,
        detail_w - 68.,
        10.5,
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
        None => (
            "—".to_string(),
            status.clone(),
            0.,
            theme::TEXT_SECONDARY,
        ),
    };
    s.mono_label(
        detail_x + 34.,
        att_y + 32.,
        150.,
        26.,
        bar_col,
        pct_big,
    );
    s.mono_label(
        detail_x + 34.,
        att_y + 66.,
        detail_w - 68.,
        11.5,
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

    let btn_w = ((detail_w - 84.) / 2.).max(96.);
    s.button(
        detail_x + 34.,
        att_y + 102.,
        btn_w,
        26.,
        "+1 Attended",
        AttendDelta(idx, 1, 1),
        true,
    );
    s.button(
        detail_x + 50. + btn_w,
        att_y + 102.,
        btn_w,
        26.,
        "+1 Missed",
        AttendDelta(idx, 0, 1),
        false,
    );

    // Marks & Grade Card
    let marks_y = att_y + 150.;
    s.card(
        detail_x + 20.,
        marks_y,
        detail_w - 40.,
        108.,
        14.,
        theme::SURFACE,
        0.88,
        theme::BORDER,
        0.10,
        None,
    );
    s.mono_label(
        detail_x + 34.,
        marks_y + 12.,
        detail_w - 68.,
        10.5,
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
        format!("CIA {cia_txt}/{}   ·   ESE {ese_txt}/{}   ·   GP {gp_txt}", course.3, 100 - course.3),
    );
    s.mono_label(
        detail_x + 34.,
        marks_y + 68.,
        detail_w - 68.,
        12.,
        theme::SKY,
        sgpa_str,
    );

    // Bottom Actions: Full Editor + Open Course Folder
    let act_y = marks_y + 122.;
    let half_w = (detail_w - 52.) * 0.5;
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
        detail_x + 32. + half_w,
        act_y,
        half_w,
        36.,
        "Open Course PDFs",
        CourseFiles(idx),
        false,
    );

    if !cal.note.is_empty() {
        s.mono_label(
            detail_x + 20.,
            my + mh - 30.,
            detail_w - 40.,
            11.5,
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
    let gap = 14.;
    let left_w = (mw * 0.55).clamp(280., 480.);
    let right_x = mx + left_w + gap;
    let right_w = (mw - left_w - gap).max(220.);

    s.lane = 1;

    // Left panel: Morning Briefing Digest
    s.card(
        mx,
        my,
        left_w,
        mh,
        18.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        None,
    );
    s.mono_label(
        mx + 18.,
        my + 16.,
        left_w - 36.,
        10.5,
        theme::AMBER,
        "DAILY BRIEFING",
    );
    s.label_bold(
        mx + 18.,
        my + 36.,
        left_w - 36.,
        20.,
        theme::TEXT_PRIMARY,
        now.format("%A, %B %d").to_string(),
    );

    let sections = briefing_sections(study, now, study.effective_focus_minutes());
    let mut by = my + 74.;
    for sec in sections {
        let card_h = (36. + sec.lines.len() as f32 * 22.).min(165.);
        if by + card_h > my + mh - 14. {
            break;
        }
        s.card(
            mx + 16.,
            by,
            left_w - 32.,
            card_h,
            14.,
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
            None,
        );
        s.mono_label(
            mx + 28.,
            by + 10.,
            left_w - 56.,
            10.,
            if sec.accent {
                theme::SKY
            } else {
                theme::AMBER_CREAM
            },
            sec.heading,
        );
        let mut ly = by + 29.;
        for line in sec.lines {
            if ly + 20. > by + card_h - 4. {
                break;
            }
            s.label(
                mx + 28.,
                ly,
                left_w - 56.,
                12.,
                theme::TEXT_PRIMARY,
                short_name(&line, 56),
            );
            ly += 21.;
        }
        by += card_h + 10.;
    }

    // Right panel: Tailscale Sync, Pair Code, Backup/Restore, Motion
    s.card(
        right_x,
        my,
        right_w,
        mh,
        18.,
        theme::GLASS,
        0.90,
        theme::BORDER,
        0.10,
        None,
    );
    s.mono_label(
        right_x + 18.,
        my + 16.,
        right_w - 36.,
        10.5,
        theme::TEXT_DIM,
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
        my + 90.,
        right_w - 36.,
        11.5,
        theme::SKY,
        link::status(),
    );
    s.label(
        right_x + 18.,
        my + 112.,
        right_w - 36.,
        12.,
        theme::TEXT_SECONDARY,
        if study.phone.is_empty() {
            "Open Android → Devices once to pair".to_string()
        } else {
            format!("Paired Phone: {}", study.phone)
        },
    );

    s.button(
        right_x + 18.,
        my + 144.,
        right_w - 36.,
        34.,
        if cal.reveal {
            "Hide pairing code"
        } else {
            "Show pairing code"
        },
        Reveal,
        false,
    );
    let mut dy = my + 188.;
    if cal.reveal {
        let first = study.code.get(..16).unwrap_or(&study.code);
        let second = study.code.get(16..).unwrap_or("");
        s.card(
            right_x + 18.,
            dy,
            right_w - 36.,
            50.,
            10.,
            theme::SURFACE,
            0.92,
            theme::AMBER,
            0.35,
            None,
        );
        s.mono_label(
            right_x + 28.,
            dy + 8.,
            right_w - 56.,
            12.,
            theme::AMBER_CREAM,
            first,
        );
        s.mono_label(
            right_x + 28.,
            dy + 26.,
            right_w - 56.,
            12.,
            theme::AMBER_CREAM,
            second,
        );
        dy += 60.;
    }

    s.button(
        right_x + 18.,
        dy,
        right_w - 36.,
        34.,
        "Revoke & rotate code",
        Rotate,
        false,
    );
    dy += 44.;

    s.button(
        right_x + 18.,
        dy,
        right_w - 36.,
        34.,
        if study.motion {
            "Silk Waves · On"
        } else {
            "Silk Waves · Off"
        },
        Motion,
        study.motion,
    );
    dy += 44.;

    let half_w = (right_w - 44.) * 0.5;
    s.button(
        right_x + 18.,
        dy,
        half_w,
        34.,
        "Backup .phx",
        Export,
        false,
    );
    s.button(
        right_x + 26. + half_w,
        dy,
        half_w,
        34.,
        "Restore .phx",
        Import,
        false,
    );

    if !cal.note.is_empty() {
        s.mono_label(
            right_x + 18.,
            my + mh - 36.,
            right_w - 36.,
            11.5,
            theme::AMBER_CREAM,
            &cal.note,
        );
    }
}
