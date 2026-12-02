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
