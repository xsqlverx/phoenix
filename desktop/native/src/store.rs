use phoenix_study::{token, Agenda, DataResult};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use windows::{
    core::w,
    Win32::{
        Foundation::{LocalFree, HLOCAL},
        Security::Cryptography::*,
    },
};

const MAX_DAILY_BACKUPS: usize = 7;
const MAX_PRE_RESTORE_BACKUPS: usize = 5;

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
        self.record_focus_with_context(date, mins, "", "", "academic");
    }

    pub fn record_focus_with_context(
        &mut self,
        date: &str,
        mins: u32,
        subject: &str,
        entry_id: &str,
        area: &str,
    ) {
        let clamped = mins.clamp(1, 720) as u16;
        if self
            .agenda
            .record_focus_session(date, clamped, subject, entry_id, area)
            .is_err()
        {
            // Fallback to local log only if date validation fails.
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

    pub fn focus_maps(
        &self,
    ) -> (
        std::collections::BTreeMap<String, u32>,
        std::collections::BTreeMap<String, u32>,
    ) {
        let mut legacy_days = std::collections::BTreeMap::new();
        for d in &self.focus_days {
            legacy_days.insert(d.clone(), 1);
        }
        let mut legacy_mins = self.focus_minutes_log.clone();
        for d in &self.focus_days {
            legacy_mins.entry(d.clone()).or_insert(25);
        }
        phoenix_study::merged_focus_maps(&legacy_days, &legacy_mins, &self.agenda.focus_sessions)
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

fn app_dir() -> DataResult<PathBuf> {
    let p = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Local app folder unavailable.")?)
        .join("Phoenix");
    fs::create_dir_all(&p).map_err(|_| "Cannot create Phoenix folder.")?;
    Ok(p)
}

fn backups_dir(dir: &Path) -> DataResult<PathBuf> {
    let b = dir.join("backups");
    fs::create_dir_all(&b).map_err(|_| "Cannot create Phoenix backup folder.")?;
    Ok(b)
}

fn write_atomic(target: &Path, bytes: &[u8]) -> DataResult<()> {
    let temp = target.with_extension(format!("new-{}", token()));
    let mut f = fs::File::create(&temp).map_err(|_| "Cannot open local storage.")?;
    let res = f.write_all(bytes).and_then(|_| f.sync_all());
    drop(f);
    if res.is_err() {
        let _ = fs::remove_file(&temp);
        return Err("Cannot save changes.");
    }
    if fs::rename(&temp, target).is_err() {
        let _ = fs::remove_file(&temp);
        return Err("Cannot update local storage.");
    }
    Ok(())
}

fn prune_backups(backups: &Path, prefix: &str, keep: usize) {
    let Ok(entries) = fs::read_dir(backups) else {
        return;
    };
    let mut matching: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if !path.is_file() {
                return None;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with(prefix) && name.ends_with(".dat") {
                Some((name, path))
            } else {
                None
            }
        })
        .collect();
    matching.sort_by(|a, b| a.0.cmp(&b.0));
    if matching.len() > keep {
        for (_, old) in matching.drain(..matching.len() - keep) {
            let _ = fs::remove_file(old);
        }
    }
}

fn has_daily_backups(backups: &Path) -> bool {
    fs::read_dir(backups).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let p = e.path();
            p.is_file()
                && e.file_name()
                    .to_str()
                    .is_some_and(|n| n.starts_with("daily-") && n.ends_with(".dat"))
        })
    })
}

impl Study {
    pub fn remove_local(&mut self, original: &phoenix_study::Entry) -> DataResult<()> {
        let mut tomb = self
            .agenda
            .entries
            .iter()
            .find(|e| e == &original && !e.deleted && e.kind != "academic")
            .cloned()
            .ok_or("Changed elsewhere. Reopen this session.")?;
        tomb.mark_deleted();
        self.removed_on_pc.remove(&tomb.id);
        self.agenda.merge(Agenda {
            entries: vec![tomb],
            ..Default::default()
        })?;
        Ok(())
    }

    pub fn cancel_series_from(&mut self, series_id: &str, from_date: &str) -> DataResult<usize> {
        self.agenda.cancel_series_from(series_id, from_date)
    }

    pub fn merge_phone(&mut self, mut incoming: Agenda) -> DataResult<usize> {
        // Legacy upgrade support: turn pre-0.7.0 local PC removals into real tombstones
        // when the matching entry arrives from a phone that didn't have the tombstone yet.
        for e in &mut incoming.entries {
            if self.removed_on_pc.contains(&e.id) && !e.deleted {
                e.mark_deleted();
                self.removed_on_pc.remove(&e.id);
            }
        }
        self.agenda.merge(incoming)
    }

    pub fn restore_backup(&mut self, incoming: Agenda) -> DataResult<usize> {
        let changes = self.agenda.merge(incoming)?;
        for e in &self.agenda.entries {
            if !e.deleted {
                self.removed_on_pc.remove(&e.id);
            }
        }
        Ok(changes)
    }

    pub fn load() -> DataResult<Self> {
        Self::load_from(&app_dir()?)
    }

    pub fn load_from(dir: &Path) -> DataResult<Self> {
        let file = dir.join("study-v1.dat");
        let bytes = match fs::read(&file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let data = Self::default();
                data.save_to(dir)?;
                return Ok(data);
            }
            Err(_) => return Err("Could not read the planner. Original file left intact."),
        };
        let study: Self = serde_json::from_slice(&protect(bytes.clone(), false)?)
            .map_err(|_| "Invalid planner. Original file left intact.")?;
        if let Ok(backups) = backups_dir(dir) {
            if !has_daily_backups(&backups) {
                let pre_upgrade = backups.join("pre-upgrade.dat");
                if !pre_upgrade.exists() {
                    let _ = write_atomic(&pre_upgrade, &bytes);
                }
                let today = chrono::Local::now().date_naive().to_string();
                let _ = write_atomic(&backups.join(format!("daily-{today}.dat")), &bytes);
            }
        }
        Ok(study)
    }

    pub fn save(&self) -> DataResult<()> {
        self.save_to(&app_dir()?)
    }

    pub fn save_to(&self, dir: &Path) -> DataResult<()> {
        let today = chrono::Local::now().date_naive().to_string();
        self.save_to_on_date(dir, &today)
    }

    pub fn save_to_on_date(&self, dir: &Path, date: &str) -> DataResult<()> {
        fs::create_dir_all(dir).map_err(|_| "Cannot create Phoenix folder.")?;
        let file = dir.join("study-v1.dat");
        let bytes = protect(serde_json::to_vec(self).map_err(|_| "Save failed.")?, true)?;
        write_atomic(&file, &bytes)?;
        if let Ok(backups) = backups_dir(dir) {
            let daily = backups.join(format!("daily-{date}.dat"));
            let _ = write_atomic(&daily, &bytes);
            prune_backups(&backups, "daily-", MAX_DAILY_BACKUPS);
        }
        Ok(())
    }

    pub fn snapshot_before_restore(&self) -> DataResult<()> {
        self.snapshot_before_restore_to(&app_dir()?)
    }

    pub fn snapshot_before_restore_to(&self, dir: &Path) -> DataResult<()> {
        let backups = backups_dir(dir)?;
        let existing = dir.join("study-v1.dat");
        let bytes = if existing.exists() {
            fs::read(&existing).map_err(|_| "Cannot read existing planner for backup.")?
        } else {
            protect(serde_json::to_vec(self).map_err(|_| "Backup failed.")?, true)?
        };
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f");
        let suffix: String = token().chars().take(6).collect();
        let target = backups.join(format!("pre-restore-{stamp}-{suffix}.dat"));
        write_atomic(&target, &bytes)?;
        prune_backups(&backups, "pre-restore-", MAX_PRE_RESTORE_BACKUPS);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use phoenix_study::Entry;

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
        assert_eq!(s.agenda.focus_sessions.len(), 2);
        let (days, mins) = s.focus_maps();
        assert_eq!(days.get("2026-12-26"), Some(&2));
        assert_eq!(mins.get("2026-12-26"), Some(&40));
    }

    #[test]
    fn rolling_daily_and_pre_restore_backups_prune_and_recover() {
        let dir = std::env::temp_dir().join(format!("phoenix-store-test-{}", token()));
        fs::create_dir_all(&dir).unwrap();

        let mut study = Study::default();
        for day_num in 10..=19 {
            let date = format!("2026-12-{day_num:02}");
            study
                .agenda
                .entries
                .push(Entry::new(&format!("Task {day_num}"), &date, "09:00").unwrap());
            study.save_to_on_date(&dir, &date).unwrap();
        }

        let backups = dir.join("backups");
        let daily: Vec<String> = fs::read_dir(&backups)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("daily-"))
            .collect();
        assert_eq!(daily.len(), MAX_DAILY_BACKUPS);
        assert!(!daily.iter().any(|n| n == "daily-2026-12-10.dat"));
        assert!(!daily.iter().any(|n| n == "daily-2026-12-12.dat"));
        assert!(daily.iter().any(|n| n == "daily-2026-12-13.dat"));
        assert!(daily.iter().any(|n| n == "daily-2026-12-19.dat"));

        let latest_bytes = fs::read(backups.join("daily-2026-12-19.dat")).unwrap();
        let restored: Study = serde_json::from_slice(&protect(latest_bytes, false).unwrap()).unwrap();
        assert_eq!(restored.agenda.entries.len(), 10);

        for _ in 0..7 {
            study.snapshot_before_restore_to(&dir).unwrap();
        }
        let pre: Vec<String> = fs::read_dir(&backups)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("pre-restore-"))
            .collect();
        assert_eq!(pre.len(), MAX_PRE_RESTORE_BACKUPS);

        let loaded = Study::load_from(&dir).unwrap();
        assert_eq!(loaded.agenda.entries.len(), 10);

        let _ = fs::remove_dir_all(&dir);
    }
}
