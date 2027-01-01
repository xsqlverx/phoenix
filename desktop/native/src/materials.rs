//! A paired phone reconciles a union of PDFs. Only the socket thread touches
//! this index. There is no timer, filesystem watcher or scan while idle.
use crate::semester::COURSES;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File},
    io::{Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

const MAX: u64 = 10_000_000;
const REPARSE: u32 = 0x400;

#[derive(Default)]
pub struct Library {
    cache: HashMap<PathBuf, (u64, u64, String)>,
    paths: BTreeMap<String, PathBuf>,
}

pub fn directory(code: &str) -> Option<PathBuf> {
    if !COURSES.iter().any(|c| c.0 == code) {
        return None;
    }
    let mut dir = PathBuf::from(std::env::var_os("USERPROFILE")?).join("Documents");
    for name in ["Phoenix", code] {
        dir.push(name);
        fs::create_dir_all(&dir).ok()?;
        let meta = fs::symlink_metadata(&dir).ok()?;
        if !meta.is_dir() || meta.file_attributes() & REPARSE != 0 {
            return None;
        }
    }
    Some(dir)
}

fn metadata(path: &Path) -> Option<(u64, u64)> {
    let m = fs::symlink_metadata(path).ok()?;
    if !m.is_file() || m.file_attributes() & REPARSE != 0 || !(5..=MAX).contains(&m.len()) {
        return None;
    }
    Some((m.len(), m.last_write_time()))
}

fn load(path: &Path) -> Option<Vec<u8>> {
    let (len, _) = metadata(path)?;
    let mut data = Vec::with_capacity(len as usize);
    File::open(path)
        .ok()?
        .take(MAX + 1)
        .read_to_end(&mut data)
        .ok()?;
    (data.len() as u64 == len && data.starts_with(b"%PDF-")).then_some(data)
}

fn identity(code: &str, bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut key = code.to_owned();
    for byte in Sha256::digest(bytes).iter() {
        let _ = write!(key, "{byte:02x}");
    }
    key
}

pub fn sanitize_pdf_label(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let no_ext = if trimmed.len() >= 4
        && trimmed.as_bytes()[trimmed.len() - 4..].eq_ignore_ascii_case(b".pdf")
    {
        &trimmed[..trimmed.len() - 4]
    } else {
        trimmed
    };
    let mut out = String::with_capacity(no_ext.len().min(60));
    let mut prev_space = false;
    for ch in no_ext.chars() {
        if out.len() >= 60 {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
            prev_space = false;
        } else if ch == ' ' && !prev_space && !out.is_empty() {
            out.push(' ');
            prev_space = true;
        }
    }
    let clean = out.trim().trim_matches(|c| c == '.' || c == '-' || c == '_');
    if clean.is_empty() {
        return None;
    }
    if clean.len() >= 32 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let upper = clean.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    ) {
        return None;
    }
    Some(clean.to_string())
}

impl Library {
    fn manifest(&mut self) -> Option<Vec<u8>> {
        let mut cache = HashMap::new();
        let mut paths = BTreeMap::new();
        let mut names = BTreeMap::new();
        for course in &COURSES {
            let dir = directory(course.0)?;
            for entry in fs::read_dir(dir).ok()?.flatten() {
                let path = entry.path();
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
                {
                    continue;
                }
                let Some((len, time)) = metadata(&path) else {
                    continue;
                };
                let id = match self.cache.get(&path) {
                    Some((size, modified, id)) if (*size, *modified) == (len, time) => id.clone(),
                    _ => {
                        let Some(data) = load(&path) else { continue };
                        identity(course.0, &data)
                    }
                };
                cache.insert(path.clone(), (len, time, id.clone()));
                names.insert(id.clone(), entry.file_name().to_string_lossy().into_owned());
                paths.insert(id, path);
            }
        }
        self.cache = cache;
        self.paths = paths;
        serde_json::to_vec(&names).ok()
    }

    fn store_pdf(&mut self, dir: &Path, id: &str, code: &str, hash: &str, label: Option<&str>, pdf: &[u8]) -> Option<Vec<u8>> {
        if pdf.len() as u64 > MAX || !pdf.starts_with(b"%PDF-") || identity(code, pdf) != id {
            return None;
        }
        if let Some(existing) = self.paths.get(id) {
            if load(existing).as_deref() == Some(pdf) {
                return Some(b"OK".to_vec());
            }
        }
        let stem = label
            .and_then(sanitize_pdf_label)
            .map(|s| format!("{s}-{}", &hash[..8]))
            .unwrap_or_else(|| hash.to_string());
        let mut dest = dir.join(format!("{stem}.pdf"));
        if dest.try_exists().ok()? {
            if load(&dest).as_deref() == Some(pdf) {
                return Some(b"OK".to_vec());
            }
            dest = dir.join(format!("{stem}-{}.pdf", phoenix_study::token()));
        }
        // Publish only a complete file. A hard link fails if the destination already exists.
        let temp = dir.join(format!("{}.part", phoenix_study::token()));
        let mut file = File::create_new(&temp).ok()?;
        let result = file.write_all(pdf).and_then(|_| file.sync_all());
        drop(file);
        let published = result.and_then(|_| fs::hard_link(&temp, &dest));
        let _ = fs::remove_file(&temp);
        published.ok()?;
        self.paths.insert(id.to_owned(), dest);
        Some(b"OK".to_vec())
    }

    // LIST is one byte (`L`). GET (`G`) and PUT (`P`) use fixed 9-byte subject + 64 hex digest.
    // Named PUT (`N`) adds a u16 BE length + sanitized UTF-8 display label before the PDF bytes.
    // Raw peer filenames are never used for path construction.
    pub fn reply(&mut self, request: &[u8]) -> Option<Vec<u8>> {
        if request == b"L" {
            return self.manifest();
        }
        let id = std::str::from_utf8(request.get(1..74)?).ok()?;
        let code = id.get(..9)?;
        let hash = id.get(9..)?;
        if !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let dir = directory(code)?;
        match request[0] {
            b'G' if request.len() == 74 => {
                let path = self.paths.get(id)?;
                if path.parent() != Some(dir.as_path()) {
                    return None;
                }
                let pdf = load(path)?;
                // The file may have changed since the manifest was prepared.
                if identity(code, &pdf) != id {
                    return None;
                }
                Some(pdf)
            }
            b'P' => self.store_pdf(&dir, id, code, hash, None, &request[74..]),
            b'N' => {
                let len_bytes = request.get(74..76)?;
                let name_len = u16::from_be_bytes([len_bytes[0], len_bytes[1]]) as usize;
                if name_len > 120 {
                    return None;
                }
                let name_end = 76usize.checked_add(name_len)?;
                let name_raw = std::str::from_utf8(request.get(76..name_end)?).ok()?;
                let pdf = request.get(name_end..)?;
                self.store_pdf(&dir, id, code, hash, Some(name_raw), pdf)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_pdf_labels_and_rejects_reserved_or_traversal_names() {
        assert_eq!(sanitize_pdf_label("../../Unit 1 Notes.pdf").as_deref(), Some("Unit 1 Notes"));
        assert_eq!(sanitize_pdf_label("CON.pdf"), None);
        assert_eq!(sanitize_pdf_label("lpt1"), None);
        assert_eq!(
            sanitize_pdf_label("0123456789abcdef0123456789abcdef.pdf"),
            None
        );
        assert_eq!(sanitize_pdf_label("   ..///  "), None);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalPdf {
    pub code: String,
    pub name: String,
    pub path: PathBuf,
    pub modified: u64,
}

/// Scans the local `%USERPROFILE%\Documents\Phoenix\<COURSE>` folders for synced PDFs.
/// Invoked only on user action, startup, or sync rather than on an idle poll timer.
pub fn scan_pdfs(limit: usize) -> Vec<LocalPdf> {
    let mut found = Vec::new();
    let Some(home) = std::env::var_os("USERPROFILE") else {
        return found;
    };
    let root = PathBuf::from(home).join("Documents").join("Phoenix");
    for course in &COURSES {
        let dir = root.join(course.0);
        let Ok(meta) = fs::symlink_metadata(&dir) else {
            continue;
        };
        if !meta.is_dir() || meta.file_attributes() & REPARSE != 0 {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
            {
                continue;
            }
            if let Some((_, modified)) = metadata(&path) {
                found.push(LocalPdf {
                    code: course.0.to_string(),
                    name: entry.file_name().to_string_lossy().into_owned(),
                    path,
                    modified,
                });
            }
        }
    }
    found.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    found.truncate(limit);
    found
}

pub fn root_directory() -> Option<PathBuf> {
    let mut dir = PathBuf::from(std::env::var_os("USERPROFILE")?).join("Documents");
    dir.push("Phoenix");
    fs::create_dir_all(&dir).ok()?;
    let meta = fs::symlink_metadata(&dir).ok()?;
    if !meta.is_dir() || meta.file_attributes() & REPARSE != 0 {
        return None;
    }
    Some(dir)
}
