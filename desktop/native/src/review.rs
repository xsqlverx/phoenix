use crate::{planner::{Action, Calendar, Scene}, theme};
use chrono::{Days, NaiveDate};
use phoenix_study::{token, Agenda, DataResult, Review};

const STARTERS: &str = include_str!("../../../android/app/src/main/assets/foundations.tsv");

#[derive(Clone, PartialEq)]
pub struct Prompt {
    id: String,
    course: String,
    question: String,
    answer: String,
}

struct Round {
    completed: usize,
    next: Option<Prompt>,
    earliest: NaiveDate,
}

fn starters() -> impl Iterator<Item = Prompt> {
    STARTERS.lines().map(|line| {
        let mut fields = line.split('\t');
        Prompt {
            id: fields.next().unwrap().into(),
            course: fields.next().unwrap().into(),
            question: fields.next().unwrap().into(),
            answer: fields.next().unwrap().into(),
        }
    })
}

fn due(agenda: &Agenda, id: &str) -> Option<NaiveDate> {
    let r = agenda.reviews.get(id)?;
    Some(r.day.parse::<NaiveDate>().ok()? + Days::new(r.interval.into()))
}

fn round(agenda: &Agenda, today: NaiveDate) -> Round {
    let day = today.to_string();
    let completed = agenda.reviews.values().filter(|r| r.day == day).count();
    let mut topics: Vec<_> = agenda.entries.iter()
        .filter(|e| !e.deleted && e.kind == "confirmed" && e.date <= day).collect();
    topics.sort_by(|a, b| b.date.cmp(&a.date).then(a.id.cmp(&b.id)));
    let cards = topics.into_iter().map(|e| Prompt {
        id: e.id.clone(),
        course: e.subject.clone(),
        question: e.title.clone(),
        answer: "Check your notes. Can you explain the main idea and give an example without looking?".into(),
    }).chain(starters());
    let tomorrow = today + Days::new(1);
    let mut earliest = NaiveDate::MAX;
    let next = cards.filter(|card| {
        let date = due(agenda, &card.id);
        earliest = earliest.min(date.unwrap_or(tomorrow).max(tomorrow));
        completed < 3 && date.is_none_or(|d| d <= today)
    }).min_by_key(|card| (card.id.len() != 32, due(agenda, &card.id).unwrap_or(NaiveDate::MAX)));
    Round { completed, next, earliest }
}

fn interval_after(agenda: &Agenda, id: &str) -> u16 {
    match agenda.reviews.get(id).map(|r| r.interval) {
        None | Some(1) => 3,
        Some(3) => 7,
        Some(7) => 14,
        _ => 30,
    }
}

pub fn reveal(agenda: &Agenda, today: NaiveDate) -> Option<Prompt> {
    round(agenda, today).next
}

pub fn rate(agenda: &mut Agenda, today: NaiveDate, shown: &Prompt, recalled: bool) -> DataResult<bool> {
    if reveal(agenda, today).as_ref() != Some(shown) {
        return Ok(false);
    }
    let id = &shown.id;
    let record = Review {
        day: today.to_string(),
        interval: if recalled { interval_after(agenda, id) } else { 1 },
        rev: agenda.reviews.get(id).map_or(1, |r| r.rev + 1),
        stamp: token(),
    };
    agenda.merge(Agenda {
        reviews: [(id.clone(), record)].into(),
        ..Default::default()
    })?;
    Ok(true)
}

pub fn draw(cal: &Calendar, s: &mut Scene, agenda: &Agenda, today: NaiveDate,
    (x, y, w, h): (f32, f32, f32, f32)) {
    use Action::*;
    let round = round(agenda, today);
    let left = x + 18.;
    let width = w - 36.;
    s.mono_label(left, y + 15., width - 112., theme::CAPTION, theme::SKY,
        format!("DAILY REVIEW    {} / 3", round.completed.min(3)));
    s.button(x + w - 106., y + 10., 90., 28., "Trend", ToggleTrend, false);
    for i in 0..3 {
        let step = (width + 6.) / 3.;
        let done = i < round.completed;
        s.rect(left + step * i as f32, y + 46., step - 6., 4., 2.,
            if done { theme::SKY } else { theme::BORDER }, if done { 1. } else { 0.12 }, Idle);
    }
    let Some(card) = round.next else {
        s.label_bold(left, y + 68., width, theme::HEADING, theme::TEXT_PRIMARY, "Review complete");
        s.label(left, y + 106., width, 16., theme::TEXT_SECONDARY,
            format!("Next round · {}", round.earliest.format("%a, %d %b")));
        return;
    };
    let personal = card.id.len() == 32;
    let revealed = cal.revealed.as_ref() == Some(&card);
    let tag = if revealed && !personal { "Answer" } else if personal { "Class topic" } else { "Warm-up" };
    s.mono_label(left, y + 61., width, 13., theme::AMBER_CREAM, format!("{tag} · {}", card.course));
    s.wrapped(left, y + 80., width, h - 130., 16., theme::TEXT_PRIMARY,
        if revealed { &card.answer } else { &card.question });
    let by = y + h - 48.;
    if revealed {
        let half = (width - 8.) / 2.;
        s.button(left, by, half, 36., "Tomorrow", RateReview(false), false);
        s.button(left + half + 8., by, half, 36.,
            &format!("Got it · {}d", interval_after(agenda, &card.id)), RateReview(true), true);
    } else {
        s.button(left, by, 152., 36., if personal { "Check myself" } else { "Show answer" },
            RevealReview, true);
        s.label(left + 166., by + 7., width - 166., theme::BODY, theme::TEXT_SECONDARY,
            if personal { "Explain it with an example." } else { "Try it from memory first." });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use phoenix_study::Entry;
    #[test]
    fn daily_limit_and_retries_survive_phone_exchange() {
        let mut agenda = Agenda::default();
        let day = NaiveDate::from_ymd_opt(2028, 2, 29).unwrap();
        assert_eq!(starters().count(), 30);
        for id in ["c01", "d01", "m01"] {
            let card = reveal(&agenda, day).unwrap();
            assert_eq!(card.id, id);
            assert!(rate(&mut agenda, day, &card, id != "c01").unwrap());
            assert!(!rate(&mut agenda, day, &card, false).unwrap());
        }
        assert!(reveal(&agenda, day).is_none());
        assert!(agenda.entries.is_empty());
        let key = token();
        let aad = b"PhoenixSync/1/pull/test";
        let restored = Agenda::open_for(&agenda.seal_for(&key, aad).unwrap(), &key, aad).unwrap();
        assert_eq!(restored, agenda);
        assert_eq!(reveal(&restored, day + Days::new(1)).unwrap().id, "c01");
    }

    #[test]
    fn covered_topics_precede_warmups_but_predictions_do_not() {
        let mut agenda = Agenda::default();
        let day = NaiveDate::from_ymd_opt(2028, 2, 29).unwrap();
        let mut entry = Entry::new("Recursion", "2028-02-29", "09:00").unwrap();
        entry.kind = "predicted".into();
        entry.subject = "C".into();
        agenda.entries.push(entry);
        assert_eq!(reveal(&agenda, day).unwrap().id, "c01");
        agenda.entries[0].kind = "confirmed".into();
        assert_eq!(reveal(&agenda, day).unwrap().question, "Recursion");
    }
}
