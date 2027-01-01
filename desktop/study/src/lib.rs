use aes_gcm::{
    aead::{rand_core::RngCore, Aead, KeyInit, OsRng, Payload},
    Aes128Gcm, Nonce,
};
use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const LIMIT: usize = 2_000_000;
pub const MAX_FOCUS_SESSIONS: usize = 2_000;
pub const MAX_PROFILES: usize = 24;
pub const PDF_VERSION: u8 = 3;
pub const PDF_REQUEST_MAX: usize = 10_000_250;
const CONTEXT: &[u8] = b"PhoenixStudy/1";
pub type DataResult<T> = Result<T, &'static str>;

pub fn token() -> String {
    let mut bytes = [0; 16];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn default_minutes() -> u16 {
    45
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

fn valid_token(v: &str) -> bool {
    v.len() == 32
        && v.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

fn valid_date(d: &str) -> bool {
    d.len() == 10
        && d >= "2000-01-01"
        && d <= "2099-12-31"
        && NaiveDate::parse_from_str(d, "%Y-%m-%d")
            .map(|x| x.to_string())
            .ok()
            == Some(d.to_string())
}

fn valid_time(t: &str) -> bool {
    t.len() == 5
        && NaiveTime::parse_from_str(t, "%H:%M")
            .map(|x| x.format("%H:%M").to_string())
            .ok()
            == Some(t.to_string())
}

fn valid_profile_id(id: &str) -> bool {
    (1..=48).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn valid_course_code(code: &str) -> bool {
    (1..=16).contains(&code.len())
        && code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

#[derive(Clone, Serialize, Deserialize, Debug, Eq, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default = "default_minutes")]
    pub minutes: u16,
    pub date: String,
    pub time: String,
    pub done: bool,
    pub rev: u64,
    pub stamp: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub deleted: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub series_id: String,
}

impl Entry {
    pub fn new(title: &str, date: &str, time: &str) -> DataResult<Self> {
        let s = Self {
            id: token(),
            title: title.trim().to_string(),
            subject: String::new(),
            kind: String::new(),
            minutes: default_minutes(),
            date: date.into(),
            time: time.into(),
            done: false,
            rev: 1,
            stamp: token(),
            deleted: false,
            series_id: String::new(),
        };
        s.validate()?;
        Ok(s)
    }

    pub fn label(&self) -> String {
        if self.kind.is_empty() {
            return self.title.clone();
        }
        format!("{} · {} · {}", self.kind.as_str(), self.subject, self.title)
    }

    pub fn validate(&self) -> DataResult<()> {
        if !(1..=720).contains(&self.minutes)
            || !valid_token(&self.id)
            || !valid_token(&self.stamp)
            || (!self.series_id.is_empty() && !valid_token(&self.series_id))
            || !(1..=1_000_000_000).contains(&self.rev)
            || !matches!(
                self.kind.as_str(),
                "" | "class"
                    | "deadline"
                    | "assignment"
                    | "lab"
                    | "submission"
                    | "exam"
                    | "holiday"
                    | "predicted"
                    | "confirmed"
                    | "academic"
            )
            || (!self.kind.is_empty() && self.subject.trim().is_empty())
            || self.subject.encode_utf16().count() > 32
            || self.subject.chars().any(char::is_control)
            || self.title.trim().is_empty()
            || self.title.encode_utf16().count() > 80
            || self.title.chars().any(char::is_control)
        {
            return Err("Invalid study entry or title (1–80 characters).");
        }
        if !valid_date(&self.date) {
            return Err("Use a valid YYYY-MM-DD date, 2000–2099.");
        }
        if !valid_time(&self.time) {
            return Err("Use a valid 24-hour HH:MM time.");
        }
        Ok(())
    }

    pub fn toggle(&mut self) {
        self.done = !self.done;
        self.rev += 1;
        self.stamp = token();
    }

    pub fn mark_deleted(&mut self) {
        self.deleted = true;
        self.rev += 1;
        self.stamp = token();
    }
}

// Latest recall per question, separate from coursework and attendance.
#[derive(Clone, Serialize, Deserialize, Debug, Eq, PartialEq)]
pub struct Review {
    pub day: String,
    pub interval: u16,
    pub rev: u64,
    pub stamp: String,
}

// Append-only CRDT focus session record. Concurrent offline blocks on PC and phone
// union by unique `id` so no focus minutes are ever lost or overwritten.
#[derive(Clone, Serialize, Deserialize, Debug, Eq, PartialEq)]
pub struct FocusSession {
    pub id: String,
    pub date: String,
    pub minutes: u16,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subject: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub entry_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub area: String,
}

impl FocusSession {
    pub fn new(date: &str, minutes: u16, subject: &str, entry_id: &str, area: &str) -> DataResult<Self> {
        let s = Self {
            id: token(),
            date: date.into(),
            minutes: minutes.clamp(1, 720),
            subject: subject.trim().into(),
            entry_id: entry_id.into(),
            area: area.into(),
        };
        s.validate()?;
        Ok(s)
    }

    pub fn validate(&self) -> DataResult<()> {
        if !valid_token(&self.id)
            || !valid_date(&self.date)
            || !(1..=720).contains(&self.minutes)
            || self.subject.encode_utf16().count() > 32
            || self.subject.chars().any(char::is_control)
            || (!self.entry_id.is_empty() && !valid_token(&self.entry_id))
            || !matches!(
                self.area.as_str(),
                "" | "academic" | "career" | "health" | "life"
            )
        {
            return Err("Invalid focus session record.");
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, Eq, PartialEq)]
pub struct CourseDef {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub short_name: String,
    pub credits: u8,
    pub cia_max: u8,
    #[serde(default)]
    pub symbol: String,
}

impl CourseDef {
    pub fn validate(&self) -> DataResult<()> {
        if !valid_course_code(&self.code)
            || self.name.trim().is_empty()
            || self.name.encode_utf16().count() > 96
            || self.name.chars().any(char::is_control)
            || self.short_name.encode_utf16().count() > 40
            || self.short_name.chars().any(char::is_control)
            || self.credits > 20
            || self.cia_max > 100
            || self.symbol.encode_utf16().count() > 4
            || self.symbol.chars().any(char::is_control)
        {
            return Err("Invalid course definition.");
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, Eq, PartialEq)]
pub struct AcademicProfile {
    pub id: String,
    pub name: String,
    #[serde(default = "default_attendance_target")]
    pub attendance_target: u8,
    #[serde(default = "default_ese_pass")]
    pub ese_pass_percent: u8,
    #[serde(default = "default_overall_pass")]
    pub overall_pass_percent: u8,
    pub courses: Vec<CourseDef>,
    pub rev: u64,
    pub stamp: String,
}

fn default_attendance_target() -> u8 {
    75
}
fn default_ese_pass() -> u8 {
    40
}
fn default_overall_pass() -> u8 {
    50
}

impl AcademicProfile {
    pub fn validate(&self) -> DataResult<()> {
        if !valid_profile_id(&self.id)
            || self.name.trim().is_empty()
            || self.name.encode_utf16().count() > 64
            || self.name.chars().any(char::is_control)
            || !(1..=100).contains(&self.attendance_target)
            || self.ese_pass_percent > 100
            || self.overall_pass_percent > 100
            || !(1..=20).contains(&self.courses.len())
            || !(1..=1_000_000_000).contains(&self.rev)
            || !valid_token(&self.stamp)
        {
            return Err("Invalid academic profile.");
        }
        let mut codes = BTreeSet::new();
        for c in &self.courses {
            c.validate()?;
            if !codes.insert(&c.code) {
                return Err("Duplicate course code in profile.");
            }
        }
        Ok(())
    }
}

pub fn aisat_s2_profile() -> AcademicProfile {
    let mk = |code: &str, name: &str, short_name: &str, credits: u8, cia_max: u8, symbol: &str| {
        CourseDef {
            code: code.into(),
            name: name.into(),
            short_name: short_name.into(),
            credits,
            cia_max,
            symbol: symbol.into(),
        }
    };
    AcademicProfile {
        id: "aisat-cse-2026-s2".into(),
        name: "AISAT CSE 2026 · S2".into(),
        attendance_target: 75,
        ese_pass_percent: 40,
        overall_pass_percent: 50,
        courses: vec![
            mk("A205MAT01", "Mathematics for Information Science-2", "Mathematics II", 3, 40, "∫"),
            mk("A205PHT02", "Physics for Information Science", "Physics", 4, 40, "λ"),
            mk("A205EST03", "Foundations of Computing: From Hardware Essentials to Web Design", "Foundations of Computing", 3, 40, "⌘"),
            mk("A205EST04", "Programming in C", "Programming in C", 4, 40, "{ }"),
            mk("A205PCT05", "Discrete Mathematics", "Discrete Mathematics", 4, 40, "∩"),
            mk("A205EST06", "Engineering Entrepreneurship & IPR", "Entrepreneurship & IPR", 3, 60, "↗"),
            mk("A205HWT07", "Health and Wellness", "Health and Wellness", 0, 50, "♡"),
            mk("A205ESL08", "IT Workshop", "IT Workshop", 1, 50, "⌁"),
        ],
        rev: 1,
        stamp: "00000000000000000000000000000001".into(),
    }
}

#[derive(Clone, Default, Serialize, Deserialize, Debug, Eq, PartialEq)]
pub struct Agenda {
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub reviews: BTreeMap<String, Review>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub focus_sessions: Vec<FocusSession>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<AcademicProfile>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub active_profile: String,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub active_profile_rev: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub active_profile_stamp: String,
}

impl Agenda {
    pub fn active_entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| !e.deleted)
    }

    pub fn active_profile_or_default(&self) -> AcademicProfile {
        if !self.active_profile.is_empty() {
            if let Some(p) = self.profiles.iter().find(|p| p.id == self.active_profile) {
                return p.clone();
            }
        }
        self.profiles
            .first()
            .cloned()
            .unwrap_or_else(aisat_s2_profile)
    }

    pub fn schedule(
        &mut self,
        title: &str,
        date: &str,
        time: &str,
        kind: &str,
        subject: &str,
        weeks: u32,
    ) -> DataResult<usize> {
        self.schedule_with_minutes(title, date, time, kind, subject, weeks, default_minutes())
    }

    pub fn schedule_with_minutes(
        &mut self,
        title: &str,
        date: &str,
        time: &str,
        kind: &str,
        subject: &str,
        weeks: u32,
        minutes: u16,
    ) -> DataResult<usize> {
        if !(1..=24).contains(&weeks) || (kind != "class" && weeks != 1) {
            return Err("Use 1–24 weeks for classes.");
        }
        let mut first = Entry::new(title, date, time)?;
        first.kind = kind.into();
        first.minutes = minutes;
        first.subject = subject.trim().into();
        first.series_id = if kind == "class" {
            token()
        } else {
            String::new()
        };
        first.validate()?;
        let start = NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(|_| "Invalid date.")?;
        let mut rows = Vec::new();
        for week in 0..weeks {
            let mut row = first.clone();
            row.date = (start + chrono::Days::new(7 * week as u64)).to_string();
            if !kind.is_empty()
                && self.entries.iter().any(|e| {
                    !e.deleted
                        && e.date == row.date
                        && e.time == time
                        && e.subject == row.subject
                        && e.kind == kind
                        && e.title == row.title
                })
            {
                continue;
            }
            row.id = token();
            row.stamp = token();
            rows.push(row);
        }
        self.merge(Self {
            entries: rows,
            ..Self::default()
        })
    }

    pub fn cancel_series_from(&mut self, series_id: &str, from_date: &str) -> DataResult<usize> {
        if !valid_token(series_id) || !valid_date(from_date) {
            return Err("Invalid series identifier or date.");
        }
        let mut updates = Vec::new();
        for e in &self.entries {
            if !e.deleted && e.series_id == series_id && e.date.as_str() >= from_date {
                let mut next = e.clone();
                next.mark_deleted();
                updates.push(next);
            }
        }
        if updates.is_empty() {
            return Ok(0);
        }
        self.merge(Self {
            entries: updates,
            ..Self::default()
        })
    }

    pub fn update_series_from(
        &mut self,
        series_id: &str,
        from_date: &str,
        title: &str,
        subject: &str,
        time: &str,
        minutes: u16,
    ) -> DataResult<usize> {
        if !valid_token(series_id) || !valid_date(from_date) || !valid_time(time) {
            return Err("Invalid series update.");
        }
        let mut updates = Vec::new();
        for e in &self.entries {
            if !e.deleted && e.series_id == series_id && e.date.as_str() >= from_date {
                let mut next = e.clone();
                next.title = title.trim().to_string();
                next.subject = subject.trim().to_string();
                next.time = time.to_string();
                next.minutes = minutes;
                next.rev += 1;
                next.stamp = token();
                next.validate()?;
                updates.push(next);
            }
        }
        if updates.is_empty() {
            return Ok(0);
        }
        self.merge(Self {
            entries: updates,
            ..Self::default()
        })
    }

    pub fn record_focus_session(
        &mut self,
        date: &str,
        minutes: u16,
        subject: &str,
        entry_id: &str,
        area: &str,
    ) -> DataResult<FocusSession> {
        let session = FocusSession::new(date, minutes, subject, entry_id, area)?;
        self.merge(Self {
            focus_sessions: vec![session.clone()],
            ..Self::default()
        })?;
        Ok(session)
    }

    pub fn merge(&mut self, other: Self) -> DataResult<usize> {
        if other.entries.len() > 2000 {
            return Err("Too many entries.");
        }
        let mut map: BTreeMap<_, _> = self
            .entries
            .iter()
            .cloned()
            .map(|e| (e.id.clone(), e))
            .collect();
        let mut changes = 0;
        for item in other.entries {
            item.validate()?;
            if let Some(old) = map.get(&item.id) {
                if (old.rev, &old.stamp) >= (item.rev, &item.stamp) {
                    continue;
                }
            }
            map.insert(item.id.clone(), item);
            changes += 1;
        }
        if map.len() > 2000 {
            return Err("This preview supports 2,000 entries.");
        }

        let mut reviews = self.reviews.clone();
        for (id, r) in other.reviews {
            let starter = id.len() == 3
                && id.as_bytes()[0].is_ascii_lowercase()
                && id.as_bytes()[1..].iter().all(u8::is_ascii_digit);
            if !(valid_token(&id) || starter)
                || !valid_token(&r.stamp)
                || !(1..=1_000_000_000).contains(&r.rev)
                || !matches!(r.interval, 1 | 3 | 7 | 14 | 30)
                || !valid_date(&r.day)
            {
                return Err("Invalid review record.");
            }
            if reviews
                .get(&id)
                .is_some_and(|old| (old.rev, &old.day, &old.stamp) >= (r.rev, &r.day, &r.stamp))
            {
                continue;
            }
            reviews.insert(id, r);
            changes += 1;
        }
        if reviews.len() > 2200 {
            return Err("Too many review records.");
        }

        if other.focus_sessions.len() > MAX_FOCUS_SESSIONS {
            return Err("Too many focus sessions.");
        }
        let mut sessions_map: BTreeMap<String, FocusSession> = self
            .focus_sessions
            .iter()
            .cloned()
            .map(|s| (s.id.clone(), s))
            .collect();
        for session in other.focus_sessions {
            session.validate()?;
            if sessions_map.contains_key(&session.id) {
                continue;
            }
            sessions_map.insert(session.id.clone(), session);
            changes += 1;
        }
        let mut focus_sessions: Vec<FocusSession> = sessions_map.into_values().collect();
        focus_sessions.sort_by(|a, b| (&a.date, &a.id).cmp(&(&b.date, &b.id)));
        if focus_sessions.len() > MAX_FOCUS_SESSIONS {
            let drop_count = focus_sessions.len() - MAX_FOCUS_SESSIONS;
            focus_sessions.drain(0..drop_count);
        }

        if other.profiles.len() > MAX_PROFILES {
            return Err("Too many academic profiles.");
        }
        let mut profiles_map: BTreeMap<String, AcademicProfile> = self
            .profiles
            .iter()
            .cloned()
            .map(|p| (p.id.clone(), p))
            .collect();
        for profile in other.profiles {
            profile.validate()?;
            if profiles_map
                .get(&profile.id)
                .is_some_and(|old| (old.rev, &old.stamp) >= (profile.rev, &profile.stamp))
            {
                continue;
            }
            profiles_map.insert(profile.id.clone(), profile);
            changes += 1;
        }
        if profiles_map.len() > MAX_PROFILES {
            return Err("Too many academic profiles.");
        }

        if other.active_profile_rev > 0 {
            if !valid_profile_id(&other.active_profile)
                || !valid_token(&other.active_profile_stamp)
                || other.active_profile_rev > 1_000_000_000
            {
                return Err("Invalid active profile reference.");
            }
            if (self.active_profile_rev, &self.active_profile_stamp)
                < (other.active_profile_rev, &other.active_profile_stamp)
            {
                self.active_profile = other.active_profile;
                self.active_profile_rev = other.active_profile_rev;
                self.active_profile_stamp = other.active_profile_stamp;
                changes += 1;
            }
        }

        self.reviews = reviews;
        self.focus_sessions = focus_sessions;
        self.profiles = profiles_map.into_values().collect();
        self.entries = map.into_values().collect();
        self.entries
            .sort_by(|a, b| (&a.date, &a.time, &a.id).cmp(&(&b.date, &b.time, &b.id)));
        Ok(changes)
    }

    pub fn seal(&self, key: &str) -> DataResult<Vec<u8>> {
        self.seal_for(key, CONTEXT)
    }

    pub fn seal_for(&self, key: &str, aad: &[u8]) -> DataResult<Vec<u8>> {
        let mut nonce = [0; 12];
        OsRng.fill_bytes(&mut nonce);
        // Advertise PDF v3 (named uploads) only inside authenticated sync replies.
        // Legacy readers ignore extra fields. A failed transfer never negotiates a downgrade.
        let data = if aad.starts_with(b"PhoenixSync/1/pull/") {
            #[derive(Serialize)]
            struct Reply<'a> {
                entries: &'a [Entry],
                reviews: &'a BTreeMap<String, Review>,
                #[serde(skip_serializing_if = "Vec::is_empty")]
                focus_sessions: &'a [FocusSession],
                #[serde(skip_serializing_if = "Vec::is_empty")]
                profiles: &'a [AcademicProfile],
                #[serde(skip_serializing_if = "String::is_empty")]
                active_profile: &'a str,
                #[serde(skip_serializing_if = "is_zero_u64")]
                active_profile_rev: u64,
                #[serde(skip_serializing_if = "String::is_empty")]
                active_profile_stamp: &'a str,
                pdf_version: u8,
            }
            serde_json::to_vec(&Reply {
                entries: &self.entries,
                reviews: &self.reviews,
                focus_sessions: &self.focus_sessions,
                profiles: &self.profiles,
                active_profile: &self.active_profile,
                active_profile_rev: self.active_profile_rev,
                active_profile_stamp: &self.active_profile_stamp,
                pdf_version: PDF_VERSION,
            })
        } else {
            serde_json::to_vec(self)
        }
        .map_err(|_| "Cannot encode agenda.")?;
        let mut out = nonce.to_vec();
        out.extend(
            cipher(key)?
                .encrypt(Nonce::from_slice(&nonce), Payload { msg: &data, aad })
                .map_err(|_| "Export failed.")?,
        );
        if out.len() > LIMIT {
            return Err("Export too large.");
        }
        Ok(out)
    }

    pub fn open(bytes: &[u8], key: &str) -> DataResult<Self> {
        Self::open_for(bytes, key, CONTEXT)
    }

    pub fn open_for(bytes: &[u8], key: &str, aad: &[u8]) -> DataResult<Self> {
        if !(28..=LIMIT).contains(&bytes.len()) {
            return Err("Invalid file size.");
        }
        let data = cipher(key)?
            .decrypt(
                Nonce::from_slice(&bytes[..12]),
                Payload {
                    msg: &bytes[12..],
                    aad,
                },
            )
            .map_err(|_| "Different pairing code or damaged file.")?;
        let mut agenda = Self::default();
        agenda.merge(serde_json::from_slice(&data).map_err(|_| "Invalid Phoenix file.")?)?;
        Ok(agenda)
    }
}

/// Combines legacy local-only daily focus counters with synced CRDT `focus_sessions`.
/// Uses `max` per day so pre-0.7.0 history stays intact without double-counting.
pub fn merged_focus_maps(
    legacy_days: &BTreeMap<String, u32>,
    legacy_minutes: &BTreeMap<String, u32>,
    sessions: &[FocusSession],
) -> (BTreeMap<String, u32>, BTreeMap<String, u32>) {
    let mut synced_days: BTreeMap<String, u32> = BTreeMap::new();
    let mut synced_mins: BTreeMap<String, u32> = BTreeMap::new();
    for s in sessions {
        *synced_days.entry(s.date.clone()).or_insert(0) += 1;
        let m = synced_mins.entry(s.date.clone()).or_insert(0);
        *m = m.saturating_add(s.minutes as u32);
    }
    let mut out_days = legacy_days.clone();
    for (day, count) in synced_days {
        let slot = out_days.entry(day).or_insert(0);
        *slot = (*slot).max(count);
    }
    let mut out_mins = legacy_minutes.clone();
    for (day, mins) in synced_mins {
        let slot = out_mins.entry(day).or_insert(0);
        *slot = (*slot).max(mins);
    }
    (out_days, out_mins)
}

// V2/V3 encrypts the operation, subject, optional label and file contents.
// Each authenticated response is bound to the request nonce and fresh server challenge.
pub fn open_pdf_request(bytes: &[u8], key: &str, challenge: &str) -> DataResult<Vec<u8>> {
    if !(29..=PDF_REQUEST_MAX).contains(&bytes.len()) {
        return Err("Invalid material request");
    }
    let aad = format!("PhoenixPDF/2/request/{challenge}");
    cipher(key)?
        .decrypt(
            Nonce::from_slice(&bytes[..12]),
            Payload {
                msg: &bytes[12..],
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "Invalid PDF request")
}

pub fn seal_pdf_response(
    data: &[u8],
    key: &str,
    challenge: &str,
    request: &[u8],
) -> DataResult<Vec<u8>> {
    if request.len() < 12 || data.len() > 10_000_000 {
        return Err("Invalid material response");
    }
    let mut aad = format!("PhoenixPDF/2/response/{challenge}").into_bytes();
    aad.extend_from_slice(&request[..12]);
    let mut nonce = [0; 12];
    OsRng.fill_bytes(&mut nonce);
    let mut out = nonce.to_vec();
    out.extend(
        cipher(key)?
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: data,
                    aad: &aad,
                },
            )
            .map_err(|_| "Could not prepare PDF response")?,
    );
    Ok(out)
}

pub fn open_material(bytes: &[u8], key: &str, challenge: &str) -> DataResult<Vec<u8>> {
    if !(33..=10_000_028).contains(&bytes.len()) {
        return Err("Invalid material size");
    }
    let aad = format!("PhoenixPDF/1/{challenge}");
    let pdf = cipher(key)?
        .decrypt(
            Nonce::from_slice(&bytes[..12]),
            Payload {
                msg: &bytes[12..],
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "Unauthenticated material")?;
    if !pdf.starts_with(b"%PDF-") {
        return Err("Expected a PDF");
    }
    Ok(pdf)
}

fn cipher(key: &str) -> DataResult<Aes128Gcm> {
    if !valid_token(key) {
        return Err("Invalid pairing code.");
    }
    Aes128Gcm::new_from_slice(&hex::decode(key).map_err(|_| "Invalid code.")?)
        .map_err(|_| "Invalid code.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timetable() {
        let mut a = Agenda::default();
        assert_eq!(
            a.schedule("Lab", "2028-02-22", "09:00", "class", "Sample", 3)
                .unwrap(),
            3
        );
        assert_eq!(a.entries[1].date, "2028-02-29");
        assert!(!a.entries[0].series_id.is_empty());
        assert_eq!(a.entries[0].series_id, a.entries[2].series_id);
        assert_eq!(
            a.schedule("Lab", "2028-02-22", "09:00", "class", "Sample", 3)
                .unwrap(),
            0
        );
        let sid = a.entries[0].series_id.clone();
        assert_eq!(a.cancel_series_from(&sid, "2028-02-29").unwrap(), 2);
        assert_eq!(a.active_entries().count(), 1);
        assert_eq!(
            a.schedule("Record", "2028-03-03", "12:00", "deadline", "Sample", 1)
                .unwrap(),
            1
        );
        assert!(a
            .schedule("Late", "2099-12-31", "09:00", "class", "Sample", 2)
            .is_err());
        assert_eq!(a.active_entries().count(), 2);
    }

    #[test]
    fn calendar() {
        assert!(Entry::new("Mock", "2028-02-29", "23:59").is_ok());
        assert!(Entry::new("Mock", "2027-02-29", "23:59").is_err());
        assert!(Entry::new("Mock", "2028-02-29", "24:00").is_err());
    }

    #[test]
    fn offline() {
        let key = token();
        let mut a = Agenda {
            entries: vec![Entry::new("Sample", "2027-01-02", "12:30").unwrap()],
            ..Default::default()
        };
        let file = a.seal(&key).unwrap();
        assert!(Agenda::open(&file, &token()).is_err());
        let mut b = Agenda::open(&file, &key).unwrap();
        b.entries[0].toggle();
        a.entries
            .push(Entry::new("Second", "2027-01-04", "13:00").unwrap());
        assert_eq!(a.merge(b.clone()).unwrap(), 1);
        assert_eq!(a.merge(b.clone()).unwrap(), 0);
        b.merge(a.clone()).unwrap();
        assert_eq!(a, b);
        assert!(a.entries[0].done);
    }

    #[test]
    fn golden_phase1_fixtures() {
        let raw = include_str!("../../../shared/golden-phase1.json");
        let json: serde_json::Value = serde_json::from_str(raw).unwrap();

        for item in json["valid_entries"].as_array().unwrap() {
            let e: Entry = serde_json::from_value(item.clone()).unwrap();
            e.validate().unwrap();
        }
        for item in json["invalid_entries"].as_array().unwrap() {
            let e: Entry = serde_json::from_value(item.clone()).unwrap();
            assert!(e.validate().is_err(), "expected invalid: {}", item["reason"]);
        }

        // Tombstone merge
        let tm = &json["tombstone_merge"];
        let mut local: Agenda = serde_json::from_value(tm["local"].clone()).unwrap();
        let remote: Agenda = serde_json::from_value(tm["remote"].clone()).unwrap();
        local.merge(remote).unwrap();
        for (id, expected) in tm["expected_deleted"].as_object().unwrap() {
            let found = local.entries.iter().find(|e| &e.id == id).unwrap();
            assert_eq!(found.deleted, expected.as_bool().unwrap());
        }
        assert_eq!(
            local.active_entries().count(),
            tm["expected_active_count"].as_u64().unwrap() as usize
        );

        // Series cancel
        let so = &json["series_ops"];
        let mut series_agenda = Agenda {
            entries: serde_json::from_value(so["entries"].clone()).unwrap(),
            ..Default::default()
        };
        series_agenda
            .cancel_series_from(
                so["series_id"].as_str().unwrap(),
                so["cancel_from"].as_str().unwrap(),
            )
            .unwrap();
        let active_ids: Vec<&str> = series_agenda
            .active_entries()
            .map(|e| e.id.as_str())
            .collect();
        let expected_ids: Vec<&str> = so["expected_active_after_cancel"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(active_ids, expected_ids);

        // Focus session G-Set merge
        let fm = &json["focus_merge"];
        let mut fa = Agenda {
            focus_sessions: serde_json::from_value(fm["local"].clone()).unwrap(),
            ..Default::default()
        };
        let fb = Agenda {
            focus_sessions: serde_json::from_value(fm["remote"].clone()).unwrap(),
            ..Default::default()
        };
        fa.merge(fb).unwrap();
        assert_eq!(
            fa.focus_sessions.len(),
            fm["expected_count"].as_u64().unwrap() as usize
        );
        let (_, mins) = merged_focus_maps(&BTreeMap::new(), &BTreeMap::new(), &fa.focus_sessions);
        for (day, expected_mins) in fm["expected_total_minutes_on_date"].as_object().unwrap() {
            assert_eq!(mins.get(day).copied().unwrap_or(0), expected_mins.as_u64().unwrap() as u32);
        }

        // Academic profile merge
        let pm = &json["profile_merge"];
        let mut pa = Agenda {
            profiles: vec![serde_json::from_value(pm["local"].clone()).unwrap()],
            ..Default::default()
        };
        let pb = Agenda {
            profiles: vec![serde_json::from_value(pm["remote"].clone()).unwrap()],
            ..Default::default()
        };
        pa.merge(pb).unwrap();
        assert_eq!(pa.profiles[0].name, pm["expected_name"].as_str().unwrap());
        assert_eq!(
            pa.profiles[0].courses.len(),
            pm["expected_course_count"].as_u64().unwrap() as usize
        );

        // Default preset validity
        aisat_s2_profile().validate().unwrap();

        // Review merge
        let rm = &json["review_merge"];
        let rid = rm["id"].as_str().unwrap().to_string();
        let mut ra = Agenda {
            reviews: [(rid.clone(), serde_json::from_value(rm["local"].clone()).unwrap())].into(),
            ..Default::default()
        };
        let rb = Agenda {
            reviews: [(rid.clone(), serde_json::from_value(rm["remote"].clone()).unwrap())].into(),
            ..Default::default()
        };
        ra.merge(rb).unwrap();
        assert_eq!(
            ra.reviews[&rid].interval,
            rm["expected_interval"].as_u64().unwrap() as u16
        );
        assert_eq!(ra.reviews[&rid].day, rm["expected_day"].as_str().unwrap());
    }
}
