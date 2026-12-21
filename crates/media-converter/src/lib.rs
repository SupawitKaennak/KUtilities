use std::path::Path;
pub fn convert(input: &str, output: &str) -> Result<(), String> {
    let src = Path::new(input);
    let dst = Path::new(output);
    if !src.is_file() {
        return Err("Input file not found".into());
    }
    if dst.exists() {
        return Err("Output already exists; choose another filename".into());
    }
    let ext = dst
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ![
        "mp4", "mkv", "mov", "webm", "mp3", "wav", "m4a", "flac", "ogg", "png", "jpg", "jpeg",
        "webp",
    ]
    .contains(&ext.as_str())
    {
        return Err("Unsupported output format".into());
    }
    let exe =
        kutilities_core::find_executable("ffmpeg.exe", &[]).ok_or("FFmpeg not found in PATH")?;
    let result = kutilities_core::command(&exe)
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-n",
            "-i",
            input,
            output,
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(kutilities_core::output_error(&result));
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct BatchItem {
    pub input: String,
    pub output: String,
    pub error: Option<String>,
}
pub fn convert_batch(
    inputs: Vec<String>,
    folder: String,
    extension: String,
) -> Result<Vec<BatchItem>, String> {
    use rayon::prelude::*;
    if inputs.is_empty() || inputs.len() > 50 {
        return Err("Choose 1–50 input files".into());
    }
    let ext = extension.to_ascii_lowercase();
    if ![
        "mp4", "mkv", "mov", "webm", "mp3", "wav", "m4a", "flac", "ogg", "png", "jpg", "jpeg",
        "webp",
    ]
    .contains(&ext.as_str())
    {
        return Err("Unsupported output format".into());
    }
    let dir = std::path::PathBuf::from(folder);
    if !dir.is_dir() {
        return Err("Output folder not found".into());
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(pool.install(|| {
        inputs
            .par_iter()
            .map(|input| {
                let stem = std::path::Path::new(input).file_stem().unwrap_or_default();
                let mut output = dir.join(stem);
                output.set_extension(&ext);
                let output = output.to_string_lossy().into_owned();
                let error = convert(input, &output).err();
                BatchItem {
                    input: input.clone(),
                    output,
                    error,
                }
            })
            .collect()
    }))
}

pub mod universal;
