use phoenix_study::{token, Agenda, DataResult};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::PathBuf};
use windows::{
    core::w,
    Win32::{
        Foundation::{LocalFree, HLOCAL},
        Security::Cryptography::*,
    },
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Study {
    pub agenda: Agenda,
    // Local removal is independent of the phone's additive merge protocol.
    #[serde(default)]
    removed_on_pc: std::collections::BTreeSet<String>,
    pub code: String,
    pub motion: bool,
    #[serde(default)]
    pub focus_minutes: u16,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub focus_days: Vec<String>,
    #[serde(default)]
    pub focus_minutes_log: std::collections::BTreeMap<String, u32>,
}

impl Study {
    pub fn effective_focus_minutes(&self) -> u16 {
        if self.focus_minutes == 0 {
            25
        } else {
            self.focus_minutes.clamp(5, 180)
        }
    }

    pub fn record_focus(&mut self, date: &str, mins: u32) {
        if !self.focus_days.iter().any(|d| d == date) {
            self.focus_days.push(date.to_string());
            if self.focus_days.len() > 120 {
                let extra = self.focus_days.len() - 120;
                self.focus_days.drain(0..extra);
            }
        }
        let slot = self.focus_minutes_log.entry(date.to_string()).or_insert(0);
        *slot = slot.saturating_add(mins.max(1));
    }
}

impl Default for Study {
    fn default() -> Self {
        Self {
            agenda: Agenda::default(),
            removed_on_pc: Default::default(),
            code: token(),
            motion: true,
            focus_minutes: 25,
            online: false,
            phone: String::new(),
            focus_days: Vec::new(),
            focus_minutes_log: std::collections::BTreeMap::new(),
        }
    }
}
fn protect(mut input: Vec<u8>, seal: bool) -> DataResult<Vec<u8>> {
    let raw = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if seal {
            CryptProtectData(
                &raw,
                w!("Phoenix Study"),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &raw,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        }
        .map_err(|_| "Windows could not unlock or protect the planner.")?;
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        Ok(bytes)
    }
}
fn path() -> DataResult<PathBuf> {
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Local app folder unavailable.")?)
        .join("Phoenix");
    fs::create_dir_all(&p).map_err(|_| "Cannot create Phoenix folder.")?;
    Ok(p.join("study-v1.dat"))
}
impl Study {
    pub fn remove_local(&mut self, original: &phoenix_study::Entry) -> DataResult<()> {
        let index = self.agenda.entries.iter().position(|e| e == original && e.kind != "academic")
            .ok_or("Changed elsewhere. Reopen this session.")?;
        self.removed_on_pc.insert(self.agenda.entries.remove(index).id);
        Ok(())
    }
    pub fn merge_phone(&mut self, mut incoming: Agenda) -> DataResult<usize> {
        incoming.entries.retain(|e| !self.removed_on_pc.contains(&e.id));
        self.agenda.merge(incoming)
    }
    pub fn restore_backup(&mut self, incoming: Agenda) -> DataResult<usize> {
        let changes = self.agenda.merge(incoming)?;
        for e in &self.agenda.entries {
            self.removed_on_pc.remove(&e.id);
        }
        Ok(changes)
    }

    pub fn load() -> DataResult<Self> {
        let file = path()?;
        let bytes = match fs::read(&file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let data = Self::default();
                data.save()?;
                return Ok(data);
            }
            Err(_) => return Err("Could not read the planner. Original file left intact."),
        };
        serde_json::from_slice(&protect(bytes, false)?)
            .map_err(|_| "Invalid planner. Original file left intact.")
    }
    pub fn save(&self) -> DataResult<()> {
        let file = path()?;
        let bytes = protect(serde_json::to_vec(self).map_err(|_| "Save failed.")?, true)?;
        let temp = file.with_extension("new");
        let mut f = fs::File::create(&temp).map_err(|_| "Cannot open local storage.")?;
        f.write_all(&bytes)
            .and_then(|_| f.sync_all())
            .map_err(|_| "Cannot save changes.")?;
        drop(f);
        fs::rename(temp, file).map_err(|_| "Cannot update local storage.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_protection() {
        let sample = b"Synthetic planner data".to_vec();
        let encrypted = protect(sample.clone(), true).unwrap();
        assert_ne!(encrypted, sample);
        assert_eq!(protect(encrypted, false).unwrap(), sample);
    }

    #[test]
    fn legacy_study_json_deserializes_with_telemetry_defaults() {
        let legacy = r#"{"agenda":{"entries":[]},"code":"123456","motion":true,"focus_minutes":0,"online":false,"phone":""}"#;
        let mut s: Study = serde_json::from_str(legacy).unwrap();
        assert_eq!(s.effective_focus_minutes(), 25);
        assert!(s.focus_days.is_empty());
        assert!(s.focus_minutes_log.is_empty());
        s.record_focus("2026-12-26", 25);
        s.record_focus("2026-12-26", 15);
        assert_eq!(s.focus_days, vec!["2026-12-26".to_string()]);
        assert_eq!(s.focus_minutes_log.get("2026-12-26"), Some(&40));
    }
}
