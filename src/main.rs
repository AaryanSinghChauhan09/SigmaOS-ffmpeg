//! SigmaOS-ffmpeg — media processing CLI.
//!
//! Commands: version | presets [dir] | probe <file> | convert <in> <out>
//!           [--preset NAME] [--codec CODEC] [--preset-dir DIR] [extra ffmpeg args...]

use sigmaos_ffmpeg::{get_ffmpeg_version, FFmpegConfig};
use sigmaos_ffmpeg::{is_ffmpeg_installed, probe, run_ffmpeg, transcode_args, Preset};
use std::io::Write;
use std::process::ExitCode;

fn out(s: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{s}");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: sigmaos-ffmpeg version | presets [dir] | probe <file> | convert <in> <out> [--preset N] [--codec C] [--preset-dir D] [args...]");
        return ExitCode::from(2);
    }
    let cmd = args[0].as_str();
    match cmd {
        "version" => {
            if !is_ffmpeg_installed() {
                eprintln!("ffmpeg not installed");
                return ExitCode::FAILURE;
            }
            match get_ffmpeg_version() {
                Ok(v) => out(&v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        "presets" => {
            let dir = args
                .get(1)
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| FFmpegConfig::new().preset_path);
            let presets = Preset::load_dir(&dir);
            if presets.is_empty() {
                eprintln!("no presets in {}", dir.display());
                return ExitCode::FAILURE;
            }
            for p in presets {
                out(&format!("{}: {} options", p.name, p.options.len()));
            }
            ExitCode::SUCCESS
        }
        "probe" => {
            let Some(file) = args.get(1) else {
                eprintln!("usage: sigmaos-ffmpeg probe <file>");
                return ExitCode::from(2);
            };
            match probe(std::path::Path::new(file)) {
                Ok(info) => {
                    out(&format!(
                        "duration={:.2}s size={} bit_rate={}",
                        info.duration, info.size, info.bit_rate
                    ));
                    for s in &info.streams {
                        if s.codec_type == "video" {
                            out(&format!(
                                "  video {} {}x{}",
                                s.codec_name, s.width, s.height
                            ));
                        } else {
                            out(&format!("  {} {}", s.codec_type, s.codec_name));
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "convert" => {
            if args.len() < 3 {
                eprintln!("usage: sigmaos-ffmpeg convert <in> <out> [--preset N] [--codec C] [--preset-dir D] [args...]");
                return ExitCode::from(2);
            }
            let input = std::path::PathBuf::from(&args[1]);
            let output = std::path::PathBuf::from(&args[2]);
            let mut preset_name = None;
            let mut codec = None;
            let mut preset_dir = FFmpegConfig::new().preset_path;
            let mut extra = Vec::new();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--preset" if i + 1 < args.len() => {
                        preset_name = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--codec" if i + 1 < args.len() => {
                        codec = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--preset-dir" if i + 1 < args.len() => {
                        preset_dir = std::path::PathBuf::from(&args[i + 1]);
                        i += 2;
                    }
                    a => {
                        extra.push(a.to_string());
                        i += 1;
                    }
                }
            }
            let preset = match preset_name {
                Some(name) => {
                    let path = preset_dir.join(format!("{name}.ffpreset"));
                    match std::fs::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|t| Preset::parse(&name, &t))
                    {
                        Ok(p) => Some(p),
                        Err(e) => {
                            eprintln!("error: preset {name}: {e}");
                            return ExitCode::FAILURE;
                        }
                    }
                }
                None => None,
            };
            if let Some(c) = codec {
                extra.push("-c:v".into());
                extra.push(c);
            }
            let argv = transcode_args(&input, &output, preset.as_ref(), &extra);
            eprintln!("ffmpeg {}", argv.join(" "));
            match run_ffmpeg(&argv) {
                Ok(()) => {
                    out(&format!("wrote {}", output.display()));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("ffmpeg failed:\n{e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("unknown command: {cmd}");
            ExitCode::from(2)
        }
    }
}
