//! Folders are sent as one `.zip`: `Photos` arrives on the phone as `Photos (folder).zip`.
//! Already-compressed files (photos, videos, archives) are stored as-is; everything else gets
//! fast deflate, so zipping stays ahead of the network.

use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

/// A zipped folder in a private temp directory, deleted on drop.
pub struct FolderZip {
    pub path: PathBuf,
    tmp_dir: PathBuf,
}

impl Drop for FolderZip {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.tmp_dir);
    }
}

/// `C:\x\Photos` → `Photos (folder).zip`
pub fn zip_name(dir: &Path) -> String {
    let base = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        // A drive root such as `D:\` has no file name.
        .unwrap_or_else(|| dir.to_string_lossy().chars().filter(|c| c.is_alphanumeric()).collect());
    format!("{base} (folder).zip")
}

/// Total size of the regular files inside `dir` (symlinks are skipped).
pub fn folder_size(dir: &Path) -> u64 {
    let mut total = 0;
    let _ = walk(dir, &mut |_, meta| {
        if meta.is_file() {
            total += meta.len();
        }
        Ok(())
    });
    total
}

/// Zips `dir` (blocking). `progress` receives the number of source bytes processed so far.
pub fn zip_folder(dir: &Path, mut progress: impl FnMut(u64)) -> Result<FolderZip> {
    if !dir.is_dir() {
        bail!("{} is not a folder", dir.display());
    }
    let name = zip_name(dir);
    let root = name.trim_end_matches(" (folder).zip").to_string();
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let tmp_dir = temp_root().join(format!("{}-{nanos}", std::process::id()));
    fs::create_dir_all(&tmp_dir).with_context(|| format!("creating {}", tmp_dir.display()))?;
    let out = FolderZip { path: tmp_dir.join(&name), tmp_dir };

    let file = File::create(&out.path).with_context(|| format!("creating {}", out.path.display()))?;
    let mut zip = ZipWriter::new(BufWriter::with_capacity(1 << 20, file));
    let mut done = 0u64;
    let mut buf = vec![0u8; 1 << 20];

    let mut root_opts = SimpleFileOptions::default();
    if let Some(t) = fs::metadata(dir).and_then(|m| m.modified()).ok().and_then(zip_time) {
        root_opts = root_opts.last_modified_time(t);
    }
    zip.add_directory(format!("{root}/"), root_opts)?;
    walk(dir, &mut |path, meta| {
        let rel = path.strip_prefix(dir).unwrap_or(path);
        let entry = format!("{root}/{}", rel.to_string_lossy().replace('\\', "/"));
        let mut opts = SimpleFileOptions::default().large_file(meta.len() >= u32::MAX as u64);
        if let Some(t) = meta.modified().ok().and_then(zip_time) {
            opts = opts.last_modified_time(t);
        }
        if meta.is_dir() {
            zip.add_directory(format!("{entry}/"), opts)?;
            return Ok(());
        }
        let opts = if is_compressed(path) {
            opts.compression_method(CompressionMethod::Stored)
        } else {
            opts.compression_method(CompressionMethod::Deflated).compression_level(Some(1))
        };
        zip.start_file(entry, opts)?;
        let mut src = File::open(path).with_context(|| format!("reading {}", path.display()))?;
        loop {
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            zip.write_all(&buf[..n])?;
            done += n as u64;
            progress(done);
        }
        Ok(())
    })?;
    zip.finish()?.flush()?;
    Ok(out)
}

#[cfg(windows)]
fn temp_root() -> PathBuf {
    std::env::temp_dir().join("QuickSend")
}

/// `/tmp` is usually in RAM and shared between users, so big zips go to `~/.cache` instead.
#[cfg(not(windows))]
fn temp_root() -> PathBuf {
    crate::xdg_dir("XDG_CACHE_HOME", ".cache").join("quicksend")
}

/// Depth-first walk calling `f` for every directory and regular file below `dir`, in name order.
fn walk(dir: &Path, f: &mut dyn FnMut(&Path, &fs::Metadata) -> Result<()>) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .collect::<io::Result<_>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_dir() {
            f(&path, &meta)?;
            walk(&path, f)?;
        } else if meta.is_file() {
            f(&path, &meta)?;
        }
    }
    Ok(())
}

fn is_compressed(path: &Path) -> bool {
    const EXT: &[&str] = &[
        "jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "avif", "mp4", "mov", "mkv", "webm", "avi", "m4v",
        "mp3", "m4a", "aac", "ogg", "opus", "flac", "zip", "7z", "rar", "gz", "xz", "bz2", "zst", "apk", "jar",
        "docx", "xlsx", "pptx", "pdf",
    ];
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXT.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// File time (UTC) → zip DOS timestamp.
fn zip_time(t: SystemTime) -> Option<DateTime> {
    let secs = t.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as u16;
    DateTime::from_date_and_time(year, month, day, (rem / 3600) as u8, (rem % 3600 / 60) as u8, (rem % 60) as u8).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zips_a_tree() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Photos");
        fs::create_dir_all(root.join("sub/empty")).unwrap();
        fs::write(root.join("a.txt"), "text".repeat(1000)).unwrap();
        fs::write(root.join("sub/b.jpg"), [1u8; 5000]).unwrap();
        assert_eq!(folder_size(&root), 9000);

        let mut last = 0;
        let z = zip_folder(&root, |n| last = n).unwrap();
        assert_eq!(last, 9000);
        assert!(z.path.ends_with("Photos (folder).zip"));

        let mut archive = zip::ZipArchive::new(File::open(&z.path).unwrap()).unwrap();
        let mut names: Vec<String> = (0..archive.len()).map(|i| archive.by_index(i).unwrap().name().unwrap().to_string()).collect();
        names.sort();
        assert_eq!(names, ["Photos/", "Photos/a.txt", "Photos/sub/", "Photos/sub/b.jpg", "Photos/sub/empty/"]);
        let mut s = String::new();
        archive.by_name("Photos/a.txt").unwrap().read_to_string(&mut s).unwrap();
        assert_eq!(s.len(), 4000);

        let tmp_dir = z.path.parent().unwrap().to_path_buf();
        drop(z);
        assert!(!tmp_dir.exists());
    }
}
