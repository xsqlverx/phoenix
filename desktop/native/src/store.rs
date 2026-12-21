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
}
impl Default for Study {
    fn default() -> Self {
        Self {
            agenda: Agenda::default(),
            removed_on_pc: Default::default(),
            code: token(),
            motion: true,
            focus_minutes: 15,
            online: false,
            phone: String::new(),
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
}
