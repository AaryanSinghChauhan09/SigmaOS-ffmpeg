#![forbid(unsafe_code)]
#![allow(non_snake_case)]

//! SigmaOS FFmpeg integration component
//!
//! Provides FFmpeg media processing wrapper and preset management for SigmaOS.

use std::path::PathBuf;

/// FFmpeg configuration
#[derive(Debug, Clone)]
pub struct FFmpegConfig {
    pub preset_path: PathBuf,
    pub default_codec: String,
}

impl Default for FFmpegConfig {
    fn default() -> Self {
        Self {
            preset_path: PathBuf::from("/etc/sigmaos/ffmpeg/presets"),
            default_codec: "libx264".to_string(),
        }
    }
}

impl FFmpegConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_preset_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.preset_path = path.into();
        self
    }

    pub fn with_default_codec(mut self, codec: impl Into<String>) -> Self {
        self.default_codec = codec.into();
        self
    }
}

/// Check if FFmpeg is installed
pub fn is_ffmpeg_installed() -> bool {
    std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok()
}

/// Get FFmpeg version
pub fn get_ffmpeg_version() -> Result<String, String> {
    let output = std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map_err(|e| format!("Failed to execute ffmpeg: {}", e))?;

    let version_str = String::from_utf8_lossy(&output.stdout);
    Ok(version_str.lines().next().unwrap_or("unknown").to_string())
}

/// An ffmpeg preset (`.ffpreset` file): one option per line,
/// `#` comments and blank lines ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    /// Preset name (file stem).
    pub name: String,
    /// Raw option lines passed to ffmpeg via `-pre <name>`.
    pub options: Vec<String>,
}

impl Preset {
    /// Parse preset content. Option lines must not contain newlines.
    pub fn parse(name: &str, text: &str) -> Result<Self, String> {
        let mut options = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // each line is a whitespace-separated ffmpeg argument group
            options.extend(line.split_whitespace().map(str::to_string));
        }
        if options.is_empty() {
            return Err(format!("preset {name}: no options"));
        }
        Ok(Self {
            name: name.to_string(),
            options,
        })
    }

    /// Load all `*.ffpreset` files in `dir` (sorted by name).
    pub fn load_dir(dir: &std::path::Path) -> Vec<Self> {
        let mut presets = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return presets;
        };
        let mut files: Vec<_> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "ffpreset"))
            .collect();
        files.sort();
        for path in files {
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(p) = Self::parse(&name, &text) {
                    presets.push(p);
                }
            }
        }
        presets
    }
}

/// Stream info from ffprobe.
#[derive(Debug, Clone, Default)]
pub struct StreamInfo {
    /// "video", "audio", "subtitle", etc.
    pub codec_type: String,
    /// Codec name (h264, aac, ...).
    pub codec_name: String,
    /// Video width/height when applicable.
    pub width: u32,
    pub height: u32,
}

/// Container info from ffprobe.
#[derive(Debug, Clone, Default)]
pub struct ProbeInfo {
    /// Container duration in seconds.
    pub duration: f64,
    /// File size in bytes.
    pub size: u64,
    /// Bit rate in bits per second.
    pub bit_rate: u64,
    /// Streams in file order.
    pub streams: Vec<StreamInfo>,
}

fn ffprobe_bin() -> &'static str {
    "ffprobe"
}

/// Probe a media file with ffprobe (key=value default output).
pub fn probe(path: &std::path::Path) -> Result<ProbeInfo, String> {
    let output = std::process::Command::new(ffprobe_bin())
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration,size,bit_rate:stream=codec_type,codec_name,width,height",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("ffprobe failed to start: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "ffprobe: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut info = ProbeInfo::default();
    let mut cur = StreamInfo::default();
    let mut in_stream = false;
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k {
            "codec_type" => {
                if in_stream && !cur.codec_type.is_empty() {
                    info.streams.push(std::mem::take(&mut cur));
                }
                cur.codec_type = v.to_string();
                in_stream = true;
            }
            "codec_name" => {
                // codec_name precedes codec_type per stream block — a second
                // codec_name means the previous stream is complete.
                if in_stream && !cur.codec_name.is_empty() {
                    info.streams.push(std::mem::take(&mut cur));
                }
                cur.codec_name = v.to_string();
                in_stream = true;
            }
            "width" => cur.width = v.parse().unwrap_or(0),
            "height" => cur.height = v.parse().unwrap_or(0),
            "duration" => info.duration = v.parse().unwrap_or(0.0),
            "size" => info.size = v.parse().unwrap_or(0),
            "bit_rate" => info.bit_rate = v.parse().unwrap_or(0),
            _ => {}
        }
    }
    if in_stream && !cur.codec_type.is_empty() {
        info.streams.push(cur);
    }
    Ok(info)
}

/// Build an ffmpeg argument vector for a transcode.
/// `preset` names a `.ffpreset` in `preset_dir`; options from it are
/// applied via `-pre <preset_dir>/<name>`? ffmpeg expects presets on
/// its own FFMPEG_DATADIR — instead we inline preset option lines
/// before the output. Returns args after the `ffmpeg` binary name.
pub fn transcode_args(
    input: &std::path::Path,
    output: &std::path::Path,
    preset: Option<&Preset>,
    extra: &[String],
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-i".into(),
        input.to_string_lossy().into_owned(),
    ];
    if let Some(p) = preset {
        args.extend(p.options.iter().cloned());
    }
    args.extend(extra.iter().cloned());
    args.push(output.to_string_lossy().into_owned());
    args
}

/// Run ffmpeg with the given arguments; returns stderr tail on failure.
pub fn run_ffmpeg(args: &[String]) -> Result<(), String> {
    let output = std::process::Command::new("ffmpeg")
        .args(args)
        .output()
        .map_err(|e| format!("ffmpeg failed to start: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(stderr
            .lines()
            .rev()
            .take(5)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ffmpeg_config_default() {
        let config = FFmpegConfig::new();
        assert_eq!(config.default_codec, "libx264");
    }

    #[test]
    fn test_ffmpeg_config_builder() {
        let config = FFmpegConfig::new()
            .with_default_codec("libvpx-vp9")
            .with_preset_path("/custom/presets");

        assert_eq!(config.default_codec, "libvpx-vp9");
        assert_eq!(config.preset_path, PathBuf::from("/custom/presets"));
    }
}
