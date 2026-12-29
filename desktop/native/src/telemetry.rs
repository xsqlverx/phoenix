use crate::{
    semester::{attendance_stats, COURSES},
    store::Study,
};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, Weekday};
use phoenix_study::{Agenda, Entry};

#[derive(Clone, Debug)]
pub struct ConsistencyCell {
    pub date: NaiveDate,
    pub completed: usize,
    pub planned: usize,
    pub focus_mins: u32,
    pub is_today: bool,
    pub score: f32,
}

#[derive(Clone, Debug)]
pub struct DayMomentum {
    pub date: NaiveDate,
    pub label: String,
    pub completed: usize,
    pub focus_mins: u32,
    pub score: f32,
}

#[derive(Clone, Debug)]
pub struct BriefSection {
    pub heading: String,
    pub accent: bool,
    pub lines: Vec<String>,
}

fn is_operational(e: &Entry) -> bool {
    !matches!(e.kind.as_str(), "academic" | "confirmed" | "holiday" | "predicted")
}

fn parse_entry_time(s: &str) -> Option<NaiveTime> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    NaiveTime::parse_from_str(t, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(t, "%I:%M %p"))
        .ok()
}

pub fn consistency_grid(study: &Study, today: NaiveDate) -> Vec<ConsistencyCell> {
    let mut out = Vec::with_capacity(28);
    let visible = &study.agenda.entries;
    for offset in (0..28).rev() {
        let day = today - Duration::days(offset);
        let iso = day.to_string();
        let mut completed = 0usize;
        let mut planned = 0usize;
        for e in visible {
            if e.date == iso && is_operational(e) {
                planned += 1;
                if e.done {
                    completed += 1;
                }
            }
        }
        let logged = study.focus_minutes_log.get(&iso).copied().unwrap_or(0);
        let focus_day = study.focus_days.iter().any(|d| d == &iso);
        let focus_mins = if logged > 0 {
            logged
        } else if focus_day {
            25
        } else {
            0
        };
        let task_part = if planned > 0 {
            (completed as f32 / planned as f32).clamp(0.0, 1.0)
        } else if completed > 0 {
            0.8
        } else {
            0.0
        };
        let focus_part = (focus_mins as f32 / 50.0).clamp(0.0, 1.0);
        let score = (task_part * 0.6 + focus_part * 0.4).clamp(0.0, 1.0);
        out.push(ConsistencyCell {
            date: day,
            completed,
            planned,
            focus_mins,
            is_today: day == today,
            score,
        });
    }
    out
}

pub fn execution_streak(study: &Study, today: NaiveDate) -> usize {
    let mut streak = 0usize;
    for offset in 0..90 {
        let day = today - Duration::days(offset);
        let iso = day.to_string();
        let has_focus = study.focus_days.iter().any(|d| d == &iso)
            || study.focus_minutes_log.get(&iso).copied().unwrap_or(0) > 0;
        let has_done = study
            .agenda
            .entries
            .iter()
            .any(|e| e.date == iso && is_operational(e) && e.done);
        if has_focus || has_done {
            streak += 1;
        } else if offset == 0 {
            // Today still in progress doesn't break prior streak yet.
            continue;
        } else {
            break;
        }
    }
    streak
}

pub fn momentum_curve(study: &Study, today: NaiveDate) -> Vec<DayMomentum> {
    let grid = consistency_grid(study, today);
    grid.into_iter()
        .skip(21)
        .map(|c| {
            let label = match c.date.weekday() {
                Weekday::Mon => "M",
                Weekday::Tue => "T",
                Weekday::Wed => "W",
                Weekday::Thu => "T",
                Weekday::Fri => "F",
                Weekday::Sat => "S",
                Weekday::Sun => "S",
            }
            .to_string();
            DayMomentum {
                date: c.date,
                label,
                completed: c.completed,
                focus_mins: c.focus_mins,
                score: c.score,
            }
        })
        .collect()
}

/// Picks the next operational priority block on or after `now`, plus tight gap minutes (if another
/// timed block begins within `budget`) and ordered up-next indices into `agenda.entries`.
pub fn next_priority(
    agenda: &Agenda,
    now: DateTime<Local>,
    budget: u16,
) -> (Option<usize>, Option<u16>, Vec<usize>) {
    let today = now.date_naive();
    let now_time = now.time();

    let mut ranked: Vec<(i32, NaiveDate, NaiveTime, usize)> = Vec::new();
    let mut upcoming_times_today: Vec<NaiveTime> = Vec::new();

    for (idx, e) in agenda.entries.iter().enumerate() {
        if e.done || !is_operational(e) {
            continue;
        }
        let Ok(d) = NaiveDate::parse_from_str(&e.date, "%Y-%m-%d") else {
            continue;
        };
        let t = parse_entry_time(&e.time).unwrap_or(NaiveTime::from_hms_opt(23, 59, 0).unwrap());
        if d == today && e.time.trim().len() >= 4 && t >= now_time {
            upcoming_times_today.push(t);
        }
        // Priority score (lower sorts first): overdue or due today urgent deadlines/exams/labs first,
        // then timed items today, then untimed today, then nearest future items.
        let is_urgent_kind = matches!(
            e.kind.as_str(),
            "deadline" | "exam" | "submission" | "assignment" | "lab"
        );
        let tier = if d < today {
            0
        } else if d == today && is_urgent_kind {
            1
        } else if d == today && !e.time.trim().is_empty() {
            2
        } else if d == today {
            3
        } else if (d - today).num_days() <= 2 && is_urgent_kind {
            4
        } else {
            5
        };
        ranked.push((tier, d, t, idx));
    }

    ranked.sort_by_key(|k| (k.0, k.1, k.2, k.3));
    let hero = ranked.first().map(|r| r.3);
    let ordered: Vec<usize> = ranked.into_iter().map(|r| r.3).collect();

    upcoming_times_today.sort();
    let gap = upcoming_times_today.first().and_then(|next_t| {
        let diff = (*next_t - now_time).num_minutes();
        if diff >= 5 && diff < budget as i64 {
            Some(diff as u16)
        } else {
            None
        }
    });

    (hero, gap, ordered)
}

pub fn cockpit_insight(study: &Study, now: DateTime<Local>) -> String {
    let today = now.date_naive();
    let today_iso = today.to_string();
    let streak = execution_streak(study, today);
    let today_focus = study
        .focus_minutes_log
        .get(&today_iso)
        .copied()
        .unwrap_or_else(|| {
            if study.focus_days.iter().any(|d| d == &today_iso) {
                25
            } else {
                0
            }
        });
    let urgent_today = study
        .agenda
        .entries
        .iter()
        .filter(|e| {
            !e.done
                && e.date <= today_iso
                && matches!(
                    e.kind.as_str(),
                    "deadline" | "exam" | "submission" | "assignment"
                )
        })
        .count();
    let completed_today = study
        .agenda
        .entries
        .iter()
        .filter(|e| e.date == today_iso && is_operational(e) && e.done)
        .count();

    if urgent_today > 0 && today_focus == 0 {
        format!(
            "{urgent_today} urgent item{} waiting — start one Lock-In block to build momentum",
            if urgent_today == 1 { "" } else { "s" }
        )
    } else if streak >= 2 && today_focus > 0 {
        format!(
            "{streak}-day execution streak · {today_focus}m focused and {completed_today} cleared today"
        )
    } else if completed_today > 0 || today_focus > 0 {
        format!(
            "{today_focus}m deep focus · {completed_today} block{} closed today",
            if completed_today == 1 { "" } else { "s" }
        )
    } else {
        "No focus time logged today. Start a Lock-In session.".to_string()
    }
}

pub fn parse_quick_capture(raw: &str, today: NaiveDate) -> Option<Entry> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut date = today;
    let mut time = String::new();
    let mut kind = String::new();
    let mut subject = String::new();
    let mut kept_words: Vec<String> = Vec::new();

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let mut i = 0;
    while i < tokens.len() {
        let tok = tokens[i];
        let low = tok.to_ascii_lowercase();

        // Explicit YYYY-MM-DD date
        if let Ok(d) = NaiveDate::parse_from_str(tok, "%Y-%m-%d") {
            date = d;
            i += 1;
            continue;
        }
        // Date words
        if low == "today" {
            date = today;
            i += 1;
            continue;
        }
        if low == "tomorrow" || low == "tmrw" {
            date = today + Duration::days(1);
            i += 1;
            continue;
        }
        if let Some(target_wd) = match low.as_str() {
            "mon" | "monday" => Some(Weekday::Mon),
            "tue" | "tues" | "tuesday" => Some(Weekday::Tue),
            "wed" | "wednesday" => Some(Weekday::Wed),
            "thu" | "thurs" | "thursday" => Some(Weekday::Thu),
            "fri" | "friday" => Some(Weekday::Fri),
            "sat" | "saturday" => Some(Weekday::Sat),
            "sun" | "sunday" => Some(Weekday::Sun),
            _ => None,
        } {
            let cur = today.weekday().num_days_from_monday() as i64;
            let dst = target_wd.num_days_from_monday() as i64;
            let mut delta = dst - cur;
            if delta <= 0 {
                delta += 7;
            }
            date = today + Duration::days(delta);
            i += 1;
            continue;
        }

        // Time token: 14:30, 4pm, 4:30pm
        if let Some(parsed_time) = parse_time_token(&low, tokens.get(i + 1).copied()) {
            time = parsed_time.0;
            i += if parsed_time.1 { 2 } else { 1 };
            continue;
        }

        // Kind cues (kept in title if short/meaningful, still tags Entry.kind)
        if kind.is_empty() {
            kind = match low.as_str() {
                "exam" | "quiz" | "test" | "viva" => "exam".to_string(),
                "lab" => "lab".to_string(),
                "submit" | "submission" => "submission".to_string(),
                "assignment" | "hw" => "assignment".to_string(),
                "deadline" | "due" => "deadline".to_string(),
                "class" | "lecture" => "class".to_string(),
                _ => String::new(),
            };
        }

        // Course tag matching `COURSES` codes or intuitive short aliases
        if subject.is_empty() {
            if let Some(code) = match_course_token(&low) {
                subject = code.to_string();
                kept_words.push(tok.to_string());
                i += 1;
                continue;
            }
        }

        kept_words.push(tok.to_string());
        i += 1;
    }

    let title = if kept_words.is_empty() {
        trimmed.to_string()
    } else {
        kept_words.join(" ")
    };

    let mut entry = Entry::new(&title, &date.to_string(), &time).ok()?;
    entry.minutes = match kind.as_str() {
        "class" | "lab" | "submission" | "assignment" | "deadline" => 45,
        "exam" => 90,
        _ => 25,
    };
    entry.subject = subject;
    entry.kind = kind;
    entry.rev = 1;
    Some(entry)
}

fn parse_time_token(low: &str, next: Option<&str>) -> Option<(String, bool)> {
    // Handles `4pm`, `4:30pm`, `16:00`, `4 pm`, `4:30 pm`
    let next_ampm = next
        .map(|n| matches!(n.to_ascii_lowercase().as_str(), "am" | "pm"))
        .unwrap_or(false);

    if let Some((core, pm)) = low
        .strip_suffix("pm")
        .map(|c| (c, true))
        .or_else(|| low.strip_suffix("am").map(|c| (c, false)))
    {
        let (h, m) = parse_hm(core)?;
        let h24 = to_24h(h, pm)?;
        return Some((format!("{h24:02}:{m:02}"), false));
    }

    if next_ampm {
        let pm = next.unwrap().eq_ignore_ascii_case("pm");
        let (h, m) = parse_hm(low)?;
        let h24 = to_24h(h, pm)?;
        return Some((format!("{h24:02}:{m:02}"), true));
    }

    if low.contains(':') {
        let (h, m) = parse_hm(low)?;
        if h <= 23 && m <= 59 {
            return Some((format!("{h:02}:{m:02}"), false));
        }
    }
    None
}

fn parse_hm(core: &str) -> Option<(u32, u32)> {
    if let Some((a, b)) = core.split_once(':') {
        let h: u32 = a.parse().ok()?;
        let m: u32 = b.parse().ok()?;
        if m < 60 {
            Some((h, m))
        } else {
            None
        }
    } else if core.bytes().all(|b| b.is_ascii_digit()) {
        let h: u32 = core.parse().ok()?;
        Some((h, 0))
    } else {
        None
    }
}

fn to_24h(h: u32, pm: bool) -> Option<u32> {
    if !(1..=12).contains(&h) {
        return None;
    }
    Some(match (h, pm) {
        (12, false) => 0,
        (12, true) => 12,
        (h, true) => h + 12,
        (h, false) => h,
    })
}

fn match_course_token(low: &str) -> Option<&'static str> {
    for c in COURSES {
        if c.0.eq_ignore_ascii_case(low) {
            return Some(c.0);
        }
    }
    match low {
        "maths" | "math" | "calc" | "calculus" | "mat" => Some("A205MAT01"),
        "physics" | "phy" | "pht" => Some("A205PHT02"),
        "web" | "foc" | "hardware" | "hw" | "est03" => Some("A205EST03"),
        "c" | "prog" | "coding" | "est04" => Some("A205EST04"),
        "discrete" | "dm" | "pct" => Some("A205PCT05"),
        "ipr" | "law" | "ethics" | "entrepreneurship" | "est06" => Some("A205EST06"),
        "health" | "wellness" | "hwt" => Some("A205HWT07"),
        "it" | "workshop" | "linux" | "esl" => Some("A205ESL08"),
        _ => None,
    }
}

pub fn briefing_sections(study: &Study, now: DateTime<Local>, budget: u16) -> Vec<BriefSection> {
    let today = now.date_naive();
    let today_iso = today.to_string();
    let (hero_idx, gap, ordered) = next_priority(&study.agenda, now, budget);

    let mut sections = Vec::new();
    let mut focus_lines = Vec::new();
    if let Some(e) = hero_idx.and_then(|i| study.agenda.entries.get(i)) {
        let time_prefix = if e.time.is_empty() {
            String::new()
        } else {
            format!("{} · ", e.time)
        };
        focus_lines.push(format!("First block: {}{}", time_prefix, e.label()));
        if let Some(g) = gap {
            focus_lines.push(format!("Tight window: {g}m before next timed block"));
        } else {
            focus_lines.push(format!("Recommended sprint: {budget}m Lock-In"));
        }
    } else {
        focus_lines.push("Clear deck today — add a block or review S2 notes".to_string());
    }
    sections.push(BriefSection {
        heading: "FIRST PRIORITY".to_string(),
        accent: true,
        lines: focus_lines,
    });

    let mut upcoming = Vec::new();
    for idx in ordered.into_iter().skip(1).take(5) {
        if let Some(e) = study.agenda.entries.get(idx) {
            let day_tag = if e.date == today_iso {
                "Today".to_string()
            } else {
                e.date.clone()
            };
            let t = if e.time.is_empty() {
                String::new()
            } else {
                format!(" {}", e.time)
            };
            upcoming.push(format!("{day_tag}{t} — {}", e.label()));
        }
    }
    if upcoming.is_empty() {
        upcoming.push("No secondary blocks queued".to_string());
    }
    sections.push(BriefSection {
        heading: "RUNWAY & DEADLINES".to_string(),
        accent: false,
        lines: upcoming,
    });

    let mut s2_lines = Vec::new();
    for (idx, course) in COURSES.iter().enumerate() {
        if let Some(st) = attendance_stats(&study.agenda.entries, idx) {
            let pct = st.percent.round() as i32;
            if st.gap > 0 {
                s2_lines.push(format!(
                    "{} ({}): {}% — need +{}h for 75%",
                    course.1, course.0, pct, st.gap
                ));
            } else if st.safe_hours <= 1 {
                s2_lines.push(format!(
                    "{} ({}): {}% — tight margin (+{}h buffer)",
                    course.1, course.0, pct, st.safe_hours
                ));
            }
        }
    }
    if s2_lines.is_empty() {
        let logged = COURSES.iter().enumerate().any(|(idx, _)|
            attendance_stats(&study.agenda.entries, idx).is_some());
        s2_lines.push(if logged {
            "All logged S2 courses above 75% attendance target".to_string()
        } else {
            "No attendance logged yet.".to_string()
        });
    }
    sections.push(BriefSection {
        heading: "S2 ATTENDANCE WATCH".to_string(),
        accent: false,
        lines: s2_lines,
    });

    sections
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn quick_capture_parses_date_time_kind_and_course() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 26).unwrap();
        let e = parse_quick_capture("it lab 4:30pm tomorrow", today).unwrap();
        assert_eq!(e.date, "2026-12-27");
        assert_eq!(e.time, "16:30");
        assert_eq!(e.kind, "lab");
        assert_eq!(e.subject, "A205ESL08");
        assert_eq!(e.title, "it lab");
    }

    #[test]
    fn grid_and_streak_track_completed_and_focus_days() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 26).unwrap();
        let mut study = Study::default();
        let mut done_entry = Entry::new("Mock Quiz", "2026-12-25", "09:00").unwrap();
        done_entry.kind = "exam".into();
        done_entry.done = true;
        study.agenda.entries.push(done_entry);
        study.record_focus("2026-12-26", 25);

        let grid = consistency_grid(&study, today);
        assert_eq!(grid.len(), 28);
        assert!(grid.last().unwrap().is_today);
        assert_eq!(grid.last().unwrap().focus_mins, 25);
        assert_eq!(execution_streak(&study, today), 2);
        assert_eq!(momentum_curve(&study, today).len(), 7);
    }

    #[test]
    fn next_priority_prefers_urgent_and_computes_tight_gap() {
        let mut agenda = Agenda::default();
        let mut c = Entry::new("Standup", "2026-12-26", "10:15").unwrap();
        c.kind = "class".into();
        agenda.entries.push(c);
        let mut d = Entry::new("Submit OS Report", "2026-12-26", "14:00").unwrap();
        d.kind = "deadline".into();
        agenda.entries.push(d);
        let now = Local.with_ymd_and_hms(2026, 12, 26, 10, 0, 0).unwrap();
        let (hero, gap, order) = next_priority(&agenda, now, 25);
        assert_eq!(hero, Some(1));
        assert_eq!(gap, Some(15));
        assert_eq!(order, vec![1, 0]);
    }
}
