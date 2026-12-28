//! Folder where received files land on a computer. Files are written under a hidden temporary
//! name and only get their real one once verified; existing files are never overwritten.

use crate::receiver::IncomingFile;
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};

const PART_PREFIX: &str = ".quicksend-";
const PART_SUFFIX: &str = ".part";

pub struct Inbox {
    dir: PathBuf,
    parts: Mutex<HashMap<u64, PathBuf>>,
}

impl Inbox {
    /// Also removes partial files left behind by a crash.
    pub fn new(dir: PathBuf) -> Self {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(PART_PREFIX) && name.ends_with(PART_SUFFIX) {
                let _ = fs::remove_file(entry.path());
            }
        }
        Self { dir, parts: Mutex::new(HashMap::new()) }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn open(&self, file: &IncomingFile) -> Result<File> {
        fs::create_dir_all(&self.dir).with_context(|| format!("creating {}", self.dir.display()))?;
        let part = self.dir.join(format!("{PART_PREFIX}{}-{}{PART_SUFFIX}", std::process::id(), file.id));
        let out = File::create(&part).with_context(|| format!("creating {}", part.display()))?;
        self.parts.lock().unwrap().insert(file.id, part);
        Ok(out)
    }

    /// Gives a verified file its final name and returns where it is.
    pub fn publish(&self, file: &IncomingFile) -> Result<PathBuf> {
        let part = self.parts.lock().unwrap().get(&file.id).cloned().context("unknown transfer")?;
        if let Some(ms) = file.modified_ms.and_then(|ms| u64::try_from(ms).ok()) {
            if let Ok(f) = OpenOptions::new().write(true).open(&part) {
                let _ = f.set_modified(UNIX_EPOCH + Duration::from_millis(ms));
            }
        }
        let target = self.reserve(&file.name)?;
        if let Err(e) = fs::rename(&part, &target) {
            let _ = fs::remove_file(&target);
            return Err(e).with_context(|| format!("saving {}", target.display()));
        }
        self.parts.lock().unwrap().remove(&file.id);
        Ok(target)
    }

    /// Deletes the partial file of a failed transfer.
    pub fn discard(&self, id: u64) {
        if let Some(part) = self.parts.lock().unwrap().remove(&id) {
            let _ = fs::remove_file(part);
        }
    }

    /// Creates an empty file with a free name: `a.jpg`, `a (1).jpg`, `a (2).jpg`...
    fn reserve(&self, name: &str) -> Result<PathBuf> {
        let path = Path::new(name);
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        for n in 0..10_000 {
            let candidate = if n == 0 { name.to_string() } else { format!("{stem} ({n}){ext}") };
            let target = self.dir.join(candidate);
            match OpenOptions::new().write(true).create_new(true).open(&target) {
                Ok(_) => return Ok(target),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e).with_context(|| format!("creating {}", target.display())),
            }
        }
        anyhow::bail!("too many files named {name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn incoming(id: u64, name: &str) -> IncomingFile {
        IncomingFile {
            id,
            from_fp: "fp".into(),
            from_name: "Phone".into(),
            name: name.into(),
            size: 2,
            mime: None,
            modified_ms: Some(1_700_000_000_000),
        }
    }

    #[test]
    fn never_overwrites_and_cleans_up() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("QuickSend");
        let inbox = Inbox::new(dir.clone());
        for (id, body) in [(1, "aa"), (2, "bb")] {
            let f = incoming(id, "photo.jpg");
            inbox.open(&f).unwrap().write_all(body.as_bytes()).unwrap();
            inbox.publish(&f).unwrap();
        }
        assert_eq!(fs::read(dir.join("photo.jpg")).unwrap(), b"aa");
        assert_eq!(fs::read(dir.join("photo (1).jpg")).unwrap(), b"bb");
        let modified = fs::metadata(dir.join("photo.jpg")).unwrap().modified().unwrap();
        assert_eq!(modified.duration_since(UNIX_EPOCH).unwrap().as_secs(), 1_700_000_000);

        inbox.open(&incoming(3, "x")).unwrap();
        inbox.discard(3);
        inbox.open(&incoming(4, "y")).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
        Inbox::new(dir.clone()); // a restart removes the stale partial file
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    }
}
