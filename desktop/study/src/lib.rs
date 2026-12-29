use aes_gcm::{
    aead::{rand_core::RngCore, Aead, KeyInit, OsRng, Payload},
    Aes128Gcm, Nonce,
};
use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const LIMIT: usize = 2_000_000;
const CONTEXT: &[u8] = b"PhoenixStudy/1";
pub type DataResult<T> = Result<T, &'static str>;
pub fn token() -> String {
    let mut bytes = [0; 16];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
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
}
fn default_minutes() -> u16 {
    45
}
fn valid_token(v: &str) -> bool {
    v.len() == 32
        && v.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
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
    fn validate(&self) -> DataResult<()> {
        if !(1..=720).contains(&self.minutes)
            || !valid_token(&self.id)
            || !valid_token(&self.stamp)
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
        if self.date.len() != 10
            || self.date.as_str() < "2000-01-01"
            || self.date.as_str() > "2099-12-31"
            || NaiveDate::parse_from_str(&self.date, "%Y-%m-%d")
                .map(|d| d.to_string())
                .ok()
                != Some(self.date.clone())
        {
            return Err("Use a valid YYYY-MM-DD date, 2000–2099.");
        }
        if self.time.len() != 5
            || NaiveTime::parse_from_str(&self.time, "%H:%M")
                .map(|d| d.format("%H:%M").to_string())
                .ok()
                != Some(self.time.clone())
        {
            return Err("Use a valid 24-hour HH:MM time.");
        }
        Ok(())
    }
    pub fn toggle(&mut self) {
        self.done = !self.done;
        self.rev += 1;
        self.stamp = token();
    }
}
#[derive(Clone, Default, Serialize, Deserialize, Debug, Eq, PartialEq)]
pub struct Agenda {
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub reviews: BTreeMap<String, Review>,
}

// Latest recall per question, separate from coursework and attendance.
#[derive(Clone, Serialize, Deserialize, Debug, Eq, PartialEq)]
pub struct Review {
    pub day: String,
    pub interval: u16,
    pub rev: u64,
    pub stamp: String,
}
impl Agenda {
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
        first.validate()?;
        let start = NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(|_| "Invalid date.")?;
        let mut rows = Vec::new();
        for week in 0..weeks {
            let mut row = first.clone();
            row.date = (start + chrono::Days::new(7 * week as u64)).to_string();
            if !kind.is_empty()
                && self.entries.iter().any(|e| {
                    e.date == row.date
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
        self.merge(Self { entries: rows, ..Self::default() })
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
            let starter = id.len() == 3 && id.as_bytes()[0].is_ascii_lowercase()
                && id.as_bytes()[1..].iter().all(u8::is_ascii_digit);
            if !(valid_token(&id) || starter) || !valid_token(&r.stamp)
                || !(1..=1_000_000_000).contains(&r.rev)
                || !matches!(r.interval, 1 | 3 | 7 | 14 | 30)
                || r.day.len() != 10 || r.day.as_str() < "2000-01-01"
                || r.day.as_str() > "2099-12-31"
                || r.day.parse::<NaiveDate>().ok().map(|d| d.to_string()) != Some(r.day.clone())
            {
                return Err("Invalid review record.");
            }
            if reviews.get(&id).is_some_and(|old|
                (old.rev, &old.day, &old.stamp) >= (r.rev, &r.day, &r.stamp)
            ) {
                continue;
            }
            reviews.insert(id, r);
            changes += 1;
        }
        if reviews.len() > 2200 {
            return Err("Too many review records.");
        }
        self.reviews = reviews;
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
        // Advertise PDF support only inside authenticated sync replies. Legacy
        // readers ignore the extra field. A failed transfer never negotiates a downgrade.
        let data = if aad.starts_with(b"PhoenixSync/1/pull/") {
            #[derive(Serialize)]
            struct Reply<'a> {
                entries: &'a [Entry],
                reviews: &'a BTreeMap<String, Review>,
                pdf_version: u8,
            }
            serde_json::to_vec(&Reply {
                entries: &self.entries,
                reviews: &self.reviews,
                pdf_version: 2,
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
// V2 encrypts the operation, subject and file contents. Each authenticated
// response is bound to the request nonce and the fresh server challenge.
pub fn open_pdf_request(bytes: &[u8], key: &str, challenge: &str) -> DataResult<Vec<u8>> {
    if !(29..=10_000_102).contains(&bytes.len()) {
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
        assert_eq!(
            a.schedule("Lab", "2028-02-22", "09:00", "class", "Sample", 3)
                .unwrap(),
            0
        );
        assert_eq!(
            a.schedule("Record", "2028-03-03", "12:00", "deadline", "Sample", 1)
                .unwrap(),
            1
        );
        assert!(a
            .schedule("Late", "2099-12-31", "09:00", "class", "Sample", 2)
            .is_err());
        assert_eq!(a.entries.len(), 4);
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
            reviews: Default::default(),
            entries: vec![Entry::new("Sample", "2027-01-02", "12:30").unwrap()],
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
}
