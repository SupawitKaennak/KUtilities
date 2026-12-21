use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
static NEXT: AtomicU64 = AtomicU64::new(0);
#[derive(Clone, Serialize)]
pub struct Engines {
    pub ffmpeg: bool,
    pub libreoffice: bool,
}
#[derive(Clone, Serialize)]
pub struct Item {
    pub input: String,
    pub output: Option<String>,
    pub status: String,
    pub error: Option<String>,
}
#[derive(Clone, Serialize, Default)]
pub struct Snapshot {
    pub running: bool,
    pub items: Vec<Item>,
    pub folder: String,
    pub category: String,
    pub format: String,
}
struct Job {
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}
#[derive(Default)]
pub struct Manager {
    job: Mutex<Option<Job>>,
    snapshot: Arc<Mutex<Snapshot>>,
}
fn ffmpeg() -> Option<PathBuf> {
    { let extras=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).map(|p|p.join("Microsoft/WinGet/Links/ffmpeg.exe")).into_iter().collect::<Vec<_>>(); kutilities_core::find_executable("ffmpeg.exe", &extras) }
}
fn office() -> Option<PathBuf> {
    let mut extras = Vec::new();
    for key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(p) = std::env::var_os(key) {
            extras.push(PathBuf::from(p).join("LibreOffice/program/soffice.exe"));
        }
    }
    kutilities_core::find_executable("soffice.exe", &extras)
}
pub fn engines() -> Engines {
    Engines {
        ffmpeg: ffmpeg().is_some(),
        libreoffice: office().is_some(),
    }
}
fn ext(path: &Path) -> String {
    path.extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}
fn valid(category: &str, source: &str, output: &str) -> bool {
    let images = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff"];
    let videos = [
        "mp4", "mkv", "mov", "webm", "avi", "m4v", "wmv", "flv", "mpeg", "mpg", "ts",
    ];
    let audio = ["mp3", "wav", "m4a", "flac", "ogg", "opus", "aac", "wma"];
    let writer = ["doc", "docx", "odt", "rtf", "txt"];
    let calc = ["xls", "xlsx", "ods", "csv"];
    let impress = ["ppt", "pptx", "odp"];
    match category {
        "image" => {
            images.contains(&source) && ["png", "jpg", "webp", "bmp", "tiff"].contains(&output)
        }
        "video" => videos.contains(&source) && ["mp4", "mkv", "mov", "webm"].contains(&output),
        "audio" => {
            (audio.contains(&source) || videos.contains(&source))
                && ["mp3", "wav", "m4a", "flac", "ogg", "opus"].contains(&output)
        }
        "document" => {
            (writer.contains(&source) && ["pdf", "docx", "odt", "txt"].contains(&output))
                || (calc.contains(&source) && ["pdf", "xlsx", "ods", "csv"].contains(&output))
                || (impress.contains(&source) && ["pdf", "pptx", "odp"].contains(&output))
        }
        _ => false,
    }
}
impl Manager {
    pub fn start(
        &self,
        inputs: Vec<String>,
        folder: String,
        category: String,
        format: String,
    ) -> Result<(), String> {
        if inputs.is_empty() || inputs.len() > 50 {
            return Err("Choose between 1 and 50 files".into());
        }
        let dir = PathBuf::from(&folder);
        if !dir.is_dir() {
            return Err("Output folder not found".into());
        }
        let format = format.to_ascii_lowercase();
        if !["image", "video", "audio", "document"].contains(&category.as_str()) {
            return Err("Unknown category".into());
        }
        if category == "document" && office().is_none() {
            return Err("LibreOffice is required for document conversion".into());
        }
        if category != "document" && ffmpeg().is_none() {
            return Err("FFmpeg is required for media conversion".into());
        }
        let mut job = self.job.lock().map_err(|e| e.to_string())?;
        if self.snapshot.lock().map_err(|e| e.to_string())?.running {
            return Err("A conversion is already running".into());
        }
        if let Some(previous) = job.take() {
            let _ = previous.handle.join();
        }
        let items = inputs
            .iter()
            .map(|input| Item {
                input: input.clone(),
                output: None,
                status: "waiting".into(),
                error: None,
            })
            .collect();
        *self.snapshot.lock().map_err(|e| e.to_string())? = Snapshot {
            running: true,
            items,
            folder: folder.clone(),
            category: category.clone(),
            format: format.clone(),
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let state = self.snapshot.clone();
        let handle = thread::spawn(move || {
            for (index, input) in inputs.iter().enumerate() {
                if flag.load(Ordering::Acquire) {
                    break;
                }
                {
                    state.lock().unwrap().items[index].status = "converting".into();
                }
                let result = convert_one(Path::new(input), &dir, &category, &format, &flag);
                let mut snapshot = state.lock().unwrap();
                let item = &mut snapshot.items[index];
                match result {
                    Ok(path) => {
                        item.status = "done".into();
                        item.output = Some(path.to_string_lossy().into_owned());
                    }
                    Err(e) => {
                        if flag.load(Ordering::Acquire) {
                            item.status = "cancelled".into()
                        } else {
                            item.status = "error".into();
                            item.error = Some(e)
                        }
                    }
                }
            }
            let mut snapshot = state.lock().unwrap();
            for item in &mut snapshot.items {
                if item.status == "waiting" {
                    item.status = "cancelled".into()
                }
            }
            snapshot.running = false;
        });
        *job = Some(Job { cancel, handle });
        Ok(())
    }
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        self.snapshot
            .lock()
            .map(|s| s.clone())
            .map_err(|e| e.to_string())
    }
    pub fn cancel(&self) -> Result<(), String> {
        if let Some(job) = self.job.lock().map_err(|e| e.to_string())?.as_ref() {
            job.cancel.store(true, Ordering::Release);
        }
        Ok(())
    }
    pub fn cancel_and_wait(&self) -> Result<(), String> {
        let mut job = self.job.lock().map_err(|e| e.to_string())?;
        if let Some(job) = job.take() {
            job.cancel.store(true, Ordering::Release);
            job.handle
                .join()
                .map_err(|_| "Converter worker failed".to_string())?;
        }
        Ok(())
    }
}
fn temp_dir() -> Result<PathBuf, String> {
    for _ in 0..100 {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let p =
            std::env::temp_dir().join(format!("kutilities-convert-{}-{id}", std::process::id()));
        match std::fs::create_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Unable to create temporary folder".into())
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn file_url(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let mut result = String::from("file:///");
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~:".contains(&b) {
            result.push(b as char)
        } else {
            result.push_str(&format!("%{b:02X}"))
        }
    }
    result
}
fn run(mut cmd: Command, flag: &AtomicBool, log: &Path) -> Result<(), String> {
    let stderr = std::fs::File::create(log).map_err(|e| e.to_string())?;
    let mut child = cmd
        .stdout(Stdio::null())
        .stderr(Stdio::from(stderr))
        .spawn()
        .map_err(|e| e.to_string())?;
    loop {
        if flag.load(Ordering::Acquire) {
            #[cfg(windows)]
            {
                let _ = kutilities_core::command(Path::new("taskkill.exe"))
                    .args(["/PID", &child.id().to_string(), "/T", "/F"])
                    .output();
            }
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cancelled".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    return Ok(());
                }
                let s = std::fs::read_to_string(log).unwrap_or_default();
                return Err(if s.trim().is_empty() {
                    format!("Converter exited: {status}")
                } else {
                    s.chars().take(1600).collect()
                });
            }
            Ok(None) => thread::sleep(Duration::from_millis(80)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.to_string());
            }
        }
    }
}
fn convert_one(
    input: &Path,
    dir: &Path,
    category: &str,
    format: &str,
    flag: &AtomicBool,
) -> Result<PathBuf, String> {
    if !input.is_file() {
        return Err("Input file not found".into());
    }
    if !valid(category, &ext(input), format) {
        return Err("This input and output combination is not supported".into());
    }
    let stem = input.file_stem().ok_or("Invalid filename")?;
    let temporary = Temp(temp_dir()?);
    let log = temporary.0.join("error.log");
    let generated = if category == "document" {
        let exe = office().ok_or("LibreOffice not found")?;
        let mut cmd = kutilities_core::command(&exe);
        cmd.arg(format!(
            "-env:UserInstallation={}",
            file_url(&temporary.0.join("profile"))
        ))
        .args(["--headless", "--convert-to", format, "--outdir"])
        .arg(&temporary.0)
        .arg(input);
        run(cmd, flag, &log)?;
        let mut name = stem.to_os_string();
        name.push(".");
        name.push(format);
        temporary.0.join(name)
    } else {
        let exe = ffmpeg().ok_or("FFmpeg not found")?;
        let p = temporary.0.join(format!("result.{format}"));
        let mut cmd = kutilities_core::command(&exe);
        cmd.args(["-nostdin", "-hide_banner", "-loglevel", "error", "-n", "-i"])
            .arg(input);
        match category {
            "image" => {
                cmd.args(["-frames:v", "1"]);
            }
            "video" => {
                cmd.args(["-map", "0:v:0", "-map", "0:a:0?"]);
                if format == "webm" {
                    cmd.args(["-c:v", "libvpx-vp9", "-c:a", "libopus"]);
                } else {
                    cmd.args([
                        "-c:v", "libx264", "-preset", "medium", "-crf", "23", "-c:a", "aac",
                    ]);
                }
            }
            "audio" => {
                cmd.args(["-map", "0:a:0", "-vn"]);
            }
            _ => {}
        }
        cmd.arg(&p);
        run(cmd, flag, &log)?;
        p
    };
    if flag.load(Ordering::Acquire) {
        return Err("Cancelled".into());
    }
    if !generated.is_file() {
        return Err("Converter did not produce an output file".into());
    }
    // create_new prevents overwriting existing files, including another job's output.
    for n in 0..10000 {
        if flag.load(Ordering::Acquire) {
            return Err("Cancelled".into());
        }
        let mut name = stem.to_os_string();
        name.push(if n == 0 {
            "_converted".to_string()
        } else {
            format!("_converted_{n}")
        });
        name.push(".");
        name.push(format);
        let dest = dir.join(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest)
        {
            Ok(mut out) => {
                let result = (|| -> Result<(), String> {
                    let mut src = std::fs::File::open(&generated).map_err(|e| e.to_string())?;
                    {
                        use std::io::{Read, Write};
                        let mut buffer = [0u8; 65536];
                        loop {
                            if flag.load(Ordering::Acquire) {
                                return Err("Cancelled".into());
                            }
                            let count = src.read(&mut buffer).map_err(|e| e.to_string())?;
                            if count == 0 {
                                break;
                            }
                            out.write_all(&buffer[..count]).map_err(|e| e.to_string())?;
                        }
                    }
                    out.sync_all().map_err(|e| e.to_string())?;
                    Ok(())
                })();
                drop(out);
                if let Err(e) = result {
                    let _ = std::fs::remove_file(&dest);
                    return Err(e);
                }
                return Ok(dest);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Too many files with the same name".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_are_scoped() {
        assert!(valid("audio", "mp4", "mp3"));
        assert!(!valid("video", "jpg", "mp4"));
        assert!(valid("document", "xlsx", "pdf"));
        assert!(!valid("document", "xlsx", "docx"));
        assert!(!valid("document", "pdf", "docx"));
    }
    #[test]
    fn urls_escape_spaces_and_unicode() {
        assert!(file_url(Path::new("C:/a b/ไทย")).contains("a%20b/%E0"));
    }
    #[test]
    fn converts_real_media_without_overwriting_and_stops() {
        let Some(exe) = ffmpeg() else {
            eprintln!("Skipping media integration test: FFmpeg unavailable");
            return;
        };
        let tmp = Temp(temp_dir().unwrap());
        let video = tmp.0.join("clip.avi");
        let audio = tmp.0.join("tone.wav");
        let image = tmp.0.join("picture.v1.bmp");
        let output = tmp.0.join("output");
        std::fs::create_dir(&output).unwrap();
        let create = |args: &[&str], path: &Path| {
            let status = kutilities_core::command(&exe)
                .args(["-nostdin", "-v", "error", "-f", "lavfi", "-i"])
                .args(args)
                .arg(path)
                .status()
                .unwrap();
            assert!(status.success());
        };
        create(
            &["color=c=blue:s=64x64:r=10:d=0.5", "-c:v", "mpeg4"],
            &video,
        );
        create(&["sine=frequency=440:duration=0.5"], &audio);
        create(&["color=c=red:s=64x64:d=0.1", "-frames:v", "1"], &image);
        std::fs::write(output.join("picture.v1_converted.png"), b"existing").unwrap();
        let manager = Manager::default();
        let run = |source: &Path, category: &str, format: &str| {
            manager
                .start(
                    vec![source.to_string_lossy().into_owned()],
                    output.to_string_lossy().into_owned(),
                    category.into(),
                    format.into(),
                )
                .unwrap();
            while manager.snapshot().unwrap().running {
                thread::sleep(Duration::from_millis(20));
            }
            let result = manager.snapshot().unwrap().items.remove(0);
            assert_eq!(result.status, "done", "{:?}", result.error);
            let result = PathBuf::from(result.output.unwrap());
            let status = kutilities_core::command(&exe)
                .args(["-nostdin", "-v", "error", "-i"])
                .arg(&result)
                .args(["-f", "null", "-"])
                .status()
                .unwrap();
            assert!(status.success());
            result
        };
        let picture = run(&image, "image", "png");
        assert_eq!(
            std::fs::read(output.join("picture.v1_converted.png")).unwrap(),
            b"existing"
        );
        assert!(picture.ends_with("picture.v1_converted_1.png"));
        run(&audio, "audio", "mp3");
        run(&video, "video", "mp4");
        let with_audio = tmp.0.join("with_audio.mkv");
        let status = kutilities_core::command(&exe)
            .args(["-nostdin", "-v", "error", "-i"])
            .arg(&video)
            .arg("-i")
            .arg(&audio)
            .args(["-c:v", "copy", "-c:a", "flac", "-shortest"])
            .arg(&with_audio)
            .status()
            .unwrap();
        assert!(status.success());
        run(&with_audio, "audio", "flac");
        manager
            .start(
                vec![video.to_string_lossy().into_owned(); 20],
                output.to_string_lossy().into_owned(),
                "video".into(),
                "webm".into(),
            )
            .unwrap();
        manager.cancel_and_wait().unwrap();
        assert!(!manager.snapshot().unwrap().running);
    }
}
