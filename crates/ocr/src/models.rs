//! Download the pinned PaddleOCR models with integrity checks and cancellation.
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

const MODELS: [(&str, &str, &str, u64); 3] = [
    (
        "det.onnx",
        "https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det_onnx/resolve/e6f4fa85f00e168c862bc462aebca69eef9b3d3d/inference.onnx",
        "a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d",
        4_826_518,
    ),
    (
        "rec_multi.onnx",
        "https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx/resolve/ed152b8b495f84de93cda5709d768548a9127622/inference.onnx",
        "da72dc72ca4dc220df0dfde68c1dedc31c58d3e76a25871122e5056227d50092",
        16_534_782,
    ),
    (
        "rec_thai.onnx",
        "https://huggingface.co/PaddlePaddle/th_PP-OCRv5_mobile_rec_onnx/resolve/1d4adbbafb1034a2fd6618498575b81ea7b69f69/inference.onnx",
        "27618be66018f8598ac0a526a593f9f1cebf794e7eded93428e8fb016e537f5f",
        7_891_015,
    ),
];
const KEYS: [(&str, &[u8]); 2] = [
    ("keys_multi.txt", include_bytes!("../models/keys_multi.txt")),
    ("keys_thai.txt", include_bytes!("../models/keys_thai.txt")),
];
static NEXT: AtomicU64 = AtomicU64::new(0);
static JOB: Mutex<()> = Mutex::new(());
#[derive(Default)]
pub struct Progress {
    pub downloaded: AtomicU64,
    pub cancelled: AtomicBool,
    pub file: Mutex<String>,
}
impl Progress {
    pub fn total() -> u64 {
        MODELS.iter().map(|v| v.3).sum()
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release)
    }
    fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Acquire) {
            Err("Download cancelled".into())
        } else {
            Ok(())
        }
    }
}
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn temp_file(dir: &Path, name: &str) -> Result<(Temporary, File), String> {
    for _ in 0..64 {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(".{name}.{}.{}.part", std::process::id(), n));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((Temporary(path), file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Could not create a temporary download".into())
}
#[cfg(windows)]
fn publish(temp: &Path, destination: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
    let from: Vec<u16> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    // No REPLACE_EXISTING flag: a file created after our initial check is never overwritten.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
        return Err(format!(
            "Could not install {} without overwriting an existing file: {}",
            destination.display(),
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}
#[cfg(not(windows))]
fn publish(temp: &Path, destination: &Path) -> Result<(), String> {
    fs::hard_link(temp, destination).map_err(|e| {
        format!(
            "Could not install {} without overwriting an existing file: {e}",
            destination.display()
        )
    })
}

fn hex_digest(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn verify(path: &Path, expected: &str, size: u64) -> Result<bool, String> {
    let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() != size {
        return Ok(false);
    }
    let mut input = File::open(path).map_err(|e| e.to_string())?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = input.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    Ok(hex_digest(&digest.finalize()) == expected)
}
fn install_key(dir: &Path, name: &str, data: &[u8]) -> Result<(), String> {
    let path = dir.join(name);
    if path.exists() {
        let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
        return if metadata.is_file()
            && metadata.len() == data.len() as u64
            && fs::read(&path).map_err(|e| e.to_string())? == data
        {
            Ok(())
        } else {
            Err(format!(
                "{} already exists with different contents; choose another model folder",
                path.display()
            ))
        };
    }
    let (temporary, mut output) = temp_file(dir, name)?;
    output.write_all(data).map_err(|e| e.to_string())?;
    output.flush().map_err(|e| e.to_string())?;
    drop(output);
    publish(&temporary.0, &path)
}
pub fn download(dir: &Path, progress: &Progress) -> Result<(), String> {
    let _guard = JOB
        .try_lock()
        .map_err(|_| "A model download is already running")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let dir = fs::canonicalize(dir).map_err(|e| e.to_string())?;
    for (name, data) in KEYS {
        progress.check()?;
        install_key(&dir, name, data)?;
    }
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.url().scheme() != "https" || attempt.previous().len() >= 5 {
                attempt.error("Unsafe or excessive redirect")
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    for (name, url, expected, size) in MODELS {
        progress.check()?;
        *progress.file.lock().map_err(|_| "Progress unavailable")? = name.into();
        let path = dir.join(name);
        if path.exists() {
            if verify(&path, expected, size)? {
                progress.downloaded.fetch_add(size, Ordering::Relaxed);
                continue;
            } else {
                return Err(format!(
                    "{} exists but does not match the expected model; choose another folder",
                    path.display()
                ));
            }
        }
        let mut response = client
            .get(url)
            .send()
            .map_err(|e| format!("Download failed: {e}"))?;
        if !response.status().is_success() {
            return Err(format!(
                "Model server returned HTTP {}",
                response.status().as_u16()
            ));
        }
        let (temporary, mut output) = temp_file(&dir, name)?;
        let mut digest = Sha256::new();
        let mut count = 0u64;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            progress.check()?;
            let n = response.read(&mut buffer).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            count = count.saturating_add(n as u64);
            if count > size {
                return Err(format!("{name} exceeds expected size"));
            }
            output.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
            digest.update(&buffer[..n]);
            progress.downloaded.fetch_add(n as u64, Ordering::Relaxed);
        }
        if count != size || hex_digest(&digest.finalize()) != expected {
            return Err(format!("Integrity check failed for {name}"));
        }
        output.flush().map_err(|e| e.to_string())?;
        drop(output);
        progress.check()?;
        publish(&temporary.0, &path)?;
    }
    *progress.file.lock().map_err(|_| "Progress unavailable")? = "Complete".into();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_download_does_not_create_model_files() {
        let dir = std::env::temp_dir().join(format!(
            "kutils-model-cancel-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let progress = Progress::default();
        progress.cancel();
        assert!(download(&dir, &progress).unwrap_err().contains("cancelled"));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn publishing_does_not_replace_a_racing_file() {
        let dir = std::env::temp_dir().join(format!(
            "kutils-model-race-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let (temporary, mut file) = temp_file(&dir, "model").unwrap();
        file.write_all(b"download").unwrap();
        drop(file);
        let destination = dir.join("model");
        fs::write(&destination, b"existing").unwrap();
        assert!(publish(&temporary.0, &destination).is_err());
        assert_eq!(fs::read(&destination).unwrap(), b"existing");
        drop(temporary);
        fs::remove_file(destination).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    #[ignore = "requires network access and downloads approximately 29 MB"]
    fn downloads_and_reuses_real_pinned_models() {
        let dir = std::env::temp_dir().join(format!(
            "kutils-model-download-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                for (name, _, _, _) in MODELS {
                    let _ = fs::remove_file(self.0.join(name));
                }
                for (name, _) in KEYS {
                    let _ = fs::remove_file(self.0.join(name));
                }
                let _ = fs::remove_dir(&self.0);
            }
        }
        let _cleanup = Cleanup(dir.clone());
        let first = Progress::default();
        download(&dir, &first).unwrap();
        assert_eq!(first.downloaded.load(Ordering::Relaxed), Progress::total());
        for (name, _, hash, size) in MODELS {
            assert!(verify(&dir.join(name), hash, size).unwrap());
        }
        let second = Progress::default();
        download(&dir, &second).unwrap();
        assert_eq!(second.downloaded.load(Ordering::Relaxed), Progress::total());
    }

    #[test]
    fn never_overwrites_existing_file() {
        let dir = std::env::temp_dir().join(format!(
            "kutils-model-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let existing = dir.join("keys.txt");
        fs::write(&existing, b"keep").unwrap();
        assert!(install_key(&dir, "keys.txt", b"other").is_err());
        assert_eq!(fs::read(&existing).unwrap(), b"keep");
        fs::remove_file(existing).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
