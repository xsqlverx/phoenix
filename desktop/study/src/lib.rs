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
    pub date: String,
    pub time: String,
    pub done: bool,
    pub rev: u64,
    pub stamp: String,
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
            date: date.into(),
            time: time.into(),
            done: false,
            rev: 1,
            stamp: token(),
        };
        s.validate()?;
        Ok(s)
    }
    fn validate(&self) -> DataResult<()> {
        if !valid_token(&self.id)
            || !valid_token(&self.stamp)
            || !(1..=1_000_000_000).contains(&self.rev)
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
}
impl Agenda {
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
        self.entries = map.into_values().collect();
        self.entries
            .sort_by(|a, b| (&a.date, &a.time, &a.id).cmp(&(&b.date, &b.time, &b.id)));
        Ok(changes)
    }
    pub fn seal(&self, key: &str) -> DataResult<Vec<u8>> {
        let mut nonce = [0; 12];
        OsRng.fill_bytes(&mut nonce);
        let data = serde_json::to_vec(self).map_err(|_| "Cannot encode agenda.")?;
        let mut out = nonce.to_vec();
        out.extend(
            cipher(key)?
                .encrypt(
                    Nonce::from_slice(&nonce),
                    Payload {
                        msg: &data,
                        aad: CONTEXT,
                    },
                )
                .map_err(|_| "Export failed.")?,
        );
        if out.len() > LIMIT {
            return Err("Export too large.");
        }
        Ok(out)
    }
    pub fn open(bytes: &[u8], key: &str) -> DataResult<Self> {
        if !(28..=LIMIT).contains(&bytes.len()) {
            return Err("Invalid file size.");
        }
        let data = cipher(key)?
            .decrypt(
                Nonce::from_slice(&bytes[..12]),
                Payload {
                    msg: &bytes[12..],
                    aad: CONTEXT,
                },
            )
            .map_err(|_| "Different pairing code or damaged file.")?;
        let mut agenda = Self::default();
        agenda.merge(serde_json::from_slice(&data).map_err(|_| "Invalid Phoenix file.")?)?;
        Ok(agenda)
    }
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
